//! osd-features slice: OSD Buttons Location, the Info, Favorite and Back buttons, Combine
//! Navigation Buttons and Hover Trickplay (`docs/litefin-settings.md` 6) as the HUD lays them out
//! and draws them.
use super::*;
use crate::catalog::session::{ui_prefs, OsdButtonsLocation, TempSession, UiPrefs};
use crate::ui::draw_census::{capture_prims, capture_runs, Prim};

fn f(v: u64) -> f32 {
    f32::from_bits(v as u32)
}

/// A recorded rounded rect's fill.
fn fills(prims: &[Prim]) -> Vec<[f32; 4]> {
    prims.iter().filter(|p| p.tag == 2).map(|p| [3, 4, 5, 6].map(|i| f(p.values[i]))).collect()
}

/// An item on screen with every control it could have, the Info and Favorite buttons shown.
fn everything() -> Controls {
    Controls { previous: true, next: true, restart: true, chapters: true, info: true, fav_shown: true, fav: Some(false),
        ..Controls::NONE }
}

fn row_rects(c: Controls) -> Vec<Rect> {
    (0..BTN_N).filter_map(|i| btn_rect(c, i)).collect()
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

/// Below puts the seek row over the controls row, 16 apart, with the row's foot on the safe frame;
/// the gradient starts 160 over the seek row, and the seek tooltip rises away from the buttons
/// wherever the thumb is, at its largest (a 320 x 180 still).
#[test]
fn buttons_below_put_the_seek_row_over_the_controls_row() {
    let below = Controls { below: true, ..everything() };
    let rects = row_rects(below);
    let seek = Rect::new(OSD_X, seek_y(true), OSD_RIGHT - OSD_X, osd::TIME_H);
    for r in &rects {
        assert!(r.y >= seek.y + seek.h + BELOW_ROW_GAP - 1e-3, "a button under the seek row: {r:?}");
        assert!((r.cy() - row_cy(true)).abs() < 1e-3);
    }
    let play = btn_rect(below, BTN_PLAY).unwrap();
    assert!((play.y + play.h - (SCR_H - crate::ui::consts::MARGIN_Y)).abs() < 1e-3, "the row's foot on the safe frame");
    assert!((seek_track_at(true).cy() - seek.cy()).abs() < 1e-3);
    assert_eq!(gradient_top(true), seek.y - osd::BOTTOM_PAD_TOP, "160 over the area's first row");
    assert!(BELOW_SHIFT > 0.0 && (gradient_top(true) - GRADIENT_TOP - BELOW_SHIFT).abs() < 1e-3);
    let safe = crate::ui::consts::SAFE;
    for r in rects.iter().chain([&seek]) {
        assert_eq!(safe.union(*r), safe, "inside the safe frame: {r:?}");
    }
    for frac in [0.0, 0.1, 0.5, 0.9, 1.0] {
        let tip = tooltip_rect(frac, 336.0, 236.0, true);
        assert!(tip.y + tip.h <= seek.y, "over the seek row");
        assert!(!rects.iter().any(|r| overlaps(tip, *r)), "the tooltip at {frac} covers no button");
    }
    // Above stays as it was: the row over the seek row
    let above = everything();
    assert!(row_rects(above).iter().all(|r| r.y + r.h + ROW_SEEK_GAP <= SEEK_Y + 1e-3));
    assert_eq!((seek_y(false), row_y(false), gradient_top(false)), (SEEK_Y, ROW_Y, GRADIENT_TOP));
}

/// What stands over the bottom area drops with its top edge under Below and keeps its distance:
/// the `...` menu's foot, the Skip pill, the Up Next card and the captions' ceiling; the seek bar's
/// grab band and the controls row follow the setting the session holds.
#[test]
fn what_stands_over_the_area_drops_with_it() {
    let _g = nj_base::testlock::serial();
    let _session = TempSession::new("osd-features-below");
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let pill = || crate::appkit::skip_pill::rect(crate::appkit::skip_pill::prompt_for(crate::metadata::Marker {
        kind: crate::metadata::MarkerKind::Intro, start_ms: 0, end_ms: 60_000, final_seg: false }), m);
    let (pill_above, ceil_above) = (pill(), sub_ceil_y());
    assert_eq!((below(), below_shift(), ctrl_y(), ceil_above), (false, 0.0, CTRL_Y, SUB_CEIL_Y), "Above at the default");
    assert!(ui_prefs::save(|p| p.osd_buttons_location = OsdButtonsLocation::Below));
    assert!(below());
    assert_eq!((below_shift(), ctrl_y()), (BELOW_SHIFT, BELOW_ROW_Y));
    assert_eq!(sub_ceil_y(), ceil_above + BELOW_SHIFT, "the captions' ceiling drops");
    assert!(sub_ceil_y() < seek_y(true), "and still clears the seek row");
    assert_eq!(pill().y, pill_above.y + BELOW_SHIFT, "the Skip pill drops");
    let card = |below| crate::appkit::up_next::layout_at(crate::appkit::up_next::Look { below, ..Default::default() }, 190.0, 200.0, 50.0).card;
    assert_eq!(card(true).y, card(false).y + BELOW_SHIFT, "the Up Next card drops");
    assert!(card(true).y + card(true).h < seek_y(true) && pill().y + pill().h < seek_y(true), "both clear the area");
    let menu_foot = theme::layout::PLAYER_MENU_BOTTOM + below_shift();
    assert!(menu_foot < seek_y(true) && menu_foot > theme::layout::PLAYER_MENU_BOTTOM, "the ... menu's foot drops, over the area");
    let band = scrub_hit_rect();
    assert!(band.y + band.h <= BELOW_ROW_Y, "the grab band clears the row under it");
    assert!((seek_track().cy() - seek_cy(true)).abs() < 1e-3);
    assert_eq!(SeekLook::of(&crate::catalog::session::peek().ui_prefs).below, true);
    assert!(!SeekLook::default().below, "the trailer transport keeps its seek row on the safe frame");
}

/// Each Hide switch off adds its control: Info and Favorite stand before Settings, Litefin's
/// order, and LEFT/RIGHT walk them; the favourite toggle is dimmed and skipped while nothing says
/// the item's state; Back is the header's.
#[test]
fn each_hide_switch_off_adds_its_control_to_the_row_and_the_walk() {
    let p = |edit: fn(&mut UiPrefs)| { let mut p = UiPrefs::default(); edit(&mut p); p };
    let base = Controls::for_item(true, true, true, false, true);
    let shown = |c: Controls| RIGHT_GROUP.into_iter().filter(|&i| btn_rect(c, i).is_some()).collect::<Vec<_>>();
    let default = base.arranged(&UiPrefs::default(), Some(false));
    assert_eq!(shown(default), [BTN_SUBTITLES, BTN_AUDIO, BTN_CHAPTERS, BTN_MORE], "today's row at the defaults");
    let info = base.arranged(&p(|p| p.osd_show_info = true), Some(false));
    assert_eq!(shown(info), [BTN_SUBTITLES, BTN_AUDIO, BTN_CHAPTERS, BTN_INFO, BTN_MORE]);
    let fav = base.arranged(&p(|p| p.osd_show_favorite = true), Some(true));
    assert_eq!(shown(fav), [BTN_SUBTITLES, BTN_AUDIO, BTN_CHAPTERS, BTN_FAVORITE, BTN_MORE]);
    let both = base.arranged(&p(|p| { p.osd_show_info = true; p.osd_show_favorite = true; }), Some(false));
    assert_eq!(shown(both), [BTN_SUBTITLES, BTN_AUDIO, BTN_CHAPTERS, BTN_INFO, BTN_FAVORITE, BTN_MORE]);
    let r = |c, i| btn_rect(c, i).unwrap();
    assert_eq!(r(both, BTN_MORE).x + r(both, BTN_MORE).w, OSD_RIGHT, "Settings still ends the row");
    assert!(r(both, BTN_INFO).x > r(both, BTN_CHAPTERS).x && r(both, BTN_FAVORITE).x > r(both, BTN_INFO).x);
    let slot = ControlSlot::Discs(both);
    assert_eq!(slot.neighbour(BTN_CHAPTERS, true), BTN_INFO);
    assert_eq!(slot.neighbour(BTN_INFO, true), BTN_FAVORITE);
    assert_eq!(slot.neighbour(BTN_FAVORITE, true), BTN_MORE);
    assert_eq!(slot.neighbour(BTN_MORE, false), BTN_FAVORITE);
    let unknown = ControlSlot::Discs(Controls { fav: None, ..both });
    assert!(btn_rect(Controls { fav: None, ..both }, BTN_FAVORITE).is_some() && !unknown.enabled(BTN_FAVORITE),
        "drawn, dimmed and not a stop while its state is unknown");
    assert_eq!(unknown.neighbour(BTN_INFO, true), BTN_MORE);
    assert!(!ControlSlot::Discs(default).enabled(BTN_INFO) && !ControlSlot::Discs(default).enabled(BTN_FAVORITE));
    assert_ne!(both.fingerprint(), default.fingerprint(), "a new row is a new frame");
    assert_ne!(Controls { fav: Some(true), ..both }.fingerprint(), both.fingerprint(), "and so is a flipped heart");
    // the header's back arrow: inside the safe frame, the title after it
    let safe = crate::ui::consts::SAFE;
    assert_eq!(safe.union(back_rect()), safe);
    assert_eq!(title_x(true), OSD_X + BACK_D + BACK_GAP);
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let row = TransportRow::new();
    let back = back_button(&row, false, &TransportLook::default());
    let runs = capture_runs(|| draw_header(Painter::recording(), osd::GRADIENT_FROM, "Sintel", "(2010)", None, None, Some(&back), m));
    assert_eq!(runs[0].at.x, title_x(true), "the title steps aside for the arrow");
    let runs = capture_runs(|| draw_header(Painter::recording(), osd::GRADIENT_FROM, "Sintel", "(2010)", None, None, None, m));
    assert_eq!(runs[0].at.x, OSD_X, "and stands where it did without it");
}

/// The favourite toggle's four faces, Litefin's states 1 to 4: the outline heart at rest and on
/// focus while the item is no favourite, the filled heart either way once it is, so OK on the
/// focused heart changes what it shows.
#[test]
fn the_focused_favourite_shows_its_state() {
    use crate::ui::icons::Icon;
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let look = TransportLook::default();
    let mut row = TransportRow::new();
    for _ in 0..120 {
        row.step(ControlSlot::Discs(everything()), 1, BTN_FAVORITE, 1.0 / 60.0);
    }
    let heart = |fav, focused: bool| {
        let c = Controls { fav: Some(fav), ..everything() };
        let at = btn_rect(c, BTN_FAVORITE).unwrap();
        let icons = crate::ui::draw_census::capture_icons(|| draw_controls(Painter::recording(), &row, c,
            focused.then_some(BTN_FAVORITE), true, false, None, &look, m));
        icons.into_iter().find(|(_, r, _)| overlaps(*r, at)).map(|(id, _, ink)| (id, ink)).unwrap()
    };
    assert_eq!(heart(false, false).0, Icon::Heart);
    assert_eq!(heart(false, true), (Icon::Heart, look.palette.focus_ink));
    assert_eq!(heart(true, false), (Icon::HeartFill, look.palette.on));
    assert_eq!(heart(true, true), (Icon::HeartFill, look.palette.focus_ink));
}

/// Combine Navigation Buttons takes the chapter and item buttons out of the row (rewind and
/// forward wear the chapter marks) and counts presses as Litefin does: one skips, two jump a
/// chapter, three or more an item.
#[test]
fn combined_navigation_drops_the_chapter_and_item_buttons_and_counts_presses() {
    let all = everything();
    let combined = Controls { combined: true, ..all };
    for i in [BTN_PREVIOUS, BTN_PREV_CHAPTER, BTN_NEXT_CHAPTER, BTN_NEXT] {
        assert_eq!(btn_rect(combined, i), None, "{i} leaves the row");
        assert!(!combined.enabled(i) && combined.can(i), "{i}: no stop, still what a count can reach");
    }
    assert_eq!(btn_rect(combined, BTN_REWIND).unwrap().x, OSD_X, "rewind leads the row");
    assert!(left_group_right(combined) < left_group_right(all), "Ends at moves up");
    let slot = ControlSlot::Discs(combined);
    assert_eq!(slot.neighbour(BTN_REWIND, false), BTN_REWIND, "nothing before rewind");
    assert_eq!(slot.neighbour(BTN_FORWARD, true), BTN_SUBTITLES);
    assert!(slot.combined() && !ControlSlot::Discs(all).combined());
    assert_eq!([1, 2, 3, 4].map(|n| combined_target(true, n)), [BTN_FORWARD, BTN_NEXT_CHAPTER, BTN_NEXT, BTN_NEXT]);
    assert_eq!([1, 2, 3].map(|n| combined_target(false, n)), [BTN_REWIND, BTN_PREV_CHAPTER, BTN_PREVIOUS]);
}

/// The back arrow pops on its own spring like the row's controls: it reports while it moves and
/// asks for nothing once it rests (`ui/CLAUDE.md`'s two tests for anything that animates; the
/// device half is the row's own fps scenes, which this spring rides with).
#[test]
fn the_back_arrows_focus_pop_reports_while_moving_and_is_silent_at_rest() {
    let _g = nj_base::testlock::serial();
    let slot = ControlSlot::Discs(Controls::NONE);
    let mut row = TransportRow::new();
    let (_, moving) = nj_machine::idle::scoped_motion(|| row.step(slot, FOCUS_BACK, BTN_PLAY, 1.0 / 60.0));
    assert!(moving, "the arriving pop must report motion");
    for _ in 0..240 {
        row.step(slot, FOCUS_BACK, BTN_PLAY, 1.0 / 60.0);
    }
    assert!((row.pop(BACK_POP, osd::FOCUS_SCALE) - osd::FOCUS_SCALE).abs() < 1e-3, "settles at 1.08");
    assert!((row.pop(BTN_PLAY, osd::FOCUS_SCALE) - 1.0).abs() < 1e-3, "the row rests");
    let (_, moving) = nj_machine::idle::scoped_motion(|| row.step(slot, FOCUS_BACK, BTN_PLAY, 1.0 / 60.0));
    assert!(!moving, "a settled arrow must not ask for frames");
    let (_, moving) = nj_machine::idle::scoped_motion(|| row.step(slot, 0, BTN_PLAY, 1.0 / 60.0));
    assert!(moving, "leaving it shrinks it back");
}

/// Hover Trickplay: the transport draws the seek tooltip at the pointer's time, and none without
/// one or a scrub.
#[test]
fn a_hover_time_draws_the_seek_tooltip() {
    let _g = nj_base::testlock::serial();
    let _session = TempSession::new("osd-features-hover");
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let store = crate::stores::metadata::MetadataStore::default();
    let ps = crate::route::PlaybackSession::IDLE;
    let hud = |hover| {
        let slot = slot(&ps, store.view());
        crate::ui::record_walk(|| capture_prims(|| draw_hud(&ps, 1.0, &TransportRow::new(), &mut Default::default(),
            &Default::default(), slot, Busy::None, 0, BTN_PLAY, 0, true, hover, m, store.view())))
    };
    assert!(!fills(&hud(None)).contains(&osd::TOOLTIP_FILL), "no tooltip without a scrub or a hover");
    assert!(fills(&hud(Some(30_000_000_000))).contains(&osd::TOOLTIP_FILL), "the hover's tooltip");
}
