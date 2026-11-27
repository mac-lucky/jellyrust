//! The administrator's Libraries page and its refresh modes: what each command sends and when, the
//! Scan All question, the outcomes under the title, a refusal, and every string fitting in every
//! shipped language.
use super::*;
use crate::jf::seat::AdministratorForTest;
use crate::ui::fixture::FixtureMeasure;
use nj_machine::machine::{FocusRead, InputOwner, PressRead, Stamped, Tick};
use nj_machine::present::Present;
use nj_platform::i18n::{language_on_this_thread_for_test, SHIPPED};
use std::sync::mpsc::Sender;

static MEASURE: FixtureMeasure = FixtureMeasure;

const SERVER: &str = "http://10.0.0.2:8096";
const USER: &str = "eeee0000eeee0000eeee0000eeee0000";
const SCAN_ALL: u32 = 0;

fn library(id: char, name: &str, kind: Option<&str>) -> Library {
    Library { id: id.to_string().repeat(32), name: name.into(), kind: kind.map(str::to_string) }
}

fn demo() -> Vec<Library> {
    vec![library('a', "Movies", Some("movies")), library('b', "TV Shows", Some("tvshows")), library('c', "Mixed", None)]
}

/// Step `page` with `ev`, the engine's focus on `focus`, and return what it emitted.
fn step<P: Machine<InnerHost, Ev = ScreenEvent<InnerHost>>>(page: &mut P, ev: ScreenEvent<InnerHost>, focus: Option<u32>)
    -> Vec<Stamped<InnerHost>>
{
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
    let cx: Cx<'_, InnerHost> = Cx {
        views: crate::stores::browse::DirectoryView::empty_for_test(),
        tick: Tick::default(),
        measure: &MEASURE,
        press: PressRead::default(),
        focus: FocusRead { current: focus.map(|elem| FocusKey { entry: EntryId(0), elem }), ..Default::default() },
        owner: InputOwner::Entry(EntryId(0)),
    };
    let _ = page.step(&ev, &cx, &mut fx);
    out
}

fn tick<P: Machine<InnerHost, Ev = ScreenEvent<InnerHost>>>(page: &mut P) -> Vec<Stamped<InnerHost>> {
    step(page, ScreenEvent::Tick(Tick { ms: 16, dt_us: 16_000 }), None)
}

/// The admin commands among `out`.
fn commands(out: Vec<Stamped<InnerHost>>) -> Vec<(AdminOp, Sender<AdminReply>)> {
    out.into_iter().filter_map(|s| match s.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::Admin { op, reply })) => Some((op, reply)),
        _ => None,
    }).collect()
}

fn pops(out: &[Stamped<InnerHost>]) -> usize {
    out.iter().filter(|s| matches!(s.fx, Fx::Nav(NavOp::Pop))).count()
}

/// A mounted page whose list has landed with `libraries`.
fn loaded(libraries: Vec<Library>) -> AdminLibrariesPage {
    let mut page = AdminLibrariesPage::new(EntryId(0));
    let mut sent = commands(step(&mut page, ScreenEvent::Mount, None));
    assert_eq!(sent.len(), 1, "the page asks for its list once");
    let (op, reply) = sent.remove(0);
    assert_eq!(op, AdminOp::Libraries);
    reply.send(Ok(AdminAnswer::Libraries(libraries))).unwrap();
    tick(&mut page);
    page
}

/// Press OK on Scan All, then answer its question: `Some(true)` confirms, `Some(false)` cancels.
fn scan_all(page: &mut AdminLibrariesPage, answer: bool) -> Vec<(AdminOp, Sender<AdminReply>)> {
    let mut sent = commands(step(page, ScreenEvent::Activate(SCAN_ALL), Some(SCAN_ALL)));
    let elem = if answer { ALERT + 1 } else { ALERT };
    step(page, ScreenEvent::FocusMoved { from: None, to: FocusKey { entry: EntryId(0), elem }, by: crate::ui::screen::By::Dir }, Some(elem));
    sent.extend(commands(step(page, ScreenEvent::PressCommit(nj_machine::machine::PressId(0)), Some(elem))));
    // the question fades out before the page takes an OK again
    for _ in 0..240 {
        if !page.alert.visible() { break; }
        sent.extend(commands(tick(page)));
    }
    assert!(!page.alert.visible(), "the question fades out");
    sent
}

fn ids(page: &AdminLibrariesPage) -> Vec<RowId> {
    (0..page.form.table.n_rows() as usize).filter_map(|i| page.form.id_at(i).cloned()).collect()
}

/// Signed out (an administrator's seat left behind) or signed in as a plain user, the page asks
/// nothing and leaves.
#[test]
fn a_non_administrator_is_asked_nothing_and_the_page_leaves() {
    let _g = nj_base::testlock::serial();
    for admin in [None, Some(false)] {
        let _fixture = match admin {
            Some(a) => (AdministratorForTest::new(SERVER, USER, a), None),
            None => (AdministratorForTest::seat_only(SERVER, USER, true),
                Some(crate::jf::preferences::LiveSignInForTest::nobody())),
        };
        let mut page = AdminLibrariesPage::new(EntryId(0));
        assert!(commands(step(&mut page, ScreenEvent::Mount, None)).is_empty(), "{admin:?}: no request at all");
        let out = tick(&mut page);
        assert_eq!(pops(&out), 1, "{admin:?}: the page leaves");
        assert!(commands(out).is_empty());
        assert_eq!(pops(&tick(&mut page)), 0, "{admin:?}: once");
    }
}

#[test]
fn the_page_lists_each_library_with_its_type_and_a_refresh() {
    let _g = nj_base::testlock::serial();
    let _admin = AdministratorForTest::new(SERVER, USER, true);
    let page = loaded(demo());
    assert_eq!(ids(&page), [RowId::ScanAll, RowId::Library("a".repeat(32)), RowId::Library("b".repeat(32)),
        RowId::Library("c".repeat(32))]);
    let rows: Vec<_> = page.form.table.sections.iter().flat_map(|s| &s.rows).collect();
    assert_eq!(rows[0].label, msg::settings_admin_libraries_scan_all());
    assert_eq!(rows[0].detail, msg::settings_admin_libraries_scan_all_detail());
    assert_eq!(rows.iter().skip(1).map(|r| (r.label.as_str(), r.detail.as_str())).collect::<Vec<_>>(),
        [("Movies", "Movies"), ("TV Shows", "Tvshows"), ("Mixed", msg::settings_admin_libraries_type_fallback())]);
    assert!(rows.iter().skip(1).all(|r| r.value.as_deref() == Some(msg::settings_admin_libraries_refresh())));
    let section = &page.form.table.sections[1];
    assert_eq!((section.header.as_str(), section.accessory.as_str()),
        (msg::settings_admin_libraries_section(), msg::settings_admin_libraries_count(3).as_str()));
    // each library row opens the refresh modes of its own position
    for i in 0..3u8 {
        let index = page.form.index_of_key(RowKey(library_key(i))).unwrap();
        assert!(matches!(page.form.binding_at(index).unwrap().kind, RowKind::Nav(SettingsPage::AdminRefresh(p)) if p == i));
    }
    assert_eq!(page.copy, msg::settings_admin_libraries_copy());
}

#[test]
fn no_libraries_and_a_failed_load_say_so_and_retry_loads_again() {
    let _g = nj_base::testlock::serial();
    let _admin = AdministratorForTest::new(SERVER, USER, true);
    let page = loaded(Vec::new());
    assert_eq!(ids(&page), [RowId::ScanAll], "no library row");
    assert!(page.form.table.sections[1].rows.iter().any(|r| r.label == msg::settings_admin_libraries_empty()));

    let mut page = AdminLibrariesPage::new(EntryId(0));
    let (_, reply) = commands(step(&mut page, ScreenEvent::Mount, None)).remove(0);
    assert!(page.form.table.sections[1].rows.iter().any(|r| r.label == msg::settings_admin_libraries_loading()));
    reply.send(Err(PreferenceError::Unavailable)).unwrap();
    tick(&mut page);
    assert_eq!(ids(&page), [RowId::ScanAll, RowId::Retry]);
    assert!(page.form.table.sections[1].rows.iter().any(|r| r.label == msg::settings_admin_libraries_load_failed()));
    let sent = commands(step(&mut page, ScreenEvent::Activate(RETRY_KEY), Some(RETRY_KEY)));
    assert_eq!(sent.iter().map(|(op, _)| op.clone()).collect::<Vec<_>>(), [AdminOp::Libraries]);
}

/// **Scan All sends nothing until its question is answered yes, and then exactly one request.** The
/// question opens on Cancel and traps focus; cancelling sends nothing; a second OK while the scan
/// is in flight asks nothing and sends nothing.
#[test]
fn scan_all_sends_nothing_until_confirmed_and_one_request_after() {
    let _g = nj_base::testlock::serial();
    let _admin = AdministratorForTest::new(SERVER, USER, true);
    let mut page = loaded(demo());
    let out = step(&mut page, ScreenEvent::Activate(SCAN_ALL), Some(SCAN_ALL));
    assert!(page.alert.is_open(), "OK asks first");
    assert!(out.iter().any(|s| matches!(&s.fx, Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh {
        focus: FocusTarget::ContainerGroup(g) }))) if *g == ALERT_GROUP)), "focus goes to the answers");
    assert!(commands(out).is_empty(), "the question alone sends nothing");
    assert_eq!(page.alert.seat(ALERT_GROUP, EntryId(0)), Some(FocusKey { entry: EntryId(0), elem: ALERT }),
        "the answers are entered on Cancel");
    // BACK and Cancel each close it with nothing sent
    let back = ScreenEvent::Input(InputEvent { at: Tick::default(), source: nj_machine::machine::Source::Script,
        kind: InputKind::Key { key: Key::Back, sym: 0, wcode: 0, edge: nj_machine::machine::Edge::Down, at_edge: false } });
    assert!(commands(step(&mut page, back, Some(ALERT))).is_empty());
    assert!(!page.alert.is_open());
    while page.alert.visible() { assert!(commands(tick(&mut page)).is_empty()); }
    assert!(scan_all(&mut page, false).is_empty(), "Cancel sends nothing");
    assert!(!page.alert.is_open());

    let mut sent = scan_all(&mut page, true);
    assert_eq!(sent.iter().map(|(op, _)| op.clone()).collect::<Vec<_>>(), [AdminOp::ScanAll], "exactly one request");
    assert!(commands(step(&mut page, ScreenEvent::Activate(SCAN_ALL), Some(SCAN_ALL))).is_empty());
    assert!(!page.alert.is_open(), "no second question while the scan is in flight");
    sent.remove(0).1.send(Ok(AdminAnswer::Queued)).unwrap();
    assert!(commands(tick(&mut page)).is_empty());
    assert_eq!(page.copy, msg::settings_admin_libraries_scan_queued());
}

/// Each mode the picker offers is that library's refresh with Litefin's query, sent by the page once
/// the picker hands it back, and the outcome names the library.
#[test]
fn each_mode_refreshes_its_library() {
    let _g = nj_base::testlock::serial();
    let _admin = AdministratorForTest::new(SERVER, USER, true);
    for mode in RefreshMode::ALL {
        let mut page = loaded(demo());
        let mut picker = RefreshPage::new(EntryId(0), 1);
        assert_eq!(picker.library.as_ref().map(|l| l.name.as_str()), Some("TV Shows"));
        let out = step(&mut picker, ScreenEvent::Activate(mode.key().0), Some(mode.key().0));
        assert_eq!(pops(&out), 1, "{mode:?}: choosing is the confirmation; the picker goes back");
        assert!(commands(out).is_empty(), "{mode:?}: the page sends it, not the picker");
        assert!(commands(step(&mut picker, ScreenEvent::Activate(mode.key().0), Some(mode.key().0))).is_empty());
        let mut sent = commands(tick(&mut page));
        assert_eq!(sent.iter().map(|(op, _)| op.clone()).collect::<Vec<_>>(),
            [AdminOp::Refresh { id: "b".repeat(32), mode }], "{mode:?}");
        assert!(commands(tick(&mut page)).is_empty(), "{mode:?}: once");
        sent.remove(0).1.send(Ok(AdminAnswer::Queued)).unwrap();
        tick(&mut page);
        assert_eq!(page.copy, msg::settings_admin_libraries_refresh_queued("TV Shows"), "{mode:?}");
    }
}

/// The picker opens on Litefin's default, the lightest mode, and never on Replace all metadata.
#[test]
fn the_picker_opens_on_the_lightest_mode() {
    let _g = nj_base::testlock::serial();
    let _admin = AdministratorForTest::new(SERVER, USER, true);
    let _page = loaded(demo());
    let picker = RefreshPage::new(EntryId(0), 0);
    let rows: Vec<_> = picker.form.table.sections.iter().flat_map(|s| &s.rows).collect();
    assert_eq!(rows.iter().map(|r| (r.label.as_str(), r.checked, r.destructive)).collect::<Vec<_>>(), [
        (msg::settings_admin_libraries_mode_scan(), true, false),
        (msg::settings_admin_libraries_mode_missing(), false, false),
        (msg::settings_admin_libraries_mode_replace(), false, true)]);
    assert_eq!(picker.form.table.sel, 0);
    // a picker whose library is not known yet chooses nothing
    let mut unknown = RefreshPage::new(EntryId(0), 9);
    let out = step(&mut unknown, ScreenEvent::Activate(0), Some(0));
    assert_eq!(pops(&out), 0);
    assert!(SHARED.with(|s| s.borrow().chosen.is_none()));
}

#[test]
fn a_failed_request_shows_the_failure_and_the_page_stays() {
    let _g = nj_base::testlock::serial();
    let _admin = AdministratorForTest::new(SERVER, USER, true);
    let mut page = loaded(demo());
    scan_all(&mut page, true).remove(0).1.send(Err(PreferenceError::Unavailable)).unwrap();
    assert_eq!(pops(&tick(&mut page)), 0);
    assert_eq!(page.copy, msg::settings_admin_libraries_scan_failed());
    // a worker that never ran (its sender dropped) is a failure too, of the library it was for
    SHARED.with(|s| s.borrow_mut().chosen = Some((demo()[0].clone(), RefreshMode::ReplaceAll)));
    drop(commands(tick(&mut page)));
    assert_eq!(pops(&tick(&mut page)), 0);
    assert_eq!(page.copy, msg::settings_admin_libraries_refresh_failed("Movies"));
    assert!(crate::jf::seat::administrator(), "a failure is not a refusal");
    // and the next command can go
    assert_eq!(scan_all(&mut page, true).len(), 1);
}

/// **A 401 or 403 means the user is not an administrator any more**: the worker has demoted the
/// seat before it answers (`jf::admin`; the root stops listing the category) and the page leaves,
/// once.
#[test]
fn a_refusal_ends_the_administrator_and_the_page_leaves() {
    let _g = nj_base::testlock::serial();
    let _admin = AdministratorForTest::new(SERVER, USER, true);
    let mut page = loaded(demo());
    let (_, reply) = scan_all(&mut page, true).remove(0);
    crate::jf::seat::demote(SERVER, USER);
    reply.send(Err(PreferenceError::Refused)).unwrap();
    let mut out = tick(&mut page);
    out.extend(tick(&mut page));
    out.extend(tick(&mut page));
    assert!(!crate::jf::seat::administrator());
    assert_eq!(pops(&out), 1, "the page leaves once");
    assert!(commands(out).is_empty());
    // the picker over it leaves too
    let _admin = AdministratorForTest::new(SERVER, USER, true);
    let mut picker = RefreshPage::new(EntryId(0), 0);
    assert_eq!(pops(&tick(&mut picker)), 0);
    crate::jf::seat::demote(SERVER, USER);
    assert_eq!(pops(&tick(&mut picker)), 1);
}

/// **A page on its way out does not leave again.** Popped by BACK, it still ticks while it slides
/// out; a refusal landing then must not pop the page under it (at the root, that closes Settings).
/// Covered by its picker is not leaving: back on top, it still goes.
#[test]
fn a_page_on_its_way_out_does_not_pop_again() {
    let _g = nj_base::testlock::serial();
    fn popped<P: Machine<InnerHost, Ev = ScreenEvent<InnerHost>>>(page: &mut P) -> usize {
        step(page, ScreenEvent::WillLeave(Leave::ForGood), None);
        step(page, ScreenEvent::Unmount, None);
        crate::jf::seat::demote(SERVER, USER);
        pops(&tick(page))
    }
    {
        let _admin = AdministratorForTest::new(SERVER, USER, true);
        assert_eq!(popped(&mut loaded(demo())), 0, "the page is already going");
    }
    {
        let _admin = AdministratorForTest::new(SERVER, USER, true);
        let _list = loaded(demo());
        assert_eq!(popped(&mut RefreshPage::new(EntryId(0), 0)), 0, "the picker is already going");
    }
    let _admin = AdministratorForTest::new(SERVER, USER, true);
    let mut page = loaded(demo());
    step(&mut page, ScreenEvent::WillLeave(Leave::Deeper), None);
    step(&mut page, ScreenEvent::Cover, None);
    step(&mut page, ScreenEvent::Uncover, None);
    crate::jf::seat::demote(SERVER, USER);
    assert_eq!(pops(&tick(&mut page)), 1, "a page its picker covered still leaves");
}

/// A page covered by its picker does not leave or send under it; it does once it is back on top.
#[test]
fn a_covered_page_waits_until_it_is_on_top() {
    let _g = nj_base::testlock::serial();
    let _admin = AdministratorForTest::new(SERVER, USER, true);
    let mut page = loaded(demo());
    step(&mut page, ScreenEvent::Cover, None);
    SHARED.with(|s| s.borrow_mut().chosen = Some((demo()[2].clone(), RefreshMode::ScanFiles)));
    assert!(commands(tick(&mut page)).is_empty());
    step(&mut page, ScreenEvent::Uncover, None);
    assert_eq!(commands(tick(&mut page)).len(), 1);
}

/// **Every row, the outcomes under the title, the picker and the Scan All question fit in every
/// shipped language**, in every state the page draws.
#[test]
fn every_string_fits_in_every_language() {
    use crate::ui::decision_alert::{DecisionAlert, BODY_W, BUTTON_W};
    use crate::ui::widgets::Button;
    use nj_base::fontcov::advances::ShippedMeasure;
    let _g = nj_base::testlock::serial();
    let width = RouteLayout::panel().sectioned_table().w;
    let mut out = Vec::new();
    for language in SHIPPED {
        let _lang = language_on_this_thread_for_test(language);
        let tag = language.tag();
        for (state, load) in [("loading", Load::Loading), ("failed", Load::Failed), ("empty", Load::Ready(Vec::new())),
            ("one", Load::Ready(demo()[..1].to_vec())), ("ready", Load::Ready(demo()))] {
            for busy in [false, true] {
                let mut form = FormTable::<RowId, Act, SettingsPage>::new(BAND);
                style_page_table(&mut form.table);
                form.set(admin_form(&load, busy), None);
                out.extend(form.table.app_fit_failures(width, &format!("{tag} {state} busy={busy}")));
            }
        }
        let mut picker = FormTable::<RefreshMode, RefreshMode, SettingsPage>::new(BAND);
        style_page_table(&mut picker.table);
        picker.set(mode_form(), None);
        out.extend(picker.table.app_fit_failures(width, &format!("{tag} picker")));
        // the copy under each title, at the subtitle's line cap
        let notices = [Notice::None, Notice::ScanQueued, Notice::ScanFailed, Notice::RefreshQueued("TV Shows".into()),
            Notice::RefreshFailed("TV Shows".into())];
        let copies: Vec<String> = notices.iter().map(|n| n.text().into_owned())
            .chain([msg::settings_admin_libraries_mode_copy().to_string()]).collect();
        for copy in &copies {
            if RouteLayout::panel_subtitle(copy).with_measure(&ShippedMeasure).truncates(RouteLayout::panel().narrative.w) {
                out.push(format!("{tag}: {copy:?} is cut at the subtitle's line cap"));
            }
        }
        // the Scan All question: its words wrap inside the alert, its answers fit their pills
        let question = msg::settings_admin_libraries_scan_question();
        let body = msg::settings_admin_libraries_scan_question_body();
        if DecisionAlert::question_view(question).with_measure(&ShippedMeasure).truncates(BODY_W)
            || DecisionAlert::body_view(body).with_measure(&ShippedMeasure).truncates(BODY_W) {
            out.push(format!("{tag}: the Scan All question is cut"));
        }
        for label in [msg::settings_cancel_c(), msg::settings_admin_libraries_scan_all_action_c()] {
            let w = Button::pill_w_measured(label, crate::ui::theme::size::BODY, false, false, &ShippedMeasure);
            if w > BUTTON_W * crate::ui::fit::HEADROOM {
                out.push(format!("{tag}: {label:?} needs {w:.0}px of a {BUTTON_W}px pill"));
            }
        }
    }
    crate::ui::table::assert_no_fit_failures(&out);
}

/// The page's state covers what it shows: the list, the command in flight and the outcome.
#[test]
fn the_logical_state_moves_with_what_the_page_shows() {
    let _g = nj_base::testlock::serial();
    let _admin = AdministratorForTest::new(SERVER, USER, true);
    let mut page = loaded(demo());
    let before = page.state.hash();
    let sent = scan_all(&mut page, true);
    let pending = page.state.hash();
    assert_ne!(before, pending);
    sent.into_iter().next().unwrap().1.send(Ok(AdminAnswer::Queued)).unwrap();
    tick(&mut page);
    assert_ne!(page.state.hash(), pending);
    assert_eq!(page.crumb(&Cx { views: crate::stores::browse::DirectoryView::empty_for_test(), tick: Tick::default(),
        measure: &MEASURE, press: PressRead::default(), focus: FocusRead::default(), owner: InputOwner::Entry(EntryId(0)) })
        .as_deref(), Some(msg::settings_title()));
}

/// A library row cannot open its mode picker while a write is in flight, so a confirmed refresh is
/// never queued behind another write (where a second choice or leaving the page would drop it).
#[test]
fn a_library_row_is_inert_while_a_write_is_in_flight() {
    let _language = language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    let load = Load::Ready(vec![library('a', "Movies", Some("movies"))]);
    let opens = |busy| {
        let mut form = FormTable::<RowId, Act, SettingsPage>::new(BAND);
        form.set(admin_form(&load, busy), None);
        let i = form.index_of_key(RowKey(library_key(0))).expect("the library row");
        form.activate(i).is_some()
    };
    assert!(opens(false), "idle: the row opens its mode picker");
    assert!(!opens(true), "busy: the row is inert");
}
