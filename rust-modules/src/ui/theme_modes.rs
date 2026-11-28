//! theme-modes slice: **Litefin's dark Theme Modes** (`docs/litefin-settings.md` 1, "Theme modes
//! (LayoutManager)"): the page, its surfaces and its inks for each mode, as Litefin's
//! `LayoutManager._applyDynamicTheme` and the mode's stylesheet (`src/themes/<mode>.css`) state
//! them. Black (OLED), the default, is the constants every build before the setting drew, bit for
//! bit ([`Ground::BLACK`]).
//!
//! Litefin writes several of these as translucent colours over its page. A role that was opaque
//! here stays opaque: its colour is Litefin's composited over the mode's page (`--jf-background`)
//! and rounded to a code, as [`super::text_secondary`]'s `#cccccc` is Litefin's white .8 over
//! black. A role that was already a film (a divider, a control plate, an action button, a switch
//! track) keeps Litefin's alpha. The atmosphere layers some modes paint under the page (Ember's
//! firelight, Ambient's glow, Frost's glacier sky, Paper's parchment vignette) are not drawn.
//!
//! theme-light slice: **Litefin's light modes.** Frost, Paper and Light Classic put dark ink on a
//! light canvas, so their ground is *flipped* ([`Ground::flipped`]): the chrome Litefin draws as
//! translucent white over a dark page (the white ramp: rail squircles, hero badges, pager dots,
//! tech pills, the swatch rims) is the mode's ink at the alphas `frost.css` / `paper.css` restate
//! for a light canvas, the hero's copy stands on their pale vignette at every Text Vignette
//! Contrast level, a modal's dim is their
//! overlay colour, and the player keeps its dark chrome over video ([`Ground::video`]). Light
//! Tinted keeps cream inks on its mid-tone tinted page, so it is drawn as the dark modes are.
use super::{
    lf, rgb8, with_a, BLACK, COOL_400, COOL_870, GREY_08, GREY_0A, GREY_12, GREY_18, GREY_22, GREY_2A, GREY_44, GREY_66,
    GREY_CC, WHITE,
};
use nj_gfx::gfx::tokens::NEUTRAL_500;

/// Theme Mode, in Litefin's picker order (`DisplayTab` `theme-mode-select`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    /// Black (OLED): every build before the setting.
    #[default]
    Black,
    /// Ambient Glow.
    Ambient,
    Ember,
    Sunset,
    Nocturne,
    Abyss,
    Cyberpunk,
    /// Tinted: every surface derived from the accent (`ThemeUtils.getTintedColors`).
    Tinted,
    /// Light Tinted: a mid-tone page derived from the accent under cream inks
    /// (`ThemeUtils.getTintedLightColors`).
    TintedLight,
    /// Dark Classic.
    ClassicDark,
    Frost,
    Paper,
    /// Light Classic.
    ClassicLight,
}

impl Mode {
    /// Litefin's dark modes, in the picker's order.
    pub const DARK: [Mode; 9] = [
        Mode::Black, Mode::Ambient, Mode::Ember, Mode::Sunset, Mode::Nocturne, Mode::Abyss, Mode::Cyberpunk, Mode::Tinted,
        Mode::ClassicDark,
    ];
    /// theme-light slice: Litefin's light modes (its `isLightMode`), in the picker's order.
    pub const LIGHT: [Mode; 4] = [Mode::TintedLight, Mode::Frost, Mode::Paper, Mode::ClassicLight];
    /// Every mode the picker offers, in its order.
    pub const ALL: [Mode; 13] = [
        Mode::Black, Mode::Ambient, Mode::Ember, Mode::Sunset, Mode::Nocturne, Mode::Abyss, Mode::Cyberpunk, Mode::Tinted,
        Mode::TintedLight, Mode::ClassicDark, Mode::Frost, Mode::Paper, Mode::ClassicLight,
    ];

    /// The mode's own accent (`DEFAULT_MODE_COLORS`), which Override Theme Color puts in place of
    /// the Theme color; `None` for a mode that has none, where the setting is not offered.
    pub const fn signature(self) -> Option<[u8; 3]> {
        match self {
            Mode::Ember => Some([0xe8, 0x85, 0x3c]),
            Mode::Sunset => Some([0xff, 0x7a, 0x54]),
            Mode::Nocturne => Some([0xd8, 0xb2, 0x5c]),
            Mode::Abyss => Some([0x35, 0xd0, 0xcc]),
            Mode::Cyberpunk => Some([0xff, 0x2d, 0x78]),
            Mode::Frost => Some([0x3d, 0x9b, 0xe9]),
            Mode::Paper => Some([0x8a, 0x5a, 0x33]),
            Mode::Black | Mode::Ambient | Mode::Tinted | Mode::TintedLight | Mode::ClassicDark | Mode::ClassicLight => None,
        }
    }

    /// Lighter Background swaps the page with its alternate shade in these modes only.
    pub const fn offers_lighter(self) -> bool {
        matches!(self, Mode::Tinted | Mode::TintedLight | Mode::ClassicDark | Mode::ClassicLight)
    }
}

/// **One mode's ground**: what every page, surface and ink role reads ([`super::palette`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    /// `--jf-background`: the page, the GL clear, the plane cover.
    pub page: [f32; 4],
    /// `--jf-background-alt`.
    pub page_alt: [f32; 4],
    /// `--jf-surface`: a card image's loading fill, the sign-in inputs.
    pub surface: [f32; 4],
    /// `--jf-card-bg` and `--jf-card-bg-hover`.
    pub card: [f32; 4],
    pub card_hover: [f32; 4],
    /// A menu's, an alert's and a Settings panel's material: the surface over the alternate shade
    /// (Litefin's `.library-modal` is `--jf-background-alt`). Black keeps its libraries popover's
    /// `#18191c`, its one floating panel.
    pub panel: [f32; 4],
    /// `--jf-text-primary`, `-secondary`, `-tertiary` and `-disabled`.
    pub text: [f32; 4],
    pub text2: [f32; 4],
    pub text3: [f32; 4],
    pub disabled: [f32; 4],
    /// `--jf-divider`.
    pub divider: [f32; 4],
    /// `--jf-button-bg`, `--jf-button-hover`, `--jf-input-bg` and `--jf-input-border`.
    pub control: [f32; 4],
    pub control_hover: [f32; 4],
    pub input: [f32; 4],
    pub input_border: [f32; 4],
    /// `--jf-action-btn-bg` and `--jf-action-btn-border`.
    pub action: [f32; 4],
    pub action_border: [f32; 4],
    /// `--jf-switch-bg`: a toggle's track while off.
    pub switch_off: [f32; 4],
    /// `--sidebar-bg`, Collapsed Sidebar Color's Theme plate: transparent where Litefin maps it so
    /// the page shows through.
    pub rail: [f32; 4],
    // ---- theme-light slice
    /// The white ramp's ink ([`super::ramp`]): white, or a flipped mode's dark ink
    /// (`--light-ink`, Light Classic's primary text).
    pub ink: [f32; 4],
    /// Frost, Paper and Light Classic: dark ink on a light canvas, so the white ramp, the hero's
    /// copy and the modal dim take the light canvas's values.
    pub flipped: bool,
    /// [`super::text_tertiary`]: the dim ink of fine print on the page, its panels and washes.
    pub tertiary: [f32; 4],
    /// A modal dim's ink, opaque: black, or the mode's `--jf-overlay-bg` colour.
    pub dim: [f32; 4],
    /// `--jf-button-border-focus` where a light canvas's stylesheet names it; `None`, the
    /// accent's ink (`Palette`'s border).
    pub focus_border: Option<[f32; 4]>,
    /// The hero vignette behind its copy on a light canvas at every Text Vignette Contrast level
    /// (`.hero-item::before`'s start, 45 % and end stops); `None`, the setting's black at its level.
    pub wash: Option<[[f32; 4]; 3]>,
    /// `.hero-logo`'s drop-shadow ink where the stylesheet gives one (Frost, Paper): a clearLogo
    /// is near-white artwork, which would vanish on the pale wash (`super::hero_logo_shadow`).
    pub logo_shadow: Option<[f32; 4]>,
    // ---- end theme-light slice
}

impl Ground {
    /// Black (OLED): the constants every build before the setting drew.
    pub const BLACK: Ground = Ground {
        page: NEUTRAL_500,
        page_alt: NEUTRAL_500,
        surface: GREY_0A,
        card: GREY_08,
        card_hover: GREY_12,
        panel: COOL_870,
        text: WHITE,
        text2: GREY_CC,
        text3: GREY_66,
        disabled: GREY_44,
        divider: with_a(WHITE, 0.05),
        control: with_a(GREY_22, 0.92),
        control_hover: GREY_2A,
        input: GREY_18,
        input_border: GREY_22,
        action: with_a(WHITE, 0.10),
        action_border: with_a(WHITE, 0.20),
        switch_off: with_a(WHITE, 0.15),
        // `--sidebar-bg` `#101010` on the nearest stop, as the browse-look slice drew it
        rail: GREY_12,
        ink: WHITE,
        flipped: false,
        tertiary: COOL_400,
        dim: BLACK,
        focus_border: None,
        wash: None,
        logo_shadow: None,
    };

    /// Mode `mode`'s ground; the tinted modes derive it from `accent` (the accent the palette
    /// wears), and `lighter` swaps the page with its alternate shade where the mode offers it.
    pub fn of(mode: Mode, accent: [u8; 3], lighter: bool) -> Ground {
        match mode {
            Mode::Black => Ground::BLACK,
            Mode::Tinted => Spec::tinted(accent, lighter).ground(),
            Mode::TintedLight => Spec::tinted_light(accent, lighter).ground(),
            Mode::Frost | Mode::Paper | Mode::ClassicLight => Spec::light(mode, lighter).ground(),
            _ => Spec::fixed(mode, lighter).ground(),
        }
    }

    /// theme-light slice: what the player draws over the video plane on this ground. A flipped
    /// mode's player keeps Litefin's dark chrome (`frost.css` / `paper.css` map the inks back to
    /// white inside `.player-osd`, its menus and its modals and leave the scrims and panels dark):
    /// Black's surfaces under white .95 / .7 / .55 / .35 text, a white .12 button hover and white
    /// .08 action plates inside a white .16 edge. Every other ground is its own player's.
    pub fn video(self) -> Ground {
        if !self.flipped {
            return self;
        }
        let ink = |a: f32| over(Css(W, a), [0; 3]);
        Ground {
            text: ink(0.95),
            text2: ink(0.70),
            text3: ink(0.55),
            disabled: ink(0.35),
            control_hover: with_a(WHITE, 0.12),
            action: with_a(WHITE, 0.08),
            action_border: with_a(WHITE, 0.16),
            ..Ground::BLACK
        }
    }
}

/// A colour as Litefin writes it: a code and its alpha (1 for an opaque code).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Css(pub(super) [u8; 3], pub(super) f32);

const W: [u8; 3] = [0xff; 3];
const fn code(c: [u8; 3]) -> Css {
    Css(c, 1.0)
}

/// One mode's values as Litefin states them.
#[derive(Clone, Copy, Debug)]
pub(super) struct Spec {
    pub(super) page: [u8; 3],
    pub(super) alt: [u8; 3],
    pub(super) surface: Css,
    pub(super) card: Css,
    pub(super) card_hover: Css,
    pub(super) divider: Css,
    pub(super) text: [u8; 3],
    pub(super) text2: Css,
    pub(super) text3: Css,
    pub(super) disabled: Css,
    pub(super) action: Css,
    pub(super) action_border: Css,
    pub(super) switch_off: Css,
    /// `--sidebar-bg` is the alternate shade (else transparent).
    pub(super) rail_alt: bool,
    // ---- theme-light slice
    /// `--jf-button-bg`, `--jf-button-hover`, `--jf-input-bg` and `--jf-input-border`.
    pub(super) controls: [Css; 4],
    /// The [`Ground::tertiary`] ink over the page; `None`, the constant every dark mode draws.
    pub(super) tertiary: Option<Css>,
    /// A light canvas's own values ([`Ground::flipped`]).
    pub(super) light: Option<Light>,
}

/// theme-light slice: what a light canvas's stylesheet restates for dark ink.
#[derive(Clone, Copy, Debug)]
pub(super) struct Light {
    /// `--light-ink` (Light Classic, which names none, its primary text).
    pub(super) ink: [u8; 3],
    /// `--jf-overlay-bg`'s colour.
    pub(super) dim: [u8; 3],
    /// `--jf-button-border-focus`.
    pub(super) focus: [u8; 3],
    /// The hero vignette's three stops.
    pub(super) wash: [Css; 3],
    /// [`Ground::logo_shadow`].
    pub(super) logo_shadow: Option<Css>,
}

/// `_applyDynamicTheme`'s button, hover, input and input-border films for every dark mode but
/// Black.
const DARK_CONTROLS: [Css; 4] = [Css(W, 0.10), Css(W, 0.20), Css(W, 0.08), Css(W, 0.15)];

impl Spec {
    /// A mode Litefin writes out: its `_applyDynamicTheme` block (page, alternate shade, surface,
    /// card, card hover, divider, the text inks) and its stylesheet (disabled ink, action button,
    /// switch track). Dark Classic's Lighter Background swaps `#101010` and `#151515`.
    pub(super) fn fixed(mode: Mode, lighter: bool) -> Spec {
        let tint = |c: [u8; 3], s: f32, k: f32, kh: f32, d: f32| (Css(c, s), Css(c, k), Css(c, kh), Css(c, d));
        let (page, alt, (surface, card, card_hover, divider), text, text2, text3, disabled, action, action_border, switch_off) = match mode {
            Mode::Ambient => ([0x0a, 0x0b, 0x0c], [0x07, 0x08, 0x09], tint(W, 0.035, 0.045, 0.10, 0.06), W, Css(W, 0.8),
                code([0x66; 3]), Css(W, 0.3), Css(W, 0.06), Css(W, 0.10), Css(W, 0.15)),
            Mode::Ember => ([0x0d, 0x09, 0x06], [0x15, 0x0d, 0x07], tint([255, 158, 84], 0.05, 0.08, 0.17, 0.13),
                [0xff, 0xf4, 0xea], Css([255, 235, 214], 0.78), Css([255, 220, 190], 0.55), Css([255, 220, 190], 0.3),
                Css([255, 158, 84], 0.12), Css([255, 158, 84], 0.24), Css([255, 158, 84], 0.2)),
            Mode::Sunset => ([0x1c, 0x14, 0x2e], [0x24, 0x19, 0x38], tint([255, 148, 108], 0.06, 0.09, 0.18, 0.14), W,
                Css([255, 228, 220], 0.8), Css([255, 228, 220], 0.55), Css([255, 228, 220], 0.3),
                Css([255, 148, 108], 0.12), Css([255, 148, 108], 0.26), Css([255, 148, 108], 0.2)),
            Mode::Nocturne => ([0x0c, 0x0e, 0x13], [0x12, 0x15, 0x1d], tint([214, 224, 240], 0.045, 0.07, 0.16, 0.14),
                [0xf6, 0xf2, 0xea], Css([230, 224, 210], 0.76), Css([214, 210, 196], 0.54), Css([214, 210, 196], 0.28),
                Css([214, 224, 240], 0.1), Css([214, 224, 240], 0.2), Css([214, 224, 240], 0.16)),
            Mode::Abyss => ([0x06, 0x11, 0x1c], [0x03, 0x10, 0x1a], tint([140, 220, 215], 0.04, 0.07, 0.15, 0.13),
                [0xef, 0xf7, 0xf6], Css([218, 240, 238], 0.74), Css([196, 224, 224], 0.52), Css([196, 224, 224], 0.26),
                Css([140, 220, 215], 0.09), Css([140, 220, 215], 0.19), Css([140, 220, 215], 0.16)),
            Mode::Cyberpunk => ([0x0a, 0x07, 0x13], [0x10, 0x0b, 0x1e], tint([150, 120, 255], 0.045, 0.07, 0.16, 0.13),
                [0xf2, 0xf4, 0xff], Css([228, 222, 245], 0.76), Css([206, 202, 228], 0.52), Css([206, 202, 228], 0.26),
                Css([150, 120, 255], 0.09), Css([150, 120, 255], 0.19), Css([150, 120, 255], 0.16)),
            Mode::ClassicDark => {
                let (page, alt) = if lighter { ([0x15; 3], [0x10; 3]) } else { ([0x10; 3], [0x15; 3]) };
                (page, alt, (code([0x1a; 3]), code([0x15; 3]), code([0x25; 3]), Css(W, 0.08)), W, Css(W, 0.8),
                    code([0x66; 3]), code([0x44; 3]), Css([40; 3], 0.8), Css(W, 0.2), Css(W, 0.2))
            }
            Mode::Black | Mode::Tinted | Mode::TintedLight | Mode::Frost | Mode::Paper | Mode::ClassicLight => {
                unreachable!("{mode:?} has no dark written-out spec")
            }
        };
        Spec { page, alt, surface, card, card_hover, divider, text, text2, text3, disabled, action, action_border, switch_off,
            rail_alt: mode == Mode::ClassicDark, controls: DARK_CONTROLS, tertiary: None, light: None }
    }

    /// theme-light slice: a light canvas Litefin writes out - its `_applyDynamicTheme` block
    /// (page, alternate shade, surface, card, card hover, divider, the text inks, the button and
    /// input plates) and its stylesheet (disabled ink, action button, switch track, `--light-ink`,
    /// the overlay, the focus border, the hero vignette and the hero logo's drop shadow). Light
    /// Classic's Lighter Background swaps `#fdfdfd` and `#f5f5f5`; Light Classic names no light
    /// ink, so its primary text is the ink, and it restates no hero vignette: Litefin's
    /// immersive-performance hero hides `.hero-item::before`, so its copy stands on the bare page,
    /// and here on its own page at Frost's alphas at every level, in the ink (a black vignette
    /// would darken only the copy's left edge on a light page, under white copy).
    pub(super) fn light(mode: Mode, lighter: bool) -> Spec {
        let ink_at = |c: [u8; 3]| move |a: f32| Css(c, a);
        match mode {
            Mode::Frost => {
                let ink = ink_at([27, 44, 56]);
                Spec { page: [0xe8, 0xf1, 0xf6], alt: [0xdd, 0xe9, 0xf1], surface: Css(W, 0.72), card: code(W),
                    card_hover: code([0xf0, 0xf7, 0xfb]), divider: Css([100, 140, 165], 0.18), text: [0x1b, 0x2c, 0x38],
                    text2: code([0x46, 0x61, 0x71]), text3: code([0x7d, 0x96, 0xa6]), disabled: ink(0.3), action: ink(0.08),
                    action_border: ink(0.18), switch_off: ink(0.14), rail_alt: false,
                    controls: [ink(0.09), ink(0.16), ink(0.06), ink(0.16)], tertiary: Some(ink(0.62)),
                    light: Some(Light { ink: [0x1b, 0x2c, 0x38], dim: [226, 238, 245], focus: [0x1b, 0x2c, 0x38],
                        wash: [Css([245, 250, 253], 0.94), Css([240, 248, 252], 0.6), Css([240, 248, 252], 0.0)],
                        logo_shadow: Some(ink(0.4)) }) }
            }
            Mode::Paper => {
                let ink = ink_at([51, 42, 31]);
                Spec { page: [0xf2, 0xea, 0xd9], alt: [0xe9, 0xdf, 0xca], surface: code([0xfa, 0xf5, 0xea]),
                    card: code([0xf9, 0xf3, 0xe6]), card_hover: code([0xfd, 0xf9, 0xf0]), divider: Css([122, 100, 70], 0.2),
                    text: [0x33, 0x2a, 0x1f], text2: code([0x5d, 0x52, 0x45]), text3: code([0x8a, 0x7d, 0x6a]),
                    disabled: ink(0.3), action: ink(0.06), action_border: ink(0.18), switch_off: ink(0.15), rail_alt: false,
                    controls: [ink(0.07), ink(0.14), ink(0.05), ink(0.16)], tertiary: Some(ink(0.62)),
                    light: Some(Light { ink: [0x33, 0x2a, 0x1f], dim: [50, 40, 28], focus: [0x33, 0x2a, 0x1f],
                        wash: [Css([247, 240, 226], 0.95), Css([242, 233, 214], 0.6), Css([242, 233, 214], 0.0)],
                        logo_shadow: Some(ink(0.4)) }) }
            }
            Mode::ClassicLight => {
                let (page, alt) = if lighter { ([0xf5; 3], [0xfd; 3]) } else { ([0xfd; 3], [0xf5; 3]) };
                let black = ink_at([0; 3]);
                Spec { page, alt, surface: code(W), card: code(W), card_hover: code([0xfc; 3]), divider: code([0xee; 3]),
                    text: [0x10; 3], text2: code([0x66; 3]), text3: code([0x88; 3]), disabled: code([0xcc; 3]),
                    action: black(0.05), action_border: black(0.1), switch_off: black(0.1), rail_alt: true,
                    controls: [code([0xee; 3]), code([0xe0; 3]), code([0xf0; 3]), code([0xdd; 3])], tertiary: Some(code([0x88; 3])),
                    light: Some(Light { ink: [0x10; 3], dim: W, focus: [0; 3],
                        wash: [Css(page, 0.94), Css(page, 0.6), Css(page, 0.0)], logo_shadow: None }) }
            }
            _ => unreachable!("{mode:?} is not a light canvas"),
        }
    }

    /// theme-light slice: Light Tinted, from the accent `c` (`ThemeUtils.getTintedLightColors`):
    /// the accent's hue at 55 % of its saturation (kept within 18..40), the page at lightness 26,
    /// the alternate shade 20, the surface 22, a card 31, its hover 38 and the divider 35; the
    /// primary ink the hue at lightness 93 (saturation at most 20), the secondary and tertiary
    /// `rgba(242,237,230,.75)` and `.5`. Lighter Background swaps the page with the alternate
    /// shade. The stylesheet is `tinted.css` (disabled ink, action button, switch track); the
    /// button and input plates are Tinted's, where Litefin's dynamic block hands Light Tinted the
    /// light canvases' `#eeeeee` plates under its cream labels.
    pub(super) fn tinted_light(c: [u8; 3], lighter: bool) -> Spec {
        let (h, s, _) = lf::hsl(c);
        let s = (s * 0.55).min(40.0).max(18.0);
        let at = |l: f64| lf::rgb(h, s, l);
        let (page, alt) = if lighter { (at(20.0), at(26.0)) } else { (at(26.0), at(20.0)) };
        let cream = |a: f32| Css([242, 237, 230], a);
        Spec { page, alt, surface: code(at(22.0)), card: code(at(31.0)), card_hover: code(at(38.0)), divider: code(at(35.0)),
            text: lf::rgb(h, s.min(20.0), 93.0), text2: cream(0.75), text3: cream(0.5), disabled: Css(W, 0.3),
            action: Css(W, 0.10), action_border: Css(W, 0.20), switch_off: Css(W, 0.20), rail_alt: true,
            controls: DARK_CONTROLS, tertiary: Some(cream(0.5)), light: None }
    }

    /// Tinted, from the accent `c` (`ThemeUtils.getTintedColors`): the accent's hue at 45 % of its
    /// saturation (kept within 20..45), the page at lightness 7, the alternate shade 11, the
    /// surface 15, a card 19, its hover 26 and the divider 22; the inks are `tinted.css`' white,
    /// .7, .5 and .3. Lighter Background swaps the page with the alternate shade.
    pub(super) fn tinted(c: [u8; 3], lighter: bool) -> Spec {
        let (h, s, _) = lf::hsl(c);
        let s = (s * 0.45).min(45.0).max(20.0);
        let at = |l: f64| lf::rgb(h, s, l);
        let (page, alt) = if lighter { (at(11.0), at(7.0)) } else { (at(7.0), at(11.0)) };
        Spec { page, alt, surface: code(at(15.0)), card: code(at(19.0)), card_hover: code(at(26.0)), divider: code(at(22.0)),
            text: W, text2: Css(W, 0.7), text3: Css(W, 0.5), disabled: Css(W, 0.3), action: Css(W, 0.10),
            action_border: Css(W, 0.20), switch_off: Css(W, 0.20), rail_alt: true, controls: DARK_CONTROLS, tertiary: None,
            light: None }
    }

    pub(super) fn ground(self) -> Ground {
        let page = self.page;
        let [control, control_hover, input, input_border] = self.controls.map(film);
        Ground {
            page: opaque(page),
            page_alt: opaque(self.alt),
            surface: over(self.surface, page),
            card: over(self.card, page),
            card_hover: over(self.card_hover, page),
            panel: over(self.surface, self.alt),
            text: opaque(self.text),
            text2: over(self.text2, page),
            text3: over(self.text3, page),
            disabled: over(self.disabled, page),
            divider: film(self.divider),
            control,
            control_hover,
            input,
            input_border,
            action: film(self.action),
            action_border: film(self.action_border),
            switch_off: film(self.switch_off),
            rail: if self.rail_alt { opaque(self.alt) } else { with_a(opaque(self.alt), 0.0) },
            ink: self.light.map_or(WHITE, |l| opaque(l.ink)),
            flipped: self.light.is_some(),
            tertiary: self.tertiary.map_or(COOL_400, |t| over(t, page)),
            dim: self.light.map_or(BLACK, |l| opaque(l.dim)),
            focus_border: self.light.map(|l| opaque(l.focus)),
            wash: self.light.map(|l| l.wash.map(film)),
            logo_shadow: self.light.and_then(|l| l.logo_shadow).map(film),
        }
    }
}

const fn opaque(c: [u8; 3]) -> [f32; 4] {
    rgb8(c[0], c[1], c[2])
}

/// A translucent colour as Litefin states it.
fn film(c: Css) -> [f32; 4] {
    with_a(opaque(c.0), c.1)
}

/// `c` composited over the opaque `ground` and rounded to a code, as the browser paints it.
pub(super) fn over(c: Css, ground: [u8; 3]) -> [f32; 4] {
    let mix = |i: usize| (f32::from(c.0[i]) * c.1 + f32::from(ground[i]) * (1.0 - c.1) + 0.5).floor() as u8;
    rgb8(mix(0), mix(1), mix(2))
}
