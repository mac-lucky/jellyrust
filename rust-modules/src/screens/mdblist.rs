//! **Settings > Plugins > MDBList**: the switch, the API key, Test connection and Litefin's display
//! switch for the Home hero. Seerr's page (`screens::seerr`) is the pattern, and this page keeps
//! its rules: the key takes its text from the television's keyboard (OK on the row raises it, OK
//! or the panel closing keeps the draft, BACK leaves without keeping it), it is SECRET (the draft
//! is drawn as dots, a saved key is never shown again, the logical state and the probe carry its
//! length only, and the loop keeps all text typed on this page out of the event log and the
//! recorder, `app::bridge::secret_text_entry`), and it is kept beside the Jellyfin sign-in
//! (`mdblist::store`), never in a preference payload.
//!
//! Test connection runs on a worker (`AppFx::MdbList`) and its answer is the status line under it:
//! the account's daily request limit and use, or why not. The page also tests on opening when
//! MDBList is on, has a key and is not yet checked. Off, or without a key, nothing is dialled.
//!
//! Litefin offers no choice of sources (its server plugin's administrator picks them), so the
//! page has none: every source MDBList answers with is shown, in its order. Litefin's Show Awards
//! Badges is not here: MDBList's API reports no awards (`docs/mdblist.md`).
use std::borrow::Cow;
use std::sync::mpsc::{Receiver, TryRecvError};
use crate::mdblist::store::Stored;
use crate::mdblist::{Account, MdbError};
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
use super::family::{form_activate, form_focus, form_right_target, InnerHost, SettingsCategory, SettingsPage};
use super::registry::{AppFx, BAND};

/// The page's heartbeat word, and how the loop knows this page takes secret text.
pub(crate) const NAME: &str = "mdblist";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum RowId { Enabled, Key, Test, Hero }

impl FormId for RowId {
    fn key(&self) -> RowKey {
        RowKey(match self { RowId::Enabled => 0, RowId::Key => 1, RowId::Test => 2, RowId::Hero => 3 })
    }
}

/// Where the connection check stands.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Check {
    Idle,
    Testing,
    Done(Result<Account, MdbError>),
}

/// One dot per typed character of the key, and the caret.
fn masked(draft: &TextBuffer) -> String {
    let dots = |s: &str| "\u{2022}".repeat(s.chars().count());
    format!("{}|{}", dots(&draft.text()[..draft.caret()]), dots(&draft.text()[draft.caret()..]))
}

/// The status line under Test connection.
pub(super) fn status_line(stored: &Stored, check: &Check) -> String {
    if !stored.enabled {
        return msg::settings_mdblist_status_off().to_owned();
    }
    if stored.api_key.is_empty() {
        return MdbError::NotConfigured.message().to_owned();
    }
    match check {
        Check::Idle => msg::settings_mdblist_status_idle().to_owned(),
        Check::Testing => msg::settings_mdblist_status_testing().to_owned(),
        Check::Done(Err(e)) => e.message().to_owned(),
        // the catalog's arguments come in name order: limit, then used
        Check::Done(Ok(Account { limit: Some(limit), used: Some(used) })) =>
            msg::settings_mdblist_status_usage(*limit, *used).to_string(),
        Check::Done(Ok(_)) => msg::settings_mdblist_status_connected().to_owned(),
    }
}

/// The page's rows from plain inputs: `draft` is the key being typed, if any.
pub(super) fn mdblist_form(stored: &Stored, draft: Option<&TextBuffer>, check: &Check) -> Form<RowId, RowId, SettingsPage> {
    let key = Row::new(msg::settings_mdblist_key());
    let key = match draft {
        Some(draft) => key.detail(masked(draft)).server_detail(),
        None if stored.api_key.is_empty() => key.detail(msg::settings_mdblist_key_detail()),
        None => key.detail(msg::settings_mdblist_key_saved()),
    };
    let section = FormSection::new("")
        .item(RowId::Enabled, RowKind::Toggle, RowId::Enabled,
            Row::new(msg::settings_mdblist_enabled()).detail(msg::settings_mdblist_enabled_detail()).toggle(stored.enabled))
        .item(RowId::Key, RowKind::Button, RowId::Key, key)
        .item(RowId::Test, RowKind::Button, RowId::Test,
            Row::new(msg::settings_mdblist_test()).detail(msg::settings_mdblist_test_detail()).dim(*check == Check::Testing))
        .note(status_line(stored, check));
    let display = FormSection::new(msg::settings_mdblist_display_section())
        .item(RowId::Hero, RowKind::Toggle, RowId::Hero,
            Row::new(msg::settings_mdblist_hero()).detail(msg::settings_mdblist_hero_detail()).toggle(!stored.hero_off));
    Form::new().section(section).section(display)
}

/// The Plugins page's row for MDBList: on or off, and the last check.
pub(crate) struct Card {
    pub(crate) on: bool,
    pub(crate) line: String,
}

impl Card {
    /// The card for the live connection and its last check.
    pub(crate) fn live() -> Self {
        Self::of(&crate::mdblist::store::current(), crate::mdblist::store::last())
    }

    pub(crate) fn of(stored: &Stored, last: Option<Result<Account, MdbError>>) -> Self {
        let line = match last {
            _ if !stored.enabled || stored.api_key.is_empty() => msg::settings_mdblist_card_detail().to_owned(),
            None => msg::settings_mdblist_card_untested().to_owned(),
            Some(Ok(_)) => msg::settings_mdblist_card_connected().to_owned(),
            Some(Err(_)) => msg::settings_mdblist_card_failed().to_owned(),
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
    draft: Option<TextBuffer>,
    check: Check,
}

impl LogicalState for State {
    fn write(&self, w: &mut Canon) {
        w.u32(self.sel.0).bool(self.stored.enabled).u32(self.stored.api_key.len() as u32).bool(self.stored.hero_off);
        match &self.draft {
            None => { w.u8(0); }
            // the key's length and caret, never its text
            Some(draft) => { w.u8(1).u32(draft.text().len() as u32).u32(draft.caret() as u32); }
        }
        w.u8(match &self.check { Check::Idle => 0, Check::Testing => 1, Check::Done(Ok(_)) => 2, Check::Done(Err(_)) => 3 });
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("mdblist sel={} on={} key={} hero={} editing={} check={}", self.sel.0, self.stored.enabled,
            !self.stored.api_key.is_empty(), !self.stored.hero_off, self.draft.is_some(),
            match &self.check { Check::Idle => "idle", Check::Testing => "testing", Check::Done(Ok(_)) => "ok",
                Check::Done(Err(e)) => e.code() }));
    }
}

pub(crate) struct MdbListPage {
    entry: EntryId,
    form: FormTable<RowId, RowId, SettingsPage>,
    state: State,
    test: Option<Receiver<Result<Account, MdbError>>>,
}

impl MdbListPage {
    pub(crate) fn new(entry: EntryId) -> Self {
        let check = crate::mdblist::store::last().map_or(Check::Idle, Check::Done);
        let mut page = Self {
            entry,
            form: FormTable::new(BAND),
            state: State { sel: RowId::Enabled.key(), stored: crate::mdblist::store::current(), draft: None, check },
            test: None,
        };
        page.rebuild();
        page
    }

    fn rebuild(&mut self) {
        let keep = self.form.selected_id().copied().unwrap_or(RowId::Enabled);
        super::family::style_page_table(&mut self.form.table);
        self.form.set(mdblist_form(&self.state.stored, self.state.draft.as_ref(), &self.state.check), Some(&keep));
        self.form.table.list_focused = true;
    }

    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(Header::new(RouteLayout::panel(), Some(SettingsCategory::Plugins.title()),
            msg::settings_mdblist_title(), msg::settings_mdblist_copy()), &self.form.table, GroupId(0), self.entry).keyed(&self.form)
    }

    fn changed(&mut self, fx: &mut Effects<'_, InnerHost>) {
        self.rebuild();
        fx.invalidate(nj_machine::present::Provenance::Input);
    }

    fn keyboard(&self, up: bool, fx: &mut Effects<'_, InnerHost>) {
        fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Keyboard { up }));
    }

    /// Keep `next`: live at once, stored on the storage worker. A new key is untested.
    fn save(&mut self, next: Stored) {
        if next == self.state.stored { return; }
        let same_key = next.enabled == self.state.stored.enabled && next.api_key == self.state.stored.api_key;
        crate::mdblist::store::set(next.clone());
        self.state.stored = next.clone();
        if !same_key {
            self.state.check = Check::Idle;
            self.test = None;
        }
        let _ = nj_base::storage_worker::submit_retained(move || crate::mdblist::store::persist(&next));
    }

    /// Ask for a check. Off or without a key answers at once, with nothing dialled.
    fn test(&mut self, fx: &mut Effects<'_, InnerHost>) {
        if self.test.is_some() { return; }
        if let Err(e) = crate::mdblist::store::connection() {
            self.state.check = Check::Done(Err(e));
            return;
        }
        let (reply, answer) = std::sync::mpsc::channel();
        self.test = Some(answer);
        self.state.check = Check::Testing;
        fx.push(Fx::App(AppFx::MdbList { reply }));
    }

    /// Keep what was typed; a key typed as nothing keeps the saved one.
    fn commit(&mut self, text: String) {
        if !text.is_empty() {
            self.save(Stored { api_key: text, ..self.state.stored.clone() });
        }
    }

    fn take_draft(&mut self, fx: &mut Effects<'_, InnerHost>) -> Option<String> {
        let draft = self.state.draft.take()?;
        self.keyboard(false, fx);
        Some(draft.into_text().trim().to_owned())
    }

    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        let Some(id) = form_activate(&self.form, key, fx) else { return };
        match id {
            RowId::Enabled => self.save(Stored { enabled: !self.state.stored.enabled, ..self.state.stored.clone() }),
            RowId::Hero => self.save(Stored { hero_off: !self.state.stored.hero_off, ..self.state.stored.clone() }),
            RowId::Key => {
                // a key always starts empty: the saved one is never shown
                self.state.draft = Some(TextBuffer::new(String::new(), usize::MAX));
                self.keyboard(true, fx);
            }
            RowId::Test => self.test(fx),
        }
        self.changed(fx);
    }

    fn poll_test(&mut self) -> bool {
        let Some(answer) = &self.test else { return false };
        let outcome = match answer.try_recv() {
            Ok(outcome) => outcome,
            Err(TryRecvError::Disconnected) => Err(MdbError::Unreachable),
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
        if let (Some(edit), Some(draft)) = (edit, &mut self.state.draft) {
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
                if let Some(text) = self.take_draft(fx) { self.commit(text); }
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

impl Machine<InnerHost> for MdbListPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match ev {
            ScreenEvent::Mount => {
                fx.push(Fx::Deliver(
                    MachineId::Instance(InstanceId(0)),
                    Delivery::Screen(ScreenEvent::Enter(Enter::Fresh {
                        focus: FocusTarget::Elem(FocusKey { entry: self.entry, elem: self.state.sel.0 }),
                    })),
                ));
                // on, set up and not yet checked: say how it stands without a press
                if self.state.check == Check::Idle && crate::mdblist::store::connection().is_ok() {
                    self.test(fx);
                    self.rebuild();
                }
                Handled::Yes
            }
            ScreenEvent::Tick(t) => {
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
                    if let Some(draft) = self.state.draft.take() {
                        self.commit(draft.into_text().trim().to_owned());
                        self.changed(fx);
                    }
                    Handled::Yes
                }
                InputKind::SystemKeyboard(true) => {
                    if self.state.draft.is_none() && self.state.sel == RowId::Key.key() {
                        self.state.draft = Some(TextBuffer::new(String::new(), usize::MAX));
                        self.changed(fx);
                    }
                    Handled::Yes
                }
                InputKind::Text(edit) => {
                    if let Some(draft) = &mut self.state.draft {
                        // a key is literal text: no word-prediction replace
                        match edit {
                            TextEdit::Commit(text) => draft.insert(text),
                            other => draft.edit(other),
                        }
                        self.changed(fx);
                    }
                    Handled::Yes
                }
                InputKind::Key { key, sym, edge, .. } if *edge != Edge::Up && self.state.draft.is_some() => {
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

crate::focusable_via_view!(MdbListPage, InnerHost, view);

impl Screen<InnerHost> for MdbListPage {
    fn name(&self) -> &'static str { NAME }
    fn state(&self) -> &dyn LogicalState { &self.state }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> { Some(Cow::Borrowed(SettingsCategory::Plugins.title())) }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        crate::ui::screen::Part::<InnerHost>::draw(&mut self.view(), f, Rect::FULL);
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
}

#[cfg(test)]
#[path = "mdblist_tests.rs"]
mod tests;
