//! The browse-look slice's shared drawing: the hero's indicator styles, its text vignette and
//! BlurHash fill, and the rail's Sidebar look and its instant mode. Each default draws exactly what
//! every build before the settings drew; each option reaches the draw.

use super::*;
#[allow(unused_imports)]
use super::test_support::*;
use crate::ui::draw_census::capture;

fn dots(style: DotStyle, active: usize) -> PageDots {
    PageDots::new(5).style(style).active(active).right_at(1840.0, 534.0)
}

/// The default style is the dots every build drew: five 8px circles 10 apart, the right edge where
/// the pager is placed.
#[test]
fn the_default_indicator_is_todays_dots() {
    let d = dots(DotStyle::default(), 2);
    assert_eq!(d.style, DotStyle::Dots);
    let r = d.rects();
    assert_eq!(r.len(), 5);
    assert!(r.iter().all(|r| r.w == 8.0 && r.h == 8.0 && r.y == 534.0));
    assert_eq!(r[1].x - r[0].x, 18.0);
    assert_eq!(r[4].x + 8.0, 1840.0, "right-aligned on the pager's edge");
}

/// Lines share Litefin's 280-wide row as 3px segments on the dots' foot; Progress pills are 8 tall
/// with the current one 32 long, and its fill follows the switch timer.
#[test]
fn each_indicator_style_reaches_the_draw() {
    let _serial = nj_base::testlock::serial();
    let env = Env::inert();
    let lines = dots(DotStyle::Lines, 1);
    let r = lines.rects();
    assert_eq!((r[0].h, r[0].y + 3.0), (3.0, 542.0), "3px segments on the dots' foot");
    assert!((r[4].x + r[4].w - r[0].x - 280.0).abs() < 1e-3 && (r[4].x + r[4].w - 1840.0).abs() < 1e-3);
    assert!(r.iter().all(|s| (s.w - r[0].w).abs() < 1e-3), "segments share the row");
    // many slides keep 24 wide segments and grow the row leftward from the pager's right edge
    let many = PageDots::new(20).style(DotStyle::Lines).right_at(1840.0, 534.0);
    let r = many.rects();
    assert!(r.iter().all(|s| s.w == 24.0), "{:?}", r[0]);
    assert_eq!((many.width(), r[19].x + 24.0), (20.0 * 24.0 + 19.0 * 8.0, 1840.0));
    let pills = dots(DotStyle::Progress(0.5), 2);
    let r = pills.rects();
    assert_eq!(r.iter().map(|r| r.w).collect::<Vec<_>>(), [8.0, 8.0, 32.0, 8.0, 8.0]);
    assert_eq!(r[1].x - r[0].x, 20.0, "12 apart");
    assert_eq!(r[4].x + 8.0, 1840.0);
    let fill = |f: f32| capture(|| dots(DotStyle::Progress(f), 2).draw(&env, Painter::recording()));
    let half = fill(0.5);
    assert_eq!(half.len(), 6, "five pills and the active one's fill");
    assert_eq!(half[3].1.w, 16.0, "half of the 32 long pill");
    assert_eq!(fill(0.0).len(), 5, "an empty pill draws no fill");
    assert_eq!(fill(1.0)[3].1.w, 32.0);
    assert_eq!(capture(|| dots(DotStyle::Dots, 0).draw(&env, Painter::recording())).len(), 5);
}

/// Text Vignette Contrast: Transparent (the default) draws nothing; a level draws Litefin's shade
/// over the left 65% of the slide at its calibrated alphas.
#[test]
fn the_text_vignette_follows_its_level() {
    let _serial = nj_base::testlock::serial();
    assert_eq!(vignette_alphas(0), None);
    assert_eq!(vignette_alphas(70), Some((0.72, 0.40)));
    assert_eq!(vignette_alphas(90), Some((0.96, 0.65)));
    assert_eq!(vignette_alphas(30), Some((0.3, 0.15)));
    let draws = |level| capture(|| hero_backdrop_dressed(Painter::recording(), &[], HeroDress { fill: None, vignette: level }));
    assert!(draws(0).is_empty(), "no art and no vignette: nothing");
    let v = draws(50);
    assert_eq!(v.len(), 2);
    assert_eq!(v[1].1.x + v[1].1.w, 0.65 * crate::ui::consts::SCR_W);
    assert_eq!(v[0].1.h, crate::ui::landing_hero::HEIGHT);
}

/// theme-light slice: on Light Classic's light page every Text Vignette Contrast level draws its
/// pale wash (its own page; the copy is its ink, as on Frost and Paper), never the black
/// vignette, faded down the hero with the art's own vertical mask instead of the two full-height
/// quads that would end in a seam.
#[test]
fn light_classics_vignette_fades_down_the_hero() {
    use crate::ui::draw_census::{capture_prims, declares};
    let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, theme::Mode::ClassicLight, false, false);
    let prims = |level| capture_prims(|| hero_backdrop_dressed(Painter::recording(), &[], HeroDress { fill: None, vignette: level }));
    for level in [0, 10, 70, 90] {
        let wash = prims(level);
        assert!(wash.len() > 2 && declares(&wash, theme::surface_app()), "{level}: the page's own wash, masked");
        let black = vignette_alphas(level).is_some_and(|(start, _)| declares(&wash, theme::scrim(start)));
        assert!(!black, "{level}: no black vignette");
    }
}

/// theme-light slice: **a light canvas's rail stays legible over its hero.** The rail is
/// transparent there and its icons are the canvas's dark inks: on Frost, Paper and Light Classic,
/// at every Text Vignette Contrast level and under a dark BlurHash fill, every idle and active icon
/// holds 3:1 over what stands behind it anywhere in the rail's band. Black keeps its vignette from
/// the screen's edge.
#[test]
fn a_light_canvas_keeps_its_rail_legible_over_the_hero() {
    use crate::ui::draw_census::{capture_prims, contrast, ground_at};
    use theme::sidebar as sb;
    let dark = [[0.05; 3]; 4];
    for mode in [theme::Mode::Frost, theme::Mode::Paper, theme::Mode::ClassicLight] {
        let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, mode, false, false);
        let page = theme::surface_app();
        for (level, fill) in [(0, None), (30, None), (70, None), (90, None), (0, Some(dark)), (70, Some(dark)), (90, Some(dark))] {
            let prims = capture_prims(|| hero_backdrop_dressed(Painter::recording(), &[], HeroDress { fill, vignette: level }));
            let mut y = RAIL_BAND_TOP;
            while y < RAIL_BAND_BOTTOM {
                for x in [36.0, 50.0, 64.0] {
                    let under = ground_at(&prims, page, x, y);
                    let squircle = theme::mix(under, sb::squircle_active(), sb::squircle_active()[3]);
                    for (what, c) in [("idle", contrast(sb::icon_idle(), under)), ("idle white", contrast(sb::icon_idle_white(), under)),
                        ("active", contrast(sb::icon_active(), squircle))] {
                        assert!(c >= 3.0, "{mode:?} level {level} fill {}: the {what} icon at ({x}, {y}) reads {c:.2}:1", fill.is_some());
                    }
                }
                y += 16.0;
            }
        }
    }
    let _black = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, theme::Mode::Black, false, false);
    let prims = capture_prims(|| hero_backdrop_dressed(Painter::recording(), &[], HeroDress { fill: None, vignette: 70 }));
    assert_eq!(prims[0].at.x, 0.0);
}

/// theme-light slice: **on a light canvas the BlurHash fill's shade fades down the hero** with the
/// art's vertical mask, as the vignette does: the hero's foot is the page across the whole width
/// (no seam where the rows' ground begins), and the card captions in its lower band keep the
/// page's dark ink legible. A dark mode's shade stays whole to the foot.
#[test]
fn a_light_canvas_fades_the_fills_shade_into_its_page() {
    use crate::ui::draw_census::{capture_prims, contrast, ground_at};
    use crate::ui::landing_hero::HEIGHT;
    let dark = [[0.05; 3]; 4];
    for (mode, level) in [(theme::Mode::ClassicLight, 90), (theme::Mode::ClassicLight, 0), (theme::Mode::Frost, 90), (theme::Mode::Paper, 0)] {
        let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, mode, false, false);
        let page = theme::surface_app();
        let prims = capture_prims(|| hero_backdrop_dressed(Painter::recording(), &[], HeroDress { fill: Some(dark), vignette: level }));
        for x in [180.0, 600.0, 1200.0, 1800.0] {
            let foot = ground_at(&prims, page, x, HEIGHT - 0.5);
            assert!((0..3).all(|i| (foot[i] - page[i]).abs() < 0.01), "{mode:?} {level}: the foot at x {x} is {foot:?}, the page {page:?}");
            for y in [880.0, 888.0, 900.0] {
                let c = contrast(theme::text_primary(), ground_at(&prims, page, x, y));
                assert!(c >= 4.5, "{mode:?} {level}: a caption's ink at ({x}, {y}) reads {c:.2}:1");
            }
        }
    }
    let _ember = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, theme::Mode::Ember, false, false);
    let shaded = theme::mix(theme::surface_app(), theme::scrim(1.0), FILL_SHADE[0].1);
    assert_eq!(fill_ground(dark, theme::scrim(1.0), 0.0, HEIGHT), shaded, "a dark mode's shade is whole at the foot");
}

/// BlurHash Color Fill: off (the default) the ground is the bare one; on, the slide's colours
/// fill the whole hero, feathered into the page at its foot and shaded on the text side.
#[test]
fn the_blurhash_fill_grounds_the_slide_in_its_colours() {
    let _serial = nj_base::testlock::serial();
    let art = [HeroArt { tex: 1, size: (1280.0, 720.0), zoom: 1.0, a: 1.0 }];
    let bare = capture(|| hero_backdrop(Painter::recording(), &art));
    assert_eq!(bare, capture(|| hero_backdrop_dressed(Painter::recording(), &art, HeroDress::default())),
        "the default dress is the bare ground");
    let red = [[0.8, 0.1, 0.1]; 4];
    let filled = capture(|| hero_backdrop_dressed(Painter::recording(), &art, HeroDress { fill: Some(red), vignette: 0 }));
    assert!(filled.len() > bare.len());
    let left = filled.iter().find(|(_, r)| r.x == 0.0 && r.y == 0.0).expect("the fill reaches the slide's top left");
    assert!(left.1.w > 0.0);
    let g = |x: f32, y: f32| fill_ground(red, theme::scrim(1.0), x, y);
    let top_right = g(crate::ui::consts::SCR_W, 0.0);
    assert!((top_right[0] - 0.8).abs() < 1e-3, "unshaded and unfeathered at the top right: the colour itself");
    assert!(g(0.0, 0.0)[0] < 0.1, "shaded on the text side");
    assert_eq!(g(1800.0, crate::ui::landing_hero::HEIGHT)[..3], theme::surface_app()[..3], "feathered into the page at the foot");
    assert!(g(1800.0, 300.0)[0] > 0.7 && g(1800.0, 800.0)[0] < g(1800.0, 600.0)[0], "whole to 42% from the foot, fading below");
}

/// Sidebar Items Alignment moves the block in its band; the default is today's centred block.
#[test]
fn the_rail_aligns_its_block() {
    assert_eq!(RailLook::default().align, RailAlign::Center);
    for i in 0..6 {
        assert_eq!(rail_item_rect_in(i, 6, RailAlign::Center), rail_item_rect(i, 6));
    }
    assert_eq!(rail_item_rect_in(0, 6, RailAlign::Top).y, 120.0, "under the logo header");
    assert_eq!(rail_item_rect_in(5, 6, RailAlign::Bottom).y + 72.0, RAIL_AVATAR.y - 20.0, "above the footer's padding");
    assert_eq!(rail_item_rect_in(0, 20, RailAlign::Bottom).y, 120.0, "an overflowing block starts at the top");
}

/// Sidebar Selected and Unselected Color and Collapsed Sidebar Color pick their roles; the defaults
/// are today's white, grey and no plate.
#[test]
fn the_rail_inks_and_plate_follow_their_settings() {
    let _serial = nj_base::testlock::serial();
    use theme::sidebar as sb;
    let d = RailLook::default();
    assert_eq!((d.selected_ink(), d.idle_ink(), d.plate_fill()), (sb::icon_active(), sb::icon_idle(), None));
    let inks = [RailInk::White, RailInk::Accent, RailInk::Grey, RailInk::Black].map(|selected| RailLook { selected, ..d }.selected_ink());
    assert_eq!(inks, [sb::icon_active(), sb::icon_accent(), sb::icon_grey(), sb::ICON_BLACK]);
    let idle = [RailIdleInk::Grey, RailIdleInk::White, RailIdleInk::Black, RailIdleInk::Accent].map(|idle| RailLook { idle, ..d }.idle_ink());
    assert_eq!(idle, [sb::icon_idle(), sb::icon_active(), sb::ICON_BLACK, sb::icon_accent()]);
    let plates = [RailPlate::Theme, RailPlate::Black, RailPlate::Semi, RailPlate::TintedSemi, RailPlate::Transparent]
        .map(|plate| RailLook { plate, ..d }.plate_fill());
    assert_eq!(plates, [Some(sb::plate_theme()), Some(sb::PLATE_BLACK), Some(sb::PLATE_SEMI), Some(sb::plate_tinted()), None]);
    // the plate is drawn behind the whole rail, and only when one is picked
    let plate = |look| capture(|| draw_rail_plate(Painter::recording(), look));
    assert!(plate(d).is_empty());
    let black = plate(RailLook { plate: RailPlate::Black, ..d });
    assert_eq!(black.iter().map(|(_, r)| (r.x, r.y, r.w, r.h)).collect::<Vec<_>>(), [(0.0, 0.0, sb::RAIL_W, crate::ui::consts::SCR_H)]);
    // Sidebar Icon Shadows lays a soft shadow under the logo (an icon's own is its mask)
    let logo = |look| capture(|| draw_rail_logo(Painter::recording(), 1, look));
    assert_eq!(logo(d).len(), 1, "the logo alone");
    let shadowed = logo(RailLook { shadows: true, ..d });
    assert_eq!(shadowed.len(), 2);
    assert!(shadowed[0].1.y > RAIL_LOGO.y - RAIL_SHADOW_BLUR, "dropped below the logo");
}

/// **Disable Sidebar Animation, the two motion tests**: animated (the default), focus arriving
/// takes frames and reports motion until it rests; instant, the item reaches its focus state in
/// the frame focus moves, reports that one change, and is silent after.
#[test]
fn the_instant_rail_lands_in_one_frame_and_then_rests() {
    let _serial = serial_for_motion();
    let at = |slot| RailFocus { slot: Some(slot), ..RailFocus::default() };
    let mut animated = RailRender::new();
    animated.update(5, 0, at(1), DT);
    assert!(animated.slot_focus(1) < 0.5, "the default pop travels");
    let ((), moving) = nj_machine::idle::scoped_motion(|| animated.update(5, 0, at(1), DT));
    assert!(moving, "and reports itself while it does");
    let mut instant = RailRender::new();
    instant.set_instant(true);
    nj_machine::idle::take_local_damage();
    let ((), moving) = nj_machine::idle::scoped_motion(|| instant.update(5, 0, at(1), DT));
    assert!(!moving && nj_machine::idle::take_local_damage() > 0, "one change, damage rather than motion, so the frame presents");
    assert_eq!(instant.slot_focus(1), 1.0, "at once, with no overshoot");
    let ((), moving) = nj_machine::idle::scoped_motion(|| instant.update(5, 0, at(1), DT));
    assert!(!moving && nj_machine::idle::take_local_damage() == 0, "and then nothing at all");
    instant.update(5, 3, RailFocus { row: Some(0), ..RailFocus::default() }, DT);
    assert!(instant.open_amount() == 1.0 && instant.slot_focus(1) == 0.0, "the popover opens whole");
    nj_machine::idle::take_local_damage();
    let ((), moving) = nj_machine::idle::scoped_motion(|| instant.update(5, 3, RailFocus { row: Some(0), ..RailFocus::default() }, DT));
    assert!(!moving && nj_machine::idle::take_local_damage() == 0, "an open instant popover is silent");
}

/// The whole rail drawn under a non-default Sidebar look: every item stands where its alignment
/// puts it, the current page's mark wears Sidebar Selected Color's ink and the others (the
/// account's included) Sidebar Unselected Color's, each with Sidebar Icon Shadows' soft copies
/// under it in the shadow's ink; at the defaults the marks are today's white and grey, unshadowed.
#[test]
fn the_rail_draw_wears_the_sidebar_look() {
    use crate::ui::draw_census::capture_icons;
    use crate::ui::icons::Icon;
    use theme::sidebar as sb;
    let _serial = nj_base::testlock::serial();
    let entry = |icon, icon_on| RailEntry { icon, icon_on, label: CString::new("x").unwrap(), label_w: 10.0, wide: CString::new("x").unwrap() };
    let items = [entry(Icon::Home, Icon::HomeFill), entry(Icon::Search, Icon::SearchFill), entry(Icon::Settings, Icon::SettingsFill)];
    let name = CString::new("Viewer").unwrap();
    let avatar = AvatarRead { src: 0, thumb: "", name: &name, name_w: 40.0, wide: &name };
    let rail = RailRender::new();
    rail.logo.set(1); // a texture already uploaded: the host has no GL
    let drawn = |look: RailLook| {
        let read = RailRead { items: &items, active: Some(1), avatar, rows: &[], row_active: None, opener: 0, look, extra: RailExtra::default() };
        capture_icons(|| rail.draw(Painter::recording(), read))
    };
    let marks = |look| drawn(look).into_iter().filter(|(_, _, ink)| *ink != shadow_tap()).collect::<Vec<_>>();
    let today = marks(RailLook::default());
    assert_eq!(today.iter().map(|m| m.0).collect::<Vec<_>>(), [Icon::Home, Icon::SearchFill, Icon::Settings, Icon::Account]);
    assert_eq!(today.iter().map(|m| m.2).collect::<Vec<_>>(), [sb::icon_idle(), sb::icon_active(), sb::icon_idle(), sb::icon_idle()]);
    assert_eq!(drawn(RailLook::default()).len(), 4, "no shadows by default");
    for (i, m) in today.iter().take(3).enumerate() {
        assert_eq!((m.1.cx(), m.1.cy()), (rail_item_rect(i, 3).cx(), rail_item_rect(i, 3).cy()), "item {i} centred in its slot");
    }
    let look = RailLook { align: RailAlign::Top, selected: RailInk::Accent, idle: RailIdleInk::Black, shadows: true, ..RailLook::default() };
    let all = drawn(look);
    let dressed = marks(look);
    assert_eq!(dressed.iter().map(|m| m.2).collect::<Vec<_>>(), [sb::ICON_BLACK, sb::icon_accent(), sb::ICON_BLACK, sb::ICON_BLACK]);
    for (i, m) in dressed.iter().take(3).enumerate() {
        let slot = rail_item_rect_in(i, 3, RailAlign::Top);
        assert_eq!((m.1.cx(), m.1.cy()), (slot.cx(), slot.cy()), "item {i} where Top puts it");
    }
    assert_eq!(all.len(), 4 * 5, "four shadow copies under each of the four marks");
    let shadows: Vec<_> = all.iter().filter(|(_, _, ink)| *ink == shadow_tap()).collect();
    let mean = shadows[..4].iter().map(|s| s.1.cy()).sum::<f32>() / 4.0;
    assert!((mean - dressed[0].1.cy() - RAIL_SHADOW_DY).abs() < 1e-3, "spread about a point 2 below the mark");
    assert!(shadows[..4].iter().all(|s| s.0 == Icon::Home), "a mark's shadow is its own glyph");
}

fn shadow_tap() -> [f32; 4] {
    let ink = theme::sidebar::ICON_SHADOW;
    theme::with_a(ink, ink[3] / RAIL_SHADOW_TAPS.len() as f32 * 2.0)
}
