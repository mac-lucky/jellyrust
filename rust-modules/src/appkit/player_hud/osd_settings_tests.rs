//! Settings > Player OSD as the HUD draws it: the header's runs and logo (Hide Year, Hide Show
//! Name, Show Logo, OSD Logo Size), the seek row (Time Display Mode, Hide Progress and Time on
//! Seekbar), "Ends at" (Hide Ends At, Total & Remaining), and PGS Opacity.
use super::*;
use crate::catalog::session::{OsdLogoSize, OsdTimeDisplay, Percent, UiPrefs};
use crate::ui::draw_census::{capture_runs, capture_tex};
use nj_machine::machine::Measure;

const S: i64 = 1_000_000_000;

fn episode() -> crate::metadata::NowPlaying {
    crate::metadata::NowPlaying {
        is_episode: true, is_real_episode: true, title: "Caminandes".into(), ep_title: "Llamigos".into(), season: 1, index: 3,
        summary: String::new(), year: 2016, dur_ms: 0, rating: String::new(), thumb: String::new(), detail_rk: "show".into(),
    }
}

fn bar(knob: Knob) -> Playbar {
    Playbar { pos_ns: 446 * S, dur_ns: 888 * S, knob, waiting: false, now: 0 }
}

#[test]
fn hide_year_and_hide_show_name_drop_their_runs() {
    let n = episode();
    let film = crate::metadata::NowPlaying { is_episode: false, is_real_episode: false, ..episode() };
    let hide_year = UiPrefs { osd_hide_year: true, ..UiPrefs::default() };
    let hide_name = UiPrefs { osd_hide_show_name: true, ..UiPrefs::default() };
    assert_eq!(header_runs(Some(&n), "", "", &UiPrefs::default()), ("Caminandes".into(), "- S01E03 - Llamigos (2016)".into()));
    assert_eq!(header_runs(Some(&n), "", "", &hide_year), ("Caminandes".into(), "- S01E03 - Llamigos".into()));
    assert_eq!(header_runs(Some(&n), "", "", &hide_name), (String::new(), "S01E03 - Llamigos (2016)".into()),
        "no show name and no separator before the episode");
    assert_eq!(header_runs(Some(&film), "Sintel", "Trailer", &hide_year), ("Sintel".into(), "Trailer".into()),
        "a film without its year keeps the context line in its place");
    assert_eq!(header_runs(Some(&film), "Sintel", "", &hide_name), ("Sintel".into(), "(2016)".into()), "a film keeps its name");
}

/// Show Logo in OSD puts the logo where the name was, contained in the OSD Logo Size box with its
/// top on the header's line, and centres the secondary run on it; without a resident logo the
/// name draws.
#[test]
fn the_logo_takes_the_names_place_at_its_size() {
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    for (size, want) in [(OsdLogoSize::Small, (140.0, 28.0)), (OsdLogoSize::Medium, (200.0, 40.0)),
        (OsdLogoSize::Xxl, (380.0, 76.0))] {
        let r = logo_rect(500.0, 100.0, size, OSD_X);
        assert_eq!((r.x, r.y, r.w, r.h), (OSD_X, HEADER_TOP, want.0, want.1), "{size:?}: a 5:1 logo fills the box's width");
    }
    let tall = logo_rect(100.0, 100.0, OsdLogoSize::Large, OSD_X);
    assert_eq!((tall.w, tall.h), (68.0, 68.0), "a square logo fills the box's height");
    let logo = logo_rect(500.0, 100.0, OsdLogoSize::Xxl, OSD_X);
    let tex = capture_tex(|| {
        let runs = capture_runs(|| draw_header(Painter::recording(), osd::GRADIENT_FROM, "Caminandes", "- S01E03", None, Some((7, logo)), None, m));
        assert_eq!(runs.len(), 1, "the name is not drawn beside its logo");
        assert_eq!(runs[0].text, "- S01E03");
        assert!(runs[0].at.x >= logo.x + logo.w + TITLE_GAP - 0.5);
        assert!((runs[0].at.cy() - logo.cy()).abs() < TITLE_SZ as f32, "the secondary run sits on the logo's centre line");
    });
    assert_eq!(tex.iter().map(|(t, r, _)| (*t, *r)).collect::<Vec<_>>(), [(7, logo)]);
    let store = crate::stores::metadata::MetadataStore::default();
    let meta = crate::metadata::MetadataView::new(&store);
    assert!(header_logo(&UiPrefs::default(), meta, "Caminandes").is_none(), "off");
    let on = UiPrefs { osd_show_logo: true, ..UiPrefs::default() };
    assert!(header_logo(&on, meta, "").is_none(), "no logo for a hidden name");
    assert!(header_logo(&on, meta, "Caminandes").is_none(), "nothing playing: the name");
}

/// Show Logo in OSD looks up the logo of the playing item's Go-to target: the show's, for an
/// episode. Until it is resident the name draws.
#[test]
fn show_logo_asks_for_the_shows_logo() {
    use nj_machine::machine::PosterKey;
    use std::cell::RefCell;
    thread_local! { static ASKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) }; }
    struct Spy;
    impl crate::ui::tex::Source for Spy {
        fn probe(&self, _: u16, _: &str, _: i32, _: i32, _: bool) -> Option<PosterKey> { None }
        fn warm(&self, _: u16, _: &str, _: i32, _: i32, _: bool) -> crate::ui::tex::Warm { crate::ui::tex::Warm::Known }
        fn logo(&self, _: u16, rk: &str) -> Option<PosterKey> {
            ASKED.with(|a| a.borrow_mut().push(rk.to_string()));
            None
        }
        fn logo_warm(&self, _: u16, _: &str) -> crate::ui::tex::Warm { crate::ui::tex::Warm::Known }
        fn unresident(&self, _: PosterKey, _: bool) {}
        fn idle(&self) -> bool { true }
    }
    static SPY: Spy = Spy;
    crate::ui::tex::install(&SPY);
    let mut store = crate::stores::metadata::MetadataStore::default();
    assert!(store.run(crate::stores::metadata::MetadataCmd::SetNowPlaying(Some(episode()))));
    let on = UiPrefs { osd_show_logo: true, ..UiPrefs::default() };
    assert!(header_logo(&UiPrefs::default(), store.view(), "Caminandes").is_none());
    assert!(ASKED.with(|a| a.borrow().is_empty()), "off asks for nothing");
    assert!(header_logo(&on, store.view(), "Caminandes").is_none(), "not resident: the name");
    assert_eq!(ASKED.with(|a| a.borrow().clone()), ["show"]);
}

#[test]
fn the_time_display_mode_picks_the_right_hand_time() {
    let at = |time| SeekLook { time, hide_unfocused: false, ..SeekLook::default() }.right_time(446 * S, 888 * S);
    assert_eq!(at(OsdTimeDisplay::Total), "14:48");
    assert_eq!(at(OsdTimeDisplay::Remaining), "-07:22");
    assert_eq!(at(OsdTimeDisplay::Both), "14:48", "the seek row keeps the total; the remaining time goes beside Ends at");
    let runs = capture_runs(|| draw_seek_row(Painter::recording(), bar(Knob::Tick), &[],
        SeekLook { time: OsdTimeDisplay::Remaining, hide_unfocused: false, ..SeekLook::default() }));
    assert_eq!(runs.iter().map(|r| r.text.as_str()).collect::<Vec<_>>(), ["07:26", "-07:22"]);
    let long = SeekLook { time: OsdTimeDisplay::Remaining, hide_unfocused: false, ..SeekLook::default() }.right_time(0, 9_010 * S);
    assert_eq!(long, "-2:30:10", "an hour-long item keeps the H:MM:SS shape");
}

/// Hide Progress and Time on Seekbar: the fill, the thumb and both times go while the ring is
/// elsewhere, and come back on the bar or while a scrub is held.
#[test]
fn hide_unfocused_progress_masks_the_seek_row_until_it_has_the_ring() {
    let look = SeekLook { time: OsdTimeDisplay::Total, hide_unfocused: true, ..SeekLook::default() };
    assert!(look.masks(bar(Knob::Tick)));
    assert!(!look.masks(bar(Knob::Focused)) && !look.masks(bar(Knob::Held)));
    assert!(!SeekLook::default().masks(bar(Knob::Tick)), "off by default");
    assert!(capture_runs(|| draw_seek_row(Painter::recording(), bar(Knob::Tick), &[], look)).is_empty());
    assert_eq!(capture_runs(|| draw_seek_row(Painter::recording(), bar(Knob::Focused), &[], look)).len(), 2);
}

#[test]
fn ends_at_follows_its_own_switch_the_mask_and_the_time_mode() {
    let ends = || Some("Ends at 13:36".to_string());
    let p = UiPrefs::default();
    assert_eq!(ends_at_parts(&p, ends(), bar(Knob::Tick)), Some(("Ends at 13:36".into(), None)));
    let hidden = UiPrefs { osd_hide_ends_at: true, ..UiPrefs::default() };
    assert_eq!(ends_at_parts(&hidden, ends(), bar(Knob::Tick)), None, "Hide Ends At");
    let masked = UiPrefs { osd_hide_unfocused_progress: true, ..UiPrefs::default() };
    assert_eq!(ends_at_parts(&masked, ends(), bar(Knob::Tick)), None, "masked with the seek row");
    assert!(ends_at_parts(&masked, ends(), bar(Knob::Focused)).is_some());
    let both = UiPrefs { osd_time_display: OsdTimeDisplay::Both, ..UiPrefs::default() };
    assert_eq!(ends_at_parts(&both, ends(), bar(Knob::Tick)), Some(("Ends at 13:36".into(), Some("-07:22".into()))));
    assert_eq!(ends_at_parts(&both, None, bar(Knob::Tick)), None, "the companion follows Ends at");
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let runs = capture_runs(|| draw_controls(Painter::recording(), &TransportRow::new(), Controls::NONE, None, false, false,
        Some(("Ends at 13:36", Some("-07:22"))), &TransportLook::default(), m));
    let at = |t: &str| runs.iter().find(|r| r.text == t).map(|r| r.at.x).unwrap();
    let x = left_group_right(Controls::NONE) + ENDS_AT_GAP;
    assert_eq!(at("Ends at 13:36"), x);
    assert!((at("-07:22") - (x + m.width_str("Ends at 13:36", TIME_SZ, true) + COMPANION_GAP)).abs() < 0.5);
}

#[test]
fn pgs_opacity_fades_image_subtitles() {
    let _g = nj_base::testlock::serial(); // the tint is the player's subtitle tone
    let r = Rect::new(100.0, 200.0, 300.0, 50.0);
    let drawn = |opacity| crate::ui::record_walk(|| capture_tex(|| {
        paint_bitmaps(&[(9, r)], 0.0, &UiPrefs { subtitle_pgs_opacity: Percent(opacity), ..UiPrefs::default() });
    }));
    let opaque = drawn(100);
    assert_eq!(opaque.iter().map(|(t, at, _)| (*t, *at)).collect::<Vec<_>>(), [(9, r)]);
    assert_eq!(UiPrefs::default().subtitle_pgs_opacity, Percent(100), "opaque by default");
    assert!((drawn(40)[0].2 - 0.4 * opaque[0].2).abs() < 1e-6, "40 %: the texture at 0.4 of its light");
    assert_eq!(drawn(0)[0].2, 0.0);
}
