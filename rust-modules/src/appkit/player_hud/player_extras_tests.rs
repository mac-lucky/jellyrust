//! player-extras slice: the OSD's lock control, the lock indicator, the Ghost Mode badge and an
//! intro's Skip (`docs/litefin-settings.md` 6 and 11).
use super::*;
use crate::appkit::skip_pill::{self, SkipAction};
use crate::catalog::session::{SegmentAction, UiPrefs};
use crate::metadata::{Marker, MarkerKind};
use nj_base::fontcov::advances::ShippedMeasure;
use nj_machine::machine::Measure;
use nj_platform::i18n::msg;

/// The lock control is in the row only with Playback Screen Lock on, leading the right group as
/// Litefin's does (Settings still ends the row, and the group grows to the left); LEFT/RIGHT walk
/// it between the transport and Subtitles.
#[test]
fn the_lock_control_leads_the_right_group_only_when_switched_on() {
    let off = Controls::NONE.arranged(&UiPrefs::default(), None);
    let on = Controls::NONE.arranged(&UiPrefs { screen_lock: true, ..UiPrefs::default() }, None);
    assert!(btn_rect(off, BTN_LOCK).is_none() && !off.can(BTN_LOCK), "off: no lock, as every build");
    let (lock, subs) = (btn_rect(on, BTN_LOCK).expect("drawn"), btn_rect(on, BTN_SUBTITLES).expect("drawn"));
    assert!((subs.x - (lock.x + lock.w) - osd::BUTTON_GAP).abs() < 1e-3, "the lock leads the right group");
    assert!((lock.cy() - subs.cy()).abs() < 1e-3 && lock.w == subs.w, "a disc like its neighbours");
    assert_eq!(btn_rect(on, BTN_MORE).map(|r| r.x + r.w), Some(OSD_RIGHT), "Settings ends the row");
    assert_eq!(btn_rect(off, BTN_SUBTITLES), Some(subs), "the group grows to the left");
    let slot = ControlSlot::Discs(on);
    assert!(slot.enabled(BTN_LOCK));
    assert_eq!(slot.neighbour(BTN_LOCK, true), BTN_SUBTITLES);
    assert_eq!(slot.neighbour(BTN_SUBTITLES, false), BTN_LOCK);
    assert_ne!(on.fingerprint(), off.fingerprint(), "the row's occupant changes with it");
}

/// The lock indicator and the Ghost Mode badge hold their words in every shipped language: in the
/// screen's right half and inside its 40 px inset, the lock indicator above the ghost badge, which
/// sits under the header's title line, and both lines of the indicator inside its ring's height.
#[test]
fn the_badges_hold_their_words_in_every_shipped_language() {
    let m = ShippedMeasure;
    for language in nj_platform::i18n::SHIPPED {
        let _g = nj_platform::i18n::language_on_this_thread_for_test(language);
        let tag = language.tag();
        let text_w = m.width_str(msg::player_extras_locked(), LOCK_TITLE_SZ, true)
            .max(m.width_str(msg::player_extras_unlock_hint(), LOCK_HINT_SZ, false));
        let lock = lock_badge_rect(text_w);
        let ghost = ghost_badge_rect(m.width_str(msg::player_extras_ghost(), LOCK_TITLE_SZ, true), m.line_h(LOCK_TITLE_SZ));
        for (what, r) in [("lock", lock), ("ghost", ghost)] {
            assert!(r.x >= SCR_W * 0.5 && r.x + r.w <= SCR_W - osd::BADGE_INSET + 1e-3, "{tag} {what}: {r:?}");
        }
        assert!(lock.y + lock.h <= ghost.y, "{tag}: the lock indicator above the ghost badge");
        assert!(ghost.y >= HEADER_TOP + HEADER_LINE_H, "{tag}: the badge clears the header's title line");
        assert!(m.line_h(LOCK_TITLE_SZ) + m.line_h(LOCK_HINT_SZ) <= osd::LOCK_RING_D, "{tag}: two lines beside the ring");
    }
}

/// An intro before a film offers its Skip for as long as it plays: Skip Intro over the whole item,
/// which goes on to what follows it and is never skipped on its own, whatever Intro Segment says;
/// an ordinary intro segment under the same setting is skipped as ever.
#[test]
fn an_intros_skip_covers_it_and_is_never_skipped_on_its_own() {
    let pr = skip_pill::intro_prompt(30_000_000_000);
    assert_eq!((pr.marker.start_ms, pr.marker.end_ms, pr.action), (0, 30_000, SkipAction::Preroll));
    assert_eq!(pr.label(), msg::widgets_skip_intro());
    let prefs = UiPrefs { intro_segment: SegmentAction::Skip, ..UiPrefs::default() };
    assert!(!auto_skips(ControlSlot::Skip(pr), &prefs));
    let segment = skip_pill::prompt_for(Marker { kind: MarkerKind::Intro, start_ms: 4_000, end_ms: 20_000, final_seg: false });
    assert!(auto_skips(ControlSlot::Skip(segment), &prefs));
}
