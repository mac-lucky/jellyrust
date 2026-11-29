//! Geometry-only regressions for Detail's production focus and hit contracts.
//!
//! This file is intentionally separate from the migration census. It exercises
//! DetailScreen::place and HitMap together, so the test does not re-implement
//! any strip geometry or pointer inverse.

use super::*;
use crate::ui::focus::{FocusEngine, Outcome};
use crate::ui::hit::{HitMap, PointerKind};
use nj_machine::machine::{Chrome, Host, InputOwner, PressRead, ScreenId};
use crate::ui::screen::{Activate, At, By, Focusable, Hover, ScreenArg, Stop};

#[derive(Clone, PartialEq, Eq)]
struct TestArg;

impl LogicalState for TestArg {
    fn write(&self, w: &mut Canon) { w.u8(0); }
    fn probe(&self, out: &mut String) { out.push_str("detail-geometry"); }
}

impl ScreenArg for TestArg {
    fn chrome(&self) -> Chrome { Chrome::None }
    fn id(&self) -> ScreenId { ScreenId(701) }
    fn title(&self) -> Option<&str> { None }
    fn same_instance(&self, other: &Self) -> bool { self == other }
}

struct TestHost;

impl Host for TestHost {
    type Arg = TestArg;
    type Fx = AppFx;
    type Msg = AppMsg;
    type Elem = u32;
    type Views<'a> = ();
    // `super::super::` (detail -> screens -> family) rather than the absolute spelling: `family`
    // is the Settings family's shared vocabulary (the same module `screens::legal` and
    // `screens::settings` already reach with `super::family::`), not a sibling screen — see
    // `screens::family`'s own module doc.
    type Init = super::super::family::NoInit;
    type Memory = PageMemory;
}

thread_local! {
    // TEST ONLY: see `screens::detail::tests`'s `TEST_METADATA` for why this lives here rather
    // than being threaded as a parameter — same free-helper-fn shape, same reasoning.
    static TEST_METADATA: std::cell::UnsafeCell<crate::stores::metadata::MetadataStore> =
        std::cell::UnsafeCell::new(crate::stores::metadata::MetadataStore::default());
}

fn test_store() -> &'static mut crate::stores::metadata::MetadataStore {
    TEST_METADATA.with(|cell| unsafe { &mut *cell.get() })
}

impl crate::screens::registry::MetadataLike for TestHost {
    fn metadata<'a>(_cx: &Cx<'a, Self>) -> crate::metadata::MetadataView<'a> {
        test_store().view()
    }
}

fn cx<'a>(measure: &'a dyn nj_machine::machine::Measure, elem: Option<u32>) -> Cx<'a, TestHost> {
    Cx {
        views: (),
        tick: Default::default(),
        measure,
        press: PressRead::default(),
        focus: nj_machine::machine::FocusRead {
            current: elem.map(|elem| FocusKey { entry: EntryId(8), elem }),
        ..Default::default() },
        owner: nj_machine::machine::InputOwner::Entry(EntryId(8)),
    }
}

fn bare(sid: ServerId, rk: &str) -> DetailScreen {
    let mut screen = DetailScreen {
        entry: EntryId(8),
        sid,
        rk: rk.into(),
        keys: Vec::new(),
        next_elem: FIRST_ITEM_ELEM,
        key_by_local: Default::default(),
        local_by_key: Default::default(), gone_episodes: Default::default(),
        return_pending: false,
        pending_season: None,
        season_settle: 0.0,
        preview_dwell: 0.0,
        preview_promoted: false,
        preview_art: 1.0,
        preview_prose: 1.0,
        preview_synopsis: 1.0,
        preview_chrome: 1.0,
        preview_base_scrim: 1.0,
        preview_logo: Spring::at(0.0),
        preview_played_for: None,
        preview_started_for: None,
        preview_had_picture: false,
        trailer_ctl: super::trailer::Transport::IDLE,
        restore_intent: None,
        teardown_cleared: false,
        refresh: DetailRefreshPhase::None,
        refresh_gen: 0,
        scroll: Spring::at(0.0),
        scroll_target: 0.0,
        scroll_heading: 0.0,
        free: false,
        tab_scroll: Spring::at(0.0),
        episode_scale: [Spring::at(1.0); EP_SCALE_MAX],
        episode_text_lift: [crate::ui::text_lift::TextLift::new(); EP_SCALE_MAX],
        about_card_lift: crate::ui::text_lift::TextLift::new(),
        about_lang_lift: crate::ui::text_lift::TextLift::new(),
        related: CardRow::new(),
        collection: CardRow::new(),
        extras: CardRow::new(),
        cast: CardRow::new(),
        next_up: CardRow::new(),
        more: CardRow::new(), more_seated: false,
        tabs: TabStrip::new(),
        season_pop: CtlPop::new(),
        ctl_pop: CtlPop::new(),
        season_metrics: season::Metrics::new(),
        about_rows: about::Rows::new(), seerr: super::seerr::SeerrRows::new(), seerr_on: false,
        selected: {
            // No production `HubsStore`/`PmsState` is ever seeded in this file (fixtures come from
            // `crate::metadata::set_current_for_test`, not the hub catalog), so an empty owned
            // state stands in — `index_of_rk` finds nothing in it, exactly as the deleted
            // process-wide catalog found nothing here before Hubs ownership moved onto `PmsState`.
            let pms_state = crate::catalog_fetch::PmsState::default();
            crate::catalog_fetch::movie(&pms_state, crate::catalog_fetch::index_of_rk(&pms_state, sid, rk).max(0) as usize)
                .filter(|_| crate::catalog_fetch::index_of_rk(&pms_state, sid, rk) >= 0)
                .cloned()
        },
        spin_ms: 0.0,
        spin_phase: nj_machine::motion::Phase::default(),
        layout: std::cell::Cell::new(None),
        layout_pinned: std::cell::Cell::new(false),
        spot_facts: SpotFacts::default(),
        prefs: Default::default(),
        mdb_row: std::cell::Cell::new(None),
        prewarmed: None,
        suspended: false,
        prewarm_after: None,
        edge: crate::ui::consts::CONTENT_LEFT_SHOWN,
    };
    screen.sync_keys(test_store().view());
    screen
}

fn fixture(sid: ServerId) -> Detail {
    let episodes = (0..12).map(|i| crate::metadata::Episode {
        rk: format!("e{i}"),
        index: i,
        season: 1,
        title: format!("Episode {i}"),
        dur_ms: 60_000,
        ..Default::default()
    }).collect();
    let related = (0..12).map(|i| crate::catalog_fetch::PmsMovie {
        sid,
        rk: format!("r{i}"),
        title: format!("Related {i}"),
        ..Default::default()
    }).collect();
    let cast = (0..12).map(|i| crate::metadata::Cast {
        tag: format!("Person {i}"),
        role: "Role".into(),
        thumb: String::new(),
        id: i,
        tag_key: format!("person-{i}"),
    }).collect();
    Detail {
        sid,
        rk: "show".into(),
        is_show: true,
        kind: "show".into(),
        seasons: vec![crate::metadata::Season {
            rk: "season-1".into(),
            index: 1,
            title: "Season 1".into(),
            leaf_count: 12,
            viewed_leaf_count: 0,
        }],
        episodes,
        related,
        cast,
        ..Default::default()
    }
}

fn install(d: Detail) -> nj_base::testlock::Serial {
    let guard = nj_base::testlock::serial();
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(d));
    guard
}

fn clear() {
    crate::metadata::set_current_for_test(test_store().state_mut(), None);
}

#[test]
fn populated_detail_geometry_uses_recorded_metrics() {
    let sid = ServerId::UNSET;
    let mut d = fixture(sid);
    d.title = "Measured show".into();
    d.part = "/synthetic-part".into();
    d.audio = vec![crate::metadata::Stream {
        lang: "A long measured original audio language name".into(),
        codec: "aac".into(),
        ..Default::default()
    }];
    d.summary = "A synopsis with enough separate words to wrap into several measured lines. ".repeat(30);
    for ep in &mut d.episodes {
        ep.title = "A measured episode with a longer title".into();
        ep.summary = "Episode prose must also use the supplied metrics. ".repeat(8);
    }
    let _serial = install(d);
    crate::ui::rec::assert_measured_geometry(|measure| {
        let mut s = bare(sid, "show");
        s.prefs.always_show_more = true;
        let meta = test_store().view();
        s.about_rows.update(s.detail(meta).unwrap(), Default::default());
        s.season_metrics.update(s.detail(meta).unwrap(), measure);
        let context = cx(measure, None);
        let mut groups = Vec::new();
        Focusable::<TestHost>::groups(&s, &context, &mut groups);
        assert!(groups.len() >= 5, "exercise the populated production groups");
        let mut bits = Vec::new();
        for g in groups {
            bits.extend([g.extent.x, g.extent.y, g.extent.w, g.extent.h].map(f32::to_bits));
        }
        assert!(s.tracks_available(meta));
        let mut elems = vec![about::CARD_ELEM, about::LANGUAGES_ELEM];
        let (controls, n) = hero::hero_ctls(s.hero_set(meta));
        elems.extend(controls[..n].iter().map(|ctl| ctl.elem()));
        elems.extend(s.keys.iter().map(|key| key.elem));
        for elem in elems {
            for at in [At::Drawn, At::SpringTarget] {
                let p = Focusable::<TestHost>::place(&s, &elem, &context, at).unwrap_or_else(|| panic!("populated element {elem} must place"));
                bits.extend([p.rect.x, p.rect.y, p.rect.w, p.rect.h].map(f32::to_bits));
            }
        }
        bits
    });
    clear();
}

fn stop(key: FocusKey<u32>, placed: Placed) -> Stop<u32> {
    Stop {
        key,
        rect: placed.rect,
        rest_rect: placed.rest_rect,
        clip: placed.clip,
        hover: Hover::Focus,
        activate: Activate::Press,
    }
}

fn move_dir(
    engine: &mut FocusEngine<u32>,
    screen: &DetailScreen,
    owner: InputOwner,
    dir: Dir,
    context: &Cx<'_, TestHost>,
) -> Outcome<u32> {
    engine.move_dir(owner, screen, &[], dir, context)
}

fn expect_move(outcome: Outcome<u32>, expectation: &str) -> FocusKey<u32> {
    match outcome {
        Outcome::Moved { to, .. } => to,
        other => panic!("{expectation}: expected a move, got {other:?}"),
    }
}

fn scroll_to(screen: &mut DetailScreen, section: i32) {
    let top = {
        let detail = screen.detail(test_store().view()).expect("fixture detail must be mounted");
        screen.section_top(section, detail, &crate::ui::fixture::FixtureMeasure)
    };
    screen.scroll.jump(top);
    screen.scroll_target = top;
}

fn assert_strip_hit_geometry(screen: &DetailScreen, elems: &[u32], measure: &crate::ui::fixture::FixtureMeasure) {
    let context = cx(measure, None);
    let placed: Vec<_> = elems.iter().filter_map(|elem| {
        let elem = screen.engine_key(*elem).expect("fixture item has an engine identity");
        Focusable::<TestHost>::place(screen, &elem, &context, At::Drawn).map(|placed| {
            (FocusKey { entry: EntryId(8), elem }, placed)
        })
    }).collect();
    assert_eq!(placed.len(), elems.len(), "every production strip stop must place");

    let mut hit = HitMap::new();
    hit.fill(placed.iter().map(|(key, placed)| stop(*key, *placed)).collect());
    hit.swap();

    let mut visible = 0;
    let mut clipped = 0;
    let mut offscreen = 0;
    for (key, placed) in &placed {
        let shown = placed.rect.intersect(placed.clip).intersect(Rect::FULL);
        if shown.w > 0.0 && shown.h > 0.0 {
            visible += 1;
            if shown.w < placed.rect.w || shown.h < placed.rect.h {
                clipped += 1;
            }
            let resolved = hit.resolve(Some(key.entry), PointerKind::Click, shown.cx(), shown.cy(), None);
            assert_eq!(resolved.hit, Some(*key), "visible intersection must hit its tile");
            assert_eq!(resolved.activate.map(|(hit, _)| hit), Some(*key));
        } else {
            offscreen += 1;
            let resolved = hit.resolve(Some(key.entry), PointerKind::Click, placed.rect.cx(), placed.rect.cy(), None);
            assert_eq!(resolved.hit, None, "a fully offscreen tile must miss");
            assert!(resolved.miss);
        }
    }
    assert!(visible > 0, "fixture must expose visible strip geometry");
    assert!(clipped > 0, "fixture must exercise a clipped strip tile");
    assert!(offscreen > 0, "fixture must exercise a fully offscreen strip tile");

    for pair in placed.windows(2) {
        let left = pair[0].1.rect;
        let right = pair[1].1.rect;
        let gap = right.x - (left.x + left.w);
        if gap > 0.0 {
            let point = (left.x + left.w + gap * 0.5, left.cy());
            if Rect::FULL.contains(point.0, point.1) {
                let resolved = hit.resolve(
                    Some(pair[0].0.entry),
                    PointerKind::Click,
                    point.0,
                    point.1,
                    None,
                );
                assert!(resolved.miss, "the visible gutter between drawn tiles is not a stop");
                assert_eq!(resolved.hit, None);
            }
        }
    }
}

#[test]
fn detail_focus_navigation_walks_the_episode_list_through_tabs_and_both_stops() {
    let sid = ServerId::UNSET;
    let _guard = install(fixture(sid));
    let mut screen = bare(sid, "show");
    let measure = crate::ui::fixture::FixtureMeasure;
    let detail = test_store().view().current().expect("fixture detail must be mounted");
    screen.season_metrics.update(detail, &measure);
    let context = cx(&measure, None);
    let owner = InputOwner::Entry(EntryId(8));
    let mut engine = FocusEngine::new();
    let key = |i, row| FocusKey { entry: EntryId(8), elem: screen.engine_key(episodes::elem(i, row).unwrap()).unwrap() };
    let tab = FocusKey { entry: EntryId(8), elem: screen.engine_key(season::elem(0).unwrap()).unwrap() };

    assert!(matches!(engine.set(owner, tab, Some(season::SEASON_GROUP), By::Restore), Outcome::Moved { .. }));
    let got = expect_move(move_dir(&mut engine, &screen, owner, Dir::Down, &context), "season tabs enter the list");
    assert_eq!(got, key(0, episodes::Row::Still));
    let got = expect_move(move_dir(&mut engine, &screen, owner, Dir::Right, &context), "a card reaches its button");
    assert_eq!(got, key(0, episodes::Row::Text));
    let got = expect_move(move_dir(&mut engine, &screen, owner, Dir::Down, &context), "the button column walks down");
    assert_eq!(got, key(1, episodes::Row::Text));
    let got = expect_move(move_dir(&mut engine, &screen, owner, Dir::Left, &context), "a button returns to its card");
    assert_eq!(got, key(1, episodes::Row::Still));
    let got = expect_move(move_dir(&mut engine, &screen, owner, Dir::Up, &context), "the card column walks up");
    assert_eq!(got, key(0, episodes::Row::Still));
    let got = expect_move(move_dir(&mut engine, &screen, owner, Dir::Up, &context), "the first row leaves for the tabs");
    assert_eq!(got, tab);

    // DOWN walks every row and the last one leaves the list for the next section.
    assert!(matches!(engine.set(owner, key(0, episodes::Row::Still), Some(episodes::EPISODES_GROUP), By::Restore), Outcome::Moved { .. }));
    let mut at = key(0, episodes::Row::Still);
    for i in 1..12 {
        at = expect_move(move_dir(&mut engine, &screen, owner, Dir::Down, &context), "DOWN walks the list");
        assert_eq!(at, key(i, episodes::Row::Still));
    }
    let out = expect_move(move_dir(&mut engine, &screen, owner, Dir::Down, &context), "the last row leaves the list");
    assert!(matches!(screen.locate(out.elem, test_store().view()), Some(Located::Cast(_))), "{out:?} after {at:?}");
    for (dir, row) in [(Dir::Left, episodes::Row::Still), (Dir::Right, episodes::Row::Text)] {
        let k = key(5, row);
        assert!(matches!(engine.set(owner, k, Some(episodes::EPISODES_GROUP), By::Restore), Outcome::Moved { .. }));
        assert!(!matches!(move_dir(&mut engine, &screen, owner, dir, &context), Outcome::Moved { .. }),
            "{dir:?} past the {row:?} column stays put");
        assert_eq!(engine.current(owner), Some(k));
    }
    clear();
}

#[test]
fn detail_focus_places_and_hit_map_agree_for_all_three_scrolled_strips() {
    let sid = ServerId::UNSET;
    let _guard = install(fixture(sid));
    let mut screen = bare(sid, "show");
    let measure = crate::ui::fixture::FixtureMeasure;
    let episode_elems: Vec<_> = (0..12).map(|i| episodes::elem(i, episodes::Row::Still).unwrap()).collect();
    let related_elems: Vec<_> = (0..12).map(|i| related::elem(i).unwrap()).collect();
    let cast_elems: Vec<_> = (0..12).map(|i| cast::elem(i).unwrap()).collect();

    scroll_to(&mut screen, 2);
    assert_strip_hit_geometry(&screen, &episode_elems, &measure);

    for focus in [0, 6, 11] {
        for _ in 0..180 {
            screen.related.update(12, Some(focus), &super::section::posters(), 1.0 / 60.0);
            screen.cast.update(12, Some(focus), &super::section::posters(), 1.0 / 60.0);
        }
        for _ in 0..180 {
            screen.related.update(12, None, &super::section::posters(), 1.0 / 60.0);
            screen.cast.update(12, None, &super::section::posters(), 1.0 / 60.0);
        }
        // Exact rest removes the fractional enlargement that used to make an edge-aligned
        // tile count as clipped. Deliberately straddle the viewport instead of testing residue.
        let partial = 137.0 + focus as f32 * 11.0;
        screen.related.restore_scroll(partial, 12, &super::section::posters());
        screen.cast.restore_scroll(partial, 12, &super::section::posters());
        scroll_to(&mut screen, 3);
        assert_strip_hit_geometry(&screen, &related_elems, &measure);
        scroll_to(&mut screen, 4);
        assert_strip_hit_geometry(&screen, &cast_elems, &measure);
    }
    clear();
}

/// A fixture with several seasons whose tabs, being short, cluster on the left of the strip —
/// far from where the filmstrip's later episode columns sit. Reproduces
/// <https://reddit.com> field report: UP out of the filmstrip must land on the *selected*
/// season tab (`cur_season`), not on whichever tab happens to be geometrically nearest the
/// episode card the cursor came from.
fn fixture_with_seasons(sid: ServerId, season_count: usize, cur_season: usize) -> Detail {
    let mut d = fixture(sid);
    d.seasons = (0..season_count)
        .map(|i| crate::metadata::Season {
            rk: format!("season-{i}"),
            index: i as i64,
            title: format!("Season {i}"),
            leaf_count: 12,
            viewed_leaf_count: 0,
        })
        .collect();
    d.cur_season = cur_season;
    d
}

#[test]
fn detail_focus_up_from_filmstrip_lands_on_the_selected_season_not_the_nearest_tab() {
    let sid = ServerId::UNSET;

    // cur_season is the LEFTMOST tab; focus starts on an episode column far to the right, whose
    // x position is nearest a later (unselected) tab.
    {
        let _guard = install(fixture_with_seasons(sid, 5, 0));
        let mut screen = bare(sid, "show");
        let measure = crate::ui::fixture::FixtureMeasure;
        let detail = test_store().view().current().expect("fixture detail must be mounted");
        screen.season_metrics.update(detail, &measure);
        let context = cx(&measure, None);
        let owner = InputOwner::Entry(EntryId(8));
        let mut engine = FocusEngine::new();
        let selected_tab = FocusKey {
            entry: EntryId(8),
            elem: screen.engine_key(season::elem(0).unwrap()).unwrap(),
        };
        let far_episode = FocusKey {
            entry: EntryId(8),
            elem: screen.engine_key(episodes::elem(0, episodes::Row::Text).unwrap()).unwrap(),
        };
        assert!(matches!(
            engine.set(owner, far_episode, Some(episodes::EPISODES_GROUP), By::Restore),
            Outcome::Moved { .. }
        ));
        let up = expect_move(
            move_dir(&mut engine, &screen, owner, Dir::Up, &context),
            "UP from the first episode's button must reach the season strip",
        );
        assert_eq!(
            up, selected_tab,
            "UP must land on the SELECTED season (index 0), not whichever tab is nearest the episode's x"
        );
        clear();
    }

    // cur_season is the RIGHTMOST tab; focus starts on the FIRST episode column, whose x
    // position is nearest the leftmost (unselected) tab.
    {
        let _guard = install(fixture_with_seasons(sid, 5, 4));
        let mut screen = bare(sid, "show");
        let measure = crate::ui::fixture::FixtureMeasure;
        let detail = test_store().view().current().expect("fixture detail must be mounted");
        screen.season_metrics.update(detail, &measure);
        let context = cx(&measure, None);
        let owner = InputOwner::Entry(EntryId(8));
        let mut engine = FocusEngine::new();
        let selected_tab = FocusKey {
            entry: EntryId(8),
            elem: screen.engine_key(season::elem(4).unwrap()).unwrap(),
        };
        let first_episode = FocusKey {
            entry: EntryId(8),
            elem: screen.engine_key(episodes::elem(0, episodes::Row::Still).unwrap()).unwrap(),
        };
        assert!(matches!(
            engine.set(owner, first_episode, Some(episodes::EPISODES_GROUP), By::Restore),
            Outcome::Moved { .. }
        ));
        let up = expect_move(
            move_dir(&mut engine, &screen, owner, Dir::Up, &context),
            "UP from the first episode must reach the season strip",
        );
        assert_eq!(
            up, selected_tab,
            "UP must land on the SELECTED season (index 4), not the tab nearest the first episode's x"
        );
        clear();
    }
}

// ---- details-features slice: the layouts, the episode grid, Next Up, More From This Season and
// the title styles, on the production groups, placements and focus engine

mod details_features {
    use super::*;
    use crate::catalog::session::ui_prefs::{DetailsLayout, EpisodeLayout, TitleStyle};
    use crate::ui::detail_layout::{self as lay, Layout};

    fn ep(i: i64) -> crate::metadata::Episode {
        crate::metadata::Episode { rk: format!("e{i}"), index: i, season: 1, title: format!("Episode {i}"), dur_ms: 60_000, ..Default::default() }
    }

    /// A film with a cast shelf and no Show more pill or track stop, so DOWN from the hero goes
    /// straight to the first row below it.
    fn film(sid: ServerId) -> Detail {
        Detail { sid, rk: "film".into(), kind: "movie".into(), title: "A film".into(), cast: fixture(sid).cast, ..Default::default() }
    }

    /// The series fixture with the server's next episode.
    fn series(sid: ServerId) -> Detail {
        Detail { on_deck: Some(ep(3)), ..fixture(sid) }
    }

    /// Episode 2 of the fixture's season, with the season's twelve episodes.
    fn episode(sid: ServerId) -> Detail {
        Detail { sid, rk: "e2".into(), kind: "episode".into(), title: "Episode 2".into(), show_title: "A show".into(),
            show_rk: "show".into(), season: 1, index: 2, season_rk: "season-1".into(), season_episodes: (0..12).map(ep).collect(),
            cast: fixture(sid).cast, ..Default::default() }
    }

    fn screen(rk: &str, layout: DetailsLayout) -> DetailScreen {
        let mut s = bare(ServerId::UNSET, rk);
        s.prefs.details_layout = layout;
        s.prefs.episode_details_layout = Some(layout);
        let meta = test_store().view();
        if let Some(d) = s.detail(meta) {
            s.season_metrics.update(d, &crate::ui::fixture::FixtureMeasure);
            s.about_rows.update(d, Default::default());
        }
        s.sync_keys(meta);
        s
    }

    fn key(s: &DetailScreen, local: u32) -> FocusKey<u32> {
        FocusKey { entry: EntryId(8), elem: s.engine_key(local).unwrap_or_else(|| panic!("{local} has a key")) }
    }

    fn located(s: &DetailScreen, k: FocusKey<u32>) -> Option<Located> {
        s.locate(k.elem, test_store().view())
    }

    /// Every layout on a film, a series (the page a season opens, on its tab) and an episode: the
    /// actions row starts where the layout's column does (centred on it in the centred layout),
    /// every control inside the safe area; the poster mirrors or leaves; and DOWN from Play walks
    /// the page's rows in Litefin's order, Next Up above the seasons and More From This Season
    /// above the cast, each row scrolling to its own top.
    #[test]
    fn each_layout_places_the_hero_and_routes_focus_on_every_kind_of_page() {
        use crate::ui::consts::{MARGIN_X, SCR_W};
        let sid = ServerId::UNSET;
        let measure = crate::ui::fixture::FixtureMeasure;
        let layouts = [(DetailsLayout::PosterLeft, Layout::PosterLeft), (DetailsLayout::PosterRight, Layout::PosterRight),
            (DetailsLayout::BackdropMinimal, Layout::BackdropMinimal), (DetailsLayout::BackdropLeft, Layout::BackdropLeft)];
        for (page, d) in [("film", film(sid)), ("show", series(sid)), ("e2", episode(sid))] {
            let _guard = install(d);
            for (pref, layout) in layouts {
                let mut s = screen(page, pref);
                let meta = test_store().view();
                let context = cx(&measure, None);
                let chain = s.hero_chain(&measure, meta);
                assert_eq!(chain.layout, layout, "{page} {pref:?}");
                let mut groups = Vec::new();
                Focusable::<TestHost>::groups(&s, &context, &mut groups);
                let row = groups.iter().find(|g| g.id == hero::HERO_GROUP).unwrap().extent;
                if layout.centred() {
                    assert!((row.x + row.w * 0.5 - (chain.info_x + chain.info_r) * 0.5).abs() < 0.01, "{page} {pref:?}: centred");
                } else {
                    assert_eq!(row.x, chain.info_x, "{page} {pref:?}: the row starts at the column");
                }
                let (controls, n) = hero::hero_ctls(s.hero_set(meta));
                for c in &controls[..n] {
                    let r = Focusable::<TestHost>::place(&s, &c.elem(), &context, At::SpringTarget).unwrap().rest_rect;
                    assert!(r.x >= MARGIN_X && r.x + r.w <= SCR_W - MARGIN_X, "{page} {pref:?} {c:?}: {r:?} in the safe area");
                }
                let poster = layout.poster(lay::PosterShape::Portrait.h());
                assert_eq!(poster.is_none(), layout.cinematic(), "{page} {pref:?}");
                if let Some(p) = poster {
                    assert!(p.x + p.w <= chain.info_x || p.x >= chain.info_r, "{page} {pref:?}: the poster beside the column");
                }
                // DOWN from Play: the rows below the hero, in order
                let owner = InputOwner::Entry(EntryId(8));
                let mut engine = FocusEngine::new();
                let play = key(&s, hero::ELEM_PLAY);
                assert!(matches!(engine.set(owner, play, Some(hero::HERO_GROUP), By::Restore), Outcome::Moved { .. }));
                let want: &[fn(Located) -> bool] = match page {
                    "film" => &[|l| matches!(l, Located::Cast(_))],
                    "show" => &[|l| l == Located::NextUp, |l| matches!(l, Located::Season(0)),
                        |l| matches!(l, Located::Episode(0, episodes::Row::Still))],
                    // the shelf's card under the line focus came down on
                    _ => &[|l| matches!(l, Located::More(_)), |l| matches!(l, Located::Cast(_))],
                };
                for (step, is) in want.iter().enumerate() {
                    let to = expect_move(move_dir(&mut engine, &s, owner, Dir::Down, &context), &format!("{page} {pref:?}: DOWN, step {step}"));
                    let at = located(&s, to).unwrap();
                    assert!(is(at), "{page} {pref:?}: step {step} landed on {at:?}");
                    s.reveal_focus(Some(to), &measure, meta);
                    let top = s.section_top_settled(at.section(), s.detail(meta).unwrap(), &measure);
                    if !matches!(at, Located::Episode(..)) {
                        assert_eq!(s.scroll_target, (top - lay::TOP_MARGIN).max(0.0), "{page} {pref:?}: {at:?} scrolls to its row");
                    }
                }
                let back = expect_move(move_dir(&mut engine, &s, owner, Dir::Up, &context), "UP walks back");
                assert!(located(&s, back).is_some());
            }
            clear();
        }
    }

    /// Disable Card Scaling on the details page: a focused shelf card, an episode card and More
    /// From This Season's card rest in their own boxes (no pop), where scaling on grows them.
    #[test]
    fn disable_card_scaling_keeps_the_details_cards_in_their_boxes() {
        let sid = ServerId::UNSET;
        let measure = crate::ui::fixture::FixtureMeasure;
        let _guard = install(series(sid));
        let s = screen("show", DetailsLayout::PosterLeft);
        let context = cx(&measure, None);
        let rest = |local: u32| Focusable::<TestHost>::place(&s, &key(&s, local).elem, &context, At::SpringTarget).unwrap().rest_rect;
        let cards = [related::elem(0).unwrap(), episodes::elem(0, episodes::Row::Still).unwrap(), season_rows::NEXT_UP_ELEM];
        let on: Vec<_> = cards.iter().map(|c| rest(*c)).collect();
        let _off = crate::ui::card_row::no_card_scaling_for_test();
        for (c, on) in cards.iter().zip(on) {
            let off = rest(*c);
            assert!(on.w > off.w, "{c}: scaling on pops the card");
            assert!((off.cx() - on.cx()).abs() < 0.01 && (off.cy() - on.cy()).abs() < 0.01, "{c}: the card keeps its place");
        }
        clear();
    }

    /// Episode Layout's grid: three stills a row, LEFT and RIGHT inside a row, UP and DOWN by a
    /// row, the first row's UP back to the season tabs and the last row's DOWN on to the cast; the
    /// round buttons are no stops, and every card places where it draws.
    #[test]
    fn the_episode_grid_walks_three_columns_and_leaves_by_its_edges() {
        let sid = ServerId::UNSET;
        let _guard = install(fixture(sid));
        let mut s = screen("show", DetailsLayout::PosterLeft);
        s.prefs.episode_layout = EpisodeLayout::Grid;
        let measure = crate::ui::fixture::FixtureMeasure;
        let context = cx(&measure, None);
        let meta = test_store().view();
        let d = s.detail(meta).unwrap();
        assert_eq!(s.block_h(2, d, &measure), episodes::grid_h(12));
        let card = |i| key(&s, episodes::elem(i, episodes::Row::Still).unwrap());
        let tab = key(&s, season::elem(0).unwrap());
        let owner = InputOwner::Entry(EntryId(8));
        let mut engine = FocusEngine::new();
        assert!(matches!(engine.set(owner, tab, Some(season::SEASON_GROUP), By::Restore), Outcome::Moved { .. }));
        let mut go = |dir, why| expect_move(move_dir(&mut engine, &s, owner, dir, &context), why);
        assert_eq!(go(Dir::Down, "the tabs enter the grid"), card(0));
        assert_eq!(go(Dir::Right, "along the row"), card(1));
        assert_eq!(go(Dir::Right, "along the row"), card(2));
        assert_eq!(go(Dir::Down, "a row down"), card(5));
        assert_eq!(go(Dir::Left, "back along the row"), card(4));
        assert_eq!(go(Dir::Up, "a row up"), card(1));
        assert_eq!(go(Dir::Up, "the first row leaves for the tabs"), tab);
        assert!(matches!(engine.set(owner, card(2), Some(episodes::EPISODES_GROUP), By::Restore), Outcome::Moved { .. }));
        assert!(!matches!(move_dir(&mut engine, &s, owner, Dir::Right, &context), Outcome::Moved { .. }), "a row's last card is its edge");
        assert!(matches!(engine.set(owner, card(10), Some(episodes::EPISODES_GROUP), By::Restore), Outcome::Moved { .. }));
        let out = expect_move(move_dir(&mut engine, &s, owner, Dir::Down, &context), "the last row leaves the grid");
        assert!(matches!(located(&s, out), Some(Located::Cast(_))), "{out:?}");
        let button = key(&s, episodes::elem(0, episodes::Row::Text).unwrap());
        assert!(Focusable::<TestHost>::group_of(&s, &button.elem, &context).is_none(), "no round button in the grid");
        let top = s.section_top_settled(2, d, &measure) - s.scroll_target;
        for i in [0, 4, 11] {
            let placed = Focusable::<TestHost>::place(&s, &card(i).elem, &context, At::SpringTarget).unwrap();
            let rest = episodes::grid_rect(i, top);
            assert!((placed.rest_rect.cx() - rest.cx()).abs() < 0.01 && (placed.rest_rect.cy() - rest.cy()).abs() < 0.01, "card {i}");
        }
        assert!(episodes::grid_rect(2, 0.0).x + episodes::grid().w <= crate::ui::detail_layout::INFO_R, "three across the list");
        clear();
    }

    /// Next Up takes the Episode Layout's form: a list row in the list, and under the grid a
    /// one-card shelf of the More row's stills (Litefin's landscape `_renderVirtualRow`), measured
    /// and spaced as that shelf is, not a grid cell.
    #[test]
    fn next_up_takes_the_episode_layouts_form() {
        let sid = ServerId::UNSET;
        let measure = crate::ui::fixture::FixtureMeasure;
        let _guard = install(series(sid));
        let _flat = crate::ui::card_row::no_card_scaling_for_test(); // the rects at rest, no pop
        let card = |grid: bool| {
            let mut s = screen("show", DetailsLayout::PosterLeft);
            if grid { s.prefs.episode_layout = EpisodeLayout::Grid; }
            let context = cx(&measure, None);
            let rest = Focusable::<TestHost>::place(&s, &key(&s, season_rows::NEXT_UP_ELEM).elem, &context, At::SpringTarget).unwrap().rest_rect;
            let d = s.detail(test_store().view()).unwrap();
            (rest, s.block_h(9, d, &measure), s.section_gap(9, Some(section::SectionId::Season.raw())))
        };
        let (list, list_h, _) = card(false);
        let row = episodes::still_rect(0, 0.0);
        assert_eq!((list.w, list.h), (row.w, row.h), "a list row");
        assert_eq!(list_h, season_rows::LABEL_H + episodes::ROW_H);
        let (grid, grid_h, gap) = card(true);
        let st = season_rows::style();
        assert_eq!((grid.x, grid.w, grid.h), (st.margin_x, st.w, st.h), "the More row's still");
        assert_eq!(grid_h, season_rows::more_h(0.0) + crate::ui::card_row::BAND_OPEN, "measured as the More shelf");
        assert_eq!(gap, crate::ui::consts::UNDER_LABEL_AIR, "spaced as a shelf");
        clear();
    }

    /// A series page lists Next Up (its one card, from the server's next episode) above the
    /// seasons unless Hide Next Up; an episode page lists More From This Season above the cast,
    /// without the open episode unless Include Current Episode. Neither row is on any other page.
    #[test]
    fn next_up_and_more_from_this_season_follow_their_switches() {
        let sid = ServerId::UNSET;
        let rows = |s: &DetailScreen| {
            let d = s.detail(test_store().view()).unwrap();
            let (sections, n) = s.sections(Some(d));
            sections[..n].to_vec()
        };
        let (next_up, more) = (section::SectionId::NextUp.raw(), section::SectionId::MoreFromSeason.raw());
        {
            let _guard = install(series(sid));
            let mut s = screen("show", DetailsLayout::PosterLeft);
            let at = |r: &[i32], id: i32| r.iter().position(|x| *x == id);
            let r = rows(&s);
            assert_eq!(at(&r, next_up).map(|i| i + 1), at(&r, section::SectionId::Season.raw()), "Next Up right above the seasons");
            assert!(at(&r, more).is_none());
            s.prefs.hide_next_up = true;
            assert!(at(&rows(&s), next_up).is_none(), "Hide Next Up");
            clear();
        }
        {
            let _guard = install(fixture(sid));
            let s = screen("show", DetailsLayout::PosterLeft);
            assert!(!rows(&s).contains(&next_up), "nothing next, no row");
            clear();
        }
        {
            let _guard = install(episode(sid));
            let mut s = screen("e2", DetailsLayout::PosterLeft);
            let r = rows(&s);
            let cast = r.iter().position(|x| *x == section::SectionId::Cast.raw()).unwrap();
            assert_eq!(r[cast - 1], more, "More From This Season right above the cast");
            assert!(!r.contains(&next_up));
            let d = s.detail(test_store().view()).unwrap();
            assert_eq!(s.more_len(d), 11, "the season without the open episode");
            assert!(season_rows::more(d, false).all(|e| e.rk != "e2"));
            s.prefs.include_current_episode = true;
            assert_eq!(s.more_len(d), 12, "Include Current Episode");
            let measure = crate::ui::fixture::FixtureMeasure;
            let context = cx(&measure, None);
            let last = key(&s, season_rows::more_elem(11).unwrap());
            assert!(Focusable::<TestHost>::place(&s, &last.elem, &context, At::SpringTarget).is_some(), "the twelfth card is a stop now");
            clear();
        }
        {
            let _guard = install(film(sid));
            let s = screen("film", DetailsLayout::PosterLeft);
            assert!(!rows(&s).contains(&next_up) && !rows(&s).contains(&more), "a film lists neither");
            clear();
        }
    }

    /// Title and Icon Style on an episode page: Both draws the text title beside the logo box (the
    /// page every build drew); Logo Only sets the logo in the title's place and names the episode
    /// on the line under it, or keeps the text title for an item with no logo; Text Only draws the
    /// text title across the whole column and asks for no logo; a backdrop layout sets the logo as
    /// the title whatever the style.
    #[test]
    fn each_title_style_with_and_without_a_logo() {
        use std::cell::Cell;
        use nj_machine::machine::PosterKey;
        // counts the clear logo asked of the art source (per thread, as `tex::install` is)
        thread_local! { static ASKED: Cell<u32> = const { Cell::new(0) }; }
        struct Count;
        impl crate::ui::tex::Source for Count {
            fn probe(&self, _: u16, _: &str, _: i32, _: i32, _: bool) -> Option<PosterKey> { None }
            fn warm(&self, _: u16, _: &str, _: i32, _: i32, _: bool) -> crate::ui::tex::Warm { crate::ui::tex::Warm::Known }
            fn logo(&self, _: u16, _: &str) -> Option<PosterKey> {
                ASKED.with(|a| a.set(a.get() + 1));
                None
            }
            fn logo_warm(&self, _: u16, _: &str) -> crate::ui::tex::Warm { crate::ui::tex::Warm::Known }
            fn unresident(&self, _: PosterKey, _: bool) {}
            fn idle(&self) -> bool { true }
        }
        static SOURCE: Count = Count;
        crate::ui::tex::install(&SOURCE);
        let sid = ServerId::UNSET;
        let measure = crate::ui::fixture::FixtureMeasure;
        let runs = |s: &DetailScreen| {
            let meta = test_store().view();
            let context = cx(&measure, None);
            crate::ui::draw_census::capture_runs(|| s.draw_hero(Painter::recording(), &context, s.detail(meta)))
                .into_iter().map(|r| r.text).collect::<Vec<_>>()
        };
        for has_logo in [true, false] {
            let _guard = install(Detail { has_logo, ..episode(sid) });
            let meta = test_store().view();
            for style in [TitleStyle::Both, TitleStyle::LogoOnly, TitleStyle::TextOnly] {
                let mut s = screen("e2", DetailsLayout::PosterLeft);
                s.prefs.title_style = style;
                let chain = s.hero_chain(&measure, meta);
                ASKED.with(|a| a.set(0));
                let text = runs(&s);
                assert_eq!(ASKED.with(Cell::get) == 0, style == TitleStyle::TextOnly, "{style:?} logo={has_logo}: the logo asked");
                let logo_title = style == TitleStyle::LogoOnly && has_logo;
                assert_eq!(chain.logo_title, logo_title, "{style:?} logo={has_logo}");
                assert_eq!(text.iter().any(|t| t == "Episode 2"), !logo_title, "{style:?} logo={has_logo}: the text title {text:?}");
                let line = text.iter().find(|t| t.contains("S1")).cloned().unwrap_or_default();
                assert_eq!(line.starts_with("Episode 2"), logo_title, "{style:?} logo={has_logo}: the episode line {line:?}");
                assert_eq!(line.starts_with("A show"), !logo_title, "{style:?} logo={has_logo}: {line:?}");
                if logo_title {
                    assert_eq!(chain.logo, Rect::new(chain.info_x, chain.title_y, lay::LOGO_TITLE.0, lay::LOGO_TITLE.1));
                } else {
                    assert_eq!(chain.logo.w, lay::LOGO_W, "the top-right box");
                }
            }
            let s = screen("e2", DetailsLayout::BackdropLeft);
            assert_eq!(s.hero_chain(&measure, meta).logo_title, has_logo, "a backdrop sets the logo as the title");
            clear();
        }
        // the page every build drew: Both at Poster Left measures today's chain
        let _guard = install(episode(sid));
        let s = screen("e2", DetailsLayout::PosterLeft);
        let chain = s.hero_chain(&measure, test_store().view());
        assert_eq!((chain.info_x, chain.title_y, chain.logo, chain.logo_title),
            (lay::info_x(), lay::split_top(), Rect::new(lay::INFO_R - lay::LOGO_W, lay::split_top(), lay::LOGO_W, lay::LOGO_H), false));
        clear();
    }
}
