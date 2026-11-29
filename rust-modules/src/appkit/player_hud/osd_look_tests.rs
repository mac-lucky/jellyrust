//! osd-look slice: Settings > Player OSD's look rows (`docs/litefin-settings.md` 6) as the HUD
//! and the Up Next card draw them. The defaults are proven against a census recorded before the
//! settings existed: every primitive (tag, rect, alpha, radii and colours) and every text run of
//! the header, the scrim, the controls row in its focus states, the seek row and the Up Next card.
use super::*;
use crate::catalog::session::UiPrefs;
use crate::ui::draw_census::{capture_prims, capture_runs, Prim, TextRun};
use nj_machine::machine::Measure;

const S: i64 = 1_000_000_000;

fn bar(knob: Knob) -> Playbar {
    Playbar { pos_ns: 446 * S, dur_ns: 888 * S, knob, waiting: false, now: 0 }
}

/// What `f` hands a recording painter: its primitives and its text runs.
fn census(f: impl FnOnce()) -> (Vec<Prim>, Vec<TextRun>) {
    let mut runs = Vec::new();
    let prims = capture_prims(|| runs = capture_runs(f));
    (prims, runs)
}

/// FNV-1a over `v`'s Debug form: a census is long, its digest is one number to pin.
fn digest<T: std::fmt::Debug>(v: &T) -> u64 {
    format!("{v:?}").bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

/// A row whose pop has settled on `btn`.
fn popped(btn: i32) -> TransportRow {
    let mut row = TransportRow::new();
    for _ in 0..120 {
        row.step(ControlSlot::Discs(Controls::NONE), 1, btn, 1.0 / 60.0);
    }
    row
}

fn up_next() -> crate::route::UpNext {
    crate::route::UpNext { season: 1, index: 4, ep_title: "Laura".into(), ..Default::default() }
}

/// The HUD at the default look, every surface the look settings reach.
fn default_hud(m: &dyn Measure) {
    let p = Painter::recording();
    let look = transport_look(&UiPrefs::default());
    draw_scrim_from(p, osd::gradient_from(UiPrefs::default().osd_gradient_opacity.fraction()), GRADIENT_TOP);
    draw_header(p, osd::gradient_from(0.75), "Caminandes", "- S01E03 - Llamigos (2016)", Some("21:04"), None, None, m);
    let all = Controls { previous: true, next: false, restart: true, chapters: true, ..Controls::NONE };
    let rest = TransportRow::new();
    draw_controls(p, &rest, all, None, true, true, Some(("Ends at 22:15", None)), &look, m);
    for btn in [BTN_PLAY, BTN_SUBTITLES, BTN_MORE, BTN_PREV_CHAPTER] {
        draw_controls(p, &popped(btn), all, Some(btn), btn == BTN_PLAY, true, Some(("Ends at 22:15", Some("-07:22"))), &look, m);
    }
    draw_controls(p, &rest, Controls::NONE, Some(BTN_PLAY), false, false, None, &look, m);
    for knob in [Knob::Tick, Knob::Focused, Knob::Held] {
        draw_seek_row(p, bar(knob), &[0.25, 0.5], SeekLook::of(&UiPrefs::default()));
    }
    draw_seek_row(p, Playbar { waiting: true, ..bar(Knob::Tick) }, &[], SeekLook::of(&UiPrefs::default()));
    let row = popped(crate::appkit::up_next::BTN_NEXT);
    let idle = crate::appkit::up_next::Countdown::default();
    for (focused, btn) in [(true, crate::appkit::up_next::BTN_NEXT), (true, crate::appkit::up_next::BTN_CREDITS), (false, 0)] {
        crate::appkit::up_next::draw_tile(&up_next(), 0, &row, &idle, p, focused, btn, 0, Default::default(), m);
    }
}

/// At the defaults the HUD and the Up Next card draw exactly what they drew before the look
/// settings: the census digest was recorded on the tree the settings were added to.
#[test]
fn the_default_look_draws_exactly_what_the_hud_drew_before_the_settings() {
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let (prims, runs) = census(|| default_hud(m));
    assert!(prims.len() > 50 && runs.len() > 30, "the census sees the HUD: {} primitives, {} runs", prims.len(), runs.len());
    assert_eq!((digest(&prims), digest(&runs)), (2_250_576_341_409_179_312, 7_246_089_810_781_453_591), "{prims:#?}");
}

// ---- the census, read back

fn f(v: u64) -> f32 {
    f32::from_bits(v as u32)
}

/// A recorded rounded rect's (radius, fill), a ring's (radius, stroke, ink), a ramp's (top, foot)
/// and a glyph's ink: the values each primitive declares.
fn rrects(prims: &[Prim]) -> Vec<(f32, [f32; 4])> {
    prims.iter().filter(|p| p.tag == 2).map(|p| (f(p.values[0]), [3, 4, 5, 6].map(|i| f(p.values[i])))).collect()
}
fn rings(prims: &[Prim]) -> Vec<(f32, f32, [f32; 4])> {
    prims.iter().filter(|p| p.tag == 3).map(|p| (f(p.values[0]), f(p.values[1]), [3, 4, 5, 6].map(|i| f(p.values[i])))).collect()
}
fn ramps(prims: &[Prim]) -> Vec<([f32; 4], [f32; 4])> {
    prims.iter().filter(|p| p.tag == 1).map(|p| ([2, 3, 4, 5].map(|i| f(p.values[i])), [7, 8, 9, 10].map(|i| f(p.values[i]))))
        .collect()
}
fn glyph_inks(prims: &[Prim]) -> Vec<[f32; 4]> {
    prims.iter().filter(|p| p.tag == 200).map(|p| [1, 2, 3, 4].map(|i| f(p.values[i]))).collect()
}

/// One OSD control drawn under `prefs`: focused or at rest, a toggle that is on or not.
fn one_button(prefs: &UiPrefs, focused: bool, active: bool) -> Vec<Prim> {
    let look = transport_look(prefs);
    let frame = Rect::new(100.0, 100.0, osd::BUTTON_D, osd::BUTTON_D);
    capture_prims(|| TransportButton::new(BTN_AUDIO, frame).focused(focused).active(active).ground(ControlGround::Unkeyed)
        .look(look).draw(&hud_env(), Painter::recording()))
}

fn with(edit: impl FnOnce(&mut UiPrefs)) -> UiPrefs {
    let mut p = UiPrefs::default();
    edit(&mut p);
    p
}

/// Every look row's default is what the HUD drew before the row: the household's look.
#[test]
fn each_look_default_is_the_look_the_hud_drew_before() {
    let p = UiPrefs::default();
    assert_eq!(transport_look(&p), TransportLook::default());
    assert_eq!(TransportLook::default().palette.focus_fill, osd::button_focus_fill());
    assert_eq!((TransportLook::default().palette.focus_ink, TransportLook::default().palette.on), (osd::button_focus_ink(), osd::button_active_ink()));
    assert_eq!(TransportLook::default().focus_border, None, "the household's hidden focus border");
    let seek = SeekLook::of(&p);
    assert_eq!((seek.thumb, seek.fill), (osd::THUMB_INK, osd::seek_fill()));
    assert_eq!(osd::gradient_from(p.osd_gradient_opacity.fraction()), osd::GRADIENT_FROM);
    assert_eq!(p.osd_track_menu_opacity.fraction(), osd::TRACK_MENU_DIM);
    assert!(!Controls::NONE.laid_out(p.osd_layout).centered);
    assert_eq!(crate::appkit::up_next::Look::of(&p), crate::appkit::up_next::Look::default());
    assert_eq!(serde_json::to_string(&p).unwrap(), "{}", "nothing is written at the defaults");
}

/// OSD Button Shape reaches the focused face: its corners, and whether it is filled at all.
#[test]
fn the_button_shape_reaches_the_focused_face() {
    use crate::catalog::session::OsdButtonShape;
    let d = osd::BUTTON_D;
    for (shape, want) in [(OsdButtonShape::Circle, Some(d * 0.5)), (OsdButtonShape::RoundedSquare, Some(osd::BUTTON_SQUARE_RAD)),
        (OsdButtonShape::Squircle, Some(d * osd::BUTTON_SQUIRCLE_RAD)), (OsdButtonShape::Outline, None), (OsdButtonShape::IconOnly, None)] {
        let prims = one_button(&with(|p| p.osd_button_shape = shape), true, false);
        assert_eq!(rrects(&prims).first().map(|r| r.0), want, "{shape:?}: the focused fill's corner");
        assert_eq!(glyph_inks(&prims), [osd::button_focus_ink()], "{shape:?}: the focused ink either way");
    }
    // a focus border follows the shape's corner, and Icon only draws none
    let bordered = |shape| one_button(&with(|p| { p.osd_button_shape = shape; p.osd_focus_border = crate::catalog::session::OsdFocusBorder::White; }), true, false);
    assert_eq!(rings(&bordered(OsdButtonShape::RoundedSquare)), [(osd::BUTTON_SQUARE_RAD, osd::BUTTON_FOCUS_BORDER_W, osd::BUTTON_BORDER_WHITE)]);
    assert_eq!(rings(&bordered(OsdButtonShape::Outline)).len(), 1, "Outline is the border alone");
    assert!(rrects(&bordered(OsdButtonShape::Outline)).is_empty());
    assert!(rings(&bordered(OsdButtonShape::IconOnly)).is_empty() && rrects(&bordered(OsdButtonShape::IconOnly)).is_empty());
}

/// OSD Unfocused Button Style reaches a control at rest, never a toggle that is on (Litefin's
/// `:not(.active)`), and never the focused face.
#[test]
fn the_unfocused_style_reaches_a_control_at_rest() {
    use crate::catalog::session::OsdUnfocusedStyle;
    let rest = |style, active| one_button(&with(|p| p.osd_unfocused_style = style), false, active);
    assert!(rrects(&rest(OsdUnfocusedStyle::IconOnly, false)).is_empty() && rings(&rest(OsdUnfocusedStyle::IconOnly, false)).is_empty());
    assert_eq!(rings(&rest(OsdUnfocusedStyle::Outline, false)), [(osd::BUTTON_D * 0.5, osd::BUTTON_REST_RING_W, osd::BUTTON_REST_RING)]);
    assert_eq!(rrects(&rest(OsdUnfocusedStyle::SemiTransparent, false)), [(osd::BUTTON_D * 0.5, osd::BUTTON_REST_FILL)]);
    for style in OsdUnfocusedStyle::LADDER {
        assert!(rrects(&rest(style, true)).is_empty() && rings(&rest(style, true)).is_empty(), "{style:?}: an active toggle is bare");
        let focused = one_button(&with(|p| p.osd_unfocused_style = style), true, false);
        assert_eq!(rrects(&focused), [(osd::BUTTON_D * 0.5, osd::button_focus_fill())], "{style:?}: focus keeps its own face");
    }
}

/// OSD Button Style picks the focused face's fill and ink and the active toggle's ink; OSD Focus
/// Border Style picks the border, Follow global being none under the household's global look.
#[test]
fn the_button_style_and_focus_border_pick_their_roles() {
    use crate::catalog::session::{OsdButtonStyle as S, OsdFocusBorder as B};
    for (style, palette) in [(S::FollowGlobal, osd::buttons_theme_default()), (S::ThemeDefault, osd::buttons_theme_default()),
        (S::ThemeInverted, osd::buttons_theme_inverted()), (S::MonochromeBw, osd::BUTTONS_MONOCHROME_BW),
        (S::MonochromeWb, osd::BUTTONS_MONOCHROME_WB), (S::WhiteAccent, osd::buttons_white_accent()),
        (S::BlackAccent, osd::buttons_black_accent()), (S::AccentWhite, osd::buttons_accent_white()),
        (S::AccentBlack, osd::buttons_accent_black())] {
        let prefs = with(|p| p.osd_button_style = style);
        let focused = one_button(&prefs, true, false);
        assert_eq!((rrects(&focused)[0].1, glyph_inks(&focused)[0]), (palette.focus_fill, palette.focus_ink), "{style:?}");
        assert_eq!(glyph_inks(&one_button(&prefs, false, true)), [palette.on], "{style:?}: a toggle that is on");
        assert_eq!(glyph_inks(&one_button(&prefs, false, false)), [osd::BUTTON_IDLE_INK], "{style:?}: at rest, white");
        let border = |b| transport_look(&with(|p| { p.osd_button_style = style; p.osd_focus_border = b; })).focus_border;
        assert_eq!(border(B::FollowGlobal), (style != S::FollowGlobal).then_some(palette.focus_border), "{style:?}");
        assert_eq!(border(B::Hidden), None);
        assert_eq!(border(B::FollowTheme), Some(palette.focus_border));
        assert_eq!(border(B::Inverted), Some(palette.inverted_border));
        assert_eq!((border(B::White), border(B::Black)), (Some(osd::BUTTON_BORDER_WHITE), Some(osd::BUTTON_BORDER_BLACK)));
    }
    let drawn = one_button(&with(|p| { p.osd_button_style = S::ThemeDefault; }), true, false);
    assert_eq!(rings(&drawn), [(osd::BUTTON_D * 0.5, osd::BUTTON_FOCUS_BORDER_W, osd::button_focus_ink())],
        "an explicit theme accent draws its lavender focus border");
}

/// OSD Seek Bar Thumb and Progress Color reach the thumb and the played part.
#[test]
fn the_seek_inks_reach_the_thumb_and_the_fill() {
    use crate::catalog::session::{OsdProgressColor, OsdSeekInk, OsdThumbColor};
    for (ink, role) in [(OsdSeekInk::White, osd::SEEK_INK_WHITE), (OsdSeekInk::Black, osd::SEEK_INK_BLACK),
        (OsdSeekInk::ThemeAccent, osd::seek_ink_accent()), (OsdSeekInk::ThemeInverted, osd::seek_ink_inverted())] {
        let prefs = with(|p| { p.osd_thumb_color = OsdThumbColor(ink); p.osd_progress_color = OsdProgressColor(ink); });
        let fills = rrects(&capture_prims(|| draw_seek_row(Painter::recording(), bar(Knob::Focused), &[], SeekLook::of(&prefs))));
        // the track, the played part, the thumb
        assert_eq!(fills.iter().map(|r| r.1).collect::<Vec<_>>(), [osd::SEEK_TRACK, role, role], "{ink:?}");
    }
    assert_eq!(OsdThumbColor::LADDER[0], OsdThumbColor::default());
    assert_eq!(OsdProgressColor::LADDER[0], OsdProgressColor::default(), "Litefin lists each default first");
}

/// display-look slice: Theme accent is the global primary button's fill and Theme inverted its
/// focused fill (`player-osd.css`: `--jf-btn-primary-bg`, `--jf-btn-primary-focus-bg`), so
/// Settings > Display's Button Style reaches the played part and the thumb; under Theme Accent
/// both are the accent the seek bar always drew.
#[test]
fn the_theme_seek_inks_follow_the_global_button_style() {
    use crate::catalog::session::{OsdProgressColor, OsdSeekInk, OsdThumbColor};
    use crate::ui::theme::{self, wear_look_for_test, ButtonStyle, Look};
    // the played part and the thumb, past the track
    let drawn = |ink: OsdSeekInk| {
        let prefs = with(|p| { p.osd_thumb_color = OsdThumbColor(ink); p.osd_progress_color = OsdProgressColor(ink); });
        let fills = rrects(&capture_prims(|| draw_seek_row(Painter::recording(), bar(Knob::Focused), &[], SeekLook::of(&prefs))));
        fills[1..].iter().map(|r| r.1).collect::<Vec<_>>()
    };
    let accent = osd::seek_fill();
    assert_eq!((drawn(OsdSeekInk::ThemeAccent), drawn(OsdSeekInk::ThemeInverted)), (vec![accent; 2], vec![accent; 2]),
        "Theme Accent: the accent, as before");
    for style in ButtonStyle::ALL {
        let _look = wear_look_for_test(Look { buttons: style, ..Look::DEFAULT });
        let b = theme::primary_button();
        assert_eq!(drawn(OsdSeekInk::ThemeAccent), vec![b.fill; 2], "{style:?}: the primary fill");
        assert_eq!(drawn(OsdSeekInk::ThemeInverted), vec![b.focus_fill; 2], "{style:?}: the primary focused fill");
    }
}

/// OSD Background Gradient Opacity reaches both ramps: black at its weight, to transparent.
#[test]
fn the_gradient_opacity_reaches_both_ramps() {
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let from = osd::gradient_from(crate::catalog::session::OsdGradientOpacity(40).fraction());
    let prims = capture_prims(|| {
        draw_scrim_from(Painter::recording(), from, GRADIENT_TOP);
        draw_header(Painter::recording(), from, "Sintel", "", None, None, None, m);
    });
    assert_eq!(ramps(&prims), [(osd::GRADIENT_TO, from), (from, osd::GRADIENT_TO)], "the bottom rises, the header falls");
    assert_eq!(from[3], 0.40);
    assert_eq!(osd::gradient_from(0.0)[3], 0.0, "0 % draws no shading");
}

/// OSD Layout Centered puts the transport group's middle on the screen's, "Ends at" at the row's
/// left edge, and leaves the right group and the focus walk where they were.
#[test]
fn the_centered_layout_centres_the_transport_group() {
    use crate::catalog::session::OsdLayout;
    let all = Controls { previous: true, next: true, restart: true, chapters: true, ..Controls::NONE };
    let centred = all.laid_out(OsdLayout::Centered);
    let group = |c: Controls| LEFT_GROUP.iter().filter_map(|&i| btn_rect(c, i)).reduce(|a, b| a.union(b)).unwrap();
    assert_eq!(group(all).x, OSD_X);
    assert!((group(centred).cx() - SCR_W * 0.5).abs() < 0.01, "centred: {:?}", group(centred));
    for i in RIGHT_GROUP {
        assert_eq!(btn_rect(centred, i), btn_rect(all, i), "the right group stays");
    }
    assert_eq!((ends_at_x(all), ends_at_x(centred)), (left_group_right(all) + ENDS_AT_GAP, OSD_X + COMPANION_GAP));
    assert!(btn_rect(centred, BTN_SUBTITLES).unwrap().x > group(centred).x + group(centred).w, "no overlap");
    assert_eq!(ControlSlot::Discs(centred).neighbour(BTN_PLAY, true), ControlSlot::Discs(all).neighbour(BTN_PLAY, true));
    assert_ne!(centred.fingerprint(), all.fingerprint(), "a layout change is a new row");
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let runs = capture_runs(|| draw_controls(Painter::recording(), &TransportRow::new(), centred, None, false, false,
        Some(("Ends at 13:36", None)), &TransportLook::default(), m));
    assert_eq!(runs[0].at.x, OSD_X + COMPANION_GAP);
    let safe = crate::ui::consts::SAFE;
    assert_eq!(safe.union(group(centred)), safe, "inside the safe frame");
}

/// The live paths read the saved look, not the defaults their leaves fall back to: `slot` lays the
/// row out as OSD Layout says, and `draw_hud` draws both ramps, the focused control and the thumb
/// from the session's Settings.
#[test]
fn the_saved_look_reaches_the_live_slot_and_hud() {
    use crate::catalog::session::{ui_prefs, OsdButtonStyle, OsdGradientOpacity, OsdLayout, OsdSeekInk, OsdThumbColor, TempSession};
    let _g = nj_base::testlock::serial();
    let _session = TempSession::new("osd-look-live-hud");
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let store = crate::stores::metadata::MetadataStore::default();
    let ps = crate::route::PlaybackSession::IDLE;
    let hud = || {
        let slot = slot(&ps, store.view());
        let ControlSlot::Discs(c) = slot else { panic!("an idle player's row is the discs") };
        let prims = crate::ui::record_walk(|| capture_prims(|| draw_hud(&ps, 1.0, &popped(BTN_SUBTITLES), &mut Default::default(),
            &Default::default(), slot, Busy::None, 1, BTN_SUBTITLES, 0, true, None, m, store.view())));
        (c, prims)
    };
    let inverted = osd::buttons_theme_inverted().focus_fill;
    let (c, prims) = hud();
    assert!(!c.centered);
    assert_eq!(ramps(&prims), [(osd::GRADIENT_TO, osd::GRADIENT_FROM), (osd::GRADIENT_FROM, osd::GRADIENT_TO)]);
    assert!(!rrects(&prims).iter().any(|r| r.1 == inverted || r.1 == osd::SEEK_INK_BLACK), "neither ink at the defaults");
    assert!(ui_prefs::save(|p| {
        p.osd_layout = OsdLayout::Centered;
        p.osd_gradient_opacity = OsdGradientOpacity(40);
        p.osd_button_style = OsdButtonStyle::ThemeInverted;
        p.osd_thumb_color = OsdThumbColor(OsdSeekInk::Black);
    }));
    let (c, prims) = hud();
    assert!(c.centered, "slot lays the row out as OSD Layout says");
    let from = osd::gradient_from(0.40);
    assert_eq!(ramps(&prims), [(osd::GRADIENT_TO, from), (from, osd::GRADIENT_TO)], "both ramps at 40 %");
    let fills = rrects(&prims);
    assert!(fills.iter().any(|r| r.1 == inverted), "the focused control's face: {fills:?}");
    assert!(fills.iter().any(|r| r.1 == osd::SEEK_INK_BLACK), "the thumb's ink: {fills:?}");
}

/// `row_slot` carries the card's Settings on the Up Next slot it resolves, from the credits marker
/// and from a time trigger alike, so the live card and its hit rects follow them.
#[test]
fn the_up_next_slot_carries_the_cards_settings() {
    use crate::catalog::session::{NextUpTrigger, UpNextScale, UpNextStyle};
    use crate::metadata::{Marker, MarkerKind, Playhead};
    let want = crate::appkit::up_next::Look { style: UpNextStyle::NoImage, scale: UpNextScale(150), below: false };
    let credits = [Marker { kind: MarkerKind::Credits, start_ms: 800_000, end_ms: 888_000, final_seg: true }];
    let head = Playhead { playing: true, pos_ns: 875 * S, dur_ns: 888 * S };
    for trigger in [NextUpTrigger::Default, NextUpTrigger::Last20] {
        let prefs = with(|p| { p.up_next_style = want.style; p.up_next_scale = want.scale; p.next_up_trigger = trigger; });
        let slot = row_slot(&credits, &|_| false, head, true, crate::route::NextEpisodeMode::Countdown, &prefs);
        assert!(matches!(slot, ControlSlot::UpNext(_, look) if look == want), "{trigger:?}");
    }
}

// ---- the Up Next card's style and scale

fn card(look: crate::appkit::up_next::Look) -> (Vec<Prim>, Vec<TextRun>) {
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let row = popped(crate::appkit::up_next::BTN_NEXT);
    census(|| crate::appkit::up_next::draw_tile(&up_next(), 0, &row, &crate::appkit::up_next::Countdown::default(),
        Painter::recording(), true, crate::appkit::up_next::BTN_NEXT, 0, look, m))
}

/// Up Next Style No image drops the still and its badge and starts the text where the still was.
#[test]
fn no_image_drops_the_still_and_moves_the_text_into_its_place() {
    use crate::appkit::up_next::{layout, Look};
    use crate::catalog::session::UpNextStyle;
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let normal = Look::default();
    let bare = Look { style: UpNextStyle::NoImage, ..normal };
    let (l, b) = (layout(normal, m), layout(bare, m));
    assert_eq!(b.info.x, l.thumb.x, "the text starts where the still was");
    assert_eq!((b.card, b.next, b.hide), (l.card, l.next, l.hide), "the card and its buttons stay put");
    let (with_still, without) = (card(normal), card(bare));
    assert!(with_still.1.iter().any(|r| r.text == "S1:E4"), "the still's badge");
    assert!(!without.1.iter().any(|r| r.text == "S1:E4"));
    assert_eq!(rrects(&without.0).len() + 2, rrects(&with_still.0).len(), "no still ground, no badge");
}

/// Up Next Scale grows the card from its right edge and its foot's 270, the type on the rungs
/// nearest Litefin's em sizes, the width capped at 42 % of the screen; every scale keeps the card
/// above the controls row and inside the safe frame.
#[test]
fn the_up_next_scale_grows_the_card_and_its_type() {
    use crate::appkit::up_next::{layout, Look};
    use crate::catalog::session::UpNextScale;
    use theme::size::lf;
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    let at = |k| Look { scale: UpNextScale(k), ..Look::default() };
    let widths: Vec<f32> = [100, 125, 150].map(|k| layout(at(k), m).card.w).to_vec();
    assert_eq!(widths, [600.0, 750.0, SCR_W * 0.42]);
    for (k, sizes) in [(100, [lf::S16, lf::S20, lf::S18]), (125, [lf::S18, lf::S25, lf::S24]), (150, [lf::S21, lf::S30, lf::S28])] {
        let l = layout(at(k), m);
        assert_eq!(l.card.x + l.card.w, CTRL_RIGHT, "{k}: the right edge holds");
        assert!((l.card.y + l.card.h - (SCR_H - 270.0 * f32::from(k) / 100.0)).abs() < 0.01, "{k}: the foot rises with the card");
        assert!(l.card.y > crate::ui::consts::MARGIN_Y && l.card.y + l.card.h < CTRL_Y, "{k}: above the controls row");
        let runs = card(at(k)).1;
        let size = |t: &str| runs.iter().find(|r| r.text.starts_with(t)).map(|r| r.size).unwrap();
        assert_eq!([size("UP NEXT"), size(&crate::ui::fmt::episode_kicker(1, 4, "Laura")), size(nj_platform::i18n::msg::widgets_next_episode())],
            sizes, "{k}: label, title and button rungs");
    }
    assert_eq!(UpNextScale::LADDER, [100, 125, 150]);
}

/// At every Up Next scale and in every shipped language the two buttons sit inside the card's
/// padding, so they are drawn and hit-tested on the card, never over the video past its left edge:
/// a pair wider than the 42 % cap widens the card from its right edge, and only then.
#[test]
fn the_up_next_buttons_stay_inside_the_card_in_every_language_and_scale() {
    use crate::appkit::up_next::{layout, Look};
    use crate::catalog::session::UpNextScale;
    let m = &nj_base::fontcov::advances::ShippedMeasure;
    for language in nj_platform::i18n::SHIPPED {
        let _guard = nj_platform::i18n::language_on_this_thread_for_test(language);
        for &k in UpNextScale::LADDER {
            let l = layout(Look { scale: UpNextScale(k), ..Look::default() }, m);
            let (tag, pad) = (language.tag(), l.card.x + l.card.w - (l.hide.x + l.hide.w));
            assert!(l.next.x - l.card.x >= pad - 0.01, "{tag} {k}: {:?} out of {:?}", l.next, l.card);
            assert_eq!(l.card.x + l.card.w, CTRL_RIGHT, "{tag} {k}: the right edge holds");
            let capped = (600.0 * f32::from(k) / 100.0).min(SCR_W * 0.42);
            let pair = l.hide.x + l.hide.w - l.next.x;
            assert!((l.card.w - capped.max(pair + 2.0 * pad)).abs() < 0.01, "{tag} {k}: {} wide for a {pair} pair", l.card.w);
            assert!(k != 100 || l.card.w == 600.0, "{tag}: the default card keeps its 600");
        }
    }
}

// ---- display-look slice
/// Follow global is Settings > Display's Button style and, while the button style follows too,
/// its Focus border style; an OSD button style of its own keeps its own palette and border.
#[test]
fn follow_global_follows_the_display_button_and_focus_border_styles() {
    use crate::catalog::session::ui_prefs::{ButtonStyle as G, FocusBorderStyle as F};
    use crate::catalog::session::{OsdButtonStyle as S, OsdFocusBorder as B};
    for (global, palette) in [(G::ThemeDefault, osd::buttons_theme_default()), (G::ThemeInverted, osd::buttons_theme_inverted()),
        (G::MonochromeBw, osd::BUTTONS_MONOCHROME_BW), (G::MonochromeWb, osd::BUTTONS_MONOCHROME_WB),
        (G::WhiteAccent, osd::buttons_white_accent()), (G::BlackAccent, osd::buttons_black_accent()),
        (G::AccentWhite, osd::buttons_accent_white()), (G::AccentBlack, osd::buttons_accent_black())] {
        let look = |edit: fn(&mut UiPrefs)| transport_look(&with(|p| { p.button_style = global; edit(p); }));
        assert_eq!(look(|_| {}).palette, osd::ButtonPalette { focus_fill: palette.on, ..palette },
            "{global:?}: Follow global draws the Display style, focused on its primary fill");
        assert_eq!(look(|p| p.osd_button_style = S::MonochromeWb).palette, osd::BUTTONS_MONOCHROME_WB, "{global:?}: its own style wins");
        for (border, want) in [(F::Hidden, None), (F::FollowTheme, Some(palette.focus_border)), (F::Inverted, Some(palette.inverted_border)),
            (F::White, Some(osd::BUTTON_BORDER_WHITE)), (F::Black, Some(osd::BUTTON_BORDER_BLACK))] {
            let followed = transport_look(&with(|p| { p.button_style = global; p.focus_border_style = border; }));
            assert_eq!(followed.focus_border, want, "{global:?} {border:?}");
            let own = transport_look(&with(|p| {
                p.button_style = global;
                p.focus_border_style = border;
                p.osd_button_style = S::ThemeDefault;
            }));
            assert_eq!(own.focus_border, Some(osd::buttons_theme_default().focus_border), "{global:?} {border:?}: its own border");
            let hidden = transport_look(&with(|p| { p.focus_border_style = border; p.osd_focus_border = B::Hidden; }));
            assert_eq!(hidden.focus_border, None, "{border:?}: the OSD's own Hidden wins");
        }
    }
}

// ---- followups slice
/// Follow global fills a focused control with the Display button style's primary fill (Litefin's
/// follow-global OSD reads `--jf-osd-btn-focus-bg: var(--jf-btn-primary-bg)`, `player-osd.css`),
/// not the OSD style's focused shade, and keeps that style's focus ink; an OSD button style of its
/// own keeps its own shade, and the default is the theme's accent either way.
#[test]
fn follow_global_focuses_on_the_display_styles_primary_fill() {
    use crate::catalog::session::ui_prefs::ButtonStyle as G;
    use crate::catalog::session::OsdButtonStyle as S;
    use crate::ui::theme::{wear_look_for_test, ButtonStyle as T, Look};
    let _g = nj_base::testlock::serial();
    for (global, worn, own) in [(G::ThemeDefault, T::ThemeDefault, osd::buttons_theme_default()),
        (G::ThemeInverted, T::ThemeInverted, osd::buttons_theme_inverted()), (G::MonochromeBw, T::MonochromeBw, osd::BUTTONS_MONOCHROME_BW),
        (G::MonochromeWb, T::MonochromeWb, osd::BUTTONS_MONOCHROME_WB), (G::WhiteAccent, T::WhiteAccent, osd::buttons_white_accent()),
        (G::BlackAccent, T::BlackAccent, osd::buttons_black_accent()), (G::AccentWhite, T::AccentWhite, osd::buttons_accent_white()),
        (G::AccentBlack, T::AccentBlack, osd::buttons_accent_black())] {
        let _look = wear_look_for_test(Look { buttons: worn, ..Look::DEFAULT });
        let followed = transport_look(&with(|p| p.button_style = global)).palette;
        assert_eq!(followed.focus_fill, crate::ui::theme::primary_button().fill, "{global:?}: the primary fill");
        assert_eq!((followed.on, followed.focus_ink, followed.focus_border), (own.on, own.focus_ink, own.focus_border),
            "{global:?}: the rest of the style's palette");
        let mine = transport_look(&with(|p| { p.button_style = global; p.osd_button_style = S::MonochromeBw; })).palette;
        assert_eq!(mine, osd::BUTTONS_MONOCHROME_BW, "{global:?}: an OSD style of its own keeps its focused shade");
    }
    assert_eq!(transport_look(&UiPrefs::default()).palette, osd::buttons_theme_default(), "the default is unchanged");
}
// ---- end followups slice
