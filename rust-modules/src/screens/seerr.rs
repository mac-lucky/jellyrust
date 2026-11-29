//! **Settings > Plugins > Seerr**: the switch, the server address, the API key and Test connection.
//!
//! The address and the key take their text from the television's keyboard, as Back on Home's app
//! id does (`root_back`): OK on the row raises it, the row's detail shows the draft, OK or the
//! panel closing keeps it, BACK leaves without keeping it. The key is SECRET: its draft is drawn
//! as dots, a saved key is never shown again (a new entry replaces it), the logical state and the
//! probe carry its length only, and the loop keeps all text typed on this page out of the event
//! log and the recorder (`app::bridge::secret_text_entry`). It is kept beside the Jellyfin sign-in
//! (`seerr::store`), never in a preference payload.
//!
//! Test connection runs on a worker (`AppFx::Seerr`) and its answer is the status line under it:
//! the server's version, who requests are made as and where images come from, or why not. The
//! page also tests on opening when Seerr is on, set up and not yet checked. Off, or without an
//! address and a key, nothing is dialled.
//!
//! **Without encryption**: an address that answers only over plain http, in a build that sends no
//! key there on its own, is asked about once, when it is saved or tested (*Connect to Seerr
//! without encryption?*, the Jellyfin sign-in's question, on a decision alert that holds focus,
//! with the shared question's verbs). *Connect* keeps the answer for that exact address (`Stored::plaintext`) and
//! tests; *Not now* keeps nothing, and the key is not sent (the status line says why). Another
//! address is asked again.
use std::borrow::Cow;
use std::sync::mpsc::{Receiver, TryRecvError};
use crate::seerr::store::Stored;
use crate::seerr::{ImageSource, SeerrError, Summary};
use crate::ui::decision_prompt::{DecisionPrompt, PromptStep};
use crate::ui::form::{Form, FormId, FormSection, FormTable, RowKey, RowKind};
use crate::ui::frame::Budget;
use crate::ui::route_screen::RouteLayout;
use crate::ui::screen::{DrawFrame, Enter, FocusSource, FocusTarget, HitSource, RenderStrategy, Screen, ScreenEvent};
use crate::ui::table::Row;
use crate::ui::table_screen::{Header, TableScreen};
use crate::ui::text_buffer::TextBuffer;
use crate::ui::Rect;
use nj_machine::machine::{Canon, Cx, Delivery, Edge, Effects, EntryId, FocusKey, Fx, GroupId,
    Handled, InputEvent, InputKind, InstanceId, Key, LogicalState, Machine, MachineId, TextEdit};
use nj_platform::i18n::msg;
use super::family::{form_activate, form_focus, form_right_target, InnerHost, SettingsCategory, SettingsPage, ALERT_GROUP};
use super::registry::{AppFx, ALERT, BAND};

/// The page's heartbeat word, and how the loop knows this page takes committed text, all of it
/// withheld from the logs.
pub(crate) const NAME: &str = "seerr";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum RowId { Enabled, Url, Key, Test }

impl FormId for RowId {
    fn key(&self) -> RowKey {
        RowKey(match self { RowId::Enabled => 0, RowId::Url => 1, RowId::Key => 2, RowId::Test => 3 })
    }
}

/// Which field the keyboard is typing into.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Field { Url, Key }

/// Where the connection check stands.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Check {
    Idle,
    Testing,
    Done(Result<Summary, SeerrError>),
}

/// One dot per typed character of the key, and the caret.
fn masked(draft: &TextBuffer) -> String {
    let dots = |s: &str| "\u{2022}".repeat(s.chars().count());
    format!("{}|{}", dots(&draft.text()[..draft.caret()]), dots(&draft.text()[draft.caret()..]))
}

/// The status line under Test connection.
pub(super) fn status_line(stored: &Stored, check: &Check) -> String {
    if !stored.enabled {
        return msg::settings_seerr_status_off().to_owned();
    }
    if stored.url.trim().is_empty() || stored.api_key.is_empty() {
        return SeerrError::NotConfigured.message().to_owned();
    }
    match check {
        Check::Idle => msg::settings_seerr_status_idle().to_owned(),
        Check::Testing => msg::settings_seerr_status_testing().to_owned(),
        Check::Done(Err(e)) => e.message().to_owned(),
        Check::Done(Ok(s)) => {
            let viewer = match &s.viewer {
                Some(user) => msg::settings_seerr_status_viewer(user).to_string(),
                None => SeerrError::NoViewer.message().to_owned(),
            };
            let images = match s.images {
                ImageSource::Seerr => msg::settings_seerr_status_images_seerr(),
                ImageSource::Tmdb => msg::settings_seerr_status_images_tmdb(),
            };
            format!("{} {viewer} {images}", msg::settings_seerr_status_connected(&s.version))
        }
    }
}

/// The page's rows from plain inputs: `editing` is the draft being typed, if any.
pub(super) fn seerr_form(stored: &Stored, editing: Option<(Field, &TextBuffer)>, check: &Check)
    -> Form<RowId, RowId, SettingsPage>
{
    let testing = *check == Check::Testing;
    let url = Row::new(msg::settings_seerr_url());
    let url = match (editing, stored.url.trim()) {
        (Some((Field::Url, draft)), _) => url.detail(format!("{}|{}", &draft.text()[..draft.caret()], &draft.text()[draft.caret()..])).server_detail(),
        (_, "") => url.detail(msg::settings_seerr_url_detail()),
        (_, saved) => url.detail(saved).server_detail(),
    };
    let key = Row::new(msg::settings_seerr_key());
    let key = match editing {
        Some((Field::Key, draft)) => key.detail(masked(draft)).server_detail(),
        _ if stored.api_key.is_empty() => key.detail(msg::settings_seerr_key_detail()),
        _ => key.detail(msg::settings_seerr_key_saved()),
    };
    let section = FormSection::new("")
        .item(RowId::Enabled, RowKind::Toggle, RowId::Enabled,
            Row::new(msg::settings_seerr_enabled()).detail(msg::settings_seerr_enabled_detail()).toggle(stored.enabled))
        .item(RowId::Url, RowKind::Button, RowId::Url, url)
        .item(RowId::Key, RowKind::Button, RowId::Key, key)
        .item(RowId::Test, RowKind::Button, RowId::Test,
            Row::new(msg::settings_seerr_test()).detail(msg::settings_seerr_test_detail()).dim(testing))
        .note(status_line(stored, check));
    Form::new().section(section)
}

/// The Plugins page's row for Seerr (Litefin's status card): on or off, and the last check.
pub(crate) struct Card {
    pub(crate) on: bool,
    pub(crate) line: String,
}

impl Card {
    /// The card for the live connection and its last check.
    pub(crate) fn live() -> Self {
        Self::of(&crate::seerr::store::current(), crate::seerr::store::last())
    }

    pub(crate) fn of(stored: &Stored, last: Option<Result<Summary, SeerrError>>) -> Self {
        let set_up = !stored.url.trim().is_empty() && !stored.api_key.is_empty();
        let line = match last {
            _ if !stored.enabled || !set_up => msg::settings_seerr_card_detail().to_owned(),
            None => msg::settings_seerr_card_untested().to_owned(),
            Some(Ok(s)) => msg::settings_seerr_card_connected(&s.version).to_string(),
            Some(Err(_)) => msg::settings_seerr_card_failed().to_owned(),
        };
        Self { on: stored.enabled, line }
    }
}

impl Default for Card {
    fn default() -> Self {
        Self::of(&Stored::default(), None)
    }
}

struct State {
    /// The focused row's key: an identity, not a position.
    sel: RowKey,
    stored: Stored,
    editing: Option<(Field, TextBuffer)>,
    check: Check,
}

impl LogicalState for State {
    fn write(&self, w: &mut Canon) {
        w.u32(self.sel.0).bool(self.stored.enabled).str(&self.stored.url).u32(self.stored.api_key.len() as u32);
        match &self.editing {
            None => { w.u8(0); }
            Some((Field::Url, draft)) => { w.u8(1).str(draft.text()).u32(draft.caret() as u32); }
            // the key's length and caret, never its text
            Some((Field::Key, draft)) => { w.u8(2).u32(draft.text().len() as u32).u32(draft.caret() as u32); }
        }
        w.u8(match &self.check { Check::Idle => 0, Check::Testing => 1, Check::Done(Ok(_)) => 2, Check::Done(Err(_)) => 3 });
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("seerr sel={} on={} url={} key={} editing={:?} check={}", self.sel.0, self.stored.enabled,
            !self.stored.url.is_empty(), !self.stored.api_key.is_empty(), self.editing.as_ref().map(|(f, _)| *f),
            match &self.check { Check::Idle => "idle", Check::Testing => "testing", Check::Done(Ok(_)) => "ok",
                Check::Done(Err(e)) => e.code() }));
    }
}

pub(crate) struct SeerrPage {
    entry: EntryId,
    form: FormTable<RowId, RowId, SettingsPage>,
    state: State,
    test: Option<Receiver<Result<Summary, SeerrError>>>,
    /// *Connect to Seerr without encryption?* (the module doc). shortcut: its open/answer state is
    /// not in `LogicalState::write`, as the player's exit question's is not; add it with the next
    /// `SCREEN_SHAPES_PIN` bump.
    ask: DecisionPrompt,
    /// The build's credential rule the question answers to (a test asks under the store's).
    policy: crate::catalog::CredentialPolicy,
}

impl SeerrPage {
    pub(crate) fn new(entry: EntryId) -> Self {
        let check = crate::seerr::store::last().map_or(Check::Idle, Check::Done);
        let mut page = Self {
            entry,
            form: FormTable::new(BAND),
            state: State { sel: RowId::Enabled.key(), stored: crate::seerr::store::current(), editing: None, check },
            test: None,
            ask: DecisionPrompt::new(ALERT_GROUP, ALERT, ALERT + 1, msg::settings_plaintext_not_now_c(),
                msg::settings_plaintext_connect_c()),
            policy: crate::catalog::CredentialPolicy::build(),
        };
        page.rebuild();
        page
    }

    fn rebuild(&mut self) {
        let keep = self.form.selected_id().copied().unwrap_or(RowId::Enabled);
        let editing = self.state.editing.as_ref().map(|(f, d)| (*f, d));
        super::family::style_page_table(&mut self.form.table);
        self.form.set(seerr_form(&self.state.stored, editing, &self.state.check), Some(&keep));
        self.form.table.list_focused = true;
    }

    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(Header::new(RouteLayout::panel(), Some(SettingsCategory::Plugins.title()),
            msg::settings_seerr_title(), msg::settings_seerr_copy()), &self.form.table, GroupId(0), self.entry).keyed(&self.form)
    }

    fn changed(&mut self, fx: &mut Effects<'_, InnerHost>) {
        self.rebuild();
        fx.invalidate(nj_machine::present::Provenance::Input);
    }

    fn keyboard(&self, up: bool, fx: &mut Effects<'_, InnerHost>) {
        fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Keyboard { up }));
    }

    /// Keep `next`: live at once, stored on the storage worker. A new setup is untested.
    fn save(&mut self, next: Stored) {
        if next == self.state.stored { return; }
        crate::seerr::store::set(next.clone());
        self.state.stored = next.clone();
        self.state.check = Check::Idle;
        self.test = None;
        let _ = nj_base::storage_worker::submit_retained(move || crate::seerr::store::persist(&next));
    }

    /// Ask for a check. Off or not set up answers at once, with nothing dialled.
    fn test(&mut self, fx: &mut Effects<'_, InnerHost>) {
        if self.test.is_some() { return; }
        if let Err(e) = crate::seerr::store::connection() {
            self.state.check = Check::Done(Err(e));
            return;
        }
        let (reply, answer) = std::sync::mpsc::channel();
        self.test = Some(answer);
        self.state.check = Check::Testing;
        fx.push(Fx::App(AppFx::Seerr { reply }));
    }

    /// The draft's starting text: the saved address; a key always starts empty, the saved one is
    /// never shown.
    fn open_draft(&mut self, field: Field) {
        let start = match field { Field::Url => self.state.stored.url.clone(), Field::Key => String::new() };
        self.state.editing = Some((field, TextBuffer::new(start, usize::MAX)));
    }

    fn take_draft(&mut self, fx: &mut Effects<'_, InnerHost>) -> Option<(Field, String)> {
        let (field, draft) = self.state.editing.take()?;
        self.keyboard(false, fx);
        Some((field, draft.into_text().trim().to_owned()))
    }

    /// Keep what was typed. A key typed as nothing keeps the saved one. A new plain-http address
    /// is asked about at once.
    fn commit(&mut self, field: Field, text: String, fx: &mut Effects<'_, InnerHost>) {
        let mut next = self.state.stored.clone();
        match field {
            Field::Url => {
                // the answer was about the old address: another one is asked again
                if crate::seerr::client::parse_url(&text).map(|o| o.base()).as_deref() != Some(next.plaintext.as_str()) {
                    next.plaintext.clear();
                }
                next.url = text;
            }
            Field::Key if text.is_empty() => return,
            Field::Key => next.api_key = text,
        }
        self.save(next);
        if field == Field::Url {
            self.ask_consent(fx);
        }
    }

    /// Put the question when the address needs the person's answer before the key goes to it
    /// (`seerr::store::asks_consent`), with focus on its answers; `false` when it does not.
    fn ask_consent(&mut self, fx: &mut Effects<'_, InnerHost>) -> bool {
        let Some(origin) = crate::seerr::store::asks_consent(&self.state.stored, self.policy).filter(|_| !self.ask.is_open())
        else { return false };
        // the stronger warning for an address that may be on the internet, as the sign-in's
        let body = if crate::seerr::store::maybe_on_internet(&origin) {
            msg::settings_review_fixes_seerr_plaintext_body_internet()
        } else {
            msg::settings_review_fixes_seerr_plaintext_body()
        };
        self.ask.open(msg::settings_review_fixes_seerr_plaintext_question_c(), body);
        self.seat(FocusTarget::ContainerGroup(ALERT_GROUP), fx);
        true
    }

    /// The question's answer: *Connect* keeps it for this exact address and
    /// tests; *Not now* keeps nothing, and the status line says the key was not sent.
    fn answer(&mut self, allow: bool, fx: &mut Effects<'_, InnerHost>) {
        match crate::seerr::store::asks_consent(&self.state.stored, self.policy) {
            Some(origin) if allow => {
                self.save(Stored { plaintext: origin.base(), ..self.state.stored.clone() });
                self.test(fx);
            }
            Some(_) => self.state.check = Check::Done(Err(SeerrError::PlaintextRefused)),
            None => {}
        }
        self.seat(FocusTarget::Elem(FocusKey { entry: self.entry, elem: RowId::Test.key().0 }), fx);
        self.changed(fx);
    }

    fn seat(&self, focus: FocusTarget<u32>, fx: &mut Effects<'_, InnerHost>) {
        fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus }))));
    }

    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        let Some(id) = form_activate(&self.form, key, fx) else { return };
        match id {
            RowId::Enabled => {
                let next = Stored { enabled: !self.state.stored.enabled, ..self.state.stored.clone() };
                self.save(next);
            }
            RowId::Url | RowId::Key => {
                self.open_draft(if id == RowId::Url { Field::Url } else { Field::Key });
                self.keyboard(true, fx);
            }
            RowId::Test => {
                if !self.ask_consent(fx) {
                    self.test(fx);
                }
            }
        }
        self.changed(fx);
    }

    fn poll_test(&mut self) -> bool {
        let Some(answer) = &self.test else { return false };
        let outcome = match answer.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Disconnected) => Err(SeerrError::Unreachable),
            Err(TryRecvError::Empty) => return false,
        };
        self.test = None;
        self.state.check = Check::Done(outcome);
        self.rebuild();
        true
    }

    /// A key while the keyboard is up. `None` is a key this page has no use for.
    fn editing_key(&mut self, key: Key, sym: u32, fx: &mut Effects<'_, InnerHost>) -> Option<Handled> {
        let edit = match (key, sym) {
            (Key::Left, _) => Some(TextEdit::Left),
            (Key::Right, _) => Some(TextEdit::Right),
            (_, crate::ui::consts::SDLK_BACKSPACE) => Some(TextEdit::Backspace),
            (_, crate::ui::consts::SDLK_CLEAR) => Some(TextEdit::Clear),
            _ => None,
        };
        if let (Some(edit), Some((_, draft))) = (edit, &mut self.state.editing) {
            draft.edit(&edit);
            self.changed(fx);
            return Some(Handled::Yes);
        }
        match key {
            Key::Back => {
                self.take_draft(fx);
                self.changed(fx);
                Some(Handled::Yes)
            }
            Key::Ok => {
                if let Some((field, text)) = self.take_draft(fx) { self.commit(field, text, fx); }
                self.changed(fx);
                Some(Handled::Yes)
            }
            Key::Up | Key::Down => {
                self.take_draft(fx);
                self.changed(fx);
                Some(Handled::No)
            }
            _ => None,
        }
    }
}

impl Machine<InnerHost> for SeerrPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        // the question holds every key and the pointer while it is up
        if self.ask.visible() && matches!(ev, ScreenEvent::Input(InputEvent { kind: InputKind::Pointer { .. }
            | InputKind::Click { .. } | InputKind::Drag { .. }, .. })) {
            return Handled::No;
        }
        match self.ask.step(ev, cx) {
            PromptStep::Pass => {}
            PromptStep::Done(handled) => return handled,
            PromptStep::Answer(allow) => {
                self.answer(allow, fx);
                return Handled::Yes;
            }
        }
        match ev {
            ScreenEvent::Mount => {
                fx.push(Fx::Deliver(
                    MachineId::Instance(InstanceId(0)),
                    Delivery::Screen(ScreenEvent::Enter(Enter::Fresh {
                        focus: FocusTarget::Elem(FocusKey { entry: self.entry, elem: self.state.sel.0 }),
                    })),
                ));
                // on, set up and not yet checked: say how it stands without a press
                if self.state.check == Check::Idle && crate::seerr::store::connection().is_ok() {
                    self.test(fx);
                    self.rebuild();
                }
                Handled::Yes
            }
            ScreenEvent::Tick(t) => {
                self.ask.update(t.dt());
                if self.poll_test() { fx.invalidate(nj_machine::present::Provenance::Input); }
                self.form.table.update(t.dt(), RouteLayout::panel().sectioned_table().h);
                Handled::Yes
            }
            ScreenEvent::FocusMoved { to, .. } => {
                form_focus(&mut self.form, to.elem);
                if let Some(key) = self.form.key_at(self.form.table.sel.max(0) as usize) { self.state.sel = key; }
                Handled::Yes
            }
            ScreenEvent::Activate(key) => { self.activate(*key, fx); Handled::Yes }
            ScreenEvent::WillLeave(_) => {
                self.take_draft(fx);
                Handled::No
            }
            ScreenEvent::Input(InputEvent { kind, .. }) => match kind {
                // The panel closed by its own hand: its Enter is the only way some firmwares say
                // done, so this keeps the draft. BACK has already taken it by the time it arrives.
                InputKind::SystemKeyboard(false) => {
                    if let Some((field, draft)) = self.state.editing.take() {
                        self.commit(field, draft.into_text().trim().to_owned(), fx);
                        self.changed(fx);
                    }
                    Handled::Yes
                }
                InputKind::SystemKeyboard(true) => {
                    let field = match self.state.sel { k if k == RowId::Url.key() => Some(Field::Url),
                        k if k == RowId::Key.key() => Some(Field::Key), _ => None };
                    if let (None, Some(field)) = (&self.state.editing, field) {
                        self.open_draft(field);
                        self.changed(fx);
                    }
                    Handled::Yes
                }
                InputKind::Text(edit) => {
                    if let Some((_, draft)) = &mut self.state.editing {
                        // an address or a key is literal text: no word-prediction replace
                        match edit {
                            TextEdit::Commit(text) => draft.insert(text),
                            other => draft.edit(other),
                        }
                        self.changed(fx);
                    }
                    Handled::Yes
                }
                InputKind::Key { key, sym, edge, .. } if *edge != Edge::Up && self.state.editing.is_some() => {
                    self.editing_key(*key, *sym, fx).unwrap_or(Handled::No)
                }
                InputKind::Key { key: Key::Right, at_edge: true, .. } => {
                    if let Some(key) = cx.focus.current.and_then(|k| form_right_target(&self.form, k.elem)) {
                        self.activate(key, fx);
                    }
                    Handled::Yes
                }
                _ => Handled::No,
            },
            _ => Handled::No,
        }
    }
}

/// The table's focus, and while the question is open its two answers alone (a modal traps focus).
impl crate::ui::screen::Focusable<InnerHost> for SeerrPage {
    fn groups(&self, cx: &Cx<'_, InnerHost>, out: &mut Vec<crate::ui::screen::GroupSpec>) {
        if !self.ask.groups(out, cx.measure) {
            crate::ui::screen::Focusable::<InnerHost>::groups(&self.view(), cx, out);
        }
    }
    fn group_of(&self, key: &u32, cx: &Cx<'_, InnerHost>) -> Option<GroupId> {
        self.ask.group_of(*key).unwrap_or_else(|| crate::ui::screen::Focusable::<InnerHost>::group_of(&self.view(), key, cx))
    }
    fn neighbour(&self, key: FocusKey<u32>, dir: crate::ui::screen::Dir, cx: &Cx<'_, InnerHost>) -> crate::ui::screen::Step<u32> {
        self.ask.neighbour(key, dir).unwrap_or_else(|| crate::ui::screen::Focusable::<InnerHost>::neighbour(&self.view(), key, dir, cx))
    }
    fn place(&self, key: &u32, cx: &Cx<'_, InnerHost>, at: crate::ui::screen::At) -> Option<crate::ui::screen::Placed> {
        self.ask.place(*key, cx.measure).unwrap_or_else(|| crate::ui::screen::Focusable::<InnerHost>::place(&self.view(), key, cx, at))
    }
    fn reconcile(&self, want: FocusKey<u32>, cx: &Cx<'_, InnerHost>) -> FocusKey<u32> {
        if let Some(key) = self.ask.reconcile(want) {
            return key;
        }
        if self.ask.owns(want.elem) {
            // the question closed under its own answer: back to the row focus stands on
            return FocusKey { entry: self.entry, elem: self.state.sel.0 };
        }
        crate::ui::screen::Focusable::<InnerHost>::reconcile(&self.view(), want, cx)
    }
    fn seat(&self, g: GroupId, from: crate::ui::screen::Placed, cx: &Cx<'_, InnerHost>) -> FocusKey<u32> {
        self.ask.seat(g, self.entry).unwrap_or_else(|| crate::ui::screen::Focusable::<InnerHost>::seat(&self.view(), g, from, cx))
    }
}

impl Screen<InnerHost> for SeerrPage {
    fn name(&self) -> &'static str { NAME }
    fn state(&self) -> &dyn LogicalState { &self.state }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> { Some(Cow::Borrowed(SettingsCategory::Plugins.title())) }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        crate::ui::screen::Part::<InnerHost>::draw(&mut self.view(), f, Rect::FULL);
        self.ask.draw(f, self.entry);
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
}

#[cfg(test)]
#[path = "seerr_tests.rs"]
mod tests;
