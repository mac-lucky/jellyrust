//! **A Home library list saved to the Jellyfin account** (`SettingsPage::Libraries`, account
//! slice). Library order lists the user's views as Home orders them, and OK on one opens the picker
//! of its place (`PickerKind::LibraryPosition`); Show in My Media (`MyMediaExcludes`), Show in
//! Recently Added (`LatestItemsExcludes`) and Grouped folders (`GroupedFolders`) are one switch per
//! library, saved in place.
//!
//! The lists come from the snapshot the Home page loaded (adopted, or loaded here when there is
//! none): every view with the hidden ones back in, so a library left out of My Media can be shown
//! again, and the server's grouping options for Grouped folders (a grouped library is folded into
//! the combined view and gone from the views). A row's focus key is its position, the documented key
//! of a dynamic list; its identity is the view's id, so a save that reorders nothing keeps the cursor
//! on its library. A switch writes its whole list through the shared transaction ([`Txn`]); BACK is
//! held while that write is in flight, as on a picker, so its receipt always lands on a page that
//! can publish it.
use super::*;
use crate::jf::preferences::Library;

/// The Retry row's focus key: past any view's position.
const RETRY_KEY: u32 = 1 << 20;

pub(crate) const SHAPE: &str = "LibrariesV1{list:u8,selection:u32,busy:bool,status:str,rows:[(str,bool)]}";

#[derive(Clone, Debug, PartialEq, Eq)]
enum LibId { View(String), Retry }
#[derive(Clone, Debug)]
enum LibAction { Open, Toggle(String), Retry }

struct LibState {
    list: LibraryList,
    selected: u32,
    io: Io,
    /// Each row's view id and whether its switch is on (always on for Library order).
    rows: Vec<(String, bool)>,
}
impl LogicalState for LibState {
    fn write(&self, c: &mut Canon) {
        c.u8(self.list as u8).u32(self.selected).bool(self.io.busy).str(&self.io.status);
        c.seq(self.rows.len());
        for (id, on) in &self.rows { c.str(id).bool(*on); }
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("libraries {:?} sel={} busy={} rows={}", self.list, self.selected, self.io.busy, self.rows.len()));
    }
}

impl LibraryList {
    pub(super) fn title(self) -> &'static str {
        use nj_platform::i18n::msg;
        match self {
            Self::Order => msg::settings_account_library_order(),
            Self::MyMedia => msg::settings_account_my_media(),
            Self::Latest => msg::settings_account_latest(),
            Self::Grouped => msg::settings_account_grouped(),
        }
    }
    pub(super) fn detail(self) -> &'static str {
        use nj_platform::i18n::msg;
        match self {
            Self::Order => msg::settings_account_library_order_detail(),
            Self::MyMedia => msg::settings_account_my_media_detail(),
            Self::Latest => msg::settings_account_latest_detail(),
            Self::Grouped => msg::settings_account_grouped_detail(),
        }
    }
    /// The views this list shows, in Home's order (the grouping options in the server's), each
    /// with whether its switch is on.
    fn views(self, p: &AudioPreferences) -> Vec<(Library, bool)> {
        match self {
            Self::Order => p.ordered_libraries().into_iter().map(|l| (l, true)).collect(),
            Self::MyMedia => p.ordered_libraries().into_iter()
                .map(|l| { let on = !p.my_media_excludes.contains(&l.id); (l, on) }).collect(),
            Self::Latest => p.ordered_libraries().into_iter().filter(Library::has_latest)
                .map(|l| { let on = !p.latest_items_excludes.contains(&l.id); (l, on) }).collect(),
            Self::Grouped => p.groupable.iter().cloned()
                .map(|l| { let on = p.grouped_folders.contains(&l.id); (l, on) }).collect(),
        }
    }
    /// The save that flips `id`'s switch: its list with the id taken out, or added at the end.
    fn toggled(self, p: &AudioPreferences, id: &str) -> Option<PreferenceUpdate> {
        let (field, list) = match self {
            Self::Order => return None,
            Self::MyMedia => (AccountField::MyMediaExcludes, &p.my_media_excludes),
            Self::Latest => (AccountField::LatestItemsExcludes, &p.latest_items_excludes),
            Self::Grouped => (AccountField::GroupedFolders, &p.grouped_folders),
        };
        let mut next: Vec<String> = list.iter().filter(|x| *x != id).cloned().collect();
        if next.len() == list.len() { next.push(id.to_string()); }
        Some(PreferenceUpdate::of(field, FieldValue::List(next)))
    }
}

/// The focus key of the Library order row of the view at `position`.
pub(crate) fn library_row_key(position: u8) -> u32 {
    u32::from(position)
}

/// The page's rows as a [`Form`], from plain inputs: one row per view (a door onto its place for
/// Library order, a switch for the others; the name is the server's), then - only after a failed
/// load or save - the Retry button.
fn library_form(list: LibraryList, prefs: Option<&AudioPreferences>, busy: bool, retry: bool) -> Form<LibId, LibAction, SettingsPage> {
    let mut rows = FormSection::new("");
    for (i, (library, on)) in prefs.map(|p| list.views(p)).unwrap_or_default().into_iter().enumerate() {
        let row = Row::new(&library.name).server_label().dim(busy);
        let key = RowKey(library_row_key(i as u8));
        rows = match list {
            LibraryList::Order => rows.item_keyed(LibId::View(library.id), key,
                RowKind::Nav(SettingsPage::Picker(PickerKind::LibraryPosition(i as u8))), LibAction::Open, row),
            _ => rows.item_keyed(LibId::View(library.id.clone()), key, RowKind::Toggle, LibAction::Toggle(library.id), row.toggle(on)),
        };
    }
    let retry = FormSection::new("").visible(retry).item_keyed(LibId::Retry, RowKey(RETRY_KEY), RowKind::Button, LibAction::Retry, retry_row());
    Form::new().section(rows).section(retry)
}

pub(crate) struct LibraryPage {
    entry: EntryId,
    form: FormTable<LibId, LibAction, SettingsPage>,
    state: LibState,
    copy: String,
    txn: Txn,
}

impl LibraryPage {
    pub(crate) fn new(entry: EntryId, list: LibraryList) -> Self {
        let mut s = Self { entry, form: FormTable::new(BAND),
            state: LibState { list, selected: 0, io: Io { busy: false, status: String::new() }, rows: Vec::new() },
            copy: String::new(), txn: Txn::new(true, true) };
        s.rebuild();
        s
    }
    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(Header::new(RouteLayout::panel(), Some(SettingsCategory::Home.title()),
            self.state.list.title(), &self.copy), &self.form.table, GroupId(0), self.entry).keyed(&self.form)
    }
    fn focus(&self, fx: &mut Effects<'_, InnerHost>) {
        fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Screen(ScreenEvent::Enter(Enter::Fresh {
            focus: FocusTarget::Elem(FocusKey { entry: self.entry, elem: self.state.selected }) }))));
    }
    fn start_initial_load(&mut self, fx: &mut Effects<'_, InnerHost>) -> bool {
        if self.txn.request.is_none() && self.txn.snapshot.is_none() && self.txn.pending.is_none() && self.state.io.status.is_empty() {
            self.txn.load(&mut self.state.io, fx);
            true
        } else { false }
    }
    /// Rebuild the rows from the confirmed snapshot, keeping the cursor on its view by identity.
    fn rebuild(&mut self) {
        let prefs = self.txn.prefs();
        self.copy = if self.state.io.status.is_empty() { self.state.list.detail().to_string() } else { self.state.io.status.clone() };
        self.state.rows = prefs.map(|p| self.state.list.views(p)).unwrap_or_default().into_iter().map(|(l, on)| (l.id, on)).collect();
        let retry = !self.state.io.busy && !self.state.io.status.is_empty();
        let keep = self.form.selected_id().cloned();
        super::super::family::style_page_table(&mut self.form.table);
        self.form.table.list_focused = true;
        self.form.set(library_form(self.state.list, prefs, self.state.io.busy, retry), keep.as_ref());
        self.state.selected = self.form.key_at(self.form.table.sel.max(0) as usize).map_or(0, |k| k.0);
    }
    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        if self.state.io.busy { return; }
        match form_activate(&self.form, key, fx) {
            Some(LibAction::Toggle(id)) => {
                let Some(update) = self.txn.prefs().and_then(|p| self.state.list.toggled(p, &id)) else { return };
                self.txn.start_account(&mut self.state.io, Some(update), fx);
            }
            Some(LibAction::Retry) => match self.txn.retry.clone() {
                Some(update) => self.txn.start_account(&mut self.state.io, Some(update), fx),
                None => self.txn.load(&mut self.state.io, fx),
            },
            Some(LibAction::Open) | None => return,
        }
        self.rebuild();
        fx.invalidate(nj_machine::present::Provenance::Input);
    }
    /// A switch's write is in flight: leaving now would orphan its receipt.
    fn writing(&self) -> bool {
        self.txn.saving && matches!(self.txn.pending, Some(Pending::Account(_)))
    }
}

impl Machine<InnerHost> for LibraryPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match ev {
            ScreenEvent::Enter(_) => {
                // a return from a place picker: its save confirmed a new order
                let adopted = self.txn.adopt_shared();
                if self.start_initial_load(fx) || adopted { self.rebuild(); fx.invalidate(nj_machine::present::Provenance::Input); }
                Handled::No
            }
            ScreenEvent::Tick(t) => {
                let started = self.start_initial_load(fx);
                if self.txn.stale() {
                    // Another user signed in under the page: nothing listed here is theirs. Leave;
                    // the page beneath sees the same staleness and reloads.
                    self.txn.snapshot = None; self.txn.pending = None; self.state.io.busy = false;
                    fx.push(Fx::Nav(nj_machine::machine::NavOp::Pop));
                    fx.invalidate(nj_machine::present::Provenance::Input);
                    return Handled::Yes;
                }
                let adopted = self.txn.adopt_shared();
                let had_rows = self.form.table.n_rows() > 0;
                let landed = self.txn.poll(&mut self.state.io, fx) != Landed::Nothing;
                if started || adopted || landed {
                    self.rebuild();
                    if !had_rows && self.form.table.n_rows() > 0 && cx.focus.current.is_none() { self.focus(fx); }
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
            ScreenEvent::Activate(key) => { self.activate(*key, fx); Handled::Yes }
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Right, at_edge: true, .. }, .. }) => {
                if let Some(key) = cx.focus.current.and_then(|k| form_right_target(&self.form, k.elem)) {
                    self.activate(key, fx);
                }
                Handled::Yes
            }
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Back, edge: Edge::Down, .. }, .. }) if self.writing() => Handled::Yes,
            _ => Handled::No,
        }
    }
}

crate::focusable_via_view!(LibraryPage, InnerHost, view);

impl Screen<InnerHost> for LibraryPage {
    fn name(&self) -> &'static str { word::LIBRARY_LIST }
    fn state(&self) -> &dyn LogicalState { &self.state }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(SettingsCategory::Home.title()))
    }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        let mut v = self.view();
        if self.form.table.n_rows() == 0 {
            // loading: the header and its status alone, never the table's empty-list line
            v.header.paint(f.painter, f.measure);
        } else {
            crate::ui::screen::Part::<InnerHost>::draw(&mut v, f, Rect::FULL);
        }
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
}

/// The `(focus key, destination)` of every `Nav` row `list`'s page lists for `prefs`, built by the
/// page's own form builder: the structural navigation test's expectation.
#[cfg(test)]
pub(crate) fn library_nav_items_for_test(list: LibraryList, prefs: &AudioPreferences) -> Vec<(u32, SettingsPage)> {
    let mut form: FormTable<LibId, LibAction, SettingsPage> = FormTable::new(BAND);
    form.set(library_form(list, Some(prefs), false, false), None);
    (0..form.table.n_rows() as usize).filter_map(|i| match form.binding_at(i)?.kind.clone() {
        RowKind::Nav(dest) => Some((form.key_at(i)?.0, dest)),
        _ => None,
    }).collect()
}

#[cfg(test)]
#[path = "libraries_tests.rs"]
mod tests;
