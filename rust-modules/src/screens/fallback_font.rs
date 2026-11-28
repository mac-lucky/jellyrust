//! display-misc slice: **Settings > Display > Jellyfin fallback font file**
//! (`SettingsPage::FallbackFont`), Litefin's `jellyfin-fallback-font-select`: None, then the
//! signed-in server's fallback font files by name (`GET /FallbackFont/Fonts`, read on a worker when
//! the page opens, `PreferenceCmd::FallbackFonts`), the current one checked. A pick is saved
//! (`PreferenceCmd::FallbackFont`) and the page returns to Display once it is durable; the text
//! system then fetches the file and draws with it (`jf::fallback_font`). Until the list lands the
//! page shows None and the stored pick, so the checked row never waits on the network.
use std::borrow::Cow;
use std::sync::mpsc::{Receiver, TryRecvError};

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

use super::family::{form_activate, form_focus, form_right_target, InnerHost, SettingsCategory, SettingsPage};
use super::registry::{AppFx, PreferenceCmd, BAND};

/// The page's heartbeat word.
pub(crate) const NAME: &str = "fallbackfont";
/// The Retry row's focus key: past any font's position.
const RETRY_KEY: u32 = 1 << 20;

#[derive(Clone, Debug, PartialEq, Eq)]
enum RowId {
    /// A font by name; `""` is None.
    Font(String),
    Retry,
}

#[derive(Clone, Debug)]
enum Act {
    Pick(String),
    Retry,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Status {
    Ready,
    Loading,
    Failed,
    SaveFailed,
}

/// The names the page lists after None: the server's (once it answered), with the stored pick
/// after them when the server no longer lists it, so it can still be seen and undone.
fn shown(stored: &str, listed: Option<&[String]>) -> Vec<String> {
    let mut out = listed.unwrap_or_default().to_vec();
    if !stored.is_empty() && !out.iter().any(|n| n == stored) {
        out.push(stored.to_owned());
    }
    out
}

/// The page's rows from plain inputs: None, the fonts (a name is the server's text), the one
/// `stored` names checked, then after a failed load the Retry button.
fn page_form(stored: &str, listed: Option<&[String]>, busy: bool, retry: bool) -> Form<RowId, Act, SettingsPage> {
    let none = Row::new(msg::settings_display_misc_none()).checked(stored.is_empty()).dim(busy);
    let mut rows = FormSection::new("").item_keyed(RowId::Font(String::new()), RowKey(0), RowKind::Choice, Act::Pick(String::new()), none);
    for (i, name) in shown(stored, listed).into_iter().enumerate() {
        let row = Row::new(&name).server_label().checked(name == stored).dim(busy);
        rows = rows.item_keyed(RowId::Font(name.clone()), RowKey(1 + i as u32), RowKind::Choice, Act::Pick(name), row);
    }
    let retry = FormSection::new("").visible(retry)
        .item_keyed(RowId::Retry, RowKey(RETRY_KEY), RowKind::Button, Act::Retry, super::preferences::retry_row());
    Form::new().section(rows).section(retry)
}

/// The header's line: the row's explanation, or what the page waits on or why it failed.
fn copy(status: Status, listed: Option<&[String]>) -> &'static str {
    match status {
        Status::Loading => msg::settings_display_misc_font_loading(),
        Status::Failed => msg::settings_display_misc_font_failed(),
        Status::SaveFailed => msg::settings_display_misc_font_save_failed(),
        Status::Ready if listed.is_some_and(<[_]>::is_empty) => msg::settings_display_misc_font_empty(),
        Status::Ready => msg::settings_display_misc_font_detail(),
    }
}

struct State {
    /// The focused row's key.
    selected: u32,
    status: Status,
    busy: bool,
    /// The checked font (`""`: None) and how many fonts the page lists.
    checked: String,
    fonts: usize,
}

impl LogicalState for State {
    fn write(&self, c: &mut Canon) {
        c.u32(self.selected).u8(self.status as u8).bool(self.busy).str(&self.checked).u32(self.fonts as u32);
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("fallback-font sel={} status={:?} busy={} checked={} fonts={}", self.selected, self.status,
            self.busy, !self.checked.is_empty(), self.fonts));
    }
}

pub(crate) struct FallbackFontPage {
    entry: EntryId,
    form: FormTable<RowId, Act, SettingsPage>,
    state: State,
    /// The server's list, once it answered.
    listed: Option<Vec<String>>,
    load: Option<Receiver<Option<Vec<String>>>>,
    /// A write in flight and the pick it makes, shown until its receipt lands.
    save: Option<(String, Receiver<bool>)>,
    asked: bool,
}

impl FallbackFontPage {
    pub(crate) fn new(entry: EntryId) -> Self {
        let mut page = Self {
            entry,
            form: FormTable::new(BAND),
            state: State { selected: 0, status: Status::Loading, busy: false, checked: String::new(), fonts: 0 },
            listed: None,
            load: None,
            save: None,
            asked: false,
        };
        page.rebuild();
        page.state.selected = page.current_key();
        page
    }

    /// The pick as the page shows it: the session's, or a write's in flight.
    fn stored(&self) -> String {
        self.save.as_ref().map_or_else(|| crate::catalog::session::peek().ui_prefs.fallback_font.clone(), |(n, _)| n.clone())
    }

    /// The checked row's key (the page opens on it).
    fn current_key(&self) -> u32 {
        let stored = self.stored();
        (0..self.form.table.n_rows() as usize)
            .find(|&i| self.form.binding_at(i).is_some_and(|b| matches!(&b.action, Act::Pick(n) if *n == stored)))
            .and_then(|i| self.form.key_at(i)).map_or(0, |k| k.0)
    }

    fn rebuild(&mut self) {
        let stored = self.stored();
        let keep = self.form.selected_id().cloned();
        super::family::style_page_table(&mut self.form.table);
        self.form.table.list_focused = true;
        self.form.set(page_form(&stored, self.listed.as_deref(), self.state.busy, self.state.status == Status::Failed), keep.as_ref());
        self.state.fonts = shown(&stored, self.listed.as_deref()).len();
        self.state.checked = stored;
    }

    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(Header::new(RouteLayout::panel(), Some(SettingsCategory::Display.title()), msg::settings_display_misc_font(),
            copy(self.state.status, self.listed.as_deref())), &self.form.table, GroupId(0), self.entry).keyed(&self.form)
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
        fx.push(Fx::App(AppFx::Preferences(PreferenceCmd::FallbackFonts { reply })));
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

    /// The write's receipt landed: true when the page changed. A durable pick leaves the page.
    fn poll_save(&mut self, fx: &mut Effects<'_, InnerHost>) -> bool {
        let Some((_, receipt)) = &self.save else { return false };
        let saved = match receipt.try_recv() {
            Ok(saved) => saved,
            Err(TryRecvError::Disconnected) => false,
            Err(TryRecvError::Empty) => return false,
        };
        self.save = None;
        self.state.busy = false;
        if saved {
            fx.push(Fx::Nav(NavOp::Pop));
        } else {
            self.state.status = Status::SaveFailed;
        }
        true
    }

    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        if self.state.busy {
            return;
        }
        match form_activate(&self.form, key, fx) {
            Some(Act::Pick(name)) if name == self.stored() => {
                fx.push(Fx::Nav(NavOp::Pop));
                return;
            }
            Some(Act::Pick(name)) => {
                let (reply, receipt) = std::sync::mpsc::channel();
                self.save = Some((name.clone(), receipt));
                self.state.busy = true;
                fx.push(Fx::App(AppFx::Preferences(PreferenceCmd::FallbackFont { name, reply })));
            }
            Some(Act::Retry) => self.ask(fx),
            None => return,
        }
        self.rebuild();
        fx.invalidate(nj_machine::present::Provenance::Input);
    }
}

impl Machine<InnerHost> for FallbackFontPage {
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
                if self.poll_load() | self.poll_save(fx) {
                    self.rebuild();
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

crate::focusable_via_view!(FallbackFontPage, InnerHost, view);

impl Screen<InnerHost> for FallbackFontPage {
    fn name(&self) -> &'static str { NAME }
    fn state(&self) -> &dyn LogicalState { &self.state }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(SettingsCategory::Display.title()))
    }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        let mut v = self.view();
        crate::ui::screen::Part::<InnerHost>::draw(&mut v, f, Rect::FULL);
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nj_platform::i18n::{language_on_this_thread_for_test, SHIPPED};

    fn rows_of(stored: &str, listed: Option<&[String]>, retry: bool) -> FormTable<RowId, Act, SettingsPage> {
        let mut form = FormTable::new(BAND);
        super::super::family::style_page_table(&mut form.table);
        form.set(page_form(stored, listed, false, retry), None);
        form
    }

    fn labels(form: &FormTable<RowId, Act, SettingsPage>) -> Vec<(String, bool)> {
        form.table.sections.iter().flat_map(|s| s.rows.iter()).map(|r| (r.label.clone(), r.checked)).collect()
    }

    /// None and the server's fonts in its order, the stored one checked (and listed after them
    /// when the server no longer has it); Retry only after a failed load.
    #[test]
    fn the_page_lists_none_then_the_servers_fonts() {
        let _language = language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let listed = vec!["Ayuthaya.ttf".to_string(), "NotoSansThai.otf".to_string()];
        assert_eq!(labels(&rows_of("", Some(&listed), false)),
            [("None".into(), true), ("Ayuthaya.ttf".into(), false), ("NotoSansThai.otf".into(), false)]);
        assert_eq!(labels(&rows_of("Old.ttf", Some(&listed), false))[1..],
            [("Ayuthaya.ttf".into(), false), ("NotoSansThai.otf".into(), false), ("Old.ttf".into(), true)]);
        assert_eq!(labels(&rows_of("Old.ttf", None, false)), [("None".into(), false), ("Old.ttf".into(), true)],
            "before the list lands, the stored pick");
        assert_eq!(labels(&rows_of("", None, true)).len(), 2, "None and Retry");
        assert_eq!(copy(Status::Ready, Some(&[])), msg::settings_display_misc_font_empty());
    }

    /// Every row and header line fits in every shipped language.
    #[test]
    fn the_fallback_font_page_fits_in_every_language() {
        let _g = nj_base::testlock::serial();
        let mut out = Vec::new();
        let w = RouteLayout::panel().sectioned_table().w;
        let listed = ["NotoSansThai-Regular.ttf".to_string(), "Ayuthaya.ttf".to_string()];
        for language in SHIPPED {
            let _language = language_on_this_thread_for_test(language);
            let tag = language.tag();
            for (stored, listed, retry) in [("", None, false), ("Ayuthaya.ttf", Some(&listed[..]), false), ("", None, true)] {
                out.extend(rows_of(stored, listed, retry).table.app_fit_failures(w, &format!("{tag} fonts")));
            }
            for status in [Status::Ready, Status::Loading, Status::Failed, Status::SaveFailed] {
                let line = copy(status, Some(&[]));
                if RouteLayout::panel_subtitle(line).with_measure(&nj_base::fontcov::advances::ShippedMeasure)
                    .truncates(RouteLayout::panel().narrative.w) {
                    out.push(format!("{tag}: {line:?} is cut"));
                }
            }
        }
        crate::ui::table::assert_no_fit_failures(&out);
    }
}
