use super::*;
use crate::browse::LibraryType;

fn tv_fixture(kind: LibraryType, total: usize) -> Fixture {
    let mut fixture = Fixture::new();
    let sid = crate::catalog::ServerId::from_raw(0);
    fixture.listing = fixture.listing.with_library_type(kind).with_total(total);
    fixture.directory = crate::browse::view::DirectorySnapshot::fixture(1, 0, vec![
        crate::browse::view::SectionView { sid: Some(sid), key: 1, kind: SecKind::Show,
            row: crate::browse::SrcRow { section: 0, title: "Television".into(), pinned: true, current: true, ..Default::default() } },
    ]);
    fixture
}

fn tv_page(fixture: &Fixture) -> LibraryScreen {
    let mut page = LibraryScreen::new(ENTRY, InstanceId(19), None);
    page.sync(&fixture.cx(None));
    page
}

/// A movie section listed as its collections: the fixture's Cinema section, 36 slots, the first
/// three of them collection rows.
fn collections_fixture(total: usize) -> Fixture {
    let mut fixture = Fixture::new();
    let sid = crate::catalog::ServerId::from_raw(0);
    let rows = (0..total.min(3)).map(|i| crate::catalog_fetch::PmsMovie {
        sid, rk: format!("{}", 50_001 + i), title: format!("Collection {i}"),
        kind: crate::catalog_fetch::KIND_COLLECTION, child_count: i as i64 + 1, ..Default::default()
    }).collect();
    fixture.listing = fixture.listing.with_library_type(LibraryType::Collections).with_total(total).with_page(0, rows);
    fixture
}

#[test]
fn every_library_kind_offers_the_type_selector_and_it_opens_its_own_menu() {
    let _guard = nj_base::testlock::serial();
    let movies = Fixture::new();
    let movie_page = movies.screen();
    assert_eq!(movie_page.toolbar_elems(), [SHUFFLE, SORT, FILTER, TYPE], "Movies / Collections is a real choice");
    assert!(<LibraryScreen as Focusable<HostFixture>>::place(&movie_page, &TYPE, &movies.cx(None), At::Drawn).is_some());
    let tab = movie_page.tab_pill(super::toolbar::Tab::Type(LibraryType::Primary), &movies.cx(None));
    assert_eq!(tab.label.to_str().unwrap(), "Movies");
    assert!(tab.selected, "the listed type is the active tab");
    let fixture = tv_fixture(LibraryType::Primary, 36);
    let mut page = tv_page(&fixture);
    assert_eq!(page.toolbar_elems(), [SHUFFLE, SORT, FILTER, TYPE]);
    let mut right = layout::left();
    for &elem in page.toolbar_elems() {
        let rect = page.toolbar_chip_rect(elem, &fixture.cx(None), At::Drawn);
        assert!(rect.x >= right);
        right = rect.x + rect.w;
    }
    assert!(right < layout::RIGHT);
    let mut output = Vec::new();
    let mut present = nj_machine::present::Present::new();
    page.activate(TYPE, false, &fixture.cx(Some(page.key(TYPE))),
        &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present));
    assert!(output.iter().any(|effect| matches!(effect.fx,
        Fx::App(AppFx::Library(LibraryReq::Menu { kind: crate::screens::registry::LibraryMenuKind::Type, .. })))));
}

#[test]
fn episode_navigation_and_page_jumps_follow_four_columns() {
    let _guard = nj_base::testlock::serial();
    let fixture = tv_fixture(LibraryType::Episodes, 36);
    let mut page = tv_page(&fixture);
    page.initial = false;
    assert_eq!(page.layout.cols(), 4);
    let mut engine = FocusEngine::new();
    let first = page.key(page.pair.detail.elems[0]);
    engine.set(OWNER, first, Some(page.pair.groups_config().detail), By::Restore);
    direction(&mut page, &mut engine, &fixture, Dir::Down);
    assert_eq!(page.grid_position(engine.current(OWNER)), Some((1, 0)));
    assert_eq!(engine.current(OWNER).unwrap().elem, page.pair.detail.elems[4]);
    let focused = engine.current(OWNER).unwrap();
    let rect = <LibraryScreen as Focusable<HostFixture>>::place(&page, &focused.elem, &fixture.cx(Some(focused)), At::SpringTarget).unwrap().rect;
    assert!((rect.w / rect.h - RowStyle::episode().w / RowStyle::episode().h).abs() < 0.001, "Litefin's 388 x 221.6 landscape picture");
    let mut output = Vec::new();
    let mut present = nj_machine::present::Present::new();
    page.command(LibraryCmd::Page(1), &fixture.cx(Some(focused)),
        &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present));
    assert!(output.iter().any(|effect| matches!(&effect.fx,
        Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::Elem(key) })))
            if key.elem == page.pair.detail.elems[12])));
}

#[test]
fn empty_episode_results_keep_type_selector_available() {
    let _guard = nj_base::testlock::serial();
    let fixture = tv_fixture(LibraryType::Episodes, 0);
    let mut page = tv_page(&fixture);
    page.grid_fade = Xfade::new();
    page.page_fade = Xfade::new();
    page.relayout(None);
    assert_eq!(page.readout, Readout::Empty);
    assert!(page.layout.grid_head);
    assert!(<LibraryScreen as Focusable<HostFixture>>::place(&page, &TYPE, &fixture.cx(None), At::Drawn).is_some());
    assert_eq!(page.active_tab(&fixture.cx(None)), super::toolbar::Tab::Type(LibraryType::Episodes));
}

#[test]
fn type_menu_command_preserves_plaintext_alert_control_keys() {
    let _guard = nj_base::testlock::serial();
    assert_ne!(TYPE, PLAINTEXT_CANCEL);
    assert_ne!(TYPE, PLAINTEXT_CONNECT);
    let fixture = tv_fixture(LibraryType::Primary, 36);
    let mut page = tv_page(&fixture);
    let mut output = Vec::new();
    let mut present = nj_machine::present::Present::new();
    assert_eq!(page.command(LibraryCmd::OpenMenu(crate::screens::registry::LibraryMenuKind::Type),
        &fixture.cx(None),
        &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present)), Handled::Yes);
    assert!(output.iter().any(|effect| matches!(effect.fx,
        Fx::App(AppFx::Library(LibraryReq::Menu { kind: crate::screens::registry::LibraryMenuKind::Type, .. })))));
}

#[test]
fn empty_tv_library_names_the_selected_listing_type() {
    let _guard = nj_base::testlock::serial();
    for (kind, expected) in [
        (LibraryType::Primary, "No shows in Television"),
        (LibraryType::Seasons, "No seasons in Television"),
        (LibraryType::Episodes, "No episodes in Television"),
    ] {
        let fixture = tv_fixture(kind, 0);
        let mut page = tv_page(&fixture);
        page.wanted = None;
        page.readout = Readout::Empty;
        let (caption, reason) = page.status_text(&fixture.cx(None));
        assert_eq!(caption.to_str().unwrap(), expected);
        assert!(reason.is_none());
    }
}

/// **Collections take no filters.** The listing carries neither the Unwatched nor the Genre
/// filter, so the heading row drops FILTER rather than offering a control that changes nothing,
/// and the TYPE chip names what is listed.
#[test]
fn a_collections_listing_hides_the_filter_control() {
    let _guard = nj_base::testlock::serial();
    let fixture = collections_fixture(36);
    let page = fixture.screen();
    assert_eq!(page.listed(), LibraryType::Collections);
    assert_eq!(page.toolbar_elems(), [SHUFFLE, SORT, TYPE]);
    assert!(<LibraryScreen as Focusable<HostFixture>>::place(&page, &FILTER, &fixture.cx(None), At::Drawn).is_none());
    assert_eq!(page.active_tab(&fixture.cx(None)), super::toolbar::Tab::Type(LibraryType::Collections));
}

/// An empty Collections answer is the ordinary empty read-out, worded for what was asked for, and
/// it keeps the heading row so TYPE can leave it.
#[test]
fn an_empty_collections_listing_says_so_and_keeps_the_type_selector() {
    let _guard = nj_base::testlock::serial();
    let fixture = collections_fixture(0);
    let mut page = fixture.screen();
    page.grid_fade = Xfade::new();
    page.page_fade = Xfade::new();
    page.relayout(None);
    assert_eq!(page.readout, Readout::Empty);
    assert!(page.layout.grid_head);
    assert!(<LibraryScreen as Focusable<HostFixture>>::place(&page, &TYPE, &fixture.cx(None), At::Drawn).is_some());
    let (caption, reason) = page.status_text(&fixture.cx(None));
    assert_eq!(caption.to_str().unwrap(), "No collections in Cinema");
    assert!(reason.is_none());
}

/// OK on a collection card asks for its page: the request names the row, and the app's shared
/// `activate_card` routes kind 4 to `ContentArg::Collection` (pinned in `app/input.rs`).
#[test]
fn ok_on_a_collection_card_requests_its_page() {
    let _guard = nj_base::testlock::serial();
    let fixture = collections_fixture(36);
    let mut page = fixture.screen();
    page.initial = false;
    let elem = page.pair.detail.elems[1];
    let mut output = Vec::new();
    let mut present = nj_machine::present::Present::new();
    assert_eq!(page.activate(elem, false, &fixture.cx(Some(page.key(elem))),
        &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present)), Handled::Yes);
    assert!(output.iter().any(|effect| matches!(&effect.fx,
        Fx::App(AppFx::Library(LibraryReq::Detail { rk, .. })) if rk == "50002")),
        "OK on a collection opens it, never plays it");
}

/// library-modes slice: the View Mode menu's view row draws its view on the page at once, with that
/// view's Items per row, and keeps it for this library's listing alone, as Litefin's page does
/// (Default Library View Mode is Settings' own); an unknown option is refused. A page opened on
/// the listing again draws its pick; another library, or another of its listings, the default.
#[test]
fn the_set_view_command_draws_the_view_at_once() {
    use crate::catalog::session::ui_prefs::{view_pick_key, LibraryView, SmallPosterColumns};
    use crate::screens::registry::PreferenceCmd;
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-modes-set-view");
    let fixture = Fixture::new();
    let mut page = fixture.screen();
    assert_eq!((page.layout.view(), page.layout.cols()), (LibraryView::Poster, 7), "today's grid");
    assert!(crate::catalog::session::ui_prefs::save(|p| p.small_poster_columns = SmallPosterColumns(12)));
    let mut output = Vec::new();
    let mut present = nj_machine::present::Present::new();
    let mut run = |page: &mut LibraryScreen, cmd| {
        output.clear();
        let handled = page.command(cmd, &fixture.cx(None), &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present));
        let picks: Vec<(String, LibraryView)> = output.drain(..).filter_map(|effect| match effect.fx {
            Fx::App(AppFx::Preferences(PreferenceCmd::LibraryView { key, view, .. })) => Some((key, view)),
            Fx::App(AppFx::Preferences(_)) => panic!("only the listing's pick is written"),
            _ => None,
        }).collect();
        (handled, picks)
    };
    assert_eq!(run(&mut page, LibraryCmd::SetView(1)), (Handled::Yes, vec![(view_pick_key(1, None), LibraryView::SmallPoster)]));
    assert_eq!((page.layout.view(), page.layout.cols(), page.target_layout.cols()), (LibraryView::SmallPoster, 12, 12));
    assert_eq!(run(&mut page, LibraryCmd::SetView(4)).1, [(view_pick_key(1, None), LibraryView::List)]);
    assert_eq!((page.layout.view(), page.layout.cols()), (LibraryView::List, 1));
    assert_eq!(run(&mut page, LibraryCmd::SetView(9)), (Handled::No, Vec::new()));
    assert_eq!(page.layout.view(), LibraryView::List, "a refused option changes nothing");

    // the pick as the write keeps it: this listing reopens in it, the rest keep the default
    assert!(crate::catalog::session::ui_prefs::save(|p| { p.library_view_picks.insert(view_pick_key(1, None), LibraryView::List); }));
    assert_eq!(fixture.screen().layout.view(), LibraryView::List, "the listing reopens in its pick");
    assert_eq!(crate::catalog::session::peek().ui_prefs.library_view, LibraryView::Poster, "the default is untouched");
    let mut collections = Fixture::new();
    collections.listing = collections.listing.with_library_type(LibraryType::Collections);
    assert_eq!(collections.screen().layout.view(), LibraryView::List, "a listing type without a pick takes its library's");
    assert!(crate::catalog::session::ui_prefs::save(|p| {
        p.library_view_picks.insert(view_pick_key(1, LibraryType::Collections.code().into()), LibraryView::Thumb);
    }));
    assert_eq!(collections.screen().layout.view(), LibraryView::Thumb, "its own pick wins");
    assert!(crate::catalog::session::ui_prefs::save(|p| p.library_view_picks.clear()));
    assert_eq!(fixture.screen().layout.view(), LibraryView::Poster);
}

/// library-modes slice: **the View Mode menu checks the view the page draws**, which the page hands
/// it as it opens the menu, not the one the preferences hold: here the pick drawn at once, whose
/// write has not landed, against an older pick the preferences still keep.
#[test]
fn the_view_mode_menu_checks_the_view_the_page_draws() {
    use crate::catalog::session::ui_prefs::{view_pick_key, LibraryView};
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-modes-menu-view");
    assert!(crate::catalog::session::ui_prefs::save(|p| { p.library_view_picks.insert(view_pick_key(1, None), LibraryView::List); }));
    let fixture = Fixture::new();
    let mut page = fixture.screen();
    let mut out = Vec::new();
    let mut present = nj_machine::present::Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(19)), &mut present);
    assert_eq!(page.command(LibraryCmd::SetView(3), &fixture.cx(None), &mut fx), Handled::Yes);
    assert_eq!(page.activate(TYPE, false, &fixture.cx(Some(page.key(TYPE))), &mut fx), Handled::Yes);
    drop(fx);
    let (kind, anchor, target, view) = out.into_iter().find_map(|effect| match effect.fx {
        Fx::App(AppFx::Library(LibraryReq::Menu { kind, anchor, target, view })) => Some((kind, anchor, target, view)),
        _ => None,
    }).expect("TYPE opens its menu");
    assert_eq!(view, Some(LibraryView::Banner), "the page hands the menu the view it draws");
    let mut menu = menu::LibraryMenu::new(EntryId(99), crate::screens::registry::LibraryMenuArg {
        host: InstanceId(19), target, kind, anchor, view });
    let mut present = nj_machine::present::Present::new();
    menu.step(&ScreenEvent::Mount, &fixture.cx(None), &mut Effects::new(&mut Vec::new(), MachineId::Instance(InstanceId(20)), &mut present));
    assert_eq!(menu.view_checks(), [false, false, false, true, false], "Banner is checked, not the stored List");
}

// ---- library-modes slice: the banner view's art, through the page and a live browse store ----

const BANNER_LIBRARY: &str = "ba0e1000000000000000000000000000";

/// A loopback Jellyfin with one film library of twelve titles, each with a Banner image that a
/// listing read carries only when it asks for it (`EnableImageTypes`), as the server answers.
fn banner_server() -> crate::jf::Fake {
    crate::jf::Fake::new("library-banner", |path| {
        if path.starts_with("/UserViews") {
            return crate::jf::fake_page(vec![serde_json::json!({"Id": BANNER_LIBRARY, "Name": "Films", "CollectionType": "movies"})]);
        }
        let banner = path.contains("Banner");
        crate::jf::fake_page((0..12u32).map(|n| {
            let mut tags = serde_json::json!({"Primary": "p"});
            if banner { tags["Banner"] = "b".into(); }
            serde_json::json!({"Id": format!("ba0e2{n:08x}0000000000000000000"), "Name": format!("Film {n:02}"),
                "Type": "Movie", "ImageTags": tags})
        }).collect())
    })
}

/// A browse store whose current section is the server's film library, nothing read yet.
fn banner_store(fake: &crate::jf::Fake) -> crate::stores::Stores {
    let other = crate::catalog::register_for_test("library-banner-other", "127.0.0.1", 9, "fixture", "fixture");
    let stores = crate::stores::Stores::default();
    {
        let mut browse = stores.browse.borrow_mut();
        browse.seed_registered_table_for_test([fake.client.id(), other]);
        browse.append_section_for_test(0, crate::jf::ids::intern(BANNER_LIBRARY), "Films", SecKind::Movie);
        browse.prepare_page_for_test(fake.client.id());
    }
    assert!(stores.browse_run(BrowseCmd::SetCur(4)), "the appended library is the fifth section");
    stores
}

/// The listing page reads the server has answered so far.
fn listing_reads(fake: &crate::jf::Fake) -> Vec<String> {
    fake.paths().into_iter().filter(|p| p.starts_with("/Items?") && p.contains("StartIndex=")).collect()
}

/// Pump the store until `done` holds for its listing, or for about `ms`.
fn settle(stores: &crate::stores::Stores, ms: u64, done: impl Fn(crate::stores::browse::ListingView<'_>) -> bool) {
    for _ in 0..ms / 5 {
        let _ = stores.browse.borrow_mut().pump();
        if done(stores.browse.borrow_mut().listing_snapshot().view()) { return; }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The page sees the store's publication, as the app hands it each frame.
fn publish(fixture: &mut Fixture) {
    let publication = fixture.stores.as_ref().unwrap().capture_browse(&mut fixture.directory);
    (fixture.listing, fixture.hubs) = (publication.listing, publication.section_hubs);
}

/// One command, then one Tick, through the page; every Browse command they emit runs on the store.
fn view_then_tick(page: &mut LibraryScreen, fixture: &mut Fixture, at: u8) {
    publish(fixture);
    let mut out = Vec::new();
    let mut present = nj_machine::present::Present::new();
    assert_eq!(page.command(LibraryCmd::SetView(at), &fixture.cx(None),
        &mut Effects::new(&mut out, MachineId::Instance(InstanceId(19)), &mut present)), Handled::Yes);
    page.step(&ScreenEvent::Tick(Tick::default()), &fixture.cx(None),
        &mut Effects::new(&mut out, MachineId::Instance(InstanceId(19)), &mut present));
    for effect in out {
        if let Fx::App(AppFx::Store(StoreId::Browse, StoreCmd::Browse(cmd))) = effect.fx {
            fixture.stores.as_ref().unwrap().browse_run(cmd);
        }
    }
}

fn banners(listing: crate::stores::browse::ListingView<'_>) -> Vec<bool> {
    (0..listing.total().max(0) as usize).map(|i| listing.item(i).is_some_and(|row| !row.banner.is_empty())).collect()
}

/// **Picking the banner view reads a listing held without banners again, with them.** The pages
/// were read while the library drew posters; a switch to thumbs, the list or small posters reads
/// nothing, and the banner view's next read asks every title's Banner and replaces the held pages.
/// The pick's own write is not run: the read must not wait for it to land.
#[test]
fn the_banner_view_reads_a_listing_held_without_banners_again() {
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-modes-banner-requery");
    crate::catalog::reset_servers_for_test();
    struct Reset;
    impl Drop for Reset { fn drop(&mut self) { crate::catalog::reset_servers_for_test(); } }
    let _reset = Reset;
    let fake = banner_server();
    let mut fixture = Fixture::new();
    fixture.stores = Some(banner_store(&fake));
    settle(fixture.stores.as_ref().unwrap(), 5000, |listing| listing.total() >= 0);
    assert_eq!(listing_reads(&fake).len(), 1, "{:?}", fake.paths());
    assert!(!listing_reads(&fake)[0].contains("Banner"), "the poster view asks no banners");
    publish(&mut fixture);
    assert_eq!(banners(fixture.listing.view()), [false; 12]);
    let mut page = fixture.screen();
    for at in [2, 4, 1] {
        view_then_tick(&mut page, &mut fixture, at);
        settle(fixture.stores.as_ref().unwrap(), 150, |_| false);
        assert_eq!(listing_reads(&fake).len(), 1, "view {at} reads nothing new");
    }
    view_then_tick(&mut page, &mut fixture, 3);
    assert_eq!(page.layout.view(), crate::catalog::session::ui_prefs::LibraryView::Banner);
    settle(fixture.stores.as_ref().unwrap(), 5000, |listing| banners(listing).iter().filter(|b| **b).count() == 12);
    let reads = listing_reads(&fake);
    assert_eq!(reads.len(), 2, "one read of the listing again: {reads:?}");
    assert!(reads[1].contains("EnableImageTypes=Primary%2CBackdrop%2CLogo%2CThumb%2CBanner"), "{}", reads[1]);
    publish(&mut fixture);
    assert_eq!(banners(fixture.listing.view()), [true; 12], "every held card has its banner");
    for at in [2, 3] {
        view_then_tick(&mut page, &mut fixture, at);
        settle(fixture.stores.as_ref().unwrap(), 150, |_| false);
        assert_eq!(listing_reads(&fake).len(), 2, "view {at} reads nothing new");
    }
}

/// **A page read without banners that lands after the banner view opened is not kept**: the
/// listing's first page is asked again, with banners, rather than drawing backdrop fallbacks.
#[test]
fn a_page_read_without_banners_landing_in_the_banner_view_is_read_again() {
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-modes-banner-in-flight");
    crate::catalog::reset_servers_for_test();
    struct Reset;
    impl Drop for Reset { fn drop(&mut self) { crate::catalog::reset_servers_for_test(); } }
    let _reset = Reset;
    let fake = banner_server();
    let mut fixture = Fixture::new();
    fixture.stores = Some(banner_store(&fake));
    let (release, done) = fixture.stores.as_ref().unwrap().browse.borrow_mut().spawn_page_for_test(fake.client, "plain");
    publish(&mut fixture);
    let mut page = fixture.screen();
    view_then_tick(&mut page, &mut fixture, 3);
    release.send(()).unwrap();
    done.recv().unwrap();
    settle(fixture.stores.as_ref().unwrap(), 5000, |listing| listing.total() >= 0 && !listing_reads(&fake).is_empty());
    publish(&mut fixture);
    let listing = fixture.listing.view();
    assert_ne!(listing.item(0).map(|row| row.title.as_str()), Some("plain"), "the page without banners is dropped");
    assert_eq!(banners(listing), [true; 12]);
    let reads = listing_reads(&fake);
    assert_eq!(reads.len(), 1, "{reads:?}");
    assert!(reads[0].contains("Banner"), "{}", reads[0]);
}

/// The dev/scenario path to a listing type: `SetType` is the menu row's own edit, addressed to the
/// section on the page.
#[test]
fn the_set_type_command_is_the_menu_rows_edit() {
    let _guard = nj_base::testlock::serial();
    let fixture = Fixture::new();
    let mut page = fixture.screen();
    let mut output = Vec::new();
    let mut present = nj_machine::present::Present::new();
    assert_eq!(page.command(LibraryCmd::SetType(LibraryType::Collections), &fixture.cx(None),
        &mut Effects::new(&mut output, MachineId::Instance(InstanceId(19)), &mut present)), Handled::Yes);
    assert!(matches!(page.pending.grid(), Some((_, GridAction::LibraryType(LibraryType::Collections)))),
        "the command stages the same grid transaction the TYPE menu's row does");
}

/// **An empty answer under shelves stands below its heading, not on a shelf.** The fixed status
/// region sits a third of the way down the panel, which with shelves above the grid is the middle
/// of a shelf: the read-out drew over the posters. The document reserves one grid pitch under the
/// heading row instead, and the read-out stands in it and scrolls with the page.
#[test]
fn an_empty_answer_under_shelves_stands_below_its_heading() {
    let _guard = nj_base::testlock::serial();
    let mut fixture = Fixture::shelves(&["Recently Added"], 6);
    fixture.listing = fixture.listing.clone().with_library_type(LibraryType::Collections).with_fetch(SecFetch::Ready, 0);
    let mut page = fixture.screen();
    page.grid_fade = Xfade::new();
    page.page_fade = Xfade::new();
    page.relayout(None);
    assert_eq!(page.readout, Readout::Empty);
    assert_eq!(page.shelves.len(), 1);
    let (top, h) = page.layout.empty_band().expect("an empty answer reserves its band");
    assert_eq!(top, page.layout.grid_top(), "directly under the heading row");
    assert!(page.layout.doc_h() >= top + h, "the band is part of the document, so it can scroll into view");
    let frame = page.status_frame();
    let shelf_bottom = page.layout.shelf_y(0, page.scroll.pos) + page.layout.shelf_pitch(0);
    assert!(frame.y >= shelf_bottom, "the read-out ({}) must not overlap the shelf above ({shelf_bottom})", frame.y);
}
