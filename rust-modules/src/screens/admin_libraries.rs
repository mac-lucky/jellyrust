//! **Settings > Libraries, a server administrator's** (Litefin's admin Libraries tab,
//! `LibrariesTab.js`): Scan All Libraries with its description, the server's libraries under a
//! header that counts them, and one Refresh per library, which opens [`RefreshPage`], the picker of
//! Litefin's three refresh modes. Not `SettingsPage::Libraries`, the Home page's library lists.
//!
//! The root lists the category only while `jf::seat::administrator` says the signed-in user
//! administers the server, and either page leaves the moment it stops saying so (a 401 or 403
//! answer demotes the seat, so the category is gone from the root it returns to). Both commands are
//! server writes: Scan All asks first (a stray OK on a remote must not start a scan of the whole
//! server, so the question opens on Cancel), and choosing a mode in the picker is that refresh's
//! confirmation. Every request runs on a worker (`PreferenceCmd::Admin`); the page sends one at a
//! time and shows how it went under its title, in Litefin's words, until the next one.
//!
//! The picker hands its choice back through [`SHARED`] (the list the page loaded, and the library
//! and mode chosen), the way the account pickers share their snapshot, and the page sends it on its
//! next tick once it is on top again.
use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use crate::jf::admin::{AdminAnswer, AdminOp, AdminReply, RefreshMode};
use crate::jf::preferences::{Library, PreferenceError};
use crate::ui::decision_prompt::{DecisionPrompt, PromptStep};
use crate::ui::form::{Form, FormId, FormSection, FormTable, RowKey, RowKind};
use crate::ui::frame::Budget;
use crate::ui::route_screen::RouteLayout;
use crate::ui::screen::{At, Dir, DrawFrame, Enter, FocusSource, FocusTarget, Focusable, GroupSpec, HitSource, Placed,
    RenderStrategy, Screen, ScreenEvent, Step};
use crate::ui::table::{Row, Section};
use crate::ui::table_screen::{Header, TableScreen};
use crate::ui::Rect;
use nj_machine::machine::{Canon, Cx, Delivery, Effects, EntryId, FocusKey, Fx, GroupId, Handled, InputEvent, InputKind,
    InstanceId, Key, Leave, LogicalState, Machine, MachineId, NavOp};
use nj_platform::i18n::msg;
use super::family::{form_activate, form_focus, form_right_target, style_page_table, InnerHost, SettingsCategory,
    SettingsPage, ALERT_GROUP};
use super::registry::{AppFx, PreferenceCmd, ALERT, BAND};

/// The pages' heartbeat words.
const NAME: &str = "admin-libraries";
const PICKER_NAME: &str = "admin-refresh";

/// The first library row's focus key: past Scan All.
const LIBRARY_KEY_BASE: u32 = 100;
/// The Retry row's focus key: past any library's position.
const RETRY_KEY: u32 = 1 << 20;

/// The focus key of the library row at `position`.
pub(crate) fn library_key(position: u8) -> u32 {
    LIBRARY_KEY_BASE + u32::from(position)
}

struct Shared {
    /// The libraries the page last loaded, in its order.
    libraries: Vec<Library>,
    /// The refresh the picker chose, for the page to send.
    chosen: Option<(Library, RefreshMode)>,
}

thread_local! {
    /// What the page and its picker share: both are pages of one stack on the UI thread.
    static SHARED: RefCell<Shared> = const { RefCell::new(Shared { libraries: Vec::new(), chosen: None }) };
}

/// Whether the signed-in user still administers the server, asked again only when the seat's
/// administrator bit moved.
struct AdminWatch {
    seen: u64,
    admin: bool,
}

impl AdminWatch {
    fn new() -> Self {
        Self { seen: crate::jf::seat::revision(), admin: crate::jf::seat::administrator() }
    }
    fn admin(&mut self) -> bool {
        let now = crate::jf::seat::revision();
        if now != self.seen {
            self.seen = now;
            self.admin = crate::jf::seat::administrator();
        }
        self.admin
    }
}

/// Leave a page whose user is no longer an administrator, once it is on top and not already leaving
/// (a page popped by BACK still ticks while it slides out: a second Pop would close Settings).
fn leave_unless_admin(watch: &mut AdminWatch, covered: bool, left: &mut bool, fx: &mut Effects<'_, InnerHost>) -> bool {
    if covered || *left || watch.admin() {
        return false;
    }
    *left = true;
    fx.push(Fx::Nav(NavOp::Pop));
    fx.invalidate(nj_machine::present::Provenance::Input);
    true
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum RowId {
    ScanAll,
    /// A library's row, by its id.
    Library(String),
    Retry,
}

impl FormId for RowId {
    fn key(&self) -> RowKey {
        RowKey(match self {
            RowId::ScanAll => 0,
            // the base; `admin_form` adds the position (`item_keyed`)
            RowId::Library(_) => LIBRARY_KEY_BASE,
            RowId::Retry => RETRY_KEY,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Act {
    /// Ask before scanning every library.
    ScanAll,
    /// A library row's slot: opening its picker is [`RowKind::Nav`]'s job.
    Open,
    Retry,
}

/// Where the list's load stands.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Load {
    Loading,
    Ready(Vec<Library>),
    Failed,
}

/// The outcome of the last command, under the page's title.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Notice {
    None,
    ScanQueued,
    ScanFailed,
    RefreshQueued(String),
    RefreshFailed(String),
}

impl Notice {
    fn text(&self) -> Cow<'static, str> {
        match self {
            Notice::None => Cow::Borrowed(msg::settings_admin_libraries_copy()),
            Notice::ScanQueued => Cow::Borrowed(msg::settings_admin_libraries_scan_queued()),
            Notice::ScanFailed => Cow::Borrowed(msg::settings_admin_libraries_scan_failed()),
            Notice::RefreshQueued(name) => Cow::Owned(msg::settings_admin_libraries_refresh_queued(name)),
            Notice::RefreshFailed(name) => Cow::Owned(msg::settings_admin_libraries_refresh_failed(name)),
        }
    }
    fn code(&self) -> u8 {
        match self {
            Notice::None => 0,
            Notice::ScanQueued => 1,
            Notice::ScanFailed => 2,
            Notice::RefreshQueued(_) => 3,
            Notice::RefreshFailed(_) => 4,
        }
    }
}

/// The write in flight.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Command {
    ScanAll,
    /// One library's refresh, by the library's name (the notice's).
    Refresh(String),
}

/// What the server calls a library's type, as Litefin shows it (its first letter capitalised),
/// or the app's word for a library the server gives none.
fn type_of(library: &Library) -> Option<String> {
    let kind = library.kind.as_deref()?;
    let mut chars = kind.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect())
}

/// The page's rows from plain inputs: Scan All Libraries, then the libraries under their header
/// (or why there are none), then Retry after a failed load.
fn admin_form(load: &Load, busy: bool) -> Form<RowId, Act, SettingsPage> {
    let scan = FormSection::new("").item(RowId::ScanAll, RowKind::Button, Act::ScanAll,
        Row::new(msg::settings_admin_libraries_scan_all()).detail(msg::settings_admin_libraries_scan_all_detail())
            .value(msg::settings_admin_libraries_scan_all_action()).dim(busy));
    let mut head = Section::new(msg::settings_admin_libraries_section());
    if let Load::Ready(list) = load {
        head = head.accessory(msg::settings_admin_libraries_count(list.len() as i64));
    }
    let mut libraries = FormSection::from_head(head);
    match load {
        Load::Loading => libraries = libraries.note(msg::settings_admin_libraries_loading()),
        Load::Failed => libraries = libraries.note(msg::settings_admin_libraries_load_failed()),
        Load::Ready(list) if list.is_empty() => libraries = libraries.note(msg::settings_admin_libraries_empty()),
        Load::Ready(list) => {
            for (i, library) in list.iter().enumerate().take(usize::from(u8::MAX)) {
                let row = Row::new(&library.name).server_label().value(msg::settings_admin_libraries_refresh()).chevron(true);
                let row = match type_of(library) {
                    Some(kind) => row.detail(kind).server_detail(),
                    None => row.detail(msg::settings_admin_libraries_type_fallback()),
                };
                // inert while a write is in flight, as Scan All is: a choice is sent as soon as it is made
                libraries = libraries.item_keyed(RowId::Library(library.id.clone()), RowKey(library_key(i as u8)),
                    RowKind::Nav(SettingsPage::AdminRefresh(i as u8)), Act::Open, row).disabled(busy);
            }
        }
    }
    let retry = FormSection::new("").visible(*load == Load::Failed).item(RowId::Retry, RowKind::Button, Act::Retry,
        Row::new(msg::settings_audio_retry()).detail(msg::settings_audio_retry_detail()));
    Form::new().section(scan).section(libraries).section(retry)
}

struct State {
    /// The selected row's key: an identity, not a position.
    sel: RowKey,
    load: Load,
    pending: Option<Command>,
    notice: Notice,
    confirming: bool,
    affirmative: bool,
    left: bool,
}

impl LogicalState for State {
    fn write(&self, w: &mut Canon) {
        w.u32(self.sel.0);
        match &self.load {
            Load::Loading => { w.u8(0); }
            Load::Failed => { w.u8(1); }
            Load::Ready(list) => {
                w.u8(2).seq(list.len());
                for library in list { w.str(&library.id); }
            }
        }
        match &self.pending {
            None => { w.u8(0); }
            Some(Command::ScanAll) => { w.u8(1); }
            Some(Command::Refresh(name)) => { w.u8(2).str(name); }
        }
        w.u8(self.notice.code());
        if let Notice::RefreshQueued(name) | Notice::RefreshFailed(name) = &self.notice { w.str(name); }
        w.bool(self.confirming).bool(self.affirmative).bool(self.left);
    }
    fn probe(&self, out: &mut String) {
        let load = match &self.load { Load::Loading => "loading".to_string(), Load::Failed => "failed".to_string(),
            Load::Ready(list) => format!("{} libraries", list.len()) };
        out.push_str(&format!("admin-libraries sel={} {load} pending={:?} notice={} confirm={}", self.sel.0,
            self.pending, self.notice.code(), self.confirming));
    }
}

pub(crate) struct AdminLibrariesPage {
    entry: EntryId,
    form: FormTable<RowId, Act, SettingsPage>,
    state: State,
    /// The list's load in flight, and the write's (one at a time).
    loading: Option<Receiver<AdminReply>>,
    reply: Option<Receiver<AdminReply>>,
    alert: DecisionPrompt,
    watch: AdminWatch,
    /// A page is pushed over this one (its picker): it neither leaves nor sends until it is back.
    covered: bool,
    copy: String,
}

impl AdminLibrariesPage {
    pub(crate) fn new(entry: EntryId) -> Self {
        // a list or a choice from an earlier visit is not this one's
        SHARED.with(|s| *s.borrow_mut() = Shared { libraries: Vec::new(), chosen: None });
        let mut page = Self {
            entry,
            form: FormTable::new(BAND),
            state: State { sel: RowId::ScanAll.key(), load: Load::Loading, pending: None, notice: Notice::None,
                confirming: false, affirmative: false, left: false },
            loading: None,
            reply: None,
            alert: DecisionPrompt::new(ALERT_GROUP, ALERT, ALERT + 1, msg::settings_cancel_c(),
                msg::settings_admin_libraries_scan_all_action_c()),
            watch: AdminWatch::new(),
            covered: false,
            copy: String::new(),
        };
        page.rebuild();
        page
    }

    fn rebuild(&mut self) {
        self.copy = self.state.notice.text().into_owned();
        self.state.confirming = self.alert.is_open();
        self.state.affirmative = self.alert.choice();
        let keep = self.form.selected_id().cloned();
        style_page_table(&mut self.form.table);
        self.form.set(admin_form(&self.state.load, self.state.pending.is_some()), keep.as_ref());
        self.form.table.list_focused = true;
        if let Some(key) = self.form.key_at(self.form.table.sel.max(0) as usize) {
            self.state.sel = key;
        }
    }

    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(Header::new(RouteLayout::panel(), Some(msg::settings_title()),
            SettingsCategory::Libraries.title(), &self.copy), &self.form.table, GroupId(0), self.entry).keyed(&self.form)
    }

    fn focus(&self, fx: &mut Effects<'_, InnerHost>, focus: FocusTarget<u32>) {
        fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)),
            Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus }))));
        fx.invalidate(nj_machine::present::Provenance::Input);
    }

    /// Ask the worker for `op`; the answer comes back on the receipt.
    fn ask(op: AdminOp, fx: &mut Effects<'_, InnerHost>) -> Receiver<AdminReply> {
        let (reply, receipt) = mpsc::channel();
        fx.push(Fx::App(AppFx::Preferences(PreferenceCmd::Admin { op, reply })));
        receipt
    }

    /// Send the write `op` for `command`, unless a write is already in flight.
    fn send(&mut self, command: Command, op: AdminOp, fx: &mut Effects<'_, InnerHost>) {
        if self.reply.is_some() {
            return;
        }
        self.reply = Some(Self::ask(op, fx));
        self.state.pending = Some(command);
    }

    fn load(&mut self, fx: &mut Effects<'_, InnerHost>) {
        if self.loading.is_none() {
            self.state.load = Load::Loading;
            self.loading = Some(Self::ask(AdminOp::Libraries, fx));
        }
    }

    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        let Some(action) = form_activate(&self.form, key, fx) else { return };
        match action {
            Act::Open => {}
            // one scan at a time; the question is asked only when one can start
            Act::ScanAll if self.reply.is_some() => {}
            Act::ScanAll => {
                self.alert.open(msg::settings_admin_libraries_scan_question_c(), msg::settings_admin_libraries_scan_question_body());
                self.focus(fx, FocusTarget::ContainerGroup(ALERT_GROUP));
            }
            Act::Retry => self.load(fx),
        }
        self.rebuild();
        fx.invalidate(nj_machine::present::Provenance::Input);
    }

    /// What a receipt holds, once it holds anything; taking it ends the wait.
    fn landed(receipt: &mut Option<Receiver<AdminReply>>) -> Option<AdminReply> {
        let outcome = match receipt.as_ref()?.try_recv() {
            Ok(outcome) => outcome,
            // a refused spawn dropped the sender: nothing was sent
            Err(TryRecvError::Disconnected) => Err(PreferenceError::Unavailable),
            Err(TryRecvError::Empty) => return None,
        };
        *receipt = None;
        Some(outcome)
    }

    /// The load or the write in flight answered: what it changes on the page. True when something did.
    fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some(outcome) = Self::landed(&mut self.loading) {
            self.state.load = match outcome {
                Ok(AdminAnswer::Libraries(list)) => {
                    SHARED.with(|s| s.borrow_mut().libraries = list.clone());
                    Load::Ready(list)
                }
                _ => Load::Failed,
            };
            changed = true;
        }
        if let Some(outcome) = Self::landed(&mut self.reply) {
            self.state.notice = match (self.state.pending.take(), outcome) {
                (Some(Command::ScanAll), Ok(_)) => Notice::ScanQueued,
                (Some(Command::ScanAll), Err(_)) => Notice::ScanFailed,
                (Some(Command::Refresh(name)), Ok(_)) => Notice::RefreshQueued(name),
                (Some(Command::Refresh(name)), Err(_)) => Notice::RefreshFailed(name),
                (None, _) => Notice::None,
            };
            changed = true;
        }
        if changed {
            self.rebuild();
        }
        changed
    }

    /// The refresh the picker chose, sent once nothing else is in flight.
    fn send_chosen(&mut self, fx: &mut Effects<'_, InnerHost>) -> bool {
        if self.reply.is_some() {
            return false;
        }
        let Some((library, mode)) = SHARED.with(|s| s.borrow_mut().chosen.take()) else { return false };
        self.send(Command::Refresh(library.name), AdminOp::Refresh { id: library.id, mode }, fx);
        self.rebuild();
        true
    }
}

impl Machine<InnerHost> for AdminLibrariesPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match self.alert.step(ev, cx) {
            PromptStep::Pass => {}
            PromptStep::Done(handled) => {
                self.state.affirmative = self.alert.choice();
                return handled;
            }
            PromptStep::Answer(yes) => {
                if yes {
                    self.send(Command::ScanAll, AdminOp::ScanAll, fx);
                }
                self.rebuild();
                self.focus(fx, FocusTarget::Elem(FocusKey { entry: self.entry, elem: self.state.sel.0 }));
                return Handled::Yes;
            }
        }
        match ev {
            ScreenEvent::Mount => {
                // a non-administrator (a boot target) leaves on the first tick, having asked nothing
                if self.watch.admin() {
                    self.load(fx);
                    self.rebuild();
                }
                Handled::Yes
            }
            ScreenEvent::Cover | ScreenEvent::Uncover => {
                self.covered = matches!(ev, ScreenEvent::Cover);
                Handled::Yes
            }
            // on its way out (it still ticks through the reverse push): it must not pop again
            ScreenEvent::WillLeave(Leave::ForGood) | ScreenEvent::Unmount => {
                self.state.left = true;
                Handled::Yes
            }
            ScreenEvent::Tick(t) => {
                self.alert.update(t.dt());
                if leave_unless_admin(&mut self.watch, self.covered, &mut self.state.left, fx) {
                    return Handled::Yes;
                }
                let mut landed = self.poll();
                if !self.covered && !self.state.left {
                    landed |= self.send_chosen(fx);
                }
                if landed {
                    fx.invalidate(nj_machine::present::Provenance::Landing(MachineId::Session));
                }
                self.form.table.update(t.dt(), RouteLayout::panel().sectioned_table().h);
                Handled::Yes
            }
            ScreenEvent::FocusMoved { to, .. } => {
                form_focus(&mut self.form, to.elem);
                if let Some(key) = self.form.key_at(self.form.table.sel.max(0) as usize) {
                    self.state.sel = key;
                }
                Handled::Yes
            }
            ScreenEvent::Activate(key) => {
                self.activate(*key, fx);
                Handled::Yes
            }
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Right, at_edge: true, .. }, .. }) => {
                if let Some(key) = cx.focus.current.and_then(|k| form_right_target(&self.form, k.elem)) {
                    self.activate(key, fx);
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

/// The table's focus, unless the Scan All question is open: then its two answers alone.
impl Focusable<InnerHost> for AdminLibrariesPage {
    fn groups(&self, cx: &Cx<'_, InnerHost>, out: &mut Vec<GroupSpec>) {
        if !self.alert.groups(out, cx.measure) {
            Focusable::<InnerHost>::groups(&self.view(), cx, out)
        }
    }
    fn group_of(&self, key: &u32, cx: &Cx<'_, InnerHost>) -> Option<GroupId> {
        match self.alert.group_of(*key) {
            Some(answer) => answer,
            None => Focusable::<InnerHost>::group_of(&self.view(), key, cx),
        }
    }
    fn neighbour(&self, key: FocusKey<u32>, dir: Dir, cx: &Cx<'_, InnerHost>) -> Step<u32> {
        match self.alert.neighbour(key, dir) {
            Some(step) => step,
            None => Focusable::<InnerHost>::neighbour(&self.view(), key, dir, cx),
        }
    }
    fn place(&self, key: &u32, cx: &Cx<'_, InnerHost>, at: At) -> Option<Placed> {
        match self.alert.place(*key, cx.measure) {
            Some(placed) => placed,
            None => Focusable::<InnerHost>::place(&self.view(), key, cx, at),
        }
    }
    fn reconcile(&self, want: FocusKey<u32>, cx: &Cx<'_, InnerHost>) -> FocusKey<u32> {
        if let Some(key) = self.alert.reconcile(want) {
            return key;
        }
        if self.alert.owns(want.elem) {
            return FocusKey { entry: self.entry, elem: self.state.sel.0 };
        }
        Focusable::<InnerHost>::reconcile(&self.view(), want, cx)
    }
    fn seat(&self, g: GroupId, from: Placed, cx: &Cx<'_, InnerHost>) -> FocusKey<u32> {
        match self.alert.seat(g, self.entry) {
            Some(key) => key,
            None => Focusable::<InnerHost>::seat(&self.view(), g, from, cx),
        }
    }
}

impl Screen<InnerHost> for AdminLibrariesPage {
    fn name(&self) -> &'static str { NAME }
    fn state(&self) -> &dyn LogicalState { &self.state }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> { Some(Cow::Borrowed(msg::settings_title())) }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        crate::ui::screen::Part::<InnerHost>::draw(&mut self.view(), f, Rect::FULL);
        self.alert.draw(f, self.entry);
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
}

// ---------------------------------------------------------------------------------------------
// one library's refresh modes
// ---------------------------------------------------------------------------------------------

impl RefreshMode {
    fn label(self) -> &'static str {
        match self {
            RefreshMode::ScanFiles => msg::settings_admin_libraries_mode_scan(),
            RefreshMode::MissingMetadata => msg::settings_admin_libraries_mode_missing(),
            RefreshMode::ReplaceAll => msg::settings_admin_libraries_mode_replace(),
        }
    }
}

impl FormId for RefreshMode {
    fn key(&self) -> RowKey {
        RowKey(*self as u32)
    }
}

/// The picker's rows: Litefin's three modes, the first (its default, and the lightest) checked,
/// Replace all metadata marked destructive so the list never opens on it.
fn mode_form() -> Form<RefreshMode, RefreshMode, SettingsPage> {
    let section = RefreshMode::ALL.into_iter().fold(FormSection::new(""), |section, mode| {
        section.item(mode, RowKind::Choice, mode, Row::new(mode.label()).checked(mode == RefreshMode::ScanFiles)
            .destructive(mode == RefreshMode::ReplaceAll))
    });
    Form::new().section(section)
}

struct PickerState {
    position: u8,
    /// The selected mode's key.
    sel: RowKey,
    /// The library is known (the page's list has landed).
    known: bool,
    left: bool,
}

impl LogicalState for PickerState {
    fn write(&self, w: &mut Canon) {
        w.u8(self.position).u32(self.sel.0).bool(self.known).bool(self.left);
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("admin-refresh library={} sel={} known={}", self.position, self.sel.0, self.known));
    }
}

/// The refresh modes of the library at one position of the page's list.
pub(crate) struct RefreshPage {
    entry: EntryId,
    form: FormTable<RefreshMode, RefreshMode, SettingsPage>,
    state: PickerState,
    library: Option<Library>,
    watch: AdminWatch,
    covered: bool,
}

impl RefreshPage {
    pub(crate) fn new(entry: EntryId, position: u8) -> Self {
        let mut page = Self {
            entry,
            form: FormTable::new(BAND),
            state: PickerState { position, sel: RefreshMode::ScanFiles.key(), known: false, left: false },
            library: None,
            watch: AdminWatch::new(),
            covered: false,
        };
        style_page_table(&mut page.form.table);
        page.form.set(mode_form(), None);
        page.form.table.list_focused = true;
        page.find_library();
        page
    }

    /// Take the library from the page's list, once it has landed. True when it just did.
    fn find_library(&mut self) -> bool {
        if self.library.is_some() {
            return false;
        }
        self.library = SHARED.with(|s| s.borrow().libraries.get(usize::from(self.state.position)).cloned());
        self.state.known = self.library.is_some();
        self.state.known
    }

    fn view(&self) -> TableScreen<'_> {
        let title = self.library.as_ref().map_or(SettingsCategory::Libraries.title(), |l| l.name.as_str());
        TableScreen::new(Header::new(RouteLayout::panel(), Some(SettingsCategory::Libraries.title()), title,
            msg::settings_admin_libraries_mode_copy()), &self.form.table, GroupId(0), self.entry).keyed(&self.form)
    }

    /// Choosing a mode is the refresh's confirmation: hand it to the page and go back to it.
    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        let Some(mode) = form_activate(&self.form, key, fx) else { return };
        let (Some(library), false) = (self.library.clone(), self.state.left) else { return };
        SHARED.with(|s| s.borrow_mut().chosen = Some((library, mode)));
        self.state.left = true;
        fx.push(Fx::Nav(NavOp::Pop));
        fx.invalidate(nj_machine::present::Provenance::Input);
    }
}

impl Machine<InnerHost> for RefreshPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match ev {
            ScreenEvent::Cover | ScreenEvent::Uncover => {
                self.covered = matches!(ev, ScreenEvent::Cover);
                Handled::Yes
            }
            ScreenEvent::WillLeave(Leave::ForGood) | ScreenEvent::Unmount => {
                self.state.left = true;
                Handled::Yes
            }
            ScreenEvent::Tick(t) => {
                if leave_unless_admin(&mut self.watch, self.covered, &mut self.state.left, fx) {
                    return Handled::Yes;
                }
                if self.find_library() {
                    fx.invalidate(nj_machine::present::Provenance::Landing(MachineId::Session));
                }
                self.form.table.update(t.dt(), RouteLayout::panel().sectioned_table().h);
                Handled::Yes
            }
            ScreenEvent::FocusMoved { to, .. } => {
                form_focus(&mut self.form, to.elem);
                if let Some(key) = self.form.key_at(self.form.table.sel.max(0) as usize) {
                    self.state.sel = key;
                }
                Handled::Yes
            }
            ScreenEvent::Activate(key) => {
                self.activate(*key, fx);
                Handled::Yes
            }
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Right, at_edge: true, .. }, .. }) => {
                if let Some(key) = cx.focus.current.and_then(|k| form_right_target(&self.form, k.elem)) {
                    self.activate(key, fx);
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

crate::focusable_via_view!(RefreshPage, InnerHost, view);

impl Screen<InnerHost> for RefreshPage {
    fn name(&self) -> &'static str { PICKER_NAME }
    fn state(&self) -> &dyn LogicalState { &self.state }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> { Some(Cow::Borrowed(SettingsCategory::Libraries.title())) }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        crate::ui::screen::Part::<InnerHost>::draw(&mut self.view(), f, Rect::FULL);
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
}

#[cfg(test)]
#[path = "admin_libraries_tests.rs"]
mod tests;
