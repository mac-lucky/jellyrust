//! Migration inventory for the 73 legacy `ui/detail.rs` regressions.
//!
//! Geometry entries marked `ui/detail_layout.rs` are intentionally owned by Luna's shared-helper
//! port because Home and diagnostics consume the same contract. Every other entry remains in this
//! package, either in this module or beside the factored helper it exercises.

use super::*;
use nj_machine::machine::{Chrome, Host, InputEvent, PressRead, ScreenId};
use crate::ui::screen::{At, Focusable, ScreenArg};

#[derive(Clone, PartialEq, Eq)]
struct TestArg;
impl LogicalState for TestArg {
    fn write(&self, c: &mut Canon) { c.u32(0); }
    fn probe(&self, _: &mut String) {}
}

impl ScreenArg for TestArg {
    fn chrome(&self) -> Chrome {
        Chrome::None
    }
    fn id(&self) -> ScreenId {
        ScreenId(700)
    }
    fn title(&self) -> Option<&str> {
        None
    }
    fn same_instance(&self, other: &Self) -> bool {
        self == other
    }
}

struct TestHost;

impl Host for TestHost {
    type Arg = TestArg;
    type Fx = AppFx;
    type Msg = AppMsg;
    type Elem = u32;
    type Views<'a> = ();
    // `super::super::` (detail -> screens -> family) rather than the absolute spelling: `family`
    // is the Settings family's shared vocabulary, not a sibling screen — see `screens::family`'s
    // own module doc, and `screens::legal`/`screens::settings`'s identical `super::family::` use.
    type Init = super::super::family::NoInit;
    type Memory = PageMemory;
}

thread_local! {
    // TEST ONLY. This file drives one screen per test through free helper fns (`install`,
    // `step`, `apply_metadata`, ...) that pre-date per-owner `MetadataStore`s, so — unlike
    // `stores/person.rs`'s tests, which thread an owned `PersonStore` through every call
    // explicitly — the owner lives here instead, confined to the thread each test body runs on.
    // Every access still goes through `MetadataStore`'s own `run`/`state_mut`/`view` (the sole
    // owner API); this only changes WHERE the owner lives, not a second mechanism for reaching
    // it. `testlock::serial()` (already required before any of these helpers may be called)
    // keeps two tests from ever overlapping even if the runner reuses this thread.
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
            current: elem.map(|elem| FocusKey {
                entry: EntryId(7),
                elem,
            }),
        ..Default::default() },
        owner: nj_machine::machine::InputOwner::Entry(EntryId(7)),
    }
}

// Synchronizing the identity registry and querying/hash-writing a screen read shared stores
// and legacy panels. Require the caller's guard; acquiring one here would deadlock install().
fn bare(_guard: &nj_base::testlock::Serial, sid: ServerId, rk: &str) -> DetailScreen {
    let mut screen = DetailScreen {
        entry: EntryId(7),
        sid,
        rk: rk.into(),
        keys: vec![], next_elem: FIRST_ITEM_ELEM, key_by_local: Default::default(),
        local_by_key: Default::default(), gone_episodes: Default::default(), return_pending: false,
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
        trailer_ctl: trailer::Transport::IDLE,
        refresh: DetailRefreshPhase::None,
        refresh_gen: 0,
        restore_intent: None,
        teardown_cleared: false,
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
        more: CardRow::new(),
        more_seated: false,
        tabs: TabStrip::new(),
        season_pop: CtlPop::new(),
        ctl_pop: CtlPop::new(),
        season_metrics: season::Metrics::new(),
        about_rows: about::Rows::new(), seerr: super::seerr::SeerrRows::new(), seerr_on: false,
        selected: {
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

fn season(index: i64) -> crate::metadata::Season {
    crate::metadata::Season {
        rk: format!("season-{index}"),
        index,
        title: format!("Season {index}"),
        leaf_count: 2,
        viewed_leaf_count: 0,
    }
}

fn episode(rk: &str, index: i64) -> crate::metadata::Episode {
    crate::metadata::Episode {
        rk: rk.into(),
        index,
        season: 1,
        title: format!("Episode {index}"),
        dur_ms: 60_000,
        ..Default::default()
    }
}

fn detail(sid: ServerId, rk: &str) -> Detail {
    Detail {
        sid,
        rk: rk.into(),
        is_show: true,
        kind: "show".into(),
        seasons: vec![season(1), season(2)],
        episodes: vec![episode("e1", 1), episode("e2", 2)],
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
    // The *Also available* store outlives a page, so a test that seeded it hands the next one an
    // empty one — the addressed store cannot MIS-answer, but it can answer for an item a later
    // test happens to reuse the pair of.
    test_store().run(crate::stores::metadata::MetadataCmd::AltInstall {
        sid: crate::catalog::ServerId::UNSET,
        rk: String::new(),
        copies: Vec::new(),
    });
}

fn step(
    screen: &mut DetailScreen,
    event: &ScreenEvent<TestHost>,
    focus: Option<u32>,
) -> (Handled, Vec<nj_machine::machine::Stamped<TestHost>>) {
    screen.sync_keys(test_store().view());
    let focus = focus.and_then(|key| screen.engine_key(key).or(Some(key)));
    let translated;
    let event = match event {
        ScreenEvent::Activate(elem) => {
            translated = ScreenEvent::Activate(screen.engine_key(*elem).unwrap_or(*elem));
            &translated
        }
        ScreenEvent::FocusMoved { from, to, by } => {
            translated = ScreenEvent::FocusMoved { from: *from,
                to: FocusKey { entry: to.entry, elem: screen.engine_key(to.elem).unwrap_or(to.elem) }, by: *by };
            &translated
        }
        _ => event,
    };
    let measure = crate::ui::fixture::FixtureMeasure;
    let context = cx(&measure, focus);
    let mut effects = Vec::new();
    let mut present = nj_machine::present::Present::new();
    let handled = {
        let mut sink = Effects::new(
            &mut effects,
            nj_machine::machine::MachineId::Instance(nj_machine::machine::InstanceId(1)),
            &mut present,
        );
        Machine::<TestHost>::step(screen, event, &context, &mut sink)
    };
    (handled, effects)
}

#[test]
fn released_episode_cards_land_at_exact_rest() {
    let guard = install(detail(ServerId::UNSET, "show"));
    let mut screen = bare(&guard, ServerId::UNSET, "show");
    screen.episode_scale[0] = Spring::at(crate::ui::theme::EP_CARD_FOCUS_SCALE);
    screen.episode_scale[1] = Spring::at(crate::ui::theme::EP_CARD_FOCUS_SCALE);
    for frame in 1..=180 {
        step(&mut screen, &ScreenEvent::Tick(nj_machine::machine::Tick {
            ms: frame * 17, dt_us: 16_667,
        }), None);
    }
    for spring in &screen.episode_scale {
        assert_eq!((spring.pos, spring.vel), (1.0, 0.0));
    }
    clear();
}

/// details-features slice: ui/CLAUDE.md's host half of the two-tests rule for the rows that
/// animate. On a page settled at rest, focusing Next Up's card (a series page) or a More From This
/// Season card (an episode page) wakes the panel on that very frame, and it is that row's card that
/// moved; once focus leaves, the card lands at exact rest and the page reports nothing. Disable
/// Card Scaling holds either card in its box.
#[test]
fn the_season_rows_animate_while_focused_and_go_quiet_at_rest() {
    fn tick(screen: &mut DetailScreen, frame: &mut u32, focus: Option<u32>) -> bool {
        *frame += 1;
        let ms = *frame * 17;
        nj_machine::idle::scoped_motion(|| {
            step(screen, &ScreenEvent::Tick(nj_machine::machine::Tick { ms, dt_us: 16_667 }), focus);
        }).1
    }
    fn settle(screen: &mut DetailScreen, frame: &mut u32, focus: Option<u32>) -> bool {
        let mut quiet = false;
        for _ in 0..300 {
            quiet = !tick(screen, frame, focus);
        }
        quiet
    }
    let mut show = detail(ServerId::UNSET, "show");
    show.on_deck = Some(episode("e2", 2));
    let page = Detail { sid: ServerId::UNSET, rk: "e2".into(), kind: "episode".into(), season: 1,
        season_episodes: vec![episode("e1", 1), episode("e2", 2), episode("e3", 3)], ..Default::default() };
    // the More shelf's second card is the season's third episode: the open one is left out
    let rows: [(Detail, &str, u32, fn(&DetailScreen) -> f32); 2] = [
        (show, "show", season_rows::NEXT_UP_ELEM, |s| s.next_up.scale(0)),
        (page, "e2", season_rows::more_elem(1).unwrap(), |s| s.more.scale(1)),
    ];
    for (d, rk, card, scale) in rows {
        let guard = install(d);
        let mut screen = bare(&guard, ServerId::UNSET, rk);
        let mut frame = 0;
        assert!(settle(&mut screen, &mut frame, None), "{rk}: the page rests before the card is focused");
        assert!(tick(&mut screen, &mut frame, Some(card)), "{rk}: the pop reports while it runs");
        assert!(scale(&screen) > 1.0, "{rk}: it is this row's card that moved");
        assert!(settle(&mut screen, &mut frame, Some(card)), "{rk}: the popped card rests too");
        assert!(scale(&screen) > 1.0, "{rk}: at its peak");
        assert!(tick(&mut screen, &mut frame, None), "{rk}: letting go reports");
        assert!(settle(&mut screen, &mut frame, None), "{rk}: at rest nothing is requested");
        assert_eq!(scale(&screen), 1.0, "{rk}: the card is back in its box");
        let off = crate::ui::card_row::no_card_scaling_for_test();
        settle(&mut screen, &mut frame, Some(card));
        assert_eq!(scale(&screen), 1.0, "{rk}: Disable Card Scaling, no pop");
        drop(off);
        clear();
        drop(guard);
    }
}

/// `DetailScreen::pump_restore` now takes the same `fx: &mut Effects<'_, H>` every other
/// dispatch path does; this test file drives it with a throwaway sink, mirroring `step`'s own
/// scaffold, since none of the call sites below inspect the pushed effects.
fn pump_restore(screen: &mut DetailScreen) {
    let mut effects = Vec::new();
    let mut present = nj_machine::present::Present::new();
    let mut sink = Effects::new(
        &mut effects,
        nj_machine::machine::MachineId::Instance(nj_machine::machine::InstanceId(1)),
        &mut present,
    );
    screen.pump_restore::<TestHost>(test_store().view(), &mut sink);
}

#[test]
fn logical_hash_names_the_mounted_item() {
    let _guard = nj_base::testlock::serial();
    assert_ne!(
        bare(&_guard, ServerId::UNSET, "a").hash(),
        bare(&_guard, ServerId::UNSET, "b").hash()
    );
}

#[test]
fn logical_hash_names_the_full_restore_target() {
    let _guard = nj_base::testlock::serial();
    let mut a = bare(&_guard, ServerId::UNSET, "show");
    let mut b = bare(&_guard, ServerId::UNSET, "show");
    let mut left = Spot {
        section: 2,
        col: 1,
        ep_text: true,
        saved_col: [0, 1, 2, 3, 4, 5, 0, 0, 0, 0, 0],
        season: Some(2),
    };
    let right = left.clone();
    left.col = 0;
    a.restore_episode(&left, Some("e1"), test_store().view());
    b.restore_episode(&right, Some("e2"), test_store().view());
    assert_ne!(a.hash(), b.hash());
    let settled = b.hash();
    b.refresh = DetailRefreshPhase::Deferred;
    assert_ne!(settled, b.hash(), "a future reconciliation request is logical state");
}

#[test]
fn logical_hash_names_the_debounce_deadline() {
    let _guard = nj_base::testlock::serial();
    let mut a = bare(&_guard, ServerId::UNSET, "show");
    let mut b = bare(&_guard, ServerId::UNSET, "show");
    a.pending_season = Some(1);
    b.pending_season = Some(1);
    a.season_settle = 0.05;
    b.season_settle = 0.15;
    assert_ne!(a.hash(), b.hash());
}

#[test]
fn refresh_obligation_is_logical_state_without_a_restore_intent() {
    let guard = nj_base::testlock::serial();
    let mut screen = bare(&guard, ServerId::UNSET, "show");
    let none = screen.hash();
    screen.refresh = DetailRefreshPhase::Deferred;
    let deferred = screen.hash();
    screen.refresh = DetailRefreshPhase::Requested;
    let requested = screen.hash();
    assert_ne!(none, deferred);
    assert_ne!(none, requested);
    assert_ne!(deferred, requested);
    let mut probe = String::new();
    screen.probe(&mut probe);
    assert!(probe.contains("restore=false") && probe.contains("refresh=Requested"));
}

#[test]
fn detail_enter_preserves_the_refresh_truth_table_without_focus_restoration() {
    let guard = nj_base::testlock::serial();
    let sid = ServerId::UNSET;
    for cached in [false, true] {
        for phase in [DetailRefreshPhase::None, DetailRefreshPhase::Deferred, DetailRefreshPhase::Requested] {
            for status in [None, Some(true), Some(false)] {
                test_store().run(MetadataCmd::Clear);
                crate::metadata::set_current_for_test(test_store().state_mut(), cached.then(|| detail(sid, "show")));
                let pending = status.and_then(|loading| {
                    let generation = crate::metadata::begin_detail_for_test(test_store().adapter_ref(), sid, "show");
                    if !loading {
                        let (__s, __a) = test_store().split_for_test();
                        crate::metadata::land_detail_for_test(__s, __a, sid, "show", generation, None);
                    }
                    loading.then_some(generation)
                });
                assert_eq!(test_store().view().detail_request_status(sid, "show"), status);
                let mut screen = bare(&guard, sid, "show");
                screen.refresh = phase;
                let generation = crate::metadata::detail_generation_for_test(test_store().adapter_ref());
                let (_, entered) = step(&mut screen, &ScreenEvent::Enter(crate::ui::screen::Enter::Restored), None);
                // Both request paths (the direct RequestDetail push and start_reconciliation's
                // own) only ENQUEUE the command; a real Bridge applies it on its next dispatch
                // turn. This file drives no dispatcher, so it must apply it itself before reading
                // the generation the request is expected to have minted.
                apply_metadata_effects(&entered);
                let requests = match phase {
                    DetailRefreshPhase::Deferred => 1,
                    DetailRefreshPhase::Requested => u32::from(status.is_none()),
                    DetailRefreshPhase::None => u32::from(!cached && status != Some(true)),
                };
                assert_eq!(crate::metadata::detail_generation_for_test(test_store().adapter_ref()), generation + requests,
                    "cached={cached} phase={phase:?} status={status:?}");
                pump_restore(&mut screen);
                let expected = match (phase, status) {
                    (DetailRefreshPhase::None, _) | (DetailRefreshPhase::Requested, Some(false)) => DetailRefreshPhase::None,
                    _ => DetailRefreshPhase::Requested,
                };
                assert_eq!(screen.refresh, expected,
                    "cached={cached} phase={phase:?} status={status:?} after={:?}",
                    test_store().view().detail_request_status(sid, "show"));
                assert!(screen.restore_intent.is_none());
                // Synthetic workers still owe a terminal acknowledgment after supersession;
                // otherwise this matrix exhausts the production reservation budget itself.
                if let Some(generation) = pending {
                    let (__s, __a) = test_store().split_for_test();
                    crate::metadata::land_detail_for_test(__s, __a, sid, "show", generation, None);
                }
                if requests > 0 {
                    let (__s, __a) = test_store().split_for_test();
                    crate::metadata::land_detail_for_test(__s, __a, sid, "show", generation + requests, None);
                }
                test_store().pump_detail();
            }
        }
    }
    test_store().run(MetadataCmd::Clear);
    clear();
}

/// **T2 pin.** `start_reconciliation` (`Enter(Restored)`'s promotion of a `Deferred` obligation)
/// pushes `RequestDetail` onto the deferred `AppFx::Store` queue and flips `self.refresh` to
/// `Requested` in the SAME synchronous step — but the store only admits that command on a later
/// drain iteration (`Bridge::app_fx` -> `Fx::Deliver` to the store machine, several queue pops
/// later; see `ui/dispatch.rs::drain`/`absorb`). If a `StoreChanged` or `Tick` reaches this
/// screen's `pump_restore` inside that window, the store still answers with the STALE terminal
/// (`Some(false)`) left by the PREVIOUS reconciliation at this exact `(sid, rk)` address.
///
/// Closed by IDENTITY, not synchrony: `DetailScreen::step` has no same-turn boundary the way
/// `app::content::refresh_content` does for `DetailRestore` (see C1fix, `3b628b23`) — `Cx`
/// publishes stores as read-only views, so there is no `&mut Stores` here by construction. Rather
/// than widen `Cx`/`Rig`, `start_reconciliation` now records `self.refresh_gen =
/// meta.detail_generation()` — the generation that already existed BEFORE this promotion's own
/// request is admitted — and `pump_restore`'s `(Requested, Some(false))` arm only retires the
/// obligation once `meta.detail_generation() > self.refresh_gen`, mirroring the generation check
/// completions already use for T3 (`metadata.rs`'s `if gen != adapter.detail_gen...`).
#[test]
fn enter_restored_promotion_survives_a_stale_terminal_before_admission_t2() {
    let guard = install(detail(ServerId::UNSET, "show"));
    // Seed a stale, already-completed reconciliation at this exact address so the store answers
    // `Some(false)` (a completed reconciliation to consume) before the NEW request is admitted.
    let generation = crate::metadata::begin_detail_for_test(test_store().adapter_ref(), ServerId::UNSET, "show");
    {
        let (__s, __a) = test_store().split_for_test();
        crate::metadata::land_detail_for_test(__s, __a, ServerId::UNSET, "show", generation, None);
    }
    assert_eq!(test_store().view().detail_request_status(ServerId::UNSET, "show"), Some(false));

    let mut screen = bare(&guard, ServerId::UNSET, "show");
    screen.refresh = DetailRefreshPhase::Deferred; // obligation carried while this page was covered

    // Enter(Restored) promotes Deferred -> Requested and pushes RequestDetail, synchronously with
    // the phase flip, but the pushed effect is not yet admitted to the store.
    let (_, entered) = step(&mut screen, &ScreenEvent::Enter(crate::ui::screen::Enter::Restored), None);
    assert_eq!(screen.refresh, DetailRefreshPhase::Requested, "Enter(Restored) must promote the obligation");
    assert!(
        entered.iter().any(|e| matches!(
            &e.fx,
            Fx::App(AppFx::Store(StoreId::Metadata, StoreCmd::Metadata(MetadataCmd::RequestDetail { .. })))
        )),
        "Enter(Restored) must have queued the reconciliation request"
    );

    // Simulate a StoreChanged/Tick landing BEFORE the drain admits that queued command:
    // deliberately do NOT run `apply_metadata_effects` first, unlike every other test in this file.
    pump_restore(&mut screen);

    assert_ne!(
        screen.refresh,
        DetailRefreshPhase::None,
        "T2: a freshly promoted reconciliation obligation must survive a stale terminal result that \
         predates the request which is still only queued, not yet admitted to the owning store"
    );
    test_store().run(MetadataCmd::Clear);
    clear();
}

#[test]
fn restore_memory_cannot_rewind_a_newer_refresh_obligation() {
    let guard = install(detail(ServerId::UNSET, "show"));
    for phase in [DetailRefreshPhase::Deferred, DetailRefreshPhase::Requested] {
        for cancelled in [false, true] {
            let mut screen = bare(&guard, ServerId::UNSET, "show");
            let PageMemory::Detail(memory) = Screen::<TestHost>::memory_at(&screen, None) else { unreachable!() };
            let spot = Spot { section: 2, season: Some(2), ..Default::default() };
            screen.restore_episode(&spot, Some("e2"), test_store().view());
            screen.refresh = phase;
            if cancelled { screen.restore_intent = None; }
            step(&mut screen, &ScreenEvent::RestoreMemory(PageMemory::Detail(memory)), None);
            assert_eq!(screen.refresh, phase, "old navigation memory cannot discharge the write");
            if !cancelled {
                let intent = screen.restore_intent.as_ref().unwrap();
                assert_eq!(intent.spot, spot);
                assert_eq!(intent.episode.as_deref(), Some("e2"));
            }
        }
    }
    clear();
}

/// **T1 pin (contract).** A refresh/reconciliation obligation must survive a CANCELLED
/// focus-restore intent: directional input cancels `restore_intent` (the `ScreenEvent::Input`
/// arm below, `mod.rs`'s `Key::Up|Down|Left|Right` guard), but it must leave `self.refresh` alone
/// — the two are independent obligations, and only the store's own terminal landing may retire
/// the server one. Checked red by mutation: making that same guard also zero `self.refresh`
/// (simulating the T1 defect — an obligation folded into the cancellable intent) turns the first
/// assertion below red (`left: None, right: Requested`); reverted before commit, not left in the
/// tree. This test predates Stage C2 (landed with ViewState's own refactor, `4b390cdd`) but was
/// not labelled as the T1 pin the contract calls for until now.
#[test]
fn cancelled_focus_restoration_still_terminates_reconciliation_on_success_or_failure() {
    let guard = nj_base::testlock::serial();
    let sid = ServerId::UNSET;
    for success in [false, true] {
        test_store().run(MetadataCmd::Clear);
        crate::metadata::set_current_for_test(test_store().state_mut(), Some(detail(sid, "show")));
        let generation = crate::metadata::begin_detail_for_test(test_store().adapter_ref(), sid, "show");
        let mut screen = bare(&guard, sid, "show");
        screen.restore_episode(&Spot::default(), Some("e2"), test_store().view());
        screen.refresh = DetailRefreshPhase::Requested;
        step(&mut screen, &ScreenEvent::Input(nj_machine::machine::InputEvent {
            at: Default::default(), source: nj_machine::machine::Source::Script,
            kind: InputKind::Key { key: Key::Down, edge: Edge::Down, sym: 0, wcode: 0, at_edge: false },
        }), None);
        assert!(screen.restore_intent.is_none());
        assert_eq!(screen.refresh, DetailRefreshPhase::Requested);
        let (__s, __a) = test_store().split_for_test();
        assert_eq!(crate::metadata::land_detail_for_test(__s, __a, sid, "show", generation,
            success.then(|| detail(sid, "show"))), success);
        step(&mut screen, &ScreenEvent::StoreChanged(StoreId::Metadata.ord(), generation), None);
        assert_eq!(screen.refresh, DetailRefreshPhase::None);
        assert!(screen.restore_intent.is_none());
        pump_restore(&mut screen);
        assert_eq!(crate::metadata::detail_generation_for_test(test_store().adapter_ref()), generation);
    }
    test_store().run(MetadataCmd::Clear);
    clear();
}

#[test]
fn a_spot_round_trips_through_the_page_it_describes() {
    let sid = ServerId::UNSET;
    let mut d = detail(sid, "show");
    d.cur_season = 1;
    d.related = (0..6)
        .map(|i| crate::catalog_fetch::PmsMovie {
            sid,
            rk: format!("r{i}"),
            ..Default::default()
        })
        .collect();
    let _guard = install(d);
    let mut screen = bare(&_guard, sid, "show");
    let measure = crate::ui::fixture::FixtureMeasure;
    for (elem, section, col, text) in [
        (hero::ELEM_PLAY, 0, 0, false),
        // player-extras slice: Ghost Mode stands between them (Hide Ghost Mode Button off)
        (hero::ELEM_GHOST, 0, 1, false),
        (hero::ELEM_MARK_WATCHED, 0, 2, false),
        (season::elem(1).unwrap(), 1, 1, false),
        (
            episodes::elem(1, episodes::Row::Still).unwrap(),
            2,
            1,
            false,
        ),
        (episodes::elem(1, episodes::Row::Text).unwrap(), 2, 1, true),
        (related::elem(5).unwrap(), 3, 5, false),
        (about::CARD_ELEM, 5, 0, false),
    ] {
        let elem = screen.engine_key(elem).expect("fixture item key");
        let spot = screen.spot(Some(FocusKey {
            entry: EntryId(7),
            elem,
        }), SpotFacts::of(&screen, test_store().view()));
        assert_eq!((spot.section, spot.col, spot.ep_text), (section, col, text));
        screen.restore(&spot, test_store().view());
        let restored = Focusable::<TestHost>::reconcile(
            &screen,
            FocusKey {
                entry: EntryId(7),
                elem: hero::ELEM_PLAY,
            },
            &cx(&measure, None),
        );
        assert_eq!(restored.elem, elem);
        screen.restore_intent = None;
    }
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(Detail {
        sid,
        rk: "movie".into(),
        kind: "movie".into(),
        part: "/library/parts/1".into(),
        ..Default::default()
    }));
    let movie = bare(&_guard, sid, "movie");
    let languages = movie.spot(Some(FocusKey {
        entry: EntryId(7),
        elem: about::LANGUAGES_ELEM,
    }), SpotFacts::of(&movie, test_store().view()));
    assert_eq!((languages.section, languages.col), (5, 2));
    clear();
}

#[test]
fn a_restored_spot_clamps_onto_an_item_whose_lists_shrank() {
    let sid = ServerId::UNSET;
    let _guard = nj_base::testlock::serial();
    crate::metadata::set_current_for_test(test_store().state_mut(), None);
    let mut screen = bare(&_guard, sid, "show");
    let measure = crate::ui::fixture::FixtureMeasure;
    let want = FocusKey {
        entry: EntryId(7),
        elem: hero::ELEM_PLAY,
    };
    let spot = Spot {
        section: 3,
        col: 5,
        season: Some(1),
        ..Default::default()
    };
    screen.restore(&spot, test_store().view());
    assert_eq!(
        Focusable::<TestHost>::reconcile(&screen, want, &cx(&measure, None)).elem,
        hero::ELEM_PLAY,
        "a restore with no Detail yet stays on the safe hero fallback"
    );

    let mut d = detail(sid, "show");
    d.related = vec![Default::default(), Default::default()];
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(d));
    screen.restore(&spot, test_store().view());
    assert_eq!(
        Focusable::<TestHost>::reconcile(&screen, want, &cx(&measure, None)).elem,
        screen.engine_key(related::elem(1).unwrap()).unwrap(),
        "a remembered column clamps to the last item in the surviving row"
    );
    let mut no_related = detail(sid, "show");
    no_related.related.clear();
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(no_related));
    screen.restore(&spot, test_store().view());
    assert_eq!(
        Focusable::<TestHost>::reconcile(&screen, want, &cx(&measure, None)).elem,
        hero::ELEM_PLAY,
        "a missing remembered row falls back to the always-present hero"
    );
    clear();
}

#[test]
fn a_movie_spot_does_not_wait_for_a_season_that_will_never_land() {
    let sid = ServerId::UNSET;
    let _guard = install(Detail {
        sid,
        rk: "movie".into(),
        kind: "movie".into(),
        ..Default::default()
    });
    let mut screen = bare(&_guard, sid, "movie");
    screen.restore(&Spot {
        section: 5,
        season: None,
        ..Default::default()
    }, test_store().view());
    let measure = crate::ui::fixture::FixtureMeasure;
    let restored = Focusable::<TestHost>::reconcile(
        &screen,
        FocusKey {
            entry: EntryId(7),
            elem: hero::ELEM_PLAY,
        },
        &cx(&measure, None),
    );
    assert_eq!(restored.elem, about::CARD_ELEM);
    assert!(screen
        .restore_intent
        .as_ref()
        .is_some_and(|r| !r.season_requested));
    clear();
}

#[test]
fn the_filmstrips_text_row_opens_that_episodes_own_page() {
    let d = detail(ServerId::UNSET, "show");
    let key = episodes::elem(1, episodes::Row::Text).unwrap();
    assert_eq!(
        episodes::action(&d, key, false),
        episodes::Action::OpenDetail(ServerId::UNSET, "e2".into())
    );
    let _guard = install(d);
    let mut screen = bare(&_guard, ServerId::UNSET, "show");
    let (_, effects) = step(
        &mut screen,
        &ScreenEvent::PressCommit(nj_machine::machine::PressId(1)),
        Some(key),
    );
    assert!(effects.iter().any(|effect| matches!(
        &effect.fx,
        Fx::App(AppFx::Content(ContentReq::Push(ContentArg::Detail { rk, .. }))) if rk == "e2"
    )));
    clear();
}

#[test]
fn the_related_shelf_raises_the_same_open_request() {
    let mut empty = detail(ServerId::UNSET, "show");
    empty.related = vec![Default::default()];
    assert_eq!(
        related::action(&empty, related::elem(0).unwrap()),
        related::Action::None,
        "a row with no ratingKey is not a destination"
    );
    let mut d = detail(ServerId::UNSET, "show");
    d.related = vec![crate::catalog_fetch::PmsMovie {
        sid: ServerId::UNSET,
        rk: "related".into(),
        ..Default::default()
    }];
    assert_eq!(
        related::action(&d, related::elem(0).unwrap()),
        related::Action::OpenDetail(ServerId::UNSET, "related".into())
    );
    let _guard = install(d);
    let mut screen = bare(&_guard, ServerId::UNSET, "show");
    let (_, effects) = step(
        &mut screen,
        &ScreenEvent::PressCommit(nj_machine::machine::PressId(1)),
        Some(related::elem(0).unwrap()),
    );
    assert!(effects.iter().any(|effect| matches!(
        &effect.fx,
        Fx::App(AppFx::Content(ContentReq::Push(ContentArg::Detail { rk, .. }))) if rk == "related"
    )));
    clear();
}

#[test]
fn an_open_request_does_not_outlive_its_page() {
    let sid = ServerId::UNSET;
    let mut d = detail(sid, "show");
    d.related = vec![crate::catalog_fetch::PmsMovie {
        sid,
        rk: "related".into(),
        ..Default::default()
    }];
    let _guard = install(d);
    let mut screen = bare(&_guard, sid, "show");
    let press = ScreenEvent::PressCommit(nj_machine::machine::PressId(1));
    let (_, first) = step(&mut screen, &press, Some(related::elem(0).unwrap()));
    assert!(first
        .iter()
        .any(|effect| matches!(&effect.fx, Fx::App(AppFx::Content(ContentReq::Push(_))))));
    let mut replacement = bare(&_guard, sid, "replacement");
    let (_, replacement_effects) = step(&mut replacement, &press, Some(related::elem(0).unwrap()));
    assert!(
        !replacement_effects
            .iter()
            .any(|effect| matches!(&effect.fx, Fx::App(AppFx::Content(ContentReq::Push(_))))),
        "a replacement page cannot inherit an earlier instance's action"
    );
    // Unmount only ENQUEUES its `MetadataCmd::Clear` (a real Bridge applies it on the next
    // dispatch turn); this test drives no dispatcher, so it must apply that effect itself before
    // asking whether the page still answers a press — otherwise `test_store()` still holds the
    // Detail this page unmounted from, and the assertion below would prove nothing.
    let (_, unmount_effects) = step(&mut screen, &ScreenEvent::Unmount, None);
    apply_metadata_effects(&unmount_effects);
    let (_, after) = step(&mut screen, &press, Some(related::elem(0).unwrap()));
    assert!(!after
        .iter()
        .any(|effect| matches!(&effect.fx, Fx::App(AppFx::Content(ContentReq::Push(_))))));
    clear();
}

/// Applies every `AppFx::Store(StoreId::Metadata, ..)` effect in `effects` to `test_store()` —
/// the store-side half of what a real `Bridge` does on its next dispatch turn, for tests that
/// drive a screen with no dispatcher around it (see `step`'s own module doc).
fn apply_metadata_effects(effects: &[nj_machine::machine::Stamped<TestHost>]) {
    for effect in effects {
        if let Fx::App(AppFx::Store(StoreId::Metadata, StoreCmd::Metadata(cmd))) = &effect.fx {
            test_store().run(cmd.clone());
        }
    }
}

/// **The *Version* pill is there exactly while the item has more than one version**, opens the
/// *Version* surface, and a choice that comes back for THIS page's item swaps the version the page
/// describes — while one for another item is ignored.
#[test]
fn the_version_pill_opens_the_chooser_and_a_choice_swaps_the_page() {
    let sid = ServerId::from_raw(1);
    let version = |part: &str, vcodec: &str| crate::metadata::Version {
        title: String::new(),
        facts: crate::metadata::VersionFacts { part: part.into(), vcodec: vcodec.into(), ..Default::default() },
    };
    let guard = install(Detail {
        sid,
        rk: "movie".into(),
        kind: "movie".into(),
        part: "/p/0".into(),
        vcodec: "hevc".into(),
        versions: vec![version("/p/0", "hevc"), version("/p/1", "h264")],
        ..Default::default()
    });
    let mut screen = bare(&guard, sid, "movie");
    assert!(screen.hero_set(test_store().view()).version);

    let (_, opened) = step(&mut screen, &ScreenEvent::Activate(hero::ELEM_VERSION), None);
    assert!(
        opened.iter().any(|e| matches!(&e.fx, Fx::App(AppFx::Content(ContentReq::Panel(ContentPanel::Versions { .. }))))),
        "the pill opens the Version surface"
    );

    let elsewhere = AppMsg::VersionChosen { sid, rk: "other".into(), part: "/p/1".into() };
    let (_, ignored) = step(&mut screen, &ScreenEvent::App(elsewhere), None);
    assert!(ignored.iter().all(|e| !matches!(&e.fx, Fx::App(AppFx::Store(..)))));

    let chosen = AppMsg::VersionChosen { sid, rk: "movie".into(), part: "/p/1".into() };
    let (_, swapped) = step(&mut screen, &ScreenEvent::App(chosen), None);
    apply_metadata_effects(&swapped);
    let d = test_store().view().current().cloned().expect("still loaded");
    assert_eq!((d.part.as_str(), d.vcodec.as_str()), ("/p/1", "h264"));

    crate::metadata::set_current_for_test(test_store().state_mut(), Some(Detail {
        sid,
        rk: "movie".into(),
        kind: "movie".into(),
        part: "/p/0".into(),
        versions: vec![version("/p/0", "hevc")],
        ..Default::default()
    }));
    assert!(!screen.hero_set(test_store().view()).version, "one version, no pill");
    clear();
}

/// **The *Audio & Subtitles* pill is there while the leaf has a track choice to make**, opens the
/// chooser, a choice for THIS page's item lands in the store (one for another item is ignored), and
/// Play then carries it. A show page, whose lists are borrowed from an episode, offers no pill.
#[test]
fn the_tracks_pill_opens_the_chooser_and_play_carries_the_choice() {
    let sid = ServerId::from_raw(1);
    let audio = |id: i64, codec: &str| crate::metadata::Stream { id, index: id - 1, codec: codec.into(), channels: 6, ..Default::default() };
    let guard = install(Detail {
        sid,
        rk: "movie".into(),
        kind: "movie".into(),
        part: "/p/0".into(),
        vcodec: "hevc".into(),
        audio: vec![audio(2, "eac3"), audio(3, "ac3")],
        ..Default::default()
    });
    let mut screen = bare(&guard, sid, "movie");
    assert!(screen.hero_set(test_store().view()).tracks);

    let (_, opened) = step(&mut screen, &ScreenEvent::Activate(hero::ELEM_TRACKS), None);
    assert!(
        opened.iter().any(|e| matches!(&e.fx, Fx::App(AppFx::Content(ContentReq::Panel(ContentPanel::TrackChoice { .. }))))),
        "the pill opens the chooser"
    );

    let choice = crate::metadata::TrackChoice { audio: Some(3), subtitle: Some(0) };
    let elsewhere = AppMsg::TracksChosen { sid, rk: "other".into(), part: "/p/0".into(), choice };
    let (_, ignored) = step(&mut screen, &ScreenEvent::App(elsewhere), None);
    assert!(ignored.iter().all(|e| !matches!(&e.fx, Fx::App(AppFx::Store(..)))));

    let chosen = AppMsg::TracksChosen { sid, rk: "movie".into(), part: "/p/0".into(), choice };
    let (_, stored) = step(&mut screen, &ScreenEvent::App(chosen), None);
    apply_metadata_effects(&stored);
    assert_eq!(test_store().view().current().map(|d| d.tracks), Some(choice));

    let (_, played) = step(&mut screen, &ScreenEvent::Activate(hero::ELEM_PLAY), Some(hero::ELEM_PLAY));
    let tracks = played.iter().find_map(|e| match &e.fx {
        Fx::App(AppFx::Content(ContentReq::Play { tracks, .. })) => Some(*tracks),
        _ => None,
    });
    assert_eq!(tracks, Some(Some(choice)), "Play starts on the chosen tracks");

    crate::metadata::set_current_for_test(test_store().state_mut(), Some(Detail {
        sid,
        rk: "movie".into(),
        kind: "show".into(),
        is_show: true,
        audio: vec![audio(2, "eac3"), audio(3, "ac3")],
        ..Default::default()
    }));
    assert!(!screen.hero_set(test_store().view()).tracks, "a show container has no file to choose in");
    clear();
}

/// **The Languages column is the PAGE's answer about the PAGE's item, and no surface is involved.**
///
/// Red-first, and SIMULATED rather than historical: the old spelling was
/// `ui::tracks_panel::is_available()`, a function of a module this commit deletes. Narrow
/// `DetailScreen::tracks_available` to `test_store().view().current().is_some_and(describes)` — which
/// is exactly what that function did — and this fails on the first leg: a Detail page mounted on an
/// item whose own fetch has not landed answers from whatever landed LAST, which after a step
/// through a Person page is another film. The About footer would then draw a MORE affordance and
/// publish a fourth pressable element for a column describing a file this page has never seen.
///
/// The panel is never presented in either leg, which is the other half of the claim: the
/// availability question is settled entirely on the page's own state.
#[test]
fn tracks_availability_is_detail_state_not_surface_state() {
    // A leaf with a file — the item some OTHER page loaded, still standing in the store.
    let elsewhere = Detail {
        sid: ServerId::UNSET,
        rk: "elsewhere".into(),
        part: "/library/parts/751/1745595530/file.mp4".into(),
        ..Default::default()
    };
    let _guard = install(elsewhere);

    // This page is standing on a different item and its own fetch has not landed.
    let screen = DetailScreen::new(EntryId(7), ServerId::UNSET, "here".into(),
        crate::catalog_fetch::HubsSnapshot::empty_for_test().view());
    assert!(
        !screen.tracks_available(test_store().view()),
        "the page has no item of its own yet, so there is no file it can describe"
    );
    assert!(
        screen.locate(about::LANGUAGES_ELEM, test_store().view()).is_none(),
        "…and the About footer publishes no Languages element to press"
    );

    // The page's OWN item lands, and it is a show: its streams are episode 1's, so still no file.
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(detail(ServerId::UNSET, "here")));
    assert!(!screen.tracks_available(test_store().view()), "a show has no file of its own");
    assert!(screen.locate(about::LANGUAGES_ELEM, test_store().view()).is_none());

    // A leaf with a part, on this page's own key: now the column is pressable.
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(Detail {
        sid: ServerId::UNSET,
        rk: "here".into(),
        part: "/library/parts/751/1745595530/file.mp4".into(),
        ..Default::default()
    }));
    assert!(screen.tracks_available(test_store().view()));
    assert!(
        matches!(screen.locate(about::LANGUAGES_ELEM, test_store().view()), Some(Located::About(1))),
        "the page's own leaf has a file, so the column is the About footer's second element"
    );
    clear();
    test_store().run(MetadataCmd::Clear);
}

#[test]
fn opening_a_catalog_row_mounts_on_it_without_blocking_on_the_fetch() {
    let _guard = nj_base::testlock::serial();
    let mut pms_state = crate::catalog_fetch::PmsState::default();
    let pms_adapter = std::sync::Arc::new(crate::catalog_fetch::PmsAdapter::default());
    crate::catalog_fetch::seed_for_test(&mut pms_state, &pms_adapter, 3, crate::catalog_fetch::HubState::Ready);
    test_store().run(MetadataCmd::Clear);
    let row = crate::catalog_fetch::movie(&pms_state, 1).expect("seeded catalog row");
    let (sid, rk) = (row.sid, row.rk.clone());
    let hubs_snap = crate::catalog_fetch::hubs_snapshot(&pms_state);
    let mut screen = DetailScreen::new(EntryId(7), sid, rk.clone(), hubs_snap.view());
    assert_eq!((screen.sid, screen.rk.as_str()), (sid, rk.as_str()));
    assert!(
        test_store().view().current().is_none(),
        "construction must not run the fetch to completion inline"
    );
    // The fetch itself starts on the mounted page's first Enter (T2: the request is admitted in
    // the same step that publishes it), not on construction — a real Bridge delivers Mount then
    // Enter right after the Push this test simulates by driving both directly.
    step(&mut screen, &ScreenEvent::Mount, None);
    let (_, entered) = step(&mut screen, &ScreenEvent::Enter(crate::ui::screen::Enter::Fresh {
        focus: crate::ui::screen::FocusTarget::ContainerGroup(nj_machine::machine::GroupId(0)),
    }), None);
    apply_metadata_effects(&entered);
    assert!(
        crate::metadata::detail_loading(test_store().adapter_ref()),
        "the asynchronous request is in flight"
    );
    test_store().run(MetadataCmd::Clear);
}

#[test]
fn a_crew_only_item_still_gets_the_cast_and_crew_shelf() {
    let _guard = nj_base::testlock::serial();
    let mut d = detail(ServerId::UNSET, "show");
    d.cast.clear();
    d.crew.push(crate::metadata::Cast {
        tag: "Writer".into(),
        role: "Writer".into(),
        thumb: String::new(),
        id: 1,
        tag_key: String::new(),
    });
    let screen = bare(&_guard, ServerId::UNSET, "show");
    let (sections, n) = screen.sections(Some(&d));
    assert!(sections[..n].contains(&4));
}

#[test]
fn hero_focus_is_clamped_when_the_control_set_shrinks_under_it() {
    let sid = ServerId::UNSET;
    let _guard = install(Detail {
        sid,
        rk: "show".into(),
        resume_ms: 0,
        ..Default::default()
    });
    let screen = bare(&_guard, sid, "show");
    let measure = crate::ui::fixture::FixtureMeasure;
    let got = Focusable::<TestHost>::reconcile(
        &screen,
        FocusKey {
            entry: EntryId(7),
            elem: hero::ELEM_RESTART,
        },
        &cx(&measure, None),
    );
    assert_eq!(got.elem, hero::ELEM_PLAY);
    clear();
}

#[test]
fn hero_focus_follows_its_control_when_the_set_grows_under_it() {
    let sid = ServerId::UNSET;
    let _guard = install(Detail {
        sid,
        rk: "show".into(),
        resume_ms: 30,
        dur_ms: 100,
        ..Default::default()
    });
    let screen = bare(&_guard, sid, "show");
    let measure = crate::ui::fixture::FixtureMeasure;
    let want = FocusKey {
        entry: EntryId(7),
        elem: hero::ELEM_MARK_WATCHED,
    };
    assert_eq!(
        Focusable::<TestHost>::reconcile(&screen, want, &cx(&measure, None)),
        want
    );
    clear();
}

#[test]
fn hero_focus_survives_a_control_appearing_in_the_middle_of_the_row() {
    let before = hero::HeroSet {
        restart: true,
        trailer: false,
        version: false,
        tracks: false,
        alt: false,
        mark: PosterMark::None,
        favorite: Some(false),
        ghost: false,
    };
    let after = hero::HeroSet {
        alt: true,
        ..before
    };
    let before_index = hero::watch_index(before).unwrap();
    let after_index = hero::watch_index(after).unwrap();
    assert_eq!(
        after_index,
        before_index + 1,
        "Alt was inserted before the tail"
    );
    assert_eq!(
        hero::ctl_at(before, before_index).unwrap().elem(),
        hero::ctl_at(after, after_index).unwrap().elem(),
        "the engine key follows the watch control rather than its shifted position"
    );
}

#[test]
fn restart_drops_the_resume_both_play_paths_bake_in() {
    // Ordinary Play reads the Resume rewind preference: a session of the test's own, at its default.
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("detail-play-resume");
    for (resume_ms, duration_ms, expected) in [
        (1_800_000, 7_200_000, 1_800_000_000_000),
        (600_000, 2_700_000, 600_000_000_000),
    ] {
        assert_eq!(
            play_resume_ns(false, resume_ms, duration_ms),
            expected,
            "ordinary Play keeps the resume produced by the Plex rule"
        );
        assert_eq!(
            play_resume_ns(true, resume_ms, duration_ms),
            0,
            "Restart drops the resume after either the movie or episode request resolves"
        );
    }
}

#[test]
fn a_watched_toggle_holds_the_filmstrips_place_and_a_stale_latch_never_steers_a_tab_switch() {
    let sid = ServerId::UNSET;
    let mut d = detail(sid, "show");
    d.cur_season = 1;
    d.episodes.push(episode("e3", 3));
    let _guard = install(d);
    let measure = crate::ui::fixture::FixtureMeasure;
    let want = FocusKey {
        entry: EntryId(7),
        elem: episodes::elem(0, episodes::Row::Still).unwrap(),
    };

    let mut screen = bare(&_guard, sid, "show");
    let spot = Spot {
        section: 2,
        col: 2,
        season: Some(2),
        ..Default::default()
    };
    screen.restore_episode(&spot, Some("e3"), test_store().view());
    let kept = Focusable::<TestHost>::reconcile(&screen, want, &cx(&measure, None));
    assert_eq!(screen.locate(kept.elem, test_store().view()).and_then(Located::local_key).and_then(episodes::locate), Some((2, episodes::Row::Still)));

    let mut changed_season = detail(sid, "show");
    changed_season.cur_season = 0;
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(changed_season));
    screen.restore_intent = Some(RestoreIntent {
        spot: Spot {
            season: Some(2),
            ..spot.clone()
        },
        episode: Some("e3".into()),
        season_requested: true,
    });
    pump_restore(&mut screen);
    assert!(
        screen.restore_intent.is_none(),
        "a different-season landing retires the latch"
    );

    let mut removed = detail(sid, "show");
    removed.cur_season = 1;
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(removed));
    screen.restore_episode(&spot, Some("gone"), test_store().view());
    let fallback = Focusable::<TestHost>::reconcile(&screen, want, &cx(&measure, None));
    assert_eq!(
        screen.locate(fallback.elem, test_store().view()).and_then(Located::local_key).and_then(episodes::locate),
        Some((0, episodes::Row::Still))
    );
    assert!(
        bare(&_guard, sid, "replacement").restore_intent.is_none(),
        "a replacement page inherits no latch"
    );
    clear();
}

#[test]
fn a_landed_view_state_refresh_puts_the_browsed_season_back_and_never_steers_another_page() {
    let sid = ServerId::UNSET;
    let mut landed = detail(sid, "show");
    landed.cur_season = 1;
    let _guard = install(landed);
    let mut screen = bare(&_guard, sid, "show");
    screen.restore_episode(
        &Spot {
            section: 2,
            season: Some(2),
            ..Default::default()
        },
        Some("e2"),
        test_store().view(),
    );
    let measure = crate::ui::fixture::FixtureMeasure;
    let got = Focusable::<TestHost>::reconcile(
        &screen,
        FocusKey {
            entry: EntryId(7),
            elem: episodes::elem(0, episodes::Row::Still).unwrap(),
        },
        &cx(&measure, None),
    );
    assert_eq!(screen.locate(got.elem, test_store().view()).and_then(Located::local_key).and_then(episodes::locate), Some((1, episodes::Row::Still)));

    crate::metadata::set_current_for_test(test_store().state_mut(), Some(Detail {
        sid,
        rk: "other".into(),
        ..Default::default()
    }));
    let before = screen.hash();
    let unchanged = Focusable::<TestHost>::reconcile(
        &screen,
        FocusKey {
            entry: EntryId(7),
            elem: hero::ELEM_PLAY,
        },
        &cx(&measure, None),
    );
    assert_eq!(
        unchanged.elem,
        hero::ELEM_PLAY,
        "another page's item is never steered"
    );
    assert_eq!(
        screen.hash(),
        before,
        "reconcile is pure and cannot consume the latch"
    );

    screen.pending_season = Some(1);
    step(&mut screen, &ScreenEvent::Unmount, None);
    assert!(screen.restore_intent.is_none());
    assert!(screen.pending_season.is_none());
    clear();
}

#[test]
fn hero_action_row_hit_matches_the_drawn_controls_at_every_set_size() {
    let _guard = nj_base::testlock::serial();
    use crate::ui::hit::{HitMap, PointerKind};
    crate::catalog::reset_servers_for_test();
    let sid = crate::catalog::register_for_test("hero-hit-own", "127.0.0.1", 1, "t", "c1");
    let other = crate::catalog::register_for_test("hero-hit-other", "127.0.0.1", 2, "t", "c2");
    // A Jellyfin server, which keeps favourites: the row carries its heart.
    let origin = crate::catalog::client_for(sid).unwrap().origin();
    crate::jf::seat::register_with(origin, crate::jf::seat::Seat::default());
    let measure = crate::ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let mut sizes = std::collections::BTreeSet::new();
    let mut cases = 0;
    for restart in [false, true] {
        for alt in [false, true] {
            for watched in [false, true] {
                for trailer in [false, true] {
                    crate::metadata::set_current_for_test(test_store().state_mut(), Some(Detail {
                        sid, rk: "hero-hit".into(), kind: "movie".into(), watched,
                        resume_ms: if restart { 30_000 } else { 0 }, dur_ms: 120_000,
                        extras: trailer
                            .then(|| crate::metadata::Extra {
                                rk: "trailer".into(),
                                part: "/library/parts/trailer".into(),
                                subtype: "trailer".into(),
                                extra_type: 1,
                                ..Default::default()
                            })
                            .into_iter()
                            .collect(),
                        ..Default::default()
                    }));
                    // The *Also available* control's gate is the STORE, addressed by the page's own
                    // pair — seeded here the way a landed cross-source resolve seeds it, never by
                    // opening the panel.
                    test_store().run(crate::stores::metadata::MetadataCmd::AltInstall {
                        sid,
                        rk: "hero-hit".into(),
                        copies: if alt {
                            vec![
                                crate::metadata::AltCopy { sid, rk: "hero-hit".into(), ..Default::default() },
                                crate::metadata::AltCopy { sid: other, rk: "hero-copy".into(), ..Default::default() },
                            ]
                        } else {
                            Vec::new()
                        },
                    });
                    let mut screen = bare(&_guard, sid, "hero-hit");
                    let set = screen.hero_set(test_store().view());
                    assert_eq!(
                        (set.restart, set.alt, set.trailer),
                        (restart, alt, false),
                        "the preview path replaced the Trailer disc"
                    );
                    let (controls, n) = hero::hero_ctls(set);
                    // Play, Ghost Mode (player-extras slice), the watch toggle and the heart
                    assert_eq!(n, 4 + usize::from(restart) + usize::from(alt));
                    sizes.insert(n);
                    {
                        for scroll in [0.0, 48.0] {
                            screen.scroll = Spring::at(scroll);
                            let widths = hero::hero_pill_w(&measure, false, restart);
                            let mut stops = Vec::new();
                            let mut drawn = Vec::new();
                            for (i, control) in controls[..n].iter().enumerate() {
                                let key = FocusKey { entry: EntryId(7), elem: control.elem() };
                                let placed = Focusable::<TestHost>::place(&screen, &key.elem, &context, At::Drawn).expect("every drawn control places");
                                // Same primitive geometry used by draw_buttons; its painter scroll
                                // translation must match the screen-space hit placement exactly.
                                let chain = screen.hero_chain(&crate::ui::fixture::FixtureMeasure, test_store().view());
                                let mut painted = hero::hero_btn_rect_at(set, i, hero::row_x0(set, &chain, widths), chain.btn_y, widths);
                                painted.y -= scroll;
                                assert_eq!((placed.rect.x, placed.rect.y, placed.rect.w, placed.rect.h),
                                    (painted.x, painted.y, painted.w, painted.h),
                                    "set={set:?} control={control:?}");
                                assert_eq!(placed.index, Some(i as u32));
                                drawn.push((key, painted));
                                stops.push(Stop { key, rect: placed.rect, rest_rect: placed.rest_rect,
                                    clip: placed.clip, hover: Hover::Focus, activate: Activate::Press });
                            }
                            let mut hit = HitMap::new();
                            hit.fill(stops);
                            hit.swap();
                            for (key, rect) in &drawn {
                                let resolved = hit.resolve(Some(key.entry), PointerKind::Click, rect.cx(), rect.cy(), None);
                                assert_eq!(resolved.hit, Some(*key));
                                assert_eq!(resolved.activate.map(|(key, _)| key), Some(*key));
                            }
                            for pair in drawn.windows(2) {
                                let left = pair[0].1;
                                let right = pair[1].1;
                                assert!(left.x + left.w < right.x, "controls must not overlap");
                                let gutter = (left.x + left.w + right.x) * 0.5;
                                assert!(hit.resolve(Some(pair[0].0.entry), PointerKind::Click, gutter, left.cy(), None).miss,
                                    "the painted gutter must not activate either control");
                            }
                            cases += 1;
                        }
                    }
                }
            }
        }
    }
    // player-extras slice: one more each, Ghost Mode's
    assert_eq!(sizes.into_iter().collect::<Vec<_>>(), vec![4, 5, 6]);
    assert_eq!(cases, 32);
    crate::jf::seat::forget(origin);
    clear();
    crate::catalog::reset_servers_for_test();
}

/// **A pointer click must not be able to reach the hero row — Play included — while full-trailer
/// mode owns the screen.** `hero::focusable`/`valid()` keep Play "valid" so the engine has a
/// legitimate keyboard anchor to stand on, but `draw_buttons` fades the whole row (Play too) to
/// alpha 0 there. Before the fix, `record_stops` still registered Play's rect as a Stop, so a
/// magic-remote click on the old pill position resolved and activated it — starting the FEATURE
/// from a screen showing only a trailer. This drives the real `player::preview` singleton (behind
/// `testlock::serial()`, reset before returning) because `full_trailer()` reads it live.
#[test]
fn full_trailer_mode_registers_no_hero_stops_at_all() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");
    screen.preview_promoted = true;
    crate::player::preview::force_playing_for_test();
    assert!(screen.full_trailer(), "the fixture must land in full-trailer mode for this test to mean anything");
    let measure = crate::ui::fixture::FixtureMeasure;
    let context = cx(&measure, Some(hero::HeroCtl::Play.elem()));
    let mut draw = DrawFrame::new(&context, crate::ui::Painter::root());
    screen.record_stops(&mut draw);
    let stops = draw.into_stops();
    let set = screen.hero_set(test_store().view());
    let (all, n) = hero::hero_ctls(set);
    for ctl in &all[..n] {
        assert!(
            !stops.iter().any(|stop| stop.key.elem == ctl.elem()),
            "{ctl:?} must not register a pointer stop while full_trailer() is up"
        );
    }
    crate::player::preview::reset_for_test();
    clear();
}

/// **The mechanism, not a special case.** `preview_chrome` is the one scalar `draw_hero` already
/// fades the hero's own chrome through, and `draw`'s below-hero loop (season/episodes, Extras,
/// Related, Cast & Crew, About) now hands that SAME value to every section as `below_hero`'s
/// alpha, rather than a second predicate one of them could drift from. Proving `preview_chrome`
/// itself eases to 0 while `full_trailer()` holds and back to 1 on collapse is proving the
/// sections hide and reappear too — the page draws no rendering harness can drive here, but this
/// is the one number every one of them multiplies through.
#[test]
fn preview_chrome_drives_the_below_hero_sections_to_zero_in_full_trailer_mode_and_back() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");
    crate::player::preview::force_playing_for_test();
    screen.preview_promoted = true;
    assert!(screen.full_trailer(), "the fixture must land in full-trailer mode for this test to mean anything");

    let mut effects = Vec::new();
    let mut present = nj_machine::present::Present::new();
    let mut sink = Effects::new(
        &mut effects,
        nj_machine::machine::MachineId::Instance(nj_machine::machine::InstanceId(1)),
        &mut present,
    );
    let hero_focus = Some(Located::Hero(hero::HeroCtl::Play));
    let mut now = 0u32;
    for _ in 0..300 {
        now += 16;
        screen.preview_tick::<TestHost>(now, 0.016, hero_focus, &mut sink, test_store().view());
    }
    assert!(
        screen.preview_chrome < 0.01,
        "preview_chrome={} should have eased to 0 in full-trailer mode — the value every \
         below-hero section now fades through",
        screen.preview_chrome
    );

    // Collapse: full-trailer mode ends, and every section's alpha must climb back to full.
    screen.preview_promoted = false;
    for _ in 0..300 {
        now += 16;
        screen.preview_tick::<TestHost>(now, 0.016, hero_focus, &mut sink, test_store().view());
    }
    assert!(
        screen.preview_chrome > 0.99,
        "preview_chrome={} should have eased back to full once full-trailer mode collapsed",
        screen.preview_chrome
    );

    drop(sink);
    crate::player::preview::reset_for_test();
    clear();
}

/// R3.5: a trailer's picture coming up DISSOLVES the backdrop still into the plane. `preview_art`
/// eases it out over the frames after the first picture, as upstream did; the still is not cut on
/// that first frame, and it is gone once the ease has run.
#[test]
fn the_backdrop_still_dissolves_into_a_trailers_picture() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");
    crate::player::preview::force_playing_for_test();
    let mut effects = Vec::new();
    let mut present = nj_machine::present::Present::new();
    let mut sink = Effects::new(&mut effects, nj_machine::machine::MachineId::Instance(nj_machine::machine::InstanceId(1)), &mut present);
    let hero_focus = Some(Located::Hero(hero::HeroCtl::Play));
    screen.preview_tick::<TestHost>(16, 0.016, hero_focus, &mut sink, test_store().view());
    let first = screen.backdrop_still_alpha();
    assert!(first.is_some_and(|a| a > 0.5 && a < 1.0), "the picture's first frame still shows the still, fading: {first:?}");
    for frame in 2..120 {
        screen.preview_tick::<TestHost>(frame * 16, 0.016, hero_focus, &mut sink, test_store().view());
    }
    assert_eq!(screen.backdrop_still_alpha(), None, "the still has dissolved into the picture");
    drop(sink);
    crate::player::preview::reset_for_test();
    clear();
}

/// **Background autoplay must not fade the rows between the synopsis and Play.** `draw_hero`
/// used to gate the identity/meta line, the ratings row, the facts row and the people column on
/// `chrome * preview_prose` — and `preview_prose` tracks `player::preview::View::prose`, which
/// drops to 0 the instant ANY picture is up, background autoplay included. `preview_chrome` is
/// the value those rows are drawn through now (same as the buttons and the below-hero sections),
/// and it only leaves 1.0 in FULL-trailer mode (`preview_promoted && picture`), not for a picture
/// merely dwelling in the background. This pins that split: `preview_chrome` stays full while a
/// background trailer plays even though the OLD gating value (`preview_prose`) has already
/// dropped to zero underneath it, and only sinking into full-trailer mode (promoted) still takes
/// it to zero.
#[test]
fn background_autoplay_recedes_identity_and_ratings_but_holds_the_facts_row_and_people() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");
    crate::player::preview::force_playing_for_test();
    assert!(
        !screen.full_trailer(),
        "not promoted yet — this must be the background-autoplay case, not full-trailer"
    );

    let mut effects = Vec::new();
    let mut present = nj_machine::present::Present::new();
    let mut sink = Effects::new(
        &mut effects,
        nj_machine::machine::MachineId::Instance(nj_machine::machine::InstanceId(1)),
        &mut present,
    );
    let hero_focus = Some(Located::Hero(hero::HeroCtl::Play));
    let mut now = 0u32;
    for _ in 0..300 {
        now += 16;
        screen.preview_tick::<TestHost>(now, 0.016, hero_focus, &mut sink, test_store().view());
    }
    assert!(
        screen.preview_prose < 0.01,
        "preview_prose={} must drop once a picture is up: draw_hero gates the identity/meta line \
         and the rating marks on it, and the owner wants those two out of the way while the \
         trailer answers the same question they do",
        screen.preview_prose
    );
    assert!(
        screen.preview_chrome > 0.99,
        "preview_chrome={} must stay full during background autoplay: draw_hero gates the facts \
         row (date · runtime · Direct Play) and the people column on it, and those must not \
         vanish and come back under a playing preview",
        screen.preview_chrome
    );

    // Promote to full-trailer mode: NOW everything hides, `preview_chrome` included.
    screen.preview_promoted = true;
    assert!(screen.full_trailer());
    for _ in 0..300 {
        now += 16;
        screen.preview_tick::<TestHost>(now, 0.016, hero_focus, &mut sink, test_store().view());
    }
    assert!(
        screen.preview_chrome < 0.01,
        "preview_chrome={} should still ease to 0 once full-trailer mode takes over — that part \
         is unchanged",
        screen.preview_chrome
    );

    drop(sink);
    crate::player::preview::reset_for_test();
    clear();
}

/// **Regression, 2026-09-18: `preview_tick`'s per-frame path must not read the session file every
/// frame.** `preview::blocked` (called unconditionally from `preview_tick`, hero-focused or not)
/// calls `preview::enabled()`, which calls `session::peek()` — and `peek` used to take
/// `session::IO` on every call, which on the television guards a `recv(2)` round trip to the
/// storage helper, measured at ~27 ms/frame: the whole gap between 60 fps and the 26 fps the
/// detail page actually drew. The fix is `session::peek()`'s own live read cache (`session::CACHE`,
/// next to `IO`): a durable write installs its outcome, so every later `peek()` is an uncontended
/// `Mutex` lock and an `Arc` clone, never a re-read. This drives 30 real frames with the hero
/// focused (dwelling toward a preview, same as
/// `preview_chrome_drives_the_below_hero_sections_to_zero_in_full_trailer_mode_and_back`'s setup)
/// and asserts the underlying session read never happens after the fixture's own `save` primed the
/// cache — not even once, let alone once per frame. Watched RED against the original bug: reverting
/// `session::peek()` to its pre-cache, always-reads-`IO` form fails this with `reads=1` (left) vs
/// the expected `reads=0` (right).
#[test]
fn preview_tick_does_not_read_the_session_file_every_frame() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");

    // A readable session, so `preview::enabled()`'s `peek()` call has real Ready bytes behind it,
    // rather than the trivially-cheap Missing/default path.
    let _session = crate::catalog::session::TempSession::new("detail-preview-fps");
    crate::catalog::session::save(&crate::catalog::session::Session {
        client_id: "cid-detail-preview-fps".into(),
        trailer_autoplay: true,
        ..Default::default()
    });

    let mut effects = Vec::new();
    let mut present = nj_machine::present::Present::new();
    let mut sink = Effects::new(
        &mut effects,
        nj_machine::machine::MachineId::Instance(nj_machine::machine::InstanceId(1)),
        &mut present,
    );
    let hero_focus = Some(Located::Hero(hero::HeroCtl::Play));

    crate::catalog::session::reset_reads_for_test();
    let mut now = 0u32;
    for _ in 0..30 {
        now += 16;
        screen.preview_tick::<TestHost>(now, 0.016, hero_focus, &mut sink, test_store().view());
    }
    let reads = crate::catalog::session::reads_for_test();
    assert_eq!(
        reads, 0,
        "preview_tick must not re-read the session file every frame -- {reads} session reads over \
         30 frames of hero focus reproduces the 60->26 fps regression (2026-09-18); the write-through \
         cache installs on `save` above, so even the very first frame's peek() must be a hit"
    );

    drop(sink);
    crate::player::preview::reset_for_test();
    clear();
}

#[test]
fn an_episode_page_leads_with_the_episodes_own_still() {
    let sid = ServerId::UNSET;
    let _guard = install(Detail {
        sid,
        rk: "episode".into(),
        kind: "episode".into(),
        thumb: "episode-still".into(),
        art: "show-art".into(),
        ..Default::default()
    });
    let screen = bare(&_guard, sid, "episode");
    assert_eq!(screen.art_identity(screen.detail(test_store().view())).2, "episode-still");
    clear();
}

#[test]
fn a_shows_hero_still_outranks_every_other_art() {
    let sid = ServerId::UNSET;
    let mut d = detail(sid, "show");
    d.art = "show-art".into();
    d.seasons[0].viewed_leaf_count = 1;
    d.on_deck = Some(crate::metadata::Episode {
        thumb: "next-still".into(),
        resume_ms: 1,
        ..Default::default()
    });
    let _guard = install(d);
    let screen = bare(&_guard, sid, "show");
    assert_eq!(screen.art_identity(screen.detail(test_store().view())).2, "next-still");
    clear();
}

#[test]
fn a_long_overview_pushes_the_first_section_below_its_show_more_pill() {
    let sid = ServerId::UNSET;
    let mut d = detail(sid, "show");
    d.summary = "A long synopsis whose wrapped lines make the hero taller. ".repeat(20);
    d.crew.push(crate::metadata::Cast {
        tag: "Writer".into(),
        role: "Writer".into(),
        thumb: String::new(),
        id: 1,
        tag_key: String::new(),
    });
    let _guard = install(d);
    let screen = bare(&_guard, sid, "show");
    let detail = screen.detail(test_store().view()).unwrap();
    let chain = screen.hero_chain(&crate::ui::fixture::FixtureMeasure, test_store().view());
    // The flow waits for the taller of the poster and the column: here the long overview's Show
    // more pill, plus the split's 40.
    assert_eq!(screen.section_top(5, detail, &crate::ui::fixture::FixtureMeasure), chain.content_top);
    assert!(chain.content_top > chain.more_y + crate::ui::detail_layout::SPLIT_BOTTOM);
    assert_eq!(screen.content_top(&crate::ui::fixture::FixtureMeasure, test_store().view()), screen.section_top(5, detail, &crate::ui::fixture::FixtureMeasure));
    clear();
}

/// **A landing must not move ground being read**, restated for the trailer preview: the
/// identity/meta line, the review scores and the playback note fade to zero alpha while a
/// trailer plays in the background (`preview_prose`/`preview_synopsis`/`preview_chrome`,
/// `screens::detail::mod::draw_hero`'s `chrome`/`prose` painters), and back on collapse. Nothing
/// about the hero's own Y chain may follow that fade: `compute_hero_chain` takes only the item's
/// content (the synopsis text, whether it has ratings) and must return byte-identical geometry
/// whichever way the same item's preview alphas sit.
#[test]
fn the_hero_chain_is_identical_whether_or_not_the_trailer_preview_has_faded_its_prose() {
    let sid = ServerId::UNSET;
    let d = detail(sid, "show");
    let _guard = install(d);
    let mut screen = bare(&_guard, sid, "show");

    let rest = screen.compute_hero_chain(screen.detail(test_store().view()), &crate::ui::fixture::FixtureMeasure);

    screen.preview_prose = 0.0;
    screen.preview_synopsis = 0.0;
    screen.preview_chrome = 0.0;
    screen.preview_base_scrim = 0.0;
    let faded = screen.compute_hero_chain(screen.detail(test_store().view()), &crate::ui::fixture::FixtureMeasure);

    assert_eq!(rest, faded, "no block of the column moves when the preview fades it");
    clear();
}

#[test]
fn only_holdable_media_and_season_cards_request_the_item_menu() {
    let sid = ServerId::UNSET;
    let mut d = detail(sid, "show");
    d.related = vec![Default::default()];
    d.cast.push(crate::metadata::Cast {
        tag: "Actor".into(),
        role: "Role".into(),
        thumb: String::new(),
        id: 1,
        tag_key: String::new(),
    });
    let _guard = install(d);
    let event = ScreenEvent::PressHold(nj_machine::machine::PressId(9));
    for (elem, expected) in [
        (season::elem(0).unwrap(), true),
        (episodes::elem(0, episodes::Row::Still).unwrap(), true),
        (episodes::elem(0, episodes::Row::Text).unwrap(), false),
        (related::elem(0).unwrap(), true),
        (cast::elem(0).unwrap(), false),
    ] {
        let mut screen = bare(&_guard, sid, "show");
        let (handled, effects) = step(&mut screen, &event, Some(elem));
        assert_eq!(handled == Handled::Yes, expected, "elem={elem}");
        assert_eq!(
            effects
                .iter()
                .any(|effect| matches!(effect.fx, Fx::App(AppFx::Content(ContentReq::ItemMenu)))),
            expected,
            "elem={elem}"
        );
    }
    clear();
}

#[test]
fn episode_text_ok_activates_on_down_without_arming_a_holdable_press() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");
    let elem = episodes::elem(1, episodes::Row::Text).unwrap();
    let event = ScreenEvent::Input(InputEvent {
        at: Default::default(),
        source: nj_machine::machine::Source::Script,
        kind: InputKind::Key {
            key: Key::Ok,
            sym: 0,
            wcode: 0,
            edge: Edge::Down,
            at_edge: false,
        },
    });
    let (handled, effects) = step(&mut screen, &event, Some(elem));
    assert_eq!(handled, Handled::Yes);
    assert!(effects.iter().any(|effect| matches!(
        &effect.fx,
        Fx::App(AppFx::Content(ContentReq::Push(ContentArg::Detail { rk, .. }))) if rk == "e2"
    )));
    clear();
}

/// Both BACK and DOWN collapse full-trailer mode through the SAME shared helper
/// (`collapse_full_trailer`), and neither one does anything unusual when it was already off — the
/// regression this guards is the naive first draft, which duplicated the same four-line body
/// under two different key guards instead of sharing one.
#[test]
fn back_and_down_both_collapse_full_trailer_mode_and_are_a_no_op_otherwise() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    fn key_event(key: Key) -> ScreenEvent<TestHost> {
        ScreenEvent::Input(InputEvent {
            at: Default::default(),
            source: nj_machine::machine::Source::Script,
            kind: InputKind::Key { key, sym: 0, wcode: 0, edge: Edge::Down, at_edge: false },
        })
    }
    for key in [Key::Back, Key::Down] {
        let mut screen = bare(&_guard, sid, "show");
        screen.preview_promoted = true;
        let (handled, _) = step(&mut screen, &key_event(key), None);
        assert_eq!(handled, Handled::Yes, "{key:?} must collapse full-trailer mode");
        assert!(!screen.preview_promoted, "{key:?} left preview_promoted set");
    }
    // DOWN with full-trailer mode already off falls through to ordinary navigation instead of
    // being swallowed — `collapse_full_trailer` returning `false` must not itself count as handled.
    let mut screen = bare(&_guard, sid, "show");
    screen.preview_promoted = false;
    let (handled, _) = step(&mut screen, &key_event(Key::Down), Some(hero::HeroCtl::Play.elem()));
    assert_ne!(
        handled,
        Handled::Yes,
        "DOWN with nothing promoted must not be swallowed by the collapse arm"
    );
    clear();
}

/// **The input arm's own claim: full-trailer mode answers a key it owns on EVERY edge, before any
/// other arm, but a `Reveal`-mapped key only ACTS on the DOWN edge.** UP is the probe:
/// `trailer::trailer_key` maps it to `Reveal`, which has no effect this test can mistake for
/// ordinary UP navigation, so a `revealed()` flip after the DOWN edge (and none after the UP edge)
/// can only have come from this arm running — and running before whatever ordinary UP handling
/// exists further down. (LEFT/RIGHT now map to `Scrub`, which — unlike `Reveal` — DOES act on
/// every edge; that contract is graded separately, by the scrub-specific tests below.)
#[test]
fn full_trailer_mode_swallows_every_edge_of_an_owned_key_but_acts_only_on_the_down_edge() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");
    screen.preview_promoted = true;
    crate::player::preview::force_playing_for_test();
    assert!(screen.full_trailer(), "the fixture must actually be in full-trailer mode");

    fn key_event(key: Key, edge: Edge) -> ScreenEvent<TestHost> {
        ScreenEvent::Input(InputEvent {
            at: Default::default(),
            source: nj_machine::machine::Source::Script,
            kind: InputKind::Key { key, sym: 0, wcode: 0, edge, at_edge: false },
        })
    }
    let play = Some(hero::HeroCtl::Play.elem());

    let (handled, _) = step(&mut screen, &key_event(Key::Up, Edge::Up), play);
    assert_eq!(handled, Handled::Yes, "the up edge of an owned key must still be swallowed");
    assert!(!screen.trailer_ctl.revealed(), "the up edge must not act");

    let (handled, _) = step(&mut screen, &key_event(Key::Up, Edge::Down), play);
    assert_eq!(handled, Handled::Yes, "the down edge must be swallowed too");
    assert!(
        screen.trailer_ctl.revealed(),
        "the down edge must act (Reveal) — proof this ran before ordinary UP handling"
    );

    crate::player::preview::reset_for_test();
    clear();
}

/// Drive one full-trailer key's EFFECT (`trailer_act`) directly. `full_trailer()`'s own guard
/// (swallowing every edge, acting only on Down) is covered end to end at the input-arm level by
/// `full_trailer_mode_swallows_every_edge_of_an_owned_key_but_acts_only_on_the_down_edge` above,
/// via the `player::preview::force_playing_for_test()`/`set_phase_for_test` seam; what is graded
/// here is only this page's own per-key EFFECT, which does not need the live singleton at all. The
/// key ladder that chooses the action is pure and graded in `screens::detail::trailer`.
fn trailer_act(
    screen: &mut DetailScreen,
    act: trailer::TrailerKey,
) -> Vec<nj_machine::machine::Stamped<TestHost>> {
    trailer_act_edge(screen, act, Edge::Down, 0)
}

/// The edge-aware twin, for `Scrub`'s own tests below — every other variant here only ever acts
/// on `Down`, which is what the plain [`trailer_act`] above always passes.
fn trailer_act_edge(
    screen: &mut DetailScreen,
    act: trailer::TrailerKey,
    edge: Edge,
    now: u32,
) -> Vec<nj_machine::machine::Stamped<TestHost>> {
    let mut effects = Vec::new();
    let mut present = nj_machine::present::Present::new();
    let mut sink = Effects::new(
        &mut effects,
        nj_machine::machine::MachineId::Instance(nj_machine::machine::InstanceId(1)),
        &mut present,
    );
    screen.trailer_act::<TestHost>(act, edge, now, &mut sink);
    drop(sink);
    effects
}

fn transport_reqs(
    effects: &[nj_machine::machine::Stamped<TestHost>],
) -> Vec<Option<bool>> {
    effects
        .iter()
        .filter_map(|effect| match &effect.fx {
            Fx::App(AppFx::Content(ContentReq::PreviewTransport(play))) => Some(*play),
            _ => None,
        })
        .collect()
}

fn seek_reqs(effects: &[nj_machine::machine::Stamped<TestHost>]) -> Vec<i64> {
    effects
        .iter()
        .filter_map(|effect| match &effect.fx {
            Fx::App(AppFx::Content(ContentReq::PreviewSeek(target_ns))) => Some(*target_ns),
            _ => None,
        })
        .collect()
}

/// **Full-trailer mode's transport keys.** OK/PLAYPAUSE ask for the toggle, the remote's dedicated
/// PLAY and PAUSE ask for their own direction, and every one of the three leaves the controls on
/// screen. (LEFT/RIGHT's own `Scrub` request — `ContentReq::PreviewSeek` — is graded separately,
/// by `a_held_left_right_scrub_commits_a_preview_seek_on_key_up` below: unlike these three, it
/// only fires once the gesture ends, and only on some edges.)
#[test]
fn ok_toggles_the_trailers_pause_and_play_pause_pick_a_direction() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    for (act, want) in [
        (trailer::TrailerKey::Toggle, None),
        (trailer::TrailerKey::Play, Some(true)),
        (trailer::TrailerKey::Pause, Some(false)),
    ] {
        let mut screen = bare(&_guard, sid, "show");
        screen.preview_promoted = true;
        let effects = trailer_act(&mut screen, act);
        assert_eq!(transport_reqs(&effects), vec![want], "act={act:?}");
        assert!(
            screen.trailer_ctl.revealed(),
            "act={act:?} must leave the controls on screen"
        );
        assert!(screen.preview_promoted, "act={act:?} must not leave the mode");
    }
    clear();
}

/// `trailer_act`'s `Scrub` arm reads `player::duration_ns()`/`playpos_ns()` on `Down`
/// (`Transport::scrub_fresh`'s own doc: passed in rather than read inside `trailer.rs`, but
/// `trailer_act` is exactly the one caller that does the reading). Those are the crate-wide
/// `SHARED` atomics — held together with the `testlock::serial()` guard `install` already hands
/// back (construct the fixture AFTER it, never beside a second `serial()`: that lock is a plain
/// mutex and taking it twice on one thread hangs the suite rather than failing it), same as
/// `screens::player::mod`'s own scrub `Fixture`. `duration_ns` must be positive or
/// `scrub_fresh` is a deliberate no-op (nothing to scrub within).
struct DurationFixture(i64, i64);
impl DurationFixture {
    const DUR: i64 = 100_000_000_000;
    fn new() -> Self {
        use std::sync::atomic::Ordering::Relaxed;
        let was = DurationFixture(
            crate::player::SHARED.duration_ns.load(Relaxed),
            crate::player::SHARED.playpos_ns.load(Relaxed),
        );
        crate::player::SHARED.duration_ns.store(Self::DUR, Relaxed);
        crate::player::SHARED.playpos_ns.store(0, Relaxed);
        was
    }
}
impl Drop for DurationFixture {
    fn drop(&mut self) {
        use std::sync::atomic::Ordering::Relaxed;
        crate::player::SHARED.duration_ns.store(self.0, Relaxed);
        crate::player::SHARED.playpos_ns.store(self.1, Relaxed);
    }
}

/// **`TrailerKey::Scrub` is dispatched on every edge, not just `Down`** — `Down` hops the fixed
/// step, `Up` (with no repeat in between, i.e. a tap) arms the debounce rather than committing at
/// once, and it fires a `ContentReq::PreviewSeek` — never `PreviewTransport` — once the debounce's
/// own tick (driven by `preview_tick`, not exercised by this direct `trailer_act` harness) elapses.
/// This proves the wiring from the key ladder into `Transport::scrub_fresh`/`scrub_release`; the
/// gesture math itself (accumulation, the hold ramp, the lost-keyup net) is graded in
/// `screens::detail::trailer`'s own tests.
#[test]
fn left_right_scrub_hops_on_down_and_asks_for_no_transport_request() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let _dur = DurationFixture::new();
    let mut screen = bare(&_guard, sid, "show");
    screen.preview_promoted = true;

    let effects = trailer_act_edge(&mut screen, trailer::TrailerKey::Scrub(true), Edge::Down, 0);

    assert!(transport_reqs(&effects).is_empty(), "a scrub press is not a pause/resume");
    assert!(seek_reqs(&effects).is_empty(), "a fresh press previews — it does not commit yet");
    assert!(screen.trailer_ctl.scrubbing(), "the gesture is now tracked on the transport");
    assert!(screen.trailer_ctl.revealed(), "any key the mode keeps re-arms the linger");
    assert!(screen.preview_promoted, "a scrub must not leave the mode");
    clear();
}

/// A HELD scrub commits at once on its key-up, through `ContentReq::PreviewSeek` — never
/// `route::request_seek`'s own `PlayerReq::SeekTo`/`CommitSeek`, which is the whole point of
/// routing a preview's seek through `player::preview::seek` instead (see `ContentReq::PreviewSeek`
/// and `player/preview.rs`'s own module doc for the watch-state promise this keeps).
#[test]
fn a_held_left_right_scrub_commits_a_preview_seek_on_key_up() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let _dur = DurationFixture::new();
    let mut screen = bare(&_guard, sid, "show");
    screen.preview_promoted = true;

    trailer_act_edge(&mut screen, trailer::TrailerKey::Scrub(true), Edge::Down, 0);
    trailer_act_edge(&mut screen, trailer::TrailerKey::Scrub(true), Edge::Repeat, 0);
    let target = screen.trailer_ctl.preview_ns_for_test();
    let effects = trailer_act_edge(&mut screen, trailer::TrailerKey::Scrub(true), Edge::Up, 0);

    assert_eq!(seek_reqs(&effects), vec![target], "the hold's own preview position, verbatim");
    assert!(transport_reqs(&effects).is_empty(), "a seek is not a pause/resume");
    assert!(!screen.trailer_ctl.scrubbing(), "committing ends the gesture");
    clear();
}

/// A direction key the mode keeps only REVEALS: it asks for no transport at all, which is the
/// whole of the "no seek on a preview session" rule at this layer.
#[test]
fn a_revealing_key_asks_for_no_transport() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");
    screen.preview_promoted = true;
    let effects = trailer_act(&mut screen, trailer::TrailerKey::Reveal);
    assert!(transport_reqs(&effects).is_empty());
    assert!(screen.trailer_ctl.revealed());
    clear();
}

/// The mode's own collapse key goes through `collapse_full_trailer` — the one collapse body BACK
/// and DOWN already share — and takes the transport down with it. Nothing is resumed here because
/// nothing is paused: `preview::paused()` is false with no live session, which is exactly the
/// state a host test is in.
#[test]
fn the_collapse_key_leaves_the_mode_and_dismisses_the_transport() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");
    screen.preview_promoted = true;
    screen.trailer_ctl.reveal();
    let effects = trailer_act(&mut screen, trailer::TrailerKey::Collapse);
    assert!(!screen.preview_promoted, "the mode must be over");
    assert!(!screen.trailer_ctl.revealed(), "the controls go with it");
    assert!(transport_reqs(&effects).is_empty(), "nothing was paused to resume");
    clear();
}

/// The collapse's OTHER branch: `preview::paused()` true means the transport was left paused when
/// the mode closed, so `collapse_full_trailer` asks for a resume on the way out. The empty case
/// above (nothing paused, nothing to resume) is the only one the pure `trailer_act` path can reach
/// on its own; `preview::paused()` reads the live singleton and `player::TX`, so this one drives
/// both — the same `force_playing_for_test`/`reset_for_test` seam as the input-arm test above, plus
/// `TX.commit_paused`/`TX.reset`, the same production seam `player::mod`'s own tests use.
#[test]
fn the_collapse_key_resumes_the_transport_when_it_was_left_paused() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");
    screen.preview_promoted = true;
    screen.trailer_ctl.reveal();
    crate::player::preview::force_playing_for_test();
    crate::player::TX.commit_paused(true);
    assert!(crate::player::preview::paused(), "the fixture must actually be paused");

    let effects = trailer_act(&mut screen, trailer::TrailerKey::Collapse);

    assert!(!screen.preview_promoted, "the mode must be over");
    assert!(!screen.trailer_ctl.revealed(), "the controls go with it");
    assert_eq!(
        transport_reqs(&effects),
        vec![Some(true)],
        "leaving the mode while paused must ask to resume"
    );

    crate::player::TX.reset();
    crate::player::preview::reset_for_test();
    clear();
}

/// BACK's second stage, `collapse_background_preview`: with no live trailer picture up (the
/// default host-test state — driving the live `player::preview` singleton is deliberately avoided
/// here, same as `preview_completed_naturally`'s extraction reasons above), BACK must not be
/// swallowed by the new arm and must still reach ordinary `ContentReq::Back` navigation exactly as
/// before this stage existed.
#[test]
fn back_falls_through_to_navigation_when_no_background_preview_is_up() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");
    let event = ScreenEvent::Input(InputEvent {
        at: Default::default(),
        source: nj_machine::machine::Source::Script,
        kind: InputKind::Key { key: Key::Back, sym: 0, wcode: 0, edge: Edge::Down, at_edge: false },
    });
    let (handled, effects) = step(&mut screen, &event, None);
    assert_eq!(handled, Handled::Yes);
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect.fx, Fx::App(AppFx::Content(ContentReq::Back)))),
        "BACK with no background preview up must still leave the page"
    );
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect.fx, Fx::App(AppFx::Content(ContentReq::PreviewStop)))),
        "there is no preview to stop"
    );
    clear();
}

/// `preview_completed_naturally` is the pure core of §8.2's play-once suppression, extracted
/// specifically so it is testable without driving the live, process-wide `player::preview`
/// singleton (which needs `plex::session::peek()` file I/O to even start a Load — exactly the
/// fragility the original plan's §5 rejected a live-Machine integration test over). This table
/// pins the outside-voice-found ordering bug: the check must fire when full-trailer mode was
/// active (`promoted=true`) even though `hero_active` is irrelevant there, AND when the viewer is
/// simply sitting still (`hero_active=true`, `promoted=false`) — and must NOT fire on abandonment
/// (`hero_active=false`, `promoted=false`) or when there was no picture to lose.
#[test]
fn preview_completed_naturally_covers_both_full_trailer_and_sitting_still() {
    // (had_picture, has_picture, promoted, hero_active) -> expected
    let cases = [
        (true, false, true, false, true, "full-trailer-mode completion — the ordering bug's case"),
        (true, false, false, true, true, "sitting still, unpromoted completion"),
        (true, false, false, false, false, "abandonment (scrolled off / hero lost) must not count"),
        (true, true, false, true, false, "still playing — no transition yet"),
        (false, false, false, true, false, "nothing was playing to begin with"),
        (true, false, true, true, true, "full-trailer AND still hero-active — either reason suffices"),
    ];
    for (had, has, promoted, hero_active, expected, why) in cases {
        assert_eq!(
            super::preview_completed_naturally(had, has, promoted, hero_active),
            expected,
            "{why}"
        );
    }
}

#[test]
fn preview_already_played_is_a_plain_key_match() {
    assert!(!super::preview_already_played(None, "rk1"));
    assert!(!super::preview_already_played(Some("rk2"), "rk1"));
    assert!(super::preview_already_played(Some("rk1"), "rk1"));
}

/// The preview logo's own scroll fade: untouched at `t=0` (a normal hero has no preview to pin
/// into a corner, and the caller's own `hero_alpha` already governs it), full at the top even
/// while shrunk (`t=1`, `scroll_pos=0`), eased down as `scroll_pos` climbs toward `hero_extent`
/// (where the below-hero flow starts), pinned at 0 once past it, and — because it is a pure
/// function of the CURRENT `scroll_pos` with no memory — back to full the moment scroll returns
/// to 0, exactly the "come back when scrolled back up" the owner asked for.
#[test]
fn preview_logo_scroll_alpha_only_fades_the_shrunk_logo_past_the_hero() {
    let extent = 800.0_f32;

    // t=0: a normal hero position is untouched by this factor at any scroll.
    for scroll in [0.0, 400.0, 800.0, 2000.0] {
        assert_eq!(
            super::preview_logo_scroll_alpha(scroll, extent, 0.0),
            1.0,
            "t=0 (no preview) must not be touched by this fade at scroll={scroll}"
        );
    }

    // t=1: full at the very top, and monotonically non-increasing as scroll rises.
    assert_eq!(super::preview_logo_scroll_alpha(0.0, extent, 1.0), 1.0);
    let mut prev = 1.0;
    let mut s = 0.0;
    while s <= extent * 1.5 {
        let a = super::preview_logo_scroll_alpha(s, extent, 1.0);
        assert!((0.0..=1.0).contains(&a), "scroll={s}: alpha {a} outside 0..=1");
        assert!(a <= prev + 1e-6, "scroll={s}: alpha rose from {prev} to {a}");
        prev = a;
        s += extent / 16.0;
    }
    assert_eq!(
        super::preview_logo_scroll_alpha(extent, extent, 1.0),
        0.0,
        "fully hidden once scrolled exactly to the below-hero flow's own start"
    );
    assert_eq!(
        super::preview_logo_scroll_alpha(extent * 2.0, extent, 1.0),
        0.0,
        "clamped, not negative, once scrolled well past it"
    );

    // Scrolling back up restores it — a pure function of the current position, no hysteresis.
    assert_eq!(
        super::preview_logo_scroll_alpha(extent, extent, 1.0),
        0.0
    );
    assert_eq!(
        super::preview_logo_scroll_alpha(0.0, extent, 1.0),
        1.0,
        "back to full the instant scroll returns to the top"
    );

    // Partway through `t` (the spring mid-travel) blends the two: half-shrunk halves the fade.
    assert_eq!(
        super::preview_logo_scroll_alpha(extent, extent, 0.5),
        0.5,
        "at t=0.5 the fully-past-hero case should only be half faded"
    );
}

/// Closes the outside-voice-found gap: `preview_played_for`/`preview_started_for` must reset on
/// leave, matching the existing `preview_dwell`/`preview_promoted` convention at the same call
/// site, or §8.2's own "resets whenever you leave and re-enter" decision silently does not hold.
#[test]
fn leaving_the_page_resets_play_once_state_alongside_the_existing_preview_fields() {
    let _guard = install(detail(ServerId::UNSET, "show"));
    let mut screen = bare(&_guard, ServerId::UNSET, "show");
    screen.preview_dwell = 1.5;
    screen.preview_promoted = true;
    screen.preview_played_for = Some("some-rk".into());
    screen.preview_started_for = Some("some-rk".into());
    step(&mut screen, &ScreenEvent::Unmount, None);
    assert_eq!(screen.preview_dwell, 0.0);
    assert!(!screen.preview_promoted);
    assert_eq!(screen.preview_played_for, None);
    assert_eq!(screen.preview_started_for, None);
    clear();
}

#[test]
fn a_watch_disc_press_emits_an_addressed_viewstate_effect_without_global_apply() {
    let _guard = nj_base::testlock::serial();
    crate::catalog::reset_servers_for_test();
    let sid = crate::catalog::register_for_test("detail-watch", "127.0.0.1", 1, "t", "c");
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(Detail {
        sid,
        rk: "movie".into(),
        kind: "movie".into(),
        watched: false,
        ..Default::default()
    }));
    let mut screen = bare(&_guard, sid, "movie");
    let (_, effects) = step(
        &mut screen,
        &ScreenEvent::PressCommit(nj_machine::machine::PressId(1)),
        Some(hero::ELEM_MARK_WATCHED),
    );
    let addressed: Vec<_> = effects.iter().filter_map(|effect| match &effect.fx {
        Fx::App(AppFx::Store(StoreId::ViewState,
            crate::stores::StoreCmd::ViewState(ViewStateCmd::Request {
                sid, rk, write, detail, guid,
            }))) => Some((*sid, rk.as_str(), *write, detail.as_ref(), guid.as_str())),
        _ => None,
    }).collect();
    assert_eq!(addressed, [(sid, "movie", crate::viewstate::Write::Watched,
        Some(&crate::stores::viewstate::DetailRefresh {
            sid, rk: "movie".into(), keep: None,
        }), "")],
        "Detail must address the typed ViewState command to its owning Bridge");
    assert!(!test_store().view().current().unwrap().watched,
        "the screen must not call the process-global compatibility facade itself");
    clear();
    crate::catalog::reset_servers_for_test();
}

/// The heart is the favourite toggle (5 Actions row): its face follows the item, a press asks
/// the item's own server through the view-state queue, and the store's optimistic flip turns the
/// face at once.
#[test]
fn the_favorite_heart_asks_the_items_server_and_flips_with_the_item() {
    let _guard = nj_base::testlock::serial();
    crate::catalog::reset_servers_for_test();
    let sid = crate::catalog::register_for_test("detail-favorite", "127.0.0.1", 1, "t", "c");
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(Detail {
        sid,
        rk: "movie".into(),
        kind: "movie".into(),
        ..Default::default()
    }));
    let mut screen = bare(&_guard, sid, "movie");
    assert_eq!(screen.hero_set(test_store().view()).favorite, None,
        "a server that keeps no favourites (Plex) offers no heart");
    let origin = crate::catalog::client_for(sid).unwrap().origin();
    crate::jf::seat::register_with(origin, crate::jf::seat::Seat::default());
    assert_eq!(screen.hero_set(test_store().view()).favorite, Some(false));
    let (_, effects) = step(
        &mut screen,
        &ScreenEvent::PressCommit(nj_machine::machine::PressId(1)),
        Some(hero::ELEM_FAVORITE),
    );
    let writes: Vec<_> = effects.iter().filter_map(|effect| match &effect.fx {
        Fx::App(AppFx::Store(StoreId::ViewState,
            crate::stores::StoreCmd::ViewState(ViewStateCmd::Request { sid, rk, write, detail, .. }))) =>
            Some((*sid, rk.as_str(), *write, detail.clone())),
        _ => None,
    }).collect();
    // R3.2: the landing re-reads this page, so a refused write puts the server's answer back.
    assert_eq!(writes, [(sid, "movie", crate::viewstate::Write::Favorite(true),
        Some(crate::stores::viewstate::DetailRefresh { sid, rk: "movie".into(), keep: None }))]);
    assert!(test_store().run(crate::stores::metadata::MetadataCmd::SetFavoriteLocal { sid, rk: "movie".into(), on: true }));
    assert!(!test_store().run(crate::stores::metadata::MetadataCmd::SetFavoriteLocal { sid, rk: "movie".into(), on: true }),
        "a flip to what the item already says changes nothing");
    assert_eq!(screen.hero_set(test_store().view()).favorite, Some(true));
    let (_, effects) = step(
        &mut screen,
        &ScreenEvent::PressCommit(nj_machine::machine::PressId(2)),
        Some(hero::ELEM_UNFAVORITE),
    );
    assert!(effects.iter().any(|effect| matches!(&effect.fx, Fx::App(AppFx::Store(StoreId::ViewState,
        crate::stores::StoreCmd::ViewState(ViewStateCmd::Request { write: crate::viewstate::Write::Favorite(false), .. }))))));
    crate::jf::seat::forget(origin);
    clear();
    crate::catalog::reset_servers_for_test();
}

#[test]
fn season_focus_debounces_the_load_without_storing_a_focus_cursor() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");
    let to = FocusKey {
        entry: EntryId(7),
        elem: season::elem(1).unwrap(),
    };
    step(
        &mut screen,
        &ScreenEvent::FocusMoved {
            from: Some(FocusKey {
                entry: EntryId(7),
                elem: season::elem(0).unwrap(),
            }),
            to,
            by: By::Dir,
        },
        Some(to.elem),
    );
    assert_eq!(screen.pending_season, Some(1));
    assert_eq!(screen.season_settle, 0.0);
    let first_hash = screen.hash();
    step(
        &mut screen,
        &ScreenEvent::Tick(nj_machine::machine::Tick {
            ms: 100,
            dt_us: 100_000,
        }),
        Some(to.elem),
    );
    assert_eq!(screen.pending_season, Some(1));
    assert!(screen.season_settle > 0.0);
    assert_ne!(
        screen.hash(),
        first_hash,
        "the future load deadline is logical state"
    );
    clear();
}

/// **The frozen-animator regression class, closed for the season-settle countdown (phase 12 D4).**
/// `season_settle` used to be a raw `+= dt` accumulator; it is now driven by `motion::Ramp`, which
/// reports `Motion` from inside its own `advance`. This drives the exact same FocusMoved → Tick
/// sequence as the debounce test above but keeps its own `Present` alive across both steps to
/// check the report directly, rather than only the resulting value.
#[test]
fn a_pending_season_settle_reports_motion_from_inside_advance() {
    let sid = ServerId::UNSET;
    let _guard = install(detail(sid, "show"));
    let mut screen = bare(&_guard, sid, "show");
    let to = FocusKey {
        entry: EntryId(7),
        elem: season::elem(1).unwrap(),
    };
    step(
        &mut screen,
        &ScreenEvent::FocusMoved {
            from: Some(FocusKey {
                entry: EntryId(7),
                elem: season::elem(0).unwrap(),
            }),
            to,
            by: By::Dir,
        },
        Some(to.elem),
    );
    assert_eq!(screen.pending_season, Some(1));
    let measure = crate::ui::fixture::FixtureMeasure;
    let context = cx(&measure, Some(to.elem));
    let mut present = nj_machine::present::Present::new();
    let _ = present.take(0);
    let mut effects = Vec::new();
    for ms in [50, 100, 150] {
        let mut sink = Effects::new(
            &mut effects,
            nj_machine::machine::MachineId::Instance(nj_machine::machine::InstanceId(1)),
            &mut present,
        );
        Machine::<TestHost>::step(
            &mut screen,
            &ScreenEvent::Tick(nj_machine::machine::Tick { ms, dt_us: 50_000 }),
            &context,
            &mut sink,
        );
        assert!(
            present.take(ms),
            "a pending season settle must present every frame it is on screen (ms={ms})"
        );
    }
    clear();
}

/// **The frozen-animator regression class, closed for the page's own loading spinner (phase 12
/// D4).** `spin_ms` used to be a raw `+= dt` accumulator with `fx.note(Motion)` gated on `!loaded`
/// a few lines below it. Now it is `motion::Phase`. A `bare` screen with no metadata installed
/// (unlike every other test in this file, which calls `install` first) has `detail()` answer
/// `None` — `!loaded` — which is exactly the skeleton-spinner state.
#[test]
fn the_loading_spinner_reports_motion_on_every_tick_while_unloaded() {
    let sid = ServerId::UNSET;
    let guard = nj_base::testlock::serial();
    let mut screen = bare(&guard, sid, "show");
    assert!(screen.detail(test_store().view()).is_none(), "no metadata installed for this test");
    let measure = crate::ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let mut present = nj_machine::present::Present::new();
    let _ = present.take(0);
    let mut effects = Vec::new();
    for ms in [16, 32, 48] {
        let mut sink = Effects::new(
            &mut effects,
            nj_machine::machine::MachineId::Instance(nj_machine::machine::InstanceId(1)),
            &mut present,
        );
        Machine::<TestHost>::step(
            &mut screen,
            &ScreenEvent::Tick(nj_machine::machine::Tick { ms, dt_us: 16_667 }),
            &context,
            &mut sink,
        );
        assert!(
            present.take(ms),
            "an unloaded detail page's spinner must present every frame (ms={ms})"
        );
    }
}

fn trailer_extra() -> crate::metadata::Extra {
    crate::metadata::Extra {
        rk: "9".into(),
        part: "/library/parts/trailer".into(),
        vcodec: "h264".into(),
        acodec: "aac".into(),
        title: "Official Trailer".into(),
        subtype: "trailer".into(),
        extra_type: 1,
        dur_ms: 120_000,
        bitrate: 2_500,
        thumb: String::new(),
    }
}

fn play_item(effects: &[nj_machine::machine::Stamped<TestHost>]) -> Option<(&PlayIntent, i64)> {
    effects.iter().find_map(|effect| match &effect.fx {
        Fx::App(AppFx::Content(ContentReq::Play { play, resume_ns, .. })) => Some((play, *resume_ns)),
        _ => None,
    })
}

#[test]
fn a_movie_trailer_disc_plays_the_extra_from_the_start() {
    let extra = trailer_extra();
    let _guard = install(Detail {
        sid: ServerId::UNSET,
        rk: "movie".into(),
        kind: "movie".into(),
        title: "Movie".into(),
        part: "/library/parts/movie".into(),
        extras: vec![extra.clone()],
        ..Default::default()
    });
    test_store().run(crate::stores::metadata::MetadataCmd::SetNowPlaying(Some(
        crate::metadata::NowPlaying {
            is_episode: true,
            is_real_episode: true,
            title: "Show".into(),
            ep_title: "Pilot".into(),
            season: 1,
            index: 1,
            summary: String::new(),
            year: 2020,
            dur_ms: 1_800_000,
            rating: String::new(),
            thumb: String::new(),
            detail_rk: "show".into(),
        },
    )));
    let mut screen = bare(&_guard, ServerId::UNSET, "movie");
    assert!(!screen.hero_set(test_store().view()).trailer, "the preview path replaced the Trailer disc");
    let (_, effects) = step(
        &mut screen,
        &ScreenEvent::Activate(hero::ELEM_TRAILER),
        Some(hero::ELEM_TRAILER),
    );
    let (play, resume_ns) = play_item(&effects).expect("Trailer activate emits Play");
    match play {
        PlayIntent::Item {
            rk,
            part,
            context,
            title,
            ..
        } => {
            assert_eq!(rk, "9");
            assert_eq!(part, "/library/parts/trailer");
            assert_eq!(context, crate::metadata::TRAILER_CONTEXT);
            assert_eq!(title, "Official Trailer");
        }
        _ => panic!("expected PlayIntent::Item for Trailer"),
    }
    assert_eq!(resume_ns, 0);
    assert_eq!(test_store().view().current().unwrap().rk, "movie");
    assert!(
        test_store().view().now_playing().is_some_and(|n| n.detail_rk == "show"),
        "activate queues Play; NowPlaying is installed only after request_play accepts"
    );
    test_store().run(crate::stores::metadata::MetadataCmd::SetNowPlaying(None));
    clear();
}

#[test]
fn a_show_trailer_disc_plays_the_extra_not_the_on_deck_episode() {
    let extra = trailer_extra();
    let mut d = detail(ServerId::UNSET, "show");
    d.extras = vec![extra];
    d.on_deck = Some(crate::metadata::Episode {
        rk: "ep".into(),
        part: "/library/parts/ep".into(),
        vcodec: "hevc".into(),
        acodec: "ac3".into(),
        title: "Episode".into(),
        ..Default::default()
    });
    let _guard = install(d);
    let mut screen = bare(&_guard, ServerId::UNSET, "show");
    let (_, trailer_fx) = step(
        &mut screen,
        &ScreenEvent::Activate(hero::ELEM_TRAILER),
        Some(hero::ELEM_TRAILER),
    );
    match play_item(&trailer_fx).unwrap() {
        (
            PlayIntent::Item {
                rk,
                part,
                context,
                ..
            },
            0,
        ) => {
            assert_eq!(rk, "9");
            assert_eq!(part, "/library/parts/trailer");
            assert_eq!(context, crate::metadata::TRAILER_CONTEXT);
        }
        _ => panic!("show Trailer must play the extra"),
    }
    let (_, play_fx) = step(
        &mut screen,
        &ScreenEvent::Activate(hero::ELEM_PLAY),
        Some(hero::ELEM_PLAY),
    );
    match play_item(&play_fx).unwrap() {
        (PlayIntent::Item { rk, part, context, .. }, _) => {
            assert_ne!(rk.as_str(), "9");
            assert_ne!(part.as_str(), "/library/parts/trailer");
            assert_ne!(context.as_str(), crate::metadata::TRAILER_CONTEXT);
        }
        (PlayIntent::Movie(_), _) => {}
    }
    clear();
}

/// A show nobody has started plays its first episode the library HAS: with missing episodes
/// listed, the season can open on one that has no file, which Play passes over.
#[test]
fn an_unstarted_shows_play_passes_over_a_missing_first_episode() {
    let mut d = detail(ServerId::UNSET, "show");
    d.episodes[0].missing = true;
    d.episodes[1].part = "/library/parts/e2".into();
    assert_eq!(d.first_playable_episode().map(|ep| ep.rk.as_str()), Some("e2"));
    let _guard = install(d);
    let mut screen = bare(&_guard, ServerId::UNSET, "show");
    let (_, effects) = step(&mut screen, &ScreenEvent::Activate(hero::ELEM_PLAY), Some(hero::ELEM_PLAY));
    match play_item(&effects) {
        Some((PlayIntent::Item { rk, .. }, _)) => assert_eq!(rk, "e2"),
        _ => panic!("expected the second episode to play"),
    }
    clear();
}

/// A missing episode's own page offers nothing to play: its Play answers nothing.
#[test]
fn a_missing_episodes_page_plays_nothing() {
    let _guard = install(Detail {
        sid: ServerId::UNSET,
        rk: "gone".into(),
        kind: "episode".into(),
        title: "Gone".into(),
        missing: true,
        ..Default::default()
    });
    let mut screen = bare(&_guard, ServerId::UNSET, "gone");
    let (_, effects) = step(&mut screen, &ScreenEvent::Activate(hero::ELEM_PLAY), Some(hero::ELEM_PLAY));
    assert!(play_item(&effects).is_none(), "nothing to play");
    clear();
}

#[test]
fn a_movie_without_extras_does_not_offer_a_trailer_disc() {
    let _guard = install(Detail {
        sid: ServerId::UNSET,
        rk: "movie".into(),
        kind: "movie".into(),
        ..Default::default()
    });
    let screen = bare(&_guard, ServerId::UNSET, "movie");
    assert!(!screen.hero_set(test_store().view()).trailer);
    assert!(hero::index_of(screen.hero_set(test_store().view()), hero::HeroCtl::Trailer).is_none());
    clear();
}

#[test]
fn a_trailer_disc_requires_both_rk_and_part() {
    let _guard = nj_base::testlock::serial();
    let cases = [
        crate::metadata::Extra {
            rk: String::new(),
            part: "/library/parts/trailer".into(),
            ..Default::default()
        },
        crate::metadata::Extra {
            rk: "9".into(),
            part: String::new(),
            ..Default::default()
        },
    ];
    test_store().run(crate::stores::metadata::MetadataCmd::SetNowPlaying(Some(
        crate::metadata::NowPlaying {
            is_episode: true,
            is_real_episode: true,
            title: "Show".into(),
            ep_title: "Pilot".into(),
            season: 1,
            index: 1,
            summary: String::new(),
            year: 2020,
            dur_ms: 1_800_000,
            rating: String::new(),
            thumb: String::new(),
            detail_rk: "show".into(),
        },
    )));
    for extra in cases {
        crate::metadata::set_current_for_test(test_store().state_mut(), Some(Detail {
            sid: ServerId::UNSET,
            rk: "movie".into(),
            kind: "movie".into(),
            extras: vec![extra],
            ..Default::default()
        }));
        let screen = bare(&_guard, ServerId::UNSET, "movie");
        assert!(
            !screen.hero_set(test_store().view()).trailer,
            "visibility must match Extra::playable, not a nonempty part alone"
        );
        assert!(hero::index_of(screen.hero_set(test_store().view()), hero::HeroCtl::Trailer).is_none());
        let mut screen = screen;
        let (_, effects) = step(
            &mut screen,
            &ScreenEvent::Activate(hero::ELEM_TRAILER),
            Some(hero::ELEM_TRAILER),
        );
        assert!(
            play_item(&effects).is_none(),
            "an unplayable extra must not emit Play"
        );
        assert!(
            test_store().view().now_playing().is_some_and(|n| n.detail_rk == "show"),
            "a Trailer no-op must not wipe a leftover episode NowPlaying"
        );
    }
    test_store().run(crate::stores::metadata::MetadataCmd::SetNowPlaying(None));
    clear();
}

#[test]
fn extras_landing_does_not_grow_a_trailer_disc_or_move_play_identity() {
    let sid = ServerId::UNSET;
    let _guard = install(Detail {
        sid,
        rk: "movie".into(),
        kind: "movie".into(),
        ..Default::default()
    });
    let screen = bare(&_guard, sid, "movie");
    let before = screen.hero_set(test_store().view());
    assert!(!before.trailer);
    assert_eq!(hero::index_of(before, hero::HeroCtl::Play), Some(0));
    let play_elem = hero::HeroCtl::Play.elem();
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(Detail {
        sid,
        rk: "movie".into(),
        kind: "movie".into(),
        extras: vec![trailer_extra()],
        ..Default::default()
    }));
    let after = screen.hero_set(test_store().view());
    assert!(!after.trailer, "the preview path replaced the Trailer disc");
    assert_eq!(hero::index_of(after, hero::HeroCtl::Play), Some(0));
    assert_eq!(hero::HeroCtl::Play.elem(), play_elem);
    clear();
}

#[test]
fn section_tops_do_not_remeasure_per_credit() {
    use std::cell::Cell;
    use std::ffi::CStr;

    struct CountMeasure {
        widths: Cell<u32>,
    }
    impl nj_machine::machine::Measure for CountMeasure {
        fn width(&self, s: &CStr, sz: i32, bold: bool) -> f32 {
            self.widths.set(self.widths.get() + 1);
            crate::ui::fixture::FixtureMeasure.width(s, sz, bold)
        }
        fn cap_h(&self, sz: i32) -> f32 {
            crate::ui::fixture::FixtureMeasure.cap_h(sz)
        }
        fn line_h(&self, sz: i32) -> f32 {
            crate::ui::fixture::FixtureMeasure.line_h(sz)
        }
    }

    let sid = ServerId::UNSET;
    let mut d = detail(sid, "show");
    d.summary = "word ".repeat(80);
    d.episodes = (0..16).map(|i| episode(&format!("e{i}"), i as i64)).collect();
    d.cast = (0..77)
        .map(|i| crate::metadata::Cast {
            tag: format!("Actor {i}"),
            role: "Role".into(),
            thumb: String::new(),
            id: i as i64 + 1,
            tag_key: String::new(),
        })
        .collect();
    let _guard = install(d);
    let screen = bare(&_guard, sid, "show");
    let detail = screen.detail(test_store().view()).expect("installed");
    let measure = CountMeasure {
        widths: Cell::new(0),
    };
    let first_top = screen.section_top(4, detail, &measure);
    let after_first = measure.widths.get();
    assert!(after_first > 0, "building layout must measure text");
    for _ in 0..77 {
        assert_eq!(screen.section_top(4, detail, &measure), first_top);
    }
    assert_eq!(
        measure.widths.get(),
        after_first,
        "cached section tops must not remeasure per credit"
    );

    let context = cx(&measure, None);
    for i in 0..77 {
        let elem = screen
            .engine_key(cast::elem(i).expect("cast elem"))
            .expect("cast identity");
        let placed = Focusable::<TestHost>::place(&screen, &elem, &context, At::Drawn)
            .expect("cast credit must place");
        assert_eq!(
            placed.rect.y,
            first_top + cast::LABEL_H,
            "credit {i} must share the cached cast strip"
        );
    }
    assert_eq!(
        measure.widths.get(),
        after_first,
        "placing every credit must not remeasure synopsis or episode text"
    );
    clear();
}

#[test]
fn cached_section_tops_match_the_stacking_walk() {
    let sid = ServerId::UNSET;
    let mut d = detail(sid, "show");
    d.summary = "word ".repeat(40);
    d.episodes = (0..8)
        .map(|i| {
            let mut ep = episode(&format!("e{i}"), i as i64);
            ep.title = "A wrapping episode title with enough words to take two lines".into();
            ep
        })
        .collect();
    d.cast = vec![crate::metadata::Cast {
        tag: "Actor".into(),
        role: "Role".into(),
        thumb: String::new(),
        id: 1,
        tag_key: String::new(),
    }];
    d.related = vec![Default::default()];
    let _guard = install(d);
    let screen = bare(&_guard, sid, "show");
    let detail = screen.detail(test_store().view()).expect("installed");
    let measure = crate::ui::fixture::FixtureMeasure;

    let cast_first = screen.section_top(4, detail, &measure);
    let seasons = screen.section_top(1, detail, &measure);
    let episodes = screen.section_top(2, detail, &measure);
    let related = screen.section_top(3, detail, &measure);
    let about = screen.section_top(5, detail, &measure);
    assert_eq!(
        screen.section_top(4, detail, &measure),
        cast_first,
        "asking a later section first must not change earlier tops"
    );
    // The walk asks for each gap the same way the flow does, because there are three of them and
    // which one applies is a property of the section ABOVE: a shelf (4 cast, 3 related) already
    // carries its own label band, so what follows it is `UNDER_LABEL_AIR` and not a second full
    // region gap stacked on top of it. Hard-coding `SECTION_GAP` here is what made this test read
    // the layout as 42px out when the shelves stopped double-spacing.
    let gap = |above: i32, below: i32| screen.section_gap(above, Some(below));
    assert_eq!(gap(4, 3), crate::ui::consts::UNDER_LABEL_AIR, "a shelf brings its own band");
    assert_eq!(gap(2, 4), episodes::LIST_BOTTOM, "the episode list keeps Litefin's 80 below it");

    // The rich-metadata table leads the flow, then the season strip.
    assert_eq!(about, screen.content_top(&measure, test_store().view()));
    let about_h = screen.block_h(5, detail, &measure);
    assert_eq!(seasons, about + if about_h > 0.0 { about_h + gap(5, 1) } else { 0.0 });
    assert_eq!(episodes, seasons + season::ROW_H + super::TAB_EP_GAP);
    assert_eq!(
        cast_first,
        episodes + screen.block_h(2, detail, &measure) + gap(2, 4)
    );
    assert_eq!(
        related,
        cast_first + screen.block_h(4, detail, &measure) + gap(4, 3)
    );
    clear();
}

#[test]
fn a_replaced_episode_list_moves_the_cast_row() {
    let sid = ServerId::UNSET;
    let mut d = detail(sid, "show");
    d.cast = vec![crate::metadata::Cast {
        tag: "Actor".into(),
        role: "Role".into(),
        thumb: String::new(),
        id: 1,
        tag_key: String::new(),
    }];
    let _guard = install(d);
    let screen = bare(&_guard, sid, "show");
    let measure = crate::ui::fixture::FixtureMeasure;
    let before = screen.section_top(4, screen.detail(test_store().view()).expect("installed"), &measure);

    let mut taller = detail(sid, "show");
    taller.cast = vec![crate::metadata::Cast {
        tag: "Actor".into(),
        role: "Role".into(),
        thumb: String::new(),
        id: 1,
        tag_key: String::new(),
    }];
    taller.episodes = (0..8)
        .map(|i| {
            let mut ep = episode(&format!("tall{i}"), i as i64);
            ep.title = "Wrapping title words enough to grow the filmstrip ".repeat(8);
            ep.summary = "Wrapping episode prose that also grows the strip height. ".repeat(12);
            ep
        })
        .collect();
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(taller));
    let after = screen.section_top(4, screen.detail(test_store().view()).expect("replaced"), &measure);
    assert!(
        after > before,
        "replacing CURRENT must miss the cached walk, not keep the short-episode cast top ({after} vs {before})"
    );
    clear();
}

#[test]
fn a_movie_without_a_filmstrip_sits_its_first_block_on_content_top() {
    let sid = ServerId::UNSET;
    let _guard = install(Detail {
        sid,
        rk: "movie".into(),
        kind: "movie".into(),
        summary: "word ".repeat(40),
        cast: vec![crate::metadata::Cast {
            tag: "Actor".into(),
            role: "Role".into(),
            thumb: String::new(),
            id: 1,
            tag_key: String::new(),
        }],
        related: vec![Default::default()],
        ..Default::default()
    });
    let screen = bare(&_guard, sid, "movie");
    let detail = screen.detail(test_store().view()).expect("installed");
    let measure = crate::ui::fixture::FixtureMeasure;
    let top = screen.content_top(&measure, test_store().view());
    assert_eq!(screen.section_top(4, detail, &measure), top);
    assert_eq!(
        screen.section_top(1, detail, &measure),
        screen.section_top(2, detail, &measure),
        "absent filmstrip sections must share the walk's end"
    );
    assert!(
        screen.section_top(1, detail, &measure) > screen.section_top(5, detail, &measure),
        "an absent section's fallback is past About, not About's own top"
    );
    assert!(
        screen.section_top(3, detail, &measure) > top,
        "related follows cast"
    );
    clear();
}

#[test]
fn ticking_the_page_allows_layout_to_remeasure() {
    use std::cell::Cell;
    use std::ffi::CStr;

    struct CountMeasure {
        widths: Cell<u32>,
    }
    impl nj_machine::machine::Measure for CountMeasure {
        fn width(&self, s: &CStr, sz: i32, bold: bool) -> f32 {
            self.widths.set(self.widths.get() + 1);
            crate::ui::fixture::FixtureMeasure.width(s, sz, bold)
        }
        fn cap_h(&self, sz: i32) -> f32 {
            crate::ui::fixture::FixtureMeasure.cap_h(sz)
        }
        fn line_h(&self, sz: i32) -> f32 {
            crate::ui::fixture::FixtureMeasure.line_h(sz)
        }
    }

    let sid = ServerId::UNSET;
    let mut d = detail(sid, "show");
    d.summary = "word ".repeat(40);
    let _guard = install(d);
    let mut screen = bare(&_guard, sid, "show");
    let measure = CountMeasure {
        widths: Cell::new(0),
    };
    let detail = screen.detail(test_store().view()).expect("installed");
    let _ = screen.section_top(1, detail, &measure);
    let after_first = measure.widths.get();
    assert!(after_first > 0);
    let _ = screen.section_top(1, detail, &measure);
    assert_eq!(measure.widths.get(), after_first, "still cached before tick");
    step(
        &mut screen,
        &ScreenEvent::Tick(nj_machine::machine::Tick {
            ms: 16,
            dt_us: 16_667,
        }),
        None,
    );
    let _ = screen.section_top(1, screen.detail(test_store().view()).expect("still installed"), &measure);
    assert!(
        measure.widths.get() > after_first,
        "tick must drop the walk so the next present can remeasure"
    );
    clear();
}

#[test]
fn extras_sit_after_cast_and_crew_below_the_rich_metadata_table() {
    let extra = crate::metadata::Extra {
        rk: "9".into(),
        part: "/p".into(),
        title: "Clip".into(),
        subtype: "behindTheScenes".into(),
        extra_type: 5,
        ..Default::default()
    };
    let mut show = detail(ServerId::UNSET, "show");
    show.cast.push(crate::metadata::Cast {
        tag: "Actor".into(),
        role: "Lead".into(),
        thumb: String::new(),
        id: 1,
        tag_key: String::new(),
    });
    show.related.push(Default::default());
    show.extras = vec![extra.clone(), extra];
    let _guard = install(show);
    let mut screen = bare(&_guard, ServerId::UNSET, "show");
    let loaded = screen.detail(test_store().view()).expect("installed");
    let (sections, n) = screen.sections(Some(loaded));
    assert_eq!(
        &sections[..n],
        &[0, 5, 1, 2, 4, 6, 3],
        "the rich-metadata table leads; extras sits after Cast and before Related"
    );

    let mut spot = crate::metadata::Spot::default();
    spot.section = 6;
    spot.col = 1;
    screen.restore(&spot, test_store().view());
    let key = screen.restore_focus(test_store().view()).expect("extras column restores");
    assert!(matches!(screen.locate(key, test_store().view()), Some(Located::Extras(1))));

    let movie = Detail {
        sid: ServerId::UNSET,
        rk: "movie".into(),
        kind: "movie".into(),
        extras: vec![
            crate::metadata::Extra {
                rk: "9".into(),
                part: "/p".into(),
                title: "Clip".into(),
                subtype: "behindTheScenes".into(),
                extra_type: 5,
                ..Default::default()
            },
            crate::metadata::Extra {
                rk: "8".into(),
                part: "/q".into(),
                title: "Trailer".into(),
                subtype: "trailer".into(),
                extra_type: 1,
                ..Default::default()
            },
        ],
        cast: vec![crate::metadata::Cast {
            tag: "Actor".into(),
            role: "Lead".into(),
            thumb: String::new(),
            id: 1,
            tag_key: String::new(),
        }],
        related: vec![Default::default()],
        ..Default::default()
    };
    let (sections, n) = screen.sections(Some(&movie));
    assert_eq!(&sections[..n], &[0, 5, 4, 6, 3]);
    clear();
}

/// Pins the exact hazard `docs/trailer-ux-plan.md` §8's eng review verified was already retired
/// (the `detail-sections-array-position-traps` prior learning) with a test rather than only a
/// source read: `LayoutCache.top`/`.seen` must be indexed by `SectionId as usize` (identity), not
/// by the section's ARRAY-WALK position. This movie fixture puts `Cast` at array position 1 —
/// deliberately NOT equal to `SectionId::Cast`'s own discriminant (4) — so a regression to
/// position-indexing would write the measured Y into `top[1]`/`seen`'s bit 1 instead of `top[4]`/
/// bit 4, leaving `section_top(SectionId::Cast.raw(), ..)` unable to find it and falling through to
/// the "not found" fallback (`c.end`, the whole-layout height) instead of Cast's real, much smaller
/// top position.
#[test]
fn cast_section_top_is_keyed_by_identity_not_array_position() {
    let movie = Detail {
        sid: ServerId::UNSET,
        rk: "movie-cast-pos".into(),
        kind: "movie".into(),
        cast: vec![crate::metadata::Cast {
            tag: "Actor".into(),
            role: "Lead".into(),
            thumb: String::new(),
            id: 1,
            tag_key: String::new(),
        }],
        related: vec![Default::default()],
        ..Default::default()
    };
    let _guard = install(movie);
    let screen = bare(&_guard, ServerId::UNSET, "movie-cast-pos");
    let loaded = screen.detail(test_store().view()).expect("installed");
    let (sections, n) = screen.sections(Some(loaded));
    assert_eq!(
        &sections[..n],
        &[0, 5, 4, 3],
        "Cast sits at array position 2, two away from its own SectionId discriminant (4)"
    );
    let measure = crate::ui::fixture::FixtureMeasure;
    let cast_top = screen.section_top(section::SectionId::Cast.raw(), loaded, &measure);
    let content_top = screen.content_top(&measure, test_store().view());
    let layout_end = screen.ensure_layout(loaded, &measure).end;
    assert!(
        cast_top >= content_top && cast_top < layout_end,
        "Cast's real top ({cast_top}) must lie between content_top ({content_top}) and the whole \
         layout's end ({layout_end}) — a position-indexed regression would instead return \
         layout_end itself (the 'not found' fallback), since slot 4 would never get written"
    );
    clear();
}

/// Explicit source→destination inventory. This is bookkeeping, not behavioral proof; every named
/// destination also carries its own discriminating assertion.
const LEGACY_TEST_MAP: &[(&str, &str)] = &[
    (
        "the_backdrop_dithers_only_while_the_scroll_is_at_rest",
        "ui/detail_layout.rs",
    ),
    (
        "the_two_spellings_of_the_conversion_notice_are_the_same_bytes",
        "screens/detail/hero.rs",
    ),
    (
        "the_latch_waits_for_the_show_then_asks_once_and_retires_on_the_season",
        "screens/detail/season.rs",
    ),
    (
        "a_failed_season_fetch_retires_the_latch_instead_of_asking_again",
        "screens/detail/season.rs",
    ),
    (
        "a_superseding_open_and_a_missing_season_both_retire_it",
        "screens/detail/season.rs",
    ),
    (
        "how_it_plays_resolves_the_full_docs_truth_table",
        "screens/detail/hero.rs",
    ),
    (
        "the_pass_note_judges_the_items_own_server_not_the_browsed_one",
        "screens/detail/hero.rs",
    ),
    (
        "an_item_on_your_own_server_gets_no_source_run_at_all",
        "screens/detail/hero.rs",
    ),
    (
        "the_source_credit_is_the_last_run_on_the_line_after_the_play_mode_fragment",
        "screens/detail/hero.rs",
    ),
    (
        "a_credit_with_nothing_in_front_of_it_opens_the_line_bare",
        "screens/detail/hero.rs",
    ),
    (
        "the_trailing_credit_is_the_first_member_the_row_gives_up",
        "screens/detail/hero.rs",
    ),
    (
        "the_crew_credit_names_the_right_job_for_the_kind_of_item",
        "screens/detail/hero.rs",
    ),
    (
        "the_facts_row_stops_short_of_the_people_column",
        "ui/detail_layout.rs",
    ),
    (
        "the_people_column_grows_upward_off_the_button_row",
        "ui/detail_layout.rs",
    ),
    (
        "a_movie_hides_across_its_second_below_hero_block_not_its_first",
        "ui/detail_layout.rs",
    ),
    (
        "a_movie_with_only_one_below_hero_block_keeps_the_first_block_rule",
        "ui/detail_layout.rs",
    ),
    (
        "no_below_hero_section_means_nothing_to_hide_across",
        "ui/detail_layout.rs",
    ),
    (
        "the_cast_pop_is_clearly_visible_and_never_touches_a_neighbour",
        "screens/detail/cast.rs",
    ),
    (
        "cast_pop_drop_tracks_the_live_scale_and_never_goes_negative",
        "screens/detail/cast.rs",
    ),
    (
        "cast_under_h_covers_the_worst_case_label_drop",
        "screens/detail/cast.rs",
    ),
    (
        "an_item_with_no_ultrablur_keeps_the_flat_app_ground",
        "screens/detail/mod.rs",
    ),
    (
        "the_page_ground_is_the_items_own_corner_arrangement",
        "screens/detail/mod.rs",
    ),
    (
        "the_crew_credit_costs_the_chain_no_vertical_space",
        "ui/detail_layout.rs",
    ),
    (
        "a_shows_hero_is_about_the_servers_on_deck_episode_or_the_series",
        "screens/detail/hero.rs",
    ),
    (
        "the_ratings_band_is_reserved_when_there_are_scores_and_never_otherwise",
        "ui/detail_layout.rs",
    ),
    (
        "a_two_line_blurb_lands_the_chain_on_the_mockups_own_ys",
        "ui/detail_layout.rs",
    ),
    (
        "a_crew_only_item_still_gets_the_cast_and_crew_shelf",
        "screens/detail/mod.rs",
    ),
    (
        "ok_on_a_crew_tile_opens_that_crew_members_page_not_an_actor_at_the_same_index",
        "screens/detail/cast.rs",
    ),
    (
        "restart_disc_tracks_the_resume_the_play_would_actually_apply",
        "screens/detail/hero.rs",
    ),
    (
        "restart_and_the_watch_tail_are_independent",
        "screens/detail/hero.rs",
    ),
    (
        "the_optimistic_flip_settles_a_leaf_at_once_and_a_container_a_round_trip_late",
        "screens/detail/hero.rs",
    ),
    (
        "the_watch_state_resolver_answers_leaf_and_container_by_their_own_rules",
        "screens/detail/hero.rs",
    ),
    (
        "each_watch_disc_writes_its_own_verb",
        "screens/detail/hero.rs",
    ),
    (
        "hero_indices_mean_different_actions_in_the_two_control_sets",
        "screens/detail/hero.rs",
    ),
    (
        "hero_focus_is_clamped_when_the_control_set_shrinks_under_it",
        "screens/detail/mod.rs",
    ),
    (
        "restart_drops_the_resume_both_play_paths_bake_in",
        "screens/detail/mod.rs",
    ),
    (
        "hero_focus_follows_its_control_when_the_set_grows_under_it",
        "screens/detail/mod.rs",
    ),
    (
        "the_actions_row_grows_an_also_available_control_only_for_a_second_source",
        "screens/detail/hero.rs",
    ),
    (
        "ok_on_another_copy_asks_for_that_servers_page_and_leaves_this_one_alone",
        "screens/detail/mod.rs",
    ),
    (
        "ok_on_the_copy_you_are_on_dismisses_and_navigates_nowhere",
        "screens/detail/mod.rs",
    ),
    (
        "hero_focus_survives_a_control_appearing_in_the_middle_of_the_row",
        "screens/detail/mod.rs",
    ),
    (
        "the_hero_row_carries_no_track_information_disc",
        "screens/detail/hero.rs",
    ),
    (
        "the_actions_row_accumulates_around_a_variable_width_control",
        "screens/detail/hero.rs",
    ),
    (
        "an_unfurling_disc_never_crosses_the_people_column",
        "screens/detail/hero.rs",
    ),
    (
        "the_real_verbs_all_fit_the_widest_row",
        "screens/detail/hero.rs",
    ),
    (
        "a_verb_that_does_not_fit_is_dropped_whole",
        "screens/detail/hero.rs",
    ),
    (
        "the_unfurled_verbs_are_the_menus_own",
        "screens/detail/hero.rs",
    ),
    (
        "the_row_offers_exactly_one_watched_toggle",
        "screens/detail/hero.rs",
    ),
    (
        "the_widest_action_row_clears_the_people_column",
        "screens/detail/hero.rs",
    ),
    (
        "strip_x_matches_the_shared_shelf_formula",
        "screens/detail/episodes.rs",
    ),
    (
        "the_related_menus_anchor_is_the_tile_the_shelf_drew",
        "screens/detail/related.rs",
    ),
    (
        "pointer_hit_index_matches_the_drawn_tile_in_every_strip",
        "screens/detail/geometry_tests.rs",
    ),
    (
        "a_pointer_lands_on_the_capsule_the_unfurl_drew",
        "screens/detail/mod.rs",
    ),
    (
        "hero_action_row_hit_matches_the_drawn_controls_at_every_set_size",
        "screens/detail/mod.rs",
    ),
    (
        "a_watched_toggle_holds_the_filmstrips_place_and_a_stale_latch_never_steers_a_tab_switch",
        "screens/detail/mod.rs",
    ),
    (
        "a_landed_view_state_refresh_puts_the_browsed_season_back_and_never_steers_another_page",
        "screens/detail/mod.rs",
    ),
    (
        "an_episode_still_resolves_its_three_states_into_one_mark",
        "screens/detail/episodes.rs",
    ),
    (
        "an_episode_resolves_the_same_three_states_for_the_menu_opened_on_it",
        "screens/detail/episodes.rs",
    ),
    (
        "the_state_line_clears_the_full_bleed_bar_at_every_pop_phase",
        "screens/detail/episodes.rs",
    ),
    (
        "season_tab_pills_cover_their_note_and_never_overlap",
        "screens/detail/season.rs",
    ),
    (
        "an_episode_page_leads_with_the_episodes_own_still",
        "screens/detail/mod.rs",
    ),
    (
        "a_shows_hero_still_outranks_every_other_art",
        "screens/detail/mod.rs",
    ),
    (
        "the_filmstrips_still_and_its_text_pair_up_and_down",
        "screens/detail/geometry_tests.rs",
    ),
    (
        "about_focus_only_ever_lands_on_the_card_and_a_clickable_languages_column",
        "screens/detail/about.rs",
    ),
    (
        "the_filmstrips_text_row_opens_that_episodes_own_page",
        "screens/detail/tests.rs",
    ),
    (
        "the_related_shelf_raises_the_same_open_request",
        "screens/detail/tests.rs",
    ),
    (
        "an_open_request_does_not_outlive_its_page",
        "screens/detail/tests.rs",
    ),
    (
        "a_spot_round_trips_through_the_page_it_describes",
        "screens/detail/tests.rs",
    ),
    (
        "a_restored_spot_clamps_onto_an_item_whose_lists_shrank",
        "screens/detail/tests.rs",
    ),
    (
        "a_movie_spot_does_not_wait_for_a_season_that_will_never_land",
        "screens/detail/tests.rs",
    ),
    (
        "the_episode_text_highlight_fits_the_block_the_flow_already_reserves",
        "screens/detail/tests.rs",
    ),
    (
        "the_pointer_lands_on_the_filmstrip_row_that_is_drawn_at_that_y",
        "screens/detail/geometry_tests.rs",
    ),
    (
        "opening_a_catalog_row_mounts_on_it_without_blocking_on_the_fetch",
        "screens/detail/tests.rs",
    ),
];

#[test]
fn legacy_detail_inventory_has_73_unique_source_names() {
    assert_eq!(LEGACY_TEST_MAP.len(), 73);
    let mut names: Vec<&str> = LEGACY_TEST_MAP.iter().map(|(name, _)| *name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 73, "every legacy test is mapped exactly once");
    assert!(LEGACY_TEST_MAP
        .iter()
        .all(|(_, destination)| !destination.is_empty()));
}

// ---- The collection shelf (a member movie's collection, split out of Related) ----

fn collection_member(sid: ServerId, rk: &str) -> crate::catalog_fetch::PmsMovie {
    crate::catalog_fetch::PmsMovie { sid, rk: rk.into(), title: format!("Film {rk}"), sec: 1, ..Default::default() }
}

fn collection_movie(sid: ServerId) -> Detail {
    Detail {
        sid,
        rk: "m1".into(),
        kind: "movie".into(),
        part: "/library/parts/1".into(),
        collection: Some(crate::metadata::CollectionShelf {
            title: "Example Trilogy".into(),
            section: 1,
            tag: 812,
            rk: String::new(),
            members: ["m1", "m2", "m3", "m4"].iter().map(|rk| collection_member(sid, rk)).collect(),
            count: 4,
        }),
        related: ["r1", "r2"].iter().map(|rk| collection_member(sid, rk)).collect(),
        ..Default::default()
    }
}

fn collection_move(
    screen: &DetailScreen,
    engine: &mut crate::ui::focus::FocusEngine<u32>,
    dir: Dir,
) -> crate::ui::focus::Outcome<u32> {
    let owner = nj_machine::machine::InputOwner::Entry(EntryId(7));
    let measure = crate::ui::fixture::FixtureMeasure;
    let context = Cx { focus: engine.read(owner), ..cx(&measure, None) };
    let mut links = Vec::new();
    Screen::<TestHost>::links(screen, &mut links);
    engine.move_dir(owner, screen, &links, dir, &context)
}

fn moved_to(outcome: crate::ui::focus::Outcome<u32>, why: &str) -> u32 {
    match outcome {
        crate::ui::focus::Outcome::Moved { to, .. } => to.elem,
        other => panic!("{why}: expected a move, got {other:?}"),
    }
}

#[test]
fn the_collection_shelf_sits_above_related_under_a_linked_heading() {
    let sid = ServerId::UNSET;
    let _guard = install(collection_movie(sid));
    let screen = bare(&_guard, sid, "m1");
    let meta = test_store().view();
    let d = screen.detail(meta).unwrap();
    let (sections, n) = screen.sections(Some(d));
    assert_eq!(&sections[..n], &[0, 5, 7, 3], "the rich-metadata table, then the collection, then Related");
    let measure = crate::ui::fixture::FixtureMeasure;
    assert!(screen.section_top(7, d, &measure) < screen.section_top(3, d, &measure));

    assert_eq!(screen.engine_key(collection::HEADING_ELEM), Some(collection::HEADING_ELEM),
        "the heading is a slot, not an interned item");
    assert!(screen.locate(collection::HEADING_ELEM, meta) == Some(Located::CollectionHeading));
    for i in 0..4 {
        let key = screen.engine_key(collection::elem(i).unwrap()).expect("a member card key");
        assert!(key >= FIRST_ITEM_ELEM);
        assert!(screen.locate(key, meta) == Some(Located::Collection(i)));
        assert!(screen.keys.iter().any(|k| k.elem == key
            && matches!(&k.identity, DetailIdentity::CollectionMember { rk, .. } if *rk == format!("m{}", i + 1))));
    }

    let mut groups = Vec::new();
    Focusable::<TestHost>::groups(&screen, &cx(&measure, None), &mut groups);
    let heading = groups.iter().find(|g| g.id == collection::HEADING_GROUP).expect("the heading group");
    let shelf = groups.iter().find(|g| g.id == collection::COLLECTION_GROUP).expect("the shelf group");
    assert_eq!((heading.len, shelf.len), (1, 4));
    assert!(heading.extent.y + heading.extent.h <= shelf.extent.y, "the heading sits above the cards");
    clear();
}

#[test]
fn a_page_without_a_collection_declares_no_collection_stops() {
    let sid = ServerId::UNSET;
    let mut d = collection_movie(sid);
    d.collection = None;
    let _guard = install(d);
    let screen = bare(&_guard, sid, "m1");
    let meta = test_store().view();
    let (sections, n) = screen.sections(screen.detail(meta));
    assert!(!sections[..n].contains(&7));
    let measure = crate::ui::fixture::FixtureMeasure;
    let mut groups = Vec::new();
    Focusable::<TestHost>::groups(&screen, &cx(&measure, None), &mut groups);
    assert!(groups.iter().all(|g| g.id != collection::HEADING_GROUP && g.id != collection::COLLECTION_GROUP));
    assert_eq!(Focusable::<TestHost>::group_of(&screen, &collection::HEADING_ELEM, &cx(&measure, None)), None,
        "a heading with no collection is no focus stop");
    clear();
}

#[test]
fn up_from_a_member_reaches_the_heading_and_down_returns_to_that_member() {
    use crate::ui::focus::{FocusEngine, Outcome};
    let sid = ServerId::UNSET;
    let _guard = install(collection_movie(sid));
    let mut screen = bare(&_guard, sid, "m1");
    // the pill is a stop whatever the overview's length
    screen.prefs.always_show_more = true;
    let screen = screen;
    let owner = nj_machine::machine::InputOwner::Entry(EntryId(7));
    let mut engine = FocusEngine::new();
    let member = |i| screen.engine_key(collection::elem(i).unwrap()).unwrap();
    let key = |elem| FocusKey { entry: EntryId(7), elem };

    assert!(matches!(engine.set(owner, key(member(2)), Some(collection::COLLECTION_GROUP), By::Restore),
        Outcome::Moved { .. }));
    assert_eq!(moved_to(collection_move(&screen, &mut engine, Dir::Up), "UP from a member"),
        collection::HEADING_ELEM);
    assert!(matches!(collection_move(&screen, &mut engine, Dir::Left), Outcome::Nothing),
        "LEFT on the heading is inert");
    assert!(matches!(collection_move(&screen, &mut engine, Dir::Right), Outcome::Nothing),
        "RIGHT on the heading is inert");
    assert_eq!(moved_to(collection_move(&screen, &mut engine, Dir::Down), "DOWN from the heading"),
        member(2), "DOWN returns to the member the shelf remembered");

    // From the hero, DOWN walks the document: the Show more pill, the table, the collection.
    engine.set(owner, key(hero::ELEM_PLAY), Some(hero::HERO_GROUP), By::Restore);
    assert_eq!(moved_to(collection_move(&screen, &mut engine, Dir::Down), "DOWN from the hero"),
        about::CARD_ELEM, "the Show more pill under the overview is the next stop");
    assert_eq!(moved_to(collection_move(&screen, &mut engine, Dir::Down), "DOWN from Show more"),
        about::LANGUAGES_ELEM, "then the rich-metadata table of a playable item");
    // The full-width table drops straight onto the cards below it; their heading is one UP away.
    let down = moved_to(collection_move(&screen, &mut engine, Dir::Down), "DOWN from the table");
    assert!(matches!(screen.locate(down, test_store().view()), Some(Located::Collection(_))));
    assert_eq!(moved_to(collection_move(&screen, &mut engine, Dir::Up), "UP from the cards"),
        collection::HEADING_ELEM);
    // From Related, UP reaches the collection's CARDS; the heading is one more UP.
    let related = screen.engine_key(related::elem(0).unwrap()).unwrap();
    engine.set(owner, key(related), Some(related::RELATED_GROUP), By::Restore);
    let up = moved_to(collection_move(&screen, &mut engine, Dir::Up), "UP from Related");
    assert!(matches!(screen.locate(up, test_store().view()), Some(Located::Collection(_))));
    assert_eq!(moved_to(collection_move(&screen, &mut engine, Dir::Up), "UP again"),
        collection::HEADING_ELEM);
    clear();
}

#[test]
fn ok_on_the_heading_opens_the_collection_and_ok_on_a_member_opens_its_detail() {
    let sid = ServerId::UNSET;
    let _guard = install(collection_movie(sid));
    let mut screen = bare(&_guard, sid, "m1");
    let (_, effects) = step(&mut screen, &ScreenEvent::Activate(collection::HEADING_ELEM),
        Some(collection::HEADING_ELEM));
    assert!(effects.iter().any(|e| matches!(&e.fx,
        Fx::App(AppFx::Content(ContentReq::Push(ContentArg::Collection(id))))
            if id.rk.is_empty() && id.sec == 1 && id.tag == 812 && id.name == "Example Trilogy")),
        "the page opens by section and tag; the collection store resolves the rating key");
    let member = collection::elem(1).unwrap();
    let (_, effects) = step(&mut screen, &ScreenEvent::Activate(member), Some(member));
    assert!(effects.iter().any(|e| matches!(&e.fx,
        Fx::App(AppFx::Content(ContentReq::Push(ContentArg::Detail { rk, .. }))) if rk == "m2")));
    clear();
}

#[test]
fn the_heading_is_a_hover_focus_stop_that_wins_over_the_member_cards() {
    use crate::ui::hit::{HitMap, PointerKind};
    let sid = ServerId::UNSET;
    let _guard = install(collection_movie(sid));
    let mut screen = bare(&_guard, sid, "m1");
    let measure = crate::ui::fixture::FixtureMeasure;
    let top = {
        let d = screen.detail(test_store().view()).unwrap();
        screen.section_top(7, d, &measure) - crate::ui::detail_layout::TOP_MARGIN
    };
    screen.scroll.jump(top);
    screen.scroll_target = top;
    let heading = FocusKey { entry: EntryId(7), elem: collection::HEADING_ELEM };
    let context = cx(&measure, Some(heading.elem));
    let mut draw = DrawFrame::new(&context, crate::ui::Painter::root());
    screen.record_stops(&mut draw);
    let stops = draw.into_stops();
    let at = stops.iter().position(|s| s.key == heading).expect("the heading registers a stop");
    assert_eq!(stops[at].hover, Hover::Focus);
    let last_member = screen.engine_key(collection::elem(3).unwrap()).unwrap();
    assert!(stops.iter().position(|s| s.key.elem == last_member).unwrap() < at,
        "registered after the cards, so it wins where its focused face overlaps them");
    let placed = Focusable::<TestHost>::place(&screen, &heading.elem, &context, At::Drawn).unwrap();
    assert_eq!((stops[at].rect.x, stops[at].rect.y, stops[at].rect.w, stops[at].rect.h),
        (placed.rect.x, placed.rect.y, placed.rect.w, placed.rect.h), "the hit rect is the drawn face");
    let mut map = HitMap::new();
    map.fill(stops);
    map.swap();
    let hit = map.resolve(Some(heading.entry), PointerKind::Click, placed.rect.cx(), placed.rect.cy(), None);
    assert_eq!(hit.hit, Some(heading));
    clear();
}

#[test]
fn member_keys_follow_the_member_and_the_heading_spot_restores_the_heading() {
    let sid = ServerId::UNSET;
    let _guard = install(collection_movie(sid));
    let mut screen = bare(&_guard, sid, "m1");
    let m3 = screen.engine_key(collection::elem(2).unwrap()).unwrap();
    let mut reordered = collection_movie(sid);
    reordered.collection.as_mut().unwrap().members.reverse();
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(reordered));
    screen.sync_keys(test_store().view());
    assert_eq!(screen.engine_key(collection::elem(1).unwrap()), Some(m3),
        "a refetch that reorders the collection keeps each member's key");

    let spot = screen.spot(Some(FocusKey { entry: EntryId(7), elem: collection::HEADING_ELEM }),
        SpotFacts::of(&screen, test_store().view()));
    assert_eq!((spot.section, spot.col), (7, -1));
    screen.restore(&spot, test_store().view());
    let measure = crate::ui::fixture::FixtureMeasure;
    let restored = Focusable::<TestHost>::reconcile(&screen,
        FocusKey { entry: EntryId(7), elem: hero::ELEM_PLAY }, &cx(&measure, None));
    assert_eq!(restored.elem, collection::HEADING_ELEM, "Back from the collection page lands on the heading");
    clear();
}

/// **Issue 18: a show's walk must cost O(episodes), not O(episodes^2).** Every show detail page
/// held the television at 27 fps where a movie held 60, with the GPU's work per frame identical:
/// the cost was CPU, paid inside every walk of the page, and the frame walks it up to three times
/// (backdrop discovery, each blur source, the visible pass). `record_stops` places two stops per
/// episode, each placement asks for the section flow, and each ask re-derived [`LayoutStamp`] —
/// which hashes EVERY episode's title, synopsis and air date. One walk of this 60-episode season
/// hashed thousands of episodes. A walk validates the flow once and reads it from then on; the
/// whole draw (a recording painter, so no GL) and a bare `record_stops` are both held to one pass.
#[test]
fn a_show_walk_derives_the_layout_identity_once_not_once_per_stop() {
    const EPISODES: usize = 60;
    let sid = ServerId::UNSET;
    let mut show = detail(sid, "show");
    show.episodes = (1..=EPISODES as i64)
        .map(|i| crate::metadata::Episode {
            summary: "A synopsis long enough to wrap onto every line the strip allows. ".repeat(4),
            aired: "2024-03-14".into(),
            ..episode(&format!("e{i}"), i)
        })
        .collect();
    let _guard = install(show);
    let mut screen = bare(&_guard, sid, "show");
    let measure = crate::ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let stamped = |walk: &mut dyn FnMut()| {
        STAMPED_EPISODES.with(|n| n.set(0));
        walk();
        STAMPED_EPISODES.with(|n| n.get())
    };

    let bare_walk = stamped(&mut || {
        let mut f = DrawFrame::new(&context, crate::ui::Painter::root());
        screen.record_stops(&mut f);
        assert!(f.stops().len() >= 2 * EPISODES, "the fixture must register a stop per episode row");
    });
    assert!(bare_walk <= EPISODES, "record_stops hashed {bare_walk} episodes for a {EPISODES}-episode season");

    let full_walk = stamped(&mut || {
        let mut f = DrawFrame::new(&context, crate::ui::Painter::recording());
        nj_gfx::gfx::without_frame_clear(|| Screen::<TestHost>::draw(&mut screen, &mut f));
    });
    assert!(full_walk <= EPISODES, "one draw hashed {full_walk} episodes for a {EPISODES}-episode season");
    clear();
}

/// **A walk that feeds no hit map places no stop.** The frame walks this page up to four times —
/// the text prewarm, backdrop discovery, each blur source, the visible pass — and only the visible
/// one's stops reach `Input`'s hit map. `record_stops` places two stops per episode, each through
/// the section flow, so every other walk paid a whole placement pass for a list the dispatcher
/// dropped. Pinned on a show, where that pass is largest: outside the visible walk it must derive
/// no layout identity and register nothing.
#[test]
fn record_stops_places_nothing_outside_the_visible_walk() {
    use crate::ui::frame::backdrop::{self, Z};
    const EPISODES: usize = 24;
    let sid = ServerId::UNSET;
    let mut show = detail(sid, "show");
    show.episodes = (1..=EPISODES as i64).map(|i| episode(&format!("e{i}"), i)).collect();
    let _guard = install(show);
    let screen = bare(&_guard, sid, "show");
    let measure = crate::ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let walk = |painter: crate::ui::Painter| {
        STAMPED_EPISODES.with(|n| n.set(0));
        let mut f = DrawFrame::new(&context, painter);
        screen.record_stops(&mut f);
        (f.stops().len(), STAMPED_EPISODES.with(|n| n.get()))
    };
    let (visible, _) = walk(crate::ui::Painter::root());
    assert!(visible >= 2 * EPISODES, "the visible walk registers every episode row ({visible})");
    let sources = std::rc::Rc::new(std::cell::RefCell::new(backdrop::Sources::default()));
    {
        let _discovery = backdrop::discover(sources.clone());
        assert_eq!(walk(crate::ui::Painter::root()), (0, 0), "backdrop discovery placed stops");
    }
    {
        let _source = backdrop::enter(sources, Z::OPENER);
        assert_eq!(walk(crate::ui::Painter::root()), (0, 0), "a blur source walk placed stops");
    }
    assert_eq!(walk(crate::ui::Painter::recording()), (0, 0), "the text prewarm walk placed stops");
    clear();
}

/// **A page opened from a shelf card must still play.** The card's row is a list read
/// (`jf::api` `LIST_FIELDS`, no `MediaSources`), so its `part` is empty; the page's own loaded
/// item carries the file. Play used to hand the CARD to `route::request_play_movie`, which refuses
/// an empty part without a word — the page simply sat there. It must play the loaded item's file,
/// and the version the page describes rather than the card's.
#[test]
fn play_from_a_shelf_card_without_a_part_plays_the_loaded_items_file() {
    let _guard = install(Detail {
        sid: ServerId::UNSET,
        rk: "movie".into(),
        kind: "movie".into(),
        title: "Movie".into(),
        part: "/Videos/movie/stream.mkv?static=true&MediaSourceId=v2".into(),
        vcodec: "hevc".into(),
        acodec: "eac3".into(),
        ..Default::default()
    });
    let mut screen = bare(&_guard, ServerId::UNSET, "movie");
    screen.selected = Some(crate::catalog_fetch::PmsMovie {
        rk: "movie".into(),
        title: "Movie".into(),
        year: 2020,
        ..Default::default()
    });
    let (_, fx) = step(&mut screen, &ScreenEvent::Activate(hero::ELEM_PLAY), Some(hero::ELEM_PLAY));
    let (part, vcodec, acodec) = match play_item(&fx).expect("Play must request playback") {
        (PlayIntent::Movie(m), _) => (m.part.clone(), m.vcodec.clone(), m.acodec.clone()),
        (PlayIntent::Item { part, vcodec, acodec, .. }, _) => (part.clone(), vcodec.clone(), acodec.clone()),
    };
    assert_eq!(part, "/Videos/movie/stream.mkv?static=true&MediaSourceId=v2");
    assert_eq!((vcodec.as_str(), acodec.as_str()), ("hevc", "eac3"));
    clear();
}

/// Back from a cast member's page: the covered body is live and still scrolled to the Cast row.
/// `restore_memory` must not send it to the top while the re-read is owed (`reveal_focus` skips a
/// waiting return, so the page would run to 0 and back once the refetch lands). Upstream #1099.
#[test]
fn a_restore_memory_keeps_the_scroll_of_a_live_body_while_the_re_read_is_owed() {
    let sid = ServerId::UNSET;
    let guard = install(detail(sid, "show"));
    let mut screen = bare(&guard, sid, "show");
    screen.sync_keys(test_store().view());
    screen.scroll_target = 839.0;
    screen.scroll.pos = 839.0;
    screen.refresh = DetailRefreshPhase::Deferred;
    let memory = crate::screens::registry::DetailMemory {
        spot: crate::metadata::Spot { section: 4, col: 0, ..Default::default() },
        keys: screen.keys.clone(),
        next_elem: screen.next_elem,
    };
    screen.restore_memory(&memory, test_store().view());
    assert!(screen.return_pending && screen.restore_intent.is_some(), "the return still waits for its card");
    assert_eq!(screen.scroll_target, 839.0, "the live body stays where it was");
    clear();
}

/// The same return with the detail gone from the store and its re-read FAILING: nothing moves the
/// scroll after that (`reveal_focus` returns early without a detail) and the hero, the only thing
/// drawn without one, is faded out, so the page must go back to the top where the hero is.
#[test]
fn a_return_whose_re_read_fails_puts_the_page_back_at_the_top() {
    let guard = nj_base::testlock::serial();
    let sid = ServerId::UNSET;
    test_store().run(MetadataCmd::Clear);
    crate::metadata::set_current_for_test(test_store().state_mut(), None);
    let mut screen = bare(&guard, sid, "show");
    screen.sync_keys(test_store().view());
    screen.scroll_target = 839.0;
    screen.scroll.pos = 839.0;
    screen.refresh = DetailRefreshPhase::Requested;
    let memory = crate::screens::registry::DetailMemory {
        spot: crate::metadata::Spot { section: 4, col: 0, ..Default::default() },
        keys: screen.keys.clone(),
        next_elem: screen.next_elem,
    };
    screen.restore_memory(&memory, test_store().view());
    assert_eq!(screen.scroll_target, 839.0, "the return waits for its re-read where the body was left");
    let generation = crate::metadata::begin_detail_for_test(test_store().adapter_ref(), sid, "show");
    {
        let (state, adapter) = test_store().split_for_test();
        assert!(!crate::metadata::land_detail_for_test(state, adapter, sid, "show", generation, None));
    }
    assert!(screen.detail(test_store().view()).is_none());
    pump_restore(&mut screen);
    assert!(screen.restore_intent.is_none() && !screen.return_pending, "the return gave up");
    assert_eq!(screen.scroll_target, 0.0, "a page with no detail shows only the hero, so it goes back to it");
    test_store().run(MetadataCmd::Clear);
    clear();
}

/// RIGHT on the season strip, then DOWN before the new season lands, seats focus on an episode of
/// the old season, and the landing takes that episode away. Focus stays at the same place in the
/// strip: the hero fallback would scroll the whole page back to its top.
#[test]
fn a_vanished_episode_falls_to_the_same_place_in_the_strip() {
    let sid = ServerId::UNSET;
    let names = ["a", "b", "c", "d", "e"];
    let season_of = |names: &[&str]| {
        let mut d = detail(sid, "show");
        d.episodes = names.iter().enumerate().map(|(i, rk)| episode(rk, i as i64 + 1)).collect();
        d
    };
    let _guard = install(season_of(&names));
    let mut screen = bare(&_guard, sid, "show");
    screen.sync_keys(test_store().view());
    let measure = crate::ui::fixture::FixtureMeasure;
    let at = |screen: &DetailScreen, i: usize, row| screen.engine_key(episodes::elem(i, row).unwrap()).unwrap();
    for row in [episodes::Row::Still, episodes::Row::Text] {
        let want = FocusKey { entry: EntryId(7), elem: at(&screen, 3, row) };
        let publish = |screen: &mut DetailScreen, d: Detail| {
            crate::metadata::set_current_for_test(test_store().state_mut(), Some(d));
            screen.sync_keys(test_store().view());
        };
        let recovered = |screen: &DetailScreen| Focusable::<TestHost>::reconcile(screen, want, &cx(&measure, None)).elem;
        publish(&mut screen, season_of(&["d", "a"]));
        assert_eq!(recovered(&screen), want.elem, "an episode still listed keeps focus when its index moves");
        publish(&mut screen, season_of(&names));
        publish(&mut screen, season_of(&["a", "b", "c"]));
        assert_eq!(recovered(&screen), at(&screen, 2, row), "past the end: the same row of the last episode");
        publish(&mut screen, season_of(&names));
        publish(&mut screen, season_of(&["a", "b", "c", "x", "e"]));
        assert_eq!(recovered(&screen), at(&screen, 3, row), "the same index, whoever now stands there");
        publish(&mut screen, season_of(&names));
        assert_eq!(recovered(&screen), want.elem, "a returning episode is simply focused again");
        publish(&mut screen, season_of(&[]));
        assert_eq!(recovered(&screen), hero::HeroCtl::Play.elem(), "an emptied season falls to the hero");
        publish(&mut screen, season_of(&names));
    }
    clear();
}

/// The pointer's edge glide (a fractional wheel every frame) scrolls the detail page itself: a
/// page resting on a lower section glides up continuously, never past the top, and down no further
/// than the last section's reveal.
#[test]
fn a_wheel_glides_the_detail_page_within_its_range() {
    let sid = ServerId::UNSET;
    let mut page = detail(sid, "show");
    page.related = (1..=12).map(|i| collection_member(sid, &format!("r{i}"))).collect();
    let _guard = install(page);
    let mut screen = bare(&_guard, sid, "show");
    let wheel = |dy: f32| ScreenEvent::Input(InputEvent {
        at: Default::default(),
        source: nj_machine::machine::Source::Script,
        kind: InputKind::Wheel { dy },
    });
    let max = {
        let measure = crate::ui::fixture::FixtureMeasure;
        let d = screen.detail(test_store().view()).unwrap();
        let (sections, n) = screen.sections(Some(d));
        (screen.section_top_settled(sections[n - 1], d, &measure) - crate::ui::detail_layout::TOP_MARGIN).max(0.0)
    };
    assert!(max > 300.0, "the fixture scrolls: {max}");
    screen.scroll.jump(max);
    screen.scroll_target = max;
    let mut last = max;
    for _ in 0..10 {
        assert_eq!(step(&mut screen, &wheel(0.05), None).0, Handled::Yes);
        assert!(screen.scroll_target < last, "every frame of the glide moves the page up");
        last = screen.scroll_target;
    }
    assert!((max - last - 0.5 * card_row::ROW_PITCH_FIXED).abs() < 0.5, "half a row: {max} -> {last}");
    for _ in 0..200 { step(&mut screen, &wheel(0.1), None); }
    assert_eq!(screen.scroll_target, 0.0, "never past the top");
    for _ in 0..400 { step(&mut screen, &wheel(-0.1), None); }
    assert_eq!(screen.scroll_target, max, "down no further than the last section's reveal");
    clear();
}

/// **A hover moves focus, never the detail page; a click brings the page to what it clicked**; a
/// key still brings its section into reading position. Before, a Magic Remote hover yanked the
/// section it touched up to the title band, so every hover moved the page and undid a glide.
#[test]
fn a_hover_moves_no_detail_page_and_a_click_brings_it_to_its_element() {
    let sid = ServerId::UNSET;
    let mut page = detail(sid, "show");
    page.related = (1..=12).map(|i| collection_member(sid, &format!("r{i}"))).collect();
    page.extras = (1..=12).map(|i| crate::metadata::Extra { rk: format!("x{i}"), ..Default::default() }).collect();
    let _guard = install(page);
    let mut screen = bare(&_guard, sid, "show");
    let related = screen.engine_key(related::elem(0).unwrap()).unwrap();
    let moved = |screen: &mut DetailScreen, from: u32, to: u32, by: By| {
        let ev = ScreenEvent::FocusMoved { from: Some(FocusKey { entry: screen.entry, elem: from }),
            to: FocusKey { entry: screen.entry, elem: to }, by };
        step(screen, &ev, Some(to));
    };
    moved(&mut screen, hero::HeroCtl::Play.elem(), related, By::Dir);
    let seated = screen.scroll_target;
    assert!(seated > 0.0, "a key brings Related into reading position");
    moved(&mut screen, related, hero::HeroCtl::Play.elem(), By::Pointer);
    assert_eq!(screen.scroll_target, seated, "a hover moves focus, not the page");
    screen.scroll_target = 0.0;
    screen.scroll.jump(0.0);
    moved(&mut screen, hero::HeroCtl::Play.elem(), related, By::Pointer);
    assert_eq!(screen.scroll_target, 0.0, "nor after a glide");
    let click = ScreenEvent::Input(InputEvent { at: Default::default(), source: nj_machine::machine::Source::Script,
        kind: InputKind::Click { x: 0.0, y: 0.0, hit: Some(related) } });
    step(&mut screen, &click, Some(related));
    assert_eq!(screen.scroll_target, seated, "a click brings the page to what it clicked");
    clear();
}

/// **A landing does not pull a glided detail page back.** A series page would jump
/// around while the pointer's edge glide scrolled it, because every landing (a season's episodes,
/// the next page of a shelf as the glide reached it, the cast, the ratings) brought the page back
/// to the focused section. Now a page the pointer moved stays where it is; a key's move still
/// brings it to the focus, and a landing after that follows the focus again.
#[test]
fn a_landing_does_not_pull_a_glided_detail_page_back() {
    let sid = ServerId::UNSET;
    let mut page = detail(sid, "show");
    page.related = (1..=12).map(|i| collection_member(sid, &format!("r{i}"))).collect();
    page.extras = (1..=12).map(|i| crate::metadata::Extra { rk: format!("x{i}"), ..Default::default() }).collect();
    let _guard = install(page);
    let mut screen = bare(&_guard, sid, "show");
    let wheel = |dy: f32| ScreenEvent::Input(InputEvent { at: Default::default(),
        source: nj_machine::machine::Source::Script, kind: InputKind::Wheel { dy } });
    let landing = ScreenEvent::StoreChanged(StoreId::Metadata.ord(), 1);
    let play = hero::HeroCtl::Play.elem();
    // focus on the hero, glided well down the page
    for _ in 0..40 { step(&mut screen, &wheel(-0.05), Some(play)); }
    let glided = screen.scroll_target;
    assert!(glided > 300.0, "premise: the glide moved the page: {glided}");
    step(&mut screen, &landing, Some(play));
    assert_eq!(screen.scroll_target, glided, "a landing leaves the glided page where it is");
    // a key's move brings the page to the focus, and a landing then follows the focus again
    let related = screen.engine_key(related::elem(0).unwrap()).unwrap();
    let entry = screen.entry;
    step(&mut screen, &ScreenEvent::FocusMoved { from: Some(FocusKey { entry, elem: play }),
        to: FocusKey { entry, elem: related }, by: By::Dir }, Some(related));
    let seated = screen.scroll_target;
    screen.scroll_target = seated + 50.0;
    step(&mut screen, &landing, Some(related));
    assert_eq!(screen.scroll_target, seated, "with no glide, a landing keeps the focused section in reading position");
    clear();
}

/// **The pointer's sideways glide moves the row under it on a detail page**: the Related shelf, and
/// the episode strip, which then stays where the glide put it although an episode holds focus,
/// until a key moves focus.
#[test]
fn the_sideways_glide_moves_the_related_shelf_but_not_the_episode_list() {
    let sid = ServerId::UNSET;
    let mut page = detail(sid, "show");
    page.episodes = (1..=12).map(|i| episode(&format!("e{i}"), i)).collect();
    page.related = (1..=12).map(|i| collection_member(sid, &format!("r{i}"))).collect();
    let _guard = install(page);
    let mut screen = bare(&_guard, sid, "show");
    let measure = crate::ui::fixture::FixtureMeasure;
    let row_y = |screen: &DetailScreen, sec: section::SectionId| {
        let d = screen.detail(test_store().view()).unwrap();
        screen.section_top(sec.raw(), d, &measure) - screen.scroll.pos + screen.block_h(sec.raw(), d, &measure) / 2.0
    };
    let pan = |y: f32| ScreenEvent::Input(InputEvent { at: Default::default(),
        source: nj_machine::machine::Source::Script, kind: InputKind::Pan { dx: 20.0, x: 1900.0, y } });
    let y = row_y(&screen, section::SectionId::Related);
    for _ in 0..10 { step(&mut screen, &pan(y), None); }
    assert_eq!(screen.related.scroll_x(), 200.0, "the Related shelf glides");
    // The episode list is vertical: a sideways glide over it moves nothing.
    let y = row_y(&screen, section::SectionId::Episode);
    for _ in 0..10 { step(&mut screen, &pan(y), None); }
    assert_eq!(screen.related.scroll_x(), 200.0, "a glide over the list leaves the shelf alone");
    clear();
}

// ---- home-details slice: Litefin's Details tab

fn cast(tag: &str) -> crate::metadata::Cast {
    crate::metadata::Cast { tag: tag.into(), role: "Self".into(), thumb: String::new(), id: 1, tag_key: String::new() }
}

fn related(rk: &str) -> crate::metadata::Related {
    crate::metadata::Related { rk: rk.into(), title: rk.into(), ..Default::default() }
}

/// Hide Cast & Guest Stars and Hide More Like This take their rows out of the flow: the sections
/// under them close up (none keeps a per-section offset), and neither row has a stop.
#[test]
fn hidden_cast_and_similar_rows_leave_the_flow() {
    let mut d = detail(ServerId::UNSET, "show");
    d.cast = vec![cast("A"), cast("B")];
    d.related = vec![related("r1"), related("r2")];
    let guard = install(d.clone());
    let measure = crate::ui::fixture::FixtureMeasure;
    let mut screen = bare(&guard, ServerId::UNSET, "show");
    let shown = screen.ensure_layout(&d, &measure).end;
    let (sections, n) = screen.sections(Some(&d));
    assert!(sections[..n].contains(&4) && sections[..n].contains(&3), "premise: both rows are in the flow");
    for (cast_off, similar_off) in [(true, false), (false, true), (true, true)] {
        screen.prefs.hide_cast = cast_off;
        screen.prefs.hide_similar = similar_off;
        screen.layout.set(None);
        let (sections, n) = screen.sections(Some(&d));
        assert_eq!(sections[..n].contains(&4), !cast_off);
        assert_eq!(sections[..n].contains(&3), !similar_off);
        let end = screen.ensure_layout(&d, &measure).end;
        assert!(end < shown, "the page is shorter without them: {end} vs {shown}");
        let meta = test_store().view();
        assert_eq!(screen.valid(Located::Cast(0), meta, &measure), !cast_off);
        assert_eq!(screen.valid(Located::Related(0), meta, &measure), !similar_off);
        let mut groups = Vec::new();
        Focusable::<TestHost>::groups(&screen, &cx(&measure, None), &mut groups);
        assert_eq!(groups.iter().any(|g| g.id == cast::CAST_GROUP), !cast_off);
        assert_eq!(groups.iter().any(|g| g.id == related::RELATED_GROUP), !similar_off);
    }
    clear();
}

/// Overview Max Lines clamps the overview, and the Show more pill is Litefin's detailed-view
/// button: there for an overview the clamp cut, or always with Always Show Detailed View Button.
#[test]
fn the_overview_clamp_decides_the_show_more_pill() {
    let mut d = detail(ServerId::UNSET, "show");
    d.summary = "A synopsis long enough to wrap onto many lines of the info column. ".repeat(12);
    let guard = install(d.clone());
    let measure = crate::ui::fixture::FixtureMeasure;
    let mut screen = bare(&guard, ServerId::UNSET, "show");
    let chain = |s: &DetailScreen| s.compute_hero_chain(Some(&d), &measure);
    let six = chain(&screen);
    assert!(six.more, "six lines cut a long overview: the pill is there");
    screen.prefs.overview_lines = crate::catalog::session::OverviewLines(2);
    let two = chain(&screen);
    assert!(two.more && two.more_y < six.more_y, "two lines end higher");
    screen.prefs.overview_lines = crate::catalog::session::OverviewLines(0);
    let all = chain(&screen);
    assert!(!all.more, "the whole overview, nothing to show more of");
    assert!(all.more_y > six.more_y, "and it runs longer than six lines");
    screen.prefs.always_show_more = true;
    assert!(chain(&screen).more, "always shown");
    let short = Detail { summary: "Short.".into(), ..d.clone() };
    screen.prefs = Default::default();
    assert!(!screen.compute_hero_chain(Some(&short), &measure).more, "an overview that fits has no pill by default");
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(short));
    screen.layout.set(None);
    let meta = test_store().view();
    assert!(!screen.valid(Located::About(0), meta, &measure), "no pill, no stop");
    screen.prefs.always_show_more = true;
    screen.layout.set(None);
    assert!(screen.valid(Located::About(0), meta, &measure));
    clear();
    drop(guard);
}

/// Hide Original Language Title, Show Technical Details and the rich-metadata style change only
/// the page's own column and table.
#[test]
fn the_column_and_table_follow_the_details_tab() {
    use crate::catalog::session::RichMetadata;
    let d = Detail {
        kind: "movie".into(), title: "Tears".into(), original_title: "Lagrimas".into(),
        genres: vec!["Drama".into()], directors: vec!["Ian".into()], studios: vec!["Blender".into()],
        part: "/p".into(), video_resolution: "1080".into(),
        ..Default::default()
    };
    let guard = install(d.clone());
    let mut screen = bare(&guard, ServerId::UNSET, "movie");
    assert_eq!(hero::original_title(&d, &screen.prefs), Some("Lagrimas"));
    assert!(!screen.tech_pills(&d).is_empty());
    screen.prefs.hide_original_title = true;
    screen.prefs.hide_technical_details = true;
    assert_eq!(hero::original_title(&d, &screen.prefs), None);
    assert!(screen.tech_pills(&d).is_empty());
    let labels = |style| about::rows_of(&d, style).into_iter().map(|r| r.label).collect::<Vec<_>>();
    use nj_platform::i18n::msg;
    assert_eq!(labels(RichMetadata::All), [msg::details_genres(), msg::details_directors(), msg::details_studios()]);
    assert_eq!(labels(RichMetadata::GenresStudiosWriters), labels(RichMetadata::All), "no Tags row to add");
    assert_eq!(labels(RichMetadata::GenresWriters), [msg::details_genres(), msg::details_directors()]);
    assert_eq!(labels(RichMetadata::GenresOnly), [msg::details_genres()]);
    assert!(labels(RichMetadata::None).is_empty());
    assert_eq!(about::block_h(&d, RichMetadata::None, 0), 0.0, "an empty table takes no room");
    clear();
    drop(guard);
}

// ---- mdblist slice: MDBList's ratings row ----

/// MDBList is asked about a movie or a series as itself and an episode or a season as its
/// series; a collection or an item without a server asks nothing.
#[test]
fn mdblist_asks_a_title_as_itself_and_an_episode_as_its_series() {
    let sid = ServerId::from_raw(3);
    let of = |kind: &str| Detail { sid, rk: "500".into(), show_rk: "200".into(), kind: kind.into(), ..Default::default() };
    let subject = |rk: &str| Some(crate::mdblist::Subject { sid, rk: rk.into() });
    assert_eq!(mdb_subject(&of("movie")), subject("500"));
    assert_eq!(mdb_subject(&of("show")), subject("500"));
    assert_eq!(mdb_subject(&of("episode")), subject("200"));
    assert_eq!(mdb_subject(&of("season")), subject("200"));
    assert_eq!(mdb_subject(&of("collection")), None);
    assert_eq!(mdb_subject(&Detail { sid: ServerId::UNSET, ..of("movie") }), None);
    assert_eq!(mdb_subject(&Detail { show_rk: String::new(), ..of("episode") }), None);
}

/// **The room is held from the first layout, so the answer lands without moving anything**:
/// with MDBList on and the title asked, the hero holds every line the row may take under the tech
/// pills before the answer exists, and the chain is identical once the ratings land. Off, the
/// chain is today's exactly; on the next visit the room is the lines the answer takes, a title
/// MDBList answered with no rating holds none, and Score Visibility hiding the scores holds none.
#[test]
fn the_mdblist_row_is_held_ahead_so_its_answer_moves_nothing() {
    use crate::appkit::mdb_ratings::{block_h, MAX_LINES};
    use crate::mdblist::{store::{self, Stored}, Mark, Score, Subject};
    let sid = ServerId::from_raw(3);
    let d = Detail { sid, rk: "105".into(), kind: "movie".into(), title: "Tears".into(), year: 2012, dur_ms: 734_000,
        part: "/p".into(), video_resolution: "1080".into(), summary: "Short.".into(), ..Default::default() };
    let guard = install(d.clone());
    let measure = crate::ui::fixture::FixtureMeasure;
    let off = bare(&guard, sid, "105").compute_hero_chain(Some(&d), &measure);
    assert_eq!(off.ratings_h, 0.0, "MDBList off: no row");
    store::set(Stored { enabled: true, api_key: "sample-mdblist-key".into(), hero_off: false });
    let subject = Subject { sid, rk: "105".into() };
    crate::mdblist::cache::seed_for_test(&subject, None);
    let screen = bare(&guard, sid, "105");
    let asked = screen.compute_hero_chain(Some(&d), &measure);
    assert_eq!(asked.ratings_h, block_h(MAX_LINES), "asked and unanswered: every line is held");
    assert!(asked.btn_y >= asked.ratings_y + asked.ratings_h && asked.btn_y > off.btn_y,
        "the actions sit under the held room from the first layout");
    let one = vec![Mark { source: "imdb".into(), score: Score::Tenths(71) }];
    crate::mdblist::cache::seed_for_test(&subject, Some(one));
    assert_eq!(screen.compute_hero_chain(Some(&d), &measure), asked, "the answer landing moves nothing");
    assert_eq!(bare(&guard, sid, "105").compute_hero_chain(Some(&d), &measure).ratings_h, block_h(1),
        "the next visit holds the one line the answer takes");
    let empty = Subject { sid, rk: "106".into() };
    crate::mdblist::cache::seed_for_test(&empty, Some(Vec::new()));
    let unrated = Detail { rk: "106".into(), ..d.clone() };
    assert_eq!(bare(&guard, sid, "106").compute_hero_chain(Some(&unrated), &measure).ratings_h, 0.0, "no rating: no row");
    let mut mystery = bare(&guard, sid, "105");
    mystery.prefs.score_visibility = crate::catalog::session::ScoreVisibility::Mystery;
    assert_eq!(mystery.compute_hero_chain(Some(&d), &measure).ratings_h, 0.0, "scores hidden: no row");
    // Watched only: marking the title unwatched on the page hides the drawn marks with Jellyfin's own
    let mut watched_only = bare(&guard, sid, "105");
    watched_only.prefs.score_visibility = crate::catalog::session::ScoreVisibility::Watched;
    let seen = Detail { watched: true, ..d.clone() };
    assert!(watched_only.compute_hero_chain(Some(&seen), &measure).ratings_h > 0.0, "watched: the row is held");
    assert!(watched_only.mdb_marks_shown(&seen).is_some(), "watched: the marks draw");
    let unseen = Detail { watched: false, ..seen.clone() };
    assert!(watched_only.mdb_marks_shown(&unseen).is_none(), "marked unwatched on the page: the marks go");
    assert_eq!(watched_only.compute_hero_chain(Some(&unseen), &measure).ratings_h, block_h(1), "and the held room stays");
    store::set(Stored::default());
    assert_eq!(bare(&guard, sid, "105").compute_hero_chain(Some(&d), &measure), off, "switched off: today's chain");
    clear();
    drop(guard);
}

/// display-look slice: ratings that fit one line at 100% and wrap to two at 140% hold two lines
/// once the Text scale changes under a live page (Settings > Display opened over it, then Back),
/// so the second line never reaches the actions; back at 100% the page holds one line again.
#[test]
fn a_text_scale_change_holds_the_lines_the_mdblist_row_wraps_to() {
    use crate::appkit::mdb_ratings::{block_h, lines};
    use crate::mdblist::{store::{self, Stored}, Mark, Score, Subject};
    use crate::ui::theme::{wear_look_for_test, Look};
    let sid = ServerId::from_raw(3);
    let d = Detail { sid, rk: "105".into(), kind: "movie".into(), title: "Tears".into(), year: 2012, dur_ms: 734_000,
        part: "/p".into(), video_resolution: "1080".into(), summary: "Short.".into(), ..Default::default() };
    let guard = install(d.clone());
    let measure = crate::ui::fixture::FixtureMeasure;
    let at = |pct: u8, marks: &[Mark]| {
        let _look = wear_look_for_test(Look { text_scale: pct, ..Look::DEFAULT });
        lines(marks, crate::ui::detail_layout::info_w(), &measure)
    };
    let marks = (1..40)
        .map(|n| vec![Mark { source: "imdb".into(), score: Score::Tenths(71) }; n])
        .find(|m| at(100, m) == 1 && at(140, m) == 2)
        .expect("a row that fits one line at 100% and wraps at 140%");
    store::set(Stored { enabled: true, api_key: "sample-mdblist-key".into(), hero_off: false });
    crate::mdblist::cache::seed_for_test(&Subject { sid, rk: "105".into() }, Some(marks));
    let screen = bare(&guard, sid, "105");
    assert_eq!(screen.compute_hero_chain(Some(&d), &measure).ratings_h, block_h(1), "100%: one line");
    {
        let _look = wear_look_for_test(Look { text_scale: 140, ..Look::DEFAULT });
        let chain = screen.compute_hero_chain(Some(&d), &measure);
        assert_eq!(chain.ratings_h, block_h(2), "140% on the same page: the two lines it wraps to");
        assert!(chain.btn_y >= chain.ratings_y + chain.ratings_h, "the second line stays above the actions");
    }
    assert_eq!(screen.compute_hero_chain(Some(&d), &measure).ratings_h, block_h(1), "back at 100%: one line");
    store::set(Stored::default());
    clear();
    drop(guard);
}

/// display-look slice: Litefin's Play is a `.btn-primary`, on `base.css`'s Hide Unfocused Borders
/// list, so at rest its ring goes with the setting while the other actions keep theirs; with a
/// resume point it is the Resume pill, Litefin's `.btn-secondary` `.resume-btn`, which keeps it.
#[test]
fn hide_unfocused_borders_takes_the_idle_ring_off_play_alone() {
    use crate::ui::draw_census::capture_prims;
    use crate::ui::theme::{wear_look_for_test, Look};
    let sid = ServerId::from_raw(3);
    for resume_ms in [0, 300_000] {
        let d = Detail { sid, rk: "106".into(), kind: "movie".into(), title: "Sintel".into(), dur_ms: 888_000, resume_ms,
            part: "/p".into(), ..Default::default() };
        let guard = install(d);
        let measure = crate::ui::fixture::FixtureMeasure;
        let context = cx(&measure, None);
        let screen = bare(&guard, sid, "106");
        let set = screen.hero_set(test_store().view());
        assert_eq!(set.restart, resume_ms > 0);
        let chain = screen.hero_chain(&measure, test_store().view());
        let pill = hero::hero_pill_w(&measure, false, set.restart);
        let play = hero::hero_btn_rect_at(set, 0, hero::row_x0(set, &chain, pill), chain.btn_y, pill);
        // the idle action rings, and whether one is Play's
        let rings = || {
            let prims = capture_prims(|| screen.draw_buttons(crate::ui::Painter::recording(), &context, chain));
            let idle: Vec<_> = prims.iter().filter(|p| p.tag == 3 && f32::from_bits(p.values[1] as u32) == theme::ACTION_BORDER_W)
                .map(|p| p.at).collect();
            let on_play = idle.iter().any(|r| r.x < play.x + play.w);
            (idle.len(), on_play)
        };
        let (n, on_play) = rings();
        assert!(n >= 2 && on_play, "today every action rests in its ring: {n}");
        let _look = wear_look_for_test(Look { hide_unfocused_borders: true, ..Look::DEFAULT });
        if resume_ms == 0 {
            assert_eq!(rings(), (n - 1, false), "Play rests without its ring, the others keep theirs");
        } else {
            assert_eq!(rings(), (n, true), "the Resume pill keeps its ring");
        }
        clear();
        drop(guard);
    }
}

// ---- seerr-discover slice

/// Seerr connected for the signed-in Jellyfin user (`seerr::live::connected`), or nothing set up.
fn seerr_connected(on: bool) {
    use crate::seerr::store::{self, Stored};
    crate::jf::store::forget_everything();
    store::set(Stored::default());
    if !on { return; }
    crate::jf::store::remember(crate::jf::store::Stored { server: "https://jf.example.org:443".into(), token: "t".into(),
        user_id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(), ..Default::default() });
    store::set(Stored { enabled: true, url: "https://seerr.example.org".into(), api_key: "sample-seerr-key".into(), ..Default::default() });
    let summary = crate::seerr::Summary { version: "2.7.3".into(), viewer: Some("alex".into()), images: crate::seerr::ImageSource::Seerr };
    store::record(&store::connection().unwrap(), store::viewer_id().as_deref(), Ok(summary));
}

fn seerr_asks(out: Vec<nj_machine::machine::Stamped<TestHost>>)
    -> Vec<(crate::screens::registry::SeerrCall, std::sync::mpsc::Sender<crate::screens::registry::SeerrReply>)> {
    out.into_iter().filter_map(|st| match st.fx { Fx::App(AppFx::SeerrCall { call, reply }) => Some((call, reply)), _ => None }).collect()
}

/// **The three Details-page Seerr settings.** With Seerr connected a film with a TMDB id is asked
/// about once: its recommendations (Seerr recommendations, on by default) become a shelf at the
/// end of the flow, and with Show streaming services (off by default) its services in the chosen
/// country become rows of the metadata table. Switched off, or with Seerr off, the sections stay
/// away and nothing is asked.
#[test]
fn the_seerr_rows_follow_the_details_settings_and_stay_away_without_seerr() {
    use crate::screens::registry::{SeerrCall, SeerrReply};
    use crate::seerr::models::{Card, MediaKind, MediaStatus, Title, WatchProvider, WatchProviders};
    let sid = ServerId::UNSET;
    let film = Detail { sid, rk: "film".into(), kind: "movie".into(), tmdb: "603".into(), ..Default::default() };
    let guard = install(film);
    let tick = ScreenEvent::Tick(Tick { ms: 16, dt_us: 16_667 });
    let shelf = |s: &DetailScreen| { let (secs, n) = s.sections(s.detail(test_store().view())); secs[..n].contains(&8) };

    seerr_connected(false);
    let mut screen = bare(&guard, sid, "film");
    let (_, out) = step(&mut screen, &tick, None);
    assert!(seerr_asks(out).is_empty(), "Seerr off: nothing is asked");
    assert!(!shelf(&screen));

    seerr_connected(true);
    let mut screen = bare(&guard, sid, "film");
    let (_, out) = step(&mut screen, &tick, None);
    let asks = seerr_asks(out);
    assert_eq!(asks.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(),
        [SeerrCall::Recommendations { kind: MediaKind::Movie, tmdb_id: 603 }], "recommendations on, services off: Litefin's defaults");
    assert!(!shelf(&screen), "nothing until the answer lands");
    let card = |id| Card { kind: MediaKind::Movie, tmdb_id: id, title: format!("s{id}"), year: String::new(), poster: None,
        status: MediaStatus::Unknown, jellyfin_id: None };
    asks.into_iter().next().unwrap().1.send(SeerrReply::Cards(Ok(vec![card(1), card(2)]))).unwrap();
    let (_, out) = step(&mut screen, &tick, None);
    assert!(seerr_asks(out).is_empty(), "asked once per item");
    assert!(shelf(&screen), "the shelf joins the flow");
    assert_eq!(screen.seerr_len(), 2);
    screen.prefs.seerr_recommendations_off = true;
    assert!(!shelf(&screen), "switched off, the shelf leaves");

    let mut screen = bare(&guard, sid, "film");
    screen.prefs.watch_providers = true;
    screen.prefs.watch_region = Some("PL".into());
    let (_, out) = step(&mut screen, &tick, None);
    let asks = seerr_asks(out);
    assert_eq!(asks.len(), 2);
    let title = Title { watch_providers: vec![WatchProviders { region: "PL".into(),
        flatrate: vec![WatchProvider { id: 1, name: "sstream".into(), display_priority: 1 }], buy: vec![] }], ..Default::default() };
    for (call, reply) in asks {
        match call {
            SeerrCall::Title { .. } => reply.send(SeerrReply::Title(Ok(title.clone()))).unwrap(),
            _ => reply.send(SeerrReply::Cards(Ok(Vec::new()))).unwrap(),
        }
    }
    step(&mut screen, &tick, None);
    step(&mut screen, &tick, None);
    assert_eq!(screen.about_rows.extra_len(), 1, "the PL services are a table row");
    assert!(!shelf(&screen), "no recommendations, no shelf");
    screen.prefs.watch_region = Some("US".into());
    step(&mut screen, &tick, None);
    assert_eq!(screen.about_rows.extra_len(), 0, "another country's services are not shown");

    seerr_connected(false);
    step(&mut screen, &tick, None);
    assert_eq!(screen.about_rows.extra_len(), 0, "Seerr going away takes its rows");
    clear();
}

/// **Seerr's streaming rows land above the remote without moving it.** They join the About table,
/// which sits above Cast; when they land while the remote rests on Cast, the page carries its
/// scroll by the rows' height, so the focused credit stays where it was drawn.
#[test]
fn seerr_rows_landing_above_the_focus_leave_it_where_it_was_drawn() {
    use crate::screens::registry::{SeerrCall, SeerrReply};
    use crate::seerr::models::{Title, WatchProvider, WatchProviders};
    let sid = ServerId::UNSET;
    let mut film = Detail { sid, rk: "film".into(), kind: "movie".into(), tmdb: "603".into(), ..Default::default() };
    film.cast = (0..4).map(|i| crate::metadata::Cast { tag: format!("Actor {i}"), role: "Role".into(), thumb: String::new(),
        id: i + 1, tag_key: String::new() }).collect();
    let guard = install(film);
    seerr_connected(true);
    let mut screen = bare(&guard, sid, "film");
    screen.prefs.watch_providers = true;
    screen.prefs.watch_region = Some("PL".into());
    let credit = screen.engine_key(cast::elem(0).unwrap()).expect("cast identity");
    let tick = |i: u32| ScreenEvent::Tick(Tick { ms: i * 16, dt_us: 16_667 });
    let (_, out) = step(&mut screen, &tick(1), Some(credit));
    let asks = seerr_asks(out);
    let to = FocusKey { entry: EntryId(7), elem: credit };
    step(&mut screen, &ScreenEvent::FocusMoved { from: None, to, by: By::Dir }, Some(credit));
    for i in 2..240 { step(&mut screen, &tick(i), Some(credit)); }
    let measure = crate::ui::fixture::FixtureMeasure;
    let drawn = |s: &DetailScreen| Focusable::<TestHost>::place(s, &credit, &cx(&measure, Some(credit)), At::Drawn).unwrap().rect.y;
    let before = drawn(&screen);
    assert!(screen.scroll_target > 0.0, "the page scrolled to Cast");
    let title = Title { watch_providers: vec![WatchProviders { region: "PL".into(),
        flatrate: vec![WatchProvider { id: 1, name: "sstream".into(), display_priority: 1 }],
        buy: vec![WatchProvider { id: 2, name: "sbuy".into(), display_priority: 1 }] }], ..Default::default() };
    for (call, reply) in asks {
        let _ = reply.send(match call {
            SeerrCall::Title { .. } => SeerrReply::Title(Ok(title.clone())),
            _ => SeerrReply::Cards(Ok(Vec::new())),
        });
    }
    let target = screen.scroll_target;
    step(&mut screen, &tick(240), Some(credit));
    assert_eq!(screen.about_rows.extra_len(), 2, "Stream and Buy joined the table");
    assert!(screen.scroll_target > target, "the target follows Cast down");
    assert!((drawn(&screen) - before).abs() < 0.5, "the focused credit moved from {before} to {}", drawn(&screen));
    for i in 241..300 { step(&mut screen, &tick(i), Some(credit)); }
    assert!((drawn(&screen) - before).abs() < 0.5, "...and stays there");
    seerr_connected(false);
    clear();
}

/// **Back to a page whose remote was on the Seerr shelf finds the shelf.** A page pushed over this
/// one makes another item the metadata store's current one; while it is away the page has no
/// item, which is not a new item: its Seerr rows wait for it, and are not asked for again.
#[test]
fn the_seerr_shelf_waits_while_another_item_is_current() {
    use crate::screens::registry::SeerrReply;
    use crate::seerr::models::{Card, MediaKind, MediaStatus};
    let sid = ServerId::UNSET;
    let film = Detail { sid, rk: "film".into(), kind: "movie".into(), tmdb: "603".into(), ..Default::default() };
    let guard = install(film.clone());
    seerr_connected(true);
    let mut screen = bare(&guard, sid, "film");
    let tick = ScreenEvent::Tick(Tick { ms: 16, dt_us: 16_667 });
    let (_, out) = step(&mut screen, &tick, None);
    let card = |id| Card { kind: MediaKind::Movie, tmdb_id: id, title: format!("s{id}"), year: String::new(), poster: None,
        status: MediaStatus::Available, jellyfin_id: Some(format!("{id:032x}")) };
    seerr_asks(out).into_iter().next().unwrap().1.send(SeerrReply::Cards(Ok(vec![card(1), card(2)]))).unwrap();
    step(&mut screen, &tick, None);
    assert_eq!(screen.seerr_len(), 2);
    let other = Detail { sid, rk: "other".into(), kind: "movie".into(), tmdb: "604".into(), ..Default::default() };
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(other));
    step(&mut screen, &tick, None);
    crate::metadata::set_current_for_test(test_store().state_mut(), None);
    step(&mut screen, &tick, None);
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(film));
    let (_, out) = step(&mut screen, &tick, None);
    assert!(seerr_asks(out).is_empty(), "the item was asked about already");
    assert_eq!(screen.seerr_len(), 2, "the shelf is still there for focus to come back to");
    seerr_connected(false);
    clear();
}

/// Back from a Seerr shelf card's page reads that title again, so a request filed there shows on
/// the card; the shelf's cards stay where they are.
#[test]
fn back_from_a_seerr_shelf_card_shows_what_its_page_did() {
    use crate::screens::registry::{SeerrCall, SeerrReply};
    use crate::seerr::models::{Card, MediaKind, MediaStatus, Title};
    let sid = ServerId::UNSET;
    let film = Detail { sid, rk: "film".into(), kind: "movie".into(), tmdb: "603".into(), ..Default::default() };
    let guard = install(film);
    seerr_connected(true);
    let mut screen = bare(&guard, sid, "film");
    let tick = ScreenEvent::Tick(Tick { ms: 16, dt_us: 16_667 });
    let (_, out) = step(&mut screen, &tick, None);
    let card = |id| Card { kind: MediaKind::Movie, tmdb_id: id, title: format!("s{id}"), year: String::new(), poster: None,
        status: MediaStatus::Unknown, jellyfin_id: None };
    seerr_asks(out).into_iter().next().unwrap().1.send(SeerrReply::Cards(Ok(vec![card(1), card(2)]))).unwrap();
    step(&mut screen, &tick, None);
    let second = super::seerr::elem(1).unwrap();
    let (_, out) = step(&mut screen, &ScreenEvent::Activate(second), Some(second));
    assert!(out.iter().any(|st| matches!(&st.fx, Fx::App(AppFx::Content(ContentReq::Push(ContentArg::Seerr { tmdb_id: 2, .. }))))));
    let (_, out) = step(&mut screen, &ScreenEvent::Uncover, Some(second));
    let asks = seerr_asks(out);
    assert_eq!(asks.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(), [SeerrCall::Title { kind: MediaKind::Movie, tmdb_id: 2 }]);
    let mut t = Title { tmdb_id: 2, ..Default::default() };
    t.media.status = MediaStatus::Processing;
    asks.into_iter().next().unwrap().1.send(SeerrReply::Title(Ok(t))).unwrap();
    step(&mut screen, &tick, Some(second));
    let cards = screen.seerr.cards(&screen.prefs, true);
    assert_eq!(cards.iter().map(|c| (c.tmdb_id, c.status)).collect::<Vec<_>>(),
        [(1, MediaStatus::Unknown), (2, MediaStatus::Processing)]);
    seerr_connected(false);
    clear();
}

// ---- playback-features slice: Instant Playback's hook

fn prewarms(effects: &[nj_machine::machine::Stamped<TestHost>]) -> Vec<(String, i64)> {
    effects.iter().filter_map(|effect| match &effect.fx {
        Fx::App(AppFx::Content(ContentReq::Prewarm { play: PlayIntent::Item { rk, .. }, resume_ns, .. })) => Some((rk.clone(), *resume_ns)),
        Fx::App(AppFx::Content(ContentReq::Prewarm { play: PlayIntent::Movie(m), resume_ns, .. })) => Some((m.rk.clone(), *resume_ns)),
        _ => None,
    }).collect()
}

fn clears(effects: &[nj_machine::machine::Stamped<TestHost>]) -> Vec<String> {
    effects.iter().filter_map(|effect| match &effect.fx {
        Fx::App(AppFx::Content(ContentReq::PrewarmClear { rk, .. })) => Some(rk.clone()),
        _ => None,
    }).collect()
}

/// A movie page asks once for its Play to be prewarmed, at the resume its Play button would use,
/// once its file is known; a second landing asks nothing more; the background and leaving the page
/// drop it, and a parked page asks for none.
#[test]
fn a_details_page_prewarms_its_play_once_and_drops_it_when_left() {
    let guard = install(Detail {
        sid: ServerId::UNSET,
        rk: "movie".into(),
        kind: "movie".into(),
        title: "Movie".into(),
        part: "/library/parts/movie.mkv".into(),
        resume_ms: 120_000,
        dur_ms: 7_200_000,
        ..Default::default()
    });
    let mut screen = bare(&guard, ServerId::UNSET, "movie");
    let landed = ScreenEvent::StoreChanged(StoreId::Metadata.ord(), 0);
    let (_, effects) = step(&mut screen, &landed, None);
    let asked = prewarms(&effects);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0].0, "movie");
    assert_eq!(asked[0].1, play_resume_ns(false, 120_000, 7_200_000), "the Resume its Play button starts from");
    let (_, effects) = step(&mut screen, &landed, None);
    assert!(prewarms(&effects).is_empty(), "one prewarm per page");
    let (_, effects) = step(&mut screen, &ScreenEvent::Suspend, None);
    assert_eq!(clears(&effects), ["movie"], "the background drops it");
    let (_, effects) = step(&mut screen, &ScreenEvent::Unmount, None);
    assert_eq!(clears(&effects), ["movie"], "leaving drops it");
    clear();
    drop(guard);

    let guard = install(Detail { sid: ServerId::UNSET, rk: "movie".into(), kind: "movie".into(), part: String::new(),
        ..Default::default() });
    let mut screen = bare(&guard, ServerId::UNSET, "movie");
    let (_, effects) = step(&mut screen, &landed, None);
    assert!(prewarms(&effects).is_empty(), "nothing to play yet");
    let (_, effects) = step(&mut screen, &ScreenEvent::Unmount, None);
    assert!(clears(&effects).is_empty(), "nothing was prewarmed");
    let _ = step(&mut screen, &ScreenEvent::Suspend, None);
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(Detail { sid: ServerId::UNSET, rk: "movie".into(),
        kind: "movie".into(), part: "/library/parts/movie.mkv".into(), ..Default::default() }));
    let (_, effects) = step(&mut screen, &landed, None);
    assert!(prewarms(&effects).is_empty(), "none while the app is in the background");
    clear();
}

/// (rk, part, title, context) an item's play intent names.
fn named(play: &PlayIntent) -> (String, String, String, String) {
    match play {
        PlayIntent::Item { rk, part, title, context, .. } => (rk.clone(), part.clone(), title.clone(), context.clone()),
        PlayIntent::Movie(m) => panic!("a show's episode is an item, not {}", m.rk),
    }
}

/// A show page prewarms exactly the Play its hero's Play button then asks for (the item, its
/// file, its resume and its tracks): the season's own record of the hero's episode, not the hero's
/// record of it; the hero's record when the season lacks it; the first playable episode for a
/// show not yet started. A prewarm naming anything else would be thrown away at the press.
#[test]
fn a_show_page_prewarms_the_play_its_hero_starts() {
    let prewarm_then_play = |d: Detail| {
        let guard = install(d);
        let mut screen = bare(&guard, ServerId::UNSET, "show");
        let (_, landed) = step(&mut screen, &ScreenEvent::StoreChanged(StoreId::Metadata.ord(), 0), None);
        let prewarm = landed.iter().find_map(|e| match &e.fx {
            Fx::App(AppFx::Content(ContentReq::Prewarm { play, resume_ns, tracks })) => Some((named(play), *resume_ns, *tracks)),
            _ => None,
        });
        let (_, pressed) = step(&mut screen, &ScreenEvent::Activate(hero::ELEM_PLAY), Some(hero::ELEM_PLAY));
        let play = pressed.iter().find_map(|e| match &e.fx {
            Fx::App(AppFx::Content(ContentReq::Play { play, resume_ns, tracks, .. })) => Some((named(play), *resume_ns, *tracks)),
            _ => None,
        });
        clear();
        drop(guard);
        (prewarm.expect("a prewarm"), play.expect("a Play"))
    };
    let show = || {
        let mut d = detail(ServerId::UNSET, "show");
        d.title = "Show".into();
        for ep in &mut d.episodes {
            ep.part = format!("/parts/{}", ep.rk);
        }
        d
    };

    let mut d = show();
    d.on_deck = Some(crate::metadata::Episode { part: "/parts/hero-record".into(), resume_ms: 30_000, ..episode("e2", 2) });
    d.episodes[1].resume_ms = 20_000;
    let (prewarm, play) = prewarm_then_play(d);
    assert_eq!(prewarm, play);
    assert_eq!((prewarm.0.0.as_str(), prewarm.0.1.as_str()), ("e2", "/parts/e2"), "the season's own record");
    assert_eq!(prewarm.1, play_resume_ns(false, 20_000, 60_000));

    let mut d = show();
    d.on_deck = Some(crate::metadata::Episode { part: "/parts/e5".into(), resume_ms: 30_000, ..episode("e5", 5) });
    let (prewarm, play) = prewarm_then_play(d);
    assert_eq!(prewarm, play);
    assert_eq!(prewarm.0.0, "e5", "the hero's record when the season lacks it");

    let (prewarm, play) = prewarm_then_play(show());
    assert_eq!(prewarm, play);
    assert_eq!(prewarm.0.0, "e1", "a show not yet started: its first playable episode");
}

/// A fresh open refetches the item, and the page prewarms the refetched answer, not the cached copy
/// it replaces: nothing at Enter or while the refetch is in flight, the new resume once it lands.
#[test]
fn a_refetching_page_prewarms_once_the_refetch_has_landed() {
    let guard = nj_base::testlock::serial();
    test_store().run(MetadataCmd::Clear);
    let movie = |resume_ms| Detail {
        sid: ServerId::UNSET,
        rk: "movie".into(),
        kind: "movie".into(),
        title: "Movie".into(),
        part: "/library/parts/movie.mkv".into(),
        resume_ms,
        dur_ms: 7_200_000,
        ..Default::default()
    };
    crate::metadata::set_current_for_test(test_store().state_mut(), Some(movie(120_000)));
    let mut screen = bare(&guard, ServerId::UNSET, "movie");
    let (_, entered) = step(&mut screen, &ScreenEvent::Enter(crate::ui::screen::Enter::Fresh {
        focus: crate::ui::screen::FocusTarget::ContainerGroup(nj_machine::machine::GroupId(0)),
    }), None);
    assert!(prewarms(&entered).is_empty(), "the cached copy is being refetched");
    let landed = ScreenEvent::StoreChanged(StoreId::Metadata.ord(), 0);
    let (_, effects) = step(&mut screen, &landed, None);
    assert!(prewarms(&effects).is_empty(), "the refetch is not admitted yet");
    let generation = crate::metadata::begin_detail_for_test(test_store().adapter_ref(), ServerId::UNSET, "movie");
    let (_, effects) = step(&mut screen, &landed, None);
    assert!(prewarms(&effects).is_empty(), "the refetch is in flight");
    {
        let (state, adapter) = test_store().split_for_test();
        crate::metadata::land_detail_for_test(state, adapter, ServerId::UNSET, "movie", generation, Some(movie(600_000)));
    }
    let (_, effects) = step(&mut screen, &landed, None);
    assert_eq!(prewarms(&effects), [("movie".to_string(), play_resume_ns(false, 600_000, 7_200_000))], "the refetched resume");
    test_store().run(MetadataCmd::Clear);
    clear();
}

// ---- home-layouts slice: Reduce Motion (Large Scrolls) on the page
#[path = "large_scroll_tests.rs"]
mod large_scroll_tests;

// ---- theme-light slice: the details page on a light Theme Mode
#[path = "theme_light_tests.rs"]
mod theme_light_tests;
// ---- end theme-light slice

// ---- sidebar-features slice
/// **Show Button Names Tooltip on the action row**: Floating and Cards keep Play a circle with its
/// name under it; Hidden names nothing, so Play says its word on a pill as Litefin's
/// `.tooltips-disabled .play-btn` does, and the row's focus targets follow the drawn pill.
#[test]
fn hidden_button_names_put_play_on_its_pill() {
    use crate::catalog::session::ui_prefs::ActionTooltips;
    use crate::ui::widgets::ActionNames;
    let d = Detail { kind: "movie".into(), title: "Tears".into(), part: "/p".into(), dur_ms: 120_000, ..Default::default() };
    let guard = install(d);
    let mut screen = bare(&guard, ServerId::UNSET, "movie");
    let measure = crate::ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    let set = screen.hero_set(test_store().view());
    assert!(!set.restart);
    let play_w = |screen: &DetailScreen| Focusable::<TestHost>::place(screen, &hero::ELEM_PLAY, &context, At::SpringTarget).unwrap().rest_rect.w;
    for (pref, names, pill) in [(ActionTooltips::Floating, ActionNames::Floating, false), (ActionTooltips::Cards, ActionNames::Cards, false),
        (ActionTooltips::Hidden, ActionNames::Hidden, true)] {
        screen.prefs.action_tooltips = pref;
        assert_eq!((screen.action_names(), screen.play_pill(set)), (names, pill), "{pref:?}");
        let w = play_w(&screen);
        assert_eq!(w > hero::CD * 1.2, pill, "{pref:?}: Play is {w} wide, its focus pop included");
        // the pill is sized for the word drawn in it, Play, not Resume
        let want = hero::hero_pill_w(&measure, pill, false) * hero::ctl_peak(hero::HeroCtl::Play);
        assert!((w - want).abs() < 0.01, "{pref:?}: Play is {w} wide, its word's pill {want}");
        if pill {
            assert!(hero::hero_pill_w(&measure, true, false) < hero::hero_pill_w(&measure, true, true), "Play is the shorter word here");
        }
    }
    // Litefin's row is 20 above the text under it with no name, 44 with one
    let d = test_store().view().current().expect("the installed item");
    screen.prefs.action_tooltips = ActionTooltips::Hidden;
    let unnamed = screen.compute_hero_chain(Some(d), &measure);
    screen.prefs.action_tooltips = ActionTooltips::Floating;
    let named = screen.compute_hero_chain(Some(d), &measure);
    assert_eq!((named.btn_y, named.overview_y - unnamed.overview_y), (unnamed.btn_y, 24.0), "Hidden lifts the text under the row 24");
}
// ---- end sidebar-features slice

/// player-extras slice: **Ghost Mode on the details page.** The disc is on the actions row by
/// default (Litefin's Hide Ghost Mode Button is off) and off it with the switch on; its press plays
/// what Play plays, from its start, as a Ghost Mode play, while Play stays an ordinary one.
#[test]
fn the_ghost_disc_plays_from_the_start_as_a_ghost() {
    let _guard = install(Detail {
        sid: ServerId::UNSET,
        rk: "movie".into(),
        kind: "movie".into(),
        title: "Movie".into(),
        part: "/library/parts/movie".into(),
        resume_ms: 600_000,
        dur_ms: 6_000_000,
        ..Default::default()
    });
    let mut screen = bare(&_guard, ServerId::UNSET, "movie");
    let set = screen.hero_set(test_store().view());
    assert!(set.ghost && set.restart, "the fixture: a resumable film");
    let pressed = |screen: &mut DetailScreen, elem: u32| {
        let (_, effects) = step(screen, &ScreenEvent::Activate(elem), Some(elem));
        effects.iter().find_map(|e| match &e.fx {
            Fx::App(AppFx::Content(ContentReq::Play { resume_ns, ghost, .. })) => Some((*resume_ns, *ghost)),
            _ => None,
        })
    };
    assert_eq!(pressed(&mut screen, hero::ELEM_GHOST), Some((0, true)), "from the start, telling the server nothing");
    let play = pressed(&mut screen, hero::ELEM_PLAY).expect("Play plays");
    assert!(play.0 > 0 && !play.1, "Play resumes, and is no ghost: {play:?}");
    screen.prefs.hide_ghost_mode = true;
    assert!(!screen.hero_set(test_store().view()).ghost, "Hide Ghost Mode Button takes it off the row");
    clear();
}

/// followups slice: with Include Current Episode on, More From This Season opens on the open
/// episode, centred as Litefin's `VirtualCardRow` seats its `currentIndex` at render; the seat is
/// the row's first scroll only, so once the viewer has moved along it the row holds where they
/// left it. Off, the open episode is not in the row and it opens on its first card, as before.
#[test]
fn more_from_this_season_opens_on_the_open_episode() {
    use crate::ui::card_row::tile_centre_x;
    let sty = season_rows::style();
    let pitch = sty.w + sty.gap;
    let tick = |screen: &mut DetailScreen, frame: &mut u32, focus: Option<u32>| {
        *frame += 1;
        step(screen, &ScreenEvent::Tick(nj_machine::machine::Tick { ms: *frame * 17, dt_us: 16_667 }), focus);
    };
    for include in [false, true] {
        let page = Detail { sid: ServerId::UNSET, rk: "e9".into(), kind: "episode".into(), season: 1,
            season_episodes: (1..=12).map(|n| episode(&format!("e{n}"), n)).collect(), ..Default::default() };
        let guard = install(page);
        let mut screen = bare(&guard, ServerId::UNSET, "e9");
        screen.prefs.include_current_episode = include;
        let mut frame = 0;
        tick(&mut screen, &mut frame, None);
        if !include {
            assert_eq!(screen.more.scroll_x(), 0.0, "off: the row opens on its first card");
        } else {
            // the open episode, the season's ninth, is the row's card 8
            let centre = tile_centre_x(8, sty.margin_x, pitch, sty.w, screen.more.scroll_x());
            assert!((centre - crate::ui::consts::SCR_W * 0.5).abs() < 0.5, "on: the open episode is centred ({centre})");
            // the viewer walks to the first card and leaves the row: it is not seated again
            for _ in 0..240 { tick(&mut screen, &mut frame, season_rows::more_elem(0)); }
            let left = screen.more.scroll_x();
            assert!(left < pitch, "premise: the row followed the viewer to its first card ({left})");
            for _ in 0..60 { tick(&mut screen, &mut frame, None); }
            assert_eq!(screen.more.scroll_x(), left, "the row holds where the viewer left it");
        }
        clear();
        drop(guard);
    }
}

// ---- content-edge slice
mod content_edge {
    use super::*;
    use crate::catalog::session::ui_prefs::DetailsLayout;
    use crate::ui::detail_layout as lay;
    use nj_machine::machine::{Delivery, Fx};

    fn tick(screen: &mut DetailScreen, frame: &mut u32, focus: Option<u32>) -> Vec<nj_machine::machine::Stamped<TestHost>> {
        *frame += 1;
        step(screen, &ScreenEvent::Tick(nj_machine::machine::Tick { ms: *frame * 17, dt_us: 16_667 }), focus).1
    }

    /// With the rail hidden the details page starts at the screen's edge plus its 60, in a poster
    /// layout and a backdrop one: Poster Left's poster at 60 and its column 40 past it, Backdrop
    /// Left's column at 60, both to the same right edge; the episode list under them on that line.
    #[test]
    fn the_details_page_starts_at_the_hidden_edge_in_both_layouts() {
        let guard = install(detail(ServerId::UNSET, "show"));
        let measure = crate::ui::fixture::FixtureMeasure;
        let _edge = crate::ui::consts::wear_edge_for_test(true);
        let _flat = crate::ui::card_row::no_card_scaling_for_test(); // the cards at rest, no pop
        for (pref, poster, column) in [(DetailsLayout::PosterLeft, Some(60.0), (520.0, lay::INFO_R)),
            (DetailsLayout::BackdropLeft, None, (60.0, lay::INFO_R))] {
            let mut screen = bare(&guard, ServerId::UNSET, "show");
            screen.prefs.details_layout = pref;
            let chain = screen.hero_chain(&measure, test_store().view());
            assert_eq!((chain.info_x, chain.info_r), column, "{pref:?}: the column");
            assert_eq!(chain.layout.poster(630.0).map(|r| r.x), poster, "{pref:?}: the poster");
            let ep = screen.engine_key(episodes::elem(0, episodes::Row::Still).unwrap()).unwrap();
            let rest = Focusable::<TestHost>::place(&screen, &ep, &cx(&measure, None), At::SpringTarget).unwrap().rest_rect;
            assert_eq!(rest.x, 60.0, "{pref:?}: the episode list on the split's line");
        }
        clear();
    }

    /// Moving the content edge under a details page keeps focus on its card (the page reseats
    /// nothing) and holds the card's row where it stood on screen while the page re-lays round it:
    /// the split's top moves with the page's width, and the scroll moves with it.
    #[test]
    fn an_edge_change_keeps_focus_and_holds_the_focused_row_still() {
        let guard = install(detail(ServerId::UNSET, "show"));
        let measure = crate::ui::fixture::FixtureMeasure;
        let _shown = crate::ui::consts::wear_edge_for_test(false);
        let _flat = crate::ui::card_row::no_card_scaling_for_test(); // the cards at rest, no pop
        let mut screen = bare(&guard, ServerId::UNSET, "show");
        let local = episodes::elem(1, episodes::Row::Still).unwrap();
        let mut frame = 0;
        step(&mut screen, &ScreenEvent::FocusMoved { from: None, to: FocusKey { entry: EntryId(7), elem: local }, by: By::Dir },
            Some(local));
        for _ in 0..240 { tick(&mut screen, &mut frame, Some(local)); }
        let ep = screen.engine_key(local).unwrap();
        let at = |s: &DetailScreen| Focusable::<TestHost>::place(s, &ep, &cx(&measure, Some(ep)), At::Drawn).unwrap().rest_rect;
        let before = (at(&screen), screen.scroll_target);
        assert!(before.1 > 0.0, "the page scrolled to its episodes");
        let _hidden = crate::ui::consts::wear_edge_for_test(true);
        let out = tick(&mut screen, &mut frame, Some(local));
        assert!(!out.iter().any(|e| matches!(&e.fx, Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(_))))), "nothing reseats");
        let after = at(&screen);
        assert_eq!(after.x, before.0.x - 100.0, "the card follows the edge");
        assert!((after.y - before.0.y).abs() < 0.01, "and its row holds still ({} -> {})", before.0.y, after.y);
        assert!((screen.scroll_target - before.1 - (lay::split_top() - 0.05 * (crate::ui::consts::SCR_W - 100.0))).abs() < 0.01,
            "the scroll moved with the split's top");
        clear();
    }

    /// The season strip is laid from the content edge as the rows under it are: after an edge
    /// change its first pill's frame still starts on the rows' line, the focused pill's pointer box
    /// is where it is drawn, and the focus capsule moves with the pills instead of gliding across.
    #[test]
    fn the_season_strip_follows_the_edge_with_its_capsule_and_pointer_box() {
        let guard = install(detail(ServerId::UNSET, "show"));
        let measure = crate::ui::fixture::FixtureMeasure;
        let _shown = crate::ui::consts::wear_edge_for_test(false);
        let mut screen = bare(&guard, ServerId::UNSET, "show");
        let pill = season::elem(1).unwrap();
        let mut frame = 0;
        step(&mut screen, &ScreenEvent::FocusMoved { from: None, to: FocusKey { entry: EntryId(7), elem: pill }, by: By::Dir },
            Some(pill));
        for _ in 0..120 { tick(&mut screen, &mut frame, Some(pill)); }
        let first = |s: &DetailScreen| s.season_metrics.rect(0, 0.0, 0.0).unwrap().x;
        let span = |s: &DetailScreen| crate::ui::widgets::strip_span(s.season_metrics.lays(), 1, season::ROW_H).unwrap();
        let drawn = |s: &DetailScreen| {
            let key = s.engine_key(pill).unwrap();
            Focusable::<TestHost>::place(s, &key, &cx(&measure, Some(key)), At::Drawn).unwrap().rest_rect.cx()
        };
        assert_eq!(first(&screen), section::row_x(), "the first pill on the rows' line");
        let before = span(&screen);
        assert!((screen.tabs.focus_span().0 - before.0).abs() < 0.01, "the capsule rests on the focused pill");
        let _hidden = crate::ui::consts::wear_edge_for_test(true);
        tick(&mut screen, &mut frame, Some(pill));
        assert_eq!((first(&screen), section::row_x()), (60.0, 60.0), "laid again from the new edge");
        let after = span(&screen);
        assert!((after.0 - (before.0 - 100.0)).abs() < 0.01, "the pill moved with the edge ({} -> {})", before.0, after.0);
        assert!((screen.tabs.focus_span().0 - after.0).abs() < 0.01, "the capsule moved with it, no glide");
        assert!((drawn(&screen) - (after.0 + after.1 * 0.5 - screen.tab_scroll.pos)).abs() < 0.01,
            "the pointer box is where the pill is drawn");
        clear();
    }
}
// ---- end content-edge slice
