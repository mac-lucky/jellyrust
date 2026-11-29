//! home-layouts slice: **Settings > Home > Home Screen Layout** (`SettingsPage::HomeLayout`),
//! Litefin's Home Screen Layout list (`HomeTab.js` `setupHomeLayoutUI`): every Home row, top first,
//! each with Litefin's three controls, Move up, Move down and its eye (Shown on Home), here a row
//! each under the Home row's own name.
//!
//! The rows are the Hubs store's (`PreferenceCmd::HomeLayoutRows`, answered by the bridge): the
//! profile's layout with the rows it hid, or Home's rows as they stand. Every press edits the list
//! the page shows and writes it whole (`PreferenceCmd::HomeLayout`) for the profile signed in, as
//! Litefin's `saveLayout`; Home follows the session's layout once the write lands, whether or not
//! the page is still open (`app::bridge` `follow_home_layout`). Focus is keyed by the Home row and
//! the control, so a moved row keeps the control that moved it, as Litefin's list refocuses it.
use std::borrow::Cow;
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::catalog::session::HomeLayoutRow;
use crate::catalog_fetch::home_layout::LayoutEntry;
use crate::ui::form::{Form, FormSection, FormTable, RowKey, RowKind};
use crate::ui::frame::Budget;
use crate::ui::route_screen::RouteLayout;
use crate::ui::screen::{DrawFrame, Enter, FocusSource, FocusTarget, HitSource, RenderStrategy, Screen, ScreenEvent};
use crate::ui::table::{Row, Section};
use crate::ui::table_screen::{Header, TableScreen};
use crate::ui::Rect;
use nj_machine::machine::{Canon, Cx, Delivery, Effects, EntryId, FocusKey, Fx, GroupId, Handled, InputEvent, InputKind,
    InstanceId, Key, LogicalState, Machine, MachineId};
use nj_platform::i18n::msg;

use super::family::{form_activate, form_focus, form_right_target, InnerHost, SettingsCategory, SettingsPage};
use super::registry::{AppFx, PreferenceCmd, BAND};

/// The page's heartbeat word.
pub(crate) const NAME: &str = "homelayout";

/// One Home row's control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Act {
    Up = 0,
    Down = 1,
    Shown = 2,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
    Loading,
    Ready,
    SaveFailed,
}

/// A row's control by the Home row's identifier, so focus follows a moved row.
type RowId = (String, Act);

/// The page's rows from plain inputs: one section per Home row, headed by its name (the server's
/// text where it names a library or a collection), with Move up, Move down and Shown on Home. The
/// key of a control is its Home row's place in `keys` (the order the page first met the rows,
/// never reordered) times three plus the control.
fn page_form(entries: &[LayoutEntry], keys: &[String]) -> Form<RowId, Act, SettingsPage> {
    let mut form = Form::new();
    let last = entries.len().saturating_sub(1);
    for (i, e) in entries.iter().enumerate() {
        let base = keys.iter().position(|k| *k == e.id).unwrap_or(keys.len()) as u32 * 3;
        let head = Section::new(e.title.clone()).server_header();
        let mut section = FormSection::from_head(head);
        for (act, row) in [(Act::Up, Row::new(msg::settings_home_layouts_move_up()).dim(i == 0)),
            (Act::Down, Row::new(msg::settings_home_layouts_move_down()).dim(i == last)),
            (Act::Shown, Row::new(msg::settings_home_layouts_shown()).toggle(!e.hidden))] {
            let kind = if act == Act::Shown { RowKind::Toggle } else { RowKind::Button };
            section = section.item_keyed((e.id.clone(), act), RowKey(base + act as u32), kind, act, row);
        }
        form = form.section(section);
    }
    form
}

/// `entries` after `act` on the row `id`: moved one place, or shown or hidden. `None` when the
/// control does nothing there (the top row's Move up, the last row's Move down).
fn edited(entries: &[LayoutEntry], id: &str, act: Act) -> Option<Vec<LayoutEntry>> {
    let i = entries.iter().position(|e| e.id == id)?;
    let mut next = entries.to_vec();
    match act {
        Act::Up if i > 0 => next.swap(i, i - 1),
        Act::Down if i + 1 < next.len() => next.swap(i, i + 1),
        Act::Shown => next[i].hidden = !next[i].hidden,
        Act::Up | Act::Down => return None,
    }
    Some(next)
}

/// The header's line: the page's explanation, or what it is waiting on or why it failed.
fn copy(status: Status, empty: bool) -> &'static str {
    match status {
        Status::Loading => msg::settings_home_layouts_loading(),
        Status::SaveFailed => msg::settings_home_layouts_save_failed(),
        Status::Ready if empty => msg::settings_home_layouts_empty(),
        Status::Ready => msg::settings_home_layouts_layout_detail(),
    }
}

struct State {
    /// The focused control's key.
    selected: u32,
    status: Status,
    entries: Vec<LayoutEntry>,
}

impl LogicalState for State {
    fn write(&self, c: &mut Canon) {
        c.u32(self.selected).u8(self.status as u8);
        c.seq(self.entries.len());
        for e in &self.entries {
            c.str(&e.id).bool(e.hidden);
        }
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("home-layout sel={} status={:?} rows={}", self.selected, self.status, self.entries.len()));
    }
}

pub(crate) struct HomeLayoutPage {
    entry: EntryId,
    form: FormTable<RowId, Act, SettingsPage>,
    state: State,
    /// Every Home row's identifier in the order the page first met it: the focus keys' numbering.
    keys: Vec<String>,
    load: Option<Receiver<Vec<LayoutEntry>>>,
    save: Option<Receiver<bool>>,
    asked: bool,
    /// Seconds since Home's store answered with no rows (it may not have landed yet): the page
    /// asks again every [`ASK_AGAIN_S`] until it has rows.
    empty_s: f32,
}

/// How often a page whose ask found no rows asks again.
const ASK_AGAIN_S: f32 = 0.5;

impl HomeLayoutPage {
    pub(crate) fn new(entry: EntryId) -> Self {
        let mut page = Self {
            entry,
            form: FormTable::new(BAND),
            state: State { selected: 0, status: Status::Loading, entries: Vec::new() },
            keys: Vec::new(),
            load: None,
            save: None,
            asked: false,
            empty_s: 0.0,
        };
        page.rebuild();
        page
    }

    fn rebuild(&mut self) {
        for e in &self.state.entries {
            if !self.keys.contains(&e.id) {
                self.keys.push(e.id.clone());
            }
        }
        let keep = self.form.selected_id().cloned();
        super::family::style_page_table(&mut self.form.table);
        self.form.table.list_focused = true;
        self.form.set(page_form(&self.state.entries, &self.keys), keep.as_ref());
    }

    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(Header::new(RouteLayout::panel(), Some(SettingsCategory::Home.title()), msg::settings_home_layouts_layout(),
            copy(self.state.status, self.state.entries.is_empty())), &self.form.table, GroupId(0), self.entry).keyed(&self.form)
    }

    fn focus(&self, fx: &mut Effects<'_, InnerHost>) {
        fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Screen(ScreenEvent::Enter(Enter::Fresh {
            focus: FocusTarget::Elem(FocusKey { entry: self.entry, elem: self.state.selected }) }))));
    }

    fn ask(&mut self, fx: &mut Effects<'_, InnerHost>) {
        let (reply, receipt) = std::sync::mpsc::channel();
        self.load = Some(receipt);
        self.asked = true;
        fx.push(Fx::App(AppFx::Preferences(PreferenceCmd::HomeLayoutRows { reply })));
    }

    /// The rows landed: true when the page changed (an answer the page already shows, such as
    /// Home still having no rows, changes nothing). The page opens on the first row's first control.
    fn poll_load(&mut self) -> bool {
        let Some(receipt) = &self.load else { return false };
        let entries = match receipt.try_recv() {
            Ok(entries) => entries,
            Err(TryRecvError::Disconnected) => Vec::new(),
            Err(TryRecvError::Empty) => return false,
        };
        self.load = None;
        let changed = entries != self.state.entries || self.state.status != Status::Ready;
        self.state.entries = entries;
        self.state.status = Status::Ready;
        changed
    }

    /// The write's receipt landed: true when the page changed (a failed one says so).
    fn poll_save(&mut self) -> bool {
        let Some(receipt) = &self.save else { return false };
        let saved = match receipt.try_recv() {
            Ok(saved) => saved,
            Err(TryRecvError::Disconnected) => false,
            Err(TryRecvError::Empty) => return false,
        };
        self.save = None;
        let status = if saved { Status::Ready } else { Status::SaveFailed };
        std::mem::replace(&mut self.state.status, status) != status
    }

    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        let Some(act) = form_activate(&self.form, key, fx) else { return };
        let Some(id) = self.form.index_of_key(RowKey(key)).and_then(|i| self.form.id_at(i)).map(|(id, _)| id.clone()) else { return };
        let Some(next) = edited(&self.state.entries, &id, act) else { return };
        self.state.entries = next;
        let rows = self.state.entries.iter().map(|e| HomeLayoutRow { id: e.id.clone(), hidden: e.hidden, ..Default::default() }).collect();
        let (reply, receipt) = std::sync::mpsc::channel();
        // a newer write supersedes the one in flight: the storage worker runs them in order
        self.save = Some(receipt);
        fx.push(Fx::App(AppFx::Preferences(PreferenceCmd::HomeLayout { rows, reply })));
        self.rebuild();
        fx.invalidate(nj_machine::present::Provenance::Input);
    }
}

impl Machine<InnerHost> for HomeLayoutPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match ev {
            ScreenEvent::Mount => {
                self.focus(fx);
                Handled::Yes
            }
            ScreenEvent::Tick(t) => {
                // Home's rows may land after the page opened (a boot straight into it)
                if self.asked && self.load.is_none() && self.state.entries.is_empty() {
                    self.empty_s += t.dt();
                    if self.empty_s >= ASK_AGAIN_S {
                        self.empty_s = 0.0;
                        self.asked = false;
                    }
                }
                if !self.asked {
                    self.ask(fx);
                }
                let had_rows = self.form.table.n_rows() > 0;
                if self.poll_load() | self.poll_save() {
                    self.rebuild();
                    if !had_rows && self.form.table.n_rows() > 0 {
                        self.state.selected = self.form.key_at(0).map_or(0, |k| k.0);
                        self.focus(fx);
                    }
                    fx.invalidate(nj_machine::present::Provenance::Landing(MachineId::Session));
                }
                self.form.table.update(t.dt(), RouteLayout::panel().sectioned_table().h);
                Handled::Yes
            }
            ScreenEvent::FocusMoved { to, .. } => {
                form_focus(&mut self.form, to.elem);
                self.state.selected = self.form.key_at(self.form.table.sel.max(0) as usize).map_or(0, |k| k.0);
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

crate::focusable_via_view!(HomeLayoutPage, InnerHost, view);

impl Screen<InnerHost> for HomeLayoutPage {
    fn name(&self) -> &'static str { NAME }
    fn state(&self) -> &dyn LogicalState { &self.state }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(SettingsCategory::Home.title()))
    }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        let mut v = self.view();
        if self.form.table.n_rows() == 0 {
            // nothing to list yet: the header and its status alone
            v.header.paint(f.painter, f.measure);
        } else {
            crate::ui::screen::Part::<InnerHost>::draw(&mut v, f, Rect::FULL);
        }
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
}

#[cfg(test)]
#[path = "home_layout_tests.rs"]
mod tests;
