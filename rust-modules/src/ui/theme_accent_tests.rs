//! theme-accent slice: the runtime palette (`theme::Palette`) - the default accent derives today's
//! constants bit for bit, every accent role reads its own palette field on every swatch, Litefin's
//! formulas reproduce its codes, every swatch inks its fills legibly and keeps Litefin's ink on the
//! page, and Rounded Corners off squares the ladder.
use super::*;

fn bits(c: [f32; 4]) -> [u32; 4] {
    c.map(f32::to_bits)
}
fn code(c: [f32; 4]) -> [u8; 3] {
    [c[0], c[1], c[2]].map(|v| (v * 255.0).round() as u8)
}

/// One accent role: its name, the role, what it is of the palette it reads, and the constant every
/// build before the setting drew.
type Role = (&'static str, fn() -> [f32; 4], fn(&Palette) -> [f32; 4], [f32; 4]);

fn roles() -> [Role; 37] {
    [
        ("brand_fill", brand_fill, |p| p.accent, VIOLET_500),
        ("brand_fill_hover", brand_fill_hover, |p| p.hover, VIOLET_400),
        ("brand_fill_active", brand_fill_active, |p| p.active, VIOLET_600),
        ("brand_ink", brand_ink, |p| p.ink, VIOLET_200),
        ("brand_tint", brand_tint, |p| with_a(p.accent, 0.20), with_a(VIOLET_500, 0.20)),
        ("brand_row_focus", brand_row_focus, |p| with_a(p.accent, 0.15), with_a(VIOLET_500, 0.15)),
        ("brand_panel", brand_panel, |p| with_a(p.dark, 0.65), with_a(VIOLET_950, 0.65)),
        ("brand_panel_focus", brand_panel_focus, |p| with_a(p.dark, 0.85), with_a(VIOLET_950, 0.85)),
        ("selected_fill", selected_fill, |p| p.content, VIOLET_200),
        ("selected_ink", selected_ink, |p| p.content_ink, VIOLET_500),
        ("brand_active_ink", brand_active_ink, |p| p.accent, VIOLET_500),
        ("focus_ring", focus_ring, |p| p.accent, VIOLET_500),
        ("focus_border", focus_border, |p| p.border, VIOLET_200),
        ("resume_fill", resume_fill, |p| p.accent, VIOLET_500),
        ("resume_fill_end", resume_fill_end, |p| p.hover, VIOLET_400),
        ("ink_on_resume", ink_on_resume, |p| p.ink, VIOLET_200),
        ("sidebar::icon_focus", sidebar::icon_focus, |p| p.ink, VIOLET_200),
        ("sidebar::squircle_focus", sidebar::squircle_focus, |p| p.accent, VIOLET_500),
        ("sidebar::label_fill", sidebar::label_fill, |p| p.accent, VIOLET_500),
        ("sidebar::label_ink", sidebar::label_ink, |p| p.ink, VIOLET_200),
        ("sidebar::popover_row_focus", sidebar::popover_row_focus, |p| p.accent, VIOLET_500),
        ("sidebar::popover_ink_focus", sidebar::popover_ink_focus, |p| p.ink, VIOLET_200),
        ("sidebar::icon_accent", sidebar::icon_accent, |p| p.accent, VIOLET_500),
        ("sidebar::plate_tinted", sidebar::plate_tinted, |p| with_a(p.dark, 0.85), with_a(VIOLET_950, 0.85)),
        ("osd::button_focus_fill", osd::button_focus_fill, |p| p.accent, VIOLET_500),
        ("osd::button_focus_ink", osd::button_focus_ink, |p| p.ink, VIOLET_200),
        ("osd::button_active_ink", osd::button_active_ink, |p| p.accent, VIOLET_500),
        ("osd::seek_fill", osd::seek_fill, |p| p.accent, VIOLET_500),
        ("osd::card_label", osd::card_label, |p| with_a(p.accent, 0.90), with_a(VIOLET_500, 0.90)),
        ("osd::seek_ink_accent", osd::seek_ink_accent, |p| p.accent, VIOLET_500),
        ("osd::seek_ink_inverted", osd::seek_ink_inverted, |p| p.accent, VIOLET_500),
        ("home_lf::focus_band", home_lf::focus_band, |p| with_a(p.accent, 0.15), with_a(VIOLET_500, 0.15)),
        ("home_lf::pill_active", home_lf::pill_active, |p| p.content, VIOLET_200),
        ("home_lf::pill_fill", home_lf::pill_fill, |p| p.accent, VIOLET_500),
        ("browse_lf::genre_header_ring", browse_lf::genre_header_ring, |p| p.accent, VIOLET_500),
        ("browse_lf::search_border_focus", browse_lf::search_border_focus, |p| p.accent, VIOLET_500),
        ("settings_lf::login_ring", settings_lf::login_ring, |p| p.accent, VIOLET_500),
    ]
}

/// The OSD button styles that name the accent, as `[on, focus_fill, focus_ink, focus_border,
/// inverted_border]`, then the card badge's fill and ink.
fn buttons() -> [[[u32; 4]; 5]; 7] {
    let p = |b: osd::ButtonPalette| [b.on, b.focus_fill, b.focus_ink, b.focus_border, b.inverted_border].map(bits);
    [
        p(osd::buttons_theme_default()),
        p(osd::buttons_theme_inverted()),
        p(osd::buttons_white_accent()),
        p(osd::buttons_black_accent()),
        p(osd::buttons_accent_white()),
        p(osd::buttons_accent_black()),
        [bits(cards_lf::badge_fill()), bits(cards_lf::badge_ink()), [0; 4], [0; 4], [0; 4]],
    ]
}
/// [`buttons`] by definition: theme default, theme inverted, the four fixed-ink styles, the badge.
fn buttons_from(a: [f32; 4], i: [f32; 4], c: [f32; 4], ci: [f32; 4]) -> [[[u32; 4]; 5]; 7] {
    [
        [a, a, i, i, a],
        [c, c, ci, a, c],
        [WHITE, NEUTRAL_50, a, a, WHITE],
        [BLACK, NEUTRAL_700, a, a, BLACK],
        [a, a, WHITE, WHITE, a],
        [a, a, BLACK, BLACK, a],
        [a, i, [0.0; 4], [0.0; 4], [0.0; 4]],
    ]
    .map(|row| row.map(bits))
}

/// **At the default accent every derived role is bit for bit the constant it was**: Litefin's
/// formulas, run on `#6b6ede`, land on the codes this file wrote down, and every role reads
/// them as before (the right-hand column is the pre-setting definition).
#[test]
fn the_default_accent_derives_todays_constants_bit_for_bit() {
    assert_eq!(Palette::of(DEFAULT_ACCENT, true), Palette::DEFAULT);
    assert_eq!(SWATCHES[0], DEFAULT_ACCENT, "Litefin Purple Blue is the first swatch");
    assert_eq!(palette(), Palette::DEFAULT, "a thread that publishes nothing wears the default");
    for (name, role, _, before) in roles() {
        assert_eq!(bits(role()), bits(before), "{name}");
    }
    // theme inverted was the lavender under the violet
    assert_eq!(buttons(), buttons_from(VIOLET_500, VIOLET_200, VIOLET_200, VIOLET_500), "the OSD button styles and the badge");
    assert_eq!((radius::base(), radius::lg(), card_ring_rad(), card_focus_ring_rad()), (12.0, 16.0, 9.0, 12.0),
        "corners on: the radii every build drew");
}

/// **Every accent role reads its own field on every swatch**: worn, each role is what its column
/// says it is of `Palette::of(swatch)`. At the default most fields share a code, so this is where
/// a role that read the wrong one (the border's code for the ink, the ink for the selected plate)
/// shows; the second half proves the swatches tell every pair of fields apart.
#[test]
fn every_accent_role_follows_the_worn_swatch() {
    for (i, &c) in SWATCHES.iter().enumerate() {
        let p = Palette::of(c, true);
        let _worn = wear_for_test(c, true);
        assert_eq!(palette(), p);
        for (name, role, of, _) in roles() {
            assert_eq!(bits(role()), bits(of(&p)), "swatch {i} {c:02x?}: {name}");
        }
        assert_eq!(buttons(), buttons_from(p.accent, p.ink, p.content, p.content_ink), "swatch {i} {c:02x?}: the OSD styles, the badge");
    }
    let fields: [fn(&Palette) -> [f32; 4]; 8] =
        [|p| p.accent, |p| p.hover, |p| p.active, |p| p.ink, |p| p.content, |p| p.content_ink, |p| p.border, |p| p.dark];
    for a in 0..fields.len() {
        for b in a + 1..fields.len() {
            let apart = SWATCHES.iter().any(|&c| {
                let p = Palette::of(c, true);
                fields[a](&p) != fields[b](&p)
            });
            assert!(apart, "fields {a} and {b} share a code on every swatch, so no role could tell them apart");
        }
    }
}

/// The fifth-root power is `powf(2.4)` to within rounding over every 8-bit code.
#[test]
fn the_plain_power_matches_powf() {
    for v in 0..=255u8 {
        let x = (f64::from(v) / 255.0 + 0.055) / 1.055;
        let (ours, libm) = (lf::pow_2_4(x), x.powf(2.4));
        assert!((ours - libm).abs() <= 4.0 * f64::EPSILON * libm.max(1e-300), "{v}: {ours} against {libm}");
    }
    assert_eq!(lf::pow_2_4(0.0), 0.0);
}

/// Litefin's arithmetic on a bright swatch (Yellow `#ffeb3b`), against the codes its
/// `ThemeUtils` gives: hover and active a lightness step either side, the dark ink a bright
/// accent takes, the soft light its focus border takes, and the dark rgb.
#[test]
fn litefins_derivations_reproduce_its_codes() {
    let y = Palette::of([0xff, 0xeb, 0x3b], true);
    assert_eq!([y.hover, y.active, y.ink, y.border, y.dark].map(code),
        [[0xff, 0xf0, 0x6e], [0xff, 0xe6, 0x08], [0x3a, 0x35, 0x03], [0xd8, 0xd7, 0xca], [36, 34, 15]]);
    let g = Palette::of([0x3a, 0x3a, 0x3c], true);
    assert_eq!([g.hover, g.active, g.ink, g.dark].map(code), [[0x53, 0x53, 0x56], [0x21, 0x21, 0x22], [0xe5, 0xe5, 0xe6], [22, 22, 29]],
        "Graphite: a dark accent's light ink");
    let w = Palette::of([0xff; 3], true);
    assert_eq!([w.hover, w.ink].map(code), [[0xff; 3], [0x1f; 3]], "White: lightness caps at 100, achromatic ink");
}

/// **Every swatch inks its fills legibly, and keeps Litefin's ink on the page**: worn, the ink on
/// the accent (a focused button, the sidebar's label, a badge), the selected plate's label and the
/// OSD's Theme Inverted focused icon read at least as well as Litefin's own default pair does.
/// What stands on the page (the selected plate, the hero's active pill, the Theme Inverted marks)
/// is Litefin's own pick, so a swatch whose ink on the accent flipped dark still draws them light
/// over the black page and the video, as does the focus border on every swatch.
#[test]
fn every_swatch_inks_its_fills_legibly_and_keeps_litefins_ink_on_the_page() {
    let floor = lf::contrast([0xd4, 0xd5, 0xf7], DEFAULT_ACCENT);
    assert!((floor - 2.99).abs() < 0.01, "the default pair is Litefin's 2.99:1, {floor}");
    let page = [0, 0, 0];
    let mut flipped = 0;
    for (i, &c) in SWATCHES.iter().enumerate() {
        let _worn = wear_for_test(c, true);
        let bright = lf::luminance(c) > 0.4;
        let litefin = lf::ink(c, bright);
        let ink = code(brand_ink());
        assert!(ink == litefin || ink == lf::ink(c, !bright), "swatch {i}: one of Litefin's two inks");
        if lf::contrast(litefin, c) >= floor {
            assert_eq!(ink, litefin, "swatch {i}: Litefin's own pick where it reads");
        } else {
            flipped += 1;
        }
        let inverted = osd::buttons_theme_inverted();
        let pairs = [("ink on the accent", brand_ink(), brand_fill()), ("the selected plate", selected_ink(), selected_fill()),
            ("Theme Inverted focused", inverted.focus_ink, inverted.focus_fill)];
        for (what, fg, bg) in pairs {
            let ratio = lf::contrast(code(fg), code(bg));
            assert!(ratio >= floor, "swatch {i} {c:02x?}: {what} {ratio:.2}:1 under the default pair's {floor:.2}:1");
        }
        for (what, on_page) in [("selected_fill", selected_fill()), ("pill_active", home_lf::pill_active()),
            ("Theme Inverted on", inverted.on), ("Theme Inverted border", inverted.inverted_border)] {
            assert_eq!(code(on_page), litefin, "swatch {i} {c:02x?}: {what} is Litefin's own pick");
            if !bright {
                let ratio = lf::contrast(litefin, page);
                assert!(ratio >= 4.5, "swatch {i} {c:02x?}: {what} {ratio:.2}:1 on the page");
            }
        }
        let border = lf::contrast(code(focus_border()), page);
        assert!(border >= 4.5, "swatch {i} {c:02x?}: the focus border {border:.2}:1 on the page");
    }
    assert!(flipped > 0, "some swatch flips its ink, so the page roles are tested against a flip");
}

/// **Rounded Corners off squares the ladder**: both rungs, the card image and its ring are 0; on,
/// today's 12 and 16. A circle by shape (a profile avatar, a switch's knob, a swatch) is not on
/// the ladder and stays round either way.
#[test]
fn rounded_corners_off_squares_the_ladder_and_leaves_circles_round() {
    let tile = crate::ui::Rect::new(0.0, 0.0, 220.0, 220.0);
    let profiles = crate::ui::card_row::RowStyle::PROFILES;
    let home = crate::ui::card_row::RowStyle::home();
    {
        let _off = wear_for_test(DEFAULT_ACCENT, false);
        assert_eq!((radius::base(), radius::lg(), card_ring_rad(), card_focus_ring_rad()), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(home.tile_radius(tile, 1.0), 0.0, "a poster's image corner follows the ladder");
        assert_eq!(profiles.tile_radius(tile, 1.0), 110.0, "an avatar is a circle by shape");
        assert_eq!(palette().accent, VIOLET_500, "the corners move nothing else");
    }
    assert_eq!((radius::base(), radius::lg(), home.tile_radius(tile, 1.0)), (12.0, 16.0, 9.0), "dropped: corners on again");
}

/// The palette is published per thread and derived only on a change; a nested guard hands its
/// outer palette back.
#[test]
fn publishing_is_a_compare_until_the_choice_changes() {
    assert!(!publish_themed(DEFAULT_ACCENT, true, Mode::Black, false, false), "the default is already worn");
    {
        let _y = wear_for_test(SWATCHES[13], true);
        assert_eq!(brand_fill(), swatch(SWATCHES[13]));
        assert!(!publish_themed(SWATCHES[13], true, Mode::Black, false, false), "the same choice again changes nothing");
        let other = std::thread::spawn(brand_fill).join().unwrap();
        assert_eq!(other, VIOLET_500, "another thread wears its own palette");
        {
            let _off = wear_for_test(SWATCHES[13], false);
            assert!(!palette().rounded);
        }
        assert_eq!(palette(), Palette::of(SWATCHES[13], true), "the inner guard hands Yellow back");
    }
    assert_eq!(palette(), Palette::DEFAULT);
}
