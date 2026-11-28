//! osd-features slice: the player's Back arrow, Combine Navigation Buttons, Hover Trickplay,
//! Confirm seeking with OK, Pause playback while scrubbing and Reset seek speed on direction
//! change (`docs/litefin-settings.md` 6 and 7), driven through `PlayerScreen::step`.
//!
//! Every case holds `testlock::serial()` and a scratch session: the screen reads the crate-global
//! playback state and the session's settings on its input path (`step_ladder_tests`' module doc).
use super::*;
use crate::catalog::session::{ui_prefs, OsdButtonsLocation, TempSession, UiPrefs};
use crate::screens::player::overlay_tests::TestHost;
use crate::screens::registry::AppFx;
use crate::ui::consts::{SDLK_DOWN, SDLK_LEFT, SDLK_RETURN, SDLK_RIGHT, SDLK_UP, WCODE_BACK, WCODE_PLAYPAUSE};
use crate::ui::fixture::FixtureMeasure;
use nj_machine::machine::{InputEvent, InputOwner, MachineId, Source, Tick};

const ENTRY: EntryId = EntryId(9);
const INST: InstanceId = InstanceId(3);
const DUR: i64 = 100_000_000_000;
const S: i64 = 1_000_000_000;

fn cx() -> Cx<'static, TestHost> {
    Cx { views: (), tick: Tick::default(), measure: &FixtureMeasure, focus: Default::default(), press: Default::default(),
        owner: InputOwner::Entry(ENTRY) }
}

/// The playback globals these cases read, restored on the way out.
struct Fixture(i64, i64, bool, u8, bool);
impl Fixture {
    fn new(paused: bool) -> Self {
        use std::sync::atomic::Ordering::Relaxed;
        let was = Fixture(crate::player::SHARED.duration_ns.load(Relaxed), crate::player::SHARED.playpos_ns.load(Relaxed),
            crate::player::TX.paused.load(Relaxed), crate::player::swap_state_for_test(crate::player::PlaybackState::Playing),
            crate::player::SHARED.seeking.swap(false, Relaxed));
        crate::player::SHARED.duration_ns.store(DUR, Relaxed);
        crate::player::SHARED.playpos_ns.store(0, Relaxed);
        crate::player::TX.paused.store(paused, Relaxed);
        was
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        use std::sync::atomic::Ordering::Relaxed;
        crate::player::SHARED.duration_ns.store(self.0, Relaxed);
        crate::player::SHARED.playpos_ns.store(self.1, Relaxed);
        crate::player::TX.paused.store(self.2, Relaxed);
        crate::player::restore_state_for_test(self.3);
        crate::player::SHARED.seeking.store(self.4, Relaxed);
    }
}

fn prefs(edit: impl FnOnce(&mut UiPrefs)) {
    assert!(ui_prefs::save(edit));
}

/// The transport on screen, the ring on `focus`.
fn page_at(focus: i32, now: u32) -> PlayerScreen {
    let mut page = PlayerScreen::new(ENTRY);
    page.hud.visible_at_press = true;
    page.hud.nav = input::HudNav { focus, btn: player_hud::BTN_PLAY };
    page.hud.extend(now, input::HUD_LINGER_MS);
    page
}

fn run(page: &mut PlayerScreen, ev: ScreenEvent<TestHost>) -> Vec<PlayerReq> {
    let mut out = Vec::new();
    let mut present = nj_machine::present::Present::new();
    page.step(&ev, &cx(), &mut Effects::new(&mut out, MachineId::Instance(INST), &mut present));
    out.into_iter().filter_map(|e| match e.fx { Fx::App(AppFx::Player(req)) => Some(req), _ => None }).collect()
}

fn key_w(page: &mut PlayerScreen, sym: u32, wcode: u32, edge: Edge, ms: u32) -> Vec<PlayerReq> {
    run(page, ScreenEvent::Input(InputEvent {
        kind: InputKind::Key { key: nj_machine::machine::Key::Other, sym, wcode, edge, at_edge: false },
        at: Tick { ms, dt_us: 0 },
        source: Source::Sdl,
    }))
}

fn key(page: &mut PlayerScreen, sym: u32, edge: Edge, ms: u32) -> Vec<PlayerReq> {
    key_w(page, sym, 0, edge, ms)
}

/// A press and its release.
fn tap(page: &mut PlayerScreen, sym: u32, ms: u32) -> Vec<PlayerReq> {
    let mut reqs = key(page, sym, Edge::Down, ms);
    reqs.extend(key(page, sym, Edge::Up, ms + 50));
    reqs
}

fn back(page: &mut PlayerScreen, ms: u32) -> Vec<PlayerReq> {
    key_w(page, 0, WCODE_BACK, Edge::Down, ms)
}

fn tick(page: &mut PlayerScreen, ms: u32) -> Vec<PlayerReq> {
    run(page, ScreenEvent::Tick(Tick { ms, dt_us: 16_000 }))
}

fn pointer(page: &mut PlayerScreen, kind: InputKind<u32>, ms: u32) -> Vec<PlayerReq> {
    run(page, ScreenEvent::Input(InputEvent { kind, at: Tick { ms, dt_us: 0 }, source: Source::Sdl }))
}

fn seeks(reqs: &[PlayerReq]) -> Vec<PlayerReq> {
    reqs.iter().filter(|r| matches!(r, PlayerReq::SeekTo(_) | PlayerReq::CommitSeek(_))).cloned().collect()
}

fn transports(reqs: &[PlayerReq]) -> Vec<PlayerReq> {
    reqs.iter().filter(|r| matches!(r, PlayerReq::Transport(_))).cloned().collect()
}

/// What the engine makes of the screen's play and pause asks, for the cases whose next frame must
/// read the film's state they leave: `TX.paused` follows each, and a `SeekTo` resumes.
fn engine(reqs: Vec<PlayerReq>) -> Vec<PlayerReq> {
    use std::sync::atomic::Ordering::Relaxed;
    let paused = &crate::player::TX.paused;
    for r in &reqs {
        match r {
            PlayerReq::Transport(play) => paused.store(play.map_or(!paused.load(Relaxed), |p| !p), Relaxed),
            PlayerReq::SeekTo(_) => paused.store(false, Relaxed),
            _ => {}
        }
    }
    reqs
}

fn is_paused() -> bool {
    crate::player::TX.paused.load(std::sync::atomic::Ordering::Relaxed)
}

/// Hide Back Button off: the arrow is a stop over the controls row (over the seek bar under Below);
/// OK on it and a click on it leave the player as BACK does. On (the default), UP from the row
/// hides the transport as it always did.
#[test]
fn the_back_arrow_is_a_focus_stop_that_leaves_as_back_does() {
    let _g = nj_base::testlock::serial();
    let _f = Fixture::new(false);
    let _session = TempSession::new("osd-features-back");
    let mut page = page_at(1, 1_000);
    key(&mut page, SDLK_UP, Edge::Down, 1_000);
    assert!(page.hud.dismissed && page.hud.nav.focus == 0, "the default: UP from the row hides");
    prefs(|p| p.osd_show_back = true);
    let mut page = page_at(1, 1_000);
    key(&mut page, SDLK_UP, Edge::Down, 1_000);
    assert_eq!(page.hud.nav.focus, player_hud::FOCUS_BACK, "UP from the row reaches the arrow");
    assert!(!page.hud.dismissed);
    assert!(tap(&mut page, SDLK_RIGHT, 1_100).is_empty() && page.scrub.ns < 0, "LEFT/RIGHT on the arrow move nothing");
    assert_eq!(key(&mut page, SDLK_RETURN, Edge::Down, 1_200), [PlayerReq::Exit], "OK leaves as BACK does");
    key(&mut page, SDLK_DOWN, Edge::Down, 1_300);
    assert_eq!((page.hud.nav.focus, page.hud.nav.btn), (1, player_hud::BTN_PLAY), "DOWN from the arrow: the row's primary");
    let out = pointer(&mut page, InputKind::Click { x: 0.0, y: 0.0, hit: Some(player_hud::ELEM_BACK) }, 1_400);
    assert_eq!(out, [PlayerReq::Exit], "a click on it leaves too");
    let mut groups = Vec::new();
    Focusable::<TestHost>::groups(&page, &cx(), &mut groups);
    assert!(groups.iter().any(|g| g.id == GROUP_BACK && g.extent == player_hud::back_rect()), "a stop for the pointer");
    assert_eq!(Focusable::<TestHost>::group_of(&page, &player_hud::ELEM_BACK, &cx()), Some(GROUP_BACK));
    // Below: the bar sits over the row, so the arrow is UP from the bar
    prefs(|p| p.osd_buttons_location = OsdButtonsLocation::Below);
    let mut page = page_at(1, 1_000);
    key(&mut page, SDLK_UP, Edge::Down, 1_000);
    assert_eq!(page.hud.nav.focus, 0, "below: UP from the row is the seek bar");
    key(&mut page, SDLK_UP, Edge::Down, 1_100);
    assert_eq!(page.hud.nav.focus, player_hud::FOCUS_BACK);
    key(&mut page, SDLK_DOWN, Edge::Down, 1_200);
    key(&mut page, SDLK_DOWN, Edge::Down, 1_300);
    assert_eq!(page.hud.nav.focus, 1, "DOWN, DOWN: the bar, then the row under it");
}

/// Combine Navigation Buttons: one press of forward skips, two jump a chapter, three an item, each
/// performed once its window has closed; a press after the window starts a new count. Every press
/// still dips the control. Off, forward is a plain skip performed by the row as before.
#[test]
fn combined_navigation_counts_presses_within_its_window() {
    let _g = nj_base::testlock::serial();
    let _f = Fixture::new(false);
    let _session = TempSession::new("osd-features-combined");
    let controls = player_hud::Controls { chapters: true, previous: true, next: true, combined: true,
        ..player_hud::Controls::NONE };
    let count = |btn: i32, presses: &[u32]| {
        let mut page = page_at(1, 1_000);
        page.slot = ControlSlot::Discs(controls);
        page.hud.nav.btn = btn;
        for &at in presses {
            assert_eq!(key(&mut page, SDLK_RETURN, Edge::Down, at), [PlayerReq::ArmControlRow], "each press dips");
        }
        let last = *presses.last().unwrap();
        let early = tick(&mut page, last + input::PRESS_WINDOW_MS - 1);
        assert!(!early.iter().any(|r| matches!(r, PlayerReq::RowAction(_))), "nothing while the window is open");
        let due: Vec<_> = tick(&mut page, last + input::PRESS_WINDOW_MS).into_iter()
            .filter(|r| matches!(r, PlayerReq::RowAction(_))).collect();
        assert!(tick(&mut page, last + 2 * input::PRESS_WINDOW_MS).iter().all(|r| !matches!(r, PlayerReq::RowAction(_))), "once");
        due
    };
    use player_hud::{BTN_FORWARD, BTN_NEXT, BTN_NEXT_CHAPTER, BTN_PREV_CHAPTER, BTN_REWIND};
    assert_eq!(count(BTN_FORWARD, &[1_000]), [PlayerReq::RowAction(BTN_FORWARD)], "one press skips");
    assert_eq!(count(BTN_FORWARD, &[1_000, 1_200]), [PlayerReq::RowAction(BTN_NEXT_CHAPTER)], "two jump a chapter");
    assert_eq!(count(BTN_FORWARD, &[1_000, 1_200, 1_400]), [PlayerReq::RowAction(BTN_NEXT)], "three an item");
    assert_eq!(count(BTN_REWIND, &[1_000, 1_300]), [PlayerReq::RowAction(BTN_PREV_CHAPTER)]);
    // the window expiring between two presses: two skips, not a chapter
    let mut page = page_at(1, 1_000);
    page.slot = ControlSlot::Discs(controls);
    page.hud.nav.btn = BTN_FORWARD;
    key(&mut page, SDLK_RETURN, Edge::Down, 1_000);
    let first = tick(&mut page, 1_000 + input::PRESS_WINDOW_MS);
    page.hud.extend(2_000, input::HUD_LINGER_MS);
    key(&mut page, SDLK_RETURN, Edge::Down, 2_000);
    let second = tick(&mut page, 2_000 + input::PRESS_WINDOW_MS);
    assert!(first.contains(&PlayerReq::RowAction(BTN_FORWARD)) && second.contains(&PlayerReq::RowAction(BTN_FORWARD)));
    // off: the row performs the press itself and nothing is counted
    let mut page = page_at(1, 1_000);
    page.slot = ControlSlot::Discs(player_hud::Controls { combined: false, ..controls });
    page.hud.nav.btn = BTN_FORWARD;
    assert_eq!(key(&mut page, SDLK_RETURN, Edge::Down, 1_000), [PlayerReq::ArmControlRow]);
    assert!(tick(&mut page, 2_000).iter().all(|r| !matches!(r, PlayerReq::RowAction(_))));
}

/// Hover Trickplay: a pointer resting on the seek bar puts the tooltip at its time and seeks
/// nothing; off the bar, with the setting off or once the transport has gone, there is none.
#[test]
fn hover_trickplay_shows_the_pointer_time_and_seeks_nothing() {
    let _g = nj_base::testlock::serial();
    let _f = Fixture::new(false);
    let _session = TempSession::new("osd-features-hover");
    let on_bar = |frac: f32| { let t = player_hud::seek_track(); (t.x + t.w * frac, t.cy()) };
    let hover = |page: &mut PlayerScreen, (x, y): (f32, f32), ms| pointer(page, InputKind::Pointer { x, y, hit: None }, ms);
    let mut page = page_at(0, 1_000);
    assert!(hover(&mut page, on_bar(0.5), 1_000).is_empty());
    assert_eq!(page.hover_ns, None, "off by default");
    prefs(|p| p.hover_trickplay = true);
    let out = hover(&mut page, on_bar(0.5), 1_100);
    assert!(seeks(&out).is_empty() && out.is_empty(), "nothing is asked of the player: {out:?}");
    assert_eq!(page.hover_ns, Some(DUR / 2), "the tooltip's time is the pointer's");
    assert_eq!(page.scrub.ns, -1, "no preview, no scrub");
    hover(&mut page, (on_bar(0.5).0, 300.0), 1_200);
    assert_eq!(page.hover_ns, None, "off the bar");
    hover(&mut page, on_bar(0.25), 1_300);
    assert_eq!(page.hover_ns, Some(DUR / 4));
    let out = tick(&mut page, 1_400);
    assert!(seeks(&out).is_empty() && transports(&out).is_empty(), "a hover pauses nothing either: {out:?}");
    assert!(page.hover_ns.is_some(), "it holds while the transport is up");
    assert!(page.preview_wanted(true), "and so does the trickplay still its tooltip asked for, frame after frame");
    hover(&mut page, (on_bar(0.25).0, 300.0), 1_450);
    assert!(!page.preview_wanted(true), "off the bar the still is released");
    hover(&mut page, on_bar(0.25), 1_460);
    key(&mut page, SDLK_UP, Edge::Down, 1_470);
    assert_eq!(page.hover_ns, None, "a key press puts the pointer down, and its tooltip with it");
    hover(&mut page, on_bar(0.25), 1_500);
    tick(&mut page, 1_500 + input::HUD_LINGER_MS + 1);
    assert_eq!(page.hover_ns, None, "the transport left, and the tooltip with it");
}

/// OSD Buttons Location Below drops the controls under the seek bar, but a Skip or Up Next
/// stand-in is still drawn over the seek row, so UP and DOWN walk it as they do above.
#[test]
fn a_stand_in_is_walked_over_the_seek_bar_under_below() {
    use crate::metadata::{Marker, MarkerKind};
    let _g = nj_base::testlock::serial();
    let _f = Fixture::new(false);
    let _session = TempSession::new("osd-features-below-stand-in");
    prefs(|p| p.osd_buttons_location = OsdButtonsLocation::Below);
    let marker = Marker { kind: MarkerKind::Intro, start_ms: 1_000, end_ms: 2_000, final_seg: false };
    let skip = player_hud::slot_for(Some(marker), false, crate::route::NextEpisodeMode::Countdown);
    let ControlSlot::Skip(pr) = skip else { panic!("an intro offers its Skip pill") };
    let pill = crate::appkit::skip_pill::rect(pr, &FixtureMeasure);
    assert!(pill.y + pill.h <= player_hud::seek_track().y, "the pill is drawn over the seek row");
    let mut page = page_at(0, 1_000);
    page.slot = skip;
    key(&mut page, SDLK_UP, Edge::Down, 1_000);
    assert_eq!(page.hud.nav.focus, 1, "UP from the bar reaches the pill over it");
    key(&mut page, SDLK_DOWN, Edge::Down, 1_100);
    assert_eq!(page.hud.nav.focus, 0, "DOWN from the pill is the bar under it");
    key(&mut page, SDLK_UP, Edge::Down, 1_200);
    key(&mut page, SDLK_UP, Edge::Down, 1_300);
    assert!(page.hud.dismissed, "UP from the pill hides the transport");
    // the controls themselves sit under the bar: UP from the bar hides
    let mut page = page_at(0, 1_000);
    key(&mut page, SDLK_UP, Edge::Down, 1_000);
    assert!(page.hud.dismissed && page.hud.nav.focus == 0);
}

/// Confirm seeking with OK: a scrub's preview outlives the gesture and the debounce, adds up
/// across presses, and only OK commits it; BACK, the transport hiding and the ring leaving the
/// bar each cancel it with no seek. BACK on a cancelled preview is BACK again.
#[test]
fn confirm_seeking_with_ok_holds_the_preview_until_ok() {
    let _g = nj_base::testlock::serial();
    let _f = Fixture::new(false);
    let _session = TempSession::new("osd-features-confirm");
    prefs(|p| { p.confirm_seek_ok = true; p.scrub_pause_off = true; });
    let _i = player_hud::SkipIntervalGuard::set(crate::catalog::session::SkipInterval::Seconds10);
    let mut page = page_at(0, 1_000);
    assert!(seeks(&tap(&mut page, SDLK_RIGHT, 1_000)).is_empty());
    assert!(seeks(&tick(&mut page, 1_000 + player_hud::TAP_COMMIT_MS + 100)).is_empty(), "the debounce commits nothing");
    assert_eq!((page.scrub.ns, page.scrub.awaiting_ok), (10 * S, true));
    tap(&mut page, SDLK_RIGHT, 1_700);
    assert_eq!(page.scrub.ns, 20 * S, "the next press adds to the waiting preview");
    assert_eq!(key(&mut page, SDLK_RETURN, Edge::Down, 1_800), [PlayerReq::CommitSeek(20 * S)], "OK commits it, once");
    assert_eq!((page.scrub.ns, page.scrub.awaiting_ok), (-1, false));
    // BACK cancels the preview and stays in the player; the next BACK leaves
    tap(&mut page, SDLK_RIGHT, 2_000);
    assert!(back(&mut page, 2_100).is_empty(), "BACK spent on the preview");
    assert_eq!(page.scrub.ns, -1);
    assert!(seeks(&tick(&mut page, 3_000)).is_empty());
    assert_eq!(back(&mut page, 3_100), [PlayerReq::Exit]);
    // the ring leaving the bar
    let mut page = page_at(0, 1_000);
    tap(&mut page, SDLK_RIGHT, 1_000);
    key(&mut page, SDLK_UP, Edge::Down, 1_100);
    assert_eq!((page.hud.nav.focus, page.scrub.ns), (1, -1));
    assert!(seeks(&tick(&mut page, 2_000)).is_empty());
    // the transport hiding
    let mut page = page_at(0, 1_000);
    tap(&mut page, SDLK_RIGHT, 1_000);
    assert!(seeks(&tick(&mut page, 1_050 + input::HUD_LINGER_MS + 1)).is_empty());
    assert_eq!((page.scrub.ns, page.scrub.awaiting_ok), (-1, false), "the hidden HUD took the preview with it");
    // a held scrub waits too, through its release and the lost-keyup net
    let mut page = page_at(0, 1_000);
    key(&mut page, SDLK_RIGHT, Edge::Down, 1_000);
    for t in (1_050..2_000).step_by(50) {
        key(&mut page, SDLK_RIGHT, Edge::Repeat, t);
        tick(&mut page, t);
    }
    assert!(seeks(&tick(&mut page, 2_500)).is_empty(), "the lost keyup ends the hold, commits nothing");
    assert!(page.scrub.awaiting_ok && page.scrub.ns > 10 * S, "the travelled preview waits: {}", page.scrub.ns);
    assert!(key(&mut page, SDLK_RETURN, Edge::Down, 2_600).iter().any(|r| matches!(r, PlayerReq::CommitSeek(_))));
}

/// Pause playback while scrubbing (on by default): the first frame of a scrub pauses the film,
/// once; the commit is the seek that plays it again once it lands (`SeekTo`, whose resume rides
/// the seek whatever it finds), so the scrub owes nothing afterwards; a scrub that ends without a
/// seek gives the Play back, once. A film the viewer paused stays theirs, and so does a pause or
/// play they press mid-scrub.
#[test]
fn pause_while_scrubbing_pauses_once_and_gives_play_back_once() {
    let _g = nj_base::testlock::serial();
    let _session = TempSession::new("osd-features-pause");
    let _i = player_hud::SkipIntervalGuard::set(crate::catalog::session::SkipInterval::Seconds10);
    {
        let _f = Fixture::new(false);
        let mut page = page_at(0, 1_000);
        let mut all = key(&mut page, SDLK_RIGHT, Edge::Down, 1_000);
        all.extend(tick(&mut page, 1_010));
        assert_eq!(transports(&all), [PlayerReq::Transport(Some(false))], "the scrub paused the film");
        all.extend(key(&mut page, SDLK_RIGHT, Edge::Up, 1_050));
        all.extend(tick(&mut page, 1_020));
        all.extend(tick(&mut page, 1_050 + player_hud::TAP_COMMIT_MS + 10));
        all.extend(tick(&mut page, 3_000));
        assert_eq!(transports(&all), [PlayerReq::Transport(Some(false))], "paused once, no stray Play");
        assert_eq!(seeks(&all), [PlayerReq::SeekTo(10 * S)], "the commit seeks and plays once it lands");
        assert!(!page.scrub_hold, "nothing owed once the seek is asked for");
    }
    {
        // cancelled: the Play comes back, once, and there is no seek
        let _f = Fixture::new(false);
        prefs(|p| p.confirm_seek_ok = true);
        let mut page = page_at(0, 1_000);
        let mut all = tap(&mut page, SDLK_RIGHT, 1_000);
        all.extend(tick(&mut page, 1_100));
        all.extend(back(&mut page, 1_200));
        all.extend(tick(&mut page, 1_300));
        all.extend(tick(&mut page, 1_400));
        assert_eq!(transports(&all), [PlayerReq::Transport(Some(false)), PlayerReq::Transport(Some(true))]);
        assert!(seeks(&all).is_empty());
        // a reload under the scrub (the preview retired by `transport_reset`): never left paused
        let mut page = page_at(0, 1_000);
        tap(&mut page, SDLK_RIGHT, 1_000);
        assert_eq!(transports(&tick(&mut page, 1_100)), [PlayerReq::Transport(Some(false))]);
        page.transport_reset(true);
        assert_eq!(transports(&tick(&mut page, 1_200)), [PlayerReq::Transport(Some(true))]);
        prefs(|p| p.confirm_seek_ok = false);
    }
    {
        // the viewer's own pause stays: nothing asked, and the commit holds it
        let _f = Fixture::new(true);
        let mut page = page_at(0, 1_000);
        let mut all = tap(&mut page, SDLK_RIGHT, 1_000);
        all.extend(tick(&mut page, 2_000));
        assert!(transports(&all).is_empty());
        assert_eq!(seeks(&all), [PlayerReq::CommitSeek(10 * S)]);
    }
    {
        // a Play/Pause pressed mid-scrub is the viewer's: the scrub owes nothing after it
        let _f = Fixture::new(false);
        let mut page = page_at(0, 1_000);
        let mut all = key(&mut page, SDLK_RIGHT, Edge::Down, 1_000);
        all.extend(tick(&mut page, 1_010));
        all.extend(key_w(&mut page, 0, WCODE_PLAYPAUSE, Edge::Down, 1_020));
        all.extend(key(&mut page, SDLK_RIGHT, Edge::Up, 1_050));
        all.extend(tick(&mut page, 2_000));
        assert_eq!(transports(&all), [PlayerReq::Transport(Some(false)), PlayerReq::Transport(None)]);
        assert!(seeks(&all).iter().all(|r| matches!(r, PlayerReq::CommitSeek(_))), "{all:?}");
    }
    {
        // a pointer's drag pauses the same way, and its release is the seek that plays again
        let _f = Fixture::new(false);
        let mut page = page_at(0, 1_000);
        let t = player_hud::seek_track();
        let mut all = pointer(&mut page, InputKind::Click { x: t.x + t.w * 0.5, y: t.cy(), hit: Some(player_hud::ELEM_SCRUB) }, 1_000);
        all.extend(tick(&mut page, 1_010));
        all.extend(key(&mut page, SDLK_RETURN, Edge::Up, 1_100));
        all.extend(tick(&mut page, 1_200));
        assert_eq!(transports(&all), [PlayerReq::Transport(Some(false))], "{all:?}");
        assert!(matches!(seeks(&all).as_slice(), [PlayerReq::SeekTo(_)]), "{all:?}");
    }
    {
        // switched off: today's scrub, no pause
        let _f = Fixture::new(false);
        prefs(|p| p.scrub_pause_off = true);
        let mut page = page_at(0, 1_000);
        let mut all = tap(&mut page, SDLK_RIGHT, 1_000);
        all.extend(tick(&mut page, 2_000));
        assert!(transports(&all).is_empty());
        assert_eq!(seeks(&all), [PlayerReq::CommitSeek(10 * S)]);
    }
}

/// Pause playback while scrubbing, with the film's state following the asks: a Play/Pause the
/// viewer presses mid-scrub is theirs for the rest of the scrub, so the next frames do not pause
/// the film again, under Confirm seeking with OK (the preview waiting) and inside a tap's debounce.
#[test]
fn a_play_pressed_mid_scrub_is_not_paused_again() {
    let _g = nj_base::testlock::serial();
    let _session = TempSession::new("osd-features-yield");
    let _i = player_hud::SkipIntervalGuard::set(crate::catalog::session::SkipInterval::Seconds10);
    let frames = |page: &mut PlayerScreen, from: u32, to: u32| {
        (from..to).step_by(16).flat_map(|t| engine(tick(page, t))).collect::<Vec<_>>()
    };
    {
        let _f = Fixture::new(false);
        prefs(|p| p.confirm_seek_ok = true);
        let mut page = page_at(0, 1_000);
        let mut all = engine(tap(&mut page, SDLK_RIGHT, 1_000));
        all.extend(frames(&mut page, 1_100, 1_150));
        assert!(is_paused() && page.scrub.awaiting_ok, "the scrub paused the film under its waiting preview");
        all.extend(engine(key_w(&mut page, 0, WCODE_PLAYPAUSE, Edge::Down, 1_200)));
        all.extend(frames(&mut page, 1_216, 1_800));
        assert_eq!(transports(&all), [PlayerReq::Transport(Some(false)), PlayerReq::Transport(None)], "the viewer's Play stands");
        assert!(!is_paused() && page.scrub.awaiting_ok, "the film plays under the preview");
        all.extend(engine(key(&mut page, SDLK_RETURN, Edge::Down, 1_900)));
        all.extend(frames(&mut page, 1_916, 2_000));
        assert_eq!(seeks(&all), [PlayerReq::CommitSeek(10 * S)], "OK commits it as the viewer left the film: playing");
        assert_eq!(transports(&all).len(), 2, "and the scrub owes nothing");
        prefs(|p| p.confirm_seek_ok = false);
    }
    {
        let _f = Fixture::new(false);
        let mut page = page_at(0, 1_000);
        let mut all = engine(tap(&mut page, SDLK_RIGHT, 1_000));
        all.extend(frames(&mut page, 1_060, 1_100));
        all.extend(engine(key_w(&mut page, 0, WCODE_PLAYPAUSE, Edge::Down, 1_100)));
        all.extend(frames(&mut page, 1_116, 2_000));
        assert_eq!(transports(&all), [PlayerReq::Transport(Some(false)), PlayerReq::Transport(None)], "{all:?}");
        assert_eq!(seeks(&all), [PlayerReq::CommitSeek(10 * S)]);
        assert!(!is_paused());
    }
}

/// Confirm seeking with OK and Pause playback while scrubbing at its default. The scrub's pause
/// keeps the transport up (a paused film's always stays, and Litefin's OSD never hides while a
/// seek waits for OK), so the preview waits until BACK, which gives the Play back once. A click on
/// a control moves the ring off the bar and takes the preview with it: the Play comes back, except
/// for a click on Play/Pause, whose own toggle plays the film.
#[test]
fn the_scrubs_pause_and_its_waiting_preview_end_together() {
    let _g = nj_base::testlock::serial();
    let _session = TempSession::new("osd-features-confirm-pause");
    let _i = player_hud::SkipIntervalGuard::set(crate::catalog::session::SkipInterval::Seconds10);
    prefs(|p| p.confirm_seek_ok = true);
    let frames = |page: &mut PlayerScreen, from: u32, to: u32| {
        (from..to).step_by(100).flat_map(|t| engine(tick(page, t))).collect::<Vec<_>>()
    };
    let click = |page: &mut PlayerScreen, btn: i32, ms| engine(pointer(page,
        InputKind::Click { x: 0.0, y: 0.0, hit: Some(player_hud::ELEM_ROW_BASE + btn as u32) }, ms));
    {
        let _f = Fixture::new(false);
        let mut page = page_at(0, 1_000);
        let mut all = engine(tap(&mut page, SDLK_RIGHT, 1_000));
        let late = 1_000 + 2 * input::HUD_LINGER_MS;
        all.extend(frames(&mut page, 1_100, late));
        assert!(page.scrub.awaiting_ok && page.scrub.ns == 10 * S && is_paused(), "the paused transport keeps its preview");
        all.extend(engine(back(&mut page, late)));
        all.extend(frames(&mut page, late + 16, late + 300));
        assert_eq!(transports(&all), [PlayerReq::Transport(Some(false)), PlayerReq::Transport(Some(true))]);
        assert!(seeks(&all).is_empty() && !is_paused() && page.scrub.ns < 0);
    }
    {
        let _f = Fixture::new(false);
        let mut page = page_at(0, 1_000);
        let mut all = engine(tap(&mut page, SDLK_RIGHT, 1_000));
        all.extend(frames(&mut page, 1_100, 1_200));
        let out = click(&mut page, player_hud::BTN_SUBTITLES, 1_200);
        assert_eq!(out, [PlayerReq::ArmControlRow], "the control is pressed");
        assert_eq!((page.hud.nav.focus, page.scrub.ns, page.scrub.awaiting_ok), (1, -1, false), "the preview left with the ring");
        all.extend(frames(&mut page, 1_216, 1_500));
        assert_eq!(transports(&all), [PlayerReq::Transport(Some(false)), PlayerReq::Transport(Some(true))]);
        assert!(seeks(&all).is_empty() && !is_paused());
    }
    {
        let _f = Fixture::new(false);
        let mut page = page_at(0, 1_000);
        let mut all = engine(tap(&mut page, SDLK_RIGHT, 1_000));
        all.extend(frames(&mut page, 1_100, 1_200));
        all.extend(click(&mut page, player_hud::BTN_PLAY, 1_200));
        all.extend(frames(&mut page, 1_216, 1_500));
        assert_eq!(transports(&all), [PlayerReq::Transport(Some(false))], "the row's toggle, the loop's to perform, is the Play");
        assert!(!page.scrub_hold && page.scrub.ns < 0 && seeks(&all).is_empty());
    }
    prefs(|p| p.confirm_seek_ok = false);
}

/// Reset seek speed on direction change, off (the default): under Confirm seeking with OK a hold
/// that reverses within the waiting session carries on at the speed the last one reached; on, it
/// restarts at the base rate, which is also every hold outside such a session (today's).
#[test]
fn a_reversal_keeps_the_ramp_unless_reset_is_on() {
    let _g = nj_base::testlock::serial();
    let _f = Fixture::new(false);
    let _session = TempSession::new("osd-features-reversal");
    prefs(|p| { p.confirm_seek_ok = true; p.scrub_pause_off = true; });
    let reversed_hold_since = |reset: bool| {
        prefs(|p| p.reset_seek_speed = reset);
        let mut page = page_at(0, 1_000);
        page.scrub.ns = 50 * S;
        page.scrub.awaiting_ok = true;
        key(&mut page, SDLK_RIGHT, Edge::Down, 1_000);
        for t in (1_050..=4_050).step_by(50) {
            key(&mut page, SDLK_RIGHT, Edge::Repeat, t);
            tick(&mut page, t);
        }
        key(&mut page, SDLK_RIGHT, Edge::Up, 4_050);
        assert!(page.scrub.awaiting_ok && page.scrub.ramp_ms == 3_000, "ramp {}", page.scrub.ramp_ms);
        key(&mut page, SDLK_LEFT, Edge::Down, 4_100);
        key(&mut page, SDLK_LEFT, Edge::Repeat, 4_150);
        page.scrub.hold_since
    };
    assert_eq!(reversed_hold_since(false), 4_150 - 3_000, "off: the reversal keeps the 3 s ramp");
    assert_eq!(reversed_hold_since(true), 4_150, "on: the base rate");
    assert!(player_hud::scrub_speed(3.0, true) > player_hud::scrub_speed(0.0, true), "which is slower");
    // without Confirm seeking with OK a hold commits on its release, so the next one starts at
    // the base rate whatever the setting
    prefs(|p| { p.confirm_seek_ok = false; p.reset_seek_speed = false; });
    let mut page = page_at(0, 1_000);
    key(&mut page, SDLK_RIGHT, Edge::Down, 1_000);
    for t in (1_050..=2_050).step_by(50) {
        key(&mut page, SDLK_RIGHT, Edge::Repeat, t);
        tick(&mut page, t);
    }
    assert_eq!(seeks(&key(&mut page, SDLK_RIGHT, Edge::Up, 2_050)).len(), 1);
    key(&mut page, SDLK_LEFT, Edge::Down, 2_100);
    key(&mut page, SDLK_LEFT, Edge::Repeat, 2_150);
    assert_eq!(page.scrub.hold_since, 2_150, "today's restart");
}

/// Hide Favorite Button off: the button's face is the item's state in the loaded page (the film's
/// own heart, or its episode's), and the press's optimistic flip and a refusal's flip back reach
/// the episode as they reach the detail page's heart. The write itself is the detail page's
/// (`app::playback::favorite_request`), exercised against `tests/mock_jf.py` only.
#[test]
fn the_favourite_reads_and_flips_the_playing_items_heart() {
    use crate::catalog::ServerId;
    use crate::metadata::{Detail, Episode};
    let _g = nj_base::testlock::serial();
    let sid = ServerId::from_raw(0);
    let show = Detail { sid, rk: "100".into(), favorite: true, episodes: vec![
        Episode { rk: "101".into(), ..Default::default() }, Episode { rk: "102".into(), favorite: true, ..Default::default() }],
        ..Default::default() };
    assert_eq!(player_hud::favorite_in(Some(&show), sid, "100"), Some(true), "the page's own item");
    assert_eq!(player_hud::favorite_in(Some(&show), sid, "101"), Some(false), "an episode of its season");
    assert_eq!(player_hud::favorite_in(Some(&show), sid, "102"), Some(true));
    assert_eq!(player_hud::favorite_in(Some(&show), sid, "999"), None, "nothing says: the button is dimmed");
    assert_eq!(player_hud::favorite_in(None, sid, "101"), None);
    let mut store = crate::stores::metadata::MetadataStore::default();
    crate::metadata::install_for_test(store.state_mut(), Some(show));
    let flip = |store: &mut crate::stores::metadata::MetadataStore, on| store.run(
        crate::stores::metadata::MetadataCmd::SetFavoriteLocal { sid, rk: "101".into(), on });
    assert!(flip(&mut store, true), "the press flips the episode at once");
    assert_eq!(player_hud::favorite_in(store.view().current(), sid, "101"), Some(true));
    assert!(flip(&mut store, false), "a refusal flips it back");
    assert_eq!(player_hud::favorite_in(store.view().current(), sid, "101"), Some(false));
    assert!(store.view().current().unwrap().favorite, "the show's own heart is its own");
}
