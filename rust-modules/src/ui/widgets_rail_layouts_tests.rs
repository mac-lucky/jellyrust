//! sidebar-features slice: the other rails' geometry, motion and draw.

use super::super::test_support::*;
use super::*;
use crate::ui::draw_census::{capture, capture_icons};

fn look(layout: RailLayout) -> RailLook {
    RailLook { layout, ..RailLook::default() }
}

fn entries(n: usize) -> Vec<RailEntry> {
    (0..n).map(|_| RailEntry { icon: Icon::Home, icon_on: Icon::HomeFill, label: CString::new("Home").unwrap(), label_w: 40.0,
        wide: CString::new("Home").unwrap() }).collect()
}

/// **The default column is today's rail number for number**: Modern Collapsed with nothing extra
/// is `rail_item_rect_in` at every length and alignment, the logo is `RAIL_LOGO`, and the draw
/// keeps its own path for it.
#[test]
fn the_default_column_is_todays_rail() {
    for align in [RailAlign::Top, RailAlign::Center, RailAlign::Bottom] {
        for n in 1..=11 {
            let col = RailColumn::new(RailLook { align, ..RailLook::default() }, n, RailParts::default());
            for i in 0..n {
                assert_eq!(col.item(i), rail_item_rect_in(i, n, align), "{align:?} {n} items, slot {i}");
            }
        }
    }
    let col = RailColumn::new(RailLook::default(), 6, RailParts::default());
    assert_eq!(col.logo(), RAIL_LOGO);
    assert_eq!(col.band(), (120.0, 968.0));
    let items = entries(6);
    let name = CString::new("Viewer").unwrap();
    let avatar = AvatarRead { src: 0, thumb: "", name: &name, name_w: 40.0, wide: &name };
    let read = RailRead { items: &items, active: None, avatar, rows: &[], row_active: None, opener: 0, look: RailLook::default(),
        extra: RailExtra::default() };
    assert!(read.plain(), "the default rail draws as every build did");
    for l in [RailLayout::Classic, RailLayout::Modern, RailLayout::FloatingButtons, RailLayout::FloatingIsland] {
        assert!(!RailRead { look: look(l), ..read }.plain(), "{l:?}");
    }
    assert!(!RailRead { look: RailLook { hidden: true, ..RailLook::default() }, ..read }.plain());
    assert!(!RailRead { extra: RailExtra { back: Some((&name, 10.0)), ..RailExtra::default() }, ..read }.plain());
}

/// **Each layout's geometry**: Floating Island's 72 header with no margin, 60-tall items on a 64
/// pitch and its capsule at x 18, 64 wide, 6 over and under the items; the back control's 52 row
/// under the logo moves the band down; a hidden logo frees its header; the classic header's 45 and
/// the modern rows open inline push the items after them down.
#[test]
fn each_layout_lays_its_column_where_litefin_does() {
    let island = RailColumn::new(look(RailLayout::FloatingIsland), 6, RailParts::default());
    assert_eq!(island.logo_slot(), Rect::new(0.0, 20.0, 100.0, 72.0));
    assert_eq!(island.logo().cy(), 56.0);
    assert_eq!(island.band(), (92.0, 968.0));
    let (a, b) = (island.item(0), island.item(1));
    assert_eq!((a.h, b.y - a.y), (60.0, 64.0));
    let pill = island.island_pill();
    assert_eq!((pill.x, pill.w), (18.0, 64.0));
    assert_eq!((a.y - pill.y, pill.y + pill.h - (island.item(5).y + 60.0)), (8.0, 8.0), "6 of padding and the 2 of margin");
    assert_eq!(pill.cy(), (92.0 + 968.0) * 0.5, "the capsule is centred in the band");
    let plain = RailColumn::new(RailLook::default(), 6, RailParts::default());
    let back = RailColumn::new(RailLook::default(), 6, RailParts { back: true, ..RailParts::default() });
    assert_eq!(back.back_slot(), Rect::new(0.0, 120.0, 100.0, 52.0), "under the logo's header and its 20");
    assert_eq!(back.band().0, 172.0);
    assert_eq!(back.item(0).y - plain.item(0).y, 26.0, "the centred block moves half the back row down");
    let bare = RailColumn::new(RailLook { logo_hidden: true, ..RailLook::default() }, 6, RailParts::default());
    assert_eq!(bare.band().0, 20.0, "no logo: the band starts under the padding");
    let classic = RailColumn::new(RailLook { layout: RailLayout::Classic, align: RailAlign::Top, ..RailLook::default() }, 6,
        RailParts { header: Some(4), ..RailParts::default() });
    assert_eq!(classic.item(3).y, 120.0 + 3.0 * 72.0);
    assert_eq!(classic.header(), Some(Rect::new(0.0, 120.0 + 4.0 * 72.0, 350.0, 45.0)));
    assert_eq!(classic.item(4).y, 120.0 + 4.0 * 72.0 + 45.0, "the header stands over the libraries");
    let modern = RailColumn::new(RailLook { layout: RailLayout::Modern, align: RailAlign::Top, ..RailLook::default() }, 6,
        RailParts { inline: Some((2, 3)), ..RailParts::default() });
    assert_eq!(modern.row(0), Rect::new(20.0, 120.0 + 3.0 * 72.0, 310.0, 60.0), "under Libraries, inside the 20 padding");
    assert_eq!(modern.row(2).y, 120.0 + 3.0 * 72.0 + 120.0);
    assert_eq!(modern.item(3).y, 120.0 + 3.0 * 72.0 + 180.0, "the items under it move down past the rows");
    assert_eq!(modern.item(2).y, 120.0 + 2.0 * 72.0);
}

/// A column taller than its band starts at the band's top and keeps the focused item centred,
/// never scrolling past either end.
#[test]
fn an_overflowing_column_scrolls_to_keep_focus_in_the_band() {
    let n = 20;
    let at = |focus| RailColumn::new(RailLook::default(), n, RailParts { focus, ..RailParts::default() });
    assert_eq!(at(None).item(0).y, 120.0, "from the top");
    assert!(at(None).overflows());
    for i in 0..n {
        let col = at(Some(RailSpot::Item(i)));
        let r = col.item(i);
        let (top, bottom) = col.band();
        assert!(r.y >= top && r.y + r.h <= bottom, "item {i} in view: {r:?}");
        assert!(col.item(0).y <= top && col.item(n - 1).y + 72.0 >= bottom, "no gap past either end at {i}");
    }
    assert_eq!(at(Some(RailSpot::Item(10))).item(10).cy(), 544.0, "centred mid-list");
}

/// **The sidebar opens and a hidden rail comes in, and both rest** (the two host tests anything
/// that animates owes): each reports motion while it travels, lands, and then asks for nothing;
/// Disable Sidebar Animation lands both in the frame.
#[test]
fn the_sidebar_opens_and_reveals_and_then_rests() {
    let _serial = serial_for_motion();
    let mut rail = RailRender::new();
    for _ in 0..3 { rail.update(5, 0, RailFocus::default(), DT); }
    let ((), moving) = nj_machine::idle::scoped_motion(|| rail.update(5, 0, RailFocus::default(), DT));
    assert!(!moving, "the default rail never moves on its own");
    rail.set_shape(true, true);
    let ((), moving) = nj_machine::idle::scoped_motion(|| rail.update(5, 0, RailFocus::default(), DT));
    assert!(moving && rail.expand_amount() > 0.0 && rail.expand_amount() < 1.0, "opening travels");
    let mut peak = 0.0f32;
    for _ in 0..90 { rail.update(5, 0, RailFocus::default(), DT); peak = peak.max(rail.expand_amount()); }
    assert!(peak <= 1.0 + 1e-4, "no overshoot, as Litefin's deceleration has none");
    assert!((rail.expand_amount() - 1.0).abs() < 1e-3);
    for _ in 0..60 { rail.update(5, 0, RailFocus::default(), DT); }
    let ((), moving) = nj_machine::idle::scoped_motion(|| rail.update(5, 0, RailFocus::default(), DT));
    assert!(!moving, "an open sidebar at rest is silent");
    // a hidden rail goes out, then comes in when focus does
    rail.set_shape(false, false);
    let ((), moving) = nj_machine::idle::scoped_motion(|| rail.update(5, 0, RailFocus::default(), DT));
    assert!(moving, "it slides out");
    for _ in 0..120 { rail.update(5, 0, RailFocus::default(), DT); }
    assert!(rail.reveal_amount() < 1e-3 && rail.expand_amount() < 1e-3);
    let ((), moving) = nj_machine::idle::scoped_motion(|| rail.update(5, 0, RailFocus::default(), DT));
    assert!(!moving, "a hidden rail at rest is silent");
    rail.set_shape(false, true);
    let ((), moving) = nj_machine::idle::scoped_motion(|| rail.update(5, 0, RailFocus::default(), DT));
    assert!(moving && rail.reveal_amount() > 0.0, "and comes in");
    let mut instant = RailRender::new();
    instant.set_instant(true);
    instant.set_shape(true, false);
    instant.update(5, 0, RailFocus::default(), DT);
    assert_eq!((instant.expand_amount(), instant.reveal_amount()), (1.0, 0.0), "Disable Sidebar Animation lands in the frame");
    let ((), moving) = nj_machine::idle::scoped_motion(|| instant.update(5, 0, RailFocus::default(), DT));
    assert!(!moving);
}

/// The classic focus bar appears where focus is, slides between rows and fades when focus leaves.
#[test]
fn the_classic_bar_slides_to_focus_and_fades_out() {
    let _serial = serial_for_motion();
    let mut rail = RailRender::new();
    rail.set_bar(Some(300.0));
    rail.update(5, 0, RailFocus::default(), DT);
    assert_eq!(rail.bar_y.pos, 300.0, "it appears on the row, not sliding from elsewhere");
    for _ in 0..30 { rail.update(5, 0, RailFocus::default(), DT); }
    rail.set_bar(Some(372.0));
    rail.update(5, 0, RailFocus::default(), DT);
    assert!(rail.bar_y.pos > 300.0 && rail.bar_y.pos < 372.0, "and slides to the next");
    for _ in 0..60 { rail.update(5, 0, RailFocus::default(), DT); }
    assert!((rail.bar_y.pos - 372.0).abs() < 0.5);
    rail.set_bar(None);
    for _ in 0..60 { rail.update(5, 0, RailFocus::default(), DT); }
    assert!(rail.bar_a.pos < 0.01, "focus off the column: gone");
    for _ in 0..60 { rail.update(5, 0, RailFocus::default(), DT); }
    let ((), moving) = nj_machine::idle::scoped_motion(|| rail.update(5, 0, RailFocus::default(), DT));
    assert!(!moving);
}

/// **Expanded Sidebar Color, per value, in Black and in a light mode**: an open sidebar is grounded
/// in its colour and a shut one in the collapsed colour; a hidden rail wears the expanded colour
/// whatever its layout; the 350 panel opens from the 100 rail.
#[test]
fn expanded_sidebar_color_grounds_an_open_or_hidden_rail() {
    let _serial = nj_base::testlock::serial();
    use theme::Mode;
    for mode in [Mode::Black, Mode::Frost] {
        let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, mode, false, false);
        // the ground each value names, written out rather than asked of `plate_fill`
        let theme_ground = sb::plate_theme();
        let light = |c: [f32; 4]| c[0] + c[1] + c[2] > 1.5;
        assert_eq!(light(theme_ground), mode == Mode::Frost, "{mode:?}: Theme is the mode's own sidebar ground");
        for (plate, want) in [(RailPlate::Theme, Some(theme_ground)), (RailPlate::Black, Some(sb::PLATE_BLACK)),
            (RailPlate::Semi, Some(sb::PLATE_SEMI)), (RailPlate::TintedSemi, Some(sb::plate_tinted())), (RailPlate::Transparent, None)] {
            for layout in [RailLayout::Classic, RailLayout::Modern] {
                let l = RailLook { layout, expanded_plate: plate, ..RailLook::default() };
                let mut rail = RailRender::new();
                rail.set_instant(true);
                rail.set_shape(true, true);
                rail.update(5, 0, RailFocus::default(), DT);
                let fr = rail.frame(l);
                assert_eq!((fr.plate, fr.panel.w, fr.sx), (want, 350.0, 0.0), "{mode:?} {layout:?} {plate:?}: open");
                rail.set_shape(false, true);
                rail.update(5, 0, RailFocus::default(), DT);
                let fr = rail.frame(l);
                assert_eq!((fr.plate, fr.panel.w, fr.sx), (None, 100.0, -250.0), "{mode:?} {layout:?}: shut is the collapsed colour");
            }
            let hidden = RailLook { layout: RailLayout::ModernCollapsed, expanded_plate: plate, hidden: true, ..RailLook::default() };
            assert_eq!(RailRender::new().frame(hidden).plate, want, "{mode:?} {plate:?}: a hidden rail on the expanded ground");
        }
    }
}

/// **The open sidebar's words fit in every shipped language**: each nav name beside its icon at
/// 22.4px in its 230 column, the account's fallback names, the back control's open label and its
/// pill, and the classic My Media caps across the 350 sidebar. Library and account names are the
/// server's, elided to the same column.
#[test]
fn the_open_sidebars_words_fit_every_shipped_language() {
    let _serial = nj_base::testlock::serial();
    use crate::ui::fit::HEADROOM;
    use nj_base::fontcov::advances::ShippedMeasure;
    use nj_machine::machine::Measure;
    use nj_platform::i18n::{language_on_this_thread_for_test, msg, SHIPPED};
    let m = ShippedMeasure;
    let mut out = Vec::new();
    for language in SHIPPED {
        let _guard = language_on_this_thread_for_test(language);
        let tag = language.tag();
        let mut fits = |what: &str, text: &str, sz: c_int, bold: bool, room: f32| {
            let w = m.width_str(text, sz, bold);
            if w > room * HEADROOM { out.push(format!("{tag}: {what} {text:?} is {w:.0}px of {room:.0}")); }
        };
        for name in [msg::sidebar_home(), msg::sidebar_discover(), msg::sidebar_favorites(), msg::sidebar_search(), msg::sidebar_random(),
            msg::sidebar_libraries(), msg::sidebar_settings(), msg::settings_account_title(), msg::settings_account_sign_in()] {
            fits("name", name, RAIL_WIDE_TEXT, true, sb::EXPANDED_TEXT_MAX);
        }
        fits("back", msg::settings_back(), RAIL_BACK_TEXT, true, sb::EXPANDED_TEXT_MAX - 2.0);
        fits("back pill", msg::settings_back(), RAIL_TEXT, true, RAIL_LABEL_TEXT_MAX);
        fits("header", &msg::home_my_media().to_uppercase(), RAIL_HEADER_TEXT, false, sb::EXPANDED_W - 2.0 * sb::HEADER_LIST_PAD_X);
    }
    assert!(out.is_empty(), "{out:#?}");
}

/// **Always Hidden**: at rest the rail is off screen and draws nothing; focus on it brings the 100
/// rail in (an opening layout's whole 350 sidebar), and Always Collapsed keeps an opening layout
/// shut.
#[test]
fn a_hidden_rail_rests_off_screen_and_focus_brings_it_in() {
    let _serial = serial_for_motion();
    let items = entries(4);
    let name = CString::new("Viewer").unwrap();
    let avatar = AvatarRead { src: 0, thumb: "", name: &name, name_w: 40.0, wide: &name };
    let hidden = RailLook { hidden: true, ..RailLook::default() };
    let read = RailRead { items: &items, active: Some(0), avatar, rows: &[], row_active: None, opener: 0, look: hidden,
        extra: RailExtra::default() };
    let mut rail = RailRender::new();
    rail.logo.set(1);
    rail.set_instant(true);
    rail.set_shape(false, false);
    rail.update(5, 0, RailFocus::default(), DT);
    assert_eq!(rail.frame(hidden).dx, -100.0);
    assert!(capture(|| rail.draw(Painter::recording(), read)).is_empty(), "nothing on screen at rest");
    rail.set_shape(false, true);
    rail.update(5, 0, RailFocus { slot: Some(0), ..RailFocus::default() }, DT);
    assert_eq!(rail.frame(hidden).dx, 0.0, "in, where the rail stands");
    let marks = capture_icons(|| rail.draw(Painter::recording(), read));
    assert_eq!(marks.len(), 5, "four items and the account");
    assert_eq!((marks[0].1.cx(), marks[0].1.cy()), (50.0, rail_item_rect(0, 4).cy()));
    let classic = RailLook { layout: RailLayout::Classic, hidden: true, ..RailLook::default() };
    rail.set_shape(false, false);
    rail.update(5, 0, RailFocus::default(), DT);
    assert_eq!(rail.frame(classic).dx, -350.0, "an opening layout hides its whole sidebar");
    rail.set_shape(true, true);
    rail.update(5, 0, RailFocus::default(), DT);
    assert_eq!((rail.frame(classic).dx, rail.frame(classic).e), (0.0, 1.0));
    let fixed = RailLook { layout: RailLayout::Modern, fixed: true, ..RailLook::default() };
    assert_eq!(rail.frame(fixed).e, 0.0, "Always Collapsed: shut whatever focus does");
    assert!(!fixed.opens());
}

/// The rail's marks in each layout's dress, at rest and focused: Floating Buttons on its plates in
/// the action ink, Floating Island in the action ink growing 1.22 into the accent, Modern in its
/// capsule, Classic beside its name.
#[test]
fn each_layout_inks_and_pops_its_marks_as_litefin_does() {
    let _serial = serial_for_motion();
    let items = entries(3);
    let name = CString::new("Viewer").unwrap();
    let avatar = AvatarRead { src: 0, thumb: "", name: &name, name_w: 40.0, wide: &name };
    for layout in [RailLayout::FloatingButtons, RailLayout::FloatingIsland, RailLayout::Modern, RailLayout::Classic] {
        let l = look(layout);
        let read = RailRead { items: &items, active: Some(1), avatar, rows: &[], row_active: None, opener: 0, look: l,
            extra: RailExtra::default() };
        let mut rail = RailRender::new();
        rail.logo.set(1); // a texture already uploaded: the host has no GL
        rail.set_instant(true);
        rail.update(4, 0, RailFocus { slot: Some(2), ..RailFocus::default() }, DT);
        let marks = capture_icons(|| rail.draw(Painter::recording(), read));
        assert_eq!(marks.len(), 4, "{layout:?}: three items and the account");
        let col = RailColumn::new(l, 3, RailParts::default());
        for (i, m) in marks.iter().take(3).enumerate() {
            assert_eq!((m.1.cx(), m.1.cy()), (col.item(i).cx(), col.item(i).cy()), "{layout:?} item {i} centred in its slot");
        }
        let (idle, active, focused) = (marks[0].2, marks[1].2, marks[2].2);
        let near = |a: [f32; 4], b: [f32; 4]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-5);
        let (want_idle, want_focus) = match layout {
            RailLayout::FloatingButtons => (theme::control_idle_ink(), sb::icon_focus()),
            RailLayout::FloatingIsland => (theme::control_idle_ink(), sb::icon_accent()),
            _ => (sb::icon_idle(), sb::icon_focus()),
        };
        assert!(near(idle, want_idle) && near(active, sb::icon_active()) && near(focused, want_focus), "{layout:?}: {idle:?} {active:?} {focused:?}");
        let pop = match layout {
            RailLayout::FloatingIsland => sb::ISLAND_FOCUS_SCALE,
            RailLayout::Classic => 1.0,
            _ => sb::FOCUS_SCALE,
        };
        assert!((marks[2].1.w - sb::ICON * pop).abs() < 1e-3, "{layout:?}: the focused mark pops {pop}");
    }
}

/// **The logo as a control and Sidebar Logo Color**: the colour tile is a texture; the other three
/// are the one-colour mark in the accent, white or black; as a control the logo pops and names
/// what it stands for in the pill.
#[test]
fn the_logo_draws_its_colour_and_names_what_it_stands_for() {
    let _serial = serial_for_motion();
    let items = entries(3);
    let name = CString::new("Viewer").unwrap();
    let settings = CString::new("Settings").unwrap();
    let avatar = AvatarRead { src: 0, thumb: "", name: &name, name_w: 40.0, wide: &name };
    let mut rail = RailRender::new();
    rail.logo.set(1);
    for (ink, want) in [(RailLogoInk::Accent, sb::logo_accent()), (RailLogoInk::White, sb::LOGO_WHITE), (RailLogoInk::Black, sb::LOGO_BLACK)] {
        let read = RailRead { items: &items, active: None, avatar, rows: &[], row_active: None, opener: 0,
            look: RailLook { logo: ink, ..RailLook::default() }, extra: RailExtra::default() };
        let marks = capture_icons(|| rail.draw(Painter::recording(), read));
        assert_eq!((marks[0].0, marks[0].1, marks[0].2), (Icon::BrandMark, RAIL_LOGO, want), "{ink:?}");
    }
    let read = RailRead { items: &items, active: None, avatar, rows: &[], row_active: None, opener: 0, look: RailLook::default(),
        extra: RailExtra { logo: Some((&settings, 60.0)), ..RailExtra::default() } };
    rail.set_instant(true);
    rail.update(4, 0, RailFocus { logo: true, ..RailFocus::default() }, DT);
    assert_eq!(rail.logo_focus(), 1.0);
    let drawn = capture(|| rail.draw(Painter::recording(), read));
    let label = rail_label_rect(RailColumn::new(RailLook::default(), 3, RailParts::default()).logo_slot(), 60.0);
    assert!(drawn.iter().any(|(_, r)| *r == label), "the name pill beside the logo");
    let sq = centred(RAIL_LOGO, sb::SQUIRCLE).scaled(sb::FOCUS_SCALE);
    assert!(drawn.iter().any(|(_, r)| (r.w - sq.w).abs() < 1e-3 && (r.cx() - 50.0).abs() < 1e-3), "the accent squircle under it, popped");
    let hidden = RailRead { look: RailLook { logo_hidden: true, ..RailLook::default() }, ..read };
    assert!(capture_icons(|| rail.draw(Painter::recording(), hidden)).iter().all(|m| m.0 != Icon::BrandMark));
}

/// The back control: its glyph in a 36 circle under the logo, its name in the pill under focus.
#[test]
fn the_back_control_stands_under_the_logo() {
    let _serial = serial_for_motion();
    let items = entries(3);
    let name = CString::new("Viewer").unwrap();
    let back = CString::new("Back").unwrap();
    let avatar = AvatarRead { src: 0, thumb: "", name: &name, name_w: 40.0, wide: &name };
    let read = RailRead { items: &items, active: None, avatar, rows: &[], row_active: None, opener: 0, look: RailLook::default(),
        extra: RailExtra { back: Some((&back, 40.0)), ..RailExtra::default() } };
    let mut rail = RailRender::new();
    rail.logo.set(1);
    rail.set_instant(true);
    rail.update(4, 0, RailFocus { back: true, ..RailFocus::default() }, DT);
    let marks = capture_icons(|| rail.draw(Painter::recording(), read));
    let glyph = marks.iter().find(|m| m.0 == Icon::ChevronLeft).expect("the back glyph");
    assert_eq!((glyph.1.cx(), glyph.1.cy()), (50.0, 120.0 + 26.0));
    assert_eq!(glyph.2, sb::back_glyph(true));
    let col = RailColumn::new(RailLook::default(), 3, RailParts { back: true, ..RailParts::default() });
    assert_eq!(marks.iter().find(|m| m.0 == Icon::Home).unwrap().1.cy(), col.item(0).cy(), "the items stand under it");
    let drawn = capture(|| rail.draw(Painter::recording(), read));
    assert!(drawn.iter().any(|(_, r)| *r == rail_label_rect(col.back_slot(), 40.0)), "named in the pill");
}

/// **The account menu lifts the avatar in its rail's dress**: over the dim it is drawn as the rail
/// itself draws it in every other layout (Classic's ink with no squircle, Floating Buttons on its
/// plate), not as Modern Collapsed's mark.
#[test]
fn the_lifted_avatar_wears_its_rails_dress() {
    let _serial = serial_for_motion();
    let items = entries(3);
    let name = CString::new("Viewer").unwrap();
    let avatar = AvatarRead { src: 0, thumb: "", name: &name, name_w: 40.0, wide: &name };
    for layout in [RailLayout::FloatingButtons, RailLayout::FloatingIsland, RailLayout::Modern, RailLayout::Classic] {
        let l = look(layout);
        let read = RailRead { items: &items, active: Some(0), avatar, rows: &[], row_active: None, opener: 0, look: l,
            extra: RailExtra::default() };
        let mut rail = RailRender::new();
        rail.logo.set(1);
        rail.set_instant(true);
        rail.update(4, 0, RailFocus { slot: Some(3), ..RailFocus::default() }, DT);
        let f = rail.slot_focus(3);
        use crate::ui::draw_census::capture_prims as prims;
        let own = prims(|| rail.draw(Painter::recording(), read));
        let lifted = prims(|| rail.lift_avatar(Painter::recording(), avatar, f, l));
        assert!(!lifted.is_empty() && lifted.iter().all(|prim| own.contains(prim)), "{layout:?}: {lifted:?} is not the rail's own avatar");
        let plain = prims(|| draw_rail_avatar(Painter::recording(), avatar, f, l));
        assert_ne!(lifted, plain, "{layout:?}: not Modern Collapsed's mark");
        let mark = capture_icons(|| rail.lift_avatar(Painter::recording(), avatar, f, l));
        assert_eq!(mark.iter().map(|m| m.0).collect::<Vec<_>>(), [Icon::AccountFill], "{layout:?}: the focused account mark");
    }
}

/// **Classic Always Collapsed shows its focus on a square**: with the sidebar kept shut, the
/// focused item and the focused logo control stand on a 56 accent square at radius 14, centred
/// under the mark, and the mark on it takes the accent's ink, which reads on it at least as well as
/// Litefin's own default pair, with a bright and a dark accent on Black and on Frost. Nothing
/// unfocused wears one, and an open Classic rail keeps its bar instead.
#[test]
fn the_collapsed_classic_rail_shows_its_focus_on_a_square() {
    use crate::ui::draw_census::{capture_prims, contrast, declares};
    use crate::ui::theme::{wear_mode_for_test, Mode, DEFAULT_ACCENT};
    let _serial = serial_for_motion();
    let items = entries(3);
    let name = CString::new("Viewer").unwrap();
    let settings = CString::new("Settings").unwrap();
    let avatar = AvatarRead { src: 0, thumb: "", name: &name, name_w: 40.0, wide: &name };
    let l = RailLook { layout: RailLayout::Classic, fixed: true, logo: RailLogoInk::Accent, ..RailLook::default() };
    let read = RailRead { items: &items, active: Some(0), avatar, rows: &[], row_active: None, opener: 0, look: l,
        extra: RailExtra { logo: Some((&settings, 60.0)), ..RailExtra::default() } };
    let col = RailColumn::new(l, 3, RailParts::default());
    let floor = {
        let _worn = wear_mode_for_test(DEFAULT_ACCENT, true, Mode::Black, false, false);
        contrast(sb::icon_focus(), sb::squircle_focus()) - 1e-4
    };
    let square = |prims: &[crate::ui::draw_census::Prim], at: Rect| prims.iter()
        .find(|p| p.tag == 2 && p.at == centred(at, sb::SQUIRCLE)
            && p.values[..2] == [sb::CLASSIC_SQUARE_RAD.to_bits() as u64; 2] && declares(std::slice::from_ref(p), sb::squircle_focus()))
        .map(|p| p.alpha);
    for (accent, mode) in [([0xff, 0xeb, 0x3b], Mode::Black), ([0x4b, 0x00, 0x82], Mode::Black), ([0xff, 0xeb, 0x3b], Mode::Frost),
        ([0x4b, 0x00, 0x82], Mode::Frost)] {
        let _worn = wear_mode_for_test(accent, true, mode, false, false);
        for (focus, slot, glyph) in [(RailFocus { slot: Some(2), ..RailFocus::default() }, col.item(2), Icon::HomeFill),
            (RailFocus { logo: true, ..RailFocus::default() }, col.logo_slot(), Icon::BrandMark)] {
            let mut rail = RailRender::new();
            rail.logo.set(1);
            rail.set_instant(true);
            rail.update(4, 0, focus, DT);
            let prims = capture_prims(|| rail.draw(Painter::recording(), read));
            assert_eq!(square(&prims, slot), Some(1.0), "{accent:02x?} {mode:?} {glyph:?}: the focus square under it");
            assert_eq!(prims.iter().filter(|p| p.tag == 2 && p.at.w == sb::SQUIRCLE && p.at.h == sb::SQUIRCLE).count(), 1,
                "{accent:02x?} {mode:?}: the focused control alone");
            let marks = capture_icons(|| rail.draw(Painter::recording(), read));
            let mark = marks.iter().find(|m| m.0 == glyph && (m.1.cx(), m.1.cy()) == (slot.cx(), slot.cy())).expect("the focused mark");
            let reads = contrast(mark.2, sb::squircle_focus());
            assert!(reads >= floor, "{accent:02x?} {mode:?} {glyph:?}: {reads:.2}:1 on the square, under {floor:.2}");
        }
    }
    // the square fades in with the focus, and an open Classic rail draws its bar, no square
    let mut rail = RailRender::new();
    rail.logo.set(1);
    rail.update(4, 0, RailFocus { slot: Some(1), ..RailFocus::default() }, DT);
    let f = rail.slot_focus(1);
    assert!(f > 0.0 && f < 1.0, "premise: one frame into the focus, {f}");
    let a = square(&capture_prims(|| rail.draw(Painter::recording(), read)), col.item(1));
    assert!(a.is_some_and(|a| (a - f).abs() < 1e-6), "faded with the focus: {a:?} at {f}");
    let open = RailRead { look: RailLook { fixed: false, ..l }, ..read };
    let mut rail = RailRender::new();
    rail.logo.set(1);
    rail.set_instant(true);
    rail.update(4, 0, RailFocus { slot: Some(1), ..RailFocus::default() }, DT);
    let prims = capture_prims(|| rail.draw(Painter::recording(), open));
    assert!(prims.iter().all(|p| !(p.tag == 2 && p.at.w == sb::SQUIRCLE && p.at.h == sb::SQUIRCLE)), "the open rail keeps its bar");
}
