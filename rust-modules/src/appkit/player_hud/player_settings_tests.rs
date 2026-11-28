//! The Playback page's player rows as the HUD reads them: which segment the control row offers
//! (Intro, Credits, Recap and Preview Segment; Up Next Trigger Point), which offer skips itself
//! (Auto-Skip) and whether the seek tooltip shows a still (Thumbnail Preview).
use super::*;
use crate::catalog::session::{NextUpTrigger, SegmentAction, UiPrefs, UnofferedSegment};
use crate::metadata::{Marker, MarkerKind, Playhead};
use crate::route::NextEpisodeMode;

const MIN: i64 = 60_000;
/// A 30-minute episode: a recap, an intro, a preview mid-way and final credits from 27:00.
const DUR_MS: i64 = 30 * MIN;
fn markers() -> Vec<Marker> {
    let m = |kind, start_ms, end_ms, final_seg| Marker { kind, start_ms, end_ms, final_seg };
    vec![
        m(MarkerKind::Recap, 0, MIN, false),
        m(MarkerKind::Intro, MIN, 2 * MIN, false),
        m(MarkerKind::Preview, 10 * MIN, 11 * MIN, false),
        m(MarkerKind::Credits, 27 * MIN, DUR_MS, true),
    ]
}
fn at(pos_ms: i64) -> Playhead {
    Playhead { playing: true, pos_ns: pos_ms * 1_000_000, dur_ns: DUR_MS * 1_000_000 }
}
fn row(prefs: &UiPrefs, pos_ms: i64, has_next: bool, mode: NextEpisodeMode) -> ControlSlot {
    row_slot(&markers(), &|_| false, at(pos_ms), has_next, mode, prefs)
}
/// The segment the row offers under the Up Next countdown: a Skip button's or the Up Next card's.
fn offered(prefs: &UiPrefs, pos_ms: i64, has_next: bool) -> Option<Marker> {
    segment(row(prefs, pos_ms, has_next, NextEpisodeMode::Countdown))
}
fn segment(slot: ControlSlot) -> Option<Marker> {
    match slot {
        ControlSlot::Skip(pr) => Some(pr.marker),
        ControlSlot::UpNext(m, _) => Some(m),
        ControlSlot::Discs(_) => None,
    }
}

#[test]
fn the_defaults_offer_intros_and_credits_only() {
    let p = UiPrefs::default();
    assert_eq!(offered(&p, 30_000, true), None, "a recap is not offered by default");
    assert_eq!(offered(&p, 90_000, true).map(|m| m.kind), Some(MarkerKind::Intro));
    assert_eq!(offered(&p, 10 * MIN + 1, true), None, "nor a preview");
    assert!(matches!(row(&p, 28 * MIN, true, NextEpisodeMode::Countdown), ControlSlot::UpNext(m, _) if m.final_seg),
        "the final credits put Up Next up");
}

#[test]
fn each_segment_action_decides_its_own_kind() {
    let mut p = UiPrefs { intro_segment: SegmentAction::None, recap_segment: UnofferedSegment(SegmentAction::AskToSkip),
        preview_segment: UnofferedSegment(SegmentAction::Skip), ..Default::default() };
    assert_eq!(offered(&p, 90_000, true), None, "Intro Segment: Disabled");
    assert_eq!(offered(&p, 30_000, true).map(|m| m.kind), Some(MarkerKind::Recap), "Recap Segment: Show Skip Button");
    assert_eq!(offered(&p, 10 * MIN + 1, true).map(|m| m.kind), Some(MarkerKind::Preview), "Preview Segment: Auto-Skip");
    // Credits Segment: Disabled drops the Skip Credits button, never the Up Next card it triggers.
    p.credits_segment = SegmentAction::None;
    assert!(matches!(row(&p, 28 * MIN, true, NextEpisodeMode::Countdown), ControlSlot::UpNext(..)), "Up Next still comes at the credits");
    assert_eq!(offered(&p, 28 * MIN, false), None, "a last episode's credits offer nothing");
}

#[test]
fn only_an_auto_skip_segment_skips_itself() {
    let p = UiPrefs { intro_segment: SegmentAction::Skip, ..Default::default() };
    let intro = |p: &UiPrefs| row(p, 90_000, true, NextEpisodeMode::Countdown);
    assert!(auto_skips(intro(&p), &p));
    assert!(!auto_skips(intro(&UiPrefs::default()), &UiPrefs::default()), "Show Skip Button waits for OK");
    let credits = UiPrefs { credits_segment: SegmentAction::Skip, ..Default::default() };
    let up_next = row(&credits, 28 * MIN, true, NextEpisodeMode::Countdown);
    assert!(!auto_skips(up_next, &credits), "an Up Next card is the Next episode setting's");
    let last = row(&credits, 28 * MIN, false, NextEpisodeMode::Countdown);
    assert!(auto_skips(last, &credits), "a last episode's credits finish on their own");
}

#[test]
fn the_up_next_trigger_point_picks_when_the_card_comes() {
    use crate::appkit::skip_pill::SkipAction;
    let prefs = |next_up_trigger| UiPrefs { next_up_trigger, ..Default::default() };
    // Default: the final credits segment.
    assert!(matches!(row(&prefs(NextUpTrigger::Default), 27 * MIN + 1, true, NextEpisodeMode::Countdown), ControlSlot::UpNext(..)));
    for (trigger, window) in [(NextUpTrigger::TimeOnly, 30_000), (NextUpTrigger::Last30, 30_000), (NextUpTrigger::Last20, 20_000)] {
        let p = prefs(trigger);
        // Before the tail the final credits are an ordinary Skip Credits, which finishes the item
        // rather than seeking to its last frame.
        let before = row(&p, DUR_MS - window - 1, true, NextEpisodeMode::Countdown);
        assert!(matches!(before, ControlSlot::Skip(pr) if pr.kind == MarkerKind::Credits && pr.action == SkipAction::Finish),
            "{trigger:?}: {:?}", segment(before));
        let card = row(&p, DUR_MS - window, true, NextEpisodeMode::Countdown);
        assert!(matches!(card, ControlSlot::UpNext(m, _) if m.start_ms == DUR_MS - window && m.final_seg),
            "{trigger:?}: Up Next at the tail, not {:?}", segment(card));
        // The trigger is the countdown's: everywhere else the row is the default trigger's.
        for pos_ms in [DUR_MS - window - 1, DUR_MS - 10_000] {
            for (has_next, mode) in [(false, NextEpisodeMode::Countdown), (true, NextEpisodeMode::AfterCredits),
                (true, NextEpisodeMode::Off), (false, NextEpisodeMode::Off)] {
                assert!(row(&p, pos_ms, has_next, mode) == row(&prefs(NextUpTrigger::Default), pos_ms, has_next, mode),
                    "{trigger:?} at {pos_ms} with has_next={has_next} {mode:?}");
            }
        }
    }
    // A last episode's or a film's final credits keep finishing the item.
    let last = row(&prefs(NextUpTrigger::Last20), DUR_MS - 10_000, false, NextEpisodeMode::Countdown);
    assert!(matches!(last, ControlSlot::Skip(pr) if pr.action == SkipAction::Finish), "{:?}", segment(last));
}

#[test]
fn a_skipped_or_paused_segment_is_not_offered() {
    let p = UiPrefs::default();
    let intro_skipped = |m: &Marker| m.kind == MarkerKind::Intro;
    assert!(row_slot(&markers(), &intro_skipped, at(90_000), true, NextEpisodeMode::Countdown, &p).is_discs());
    let paused = Playhead { playing: false, ..at(90_000) };
    assert!(row_slot(&markers(), &|_| false, paused, true, NextEpisodeMode::Countdown, &p).is_discs());
}

#[test]
fn thumbnail_preview_decides_whether_the_tooltip_has_a_still() {
    let mut preview = crate::appkit::scrub_preview::ScrubPreview::default();
    assert_eq!(tooltip_still(&UiPrefs::default(), &mut preview, |_| Some(7)), Some(7),
        "on by default, as every build before the setting");
    let off = UiPrefs { trickplay_off: true, ..Default::default() };
    assert_eq!(tooltip_still(&off, &mut preview, |_| -> Option<i32> { panic!("no tile is asked for") }), None);
}

/// **Skip forward and back split without migration**: an install that saved one Skip interval
/// reads it for both directions; once a direction is set the other does not follow it.
#[test]
fn skip_forward_and_back_split_without_migration() {
    use crate::catalog::session::SkipInterval;
    use crate::route::{restore_skip_interval, set_skip_interval, skip_interval};
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("skip-interval-split");
    let _restore = SkipIntervalGuard::set(skip_interval());
    // A session saved before the split: one value, no back length.
    assert!(crate::catalog::session::update_with_outcome(|s| Some(s.with_skip_interval(SkipInterval::Seconds30))).is_some());
    restore_skip_interval(crate::catalog::session::peek().skip_interval());
    assert_eq!(crate::catalog::session::peek().ui_prefs.skip_back, None);
    assert_eq!((scrub_step_ns(true), scrub_step_ns(false)), (30_000_000_000, 30_000_000_000), "one value reads as both");

    // Moving forward pins the old value as the back length.
    assert!(set_skip_interval(SkipInterval::Seconds60));
    assert_eq!(crate::catalog::session::peek().ui_prefs.skip_back, Some(SkipInterval::Seconds30));
    assert_eq!((scrub_step_ns(true), scrub_step_ns(false)), (60_000_000_000, 30_000_000_000));

    // Back moves alone, and forward again leaves it.
    assert!(crate::catalog::session::ui_prefs::save(|p| p.skip_back = Some(SkipInterval::Seconds5)));
    assert_eq!((scrub_step_ns(true), scrub_step_ns(false)), (60_000_000_000, 5_000_000_000));
    assert!(set_skip_interval(SkipInterval::Seconds20));
    assert_eq!((scrub_step_ns(true), scrub_step_ns(false)), (20_000_000_000, 5_000_000_000));
    assert_eq!(crate::catalog::session::peek().ui_prefs.skip_back, Some(SkipInterval::Seconds5));
}

// ---- controls-debug slice
/// Skip Intro & Outro (Settings > Plugins) off: no segment takes the row and none skips itself,
/// whatever its own action says; the final credits still bring Up Next, which is not the plugin's.
#[test]
fn skip_intro_and_outro_off_offers_no_skip_and_skips_nothing() {
    let on = UiPrefs { intro_segment: SegmentAction::Skip, recap_segment: UnofferedSegment(SegmentAction::AskToSkip), ..Default::default() };
    assert!(matches!(row(&on, 90_000, true, NextEpisodeMode::Countdown), ControlSlot::Skip(_)), "premise: the pill is up");
    let off = UiPrefs { skip_segments_off: true, ..on };
    for pos in [30_000, 90_000, 10 * MIN + 1, 28 * MIN] {
        let slot = row(&off, pos, false, NextEpisodeMode::Countdown);
        assert!(!matches!(slot, ControlSlot::Skip(_)), "no Skip pill at {pos}");
        assert!(!auto_skips(slot, &off), "no auto-skip at {pos}");
    }
    assert!(matches!(row(&off, 28 * MIN, true, NextEpisodeMode::Countdown), ControlSlot::UpNext(..)));
    assert!(matches!(row(&UiPrefs::default(), 90_000, true, NextEpisodeMode::Countdown), ControlSlot::Skip(_)),
        "on by default: today's Skip Intro");
}
