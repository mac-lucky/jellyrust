//! subtitle-features slice: **Favorite Languages** (`SettingsPage::FavoriteLanguages`), Litefin's
//! Favorite Languages modal on the Display page: one switch per language of the server's culture
//! list (the list the account's language pickers offer, loaded through the shared transaction,
//! [`Txn`]), saved on this television in the order they were switched on
//! (`UiPrefs::favorite_languages`, `PreferenceCmd::FavoriteLanguages`). While it is not empty, the
//! language pickers and the player's Audio and Secondary subtitles lists show only the favourites
//! (and the checked entry) behind a Show all row, as Litefin's do (`metadata::favorites_view`). A switch is saved in place;
//! the next waits for its receipt, and BACK is held while one is in flight.
use super::*;
use crate::jf::preferences::Culture;

/// The page's heartbeat word.
pub(crate) const NAME: &str = "favlangs";
/// The Retry row's focus key: past any language's position.
const RETRY_KEY: u32 = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
enum LangId { Language(String), Retry }
#[derive(Clone, Debug)]
enum LangAct { Toggle(String), Retry }

struct LangState {
    selected: u32,
    io: Io,
    /// Each row's culture code and whether its switch is on.
    rows: Vec<(String, bool)>,
}
impl LogicalState for LangState {
    fn write(&self, c: &mut Canon) {
        c.u32(self.selected).bool(self.io.busy).str(&self.io.status);
        c.seq(self.rows.len());
        for (code, on) in &self.rows { c.str(code).bool(*on); }
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("favorite-languages sel={} busy={} rows={}", self.selected, self.io.busy, self.rows.len()));
    }
}

/// The favourites a switch on `code` makes of `favorites`: it taken out, or added at the end.
pub(super) fn toggled(favorites: &[String], code: &str) -> Vec<String> {
    let mut next: Vec<String> = favorites.iter().filter(|c| *c != code).cloned().collect();
    if next.len() == favorites.len() {
        next.push(code.to_string());
    }
    next
}

/// The page's rows from plain inputs: one switch per culture (its name is the server's), on for a
/// favourite, then - only after a failed load or save - the Retry button. A favourite the server no
/// longer lists keeps a row (its code), so it can be switched off.
fn lang_form(cultures: &[Culture], favorites: &[String], busy: bool, retry: bool) -> Form<LangId, LangAct, SettingsPage> {
    let mut rows = FormSection::new("");
    let missing = favorites.iter().filter(|f| !cultures.iter().any(|c| c.code == **f))
        .map(|f| Culture { code: f.clone(), name: f.clone() });
    let listed: Vec<Culture> = cultures.iter().cloned().chain(missing).collect();
    for (i, culture) in listed.into_iter().enumerate() {
        let on = favorites.contains(&culture.code);
        let row = Row::new(&culture.name).server_label().toggle(on).dim(busy);
        rows = rows.item_keyed(LangId::Language(culture.code.clone()), RowKey(i as u32), RowKind::Toggle, LangAct::Toggle(culture.code), row);
    }
    let retry = FormSection::new("").visible(retry).item_keyed(LangId::Retry, RowKey(RETRY_KEY), RowKind::Button, LangAct::Retry, retry_row());
    Form::new().section(rows).section(retry)
}

pub(crate) struct FavoriteLanguagesPage {
    entry: EntryId,
    form: FormTable<LangId, LangAct, SettingsPage>,
    state: LangState,
    copy: String,
    txn: Txn,
    /// The favourites a save in flight writes, shown until its receipt lands.
    saving: Option<Vec<String>>,
}

impl FavoriteLanguagesPage {
    pub(crate) fn new(entry: EntryId) -> Self {
        let mut s = Self { entry, form: FormTable::new(BAND),
            state: LangState { selected: 0, io: Io { busy: false, status: String::new() }, rows: Vec::new() },
            copy: String::new(), txn: Txn::new(true, false), saving: None };
        s.rebuild();
        s
    }
    /// The favourites as the page shows them: a save's in flight, else the stored ones.
    fn favorites(&self) -> Vec<String> {
        self.saving.clone().unwrap_or_else(|| crate::catalog::session::peek().ui_prefs.favorite_languages.clone())
    }
    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(Header::new(RouteLayout::panel(), Some(SettingsCategory::Display.title()),
            nj_platform::i18n::msg::settings_subtitle_features_favorite_languages(), &self.copy), &self.form.table, GroupId(0), self.entry)
            .keyed(&self.form)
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
    /// Rebuild the rows, keeping the cursor on its language by identity.
    fn rebuild(&mut self) {
        let favorites = self.favorites();
        let cultures = self.txn.prefs().map(|p| p.cultures.as_slice()).unwrap_or_default();
        self.copy = if self.state.io.status.is_empty() {
            nj_platform::i18n::msg::settings_subtitle_features_favorite_languages_detail().to_string()
        } else { self.state.io.status.clone() };
        let retry = !self.state.io.busy && !self.state.io.status.is_empty();
        let keep = self.form.selected_id().cloned();
        super::super::family::style_page_table(&mut self.form.table);
        self.form.table.list_focused = true;
        let busy = self.state.io.busy && self.saving.is_none();
        self.form.set(lang_form(cultures, &favorites, busy, retry), keep.as_ref());
        self.state.rows = (0..self.form.table.n_rows() as usize).filter_map(|i| match &self.form.binding_at(i)?.action {
            LangAct::Toggle(code) => Some((code.clone(), favorites.contains(code))),
            LangAct::Retry => None,
        }).collect();
        self.state.selected = self.form.key_at(self.form.table.sel.max(0) as usize).map_or(0, |k| k.0);
    }
    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        if self.state.io.busy { return; }
        match form_activate(&self.form, key, fx) {
            Some(LangAct::Toggle(code)) => {
                let next = toggled(&self.favorites(), &code);
                self.saving = Some(next.clone());
                self.txn.save_local(&mut self.state.io, Value::Favorites(next), fx);
            }
            Some(LangAct::Retry) => self.txn.load(&mut self.state.io, fx),
            None => return,
        }
        self.rebuild();
        fx.invalidate(nj_machine::present::Provenance::Input);
    }
}

impl Machine<InnerHost> for FavoriteLanguagesPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match ev {
            ScreenEvent::Enter(_) => {
                let adopted = self.txn.adopt_shared();
                if self.start_initial_load(fx) || adopted { self.rebuild(); fx.invalidate(nj_machine::present::Provenance::Input); }
                Handled::No
            }
            ScreenEvent::Tick(t) => {
                let started = self.start_initial_load(fx);
                if self.txn.stale() {
                    // another user signed in under the page: reload their server's list
                    self.txn.recover_stale(&mut self.state.io, fx);
                }
                let adopted = self.txn.adopt_shared();
                let had_rows = self.form.table.n_rows() > 0;
                let landed = self.txn.poll(&mut self.state.io, fx);
                if landed != Landed::Nothing {
                    self.saving = None;
                }
                if started || adopted || landed != Landed::Nothing {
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
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Back, edge: Edge::Down, .. }, .. }) if self.saving.is_some() => Handled::Yes,
            _ => Handled::No,
        }
    }
}

crate::focusable_via_view!(FavoriteLanguagesPage, InnerHost, view);

impl Screen<InnerHost> for FavoriteLanguagesPage {
    fn name(&self) -> &'static str { NAME }
    fn state(&self) -> &dyn LogicalState { &self.state }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(SettingsCategory::Display.title()))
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

/// The page's app-owned fit findings for `cultures` (the server's names are not the app's), for
/// the fit test across every shipped language.
#[cfg(test)]
pub(super) fn fit_failures_for_test(cultures: &[Culture], favorites: &[String], tag: &str) -> Vec<String> {
    let mut form: FormTable<LangId, LangAct, SettingsPage> = FormTable::new(BAND);
    super::super::family::style_page_table(&mut form.table);
    form.set(lang_form(cultures, favorites, false, true), None);
    form.table.app_fit_failures(RouteLayout::panel().sectioned_table().w, tag)
}

#[cfg(test)]
#[path = "favorite_languages_tests.rs"]
mod tests;
