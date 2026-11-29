//! playback-tech slice: Litefin's HDR overrides (`docs/litefin-settings.md` 6 and 8) as the HUD and
//! the subtitle paths draw them. What decides "an HDR picture plays" is `player::picture_hdr`,
//! proven in `player::vp9_hdr`; the last test sets it as the demuxer does.
use super::*;
use crate::catalog::session::ui_prefs::HdrTextColor;
use crate::catalog::session::{Percent, UiPrefs};
use crate::ui::draw_census::{capture_prims, capture_runs, capture_tex, declares, TextRun};
use nj_machine::machine::Measure;

const S: i64 = 1_000_000_000;

/// The header, the controls row with its "Ends at" and the time left, and the seek row: every OSD
/// surface whose text Litefin's Darker White greys.
fn osd_runs(m: &dyn Measure) -> Vec<TextRun> {
    capture_runs(|| {
        let p = Painter::recording();
        draw_header(p, osd::gradient_from(0.75), "Caminandes", "- S01E03 - Llamigos (2016)", Some("21:04"), None, None, m);
        let look = transport_look(&UiPrefs::default());
        draw_controls(p, &TransportRow::new(), Controls { restart: true, ..Controls::NONE }, None, true, false,
            Some(("Ends at 22:15", Some("-07:22"))), &look, m);
        let bar = Playbar { pos_ns: 446 * S, dur_ns: 888 * S, knob: Knob::Tick, waiting: false, now: 0 };
        draw_seek_row(p, bar, &[], SeekLook::of(&UiPrefs::default()));
    })
}

/// Worn, Darker White draws every OSD text run that is white in Litefin's grey at its own alpha;
/// unworn (an SDR picture, or the switch off), the OSD draws exactly what it drew before.
#[test]
fn darker_white_greys_the_osd_text_only_while_it_is_worn() {
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let plain = osd_runs(m);
    let dark = {
        let _worn = osd::darker_white(true);
        osd_runs(m)
    };
    assert!(plain.len() >= 7, "title, episode, clock, Ends at, time left and both times: {plain:#?}");
    assert_eq!(plain.len(), dark.len());
    for (a, b) in plain.iter().zip(&dark) {
        assert_eq!(a.text, b.text);
        assert!(a.ink[..3].iter().all(|c| *c >= 0.8), "{:?} is white at rest: {:?}", a.text, a.ink);
        assert_eq!(b.ink, theme::with_a(osd::HDR_DARKER_WHITE, a.ink[3]), "{:?}", a.text);
    }
    assert_eq!(osd_runs(m), plain, "the guard puts the whites back");
}

/// Darker White changes whites alone: the seek bar's played part, a focused control's accent and
/// black stay, and the unfilled track becomes Litefin's `rgba(169, 169, 169, .3)`.
#[test]
fn darker_white_leaves_the_accent_and_dark_inks_alone() {
    let _worn = osd::darker_white(true);
    for ink in [osd::seek_fill(), osd::button_focus_fill(), osd::SEEK_INK_BLACK] {
        assert_eq!(osd::ink(ink), ink, "{ink:?}");
    }
    assert_eq!(osd::ink(osd::SEEK_TRACK), theme::with_a(osd::HDR_DARKER_WHITE, 0.30));
    assert_eq!(osd::ink(osd::BUTTON_IDLE_INK), osd::HDR_DARKER_WHITE);
    {
        let _sdr = osd::darker_white(false);
        assert_eq!(osd::ink(osd::BUTTON_IDLE_INK), osd::BUTTON_IDLE_INK, "a nested guard wears its own value");
    }
    assert_eq!(osd::ink(osd::BUTTON_IDLE_INK), osd::HDR_DARKER_WHITE, "and puts the outer one back");
}

/// Puts the player's HDR flag back to SDR however the test ends.
struct BackToSdr;

impl Drop for BackToSdr {
    fn drop(&mut self) {
        playing_hdr(false);
    }
}

fn playing_hdr(on: bool) {
    crate::player::SHARED.picture_hdr.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The flag the demuxer sets reaches every HDR override: the HUD wears Darker White, the image
/// subtitles fade to PGS HDR Opacity and the text style takes HDR Text Color; back on SDR, none.
#[test]
fn the_players_hdr_flag_reaches_the_osd_and_both_subtitle_paths() {
    use crate::catalog::session::{ui_prefs, TempSession};
    use crate::player::text_style::TextStyle;
    let _g = nj_base::testlock::serial();
    let _session = TempSession::new("playback-tech-hdr-flag");
    let _sdr = BackToSdr;
    assert!(ui_prefs::save(|p| p.subtitle_text_color_hdr = HdrTextColor::Yellow));
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let store = crate::stores::metadata::MetadataStore::default();
    let ps = crate::route::PlaybackSession::IDLE;
    let darker = || {
        let slot = slot(&ps, store.view());
        let prims = crate::ui::record_walk(|| capture_prims(|| draw_hud(&ps, 1.0, &TransportRow::new(), &mut Default::default(),
            &Default::default(), slot, Busy::None, 0, BTN_PLAY, 0, true, None, m, store.view())));
        declares(&prims, osd::HDR_DARKER_WHITE)
    };
    let r = Rect::new(100.0, 200.0, 300.0, 50.0);
    let pgs = UiPrefs { subtitle_pgs_opacity_hdr: Some(Percent(40)), ..UiPrefs::default() };
    let pgs_alpha = || crate::ui::record_walk(|| capture_tex(|| paint_bitmaps(&[(9, r)], 0.0, &pgs)))[0].2;
    let sdr = (darker(), pgs_alpha(), TextStyle::current().text_rgb);
    playing_hdr(true);
    let hdr = (darker(), pgs_alpha(), TextStyle::current().text_rgb);
    playing_hdr(false);
    assert_eq!((sdr.0, hdr.0), (false, true), "Darker White over HDR only");
    assert!((hdr.1 - 0.4 * sdr.1).abs() < 1e-6, "PGS HDR Opacity: {sdr:?} {hdr:?}");
    assert_eq!((sdr.2, hdr.2), (0xFF_FF_FF, 0xFF_FF_00), "HDR Text Color");
}
