//! display-look slice: **Settings > Display's Button Style, Hide Unfocused Borders, Focus Border
//! Style, Loading Indicator Style, Icon Style, Icon Variant Preference and Text scale**
//! (`docs/litefin-settings.md` 1) as one [`Look`] the app publishes once a frame
//! ([`publish_look`], beside the palette) into a thread-local the draw thread reads without a lock
//! or an allocation. At [`Look::DEFAULT`] every role here is what the screens drew before the
//! settings, bit for bit.
//!
//! **Primary buttons** are the controls Litefin fills from its `--jf-btn-primary-*` variables
//! (`styles/base.css` "Primary Button Color Theme Customizations"): here the focused Action face
//! (the detail and person action rows, Show more, a Seerr title's actions), a switch that is on,
//! a focused track-menu option, the Library toolbar's and alphabet bar's focused controls, a
//! focused metadata chip and the Player OSD seek bar's Theme accent and Theme inverted inks
//! (`osd::seek_ink_accent`). [`primary_button`] is their fill and label at rest and focused, by Litefin's
//! table, over the viewer's accent (`theme::Palette`) in every Theme Mode. The shared Button's
//! `ControlStyle::Accent` (a decision alert's answers, a read-out's Retry, Litefin's
//! `.modal-action-btn` and `.empty-state-btn`) rests on the Theme Mode's plate in every Button
//! Style and takes [`primary_button`]'s focused pair under focus, except under Theme accent, where
//! it keeps the keyed face every build drew.
//!
//! **Focus Border Style** sets `--jf-btn-primary-focus-border` only, as Litefin's does: the
//! focused option, switch, toolbar control, alphabet letter, chip and shared Button (its edge) draw it
//! ([`ButtonFace::focus_border`], `None` while Hidden, Litefin's default and what JellyRust drew).
//! Text inputs, episode cards and the generic button border keep `--jf-button-border-focus`
//! ([`super::focus_border`]) in every style, as Litefin's `components.css` and `details.css` do.
//!
//! **Hide Unfocused Borders** makes the idle border of Litefin's listed controls transparent
//! (`html[data-hide-unfocused-borders="true"]`): a switch's ring, a metadata chip's border, the
//! Library toolbar's control ring, the detail page's Play ring (`Button::primary`) and the shared
//! Button's Accent edge here. Their plates stay, as Litefin keeps them.
use super::{palette, BLACK, NEUTRAL_50, NEUTRAL_700, WHITE};
use std::cell::Cell;

/// Button Style, in Litefin's picker order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonStyle {
    /// Theme Accent: the accent under its ink, what JellyRust drew.
    #[default]
    ThemeDefault,
    ThemeInverted,
    /// White & Black.
    MonochromeBw,
    /// Black & White.
    MonochromeWb,
    WhiteAccent,
    BlackAccent,
    AccentWhite,
    AccentBlack,
}
impl ButtonStyle {
    pub const ALL: [ButtonStyle; 8] = [ButtonStyle::ThemeDefault, ButtonStyle::ThemeInverted, ButtonStyle::MonochromeBw,
        ButtonStyle::MonochromeWb, ButtonStyle::WhiteAccent, ButtonStyle::BlackAccent, ButtonStyle::AccentWhite,
        ButtonStyle::AccentBlack];
}

/// Focus Border Style, in Litefin's picker order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusBorder {
    #[default]
    Hidden,
    /// The button style's own focus border.
    FollowTheme,
    /// The button style's opposite colour.
    Inverted,
    White,
    Black,
}
impl FocusBorder {
    pub const ALL: [FocusBorder; 5] = [FocusBorder::Hidden, FocusBorder::FollowTheme, FocusBorder::Inverted, FocusBorder::White,
        FocusBorder::Black];
}

/// Loading Indicator Style: JellyRust's ring of fading dots, then Litefin's twelve in its order
/// (`LayoutManager.setLoaderStyle`), each drawn by `ui::loader`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Loader {
    #[default]
    FadingDots,
    Dots,
    Ring,
    DualRing,
    Orbit,
    Satellite,
    TripleRing,
    DottedRing,
    EclipseSweep,
    SonarRing,
    PushPulse,
    HorizontalDots,
    PulsingGrid,
}
impl Loader {
    pub const ALL: [Loader; 13] = [Loader::FadingDots, Loader::Dots, Loader::Ring, Loader::DualRing, Loader::Orbit,
        Loader::Satellite, Loader::TripleRing, Loader::DottedRing, Loader::EclipseSweep, Loader::SonarRing, Loader::PushPulse,
        Loader::HorizontalDots, Loader::PulsingGrid];
}

/// Icon Style: JellyRust's own marks, or Material Symbols where `ui::icons` has one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconStyle {
    #[default]
    Default,
    Material3,
}
impl IconStyle {
    pub const ALL: [IconStyle; 2] = [IconStyle::Default, IconStyle::Material3];
}

/// Icon Variant Preference: which face of an outline/filled pair `ui::icons::face` hands out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum IconVariant {
    /// The outline at rest, the filled face when current or focused.
    #[default]
    Dynamic,
    Outlined,
    Filled,
}
impl IconVariant {
    pub const ALL: [IconVariant; 3] = [IconVariant::Dynamic, IconVariant::Outlined, IconVariant::Filled];
}

/// Every display-look choice, as the draw thread wears it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look {
    pub buttons: ButtonStyle,
    pub hide_unfocused_borders: bool,
    pub focus_border: FocusBorder,
    pub loader: Loader,
    pub icon_style: IconStyle,
    pub icon_variant: IconVariant,
    /// Text scale in percent (`nj_gfx::text::set_scale_pct`).
    pub text_scale: u8,
}
impl Look {
    /// What every build before the settings drew.
    pub const DEFAULT: Look = Look {
        buttons: ButtonStyle::ThemeDefault,
        hide_unfocused_borders: false,
        focus_border: FocusBorder::Hidden,
        loader: Loader::FadingDots,
        icon_style: IconStyle::Default,
        icon_variant: IconVariant::Dynamic,
        text_scale: 100,
    };
}
impl Default for Look {
    fn default() -> Self {
        Self::DEFAULT
    }
}

thread_local! {
    static LOOK: Cell<Look> = const { Cell::new(Look::DEFAULT) };
}

/// The look this thread's draws wear: the last [`publish_look`], else [`Look::DEFAULT`].
#[inline]
pub fn look() -> Look {
    LOOK.with(Cell::get)
}

/// Wear `l` for every draw on this thread after it, its text scale handed to the text stack;
/// `true` when that changed what they draw.
pub fn publish_look(l: Look) -> bool {
    nj_gfx::text::set_scale_pct(l.text_scale);
    LOOK.with(|c| c.replace(l)) != l
}

/// One primary button's colours under a Button Style and Focus Border Style: Litefin's
/// `--jf-btn-primary-bg` / `-color` at rest, `-focus-bg` / `-focus-color` focused, and
/// `-focus-border` (`None`: transparent).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonFace {
    pub fill: [f32; 4],
    pub ink: [f32; 4],
    pub focus_fill: [f32; 4],
    pub focus_ink: [f32; 4],
    pub focus_border: Option<[f32; 4]>,
}

/// The primary buttons' colours as the viewer's Display settings and Theme color decide them.
#[inline]
pub fn primary_button() -> ButtonFace {
    let l = look();
    button_face(l.buttons, l.focus_border)
}

/// [`ButtonFace`] for `style` under `border`, over the worn palette. Litefin's `--jf-primary-btn-color`
/// is drawn as `theme::brand_ink` / the selected plate's pair, the legible forms of Litefin's pick
/// (`Palette::of`), so Theme Accent is [`super::brand_fill`] under [`super::brand_ink`] exactly.
pub fn button_face(style: ButtonStyle, border: FocusBorder) -> ButtonFace {
    let p = palette();
    // (rest fill, label, focused fill, Follow Theme's border, Inverted's border)
    let (fill, ink, focus_fill, follow, inverted) = match style {
        ButtonStyle::ThemeDefault => (p.accent, p.ink, p.accent, p.ink, p.accent),
        ButtonStyle::ThemeInverted => (p.content, p.content_ink, p.content, p.accent, p.content),
        ButtonStyle::MonochromeBw => (WHITE, BLACK, NEUTRAL_50, BLACK, WHITE),
        ButtonStyle::MonochromeWb => (BLACK, WHITE, NEUTRAL_700, WHITE, BLACK),
        ButtonStyle::WhiteAccent => (WHITE, p.accent, NEUTRAL_50, p.accent, WHITE),
        ButtonStyle::BlackAccent => (BLACK, p.accent, NEUTRAL_700, p.accent, BLACK),
        ButtonStyle::AccentWhite => (p.accent, WHITE, p.accent, WHITE, p.accent),
        ButtonStyle::AccentBlack => (p.accent, BLACK, p.accent, BLACK, p.accent),
    };
    let focus_border = match border {
        FocusBorder::Hidden => None,
        FocusBorder::FollowTheme => Some(follow),
        FocusBorder::Inverted => Some(inverted),
        FocusBorder::White => Some(WHITE),
        FocusBorder::Black => Some(BLACK),
    };
    ButtonFace { fill, ink, focus_fill, focus_ink: ink, focus_border }
}

/// A primary button's focus border width on an option, a switch, a toolbar control and a chip
/// (Litefin's `border: 2px solid var(--jf-btn-primary-focus-border)`).
pub const PRIMARY_FOCUS_BORDER_W: f32 = 2.0;

/// The idle border of a control Hide Unfocused Borders lists, `c` or none while it is on.
#[inline]
pub fn rest_border(c: [f32; 4]) -> Option<[f32; 4]> {
    (!look().hide_unfocused_borders).then_some(c)
}

/// `px`, a length set for text of rung `sz` (a leading, the gap under a line, a label column),
/// grown with the worn Text scale as the rung is: `px` itself at 100.
#[inline]
pub fn grown(px: f32, sz: std::os::raw::c_int) -> f32 {
    match nj_gfx::text::scale_pct() {
        100 => px,
        _ => px * nj_gfx::text::scaled(sz) as f32 / sz as f32,
    }
}

/// While held, this thread's draws wear `l` (its text scale too); dropping it puts back what was
/// worn before.
#[cfg(test)]
pub(crate) struct WornLook(Look);
#[cfg(test)]
pub(crate) fn wear_look_for_test(l: Look) -> WornLook {
    let before = look();
    publish_look(l);
    WornLook(before)
}
#[cfg(test)]
impl Drop for WornLook {
    fn drop(&mut self) {
        publish_look(self.0);
    }
}
