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
//! track) keeps Litefin's alpha. The light modes (Light Tinted, Frost, Paper, Light Classic) flip
//! every ink and are a later slice; the atmosphere layers some modes paint under the page (Ember's
//! firelight, Ambient's glow) are not drawn.
use super::{lf, rgb8, with_a, COOL_870, GREY_08, GREY_0A, GREY_12, GREY_18, GREY_22, GREY_2A, GREY_44, GREY_66, GREY_CC, WHITE};
use nj_gfx::gfx::tokens::NEUTRAL_500;

/// Theme Mode, in Litefin's picker order (its light modes excepted).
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
    /// Dark Classic.
    ClassicDark,
}

impl Mode {
    /// Every mode the picker offers, in its order.
    pub const DARK: [Mode; 9] = [
        Mode::Black, Mode::Ambient, Mode::Ember, Mode::Sunset, Mode::Nocturne, Mode::Abyss, Mode::Cyberpunk, Mode::Tinted,
        Mode::ClassicDark,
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
            Mode::Black | Mode::Ambient | Mode::Tinted | Mode::ClassicDark => None,
        }
    }

    /// Lighter Background swaps the page with its alternate shade in these modes only (Litefin's
    /// other two, Light Tinted and Light Classic, are light modes).
    pub const fn offers_lighter(self) -> bool {
        matches!(self, Mode::Tinted | Mode::ClassicDark)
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
    };

    /// Mode `mode`'s ground; the tinted modes derive it from `accent` (the accent the palette
    /// wears), and `lighter` swaps the page with its alternate shade where the mode offers it.
    pub fn of(mode: Mode, accent: [u8; 3], lighter: bool) -> Ground {
        match mode {
            Mode::Black => Ground::BLACK,
            Mode::Tinted => Spec::tinted(accent, lighter).ground(),
            _ => Spec::fixed(mode, lighter).ground(),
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
}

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
            Mode::Black | Mode::Tinted => unreachable!("{mode:?} has no written-out spec"),
        };
        Spec { page, alt, surface, card, card_hover, divider, text, text2, text3, disabled, action, action_border, switch_off,
            rail_alt: mode == Mode::ClassicDark }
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
            action_border: Css(W, 0.20), switch_off: Css(W, 0.20), rail_alt: true }
    }

    pub(super) fn ground(self) -> Ground {
        let page = self.page;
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
            // `_applyDynamicTheme`'s values for every dark mode but Black
            control: with_a(WHITE, 0.10),
            control_hover: with_a(WHITE, 0.20),
            input: with_a(WHITE, 0.08),
            input_border: with_a(WHITE, 0.15),
            action: film(self.action),
            action_border: film(self.action_border),
            switch_off: film(self.switch_off),
            rail: if self.rail_alt { opaque(self.alt) } else { with_a(opaque(self.alt), 0.0) },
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
