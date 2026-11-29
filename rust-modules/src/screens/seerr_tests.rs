//! The page's rows, the keyboard's road into the address and the key, and Test connection.
use super::*;
use crate::ui::fixture::FixtureMeasure;
use nj_machine::machine::{FocusRead, InputOwner, PressRead, Source, Stamped, Tick};
use nj_machine::present::Present;
use nj_platform::i18n::{language_on_this_thread_for_test, SHIPPED};

static MEASURE: FixtureMeasure = FixtureMeasure;

/// A placeholder, no credential.
const KEY: &str = "sample-seerr-key";
const ENABLED: u32 = 0;
const URL: u32 = 1;
const API_KEY: u32 = 2;
const TEST: u32 = 3;

/// A scratch session and an empty live connection, both put back on drop.
struct Scratch(#[allow(dead_code)] crate::catalog::session::TempSession);
impl Scratch {
    fn new(tag: &str, stored: Stored) -> Self {
        let t = crate::catalog::session::TempSession::new(tag);
        crate::seerr::store::set(stored);
        Self(t)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        nj_base::storage_worker::drain_for_test();
        crate::seerr::store::set(Stored::default());
    }
}

fn set_up() -> Stored {
    Stored { enabled: true, url: "https://seerr.example.org".into(), api_key: KEY.into(), ..Default::default() }
}

fn run(page: &mut SeerrPage, f: impl FnOnce(&mut SeerrPage, &Cx<'_, InnerHost>, &mut Effects<'_, InnerHost>) -> Handled)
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

fn activate(page: &mut SeerrPage, row: u32) -> Vec<Stamped<InnerHost>> {
    run(page, |p, _, fx| { p.activate(row, fx); Handled::Yes }).1
}

fn input(page: &mut SeerrPage, kind: InputKind<u32>) -> (Handled, Vec<Stamped<InnerHost>>) {
    let ev = ScreenEvent::Input(InputEvent { at: Tick { ms: 0, dt_us: 16_000 }, source: Source::Script, kind });
    run(page, |p, cx, fx| p.step(&ev, cx, fx))
}

fn press(page: &mut SeerrPage, key: Key) -> (Handled, Vec<Stamped<InnerHost>>) {
    input(page, InputKind::Key { key, sym: 0, wcode: 0, edge: Edge::Down, at_edge: false })
}

fn typed(page: &mut SeerrPage, text: &str) {
    input(page, InputKind::Text(TextEdit::Commit(text.into())));
}

fn keyboard(effects: &[Stamped<InnerHost>]) -> Vec<bool> {
    effects.iter().filter_map(|e| match &e.fx {
        Fx::Deliver(_, Delivery::Keyboard { up }) => Some(*up),
        _ => None,
    }).collect()
}

fn tests(effects: Vec<Stamped<InnerHost>>) -> Vec<std::sync::mpsc::Sender<Result<Summary, SeerrError>>> {
    effects.into_iter().filter_map(|e| match e.fx {
        Fx::App(AppFx::Seerr { reply }) => Some(reply),
        _ => None,
    }).collect()
}

/// Every string the page shows: labels, details, values and the status note.
fn shown(page: &SeerrPage) -> String {
    page.form.table.sections.iter().flat_map(|s| &s.rows)
        .map(|r| format!("{} {} {:?}", r.label, r.detail, r.value)).collect::<Vec<_>>().join("\n")
}

fn hashed(page: &SeerrPage) -> String {
    let mut probe = String::new();
    page.state.probe(&mut probe);
    probe
}

/// **The key is secret**: typed in chunks it lands whole, drawn as dots while typed, never
/// shown once saved, absent from the logical state and the probe, and kept in the store.
#[test]
fn a_typed_key_is_kept_and_never_shown() {
    let _g = nj_base::testlock::serial();
    let _s = Scratch::new("seerr-page-key", Stored { enabled: true, url: "https://seerr.example.org".into(), api_key: String::new(), ..Default::default() });
    let mut p = SeerrPage::new(EntryId(0));
    assert_eq!(keyboard(&activate(&mut p, API_KEY)), [true]);
    for chunk in ["sample", "-seerr", "-key"] {
        typed(&mut p, chunk);
    }
    assert!(!shown(&p).contains(KEY) && shown(&p).contains("\u{2022}\u{2022}\u{2022}|"), "{}", shown(&p));
    assert!(!hashed(&p).contains(KEY));
    let (handled, effects) = press(&mut p, Key::Ok);
    assert!(matches!(handled, Handled::Yes));
    assert_eq!(keyboard(&effects), [false]);
    assert_eq!(crate::seerr::store::current().api_key, KEY, "whole, despite arriving in three commits");
    assert!(!shown(&p).contains(KEY), "never shown after entry: {}", shown(&p));
    assert!(shown(&p).contains(msg::settings_seerr_key_saved()));
    // a new entry starts empty, and its logical state is its length alone
    activate(&mut p, API_KEY);
    assert_eq!(p.state.editing.as_ref().map(|(_, d)| d.text().to_owned()), Some(String::new()), "the saved key is not prefilled");
    typed(&mut p, "abcd");
    let one = p.state.hash();
    input(&mut p, InputKind::Text(TextEdit::Clear));
    typed(&mut p, "wxyz");
    assert_eq!(one, p.state.hash(), "same length, same state: the key itself is never hashed");
    input(&mut p, InputKind::Text(TextEdit::Clear));
    press(&mut p, Key::Ok);
    assert_eq!(crate::seerr::store::current().api_key, KEY);
    nj_base::storage_worker::drain_for_test();
    let kept = crate::catalog::session::seerr_connection(&crate::catalog::session::peek()).cloned();
    assert_eq!(kept.and_then(|v| v["api_key"].as_str().map(str::to_owned)).as_deref(), Some(KEY), "stored on the storage worker");
}

#[test]
fn the_address_is_typed_saved_and_back_discards_it() {
    let _g = nj_base::testlock::serial();
    let _s = Scratch::new("seerr-page-url", Stored::default());
    let mut p = SeerrPage::new(EntryId(0));
    activate(&mut p, URL);
    typed(&mut p, "https://seerr.example.org");
    assert!(shown(&p).contains("https://seerr.example.org|"), "the draft, with its caret");
    let (_, effects) = input(&mut p, InputKind::SystemKeyboard(false));
    assert!(keyboard(&effects).is_empty(), "the panel closed itself");
    assert_eq!(crate::seerr::store::current().url, "https://seerr.example.org");
    activate(&mut p, URL);
    input(&mut p, InputKind::Text(TextEdit::Backspace));
    typed(&mut p, "x");
    let (handled, effects) = press(&mut p, Key::Back);
    assert!(matches!(handled, Handled::Yes), "this BACK is the keyboard's, not the stack's");
    assert_eq!(keyboard(&effects), [false]);
    assert_eq!(crate::seerr::store::current().url, "https://seerr.example.org", "BACK keeps nothing");
}

/// Off, or set up halfway, Test connection answers at once and asks for nothing to be dialled;
/// set up and on, it asks the app once and shows the answer: version, user and image source.
#[test]
fn test_connection_dials_only_when_on_and_set_up_and_shows_the_answer() {
    let _g = nj_base::testlock::serial();
    let _s = Scratch::new("seerr-page-test", Stored { enabled: false, ..set_up() });
    let mut p = SeerrPage::new(EntryId(0));
    assert!(tests(activate(&mut p, TEST)).is_empty(), "off: nothing is dialled");
    assert_eq!(p.state.check, Check::Done(Err(SeerrError::NotConfigured)));
    activate(&mut p, ENABLED);
    assert!(crate::seerr::store::current().enabled);
    let mut replies = tests(activate(&mut p, TEST));
    assert_eq!(replies.len(), 1);
    assert!(tests(activate(&mut p, TEST)).is_empty(), "one check at a time");
    assert!(shown(&p).contains(msg::settings_seerr_status_testing()));
    replies.remove(0).send(Ok(Summary { version: "2.7.3".into(), viewer: Some("alex".into()), images: ImageSource::Tmdb })).unwrap();
    assert!(p.poll_test());
    let line = shown(&p);
    assert!(line.contains("2.7.3") && line.contains("alex") && line.contains("image.tmdb.org"), "{line}");
    // a refused key is the status line too
    let mut replies = tests(activate(&mut p, TEST));
    replies.remove(0).send(Err(SeerrError::BadKey)).unwrap();
    assert!(p.poll_test());
    assert!(shown(&p).contains(SeerrError::BadKey.message()));
    // nobody answering (a refused spawn drops the sender) is not a hang
    let replies = tests(activate(&mut p, TEST));
    drop(replies);
    assert!(p.poll_test());
    assert_eq!(p.state.check, Check::Done(Err(SeerrError::Unreachable)));
}

#[test]
fn opening_the_page_tests_a_connection_that_is_on_and_set_up_once() {
    let _g = nj_base::testlock::serial();
    let _s = Scratch::new("seerr-page-mount", set_up());
    let mut p = SeerrPage::new(EntryId(0));
    let (_, effects) = run(&mut p, |p, cx, fx| p.step(&ScreenEvent::Mount, cx, fx));
    assert_eq!(tests(effects).len(), 1);
    crate::seerr::store::set(Stored { enabled: false, ..set_up() });
    let mut off = SeerrPage::new(EntryId(0));
    let (_, effects) = run(&mut off, |p, cx, fx| p.step(&ScreenEvent::Mount, cx, fx));
    assert!(tests(effects).is_empty(), "off: opening the page dials nothing");
}

/// A check made for another Jellyfin user (or for one who has since signed out) is not this
/// viewer's: the page does not name that user's Seerr account, and tests again on opening.
#[test]
fn a_check_made_for_another_jellyfin_user_is_not_shown_and_is_redone() {
    let _g = nj_base::testlock::serial();
    let _s = Scratch::new("seerr-page-other-user", set_up());
    crate::jf::store::forget_everything();
    let alex = Summary { version: "2.7.3".into(), viewer: Some("alex".into()), images: ImageSource::Seerr };
    crate::seerr::store::record(&crate::seerr::store::connection().unwrap(), Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"), Ok(alex));
    let mut p = SeerrPage::new(EntryId(0));
    assert_eq!(p.state.check, Check::Idle);
    assert!(!shown(&p).contains("alex"), "{}", shown(&p));
    let (_, effects) = run(&mut p, |p, cx, fx| p.step(&ScreenEvent::Mount, cx, fx));
    assert_eq!(tests(effects).len(), 1, "tested again for whoever is signed in now");
}

/// The Plugins row: on or off, and the last check in a word.
#[test]
fn the_plugins_card_says_how_seerr_stands() {
    let ok = Summary { version: "2.7.3".into(), viewer: None, images: ImageSource::Seerr };
    assert_eq!(Card::of(&Stored::default(), None).line, msg::settings_seerr_card_detail());
    assert!(!Card::of(&Stored { enabled: false, ..set_up() }, Some(Ok(ok.clone()))).on);
    assert_eq!(Card::of(&set_up(), None).line, msg::settings_seerr_card_untested());
    assert!(Card::of(&set_up(), Some(Ok(ok))).line.contains("2.7.3"));
    assert_eq!(Card::of(&set_up(), Some(Err(SeerrError::Unreachable))).line, msg::settings_seerr_card_failed());
}

/// Every row and the status note fit, in every shipped language, in every state the page draws.
#[test]
fn every_row_fits_in_every_language() {
    let _g = nj_base::testlock::serial();
    let draft = TextBuffer::new("https://seerr.example.org:5055".into(), usize::MAX);
    let key = TextBuffer::new("k".repeat(52), usize::MAX);
    let summaries = [
        Summary { version: "2.7.3".into(), viewer: Some("alex".into()), images: ImageSource::Seerr },
        Summary { version: "2.7.3".into(), viewer: None, images: ImageSource::Tmdb },
    ];
    let errors = [SeerrError::NotConfigured, SeerrError::InvalidUrl, SeerrError::PlaintextRefused, SeerrError::Unreachable,
        SeerrError::BadKey, SeerrError::Refused, SeerrError::NotFound, SeerrError::Status(500), SeerrError::InvalidResponse,
        SeerrError::NoViewer, SeerrError::AlreadyRequested, SeerrError::NothingToRequest];
    let mut checks = vec![Check::Idle, Check::Testing];
    checks.extend(summaries.iter().cloned().map(|s| Check::Done(Ok(s))));
    checks.extend(errors.iter().map(|e| Check::Done(Err(*e))));
    let mut out = Vec::new();
    for language in SHIPPED {
        let _lang = language_on_this_thread_for_test(language);
        let tag = language.tag();
        for stored in [Stored::default(), Stored { enabled: false, ..set_up() }, set_up(), Stored { api_key: String::new(), ..set_up() }] {
            for editing in [None, Some((Field::Url, &draft)), Some((Field::Key, &key))] {
                for check in &checks {
                    let mut form = FormTable::<RowId, RowId, SettingsPage>::new(BAND);
                    super::super::family::style_page_table(&mut form.table);
                    form.set(seerr_form(&stored, editing, check), None);
                    out.extend(form.table.app_fit_failures(RouteLayout::panel().sectioned_table().w, &format!("{tag} {check:?}")));
                }
            }
        }
        for summary in &summaries {
            let card = Card::of(&set_up(), Some(Ok(summary.clone())));
            assert!(!card.line.is_empty(), "{tag}");
        }
        // the page's copy under its title, at the subtitle's line cap
        if RouteLayout::panel_subtitle(msg::settings_seerr_copy()).with_measure(&nj_base::fontcov::advances::ShippedMeasure)
            .truncates(RouteLayout::panel().narrative.w) {
            out.push(format!("{tag}: the page copy is cut at the subtitle's line cap"));
        }
    }
    crate::ui::table::assert_no_fit_failures(&out);
}

/// The page's crumb is its category, not a key hint.
#[test]
fn the_crumb_is_plugins() {
    let _g = nj_base::testlock::serial();
    let _s = Scratch::new("seerr-page-crumb", Stored::default());
    let p = SeerrPage::new(EntryId(0));
    let cx: Cx<'_, InnerHost> = Cx {
        views: crate::stores::browse::DirectoryView::empty_for_test(), tick: Tick::default(), measure: &MEASURE,
        press: PressRead::default(), focus: FocusRead::default(), owner: InputOwner::Entry(EntryId(0)),
    };
    assert_eq!(p.crumb(&cx).as_deref(), Some(SettingsCategory::Plugins.title()));
}

/// One press committed with focus on `elem` (a decision alert's answer).
fn commit_on(page: &mut SeerrPage, elem: u32) -> Vec<Stamped<InnerHost>> {
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
    let cx: Cx<'_, InnerHost> = Cx {
        views: crate::stores::browse::DirectoryView::empty_for_test(), tick: Tick::default(), measure: &MEASURE,
        press: PressRead::default(), focus: FocusRead { current: Some(FocusKey { entry: EntryId(0), elem }), ..Default::default() },
        owner: InputOwner::Entry(EntryId(0)),
    };
    page.step(&ScreenEvent::PressCommit(nj_machine::machine::PressId(1)), &cx, &mut fx);
    drop(fx);
    out
}

/// Where the effects seat focus: the answers' group, or a row.
fn seated(effects: &[Stamped<InnerHost>]) -> Vec<FocusTarget<u32>> {
    effects.iter().filter_map(|e| match &e.fx {
        Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus }))) => Some(*focus),
        _ => None,
    }).collect()
}

/// **A plain-http address is asked about before the key goes to it**, under the store's rule:
/// saving a bare LAN address puts *Connect to Seerr without encryption?* with focus on its answers
/// and dials nothing; *Not now* keeps nothing and the status says the key was not sent; Test asks
/// again; *Connect* keeps the answer for that exact address and tests; Test then
/// asks no more; another address forgets the answer and is asked about again. An https address
/// never asks.
#[test]
fn a_plain_http_address_is_asked_about_before_the_key_goes() {
    use crate::catalog::CredentialPolicy::HttpsOnly;
    let _g = nj_base::testlock::serial();
    let _s = Scratch::new("seerr-page-plaintext", Stored { enabled: true, api_key: KEY.into(), ..Default::default() });
    crate::catalog::grant::reset_for_test();
    let mut p = SeerrPage::new(EntryId(0));
    p.policy = HttpsOnly;
    let save_url = |p: &mut SeerrPage, url: &str| {
        // the last answer's alert fades out first: a key during its exit is still its own
        for ms in (16..=1_600).step_by(16) {
            run(p, |p, cx, fx| p.step(&ScreenEvent::Tick(Tick { ms, dt_us: 16_000 }), cx, fx));
        }
        activate(p, URL);
        // the draft starts as the saved address
        input(p, InputKind::Text(TextEdit::Clear));
        typed(p, url);
        press(p, Key::Ok).1
    };
    let body = |p: &SeerrPage| p.ask.body_for_test().concat();
    let effects = save_url(&mut p, "192.168.1.5");
    assert!(p.ask.is_open(), "saving it asks");
    assert_eq!(body(&p), msg::settings_review_fixes_seerr_plaintext_body(), "a home address: the home wording");
    assert!(matches!(seated(&effects)[..], [FocusTarget::ContainerGroup(g)] if g == ALERT_GROUP), "focus on its answers");
    assert!(tests(effects).is_empty(), "nothing is dialled while it asks");
    let effects = commit_on(&mut p, ALERT);
    assert!(!p.ask.is_open() && crate::seerr::store::current().plaintext.is_empty(), "Not now keeps nothing");
    assert!(tests(effects).is_empty());
    assert!(shown(&p).contains(SeerrError::PlaintextRefused.message()), "{}", shown(&p));
    assert!(tests(activate(&mut p, TEST)).is_empty() && p.ask.is_open(), "Test asks again");
    let effects = commit_on(&mut p, ALERT + 1);
    assert_eq!(crate::seerr::store::current().plaintext, "http://192.168.1.5:5055", "kept for that exact address");
    assert_eq!(tests(effects).len(), 1, "and tested");
    p.test = None;
    assert!(!p.ask.is_open());
    assert_eq!(tests(activate(&mut p, TEST)).len(), 1, "asked once: Test tests");
    assert!(!p.ask.is_open());
    p.test = None;
    save_url(&mut p, "192.168.1.6");
    assert!(p.ask.is_open() && crate::seerr::store::current().plaintext.is_empty(), "another address is asked again");
    commit_on(&mut p, ALERT);
    for internet in ["http://203.0.113.9:5055", "http://seerr.example.org"] {
        save_url(&mut p, internet);
        assert!(p.ask.is_open());
        assert_eq!(body(&p), msg::settings_review_fixes_seerr_plaintext_body_internet(), "{internet}: the stronger wording");
        commit_on(&mut p, ALERT);
    }
    save_url(&mut p, "https://seerr.example.org");
    assert!(!p.ask.is_open(), "an https address never asks");
    crate::catalog::grant::reset_for_test();
}
