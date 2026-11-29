//! The Server MAC Address page and the Reverse Proxy Headers page: their rows, the keyboard's road
//! into each field, what is kept and where, and that every row fits in every language.
use super::*;
use crate::ui::fixture::FixtureMeasure;
use nj_machine::machine::{FocusRead, InputOwner, PressRead, Source, Stamped, Tick};
use nj_machine::present::Present;
use nj_platform::i18n::{language_on_this_thread_for_test, SHIPPED};

static MEASURE: FixtureMeasure = FixtureMeasure;

/// A placeholder, no credential.
const SECRET: &str = "sample-gateway-secret";
const SERVER: &str = "http://10.0.0.2:8096";

fn run<P: Machine<InnerHost, Ev = ScreenEvent<InnerHost>>>(page: &mut P, f: impl FnOnce(&mut P, &Cx<'_, InnerHost>, &mut Effects<'_, InnerHost>) -> Handled)
    -> (Handled, Vec<Stamped<InnerHost>>)
{
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
    let cx: Cx<'_, InnerHost> = Cx {
        views: crate::stores::browse::DirectoryView::empty_for_test(),
        tick: Tick::default(),
        measure: &MEASURE,
        press: PressRead::default(),
        focus: FocusRead::default(),
        owner: InputOwner::Entry(EntryId(0)),
    };
    let handled = f(page, &cx, &mut fx);
    (handled, out)
}

fn input<P: Machine<InnerHost, Ev = ScreenEvent<InnerHost>>>(page: &mut P, kind: InputKind<u32>) -> (Handled, Vec<Stamped<InnerHost>>) {
    let ev = ScreenEvent::Input(InputEvent { at: Tick { ms: 0, dt_us: 16_000 }, source: Source::Script, kind });
    run(page, |p, cx, fx| p.step(&ev, cx, fx))
}

fn press<P: Machine<InnerHost, Ev = ScreenEvent<InnerHost>>>(page: &mut P, key: Key) -> (Handled, Vec<Stamped<InnerHost>>) {
    input(page, InputKind::Key { key, sym: 0, wcode: 0, edge: Edge::Down, at_edge: false })
}

fn typed<P: Machine<InnerHost, Ev = ScreenEvent<InnerHost>>>(page: &mut P, text: &str) {
    input(page, InputKind::Text(TextEdit::Commit(text.into())));
}

fn keyboard(effects: &[Stamped<InnerHost>]) -> Vec<bool> {
    effects.iter().filter_map(|e| match &e.fx {
        Fx::Deliver(_, Delivery::Keyboard { up }) => Some(*up),
        _ => None,
    }).collect()
}

fn shown<Id, A, D>(form: &FormTable<Id, A, D>) -> String {
    form.table.sections.iter().flat_map(|s| s.rows.iter().map(move |r| (s, r)))
        .map(|(s, r)| format!("{} {} {} {:?} {:?}", s.header, r.label, r.detail, r.value, r.toggle)).collect::<Vec<_>>().join("\n")
}

fn probe(state: &dyn LogicalState) -> String {
    let mut out = String::new();
    state.probe(&mut out);
    out
}

// ---- Server MAC Address

fn mac_page() -> WolMacPage {
    WolMacPage::new(EntryId(0))
}

fn mac_activate(page: &mut WolMacPage, row: MacRow) -> Vec<Stamped<InnerHost>> {
    run(page, |p, _, fx| { p.activate(row.key().0, fx); Handled::Yes }).1
}

/// An address typed in any accepted spelling is kept in the canonical one, through the session;
/// one that is not an address is refused and nothing is kept; Clear removes it; BACK keeps nothing.
#[test]
fn a_typed_mac_is_kept_canonical_and_a_bad_one_refused() {
    let _g = nj_base::testlock::serial();
    let _en = language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    let _t = crate::catalog::session::TempSession::new("wol-mac-page");
    let mut p = mac_page();
    assert!(shown(&p.form).contains(msg::connection_wol_mac_none()));
    assert_eq!(keyboard(&mac_activate(&mut p, MacRow::Address)), [true]);
    for chunk in ["00-11-22", "-aa-bb-cc"] {
        typed(&mut p, chunk);
    }
    let (handled, effects) = press(&mut p, Key::Ok);
    assert!(matches!(handled, Handled::Yes) && keyboard(&effects) == [false]);
    nj_base::storage_worker::drain_for_test();
    assert_eq!(crate::catalog::session::peek().ui_prefs.wol_mac, "00:11:22:AA:BB:CC");
    assert!(shown(&p.form).contains("00:11:22:AA:BB:CC") && shown(&p.form).contains(msg::connection_wol_mac_clear()));

    mac_activate(&mut p, MacRow::Address);
    assert_eq!(p.state.draft.as_ref().map(|d| d.text().to_owned()).as_deref(), Some("00:11:22:AA:BB:CC"), "the saved one is prefilled");
    input(&mut p, InputKind::Text(TextEdit::Clear));
    typed(&mut p, "00:11:22:aa:bb");
    press(&mut p, Key::Ok);
    nj_base::storage_worker::drain_for_test();
    assert!(p.state.refused && shown(&p.form).contains(msg::connection_wol_mac_invalid()));
    assert_eq!(crate::catalog::session::peek().ui_prefs.wol_mac, "00:11:22:AA:BB:CC", "a refused entry keeps nothing");

    mac_activate(&mut p, MacRow::Address);
    typed(&mut p, "ff");
    let (handled, effects) = press(&mut p, Key::Back);
    assert!(matches!(handled, Handled::Yes) && keyboard(&effects) == [false], "this BACK is the keyboard's");
    assert_eq!(p.state.saved, "00:11:22:AA:BB:CC", "BACK keeps nothing");

    mac_activate(&mut p, MacRow::Clear);
    nj_base::storage_worker::drain_for_test();
    assert!(crate::catalog::session::peek().ui_prefs.wol_mac.is_empty());
    assert!(!shown(&p.form).contains(msg::connection_wol_mac_clear()), "nothing left to clear");
    assert!(probe(&p.state).starts_with("wol-mac "));
}

// ---- Reverse Proxy Headers

/// A signed-in user on [`SERVER`] and a scratch session, put back on drop.
struct Signed(#[allow(dead_code)] crate::catalog::session::TempSession);
impl Signed {
    fn new(tag: &str) -> Self {
        let t = crate::catalog::session::TempSession::new(tag);
        crate::jf::store::forget_everything();
        crate::jf::store::set_live(Some(crate::jf::store::Stored { server: SERVER.into(), token: "tok".into(), user_id: "u1".into(),
            server_name: "Living Room".into(), ..Default::default() }));
        Self(t)
    }
}
impl Drop for Signed {
    fn drop(&mut self) {
        nj_base::storage_worker::drain_for_test();
        crate::jf::store::forget_everything();
    }
}

fn headers_activate(page: &mut ProxyHeadersPage, row: HeaderRow) -> Vec<Stamped<InnerHost>> {
    run(page, |p, _, fx| { p.activate(row.key().0, fx); Handled::Yes }).1
}

fn lines() -> Vec<String> {
    nj_net::net::proxy_headers::lines_for(&crate::catalog::Origin::parse(SERVER).unwrap())
}

/// **A header is added, named, given a secret value, switched and removed**: each change is live
/// for the transports at once and kept with the server's record; the value is drawn as dots
/// while typed, never shown once saved, and absent from the logical state and the probe.
#[test]
fn a_header_is_added_named_valued_switched_and_removed() {
    let _g = nj_base::testlock::serial();
    let _en = language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    let _s = Signed::new("proxy-headers-page");
    let mut p = ProxyHeadersPage::new(EntryId(0));
    assert!(shown(&p.form).contains(msg::connection_headers_empty()));
    assert!(p.copy.contains("Living Room"), "the subtitle names the server: {}", p.copy);
    assert_eq!(keyboard(&headers_activate(&mut p, HeaderRow::Add)), [true]);
    typed(&mut p, "X-Gateway-Id");
    press(&mut p, Key::Ok);
    assert_eq!(crate::jf::store::headers_for(SERVER).iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["X-Gateway-Id"]);
    assert!(lines().is_empty(), "no value, nothing sent");
    assert!(shown(&p.form).contains(msg::connection_headers_unsent()));

    headers_activate(&mut p, HeaderRow::Value(0));
    assert_eq!(p.state.draft.as_ref().map(|(_, d)| d.text().to_owned()), Some(String::new()), "a value is never prefilled");
    for chunk in ["sample-", "gateway-", "secret"] {
        typed(&mut p, chunk);
    }
    assert!(!shown(&p.form).contains(SECRET) && shown(&p.form).contains("\u{2022}\u{2022}\u{2022}|"), "{}", shown(&p.form));
    assert!(!probe(&p.state).contains(SECRET));
    let one = p.state.hash();
    press(&mut p, Key::Ok);
    assert_eq!(lines(), [format!("X-Gateway-Id: {SECRET}")], "live at once");
    assert!(!shown(&p.form).contains(SECRET) && shown(&p.form).contains(msg::connection_headers_value_saved()));
    assert_ne!(one, p.state.hash());
    let mut hashed = String::new();
    p.state.probe(&mut hashed);
    assert!(!hashed.contains(SECRET));
    nj_base::storage_worker::drain_for_test();
    let kept = crate::catalog::session::jellyfin_sign_in(&crate::catalog::session::peek()).cloned().unwrap_or_default();
    assert_eq!(kept["proxy_headers"][0]["server"], SERVER, "kept with the server's record");
    assert_eq!(kept["proxy_headers"][0]["headers"][0]["value"], SECRET);

    headers_activate(&mut p, HeaderRow::Enabled(0));
    assert!(lines().is_empty(), "switched off: kept, not sent");
    headers_activate(&mut p, HeaderRow::Enabled(0));
    assert_eq!(lines().len(), 1);

    // a name the server already has, and one that is no header name, are refused
    headers_activate(&mut p, HeaderRow::Add);
    typed(&mut p, "x-gateway-id");
    press(&mut p, Key::Ok);
    assert!(shown(&p.form).contains(msg::connection_headers_duplicate()));
    headers_activate(&mut p, HeaderRow::Name(0));
    input(&mut p, InputKind::Text(TextEdit::Clear));
    typed(&mut p, "Bad Name");
    press(&mut p, Key::Ok);
    assert!(shown(&p.form).contains(msg::connection_headers_bad_name()));
    headers_activate(&mut p, HeaderRow::Name(0));
    input(&mut p, InputKind::Text(TextEdit::Clear));
    typed(&mut p, "Host");
    press(&mut p, Key::Ok);
    assert_eq!(crate::jf::store::headers_for(SERVER)[0].name, "X-Gateway-Id", "a header JellyRust frames itself is refused");

    headers_activate(&mut p, HeaderRow::Remove(0));
    assert!(crate::jf::store::headers_for(SERVER).is_empty() && lines().is_empty());
}

/// Litefin's presets add their two names once, without values, so nothing is sent until they have
/// one.
#[test]
fn a_preset_adds_its_names_once_without_values() {
    let _g = nj_base::testlock::serial();
    let _s = Signed::new("proxy-headers-preset");
    let mut p = ProxyHeadersPage::new(EntryId(0));
    headers_activate(&mut p, HeaderRow::Cloudflare);
    headers_activate(&mut p, HeaderRow::Cloudflare);
    headers_activate(&mut p, HeaderRow::Pangolin);
    let names: Vec<String> = crate::jf::store::headers_for(SERVER).into_iter().map(|h| h.name).collect();
    assert_eq!(names, ["CF-Access-Client-Id", "CF-Access-Client-Secret", "P-Access-Token-Id", "P-Access-Token"]);
    assert!(lines().is_empty());
}

/// With nobody signed in there is no server to configure: the page says so and offers nothing.
#[test]
fn without_a_server_the_page_only_says_so() {
    let _g = nj_base::testlock::serial();
    let _t = crate::catalog::session::TempSession::new("proxy-headers-nobody");
    crate::jf::store::forget_everything();
    let p = ProxyHeadersPage::new(EntryId(0));
    assert_eq!(p.form.focusable_len(), 0);
    assert!(shown(&p.form).contains(msg::connection_headers_no_server()));
}

/// A loopback gateway in front of a Jellyfin server: `/System/Info/Public` answers as Jellyfin
/// only to a request carrying `CF-Access-Client-Id: SECRET`, and 403 to any other.
fn gateway() -> crate::catalog::Origin {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = crate::catalog::Origin::http("127.0.0.1", i32::from(listener.local_addr().unwrap().port()));
    std::thread::spawn(move || {
        for mut s in listener.incoming().flatten() {
            let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(3)));
            let mut head = Vec::new();
            let mut buf = [0u8; 2048];
            while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                match s.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => head.extend_from_slice(&buf[..n]),
                }
            }
            let carried = String::from_utf8_lossy(&head).to_ascii_lowercase().contains(&format!("\r\ncf-access-client-id: {SECRET}\r\n"));
            let body = r#"{"Id":"ab12cd34","ProductName":"Jellyfin Server","StartupWizardCompleted":true}"#;
            let _ = if carried {
                write!(s, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
            } else {
                s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
            };
        }
    });
    origin
}

/// **A gateway's headers are set before anyone signs in** (Litefin's server step): with nobody
/// signed in, the page the sign-in page's Proxy Headers opens configures the address typed there,
/// and the sign-in's own lookup of it, which the gateway refuses without them, gets through. They
/// are kept with that address, with no user.
#[test]
fn the_sign_in_pages_address_gets_its_headers_before_anyone_signs_in() {
    let _g = nj_base::testlock::serial();
    let _t = crate::catalog::session::TempSession::new("proxy-headers-sign-in");
    crate::jf::store::forget_everything();
    let origin = gateway();
    assert!(crate::jf::auth::probe_first(std::slice::from_ref(&origin), "cid").is_err(), "premise: refused without them");
    let row = super::super::ui_pref_rows::row("proxy_headers").unwrap();
    assert!(!super::super::ui_pref_rows::listed(row), "no server to set them for: Account does not list the row");
    crate::jf::store::set_sign_in_server(&origin.base(), &origin.base());
    assert!(super::super::ui_pref_rows::listed(row), "the address asked about lists it, so Account is the page's category");
    let mut p = ProxyHeadersPage::new(EntryId(0));
    assert_eq!(p.state.server.as_deref(), Some(origin.base().as_str()));
    assert!(p.copy.contains(&origin.base()), "the subtitle names the address: {}", p.copy);
    headers_activate(&mut p, HeaderRow::Cloudflare);
    headers_activate(&mut p, HeaderRow::Value(0));
    typed(&mut p, SECRET);
    press(&mut p, Key::Ok);
    let found = crate::jf::auth::probe_first(std::slice::from_ref(&origin), "cid");
    assert_eq!(found.map(|(at, info)| (at, info.id)), Ok((origin.clone(), "ab12cd34".to_owned())));
    nj_base::storage_worker::drain_for_test();
    let kept = crate::catalog::session::jellyfin_sign_in(&crate::catalog::session::peek()).cloned().unwrap_or_default();
    assert_eq!(kept["proxy_headers"][0]["server"], origin.base().as_str(), "{kept}");
    assert!(kept.get("token").is_none() && kept.get("users").is_none(), "{kept}");
    crate::jf::store::forget_everything();
    assert!(crate::jf::store::this_server().is_none(), "Delete all local data forgets the address too");
}

/// The sign-in page's headers page configures the address typed there even while somebody is
/// signed in to another server (*Add a user* can change the server); Settings' own page
/// configures the active user's.
#[test]
fn the_sign_in_page_configures_the_typed_address_whoever_is_signed_in() {
    let _g = nj_base::testlock::serial();
    let _t = crate::catalog::session::TempSession::new("proxy-headers-typed");
    crate::jf::store::forget_everything();
    crate::jf::store::set_live(Some(crate::jf::store::Stored {
        server: SERVER.into(), token: "t".into(), user_id: "u1".into(), server_name: "Living Room".into(), ..Default::default() }));
    crate::jf::store::set_sign_in_server("http://10.0.0.9:8096", " 10.0.0.9 ");
    let alone = ProxyHeadersPage::alone(EntryId(0));
    assert_eq!(alone.state.server.as_deref(), Some("http://10.0.0.9:8096"));
    assert!(alone.alone && alone.copy.contains("10.0.0.9") && !alone.copy.contains("Living Room"), "{}", alone.copy);
    let settings = ProxyHeadersPage::new(EntryId(0));
    assert_eq!(settings.state.server.as_deref(), Some(SERVER));
    assert!(!settings.alone && settings.copy.contains("Living Room"), "{}", settings.copy);
    crate::jf::store::forget_everything();
}

/// **The sign-in page's headers reach a gateway on whichever of the typed address's candidates it
/// listens on.** Kept under the first candidate (Connect tries it first; nothing answers there),
/// the lookup sends them to each address it tries, the gateway on the second lets it through, and
/// from then on they are kept, stored and sent for that address alone, where the sign-in page
/// finds them again. A lookup nothing answers leaves them where they were.
#[test]
fn the_sign_in_headers_follow_the_candidate_that_answers() {
    let _g = nj_base::testlock::serial();
    let _t = crate::catalog::session::TempSession::new("proxy-headers-candidates");
    crate::jf::store::forget_everything();
    let closed = || {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        crate::catalog::Origin::http("127.0.0.1", i32::from(listener.local_addr().unwrap().port()))
    };
    let (first, gw, other) = (closed(), gateway(), closed());
    let candidates = [first.clone(), gw.clone()];
    let key = crate::jf::store::sign_in_key(&candidates).unwrap();
    assert_eq!(key, first.base(), "none kept yet: the first candidate");
    let header = ProxyHeader { name: "CF-Access-Client-Id".into(), value: SECRET.into(), enabled: true };
    crate::jf::store::set_headers(&key, vec![header.clone()]);
    assert!(crate::jf::auth::probe_first(std::slice::from_ref(&gw), "cid").is_err(), "premise: refused without them");
    let found = crate::jf::auth::probe_first(&candidates, "cid");
    assert_eq!(found.map(|(at, _)| at), Ok(gw.clone()), "the gateway on the second candidate let the lookup through");
    assert_eq!((crate::jf::store::headers_for(&gw.base()), crate::jf::store::headers_for(&first.base())), (vec![header.clone()], vec![]));
    assert_eq!(nj_net::net::proxy_headers::lines_for(&gw).len(), 1);
    assert!(nj_net::net::proxy_headers::lines_for(&first).is_empty(), "the lookup over, no other candidate gets them");
    assert_eq!(crate::jf::store::sign_in_key(&candidates), Some(gw.base()), "the sign-in page finds them there next time");
    nj_base::storage_worker::drain_for_test();
    let kept = crate::catalog::session::jellyfin_sign_in(&crate::catalog::session::peek()).cloned().unwrap_or_default();
    assert_eq!(kept["proxy_headers"].as_array().map(Vec::len), Some(1), "{kept}");
    assert_eq!(kept["proxy_headers"][0]["server"], gw.base().as_str(), "{kept}");

    crate::jf::store::forget_everything();
    crate::jf::store::set_headers(&first.base(), vec![header.clone()]);
    assert!(crate::jf::auth::probe_first(&[first.clone(), other.clone()], "cid").is_err());
    assert_eq!(crate::jf::store::headers_for(&first.base()), vec![header], "nothing answered: kept where they were");
    assert!(nj_net::net::proxy_headers::lines_for(&other).is_empty());
    crate::jf::store::forget_everything();
}

/// Every row, note and section header of both pages fits, in every shipped language, in every
/// state they draw, and each page's copy fits under its title.
#[test]
fn every_row_fits_in_every_language() {
    let _g = nj_base::testlock::serial();
    let long = TextBuffer::new("x".repeat(40), usize::MAX);
    let header = |name: &str, value: &str, enabled| ProxyHeader { name: name.into(), value: value.into(), enabled };
    let two = vec![header("CF-Access-Client-Id", "id", true), header("CF-Access-Client-Secret", "", false)];
    let width = RouteLayout::panel().sectioned_table().w;
    let mut out = Vec::new();
    for language in SHIPPED {
        let _lang = language_on_this_thread_for_test(language);
        let tag = language.tag();
        for saved in ["", "00:11:22:AA:BB:CC"] {
            for draft in [None, Some(&long)] {
                for refused in [false, true] {
                    let mut form = FormTable::<MacRow, MacRow, SettingsPage>::new(BAND);
                    super::super::family::style_page_table(&mut form.table);
                    form.set(mac_form(saved, draft, refused), None);
                    out.extend(form.table.app_fit_failures(width, &format!("{tag} mac {saved:?} {refused}")));
                }
            }
        }
        let drafts = [None, Some((Field::Name(0), &long)), Some((Field::Value(1), &long)), Some((Field::Name(2), &long))];
        let problems = [None, Some((None, Problem::Full)), Some((Some(0), Problem::Name)), Some((Some(1), Problem::Duplicate)),
            Some((Some(0), Problem::Value))];
        for server in [false, true] {
            for headers in [Vec::new(), two.clone()] {
                for draft in drafts {
                    for problem in problems {
                        let mut form = FormTable::<HeaderRow, HeaderRow, SettingsPage>::new(BAND);
                        super::super::family::style_page_table(&mut form.table);
                        form.set(headers_form(server, &headers, draft, problem), None);
                        out.extend(form.table.app_fit_failures(width, &format!("{tag} headers {server} {draft:?} {problem:?}")));
                    }
                }
            }
        }
        for copy in [msg::connection_wol_mac_copy().to_owned(), msg::connection_headers_copy("Living Room Server"),
            msg::connection_headers_copy("https://jellyfin.example.com:8920"), msg::connection_headers_detail().to_owned()] {
            if RouteLayout::panel_subtitle(&copy).with_measure(&nj_base::fontcov::advances::ShippedMeasure)
                .truncates(RouteLayout::panel().narrative.w) {
                out.push(format!("{tag}: the page copy is cut at the subtitle's line cap: {copy}"));
            }
        }
    }
    // the sign-in page's headers page alone is the same panel, moved: every width above holds there
    let (alone, panel) = (alone_layout(), RouteLayout::panel());
    assert_eq!((alone.sectioned_table().w, alone.narrative.w), (width, panel.narrative.w));
    let right = crate::ui::consts::SCR_W - alone.content.x - alone.content.w;
    assert!((alone.content.x - right).abs() < 0.5 && alone.narrative.x == alone.content.x, "centred: {} {right}", alone.content.x);
    crate::ui::table::assert_no_fit_failures(&out);
}

/// Each page's crumb is its category, and its door is a row of that category.
#[test]
fn the_crumbs_and_parents_are_display_and_account() {
    let _g = nj_base::testlock::serial();
    let _t = crate::catalog::session::TempSession::new("connection-crumbs");
    let cx: Cx<'_, InnerHost> = Cx {
        views: crate::stores::browse::DirectoryView::empty_for_test(), tick: Tick::default(), measure: &MEASURE,
        press: PressRead::default(), focus: FocusRead::default(), owner: InputOwner::Entry(EntryId(0)),
    };
    assert_eq!(mac_page().crumb(&cx).as_deref(), Some(SettingsCategory::Display.title()));
    assert_eq!(ProxyHeadersPage::new(EntryId(0)).crumb(&cx).as_deref(), Some(SettingsCategory::Account.title()));
    assert_eq!(SettingsPage::WolMac.parent(), Some(SettingsPage::Category(SettingsCategory::Display)));
    assert_eq!(SettingsPage::ProxyHeaders.parent(), Some(SettingsPage::Category(SettingsCategory::Account)));
    assert_eq!(SettingsPage::boot_target("proxy-headers"), Some(SettingsPage::ProxyHeaders));
    assert_eq!(SettingsPage::boot_target("wol-mac"), Some(SettingsPage::WolMac));
}

// ---- content-edge slice
/// The sign-in page's Proxy Headers wears no rail, so it is the same panel whatever content edge
/// the last rail page published (a hidden rail's edge outlives sign-out).
#[test]
fn the_sign_in_headers_page_lays_out_beside_no_rail_at_every_edge() {
    let rect = |r: crate::ui::Rect| (r.x, r.y, r.w, r.h);
    let shape = |l: RouteLayout| [rect(l.narrative), rect(l.content), rect(l.action)];
    let shown = {
        let _edge = crate::ui::consts::wear_edge_for_test(false);
        shape(alone_layout())
    };
    let _edge = crate::ui::consts::wear_edge_for_test(true);
    assert_eq!(shape(alone_layout()), shown);
}
// ---- end content-edge slice
