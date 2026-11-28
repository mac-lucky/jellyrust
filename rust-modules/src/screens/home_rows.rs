//! home-rows slice: **the Home page's collection pickers** (`SettingsPage::HomeRows`), Litefin's
//! Trending pickers and its Additional Collections modal (`HomeTab.js`, `CustomCollectionsModal.js`).
//!
//! A Trending page lists None, Auto and Top rated, then the server's collections and playlists by
//! name, the current one checked; a pick is saved and the page returns to Home's settings once it
//! is durable. The Additional collections page is one switch per collection and playlist, each
//! saved in place (the picked list, in pick order, is the Home rows' order). The list is the
//! signed-in server's, read on a worker when the page opens (`PreferenceCmd::HomeCollections`);
//! until it lands the page shows what is stored, so the checked or switched rows never wait on the
//! network. Writes go through `PreferenceCmd::HomeRows` to the local UI preferences.
use std::borrow::Cow;
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::catalog::session::ui_prefs::{CollectionPick, HomeRowsEdit, TrendingCollection};
use crate::catalog::session::UiPrefs;
use crate::ui::form::{Form, FormSection, FormTable, RowKey, RowKind};
use crate::ui::frame::Budget;
use crate::ui::route_screen::RouteLayout;
use crate::ui::screen::{DrawFrame, Enter, FocusSource, FocusTarget, HitSource, RenderStrategy, Screen, ScreenEvent};
use crate::ui::table::Row;
use crate::ui::table_screen::{Header, TableScreen};
use crate::ui::Rect;
use nj_machine::machine::{Canon, Cx, Delivery, Effects, EntryId, FocusKey, Fx, GroupId, Handled, InputEvent, InputKind,
    InstanceId, Key, LogicalState, Machine, MachineId, NavOp};
use nj_platform::i18n::msg;

use super::family::{form_activate, form_focus, form_right_target, HomeRowsList, InnerHost, SettingsCategory, SettingsPage};
use super::registry::{AppFx, PreferenceCmd, BAND};

/// The page's heartbeat word.
pub(crate) const NAME: &str = "homerows";
/// The Retry row's focus key: past any collection's position.
const RETRY_KEY: u32 = 1 << 20;
/// The first collection's focus key on a Trending page, after None, Auto and Top rated.
const FIXED: u32 = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
enum RowId {
    /// A Trending page's None (0), Auto (1) or Top rated (2).
    Fixed(u8),
    /// A collection or playlist, by its id.
    Collection(String),
    Retry,
}

#[derive(Clone, Debug)]
enum Act {
    Pick(TrendingCollection),
    Toggle(CollectionPick),
    Retry,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
    Ready,
    Loading,
    Failed,
    SaveFailed,
}

impl HomeRowsList {
    /// A Trending page: one pick, which leaves the page once saved.
    fn picks_one(self) -> bool {
        self != Self::Collections
    }
    fn title(self) -> &'static str {
        match self {
            Self::TrendingMovies => msg::home_rows_settings_trending_movies(),
            Self::TrendingSeries => msg::home_rows_settings_trending_series(),
            Self::Collections => msg::home_rows_settings_additional(),
        }
    }
    fn detail(self) -> &'static str {
        match self {
            Self::TrendingMovies => msg::home_rows_settings_trending_movies_detail(),
            Self::TrendingSeries => msg::home_rows_settings_trending_series_detail(),
            Self::Collections => msg::home_rows_settings_additional_detail(),
        }
    }
    fn trending(self, p: &UiPrefs) -> Option<&TrendingCollection> {
        match self {
            Self::TrendingMovies => Some(&p.trending_movies),
            Self::TrendingSeries => Some(&p.trending_series),
            Self::Collections => None,
        }
    }
}

/// The collections a page lists: the server's (`listed`, once it answered), with what is stored
/// and not among them after it, so a pick the server no longer lists can still be seen and undone;
/// before the server answers, what is stored alone.
fn shown_collections(list: HomeRowsList, prefs: &UiPrefs, listed: Option<&[CollectionPick]>) -> Vec<CollectionPick> {
    let stored: Vec<CollectionPick> = match list.trending(prefs) {
        Some(TrendingCollection::Collection(pick)) => vec![pick.clone()],
        Some(_) => Vec::new(),
        None => prefs.custom_collections.clone(),
    };
    let mut out: Vec<CollectionPick> = listed.unwrap_or_default().to_vec();
    out.extend(stored.into_iter().filter(|s| !listed.unwrap_or_default().iter().any(|c| c.id == s.id)));
    out
}

/// The page's rows from plain inputs: a Trending page's three options and then its collections,
/// checked by `prefs`; the Additional collections page's switches; then, after a failed load, the
/// Retry button. A collection's name is the server's text.
fn page_form(list: HomeRowsList, prefs: &UiPrefs, listed: Option<&[CollectionPick]>, busy: bool, retry: bool)
    -> Form<RowId, Act, SettingsPage> {
    let mut rows = FormSection::new("");
    let collections = shown_collections(list, prefs, listed);
    match list.trending(prefs) {
        Some(current) => {
            let fixed = [(TrendingCollection::None, msg::home_rows_settings_none()), (TrendingCollection::Auto, msg::home_rows_settings_auto()),
                (TrendingCollection::TopRated, msg::home_rows_settings_top_rated())];
            for (i, (choice, label)) in fixed.into_iter().enumerate() {
                let row = Row::new(label).checked(*current == choice).dim(busy);
                rows = rows.item_keyed(RowId::Fixed(i as u8), RowKey(i as u32), RowKind::Choice, Act::Pick(choice), row);
            }
            for (i, pick) in collections.into_iter().enumerate() {
                let checked = matches!(current, TrendingCollection::Collection(c) if c.id == pick.id);
                let row = Row::new(&pick.name).server_label().checked(checked).dim(busy);
                rows = rows.item_keyed(RowId::Collection(pick.id.clone()), RowKey(FIXED + i as u32), RowKind::Choice,
                    Act::Pick(TrendingCollection::Collection(pick)), row);
            }
        }
        None => {
            for (i, pick) in collections.into_iter().enumerate() {
                let on = prefs.custom_collections.iter().any(|c| c.id == pick.id);
                let row = Row::new(&pick.name).server_label().toggle(on).dim(busy);
                rows = rows.item_keyed(RowId::Collection(pick.id.clone()), RowKey(i as u32), RowKind::Toggle, Act::Toggle(pick), row);
            }
        }
    }
    let retry = FormSection::new("").visible(retry)
        .item_keyed(RowId::Retry, RowKey(RETRY_KEY), RowKind::Button, Act::Retry, super::preferences::retry_row());
    Form::new().section(rows).section(retry)
}

/// The header's line: the page's explanation, or what it is waiting on or why it failed.
fn copy(list: HomeRowsList, status: Status, listed: Option<&[CollectionPick]>) -> &'static str {
    match status {
        Status::Loading => msg::home_rows_settings_loading(),
        Status::Failed => msg::home_rows_settings_failed(),
        Status::SaveFailed => msg::home_rows_settings_save_failed(),
        Status::Ready if listed.is_some_and(<[_]>::is_empty) => msg::home_rows_settings_empty(),
        Status::Ready => list.detail(),
    }
}

/// The list `edit`'s Toggle of `pick` makes of `list`: it taken out, or added at the end.
fn toggled(list: &[CollectionPick], pick: &CollectionPick) -> Vec<CollectionPick> {
    let mut next: Vec<CollectionPick> = list.iter().filter(|c| c.id != pick.id).cloned().collect();
    if next.len() == list.len() {
        next.push(pick.clone());
    }
    next
}

struct State {
    list: HomeRowsList,
    /// The focused row's key.
    selected: u32,
    status: Status,
    busy: bool,
    /// Each row's collection id and whether it is checked or on.
    rows: Vec<(String, bool)>,
}

impl LogicalState for State {
    fn write(&self, c: &mut Canon) {
        c.u8(self.list as u8).u32(self.selected).u8(self.status as u8).bool(self.busy);
        c.seq(self.rows.len());
        for (id, on) in &self.rows {
            c.str(id).bool(*on);
        }
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("home-rows {:?} sel={} status={:?} busy={} rows={}", self.list, self.selected, self.status,
            self.busy, self.rows.len()));
    }
}

pub(crate) struct HomeRowsPage {
    entry: EntryId,
    form: FormTable<RowId, Act, SettingsPage>,
    state: State,
    /// The server's list, once it answered.
    listed: Option<Vec<CollectionPick>>,
    load: Option<Receiver<Option<Vec<CollectionPick>>>>,
    /// A write in flight and the preferences it makes, shown until its receipt lands; a Trending
    /// pick leaves the page on a durable one.
    save: Option<(UiPrefs, Receiver<bool>)>,
    asked: bool,
}

impl HomeRowsPage {
    pub(crate) fn new(entry: EntryId, list: HomeRowsList) -> Self {
        let mut page = Self {
            entry,
            form: FormTable::new(BAND),
            state: State { list, selected: 0, status: Status::Loading, busy: false, rows: Vec::new() },
            listed: None,
            load: None,
            save: None,
            asked: false,
        };
        page.rebuild();
        page.state.selected = page.current_key();
        page
    }

    /// The preferences as the page shows them: the session's, or a write's in flight.
    fn prefs(&self) -> UiPrefs {
        self.save.as_ref().map_or_else(|| crate::catalog::session::peek().ui_prefs.clone(), |(p, _)| p.clone())
    }

    /// The checked row's key on a Trending page (the page opens on it), else the first row's.
    fn current_key(&self) -> u32 {
        let prefs = self.prefs();
        let i = (0..self.form.table.n_rows() as usize).find(|&i| self.form.binding_at(i)
            .is_some_and(|b| matches!(&b.action, Act::Pick(choice) if Some(choice) == self.state.list.trending(&prefs))));
        i.and_then(|i| self.form.key_at(i)).map_or(0, |k| k.0)
    }

    fn rebuild(&mut self) {
        let prefs = self.prefs();
        let retry = self.state.status == Status::Failed;
        let keep = self.form.selected_id().cloned();
        super::family::style_page_table(&mut self.form.table);
        self.form.table.list_focused = true;
        self.form.set(page_form(self.state.list, &prefs, self.listed.as_deref(), self.state.busy, retry), keep.as_ref());
        self.state.rows = (0..self.form.table.n_rows() as usize).filter_map(|i| match &self.form.binding_at(i)?.action {
            Act::Pick(TrendingCollection::Collection(pick)) | Act::Toggle(pick) => Some(pick.id.clone()),
            _ => None,
        }).map(|id| {
            let on = match self.state.list.trending(&prefs) {
                Some(TrendingCollection::Collection(c)) => c.id == id,
                Some(_) => false,
                None => prefs.custom_collections.iter().any(|c| c.id == id),
            };
            (id, on)
        }).collect();
    }

    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(Header::new(RouteLayout::panel(), Some(SettingsCategory::Home.title()), self.state.list.title(),
            copy(self.state.list, self.state.status, self.listed.as_deref())), &self.form.table, GroupId(0), self.entry).keyed(&self.form)
    }

    fn focus(&self, fx: &mut Effects<'_, InnerHost>) {
        fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Screen(ScreenEvent::Enter(Enter::Fresh {
            focus: FocusTarget::Elem(FocusKey { entry: self.entry, elem: self.state.selected }) }))));
    }

    /// Ask for the server's list, once (and again from Retry).
    fn ask(&mut self, fx: &mut Effects<'_, InnerHost>) {
        let (reply, receipt) = std::sync::mpsc::channel();
        self.load = Some(receipt);
        self.asked = true;
        self.state.status = Status::Loading;
        fx.push(Fx::App(AppFx::Preferences(PreferenceCmd::HomeCollections { reply })));
    }

    /// The list's answer landed: true when the page changed.
    fn poll_load(&mut self) -> bool {
        let Some(receipt) = &self.load else { return false };
        let answer = match receipt.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Disconnected) => None,
            Err(TryRecvError::Empty) => return false,
        };
        self.load = None;
        self.state.status = if answer.is_some() { Status::Ready } else { Status::Failed };
        self.listed = answer;
        true
    }

    /// The write's receipt landed: true when the page changed. A durable Trending pick leaves.
    fn poll_save(&mut self, fx: &mut Effects<'_, InnerHost>) -> bool {
        let Some((_, receipt)) = &self.save else { return false };
        let saved = match receipt.try_recv() {
            Ok(saved) => saved,
            Err(TryRecvError::Disconnected) => false,
            Err(TryRecvError::Empty) => return false,
        };
        self.save = None;
        self.state.busy = false;
        if !saved {
            self.state.status = Status::SaveFailed;
        } else if self.state.status == Status::SaveFailed {
            self.state.status = Status::Ready;
        }
        if saved && self.state.list.picks_one() {
            fx.push(Fx::Nav(NavOp::Pop));
        }
        true
    }

    fn write(&mut self, edit: HomeRowsEdit, fx: &mut Effects<'_, InnerHost>) {
        let mut shown = self.prefs();
        edit.clone().apply(&mut shown);
        let (reply, receipt) = std::sync::mpsc::channel();
        self.save = Some((shown, receipt));
        self.state.busy = self.state.list.picks_one();
        fx.push(Fx::App(AppFx::Preferences(PreferenceCmd::HomeRows { edit, reply })));
    }

    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        if self.state.busy {
            return;
        }
        let series = self.state.list == HomeRowsList::TrendingSeries;
        match form_activate(&self.form, key, fx) {
            Some(Act::Pick(choice)) => {
                if self.state.list.trending(&self.prefs()) == Some(&choice) {
                    fx.push(Fx::Nav(NavOp::Pop));
                    return;
                }
                self.write(HomeRowsEdit::Trending { series, choice }, fx);
            }
            // one switch at a time: the next waits for this one's receipt
            Some(Act::Toggle(pick)) if self.save.is_none() => {
                let next = toggled(&self.prefs().custom_collections, &pick);
                self.write(HomeRowsEdit::Collections(next), fx);
            }
            Some(Act::Retry) => self.ask(fx),
            Some(Act::Toggle(_)) | None => return,
        }
        self.rebuild();
        fx.invalidate(nj_machine::present::Provenance::Input);
    }
}

impl Machine<InnerHost> for HomeRowsPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match ev {
            ScreenEvent::Mount => {
                self.focus(fx);
                Handled::Yes
            }
            ScreenEvent::Tick(t) => {
                if !self.asked {
                    self.ask(fx);
                }
                let had_rows = self.form.table.n_rows() > 0;
                if self.poll_load() | self.poll_save(fx) {
                    self.rebuild();
                    if !had_rows && self.form.table.n_rows() > 0 && cx.focus.current.is_none() {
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

crate::focusable_via_view!(HomeRowsPage, InnerHost, view);

impl Screen<InnerHost> for HomeRowsPage {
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
#[path = "home_rows_tests.rs"]
mod tests;
