//! connection-features slice: the two Settings pages of Litefin's connection features.
//!
//! * **Settings > Display > Server MAC Address** ([`WolMacPage`]): the address Wake-on-LAN's
//!   magic packet goes to (`jf::wol`). The four switches beside it are ordinary rows
//!   (`ui_pref_rows`); this page is the one value no option list can hold.
//! * **Settings > Account > Reverse Proxy Headers** ([`ProxyHeadersPage`], Litefin's Configure
//!   Headers dialog): the extra request headers of the server signed in to, or, opened alone from
//!   the sign-in page's Proxy Headers with nobody signed in (no category list, no rail), of the
//!   address typed there (a gateway refuses the first request without them; the sign-in's lookup
//!   sends them to each address it tries for it and keeps them with the one that answers),
//!   kept with that server's record
//!   (`jf::store::ServerHeaders`) and sent with every request to it alone
//!   (`nj_net::net::proxy_headers`). Litefin's two presets add the header names a Cloudflare Zero
//!   Trust or a Pangolin gateway expects. A value may be a secret: it is drawn as dots while it is
//!   typed, never shown once saved, absent from the logical state and the probe, and every text
//!   typed on the page stays out of the event log and the recorder
//!   (`app::bridge::secret_text_entry`).
//!
//! Both take their text from the television's keyboard the way MDBList's key does
//! (`screens::mdblist`): OK on a row raises it, OK or the panel closing keeps the draft, BACK
//! leaves without keeping it, and Up or Down leaves the row. Each change is kept at once: the
//! address through the local UI preferences, the headers live for the transports and stored on
//! the storage worker (Litefin's dialog has Save and Cancel; JellyRust's Settings pages keep a
//! change as it is made).
use std::borrow::Cow;
use crate::jf::store::ProxyHeader;
use crate::ui::form::{Form, FormId, FormSection, FormTable, RowKey, RowKind};
use crate::ui::frame::Budget;
use crate::ui::route_screen::RouteLayout;
use crate::ui::screen::{DrawFrame, Enter, FocusSource, FocusTarget, HitSource, RenderStrategy, Screen, ScreenEvent};
use crate::ui::table::Row;
use crate::ui::table_screen::{Header, TableScreen};
use crate::ui::text_buffer::TextBuffer;
use crate::ui::Rect;
use nj_machine::machine::{Canon, Cx, Delivery, Edge, Effects, EntryId, FocusKey, Fx, GroupId, Handled, InputEvent, InputKind,
    InstanceId, Key, LogicalState, Machine, MachineId, TextEdit};
use nj_platform::i18n::msg;
use super::family::{form_activate, form_focus, form_right_target, InnerHost, SettingsCategory, SettingsPage};
use super::registry::BAND;

/// The MAC page's heartbeat word.
pub(crate) const MAC_NAME: &str = "wol-mac";
/// The headers page's heartbeat word, and how the loop knows this page takes secret text.
pub(crate) const HEADERS_NAME: &str = "proxy-headers";

/// At most this many headers per server.
pub(super) const MAX_HEADERS: usize = 16;

/// The draft with its caret, as a row shows text being typed.
fn caret_text(draft: &TextBuffer) -> String {
    format!("{}|{}", &draft.text()[..draft.caret()], &draft.text()[draft.caret()..])
}

/// One dot per typed character, and the caret.
fn masked(draft: &TextBuffer) -> String {
    let dots = |s: &str| "\u{2022}".repeat(s.chars().count());
    format!("{}|{}", dots(&draft.text()[..draft.caret()]), dots(&draft.text()[draft.caret()..]))
}

/// What a key did while the keyboard is up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Typed {
    Edited,
    /// BACK: leave without keeping.
    Cancel,
    /// OK: keep.
    Commit,
    /// Up or Down: leave the row, without keeping; the key still moves focus.
    Leave,
    /// A key this page has no use for.
    Ignored,
}

fn typed_key(draft: &mut TextBuffer, key: Key, sym: u32) -> Typed {
    let edit = match (key, sym) {
        (Key::Left, _) => Some(TextEdit::Left),
        (Key::Right, _) => Some(TextEdit::Right),
        (_, crate::ui::consts::SDLK_BACKSPACE) => Some(TextEdit::Backspace),
        (_, crate::ui::consts::SDLK_CLEAR) => Some(TextEdit::Clear),
        _ => None,
    };
    if let Some(edit) = edit {
        draft.edit(&edit);
        return Typed::Edited;
    }
    match key {
        Key::Back => Typed::Cancel,
        Key::Ok => Typed::Commit,
        Key::Up | Key::Down => Typed::Leave,
        _ => Typed::Ignored,
    }
}

/// Literal text: no word-prediction replace.
fn apply_text(draft: &mut TextBuffer, edit: &TextEdit) {
    match edit {
        TextEdit::Commit(text) => draft.insert(text),
        other => draft.edit(other),
    }
}

fn keyboard(up: bool, fx: &mut Effects<'_, InnerHost>) {
    fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Keyboard { up }));
}

fn mount(entry: EntryId, sel: RowKey, fx: &mut Effects<'_, InnerHost>) {
    fx.push(Fx::Deliver(
        MachineId::Instance(InstanceId(0)),
        Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::Elem(FocusKey { entry, elem: sel.0 }) })),
    ));
}

// ---- Server MAC Address -----------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum MacRow {
    Address,
    Clear,
}

impl FormId for MacRow {
    fn key(&self) -> RowKey {
        RowKey(match self {
            MacRow::Address => 0,
            MacRow::Clear => 1,
        })
    }
}

/// The page's rows from plain inputs: the saved address (`""` for none), the draft being typed,
/// and whether the last entry was refused.
pub(super) fn mac_form(saved: &str, draft: Option<&TextBuffer>, refused: bool) -> Form<MacRow, MacRow, SettingsPage> {
    let row = Row::new(msg::connection_wol_mac_field());
    let row = match draft {
        Some(draft) => row.detail(caret_text(draft)).server_detail(),
        None if saved.is_empty() => row.detail(msg::connection_wol_mac_field_detail()).value(msg::connection_wol_mac_none()),
        None => row.detail(msg::connection_wol_mac_field_detail()).value(saved),
    };
    let mut section = FormSection::new("")
        .item(MacRow::Address, RowKind::Button, MacRow::Address, row)
        .item_if(!saved.is_empty(), MacRow::Clear, RowKind::Button, MacRow::Clear,
            Row::new(msg::connection_wol_mac_clear()).detail(msg::connection_wol_mac_clear_detail()));
    if refused {
        section = section.note(msg::connection_wol_mac_invalid());
    }
    Form::new().section(section)
}

struct MacState {
    sel: RowKey,
    saved: String,
    draft: Option<TextBuffer>,
    refused: bool,
}

impl LogicalState for MacState {
    fn write(&self, w: &mut Canon) {
        w.u32(self.sel.0).str(&self.saved).bool(self.refused);
        match &self.draft {
            None => {
                w.u8(0);
            }
            Some(draft) => {
                w.u8(1).str(draft.text()).u32(draft.caret() as u32);
            }
        }
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("wol-mac sel={} set={} editing={} refused={}", self.sel.0, !self.saved.is_empty(), self.draft.is_some(),
            self.refused));
    }
}

/// Settings > Display > Server MAC Address.
pub(crate) struct WolMacPage {
    entry: EntryId,
    form: FormTable<MacRow, MacRow, SettingsPage>,
    state: MacState,
}

impl WolMacPage {
    pub(crate) fn new(entry: EntryId) -> Self {
        let saved = crate::catalog::session::peek().ui_prefs.wol_mac.clone();
        let mut page = Self {
            entry,
            form: FormTable::new(BAND),
            state: MacState { sel: MacRow::Address.key(), saved, draft: None, refused: false },
        };
        page.rebuild();
        page
    }

    fn rebuild(&mut self) {
        let keep = self.form.selected_id().copied().unwrap_or(MacRow::Address);
        super::family::style_page_table(&mut self.form.table);
        self.form.set(mac_form(&self.state.saved, self.state.draft.as_ref(), self.state.refused), Some(&keep));
        self.form.table.list_focused = true;
    }

    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(Header::new(RouteLayout::panel(), Some(SettingsCategory::Display.title()), msg::connection_wol_mac(),
            msg::connection_wol_mac_copy()), &self.form.table, GroupId(0), self.entry).keyed(&self.form)
    }

    fn changed(&mut self, fx: &mut Effects<'_, InnerHost>) {
        self.rebuild();
        fx.invalidate(nj_machine::present::Provenance::Input);
    }

    /// Keep `mac` (`""` clears it): shown at once, stored on the storage worker.
    fn save(&mut self, mac: String) {
        self.state.saved = mac.clone();
        let _ = nj_base::storage_worker::submit_retained(move || {
            let _ = crate::catalog::session::ui_prefs::save(|p| p.wol_mac = mac);
        });
    }

    /// Keep what was typed when it is an address, in the canonical spelling; nothing typed keeps
    /// the saved one.
    fn commit(&mut self, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        match crate::jf::wol::Mac::parse(text) {
            Some(mac) => {
                self.state.refused = false;
                self.save(mac.to_string());
            }
            None => self.state.refused = true,
        }
    }

    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        let Some(id) = form_activate(&self.form, key, fx) else { return };
        match id {
            MacRow::Address => {
                let saved = self.state.saved.clone();
                self.state.draft = Some(TextBuffer::new(saved, usize::MAX));
                keyboard(true, fx);
            }
            MacRow::Clear => {
                self.state.refused = false;
                self.save(String::new());
            }
        }
        self.changed(fx);
    }

    fn take_draft(&mut self, fx: &mut Effects<'_, InnerHost>) -> Option<String> {
        let draft = self.state.draft.take()?;
        keyboard(false, fx);
        Some(draft.into_text())
    }
}

impl Machine<InnerHost> for WolMacPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match ev {
            ScreenEvent::Mount => {
                mount(self.entry, self.state.sel, fx);
                Handled::Yes
            }
            ScreenEvent::Tick(t) => {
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
            ScreenEvent::WillLeave(_) => {
                self.take_draft(fx);
                Handled::No
            }
            ScreenEvent::Input(InputEvent { kind, .. }) => match kind {
                // The panel closed by its own hand: its Enter is the only way some firmwares say
                // done, so this keeps the draft. BACK has already taken it by the time it arrives.
                InputKind::SystemKeyboard(false) => {
                    if let Some(draft) = self.state.draft.take() {
                        self.commit(draft.text());
                        self.changed(fx);
                    }
                    Handled::Yes
                }
                InputKind::SystemKeyboard(true) => {
                    if self.state.draft.is_none() && self.state.sel == MacRow::Address.key() {
                        self.state.draft = Some(TextBuffer::new(self.state.saved.clone(), usize::MAX));
                        self.changed(fx);
                    }
                    Handled::Yes
                }
                InputKind::Text(edit) => {
                    if let Some(draft) = &mut self.state.draft {
                        apply_text(draft, edit);
                        self.changed(fx);
                    }
                    Handled::Yes
                }
                InputKind::Key { key, sym, edge, .. } if *edge != Edge::Up && self.state.draft.is_some() => {
                    let typed = self.state.draft.as_mut().map_or(Typed::Ignored, |d| typed_key(d, *key, *sym));
                    match typed {
                        Typed::Edited => {}
                        Typed::Cancel | Typed::Leave => {
                            self.take_draft(fx);
                        }
                        Typed::Commit => {
                            if let Some(text) = self.take_draft(fx) {
                                self.commit(&text);
                            }
                        }
                        Typed::Ignored => return Handled::No,
                    }
                    self.changed(fx);
                    if typed == Typed::Leave { Handled::No } else { Handled::Yes }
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

crate::focusable_via_view!(WolMacPage, InnerHost, view);

impl Screen<InnerHost> for WolMacPage {
    fn name(&self) -> &'static str {
        MAC_NAME
    }
    fn state(&self) -> &dyn LogicalState {
        &self.state
    }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(SettingsCategory::Display.title()))
    }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        crate::ui::screen::Part::<InnerHost>::draw(&mut self.view(), f, Rect::FULL);
    }
    fn render(&self) -> RenderStrategy {
        RenderStrategy::Page
    }
    fn focus_source(&self) -> FocusSource {
        FocusSource::Engine
    }
    fn hit_source(&self) -> HitSource {
        HitSource::Engine
    }
}

// ---- Reverse Proxy Headers --------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum HeaderRow {
    Add,
    Cloudflare,
    Pangolin,
    Name(u8),
    Value(u8),
    Enabled(u8),
    Remove(u8),
}

impl FormId for HeaderRow {
    fn key(&self) -> RowKey {
        let at = |i: &u8, n: u32| 16 + u32::from(*i) * 4 + n;
        RowKey(match self {
            HeaderRow::Add => 0,
            HeaderRow::Cloudflare => 1,
            HeaderRow::Pangolin => 2,
            HeaderRow::Name(i) => at(i, 0),
            HeaderRow::Value(i) => at(i, 1),
            HeaderRow::Enabled(i) => at(i, 2),
            HeaderRow::Remove(i) => at(i, 3),
        })
    }
}

/// Which text a draft is for. A name at the index one past the last header is a header being added.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Field {
    Name(u8),
    Value(u8),
}

/// Why an entry was not kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Problem {
    /// Not an HTTP token, or a name JellyRust sets itself (`nj_net::net::proxy_headers::valid_name`).
    Name,
    /// Another header of this server has the name.
    Duplicate,
    /// A line break or another control character.
    Value,
    /// [`MAX_HEADERS`] already.
    Full,
}

/// Litefin's two presets: the header names each gateway expects, without values.
const CLOUDFLARE: [&str; 2] = ["CF-Access-Client-Id", "CF-Access-Client-Secret"];
const PANGOLIN: [&str; 2] = ["P-Access-Token-Id", "P-Access-Token"];

fn problem_text(p: Problem) -> &'static str {
    match p {
        Problem::Name => msg::connection_headers_bad_name(),
        Problem::Duplicate => msg::connection_headers_duplicate(),
        Problem::Value => msg::connection_headers_bad_value(),
        Problem::Full => msg::connection_headers_full(),
    }
}

/// The page's rows from plain inputs: whether there is a server to configure, its headers, the
/// draft being typed and for which field, and the last refusal (with the header it is about, or
/// `None` for the actions above them).
pub(super) fn headers_form(server: bool, headers: &[ProxyHeader], draft: Option<(Field, &TextBuffer)>,
    problem: Option<(Option<u8>, Problem)>) -> Form<HeaderRow, HeaderRow, SettingsPage> {
    if !server {
        return Form::new().section(FormSection::new("").note(msg::connection_headers_no_server()));
    }
    let mut main = FormSection::new("")
        .item(HeaderRow::Add, RowKind::Button, HeaderRow::Add,
            Row::new(msg::connection_headers_add()).detail(msg::connection_headers_add_detail()));
    if let Some((None, p)) = problem {
        main = main.note(problem_text(p));
    } else if headers.is_empty() && draft.is_none() {
        main = main.note(msg::connection_headers_empty());
    }
    let presets = FormSection::new(msg::connection_headers_presets())
        .item(HeaderRow::Cloudflare, RowKind::Button, HeaderRow::Cloudflare,
            Row::new(msg::connection_headers_cloudflare()).detail(msg::connection_headers_cloudflare_detail()))
        .item(HeaderRow::Pangolin, RowKind::Button, HeaderRow::Pangolin,
            Row::new(msg::connection_headers_pangolin()).detail(msg::connection_headers_pangolin_detail()));
    let mut form = Form::new().section(main).section(presets);
    let adding = matches!(draft, Some((Field::Name(i), _)) if usize::from(i) >= headers.len());
    let count = headers.len() + usize::from(adding);
    for i in 0..count.min(MAX_HEADERS) {
        let n = i as u8;
        let header = headers.get(i);
        let name = Row::new(msg::connection_headers_name());
        let name = match (draft, header) {
            (Some((Field::Name(d), text)), _) if d == n => name.detail(caret_text(text)).server_detail(),
            (_, Some(h)) => name.detail(msg::connection_headers_name_detail()).value(h.name.as_str()).server_value(),
            (_, None) => name.detail(msg::connection_headers_name_detail()),
        };
        let mut section = FormSection::new(msg::connection_headers_header(i as i64 + 1))
            .item(HeaderRow::Name(n), RowKind::Button, HeaderRow::Name(n), name);
        if let Some(h) = header {
            let value = Row::new(msg::connection_headers_value());
            let value = match draft {
                Some((Field::Value(d), text)) if d == n => value.detail(masked(text)).server_detail(),
                _ if h.value.is_empty() => value.detail(msg::connection_headers_value_detail()).value(msg::connection_headers_value_none()),
                _ => value.detail(msg::connection_headers_value_detail()).value(msg::connection_headers_value_saved()),
            };
            section = section
                .item(HeaderRow::Value(n), RowKind::Button, HeaderRow::Value(n), value)
                .item(HeaderRow::Enabled(n), RowKind::Toggle, HeaderRow::Enabled(n),
                    Row::new(msg::connection_headers_enabled()).detail(msg::connection_headers_enabled_detail()).toggle(h.enabled))
                .item(HeaderRow::Remove(n), RowKind::Button, HeaderRow::Remove(n),
                    Row::new(msg::connection_headers_remove()).detail(msg::connection_headers_remove_detail()));
        }
        match problem {
            Some((Some(at), p)) if at == n => section = section.note(problem_text(p)),
            _ if header.is_some_and(|h| h.value.is_empty()) => section = section.note(msg::connection_headers_unsent()),
            _ => {}
        }
        form = form.section(section);
    }
    form
}

struct HeadersState {
    sel: RowKey,
    /// `Origin::base()` of the server the page configures (`jf::store::this_server`), `None`
    /// with nobody signed in and no address asked about.
    server: Option<String>,
    headers: Vec<ProxyHeader>,
    draft: Option<(Field, TextBuffer)>,
    problem: Option<(Option<u8>, Problem)>,
}

impl LogicalState for HeadersState {
    fn write(&self, w: &mut Canon) {
        w.u32(self.sel.0).bool(self.server.is_some());
        w.seq(self.headers.len());
        for h in &self.headers {
            // a value is a secret: its length, never its text
            w.str(&h.name).u32(h.value.len() as u32).bool(h.enabled);
        }
        match &self.draft {
            None => {
                w.u8(0);
            }
            Some((field, text)) => {
                let (code, i) = match field {
                    Field::Name(i) => (1, *i),
                    Field::Value(i) => (2, *i),
                };
                w.u8(code).u8(i).u32(text.text().len() as u32).u32(text.caret() as u32);
            }
        }
        w.u8(match self.problem {
            None => 0,
            Some((_, Problem::Name)) => 1,
            Some((_, Problem::Duplicate)) => 2,
            Some((_, Problem::Value)) => 3,
            Some((_, Problem::Full)) => 4,
        });
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("proxy-headers sel={} server={} headers={} enabled={} editing={} problem={}", self.sel.0,
            self.server.is_some(), self.headers.len(), self.headers.iter().filter(|h| h.enabled).count(),
            match self.draft { None => "none", Some((Field::Name(_), _)) => "name", Some((Field::Value(_), _)) => "value" },
            self.problem.is_some()));
    }
}

/// Settings > Account > Reverse Proxy Headers.
pub(crate) struct ProxyHeadersPage {
    entry: EntryId,
    form: FormTable<HeaderRow, HeaderRow, SettingsPage>,
    state: HeadersState,
    /// The page's subtitle, naming the server.
    copy: String,
    /// Opened alone from the sign-in page (`SettingsPage::SignInHeaders`): no category list beside it.
    alone: bool,
}

/// The page alone: Settings' content panel at its own width, centred where no category list
/// stands beside it. The sign-in page wears no rail, so the panel is the one beside the shown rail
/// whatever edge the last rail page published (content-edge slice).
fn alone_layout() -> RouteLayout {
    let mut l = RouteLayout::panel_at(crate::ui::consts::CONTENT_LEFT_SHOWN);
    let dx = (crate::ui::consts::SCR_W - l.content.w) / 2.0 - l.content.x;
    for r in [&mut l.narrative, &mut l.content, &mut l.action] {
        r.x += dx;
    }
    l
}

impl ProxyHeadersPage {
    /// The sign-in page's Proxy Headers: the page alone, for the address typed there, its crumb the
    /// sign-in page BACK returns to.
    pub(crate) fn alone(entry: EntryId) -> Self {
        Self { alone: true, ..Self::for_server(entry, crate::jf::store::sign_in_server()) }
    }

    pub(crate) fn new(entry: EntryId) -> Self {
        Self::for_server(entry, crate::jf::store::this_server())
    }

    fn for_server(entry: EntryId, server: Option<crate::jf::store::RecentServer>) -> Self {
        let copy = match &server {
            Some(s) if !s.server_name.trim().is_empty() => msg::connection_headers_copy(&s.server_name),
            Some(s) => msg::connection_headers_copy(&s.server),
            None => msg::connection_headers_detail().to_owned(),
        };
        let headers = server.as_ref().map(|s| crate::jf::store::headers_for(&s.server)).unwrap_or_default();
        let mut page = Self {
            entry,
            form: FormTable::new(BAND),
            state: HeadersState { sel: HeaderRow::Add.key(), server: server.map(|s| s.server), headers, draft: None, problem: None },
            copy,
            alone: false,
        };
        page.rebuild();
        page
    }

    fn rebuild(&mut self) {
        let keep = self.form.selected_id().copied().unwrap_or(HeaderRow::Add);
        super::family::style_page_table(&mut self.form.table);
        let draft = self.state.draft.as_ref().map(|(f, t)| (*f, t));
        self.form.set(headers_form(self.state.server.is_some(), &self.state.headers, draft, self.state.problem), Some(&keep));
        self.form.table.list_focused = true;
    }

    fn view(&self) -> TableScreen<'_> {
        let (layout, crumb) = if self.alone {
            (alone_layout(), msg::jellyfin_login_title_server())
        } else {
            (RouteLayout::panel(), SettingsCategory::Account.title())
        };
        TableScreen::new(Header::new(layout, Some(crumb),
            msg::connection_headers_page_title(), &self.copy), &self.form.table, GroupId(0), self.entry).keyed(&self.form)
    }

    fn changed(&mut self, fx: &mut Effects<'_, InnerHost>) {
        self.rebuild();
        fx.invalidate(nj_machine::present::Provenance::Input);
    }

    /// Keep `headers` for the server: live for the transports at once, stored on the storage worker.
    fn save(&mut self, headers: Vec<ProxyHeader>) {
        let Some(server) = self.state.server.clone() else { return };
        crate::jf::store::set_headers(&server, headers.clone());
        self.state.headers = headers;
        let roster = crate::jf::store::roster();
        let _ = nj_base::storage_worker::submit_retained(move || {
            let _ = crate::jf::store::persist(&roster);
        });
    }

    fn taken(&self, name: &str, except: Option<usize>) -> bool {
        self.state.headers.iter().enumerate().any(|(i, h)| Some(i) != except && h.name.eq_ignore_ascii_case(name))
    }

    /// Add each of `names` the server does not have yet, without a value.
    fn preset(&mut self, names: [&str; 2]) {
        let mut next = self.state.headers.clone();
        for name in names {
            if !next.iter().any(|h| h.name.eq_ignore_ascii_case(name)) {
                next.push(ProxyHeader { name: name.to_owned(), value: String::new(), enabled: true });
            }
        }
        if next.len() > MAX_HEADERS {
            self.state.problem = Some((None, Problem::Full));
            return;
        }
        self.save(next);
    }

    /// Keep what was typed into `field`: a valid name not used yet, or a value without a line
    /// break. Nothing typed keeps what was there (a value is never prefilled).
    fn commit(&mut self, field: Field, text: String) {
        let text = text.trim().to_owned();
        if text.is_empty() {
            return;
        }
        let mut next = self.state.headers.clone();
        match field {
            Field::Name(i) => {
                let i = usize::from(i);
                // a header being added has no section yet: its refusal stands under Add Header
                let at = (i < next.len()).then_some(i as u8);
                if !nj_net::net::proxy_headers::valid_name(&text) {
                    self.state.problem = Some((at, Problem::Name));
                    return;
                }
                if self.taken(&text, Some(i)) {
                    self.state.problem = Some((at, Problem::Duplicate));
                    return;
                }
                match next.get_mut(i) {
                    Some(h) => h.name = text,
                    None => next.push(ProxyHeader { name: text, value: String::new(), enabled: true }),
                }
            }
            Field::Value(i) => {
                if !nj_net::net::proxy_headers::valid_value(&text) {
                    self.state.problem = Some((Some(i), Problem::Value));
                    return;
                }
                let Some(h) = next.get_mut(usize::from(i)) else { return };
                h.value = text;
            }
        }
        self.state.problem = None;
        self.save(next);
    }

    fn start(&mut self, field: Field, fx: &mut Effects<'_, InnerHost>) {
        let text = match field {
            Field::Name(i) => self.state.headers.get(usize::from(i)).map(|h| h.name.clone()).unwrap_or_default(),
            // a value always starts empty: the saved one is never shown
            Field::Value(_) => String::new(),
        };
        self.state.draft = Some((field, TextBuffer::new(text, usize::MAX)));
        keyboard(true, fx);
    }

    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        let Some(id) = form_activate(&self.form, key, fx) else { return };
        self.state.problem = None;
        match id {
            HeaderRow::Add if self.state.headers.len() >= MAX_HEADERS => self.state.problem = Some((None, Problem::Full)),
            HeaderRow::Add => self.start(Field::Name(self.state.headers.len() as u8), fx),
            HeaderRow::Cloudflare => self.preset(CLOUDFLARE),
            HeaderRow::Pangolin => self.preset(PANGOLIN),
            HeaderRow::Name(i) => self.start(Field::Name(i), fx),
            HeaderRow::Value(i) => self.start(Field::Value(i), fx),
            HeaderRow::Enabled(i) => {
                let mut next = self.state.headers.clone();
                if let Some(h) = next.get_mut(usize::from(i)) {
                    h.enabled = !h.enabled;
                    self.save(next);
                }
            }
            HeaderRow::Remove(i) => {
                let mut next = self.state.headers.clone();
                if usize::from(i) < next.len() {
                    next.remove(usize::from(i));
                    self.save(next);
                }
            }
        }
        self.changed(fx);
    }

    fn take_draft(&mut self, fx: &mut Effects<'_, InnerHost>) -> Option<(Field, String)> {
        let (field, draft) = self.state.draft.take()?;
        keyboard(false, fx);
        Some((field, draft.into_text()))
    }

    /// The field the focused row edits, for the keyboard coming up on its own.
    fn focused_field(&self) -> Option<Field> {
        match self.form.selected_id()? {
            HeaderRow::Name(i) => Some(Field::Name(*i)),
            HeaderRow::Value(i) => Some(Field::Value(*i)),
            _ => None,
        }
    }
}

impl Machine<InnerHost> for ProxyHeadersPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match ev {
            ScreenEvent::Mount => {
                mount(self.entry, self.state.sel, fx);
                Handled::Yes
            }
            ScreenEvent::Tick(t) => {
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
            ScreenEvent::WillLeave(_) => {
                self.take_draft(fx);
                Handled::No
            }
            ScreenEvent::Input(InputEvent { kind, .. }) => match kind {
                // The panel closed by its own hand: keep the draft (see `WolMacPage`).
                InputKind::SystemKeyboard(false) => {
                    if let Some((field, draft)) = self.state.draft.take() {
                        self.commit(field, draft.into_text());
                        self.changed(fx);
                    }
                    Handled::Yes
                }
                InputKind::SystemKeyboard(true) => {
                    if self.state.draft.is_none() {
                        if let Some(field) = self.focused_field() {
                            let text = match field {
                                Field::Name(i) => self.state.headers.get(usize::from(i)).map(|h| h.name.clone()).unwrap_or_default(),
                                Field::Value(_) => String::new(),
                            };
                            self.state.draft = Some((field, TextBuffer::new(text, usize::MAX)));
                            self.changed(fx);
                        }
                    }
                    Handled::Yes
                }
                InputKind::Text(edit) => {
                    if let Some((_, draft)) = &mut self.state.draft {
                        apply_text(draft, edit);
                        self.changed(fx);
                    }
                    Handled::Yes
                }
                InputKind::Key { key, sym, edge, .. } if *edge != Edge::Up && self.state.draft.is_some() => {
                    let typed = self.state.draft.as_mut().map_or(Typed::Ignored, |(_, d)| typed_key(d, *key, *sym));
                    match typed {
                        Typed::Edited => {}
                        Typed::Cancel | Typed::Leave => {
                            self.take_draft(fx);
                        }
                        Typed::Commit => {
                            if let Some((field, text)) = self.take_draft(fx) {
                                self.commit(field, text);
                            }
                        }
                        Typed::Ignored => return Handled::No,
                    }
                    self.changed(fx);
                    if typed == Typed::Leave { Handled::No } else { Handled::Yes }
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

crate::focusable_via_view!(ProxyHeadersPage, InnerHost, view);

impl Screen<InnerHost> for ProxyHeadersPage {
    fn name(&self) -> &'static str {
        HEADERS_NAME
    }
    fn state(&self) -> &dyn LogicalState {
        &self.state
    }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(SettingsCategory::Account.title()))
    }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        crate::ui::screen::Part::<InnerHost>::draw(&mut self.view(), f, Rect::FULL);
    }
    fn render(&self) -> RenderStrategy {
        RenderStrategy::Page
    }
    fn focus_source(&self) -> FocusSource {
        FocusSource::Engine
    }
    fn hit_source(&self) -> HitSource {
        HitSource::Engine
    }
}

#[cfg(test)]
#[path = "connection_tests.rs"]
mod tests;
