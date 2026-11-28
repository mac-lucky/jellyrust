//! theme-light slice: Litefin's light Theme Modes. Frost, Paper and Light Classic are Litefin's
//! table and stylesheets, Light Tinted is derived from the accent, every light mode's text reads on
//! its own grounds, Lighter Background and Override Theme Color act only where the light mode
//! offers them, the roles this slice turned into functions are every dark mode's old constants bit
//! for bit, the player keeps its dark chrome over video, and Settings' category column stands on
//! `--sidebar-bg`.
use super::modes::{over, Css};
use super::*;

fn bits(c: [f32; 4]) -> [u32; 4] {
    c.map(f32::to_bits)
}
fn code(c: [f32; 4]) -> [u8; 3] {
    [c[0], c[1], c[2]].map(|v| (v * 255.0).round() as u8)
}
fn film(c: [u8; 3], a: f32) -> [f32; 4] {
    with_a(swatch(c), a)
}

/// One light canvas as `_applyDynamicTheme` and its stylesheet write it.
struct Row {
    mode: Mode,
    page: [u8; 3],
    alt: [u8; 3],
    surface: Css,
    card: [u8; 3],
    card_hover: [u8; 3],
    divider: Css,
    text: [u8; 3],
    text2: [u8; 3],
    /// `--jf-text-tertiary`, [`text_faint()`].
    text3: [u8; 3],
    disabled: Css,
    /// Button, hover, input, input border.
    controls: [Css; 4],
    action: Css,
    action_border: Css,
    switch_off: Css,
    ink: [u8; 3],
    dim: [u8; 3],
    focus: [u8; 3],
}

fn table() -> [Row; 3] {
    let frost = |a: f32| Css([27, 44, 56], a);
    let paper = |a: f32| Css([51, 42, 31], a);
    let opaque = |c: [u8; 3]| Css(c, 1.0);
    [
        Row { mode: Mode::Frost, page: [0xe8, 0xf1, 0xf6], alt: [0xdd, 0xe9, 0xf1], surface: Css([255; 3], 0.72), card: [0xff; 3],
            card_hover: [0xf0, 0xf7, 0xfb], divider: Css([100, 140, 165], 0.18), text: [0x1b, 0x2c, 0x38], text2: [0x46, 0x61, 0x71],
            text3: [0x7d, 0x96, 0xa6], disabled: frost(0.3), controls: [frost(0.09), frost(0.16), frost(0.06), frost(0.16)], action: frost(0.08),
            action_border: frost(0.18), switch_off: frost(0.14), ink: [0x1b, 0x2c, 0x38], dim: [226, 238, 245],
            focus: [0x1b, 0x2c, 0x38] },
        Row { mode: Mode::Paper, page: [0xf2, 0xea, 0xd9], alt: [0xe9, 0xdf, 0xca], surface: opaque([0xfa, 0xf5, 0xea]),
            card: [0xf9, 0xf3, 0xe6], card_hover: [0xfd, 0xf9, 0xf0], divider: Css([122, 100, 70], 0.2), text: [0x33, 0x2a, 0x1f],
            text2: [0x5d, 0x52, 0x45], text3: [0x8a, 0x7d, 0x6a], disabled: paper(0.3), controls: [paper(0.07), paper(0.14), paper(0.05), paper(0.16)],
            action: paper(0.06), action_border: paper(0.18), switch_off: paper(0.15), ink: [0x33, 0x2a, 0x1f], dim: [50, 40, 28],
            focus: [0x33, 0x2a, 0x1f] },
        Row { mode: Mode::ClassicLight, page: [0xfd; 3], alt: [0xf5; 3], surface: opaque([0xff; 3]), card: [0xff; 3],
            card_hover: [0xfc; 3], divider: opaque([0xee; 3]), text: [0x10; 3], text2: [0x66; 3], text3: [0x88; 3], disabled: opaque([0xcc; 3]),
            controls: [opaque([0xee; 3]), opaque([0xe0; 3]), opaque([0xf0; 3]), opaque([0xdd; 3])], action: Css([0; 3], 0.05),
            action_border: Css([0; 3], 0.1), switch_off: Css([0; 3], 0.1), ink: [0x10; 3], dim: [0xff; 3], focus: [0; 3] },
    ]
}

/// **Frost, Paper and Light Classic are Litefin's values**: the page, alternate shade, card and
/// inks are its codes; Frost's translucent surface is composited over its page (`#f9fbfc`) and over
/// its alternate shade for a panel; the divider, the button, input, action and switch plates keep
/// their films of the mode's ink; the chrome ink, the overlay colour and the focus border are the
/// stylesheet's; the rail is transparent except in Light Classic, whose `--sidebar-bg` is the
/// alternate shade.
#[test]
fn every_light_canvas_is_litefins_table() {
    for r in table() {
        let (mode, page) = (r.mode, r.page);
        let g = Ground::of(mode, DEFAULT_ACCENT, false);
        assert!(g.flipped, "{mode:?}");
        assert_eq!([g.page, g.page_alt, g.card, g.card_hover, g.text, g.text2, g.text3].map(code),
            [page, r.alt, r.card, r.card_hover, r.text, r.text2, r.text3], "{mode:?}");
        assert_eq!([g.surface, g.panel, g.disabled].map(bits), [over(r.surface, page), over(r.surface, r.alt), over(r.disabled, page)].map(bits),
            "{mode:?}");
        let films = |c: Css| bits(film(c.0, c.1));
        assert_eq!([g.control, g.control_hover, g.input, g.input_border].map(bits), r.controls.map(films), "{mode:?}");
        assert_eq!([g.divider, g.action, g.action_border, g.switch_off].map(bits),
            [films(r.divider), films(r.action), films(r.action_border), films(r.switch_off)], "{mode:?}");
        assert_eq!([g.ink, g.dim].map(code), [r.ink, r.dim], "{mode:?}");
        assert_eq!(g.focus_border.map(code), Some(r.focus), "{mode:?}");
        assert_eq!(g.rail[3] > 0.0, mode == Mode::ClassicLight, "{mode:?}: `--sidebar-bg`");
    }
    assert_eq!(code(Ground::of(Mode::Frost, DEFAULT_ACCENT, false).surface), [0xf9, 0xfb, 0xfc], "white .72 over #e8f1f6");
    assert_eq!(code(Ground::of(Mode::Frost, DEFAULT_ACCENT, false).panel), [0xf5, 0xf9, 0xfb], "white .72 over #dde9f1");
    // the tertiary role: Frost's and Paper's `--light-ink-soft`, Light Classic's `--jf-text-tertiary`
    assert_eq!(code(Ground::of(Mode::Frost, DEFAULT_ACCENT, false).tertiary), [0x69, 0x77, 0x80]);
    assert_eq!(code(Ground::of(Mode::Paper, DEFAULT_ACCENT, false).tertiary), [0x7c, 0x73, 0x66]);
    assert_eq!(code(Ground::of(Mode::ClassicLight, DEFAULT_ACCENT, false).tertiary), [0x88; 3]);
}

/// **The hero's pale wash is the stylesheet's** on Frost and Paper (`.hero-item::before`);
/// Light Classic's, which restates none, is its own page at Frost's alphas. Each stands at every
/// Text Vignette Contrast level, and no other mode has one. **The hero logo's drop shadow is
/// `.hero-logo`'s** on Frost and Paper, their ink at .4; no other mode's stylesheet gives one.
#[test]
fn the_light_canvases_carry_their_hero_wash() {
    let wash = |m| Ground::of(m, DEFAULT_ACCENT, false).wash.expect("a wash").map(bits);
    assert_eq!(wash(Mode::Frost), [film([245, 250, 253], 0.94), film([240, 248, 252], 0.6), film([240, 248, 252], 0.0)].map(bits));
    assert_eq!(wash(Mode::Paper), [film([247, 240, 226], 0.95), film([242, 233, 214], 0.6), film([242, 233, 214], 0.0)].map(bits));
    assert_eq!(wash(Mode::ClassicLight), [film([0xfd; 3], 0.94), film([0xfd; 3], 0.6), film([0xfd; 3], 0.0)].map(bits));
    let shadow = |m| Ground::of(m, DEFAULT_ACCENT, false).logo_shadow.map(bits);
    assert_eq!((shadow(Mode::Frost), shadow(Mode::Paper)), (Some(bits(film([27, 44, 56], 0.4))), Some(bits(film([51, 42, 31], 0.4)))));
    for mode in Mode::ALL {
        let g = Ground::of(mode, DEFAULT_ACCENT, false);
        assert_eq!(g.wash.is_some(), g.flipped, "{mode:?}");
        assert_eq!(g.logo_shadow.is_some(), matches!(mode, Mode::Frost | Mode::Paper), "{mode:?}");
        let _worn = wear_mode_for_test(DEFAULT_ACCENT, true, mode, false, false);
        assert_eq!((hero_wash(), hero_logo_shadow()), (g.wash, g.logo_shadow), "{mode:?}");
    }
}

/// **Light Tinted derives every shade from the accent** (`getTintedLightColors`): the default
/// accent's page is `#2b2c59`, Yellow's `#5d5728`; every shade is the accent's hue at 55 % of its
/// saturation (18..40) at Litefin's lightness steps, its primary ink the hue at lightness 93, its
/// secondary and tertiary the cream at .75 and .5 over the page. It keeps cream inks on a mid-tone
/// page, so it is not flipped and its chrome stays white.
#[test]
fn light_tinted_derives_its_ground_from_the_accent() {
    assert_eq!(code(Ground::of(Mode::TintedLight, DEFAULT_ACCENT, false).page), [0x2b, 0x2c, 0x59]);
    assert_eq!(code(Ground::of(Mode::TintedLight, DEFAULT_ACCENT, false).text), [0xea, 0xea, 0xf1]);
    assert_eq!(code(Ground::of(Mode::TintedLight, [0xff, 0xeb, 0x3b], false).page), [0x5d, 0x57, 0x28]);
    for c in [DEFAULT_ACCENT, [0xff, 0xeb, 0x3b]] {
        let (h, s, _) = lf::hsl(c);
        let s = (s * 0.55).clamp(18.0, 40.0);
        let at = |l: f64| swatch(lf::rgb(h, s, l));
        let g = Ground::of(Mode::TintedLight, c, false);
        assert_eq!([g.page, g.page_alt, g.surface, g.card, g.card_hover, g.divider, g.panel, g.rail].map(bits),
            [at(26.0), at(20.0), at(22.0), at(31.0), at(38.0), at(35.0), at(22.0), at(20.0)].map(bits), "{c:02x?}");
        assert_eq!(bits(g.text), bits(swatch(lf::rgb(h, s.min(20.0), 93.0))), "{c:02x?}");
        let p = code(g.page);
        let cream = |a| Css([242, 237, 230], a);
        assert_eq!([g.text2, g.text3, g.tertiary].map(bits), [over(cream(0.75), p), over(cream(0.5), p), over(cream(0.5), p)].map(bits));
        assert!(!g.flipped && g.ink == WHITE && g.dim == BLACK && g.wash.is_none(), "{c:02x?}");
        assert_eq!(Palette::themed(c, true, Mode::TintedLight, false, false).ground, g, "{c:02x?}: the palette's own accent");
    }
}

/// **Every light mode's text reads on its own grounds.** On the light canvases the primary ink
/// holds 7:1, the secondary 4.5:1 and the tertiary role 3:1 on the page, a surface, a card and a
/// panel, both shades of Light Classic. Light Tinted is Litefin's mid-tone canvas under cream: under
/// every swatch and both shades its primary holds 4.5:1 and its secondary 3:1 there (Lime's card,
/// lightness 31, is the floor).
#[test]
fn every_light_modes_text_reads_on_its_grounds() {
    let mut checked = 0;
    for mode in Mode::LIGHT {
        let accents: &[[u8; 3]] = if mode == Mode::TintedLight { &SWATCHES } else { &SWATCHES[..1] };
        let (p_floor, s_floor) = if mode == Mode::TintedLight { (4.5, 3.0) } else { (7.0, 4.5) };
        for &c in accents {
            for lighter in [false, true] {
                let g = Ground::of(mode, c, lighter);
                let at = format!("{mode:?} {c:02x?} lighter={lighter}");
                for (what, ground) in [("page", g.page), ("surface", g.surface), ("card", g.card), ("panel", g.panel)] {
                    let primary = lf::contrast(code(g.text), code(ground));
                    let secondary = lf::contrast(code(g.text2), code(ground));
                    assert!(primary >= p_floor, "{at}: primary on the {what} {primary:.2}:1");
                    assert!(secondary >= s_floor, "{at}: secondary on the {what} {secondary:.2}:1");
                    if g.flipped {
                        let tertiary = lf::contrast(code(g.tertiary), code(ground));
                        assert!(tertiary >= 3.0, "{at}: tertiary on the {what} {tertiary:.2}:1");
                    }
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 2 * (3 + SWATCHES.len()));
}

/// **The accent's inks stay legible on a light canvas.** The label on an accent fill and on the
/// selected plate keep the theme-accent slice's pair (at least Litefin's own default 2.99:1)
/// under every swatch and each light mode's signature; the focus border on a light page is the
/// stylesheet's ink (4.5:1 and more); and the default accent itself reads 3:1 as an ink on every
/// light page.
#[test]
fn the_accents_inks_read_on_a_light_canvas() {
    // Litefin's own default pair, `#d4d5f7` on `#6b6ede`, the floor every swatch's ink holds
    let floor = lf::contrast(lf::ink(DEFAULT_ACCENT, false), DEFAULT_ACCENT) - 1e-9;
    for mode in Mode::LIGHT {
        let accents = SWATCHES.iter().copied().chain(mode.signature());
        for c in accents {
            let _worn = wear_mode_for_test(c, true, mode, false, true);
            let on_fill = lf::contrast(code(brand_ink()), code(brand_fill()));
            let on_plate = lf::contrast(code(selected_ink()), code(selected_fill()));
            assert!(on_fill >= floor && on_plate >= floor, "{mode:?} {c:02x?}: {on_fill:.3} {on_plate:.3}");
            if palette().ground.flipped {
                let border = lf::contrast(code(focus_border()), code(surface_app()));
                assert!(border >= 4.5, "{mode:?} {c:02x?}: the focus border on the page {border:.2}:1");
            }
        }
        if mode != Mode::TintedLight {
            let page = code(Ground::of(mode, DEFAULT_ACCENT, false).page);
            assert!(lf::contrast(DEFAULT_ACCENT, page) >= 3.0, "{mode:?}: the default accent as ink");
        }
    }
}

/// **Lighter Background is offered by Light Tinted and Light Classic alone among the light modes,
/// Override Theme Color by Frost and Paper alone**, and each acts only when it is on: Lighter
/// Background swaps the page with its alternate shade, the signature takes Frost's `#3d9be9` and
/// Paper's `#8a5a33` in place of the Theme color.
#[test]
fn the_light_modes_offer_their_switches_and_apply_them_only_when_on() {
    let lighter: Vec<_> = Mode::LIGHT.into_iter().filter(|m| m.offers_lighter()).collect();
    assert_eq!(lighter, [Mode::TintedLight, Mode::ClassicLight]);
    let signature: Vec<_> = Mode::LIGHT.into_iter().filter(|m| m.signature().is_some()).collect();
    assert_eq!(signature, [Mode::Frost, Mode::Paper]);
    assert_eq!((Mode::Frost.signature(), Mode::Paper.signature()), (Some([0x3d, 0x9b, 0xe9]), Some([0x8a, 0x5a, 0x33])));
    let picked = SWATCHES[21];
    for mode in Mode::LIGHT {
        let (off, on) = (Ground::of(mode, picked, false), Ground::of(mode, picked, true));
        if mode.offers_lighter() {
            assert_eq!((on.page, on.page_alt), (off.page_alt, off.page), "{mode:?}");
            assert_eq!((on.card, on.panel, on.text), (off.card, off.panel, off.text), "{mode:?}: the rest stays");
        } else {
            assert_eq!(on, off, "{mode:?} offers no lighter shade");
        }
        let (plain, sig) = (Palette::themed(picked, true, mode, false, false), Palette::themed(picked, true, mode, false, true));
        assert_eq!(plain.accent, swatch(picked), "{mode:?} off");
        match mode.signature() {
            Some(s) => assert_eq!((sig.accent, sig.ink, sig.source), (swatch(s), Palette::of(s, true).ink, picked), "{mode:?} on"),
            None => assert_eq!(sig, Palette { signature: true, ..plain }, "{mode:?} has no signature: nothing moves"),
        }
    }
    assert_eq!(code(Ground::of(Mode::ClassicLight, DEFAULT_ACCENT, true).page), [0xf5; 3]);
    assert_eq!(code(Ground::of(Mode::TintedLight, DEFAULT_ACCENT, true).page), [0x21, 0x22, 0x45]);
}

/// **Every role this slice turned into a function is its old constant in every dark mode, bit for
/// bit**, and Black's ground carries the dark defaults (white chrome ink, the constant tertiary,
/// a black dim, the accent's focus border, no wash).
#[test]
fn the_new_role_functions_are_every_dark_modes_old_constants() {
    let g = Ground::BLACK;
    assert!(!g.flipped && g.ink == WHITE && g.tertiary == TEXT_TERTIARY && g.dim == BLACK);
    assert_eq!((g.focus_border, g.wash), (None, None));
    for mode in Mode::DARK {
        for c in [DEFAULT_ACCENT, SWATCHES[13]] {
            let _worn = wear_mode_for_test(c, true, mode, true, true);
            let at = format!("{mode:?} {c:02x?}");
            let roles: [(&str, [f32; 4], [f32; 4]); 33] = [
                ("text_tertiary", text_tertiary(), TEXT_TERTIARY),
                ("text_separator", text_separator(), TEXT_SEPARATOR),
                ("row_value_ink_dim", row_value_ink_dim(), ROW_VALUE_INK_DIM),
                ("control_idle_ink", control_idle_ink(), CONTROL_IDLE_INK),
                ("field_editing_ink", field_editing_ink(), COOL_0),
                ("focus_border", focus_border(), palette().border),
                ("overlay_dim", overlay_dim(0.46), scrim_black(0.46)),
                ("sidebar::icon_idle", sidebar::icon_idle(), COOL_250),
                ("sidebar::icon_active", sidebar::icon_active(), WHITE),
                ("sidebar::icon_idle_white", sidebar::icon_idle_white(), WHITE),
                ("sidebar::squircle_active", sidebar::squircle_active(), with_a(WHITE, 0.14)),
                ("sidebar::squircle_active_rim", sidebar::squircle_active_rim(), with_a(WHITE, 0.08)),
                ("sidebar::avatar_fill", sidebar::avatar_fill(), with_a(WHITE, 0.10)),
                ("sidebar::clock_ink", sidebar::clock_ink(), with_a(WHITE, 0.90)),
                ("home_lf::meta_ink", home_lf::meta_ink(), with_a(WHITE, 0.90)),
                ("home_lf::badge_fill", home_lf::badge_fill(), with_a(WHITE, 0.20)),
                ("home_lf::synopsis_ink", home_lf::synopsis_ink(), text_secondary()),
                ("browse_lf::alpha_bar", browse_lf::alpha_bar(), with_a(WHITE, 0.05)),
                ("browse_lf::genre_header_focus", browse_lf::genre_header_focus(), with_a(WHITE, 0.15)),
                ("details_lf::rating_badge_fill", details_lf::rating_badge_fill(), with_a(WHITE, 0.15)),
                ("details_lf::rating_badge_ink", details_lf::rating_badge_ink(), rgb8(0xe0, 0xe0, 0xe0)),
                ("details_lf::tech_pill_fill", details_lf::tech_pill_fill(), with_a(WHITE, 0.09)),
                ("details_lf::tech_pill_border", details_lf::tech_pill_border(), with_a(WHITE, 0.16)),
                ("details_lf::chip_fill", details_lf::chip_fill(), with_a(WHITE, 0.05)),
                ("details_lf::chip_border", details_lf::chip_border(), with_a(WHITE, 0.10)),
                ("settings_lf::tagline", settings_lf::tagline(), with_a(WHITE, 0.5)),
                ("details_lf::table_focus", details_lf::table_focus(), brand_panel()),
                ("details_lf::episode_row", details_lf::episode_row(0.4), mix(brand_panel(), brand_panel_focus(), 0.4)),
                ("tab_plate idle", tab_plate(TAB_PLATE_IDLE), TAB_PLATE_IDLE),
                ("tab_plate selected", tab_plate(TAB_PLATE_SELECTED), TAB_PLATE_SELECTED),
                ("tab_plate selected over", tab_plate(TAB_PLATE_SELECTED_OVER), TAB_PLATE_SELECTED_OVER),
                ("overlay_border", overlay_border(), OVERLAY_BORDER),
                ("control_danger_focus_ink", control_danger_focus_ink(), palette().ground.text),
            ];
            for (name, now, before) in roles {
                assert_eq!(bits(now), bits(before), "{at}: {name}");
            }
            let swatch_roles = [swatches::rim(), swatches::rim_focus(), swatches::glow(), swatches::rim_current(), swatches::preview_fill(),
                swatches::preview_rim(), swatches::preview_dot_rim()];
            let before = [0.20, 0.90, 0.40, 1.0, 0.08, 0.12, 0.60].map(|a| with_a(WHITE, a));
            assert_eq!(swatch_roles.map(bits), before.map(bits), "{at}: the swatch picker's rims");
            assert_eq!((hero_wash(), hero_logo_shadow()), (None, None), "{at}");
            let page = palette();
            let _video = over_video();
            assert_eq!(palette(), page, "{at}: the player draws on the page's own ground");
        }
    }
}

/// **On a light canvas the white ramp is the mode's ink** at the light canvas's alphas, the idle
/// rail icons are its secondary text, the modal dim is its overlay colour, and an editing field is
/// inked in its primary text.
#[test]
fn a_light_canvas_flips_the_white_ramp_to_its_ink() {
    let _frost = wear_mode_for_test(DEFAULT_ACCENT, true, Mode::Frost, false, false);
    let g = palette().ground;
    let ink = |a: f32| bits(with_a(g.ink, a));
    assert_eq!([sidebar::squircle_active(), sidebar::squircle_active_rim(), home_lf::meta_ink(), home_lf::badge_fill(),
        home_lf::synopsis_ink(), details_lf::rating_badge_fill(), details_lf::tech_pill_fill(), details_lf::chip_border()].map(bits),
        [ink(0.10), ink(0.05), ink(0.85), ink(0.12), ink(0.78), ink(0.10), ink(0.06), ink(0.16)]);
    assert_eq!([sidebar::icon_active(), control_idle_ink(), sidebar::clock_ink()].map(bits), [ink(1.0), ink(1.0), ink(1.0)]);
    assert_eq!([sidebar::icon_idle(), sidebar::icon_idle_white(), field_editing_ink()].map(bits), [g.text2, g.text2, g.text].map(bits));
    assert_eq!([tab_plate(TAB_PLATE_IDLE), tab_plate(TAB_PLATE_SELECTED_OVER)].map(bits), [ink(0.08), ink(0.13)], "the plated tabs");
    assert_eq!(code(overlay_dim(0.5)), [226, 238, 245]);
    assert_eq!(code(focus_border()), [0x1b, 0x2c, 0x38]);
    assert_eq!(text_tertiary(), g.tertiary);
}

/// **The player keeps its dark chrome over video on a light canvas**: inside [`over_video`] the
/// inks are Litefin's in-player white .95 / .7 / .55 over Black's surfaces, and the page's ground
/// comes back after it; Light Tinted and the dark modes draw their player on their own ground.
#[test]
fn the_player_keeps_its_dark_chrome_over_video() {
    for mode in [Mode::Frost, Mode::Paper, Mode::ClassicLight] {
        let _worn = wear_mode_for_test(DEFAULT_ACCENT, true, mode, false, false);
        let page = palette();
        let clear = nj_gfx::gfx::tokens::clear_rgb();
        let (text, text2, text3, panel, tertiary, ink, inside) = {
            let _video = over_video();
            let inside = nj_gfx::gfx::tokens::clear_rgb();
            (text_primary(), text_secondary(), text_faint(), surface_panel(), text_tertiary(), control_idle_ink(), inside)
        };
        assert_eq!([text, text2, text3].map(code), [[0xf2; 3], [0xb3; 3], [0x8c; 3]], "{mode:?}");
        assert_eq!([panel, tertiary, ink].map(bits), [COOL_870, TEXT_TERTIARY, WHITE].map(bits), "{mode:?}");
        assert_eq!(palette(), page, "{mode:?}: the page's ground is put back");
        assert_eq!((clear, inside, nj_gfx::gfx::tokens::clear_rgb()), (clear_rgb(), clear, clear),
            "{mode:?}: the renderer's clear is the page's throughout");
    }
    let _tinted = wear_mode_for_test(DEFAULT_ACCENT, true, Mode::TintedLight, false, false);
    let page = palette();
    let _video = over_video();
    assert_eq!(palette(), page);
}

/// **Settings' category column stands on `--sidebar-bg`**: the alternate shade in the modes whose
/// `_applyDynamicTheme` maps it there (Tinted, Light Tinted, Dark Classic, Light Classic), the page
/// in the others, and Black's `#000000`.
#[test]
fn the_settings_column_takes_the_sidebar_shade_where_litefin_sets_it() {
    for mode in Mode::ALL {
        let _worn = wear_mode_for_test(DEFAULT_ACCENT, true, mode, false, false);
        let g = palette().ground;
        let alt = matches!(mode, Mode::Tinted | Mode::TintedLight | Mode::ClassicDark | Mode::ClassicLight);
        assert_eq!(settings_column(), if alt { g.page_alt } else { g.page }, "{mode:?}");
        if alt {
            assert_ne!(g.page_alt, g.page, "{mode:?}: a shade of its own");
        }
    }
    let _black = wear_mode_for_test(DEFAULT_ACCENT, true, Mode::Black, false, false);
    assert_eq!(code(settings_column()), [0; 3]);
}

/// The light modes ride the same one publish: the renderer clears to the light page.
#[test]
fn a_worn_light_mode_reaches_the_renderer() {
    {
        let _paper = wear_mode_for_test(DEFAULT_ACCENT, true, Mode::Paper, false, false);
        assert_eq!(code(surface_app()), [0xf2, 0xea, 0xd9]);
        let [r, g, b, _] = surface_app();
        assert_eq!(nj_gfx::gfx::tokens::clear_rgb(), (r, g, b));
    }
    assert_eq!(palette(), Palette::DEFAULT);
}

/// `c` as it composites over the opaque `ground`, as a code.
fn on(c: [f32; 4], ground: [f32; 4]) -> [u8; 3] {
    code(over(Css(code(c), c[3]), code(ground)))
}

/// **The details page's accent-dark panels read on a light canvas.** The focused rich-metadata
/// table is the accent at .07 (`frost.css` / `paper.css` `.details-rich-meta:focus`, Light
/// Classic alike) and a season's episode row the mode's card toward its hover shade; the primary
/// and secondary inks drawn on them hold 4.5:1 over the page.
#[test]
fn the_details_panels_read_on_a_light_canvas() {
    for mode in [Mode::Frost, Mode::Paper, Mode::ClassicLight] {
        let _worn = wear_mode_for_test(DEFAULT_ACCENT, true, mode, false, false);
        let g = palette().ground;
        assert_eq!(bits(details_lf::table_focus()), bits(with_a(brand_fill(), 0.07)), "{mode:?}");
        assert_eq!([details_lf::episode_row(0.0), details_lf::episode_row(1.0)].map(bits), [g.card, g.card_hover].map(bits), "{mode:?}");
        for (what, panel) in [("table", details_lf::table_focus()), ("row", details_lf::episode_row(0.0)), ("focused row", details_lf::episode_row(1.0))] {
            let ground = on(panel, g.page);
            for (ink, name) in [(text_primary(), "primary"), (text_secondary(), "secondary")] {
                let c = lf::contrast(code(ink), ground);
                assert!(c >= 4.5, "{mode:?}: the {name} ink on the {what} {c:.2}:1");
            }
        }
    }
}

/// **A light canvas rests its controls on its own plate**: the keyed Accent face at rest is the
/// mode's `--jf-button-bg` under its ink (Litefin's `.btn-secondary`), a destructive one leans that
/// plate toward the danger hue, and the label holds 4.5:1 on the page and on a panel. Light
/// Tinted, a mid-tone canvas, keeps the dark face keyed off its page under white.
#[test]
fn a_light_canvas_rests_its_controls_on_its_own_plate() {
    use crate::ui::widgets::{ControlGround, ControlPalette, ControlStyle};
    for mode in [Mode::Frost, Mode::Paper, Mode::ClassicLight] {
        let _worn = wear_mode_for_test(DEFAULT_ACCENT, true, mode, false, false);
        let g = palette().ground;
        assert_eq!(bits(ControlPalette::default().idle_for_test()), bits(control_idle_fill()), "{mode:?}");
        let (face, ink) = ControlStyle::Accent.colors(false, ControlGround::Keyed);
        assert_eq!([face, ink].map(bits), [control_idle_fill(), g.ink].map(bits), "{mode:?}");
        let (danger, _) = ControlStyle::Danger.colors(false, ControlGround::Keyed);
        assert_eq!(bits(danger), bits(mix(control_idle_fill(), DANGER, DANGER_IDLE_TINT)), "{mode:?}");
        for (what, ground) in [("page", g.page), ("panel", g.panel)] {
            let c = lf::contrast(code(ink), on(face, ground));
            assert!(c >= 4.5, "{mode:?}: the idle label on the {what} {c:.2}:1");
        }
        // a focused destructive control keeps Litefin's white label on its red face
        let (red, label) = ControlStyle::Danger.colors(true, ControlGround::Keyed);
        assert_eq!([red, label].map(bits), [DANGER, WHITE].map(bits), "{mode:?}: the focused danger face");
    }
    let _tinted = wear_mode_for_test(DEFAULT_ACCENT, true, Mode::TintedLight, false, false);
    let (face, ink) = ControlStyle::Accent.colors(false, ControlGround::Keyed);
    assert_ne!(face, control_idle_fill());
    assert_eq!(ink, CONTROL_IDLE_INK);
}

/// **A light canvas rings an idle row's badge in its ink**: a table row's outlined chip (the
/// track pickers' Forced/SDH, Also available's resolutions) strokes [`OVERLAY_BORDER`]'s weight
/// on the white ramp, so on Frost, Paper and Light Classic the ring holds 3:1 over the panel the
/// pickers stand on, where white .55 would vanish; the dark modes keep the constant.
#[test]
fn a_light_canvas_rings_its_row_badges_in_its_ink() {
    use crate::ui::draw_census::capture_prims;
    use crate::ui::fixture::FixtureMeasure as M;
    use crate::ui::table::{Badge, Row, Section, TableView};
    let mut t = TableView::new();
    t.set_sections(vec![Section::new("").row(Row::new("English")).row(Row::new("English").badge(Badge::Forced))], 0, false);
    let strokes = |c: [f32; 4]| {
        let want = [4, c[0].to_bits() as u64, c[1].to_bits() as u64, c[2].to_bits() as u64, c[3].to_bits() as u64];
        let prims = capture_prims(|| t.draw(crate::ui::Painter::recording(), crate::ui::Rect::new(0.0, 0.0, 900.0, 400.0), &M));
        prims.iter().any(|p| p.tag == 2 && p.values.windows(5).any(|w| w == want))
    };
    for mode in [Mode::Frost, Mode::Paper, Mode::ClassicLight] {
        let _worn = wear_mode_for_test(DEFAULT_ACCENT, true, mode, false, false);
        let g = palette().ground;
        assert_eq!(bits(overlay_border()), bits(with_a(g.ink, 0.55)), "{mode:?}");
        assert!(strokes(overlay_border()) && !strokes(OVERLAY_BORDER), "{mode:?}: the idle chip is ringed in the ink");
        let c = lf::contrast(on(overlay_border(), g.panel), code(g.panel));
        assert!(c >= 3.0, "{mode:?}: the ring on the panel {c:.2}:1");
    }
    let _black = wear_mode_for_test(DEFAULT_ACCENT, true, Mode::Black, false, false);
    assert!(strokes(OVERLAY_BORDER), "Black rings it in white .55");
}
