//! Owned engine ports for requested kinds, source-row seating and document navigation.
use super::*;
use crate::ui::fixture::{FixtureArg, FixtureMeasure};
use crate::ui::focus::{FocusEngine, Outcome};
use nj_machine::machine::{Host, InputOwner, Tick};

struct TestHost;

#[derive(Clone, Copy)]
struct Views<'a> {
    listing: crate::stores::browse::ListingView<'a>,
    directory: crate::stores::browse::DirectoryView<'a>,
    hubs: crate::stores::browse::HubsView<'a>,
}
impl Host for TestHost {
    type Arg = FixtureArg;
    type Fx = AppFx;
    type Msg = AppMsg;
    type Elem = u32;
    type Views<'a> = Views<'a>;
    type Init = FixtureArg;
    type Memory = PageMemory;
}
impl LibraryLike for TestHost {
    fn listing<'a>(cx: &Cx<'a, Self>) -> crate::stores::browse::ListingView<'a> {
        cx.views.listing
    }
    fn directory<'a>(cx: &Cx<'a, Self>) -> crate::stores::browse::DirectoryView<'a> {
        cx.views.directory
    }
    fn section_hubs<'a>(cx: &Cx<'a, Self>) -> crate::stores::browse::HubsView<'a> {
        cx.views.hubs
    }
}
const ENTRY: EntryId = EntryId(81);
const OWNER: InputOwner = InputOwner::Entry(ENTRY);
struct Fixture {
    _stores: crate::stores::Stores,
    listing: crate::stores::browse::ListingSnapshot,
    directory: crate::stores::browse::DirectorySnapshot,
    hubs: crate::stores::browse::HubsSnapshot,
    sections: Vec<crate::stores::browse::SectionView>,
    epoch: u32,
}
impl Fixture {
    fn new(libraries: usize, items: usize, shelves: usize) -> Self {
        let stores = crate::stores::Stores::default();
        stores.browse.borrow_mut().seed_two_source_table_for_test();
        stores.browse_run(BrowseCmd::SetCur(0));
        let titles: Vec<_> = (0..shelves)
            .map(|i| format!("Synthetic shelf {i}"))
            .collect();
        let titles: Vec<_> = titles.iter().map(String::as_str).collect();
        // Zero shelves is the first-paint window having closed with no answer (the set is
        // settled and empty) — a section reveal waits for its shelves to settle.
        stores.browse.borrow_mut().seed_shelves_for_test(0, &titles, 4);
        let epoch = stores.browse.borrow().table_epoch_for_test();
        let sid = crate::catalog::ServerId::UNSET;
        let sections = (0..libraries)
            .map(|i| crate::stores::browse::SectionView {
                // `SectionView` no longer carries an ownership bit at all (issue #100/#165 — see
                // `screens/library/tests.rs`'s `a_single_favourite_library_draws_no_selector`), so
                // there is nothing left here to vary with the library count.
                sid: Some(sid),
                key: i as i64 + 1,
                kind: SecKind::Movie,
                row: crate::stores::browse::SrcRow {
                    section: i,
                    title: format!("Library {i}"),
                    pinned: true,
                    current: i == 0,
                    ..Default::default()
                },
            })
            .collect();
        let listing = stores.browse.borrow_mut().listing_snapshot();
        let hubs = stores.browse.borrow_mut().hubs_snapshot();
        let mut fixture = Self {
            listing,
            directory: Default::default(),
            hubs,
            _stores: stores,
            sections,
            epoch,
        };
        fixture.publish(0, items);
        fixture
    }
    fn publish(&mut self, current: usize, items: usize) {
        let sid = crate::catalog::ServerId::UNSET;
        let kind = if self
            .sections
            .get(current)
            .is_some_and(|section| section.kind == SecKind::Show)
        {
            1
        } else {
            0
        };
        self.directory = crate::stores::browse::DirectorySnapshot::fixture(
            self.epoch,
            current,
            self.sections.clone(),
        );
        self.listing = crate::stores::browse::ListingSnapshot::fixture(
            sid,
            (0..items)
                .map(|i| {
                    Some(crate::catalog_fetch::PmsMovie {
                        sid,
                        kind,
                        rk: format!("{}", i + 1),
                        ..Default::default()
                    })
                })
                .collect(),
            vec![
                ("A".into(), items as i64 / 2),
                ("Z".into(), items as i64 - items as i64 / 2),
            ],
        )
        .with_section(self.epoch, current as i64 + 1);
    }
    fn cx(&self, engine: &FocusEngine<u32>) -> Cx<'_, TestHost> {
        Cx {
            views: Views {
                listing: self.listing.view(),
                directory: self.directory.view(),
                hubs: self.hubs.view(),
            },
            tick: Tick::default(),
            measure: &FixtureMeasure,
            focus: engine.read(OWNER),
            press: Default::default(),
            owner: OWNER,
        }
    }
    fn screen(&self) -> LibraryScreen {
        let mut page = LibraryScreen::new(ENTRY, InstanceId(19), None);
        page.sync(&self.cx(&FocusEngine::new()));
        page
    }
    fn step(
        &self,
        page: &mut LibraryScreen,
        engine: &mut FocusEngine<u32>,
        event: ScreenEvent<TestHost>,
    ) -> Vec<AppFx> {
        let mut queue = std::collections::VecDeque::from([event]);
        let mut apps = Vec::new();
        let mut present = nj_machine::present::Present::new();
        while let Some(event) = queue.pop_front() {
            let mut out = Vec::new();
            page.step(
                &event,
                &self.cx(engine),
                &mut Effects::new(&mut out, MachineId::Instance(InstanceId(19)), &mut present),
            );
            if let ScreenEvent::Enter(Enter::Fresh { focus }) = event {
                if let Outcome::Moved { from, to, by } =
                    engine.enter(OWNER, page, focus, None, &self.cx(engine))
                {
                    queue.push_back(ScreenEvent::FocusMoved { from, to, by });
                }
            }
            for effect in out {
                match effect.fx {
                    Fx::Remember { group, elem } => engine.remember_projected(ENTRY, group, elem),
                    Fx::Deliver(_, Delivery::Screen(event)) => queue.push_back(event),
                    Fx::App(app) => apps.push(app),
                    _ => {}
                }
            }
        }
        apps
    }
    fn direction(&self, page: &mut LibraryScreen, engine: &mut FocusEngine<u32>, dir: Dir) {
        let mut links = Vec::new();
        <LibraryScreen as Screen<TestHost>>::links(page, &mut links);
        if let Outcome::Moved { from, to, by } =
            engine.move_dir(OWNER, page, &links, dir, &self.cx(engine))
        {
            self.step(page, engine, ScreenEvent::FocusMoved { from, to, by });
        }
    }
}
#[test]
fn shows_requested_before_discovery_stays_loading_and_never_fetches_the_foreign_movie_listing() {
    let _guard = nj_base::testlock::serial();
    let mut fixture = Fixture::new(0, 12, 0);
    fixture.directory = Default::default();
    let shows = crate::screens::registry::LibrarySectionIdentity { sid: crate::catalog::ServerId::UNSET, key: 2 };
    let mut page = LibraryScreen::new(ENTRY, InstanceId(19), Some(shows.clone()));
    let mut engine = FocusEngine::new();
    for i in 0..30 {
        let effects = fixture.step(
            &mut page,
            &mut engine,
            ScreenEvent::Tick(Tick {
                ms: i * 16,
                dt_us: 16_000,
            }),
        );
        assert_eq!(page.wanted, Some(shows.clone()));
        assert_eq!(page.readout, Readout::Loading);
        assert!(page.pair.detail.elems.is_empty());
        assert!(!effects.iter().any(|effect| matches!(
            effect,
            AppFx::Store(_, StoreCmd::Browse(BrowseCmd::Addressed { .. }))
        )));
    }
    let sid = crate::catalog::ServerId::UNSET;
    fixture.sections = vec![
        crate::stores::browse::SectionView {
            sid: Some(sid),
            key: 1,
            kind: SecKind::Movie,
            row: crate::stores::browse::SrcRow {
                section: 0,
                title: "Movies".into(),
                pinned: true,
                ..Default::default()
            },
        },
        crate::stores::browse::SectionView {
            sid: Some(sid),
            key: 2,
            kind: SecKind::Show,
            row: crate::stores::browse::SrcRow {
                section: 1,
                title: "Shows".into(),
                pinned: true,
                ..Default::default()
            },
        },
    ];
    fixture.publish(0, 12);
    let effects = fixture.step(&mut page, &mut engine, ScreenEvent::Tick(Tick::default()));
    assert!(effects.iter().any(|effect| matches!(effect,
        AppFx::Store(_, StoreCmd::Browse(BrowseCmd::Addressed { target,
            work: LibraryWork::Commit { select: true, .. } })) if target.section == 2)));
    assert!(!effects.iter().any(|effect| matches!(effect,
        AppFx::Store(_, StoreCmd::Browse(BrowseCmd::Addressed { target, .. })) if target.section == 1)));
    assert!(page.pair.detail.elems.is_empty());
    fixture.publish(1, 12);
    fixture.step(
        &mut page,
        &mut engine,
        ScreenEvent::StoreChanged(StoreId::Browse.ord(), 1),
    );
    assert_eq!(page.kind, SecKind::Show);
    assert_eq!(page.wanted, None);
    assert_eq!(page.readout, Readout::Grid);
    assert_eq!(page.pair.detail.elems.len(), 12);
    assert!((0..12).all(|i| fixture.listing.view().item(i).unwrap().kind == 1));
}

#[test]
fn source_controls_and_document_groups_match_bare_shelves_full_and_failed_content() {
    let _guard = nj_base::testlock::serial();
    for (libraries, items, shelves, failed) in [
        (0, 0, 0, false),
        (2, 0, 2, false),
        (2, 12, 2, false),
        // A SINGLE favourite (issue #100/#165) never contributes a selector group any more —
        // `SectionView` carries no ownership bit to make it ambiguous, see
        // `screens/library/tests.rs`'s `a_single_favourite_library_draws_no_selector`. This tuple
        // keeps the 1-library case in the census below, now asserting its ABSENCE rather than its
        // presence.
        (1, 12, 0, false),
        (2, 0, 2, true),
    ] {
        let mut fixture = Fixture::new(libraries, items, shelves);
        if libraries == 0 {
            fixture.directory = Default::default();
        }
        if failed {
            fixture.listing = fixture.listing.clone().with_fetch(SecFetch::Failed, -1);
        }
        let mut page = fixture.screen();
        page.initial = false;
        let mut engine = FocusEngine::new();
        let mut groups = Vec::new();
        page.groups(&fixture.cx(&engine), &mut groups);
        // The page shows one library: no row of library pills leads the document.
        let mut expected = Vec::new();
        expected.push(page.tabs);
        expected.extend(page.shelves.iter().map(|shelf| shelf.group));
        assert_eq!(page.shelves.len(), shelves);
        // An empty answer keeps the heading row (its View Mode leaves the empty listing); only a
        // failure or the absence of any library drops it.
        let head = items > 0 || (libraries > 0 && !failed);
        if head {
            expected.push(page.toolbar_group());
        }
        if failed {
            expected.push(STATUS_GROUP);
        }
        if page.pair.master.shown() {
            expected.push(page.pair.groups_config().master);
        }
        if items > 0 {
            expected.push(page.pair.groups_config().detail);
        }
        assert_eq!(
            groups.iter().map(|group| group.id).collect::<Vec<_>>(),
            expected
        );
        for control in [SORT, FILTER] {
            assert_eq!(
                page.place(&control, &fixture.cx(&engine), At::SpringTarget)
                    .is_some(),
                head
            );
        }
        if expected.is_empty() {
            continue;
        }
        fixture.step(
            &mut page,
            &mut engine,
            ScreenEvent::Enter(Enter::Fresh {
                focus: FocusTarget::ContainerGroup(expected[0]),
            }),
        );
        for wanted in expected.iter().skip(1) {
            fixture.direction(&mut page, &mut engine, Dir::Down);
            assert_eq!(
                page.group_of(&engine.current(OWNER).unwrap().elem, &fixture.cx(&engine)),
                Some(*wanted)
            );
        }
        if items == 0 {
            let at_end = engine.current(OWNER);
            fixture.direction(&mut page, &mut engine, Dir::Down);
            assert_eq!(
                engine.current(OWNER),
                at_end,
                "shelves/status are the real foot when no grid exists"
            );
        }
        // The foot boundary must not strand Retry: Up still returns through
        // the preceding document blocks, just as ordinary grid/toolbar Up does.
        for wanted in expected[..expected.len() - 1].iter().rev() {
            fixture.direction(&mut page, &mut engine, Dir::Up);
            assert_eq!(
                page.group_of(&engine.current(OWNER).unwrap().elem, &fixture.cx(&engine)),
                Some(*wanted),
                "Up must retrace the document, including Retry's preceding shelf"
            );
        }
        if items > 0 {
            let heading = page.toolbar_group();
            fixture.step(
                &mut page,
                &mut engine,
                ScreenEvent::Enter(Enter::Fresh {
                    focus: FocusTarget::ContainerGroup(heading),
                }),
            );
            let key = engine.current(OWNER).unwrap();
            assert!(
                [SHUFFLE, SORT, FILTER, TYPE].contains(&key.elem),
                "Source is never a toolbar stop"
            );
            assert_eq!(
                groups
                    .iter()
                    .find(|group| group.id == page.toolbar_group())
                    .unwrap()
                    .len,
                4
            );
            for _ in 0..3 { fixture.direction(&mut page, &mut engine, Dir::Left); }
            assert_eq!(engine.current(OWNER).unwrap().elem, SHUFFLE);
            fixture.direction(&mut page, &mut engine, Dir::Left);
            assert_eq!(engine.current(OWNER).unwrap().elem, SHUFFLE);
            fixture.direction(&mut page, &mut engine, Dir::Right);
            assert_eq!(engine.current(OWNER).unwrap().elem, SORT);
            fixture.direction(&mut page, &mut engine, Dir::Right);
            assert_eq!(engine.current(OWNER).unwrap().elem, FILTER);
            fixture.direction(&mut page, &mut engine, Dir::Left);
            assert_eq!(engine.current(OWNER).unwrap().elem, SORT);
        }
    }
}

/// How the page was reached, as far as the focus engine can tell: a pointer click on the strip's
/// tab, a keyboard OK on it, or a boot/trigger open with nothing focused at all.
/// The first library of `kind` in the fixture's table, as the rail's popover addresses it.
fn section_of(fixture: &Fixture, kind: SecKind) -> crate::screens::registry::LibrarySectionIdentity {
    let section = fixture.sections.iter().find(|s| s.kind == kind).expect("the fixture lists that kind");
    crate::screens::registry::LibrarySectionIdentity { sid: section.sid.expect("a server"), key: section.key }
}

#[derive(Clone, Copy, Debug)]
enum Opened {
    Pointer,
    Keyboard,
    Unfocused,
}

/// Open a Library of `kind` whose A–Z grid is already prepared and whose own shelves have NOT
/// landed yet, and run it to its first seat.
fn opened_before_its_shelves(kind: SecKind, opened: Opened) -> (Fixture, LibraryScreen, FocusEngine<u32>) {
    let mut fixture = Fixture::new(1, 24, 0);
    for section in &mut fixture.sections { section.kind = kind; }
    fixture.publish(0, 24);
    let mut page = LibraryScreen::new(ENTRY, InstanceId(19), None);
    let mut engine = FocusEngine::new();
    let tab = FocusKey { entry: ENTRY, elem: crate::ui::dispatch::STRIP_BASE + 1 };
    match opened {
        Opened::Pointer => { engine.set(OWNER, tab, Some(STRIP), By::Pointer); }
        Opened::Keyboard => { engine.set(OWNER, tab, Some(STRIP), By::Dir); }
        Opened::Unfocused => {}
    }
    fixture.step(&mut page, &mut engine, ScreenEvent::Mount);
    for i in 0..3 {
        fixture.step(&mut page, &mut engine, ScreenEvent::Tick(Tick { ms: i * 16, dt_us: 16_000 }));
    }
    (fixture, page, engine)
}

/// The shelves arrive: published by the store, observed by the page, a few frames run.
fn land_shelves(fixture: &mut Fixture, page: &mut LibraryScreen, engine: &mut FocusEngine<u32>) {
    fixture._stores.browse.borrow_mut().seed_shelves_for_test(0, &["Synthetic shelf 0", "Synthetic shelf 1"], 4);
    fixture.hubs = fixture._stores.browse.borrow_mut().hubs_snapshot();
    fixture.step(page, engine, ScreenEvent::StoreChanged(StoreId::Browse.ord(), 1));
    for i in 3..6 {
        fixture.step(page, engine, ScreenEvent::Tick(Tick { ms: i * 16, dt_us: 16_000 }));
    }
    assert_eq!(page.shelves.len(), 2, "the landing must reach the page's document");
}

/// **Field report, TV debug build of main a788b27a:** the Movies tab was clicked, the screen
/// cold-opened with its grid already prepared, `libhubs: section 0 landed 7 shelves` arrived
/// AFTER that, and the first DOWN put focus in the "All" block instead of on a shelf.
///
/// The page seats its own default focus on the document's first block the first frame it has
/// one. With the grid prepared and the shelves still in flight that block is the grid's heading
/// row, so focus sat on SORT; the shelves then committed above it (the page is at its head, so
/// `SecHubs::commit_staged` rightly lets them in) and pushed the seated control 2 × a shelf pitch
/// down, off the panel. Nothing re-seated, so the first DOWN walked on from the heading into the
/// grid. A seat nobody chose must follow the document's head until somebody moves — the same seat
/// the page takes when the shelves happen to land first. Held for both library kinds and every
/// entry path, because none of them is involved in the fault.
#[test]
fn a_shelf_landing_after_the_head_seat_moves_that_seat_onto_the_first_shelf() {
    let _guard = nj_base::testlock::serial();
    for kind in [SecKind::Movie, SecKind::Show] {
        for opened in [Opened::Pointer, Opened::Keyboard, Opened::Unfocused] {
            let (mut fixture, mut page, mut engine) = opened_before_its_shelves(kind, opened);
            assert_eq!(
                engine.current(OWNER).and_then(|key| page.group_of(&key.elem, &fixture.cx(&engine))),
                Some(page.pair.groups_config().detail),
                "{kind:?}/{opened:?}: with no shelves yet, the page seats the grid's first title (Litefin)"
            );
            land_shelves(&mut fixture, &mut page, &mut engine);
            assert_eq!(
                engine.current(OWNER),
                Some(page.key(page.shelves[0].elems[0])),
                "{kind:?}/{opened:?}: the landing must carry the page's own seat onto the first shelf's first card"
            );
            fixture.direction(&mut page, &mut engine, Dir::Down);
            assert_eq!(
                engine.current(OWNER),
                Some(page.key(page.shelves[1].elems[0])),
                "{kind:?}/{opened:?}: DOWN walks the shelves, never jumping to the grid's heading or the grid"
            );
        }
    }
}

/// **Focus first item in Library** (player-settings slice): off, a library opens on its tabs, and
/// its shelves landing leave that seat where it is.
#[test]
fn focus_first_item_off_opens_a_library_on_its_tabs() {
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-focus-first-item");
    assert!(crate::catalog::session::ui_prefs::save(|p| p.focus_first_item_off = true));
    for kind in [SecKind::Movie, SecKind::Show] {
        let (mut fixture, mut page, mut engine) = opened_before_its_shelves(kind, Opened::Unfocused);
        let group = |fixture: &Fixture, page: &LibraryScreen, engine: &FocusEngine<u32>|
            engine.current(OWNER).and_then(|key| page.group_of(&key.elem, &fixture.cx(engine)));
        assert_eq!(group(&fixture, &page, &engine), Some(page.tabs), "{kind:?}: the tabs, not the first title");
        land_shelves(&mut fixture, &mut page, &mut engine);
        assert_eq!(group(&fixture, &page, &engine), Some(page.tabs), "{kind:?}: the shelves landing keep the seat");
    }
    assert!(crate::catalog::session::ui_prefs::save(|p| p.focus_first_item_off = false));
    let (fixture, page, engine) = opened_before_its_shelves(SecKind::Movie, Opened::Unfocused);
    assert_eq!(engine.current(OWNER).and_then(|key| page.group_of(&key.elem, &fixture.cx(&engine))),
        Some(page.pair.groups_config().detail), "on: the first title, as every build before the setting");
}

/// **Items per row** (look-settings slice): a Library built after the setting lays its grid out at
/// that many posters through every relayout; one already built keeps its count until it is built
/// again.
#[test]
fn items_per_row_lays_the_grid_out_when_the_page_is_built() {
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-items-per-row");
    let (mut fixture, mut before, mut engine) = opened_before_its_shelves(SecKind::Movie, Opened::Unfocused);
    assert_eq!(before.layout.cols(), crate::ui::poster_grid::COLS, "seven by default");
    assert!(crate::catalog::session::ui_prefs::save(|p| p.grid_columns = crate::catalog::session::GridColumns(5)));
    land_shelves(&mut fixture, &mut before, &mut engine);
    assert_eq!(before.layout.cols(), crate::ui::poster_grid::COLS, "a built page keeps its grid");
    let (mut fixture, mut page, mut engine) = opened_before_its_shelves(SecKind::Movie, Opened::Unfocused);
    land_shelves(&mut fixture, &mut page, &mut engine);
    for layout in [&page.layout, &page.target_layout] {
        assert_eq!(layout.cols(), 5);
        assert_eq!(layout.style().w, crate::ui::poster_grid::style_for(5).w, "five posters fill the band");
    }
}

/// …and only a seat nobody chose. Once the user has moved, a landing is not allowed to take
/// focus away from where they put it.
#[test]
fn a_shelf_landing_never_moves_a_seat_the_user_chose() {
    let _guard = nj_base::testlock::serial();
    let (mut fixture, mut page, mut engine) = opened_before_its_shelves(SecKind::Movie, Opened::Pointer);
    fixture.direction(&mut page, &mut engine, Dir::Right);
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[1])));
    land_shelves(&mut fixture, &mut page, &mut engine);
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[1])), "the user's own move outranks the page's seat");
}

/// Pressing OK on the page's own seat is a choice as surely as moving is, and it moves nothing
/// (no `FocusMoved` reports it): opening Type from the head seat and having the shelves land while
/// its menu is up must bring the reader back to Type, not to a shelf.
#[test]
fn a_shelf_landing_never_moves_a_seat_the_user_activated() {
    let _guard = nj_base::testlock::serial();
    let (mut fixture, mut page, mut engine) = opened_before_its_shelves(SecKind::Movie, Opened::Keyboard);
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[0])));
    let first = page.pair.detail.elems[0];
    fixture.step(&mut page, &mut engine, ScreenEvent::Activate(first));
    land_shelves(&mut fixture, &mut page, &mut engine);
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[0])), "an activated seat is the user's");
}

/// …and the press is claimed where it STARTS, not where it commits: OK-down on the seat arms a
/// delayed press whose activation the dispatcher only delivers if focus is still on that key, so a
/// landing observed between the two would move focus and silently drop the press.
#[test]
fn a_shelf_landing_never_moves_a_seat_the_user_began_to_press() {
    let _guard = nj_base::testlock::serial();
    let press = |key, edge| ScreenEvent::Input(nj_machine::machine::InputEvent {
        at: Tick::default(),
        source: nj_machine::machine::Source::Sdl,
        kind: InputKind::Key { key, sym: 0, wcode: 0, edge, at_edge: false },
    });
    let (mut fixture, mut page, mut engine) = opened_before_its_shelves(SecKind::Movie, Opened::Keyboard);
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[0])));
    fixture.step(&mut page, &mut engine, press(Key::Ok, Edge::Down));
    land_shelves(&mut fixture, &mut page, &mut engine);
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[0])), "a press begun on the seat keeps it");
}

/// A pointer resting on the seat is the reader's too (a Magic Remote hovers without clicking), and
/// hovering the already-focused control moves nothing, so no `FocusMoved` would release it.
#[test]
fn a_shelf_landing_never_moves_a_seat_the_pointer_is_on() {
    let _guard = nj_base::testlock::serial();
    let (mut fixture, mut page, mut engine) = opened_before_its_shelves(SecKind::Movie, Opened::Pointer);
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[0])));
    let first = page.pair.detail.elems[0];
    fixture.step(&mut page, &mut engine, ScreenEvent::Input(nj_machine::machine::InputEvent {
        at: Tick::default(),
        source: nj_machine::machine::Source::Sdl,
        kind: InputKind::Pointer { x: 0.0, y: 0.0, hit: Some(first) },
    }));
    land_shelves(&mut fixture, &mut page, &mut engine);
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[0])), "a hovered seat is the user's");
}

/// **A restored seat is the reader's, even at the head.** Movies → Shows → Movies after leaving
/// focus on the second title: returning to Movies restores its saved viewport (scroll 0) and the
/// engine's remembered title, and the page's re-entry seat lands there. That seat is a restore, not the
/// page's own choice, so a shelf landing that follows must leave it where the reader left it.
#[test]
fn a_shelf_landing_never_moves_a_restored_seat_at_the_head() {
    let _guard = nj_base::testlock::serial();
    let mut fixture = Fixture::new(2, 24, 0);
    fixture.sections[1].kind = SecKind::Show;
    fixture.publish(0, 24);
    let mut page = LibraryScreen::new(ENTRY, InstanceId(19), None);
    let mut engine = FocusEngine::new();
    let mut ms = 0;
    let mut frames = |fixture: &Fixture, page: &mut LibraryScreen, engine: &mut FocusEngine<u32>, n: u32| {
        for _ in 0..n {
            ms += 16;
            fixture.step(page, engine, ScreenEvent::Tick(Tick { ms, dt_us: 16_000 }));
        }
    };
    fixture.step(&mut page, &mut engine, ScreenEvent::Mount);
    frames(&fixture, &mut page, &mut engine, 3);
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[0])));
    fixture.direction(&mut page, &mut engine, Dir::Right);
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[1])));
    for (kind, section) in [(SecKind::Show, 1), (SecKind::Movie, 0)] {
        fixture.step(&mut page, &mut engine, ScreenEvent::App(AppMsg::Library(LibraryCmd::Enter(section_of(&fixture, kind)))));
        frames(&fixture, &mut page, &mut engine, 2);
        fixture.publish(section, 24);
        fixture.step(&mut page, &mut engine, ScreenEvent::StoreChanged(StoreId::Browse.ord(), 1));
        frames(&fixture, &mut page, &mut engine, 60);
        assert_eq!(page.kind, kind);
    }
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[1])), "the return restores the reader's seat");
    land_shelves(&mut fixture, &mut page, &mut engine);
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[1])), "a restored seat is the reader's");
}

/// **The engine's memory of a seat the PAGE placed is not a choice the reader made.** Every seat
/// is remembered by the engine, and the heading was once one group across sections — so Movies' own
/// automatic Type seat, still remembered, read as a restore when Shows opened with its grid
/// before its shelves, and the Shows shelves then landed above Sort: the field report again, one
/// section later.
#[test]
fn a_page_placed_seat_remembered_by_the_engine_is_not_a_restore() {
    let _guard = nj_base::testlock::serial();
    let mut fixture = Fixture::new(2, 24, 0);
    fixture.sections[1].kind = SecKind::Show;
    fixture.publish(0, 24);
    let mut page = LibraryScreen::new(ENTRY, InstanceId(19), None);
    let mut engine = FocusEngine::new();
    let mut ms = 0;
    let mut frames = |fixture: &Fixture, page: &mut LibraryScreen, engine: &mut FocusEngine<u32>, n: u32| {
        for _ in 0..n {
            ms += 16;
            fixture.step(page, engine, ScreenEvent::Tick(Tick { ms, dt_us: 16_000 }));
        }
    };
    let land = |fixture: &mut Fixture, page: &mut LibraryScreen, engine: &mut FocusEngine<u32>, section: usize| {
        fixture._stores.browse_run(BrowseCmd::SetCur(section));
        fixture._stores.browse.borrow_mut().seed_shelves_for_test(section, &["Synthetic shelf 0", "Synthetic shelf 1"], 4);
        fixture.hubs = fixture._stores.browse.borrow_mut().hubs_snapshot();
        fixture.step(page, engine, ScreenEvent::StoreChanged(StoreId::Browse.ord(), 1));
    };
    fixture.step(&mut page, &mut engine, ScreenEvent::Mount);
    frames(&fixture, &mut page, &mut engine, 3);
    assert_eq!(engine.current(OWNER), Some(page.key(page.pair.detail.elems[0])), "Movies: grid first, so the page seats its first title");
    land(&mut fixture, &mut page, &mut engine, 0);
    frames(&fixture, &mut page, &mut engine, 3);
    assert_eq!(engine.current(OWNER), Some(page.key(page.shelves[0].elems[0])), "Movies: the seat follows the shelves");
    fixture._stores.browse_run(BrowseCmd::SetCur(1));
    fixture.hubs = fixture._stores.browse.borrow_mut().hubs_snapshot();
    fixture.step(&mut page, &mut engine, ScreenEvent::App(AppMsg::Library(LibraryCmd::Enter(section_of(&fixture, SecKind::Show)))));
    frames(&fixture, &mut page, &mut engine, 2);
    fixture.publish(1, 24);
    fixture.step(&mut page, &mut engine, ScreenEvent::StoreChanged(StoreId::Browse.ord(), 1));
    frames(&fixture, &mut page, &mut engine, 60);
    assert_eq!(page.kind, SecKind::Show);
    assert!(page.shelves.is_empty(), "Shows: grid first, shelves still in flight");
    land(&mut fixture, &mut page, &mut engine, 1);
    frames(&fixture, &mut page, &mut engine, 3);
    assert_eq!(page.shelves.len(), 2, "Shows: the landing must reach the document");
    fixture.direction(&mut page, &mut engine, Dir::Down);
    let at = engine.current(OWNER).and_then(|key| page.group_of(&key.elem, &fixture.cx(&engine)));
    assert!(page.shelves.iter().any(|shelf| Some(shelf.group) == at),
        "Shows: DOWN must reach a shelf, not the grid's heading or the grid (focus in {at:?})");
}

/// **Field report, 0.7.0:** "you cannot select tiles like in a square in Movies and TV Shows —
/// down, right, up. Expected: up selects the tile above. Currently: you get any previous focus
/// tile." Driven through the Library's own groups, links and `seat`: every shelf re-enters by
/// `Seat::Remembered`, so UP returned to the column the upper shelf was left on.
#[test]
fn down_right_up_on_the_shelves_lands_on_the_tile_above() {
    let _guard = nj_base::testlock::serial();
    let fixture = Fixture::new(1, 24, 2);
    let mut page = fixture.screen();
    page.initial = false;
    let mut engine = FocusEngine::new();
    assert_eq!(page.shelves.len(), 2);
    let (upper, lower) = (page.shelves[0].elems.clone(), page.shelves[1].elems.clone());
    let seat = page.key(upper[1]);
    fixture.step(&mut page, &mut engine, ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::Elem(seat) }));
    fixture.direction(&mut page, &mut engine, Dir::Down);
    assert_eq!(engine.current(OWNER), Some(page.key(lower[1])), "DOWN lands under the cursor");
    fixture.direction(&mut page, &mut engine, Dir::Right);
    assert_eq!(engine.current(OWNER), Some(page.key(lower[2])));
    fixture.direction(&mut page, &mut engine, Dir::Up);
    assert_eq!(engine.current(OWNER), Some(page.key(upper[2])),
        "UP lands on the tile above, not on the upper shelf's previous focus");
    fixture.direction(&mut page, &mut engine, Dir::Right);
    fixture.direction(&mut page, &mut engine, Dir::Down);
    assert_eq!(engine.current(OWNER), Some(page.key(lower[3])),
        "DOWN lands under the cursor, not on the lower shelf's previous focus");
}

/// The poster wall under the head closes the same square: DOWN from the controls reaches the
/// alphabet bar on the letter of the title the grid remembers, and DOWN from a letter lands on
/// the grid tile under that letter, not on a remembered cell rows away (which dragged the page
/// deep into the grid from its head).
#[test]
fn down_from_a_letter_lands_on_the_grid_tile_under_it() {
    let _guard = nj_base::testlock::serial();
    let fixture = Fixture::new(1, 24, 0);
    let mut page = fixture.screen();
    page.initial = false;
    let mut engine = FocusEngine::new();
    let grid = page.pair.groups_config().detail;
    let deep = page.pair.detail.elem_at(15).expect("a 24-item grid");
    engine.remember_projected(ENTRY, grid, deep);
    let seat = page.key(FILTER);
    fixture.step(&mut page, &mut engine, ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::Elem(seat) }));
    fixture.direction(&mut page, &mut engine, Dir::Down);
    let letter = engine.current(OWNER).unwrap();
    assert_eq!(page.group_of(&letter.elem, &fixture.cx(&engine)), Some(page.pair.groups_config().master));
    assert!(page.pair.master.start_for_elem(letter.elem).is_some_and(|start| start <= 15),
        "the bar seats the remembered title's letter");
    let above = page.place(&letter.elem, &fixture.cx(&engine), At::SpringTarget).unwrap().rect;
    let under = (0..page.layout.cols()).map(|col| page.pair.detail.elem_at(col).unwrap())
        .min_by(|a, b| {
            let d = |elem: &u32| (page.place(elem, &fixture.cx(&engine), At::SpringTarget).unwrap().rect.cx() - above.cx()).abs();
            d(a).total_cmp(&d(b))
        }).unwrap();
    fixture.direction(&mut page, &mut engine, Dir::Down);
    assert_eq!(engine.current(OWNER), Some(page.key(under)),
        "DOWN from a letter lands in the grid's first row under it");
}

/// **Field report, 0.7.0: "sometimes on TV Shows I jump right to All."** Movies and Shows are one
/// Library page (a pill press is a teleport, `app::bridge::nav_tab`), so the engine's memory of
/// the heading row outlives the section switch. A reader who walked through Movies' heading (any
/// DOWN into its poster wall does) left a cursor there that Shows then read as a RESTORE when its
/// grid arrived before its shelves — so the Shows shelves landed above the heading while focus
/// stayed on it, and the page stood in All.
#[test]
fn walking_through_one_sections_heading_is_not_a_restore_in_the_next() {
    let _guard = nj_base::testlock::serial();
    let mut fixture = Fixture::new(2, 24, 0);
    fixture.sections[1].kind = SecKind::Show;
    fixture.publish(0, 24);
    let mut page = LibraryScreen::new(ENTRY, InstanceId(19), None);
    let mut engine = FocusEngine::new();
    let mut ms = 0;
    let mut frames = |fixture: &Fixture, page: &mut LibraryScreen, engine: &mut FocusEngine<u32>, n: u32| {
        for _ in 0..n {
            ms += 16;
            fixture.step(page, engine, ScreenEvent::Tick(Tick { ms, dt_us: 16_000 }));
        }
    };
    let land = |fixture: &mut Fixture, page: &mut LibraryScreen, engine: &mut FocusEngine<u32>, section: usize| {
        fixture._stores.browse_run(BrowseCmd::SetCur(section));
        fixture._stores.browse.borrow_mut().seed_shelves_for_test(section, &["Synthetic shelf 0", "Synthetic shelf 1"], 4);
        fixture.hubs = fixture._stores.browse.borrow_mut().hubs_snapshot();
        fixture.step(page, engine, ScreenEvent::StoreChanged(StoreId::Browse.ord(), 1));
    };
    fixture.step(&mut page, &mut engine, ScreenEvent::Mount);
    frames(&fixture, &mut page, &mut engine, 3);
    land(&mut fixture, &mut page, &mut engine, 0);
    frames(&fixture, &mut page, &mut engine, 3);
    assert_eq!(engine.current(OWNER), Some(page.key(page.shelves[0].elems[0])), "Movies: seated on its first shelf");
    // The reader walks down through Movies' heading into its poster wall, then back up.
    for dir in [Dir::Down, Dir::Down, Dir::Down, Dir::Up, Dir::Up, Dir::Up] {
        fixture.direction(&mut page, &mut engine, dir);
    }
    // The centred controls row hands the walk back up nearest its own centre, mid-shelf.
    assert_eq!(engine.current(OWNER).and_then(|key| page.group_of(&key.elem, &fixture.cx(&engine))),
        Some(page.shelves[0].group));
    fixture._stores.browse_run(BrowseCmd::SetCur(1));
    fixture.hubs = fixture._stores.browse.borrow_mut().hubs_snapshot();
    fixture.step(&mut page, &mut engine, ScreenEvent::App(AppMsg::Library(LibraryCmd::Enter(section_of(&fixture, SecKind::Show)))));
    frames(&fixture, &mut page, &mut engine, 2);
    fixture.publish(1, 24);
    fixture.step(&mut page, &mut engine, ScreenEvent::StoreChanged(StoreId::Browse.ord(), 1));
    frames(&fixture, &mut page, &mut engine, 60);
    assert_eq!(page.kind, SecKind::Show);
    assert!(page.shelves.is_empty(), "Shows: grid first, shelves still in flight");
    land(&mut fixture, &mut page, &mut engine, 1);
    frames(&fixture, &mut page, &mut engine, 3);
    assert_eq!(page.shelves.len(), 2, "Shows: the landing must reach the document");
    let at = engine.current(OWNER).and_then(|key| page.group_of(&key.elem, &fixture.cx(&engine)));
    assert_eq!(at, Some(page.shelves[0].group),
        "Shows: the head seat follows the shelves; Movies' heading cursor is no restore here");
}

// ---- profiles-library slice

/// A Library built under `prefs`, its grid landed and focus on grid cell (`row`, `col`).
fn alpha_page(prefs: impl FnOnce(&mut crate::catalog::session::UiPrefs), row: usize, col: usize)
    -> (Fixture, LibraryScreen, FocusEngine<u32>) {
    assert!(crate::catalog::session::ui_prefs::save(prefs));
    let (mut fixture, mut page, mut engine) = opened_before_its_shelves(SecKind::Movie, Opened::Unfocused);
    land_shelves(&mut fixture, &mut page, &mut engine);
    fixture.step(&mut page, &mut engine, ScreenEvent::App(AppMsg::Library(LibraryCmd::FocusGrid { row, col })));
    (fixture, page, engine)
}

fn focused_letter(page: &LibraryScreen, engine: &FocusEngine<u32>) -> Option<char> {
    engine.read(OWNER).current.and_then(|key| page.pair.master.letter_of(key.elem))
}

/// **Alphabet Selector Position: Right** draws the letters down a column fixed at the screen's
/// right, vertically centred inside the safe area, and the grid narrows beside it and loses the
/// bar's band above it; the page at the default keeps the top bar exactly as before.
#[test]
fn the_right_hand_alphabet_column_stands_beside_a_narrower_grid() {
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-alpha-right-layout");
    let (_, top, _) = alpha_page(|_| {}, 0, 0);
    assert!(!top.layout.alpha_right() && !top.pair.master.vertical, "Top is the default");
    let (_, page, _) = alpha_page(|p| p.alpha_position = crate::catalog::session::ui_prefs::AlphaPosition::Right, 0, 0);
    assert!(page.layout.alpha_right() && page.target_layout.alpha_right() && page.pair.master.vertical);
    let rail = &page.pair.master;
    assert!(rail.shown(), "the column is up over the grid");
    let (x, y, h) = layout::alpha_column(layout::ALPHABET.len());
    assert!(crate::ui::consts::inside_safe(Rect::new(x, y, layout::COLUMN_W, h)), "the column is inside the safe area");
    assert!(((y + h * 0.5) - crate::ui::consts::SCR_H * 0.5).abs() < 0.5, "vertically centred");
    assert!(page.layout.grid_right() < x, "the grid ends before the column: {} vs {x}", page.layout.grid_right());
    assert_eq!(page.layout.cols(), top.layout.cols(), "as many posters a row");
    assert!(page.layout.card_w() < top.layout.card_w(), "narrower posters");
    assert!((top.layout.grid_top() - page.layout.grid_top() - (layout::ALPHA_H + 20.0)).abs() < 0.01,
        "the grid rises by the bar's band");
    let slots: Vec<_> = (0..layout::ALPHABET.len()).filter_map(|i| <RailPart as Focusable<TestHost>>::place(rail,
        &rail.elems[i], &Fixture::new(1, 1, 0).cx(&FocusEngine::new()), At::Drawn)).map(|p| p.rect).collect();
    assert_eq!(slots.len(), layout::ALPHABET.len());
    assert!(slots.windows(2).all(|w| w[1].y > w[0].y && w[1].x == w[0].x), "one letter under another");
}

/// While letters jump, the column plates the letter of the title in view, as the top bar marks it
/// (Litefin's `.alpha-btn.active` in scroll mode, either position).
#[test]
fn the_right_hand_column_marks_the_letter_in_view_while_letters_jump() {
    use crate::ui::draw_census::{capture_prims, capture_runs, declares};
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-alpha-right-in-view");
    let (fixture, page, _) =
        alpha_page(|p| p.alpha_position = crate::catalog::session::ui_prefs::AlphaPosition::Right, 0, 0);
    let rail = &page.pair.master;
    assert!(rail.vertical && !rail.filter, "premise: the column, letters jump");
    let in_view = rail.letter_for_item(0);
    let label = layout::ALPHABET.chars().nth(in_view).unwrap().to_string();
    let cx = fixture.cx(&FocusEngine::new());
    let mut runs = Vec::new();
    let prims = capture_prims(|| runs = capture_runs(|| {
        let mut f = DrawFrame::new(&cx, crate::ui::Painter::recording());
        rail.draw_with_current(&mut f, Rect::FULL, Some(0));
    }));
    assert!(declares(&prims, crate::ui::theme::pin_lf::alpha_active_plate()), "the letter in view stands on its plate");
    assert!(runs.iter().any(|r| r.text == label && r.ink == crate::ui::theme::brand_active_ink()), "{label} in the accent: {runs:?}");
}

/// The column's own focus axis and edge routes, Litefin's: RIGHT from the grid's last column
/// enters it on the focused title's letter, UP and DOWN walk the letters, LEFT goes back to the
/// grid where it was, UP from the first letter reaches the controls and RIGHT from the controls
/// comes back to the column; the grid's UP goes to the controls, never through the column.
#[test]
fn the_right_hand_column_walks_up_and_down_and_its_edges_lead_back() {
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-alpha-right-focus");
    let (fixture, mut page, mut engine) =
        alpha_page(|p| p.alpha_position = crate::catalog::session::ui_prefs::AlphaPosition::Right, 0, 0);
    let last = page.layout.cols() - 1;
    fixture.step(&mut page, &mut engine, ScreenEvent::App(AppMsg::Library(LibraryCmd::FocusGrid { row: 0, col: last })));
    let cell = engine.read(OWNER).current;
    assert_eq!(page.grid_position(cell), Some((0, last)));
    fixture.direction(&mut page, &mut engine, Dir::Right);
    assert_eq!(focused_letter(&page, &engine), Some('A'), "on the focused title's letter");
    fixture.direction(&mut page, &mut engine, Dir::Down);
    assert_eq!(focused_letter(&page, &engine), Some('B'));
    fixture.direction(&mut page, &mut engine, Dir::Up);
    fixture.direction(&mut page, &mut engine, Dir::Up);
    assert_eq!(focused_letter(&page, &engine), Some('#'));
    fixture.direction(&mut page, &mut engine, Dir::Right);
    assert_eq!(focused_letter(&page, &engine), Some('#'), "RIGHT goes nowhere from the column");
    fixture.direction(&mut page, &mut engine, Dir::Left);
    assert_eq!(engine.read(OWNER).current, cell, "LEFT is back on the grid where it was");
    fixture.direction(&mut page, &mut engine, Dir::Right);
    fixture.direction(&mut page, &mut engine, Dir::Up);
    fixture.direction(&mut page, &mut engine, Dir::Up);
    let control = engine.read(OWNER).current.map(|k| k.elem);
    assert!(control.is_some_and(|e| page.toolbar_elems().contains(&e)), "UP from # reaches the controls: {control:?}");
    let mut links = Vec::new();
    <LibraryScreen as Screen<TestHost>>::links(&page, &mut links);
    let rail = page.pair.groups_config().master;
    assert!(links.iter().any(|l| l.from == page.toolbar && l.dir == Dir::Right && l.to == rail), "RIGHT from the controls");
    assert!(!links.iter().any(|l| l.to == rail && matches!(l.dir, Dir::Up | Dir::Down)), "no vertical door into the column");
    fixture.step(&mut page, &mut engine, ScreenEvent::App(AppMsg::Library(LibraryCmd::FocusGrid { row: 0, col: 0 })));
    fixture.direction(&mut page, &mut engine, Dir::Up);
    let up = engine.read(OWNER).current.map(|k| k.elem);
    assert!(up.is_some_and(|e| page.toolbar_elems().contains(&e)), "the grid's UP is the controls: {up:?}");
}

/// **Alphabet Quick-Jump Action off** filters the grid to a letter's titles: OK on a letter asks
/// for that letter's listing and stays on the letter; the same letter again lifts the filter;
/// another letter replaces it. On (the default), a letter jumps as before and asks for nothing.
#[test]
fn a_letter_filters_the_grid_and_the_same_letter_lifts_it() {
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-alpha-filter");
    let letter_elem = |page: &LibraryScreen, c: char| page.pair.master.elems[layout::ALPHABET.find(c).unwrap()];
    let (fixture, mut page, mut engine) = alpha_page(|_| {}, 0, 0);
    assert!(!page.pair.master.filter, "on by default: letters jump");
    let elem = letter_elem(&page, 'Z');
    fixture.step(&mut page, &mut engine, ScreenEvent::Activate(elem));
    assert!(page.pending.grid().is_none(), "a jump asks for no other listing");
    let (fixture, mut page, mut engine) = alpha_page(|p| p.alpha_filter = true, 0, 0);
    assert!(page.pair.master.filter);
    let c = letter_elem(&page, 'C');
    fixture.step(&mut page, &mut engine, ScreenEvent::Activate(c));
    assert_eq!(page.pending.grid().map(|(_, a)| a.clone()), Some(GridAction::Letter(Some('C'))), "C's titles");
    assert!(page.grid_fade.is_swapping(), "the grid reloads under the fade");
    fixture.step(&mut page, &mut engine, ScreenEvent::Activate(c));
    assert_eq!(page.pending.grid().map(|(_, a)| a.clone()), Some(GridAction::Letter(None)), "C again lifts it");
    let hash = letter_elem(&page, '#');
    fixture.step(&mut page, &mut engine, ScreenEvent::Activate(hash));
    assert_eq!(page.pending.grid().map(|(_, a)| a.clone()), Some(GridAction::Letter(Some('#'))));
    let apps = fixture.step(&mut page, &mut engine, ScreenEvent::WillLeave(nj_machine::machine::Leave::Deeper));
    assert!(apps.iter().any(|app| matches!(app, AppFx::Store(_, StoreCmd::Browse(BrowseCmd::Addressed {
        work: LibraryWork::Commit { query: Some(crate::stores::browse::QueryEdit::Letter(Some('#'))), .. }, .. })))),
        "the edit is committed to the store");
}

/// The bar marks the letter applied while letters filter (Litefin's `.alpha-btn.active`), and is
/// entered on it.
#[test]
fn the_bar_marks_and_enters_on_the_letter_applied() {
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-alpha-active");
    let mut rail = RailPart::new(ENTRY, GroupId(9)).with_mode(false, true);
    rail.elems = (0..layout::ALPHABET.len() as u32).map(|i| 900 + i).collect();
    assert!(!rail.applied());
    rail.set_active_for_test(Some('D'));
    assert!(rail.applied());
    let from = Placed { rect: Rect::FULL, rest_rect: Rect::FULL, clip: Rect::FULL, index: Some(0) };
    let fixture = Fixture::new(1, 1, 0);
    let seat = <RailPart as Focusable<TestHost>>::seat(&rail, GroupId(9), from, &fixture.cx(&FocusEngine::new()));
    assert_eq!(rail.letter_of(seat.elem), Some('D'), "entered on the letter applied");
    rail.set_active_for_test(None);
    rail.set_starts_for_test(&[("A".into(), 0), ("C".into(), 3)], 5);
    let from = Placed { index: Some(3), ..from };
    let seat = <RailPart as Focusable<TestHost>>::seat(&rail, GroupId(9), from, &fixture.cx(&FocusEngine::new()));
    assert_eq!(rail.letter_of(seat.elem), Some('C'), "none applied: on the focused title's letter");
}

/// **A letter filter the page cannot show is lifted**: applied while letters filtered, then
/// Alphabet Quick-Jump turned back on, the listing the page opens on, or enters from another
/// library, is lifted to the whole library rather than left filtered with no letter marked and no
/// way to undo it; a page whose letters filter keeps it.
#[test]
fn a_letter_filter_a_jumping_page_cannot_show_is_lifted() {
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-alpha-hidden-letter");
    let lifts = |apps: &[AppFx]| apps.iter().any(|app| matches!(app, AppFx::Store(_, StoreCmd::Browse(BrowseCmd::Addressed {
        work: LibraryWork::Commit { query: Some(crate::stores::browse::QueryEdit::Letter(None)), .. }, .. }))));
    for filter in [false, true] {
        let (mut fixture, mut page, mut engine) = alpha_page(|p| p.alpha_filter = filter, 0, 0);
        fixture.listing = fixture.listing.clone().with_letter(Some('C'));
        let mounted = fixture.step(&mut page, &mut engine, ScreenEvent::Mount);
        let entered = fixture.step(&mut page, &mut engine, ScreenEvent::StoreChanged(StoreId::Browse.ord(), 1));
        assert_eq!(lifts(&mounted), !filter, "opened (filtering: {filter})");
        assert_eq!(lifts(&entered), !filter, "entered (filtering: {filter})");
        fixture.listing = fixture.listing.clone().with_letter(None);
        assert!(!lifts(&fixture.step(&mut page, &mut engine, ScreenEvent::StoreChanged(StoreId::Browse.ord(), 1))),
            "nothing to lift");
    }
}

// ---- library-modes slice

/// Every view through the page's own grid: the cards it registers for the pointer are its cells,
/// one stop a card at that card's column and row, and a point at a card's centre hits it alone;
/// the D-pad walks its columns through the focus engine; a jumping letter seats its first title,
/// on screen, and a filtering letter asks for its titles; with the alphabet on top and at the right.
#[test]
fn every_view_places_walks_and_jumps_through_the_grid() {
    use crate::catalog::session::ui_prefs::{AlphaPosition, LibraryView};
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-modes-grid-views");
    let letter_elem = |page: &LibraryScreen, c: char| page.pair.master.elems[layout::ALPHABET.find(c).unwrap()];
    for view in LibraryView::LADDER {
        for position in [AlphaPosition::Top, AlphaPosition::Right] {
            let tag = format!("{view:?} {position:?}");
            let (fixture, mut page, mut engine) = alpha_page(|p| { p.library_view = view; p.alpha_position = position; p.alpha_filter = false; }, 0, 0);
            assert_eq!((page.layout.view(), page.layout.alpha_right()), (view, position == AlphaPosition::Right), "{tag}");
            let (lay, cols) = (page.layout, page.layout.cols());
            let cx = fixture.cx(&engine);
            let mut draw = DrawFrame::new(&cx, crate::ui::Painter::root());
            page.record_stops(&mut draw);
            let stops = draw.into_stops();
            let cards: Vec<_> = stops.iter().filter_map(|s| page.pair.detail.index_of(s.key.elem).map(|i| (i, s))).collect();
            assert!(cards.len() >= cols.min(24), "{tag}: the first row's cards are pointer targets");
            for (index, stop) in &cards {
                // the focused card pops about its cell's centre
                let rest = stop.rest_rect;
                assert!((rest.cx() - (lay.cell_x(index % cols) + lay.card_w() * 0.5)).abs() < 0.5
                    && (rest.w * lay.card_h() - rest.h * lay.card_w()).abs() < 1.0 && rest.w >= lay.card_w() - 0.5,
                    "{tag}: card {index} stands in its cell: {rest:?}");
                let hits: Vec<_> = cards.iter().filter(|(_, o)| o.rect.contains(stop.rect.cx(), stop.rect.cy())).map(|(i, _)| *i).collect();
                assert_eq!(hits, [*index], "{tag}: card {index}'s centre");
            }
            if let Some((_, first)) = cards.iter().find(|(i, _)| *i == 0) {
                assert!(page.layout.grid_right() <= if page.layout.alpha_right() { layout::COLUMN_X } else { layout::CARD_RIGHT } + 0.01
                    && first.rect.y > 0.0, "{tag}");
            }

            fixture.step(&mut page, &mut engine, ScreenEvent::App(AppMsg::Library(LibraryCmd::FocusGrid { row: 0, col: 0 })));
            assert_eq!(page.grid_position(engine.read(OWNER).current), Some((0, 0)), "{tag}");
            if cols > 1 {
                fixture.direction(&mut page, &mut engine, Dir::Right);
                assert_eq!(page.grid_position(engine.read(OWNER).current), Some((0, 1)), "{tag}: RIGHT along the row");
                fixture.direction(&mut page, &mut engine, Dir::Left);
            }
            fixture.direction(&mut page, &mut engine, Dir::Down);
            assert_eq!(page.grid_position(engine.read(OWNER).current), Some((1, 0)), "{tag}: DOWN a whole row");

            // A..: twelve titles, Z..: twelve (`Fixture::publish`)
            let z = letter_elem(&page, 'Z');
            fixture.step(&mut page, &mut engine, ScreenEvent::Activate(z));
            let at = engine.read(OWNER).current;
            assert_eq!(page.grid_position(at), Some((12 / cols, 12 % cols)), "{tag}: Z seats its first title");
            let placed = page.place(&at.unwrap().elem, &fixture.cx(&engine), At::SpringTarget).unwrap().rect;
            assert!(placed.y >= 0.0 && placed.y + placed.h <= crate::ui::consts::SCR_H, "{tag}: and shows it: {placed:?}");

            let (fixture, mut page, mut engine) = alpha_page(|p| { p.library_view = view; p.alpha_position = position; p.alpha_filter = true; }, 0, 0);
            let c = letter_elem(&page, 'C');
            fixture.step(&mut page, &mut engine, ScreenEvent::Activate(c));
            assert_eq!(page.pending.grid().map(|(_, a)| a.clone()), Some(GridAction::Letter(Some('C'))), "{tag}: C's titles");
        }
    }
}
