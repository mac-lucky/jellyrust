//! theme-modes slice: Black (OLED) is every role's old constant bit for bit, every other dark mode
//! is Litefin's table (the tinted ones derived from the accent), Override Theme Color and Lighter
//! Background act only where the mode offers them, every mode's text reads on its own grounds, and
//! Rounded Corners off squares the panels that kept a corner of their own.
use super::modes::{over, Css};
use super::*;

fn bits(c: [f32; 4]) -> [u32; 4] {
    c.map(f32::to_bits)
}
fn code(c: [f32; 4]) -> [u8; 3] {
    [c[0], c[1], c[2]].map(|v| (v * 255.0).round() as u8)
}

/// Every role that reads the ground, and the constant every build before the setting drew.
fn roles() -> Vec<(&'static str, fn() -> [f32; 4], [f32; 4])> {
    vec![
        ("text_primary", text_primary, WHITE),
        ("text_heading", text_heading, WHITE),
        ("text_secondary", text_secondary, GREY_CC),
        ("text_reading", text_reading, GREY_CC),
        ("text_faint", text_faint, GREY_66),
        ("text_disabled", text_disabled, GREY_44),
        ("control_idle_fill", control_idle_fill, with_a(GREY_22, 0.92)),
        ("control_danger_idle_fill", control_danger_idle_fill, mix(with_a(GREY_22, 0.92), DANGER, DANGER_IDLE_TINT)),
        ("surface_app", surface_app, NEUTRAL_500),
        ("plane_cover", plane_cover, NEUTRAL_500),
        ("surface_panel", surface_panel, COOL_870),
        ("panel_top", panel_top, with_a(COOL_870, 0.985)),
        ("panel_bot", panel_bot, with_a(COOL_870, 0.985)),
        ("panel_frost_top", panel_frost_top, with_a(COOL_870, 0.72)),
        ("panel_frost_bot", panel_frost_bot, with_a(COOL_870, 0.72)),
        ("card_placeholder", card_placeholder, GREY_0A),
        ("skeleton_top", skeleton_top, GREY_0A),
        ("skeleton_bot", skeleton_bot, GREY_0A),
        ("card_bg", card_bg, GREY_08),
        ("card_bg_hover", card_bg_hover, GREY_12),
        ("border", border, GREY_22),
        ("border_light", border_light, GREY_2A),
        ("input_fill", input_fill, GREY_18),
        ("action_fill", action_fill, with_a(WHITE, 0.10)),
        ("action_border", action_border, with_a(WHITE, 0.20)),
        ("switch_track_off", switch_track_off, with_a(WHITE, 0.15)),
        ("hairline", hairline, with_a(WHITE, 0.05)),
        ("ep_title_ink", ep_title_ink, WHITE),
        ("ep_summary_ink", ep_summary_ink, mix(GREY_CC, WHITE, 0.03)),
        ("sidebar::icon_grey", sidebar::icon_grey, GREY_CC),
        ("sidebar::plate_theme", sidebar::plate_theme, GREY_12),
        ("settings_lf::login_fill", settings_lf::login_fill, GREY_0A),
        ("details_lf::divider", details_lf::divider, with_a(WHITE, 0.05)),
    ]
}

/// **Black (OLED) is today's look, bit for bit**: the default palette is Black's, every ground role
/// is the constant it replaced, the details backdrop is the black scrim, the renderer clears to
/// black, and the corners that moved onto the ladder keep their values while corners are on.
#[test]
fn black_is_every_role_as_it_was_bit_for_bit() {
    assert_eq!(Palette::themed(DEFAULT_ACCENT, true, Mode::Black, false, false), Palette::DEFAULT);
    assert_eq!(Palette::DEFAULT.ground, Ground::BLACK);
    assert_eq!(Ground::of(Mode::Black, SWATCHES[13], true), Ground::BLACK, "Black takes nothing from the accent or Lighter Background");
    for (name, role, before) in roles() {
        assert_eq!(bits(role()), bits(before), "{name}");
    }
    for a in [0.0, 0.35, 0.6, 1.0] {
        assert_eq!(bits(details_lf::backdrop(a)), bits(scrim_black(a)), "the details ramp at {a}");
    }
    assert_eq!(clear_rgb(), nj_gfx::gfx::tokens::CLEAR_RGB);
    assert_eq!(nj_gfx::gfx::tokens::clear_rgb(), nj_gfx::gfx::tokens::CLEAR_RGB);
    assert_eq!((radius::menu(), radius::sheet(), radius::alert(), radius::thumb()), (20.0, 24.0, ALERT_PANEL_RAD, 10.0));
    assert_eq!(ALERT_PANEL_RAD, 32.0);
}

/// One row of Litefin's table as `LayoutManager._applyDynamicTheme` writes it.
struct Row {
    mode: Mode,
    page: [u8; 3],
    alt: [u8; 3],
    surface: Css,
    card: Css,
    card_hover: Css,
    divider: Css,
    text: [u8; 3],
    text2: Css,
    text3: Css,
}

fn table() -> [Row; 6] {
    let w = [255; 3];
    let tint = |c: [u8; 3], s: f32, k: f32, kh: f32, d: f32| (Css(c, s), Css(c, k), Css(c, kh), Css(c, d));
    let row = |mode, page, alt, (surface, card, card_hover, divider): (Css, Css, Css, Css), text, text2, text3| Row {
        mode, page, alt, surface, card, card_hover, divider, text, text2, text3 };
    [
        row(Mode::Ambient, [0x0a, 0x0b, 0x0c], [0x07, 0x08, 0x09], tint(w, 0.035, 0.045, 0.1, 0.06), w, Css(w, 0.8),
            Css([0x66; 3], 1.0)),
        row(Mode::Ember, [0x0d, 0x09, 0x06], [0x15, 0x0d, 0x07], tint([255, 158, 84], 0.05, 0.08, 0.17, 0.13),
            [0xff, 0xf4, 0xea], Css([255, 235, 214], 0.78), Css([255, 220, 190], 0.55)),
        row(Mode::Sunset, [0x1c, 0x14, 0x2e], [0x24, 0x19, 0x38], tint([255, 148, 108], 0.06, 0.09, 0.18, 0.14), w,
            Css([255, 228, 220], 0.8), Css([255, 228, 220], 0.55)),
        row(Mode::Nocturne, [0x0c, 0x0e, 0x13], [0x12, 0x15, 0x1d], tint([214, 224, 240], 0.045, 0.07, 0.16, 0.14),
            [0xf6, 0xf2, 0xea], Css([230, 224, 210], 0.76), Css([214, 210, 196], 0.54)),
        row(Mode::Abyss, [0x06, 0x11, 0x1c], [0x03, 0x10, 0x1a], tint([140, 220, 215], 0.04, 0.07, 0.15, 0.13),
            [0xef, 0xf7, 0xf6], Css([218, 240, 238], 0.74), Css([196, 224, 224], 0.52)),
        row(Mode::Cyberpunk, [0x0a, 0x07, 0x13], [0x10, 0x0b, 0x1e], tint([150, 120, 255], 0.045, 0.07, 0.16, 0.13),
            [0xf2, 0xf4, 0xff], Css([228, 222, 245], 0.76), Css([206, 202, 228], 0.52)),
    ]
}

/// **Every written-out mode is Litefin's table**: the page, its alternate shade and the primary
/// ink are its codes; what was opaque here is its translucent colour over the page (Ember's
/// surface lands on `#19100a`, `rgba(255,158,84,.05)` over `#0d0906`); the divider keeps its film;
/// a panel is the surface over the alternate shade; Dark Classic is opaque throughout.
#[test]
fn every_dark_mode_is_litefins_table() {
    for r in table() {
        let (mode, page) = (r.mode, r.page);
        let g = Ground::of(mode, DEFAULT_ACCENT, false);
        assert_eq!((code(g.page), code(g.page_alt), code(g.text)), (page, r.alt, r.text), "{mode:?}");
        assert_eq!([g.surface, g.card, g.card_hover, g.text2, g.text3].map(bits),
            [over(r.surface, page), over(r.card, page), over(r.card_hover, page), over(r.text2, page), over(r.text3, page)]
                .map(bits),
            "{mode:?}: the translucent roles composited over the page");
        assert_eq!(bits(g.divider), bits(with_a(swatch(r.divider.0), r.divider.1)), "{mode:?}");
        assert_eq!(bits(g.panel), bits(over(r.surface, r.alt)), "{mode:?}");
        assert_eq!([g.control, g.control_hover, g.input, g.input_border].map(bits),
            [with_a(WHITE, 0.10), with_a(WHITE, 0.20), with_a(WHITE, 0.08), with_a(WHITE, 0.15)].map(bits), "{mode:?}");
        assert_eq!(g.rail[3], 0.0, "{mode:?}: Litefin's transparent `--sidebar-bg`");
    }
    assert_eq!(code(Ground::of(Mode::Ember, DEFAULT_ACCENT, false).surface), [0x19, 0x10, 0x0a]);
    let classic = Ground::of(Mode::ClassicDark, DEFAULT_ACCENT, false);
    assert_eq!([classic.page, classic.page_alt, classic.surface, classic.card, classic.card_hover, classic.panel, classic.rail].map(code),
        [[0x10; 3], [0x15; 3], [0x1a; 3], [0x15; 3], [0x25; 3], [0x1a; 3], [0x15; 3]]);
    assert_eq!([classic.text, classic.text2, classic.text3].map(code), [[0xff; 3], [0xcf; 3], [0x66; 3]],
        "white .8 over #101010 is #cfcfcf");
}

/// **Tinted derives every surface from the accent** (`getTintedColors`): the default accent's
/// page is `#0d0d17`, Yellow's `#1a180a`, and every shade is the accent's hue at 45 % of its
/// saturation (20..45) at Litefin's lightness steps; the inks are `tinted.css`' white ramp.
#[test]
fn tinted_derives_its_ground_from_the_accent() {
    assert_eq!(code(Ground::of(Mode::Tinted, DEFAULT_ACCENT, false).page), [0x0d, 0x0d, 0x17]);
    assert_eq!(code(Ground::of(Mode::Tinted, [0xff, 0xeb, 0x3b], false).page), [0x1a, 0x18, 0x0a]);
    for c in [DEFAULT_ACCENT, [0xff, 0xeb, 0x3b], [0x9e, 0x9e, 0x9e]] {
        let (h, s, _) = lf::hsl(c);
        let s = (s * 0.45).clamp(20.0, 45.0);
        let at = |l: f64| swatch(lf::rgb(h, s, l));
        let g = Ground::of(Mode::Tinted, c, false);
        assert_eq!([g.page, g.page_alt, g.surface, g.card, g.card_hover, g.divider, g.panel, g.rail].map(bits),
            [at(7.0), at(11.0), at(15.0), at(19.0), at(26.0), at(22.0), at(15.0), at(11.0)].map(bits), "{c:02x?}");
        let p = code(g.page);
        assert_eq!([g.text2, g.text3].map(bits), [over(Css([255; 3], 0.7), p), over(Css([255; 3], 0.5), p)].map(bits));
        let worn = Palette::themed(c, true, Mode::Tinted, false, false);
        assert_eq!(worn.ground, g, "{c:02x?}: the palette stands on the ground of its own accent");
    }
}

/// **Override Theme Color takes the mode's signature only when it is on and the mode has one**:
/// every accent role then derives from the signature (the Theme color stays the one picked), and
/// in every other case the accent is the Theme color.
#[test]
fn the_signature_accent_applies_only_with_override_on_in_a_mode_that_has_one() {
    let picked = SWATCHES[21];
    for mode in Mode::DARK {
        let off = Palette::themed(picked, true, mode, false, false);
        assert_eq!((off.accent, off.source), (swatch(picked), picked), "{mode:?} off");
        let on = Palette::themed(picked, true, mode, false, true);
        match mode.signature() {
            Some(sig) => {
                let derived = Palette::of(sig, true);
                assert_eq!((on.accent, on.ink, on.hover, on.border), (derived.accent, derived.ink, derived.hover, derived.border),
                    "{mode:?}: the accent and everything derived from it");
                assert_eq!((on.source, on.ground), (picked, off.ground), "{mode:?}: the pick stays, the ground does not move");
                let _worn = wear_mode_for_test(picked, true, mode, false, true);
                assert_eq!(brand_fill(), swatch(sig), "{mode:?}: the roles wear it");
            }
            None => assert_eq!(on, Palette { signature: true, ..off }, "{mode:?} has no signature: nothing moves"),
        }
    }
    let with_signature: Vec<_> = Mode::DARK.into_iter().filter(|m| m.signature().is_some()).collect();
    assert_eq!(with_signature, [Mode::Ember, Mode::Sunset, Mode::Nocturne, Mode::Abyss, Mode::Cyberpunk]);
    assert_eq!(Mode::Ember.signature(), Some([0xe8, 0x85, 0x3c]));
}

/// **Lighter Background swaps the page and its alternate shade where the mode offers it**, and
/// moves nothing anywhere else.
#[test]
fn lighter_background_swaps_only_where_offered() {
    for mode in Mode::DARK {
        let (off, on) = (Ground::of(mode, DEFAULT_ACCENT, false), Ground::of(mode, DEFAULT_ACCENT, true));
        if mode.offers_lighter() {
            assert_eq!((on.page, on.page_alt), (off.page_alt, off.page), "{mode:?}");
            assert_eq!((on.card, on.panel), (off.card, off.panel), "{mode:?}: the surfaces stay");
        } else {
            assert_eq!(on, off, "{mode:?} offers no lighter shade");
        }
    }
    let offered: Vec<_> = Mode::DARK.into_iter().filter(|m| m.offers_lighter()).collect();
    assert_eq!(offered, [Mode::Tinted, Mode::ClassicDark]);
    assert_eq!(code(Ground::of(Mode::ClassicDark, DEFAULT_ACCENT, true).page), [0x15; 3]);
}

/// **Every dark mode's text reads on its own grounds**: the primary ink at 7:1 and the secondary
/// at 4.5:1 on the page, a surface, a card and a panel, and Litefin's tertiary at 3:1 on the
/// bare page it is legal on; Tinted under every swatch, every mode with both shades.
#[test]
fn every_dark_modes_text_reads_on_its_grounds() {
    let mut checked = 0;
    for mode in Mode::DARK {
        let accents: &[[u8; 3]] = if mode == Mode::Tinted { &SWATCHES } else { &SWATCHES[..1] };
        for &c in accents {
            for lighter in [false, true] {
                let g = Ground::of(mode, c, lighter);
                let at = format!("{mode:?} {c:02x?} lighter={lighter}");
                for (what, ground) in [("page", g.page), ("surface", g.surface), ("card", g.card), ("panel", g.panel)] {
                    let primary = lf::contrast(code(g.text), code(ground));
                    let secondary = lf::contrast(code(g.text2), code(ground));
                    assert!(primary >= 7.0, "{at}: primary on the {what} {primary:.2}:1");
                    assert!(secondary >= 4.5, "{at}: secondary on the {what} {secondary:.2}:1");
                }
                let faint = lf::contrast(code(g.text3), code(g.page));
                assert!(faint >= 3.0, "{at}: the tertiary on the page {faint:.2}:1");
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 2 * (8 + SWATCHES.len()));
}

/// The worn mode rides one publish: the renderer's clear takes the page, a nested guard hands the
/// outer ground back, and publishing the same choice again is a compare.
#[test]
fn a_worn_mode_reaches_every_role_and_the_renderer_and_is_handed_back() {
    {
        let _ember = wear_mode_for_test(DEFAULT_ACCENT, true, Mode::Ember, false, false);
        let g = Ground::of(Mode::Ember, DEFAULT_ACCENT, false);
        assert_eq!((surface_app(), text_primary(), surface_panel(), card_bg()), (g.page, g.text, g.panel, g.card));
        let [r, gr, b, _] = g.page;
        assert_eq!((clear_rgb(), nj_gfx::gfx::tokens::clear_rgb()), ((r, gr, b), (r, gr, b)));
        assert_eq!(details_lf::backdrop(0.6), with_a(g.page, 0.6), "the details ramp is the page's colour");
        assert!(!publish_themed(DEFAULT_ACCENT, true, Mode::Ember, false, false), "the same choice again changes nothing");
        {
            let _classic = wear_mode_for_test(DEFAULT_ACCENT, true, Mode::ClassicDark, true, false);
            assert_eq!(code(surface_app()), [0x15; 3]);
        }
        assert_eq!(surface_app(), g.page, "the inner guard hands Ember back");
    }
    assert_eq!(palette(), Palette::DEFAULT);
    assert_eq!(nj_gfx::gfx::tokens::clear_rgb(), nj_gfx::gfx::tokens::CLEAR_RGB);
}

/// **Rounded Corners off squares the panels that kept a corner of their own**: the menus, the
/// account sheet, the alerts and the chapter stills; a panel drawn through `panel_ground` with
/// its rung records that corner.
#[test]
fn rounded_corners_off_squares_the_menus_alerts_and_stills() {
    let corner = |rad: f32| {
        let prims = crate::ui::draw_census::capture_prims(|| {
            crate::ui::widgets::panel_ground(crate::ui::Painter::recording(), crate::ui::Rect::new(100.0, 100.0, 400.0, 300.0), rad, None)
        });
        f32::from_bits(prims.iter().find(|p| p.tag == 8).expect("the panel's rimmed rect").values[0] as u32)
    };
    assert_eq!((corner(radius::menu()), corner(radius::alert())), (20.0, 32.0), "corners on: each keeps its value");
    let _off = wear_for_test(DEFAULT_ACCENT, false);
    assert_eq!((radius::menu(), radius::sheet(), radius::alert(), radius::thumb()), (0.0, 0.0, 0.0, 0.0));
    assert_eq!((corner(radius::menu()), corner(radius::sheet()), corner(radius::alert())), (0.0, 0.0, 0.0));
}

/// **An alert drawn with Rounded Corners off is square**: the decision alert's own panel, drawn as
/// the app draws it, records the alert rung's 32 with corners on and 0 with them off.
#[test]
fn a_drawn_alert_squares_with_rounded_corners_off() {
    let _serial = nj_base::testlock::serial();
    let corner = || {
        let mut alert = crate::ui::decision_alert::DecisionAlert::new();
        alert.open_card(c"Delete this?", vec!["It cannot be undone.".into()], crate::ui::decision_alert::Answers::Two);
        for _ in 0..60 {
            alert.update(1.0 / 60.0);
        }
        let prims = crate::ui::draw_census::capture_prims(|| {
            crate::ui::record_walk(|| alert.draw(c"Cancel", c"Delete", &nj_machine::machine::BareMeasure));
        });
        f32::from_bits(prims.iter().find(|p| p.tag == 8).expect("the alert's rimmed panel").values[0] as u32)
    };
    assert_eq!(corner(), ALERT_PANEL_RAD, "corners on: the alert keeps its corner");
    let _off = wear_for_test(DEFAULT_ACCENT, false);
    assert_eq!(corner(), 0.0, "corners off: the alert is square");
}

/// **Every moved panel names its rung where it draws.** The menus, sheets and alerts are drawn
/// only over a live host, so their call sites are read here: a literal corner or a file-local
/// corner constant at one of them would keep that panel rounded with Rounded Corners off.
#[test]
fn the_moved_panels_take_their_corners_from_the_ladder() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let code = |rel: &str| -> Vec<String> {
        let src = std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"));
        src.lines().map(|l| l.trim_start().to_string()).filter(|l| !l.starts_with("//")).collect()
    };
    for (rel, rung) in [
        ("screens/library/menu.rs", "radius::menu()"),
        ("screens/item_menu.rs", "radius::menu()"),
        ("screens/versions.rs", "radius::menu()"),
        ("screens/alt_sources.rs", "radius::menu()"),
        ("screens/track_choice.rs", "radius::menu()"),
        ("screens/seerr_title.rs", "radius::menu()"),
        ("screens/account_menu.rs", "radius::sheet()"),
        ("screens/tracks_panel.rs", "radius::alert()"),
        ("screens/about_panel.rs", "radius::alert()"),
        ("screens/person_bio.rs", "radius::alert()"),
        ("ui/decision_alert.rs", "radius::alert()"),
    ] {
        let calls: Vec<_> = code(rel).into_iter().filter(|l| l.contains("panel_ground(") || l.contains("pop.panel(")).collect();
        assert!(!calls.is_empty(), "{rel} draws its panel through `panel_ground`");
        for call in calls {
            assert!(call.contains(rung), "{rel}: the panel's corner is {rung}, found: {call}");
        }
    }
    // The chapter still and its focus ring, then the info panel's still and its placeholder.
    let chapters = code("appkit/chapters_panel.rs");
    assert!(!chapters.iter().any(|l| l.contains("CH_RAD")), "the chapter still's corner is the thumb rung");
    assert_eq!(chapters.iter().filter(|l| l.starts_with("theme::radius::thumb(),")).count(), 2, "the card and its ring");
    let info = code("appkit/info_panel.rs");
    assert!(info.iter().any(|l| l.starts_with("p.tex_uv(t, uv, still, theme::radius::lg(),")), "the still");
    let at = info.iter().position(|l| l == "Rect::new(sx, sy, sw, sh),").expect("the still's placeholder");
    assert!(info[at + 1..at + 3].iter().all(|l| l == "theme::radius::lg(),"), "the placeholder: {:?}", &info[at..at + 3]);
}
