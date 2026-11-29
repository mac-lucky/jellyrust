//! osd-look slice: the option types of Litefin's Player OSD look rows and of the subtitle look
//! rows (`docs/litefin-settings.md` 6 and 8). Every default is what JellyRust drew before its row
//! existed, which is not always Litefin's: the catalogue row says why where they differ.
use serde::{Deserialize, Deserializer, Serialize};

/// OSD Layout: where the transport group sits in the controls row. Litefin's stealth layout
/// (hidden until Down is held) is a feature of its own, not an option here.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OsdLayout {
    #[default]
    Left,
    /// The transport group centred on the screen, "Ends at" at the row's left edge.
    Centered,
}

impl OsdLayout {
    pub(crate) const LADDER: [Self; 2] = [Self::Left, Self::Centered];
}

// The opacities below are [`Percent`]s with a default of their own (a field's default is its
// type's): `Percent::LADDER`'s options, which a test pins, and its reading.
ladder!(
    /// OSD Background Gradient Opacity, percent: the header's and the bottom area's black ramp.
    OsdGradientOpacity(u8), 75, [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100]);
ladder!(
    /// OSD Track Menu Opacity, percent: the dim under the Audio and Subtitles menus.
    OsdTrackMenuOpacity(u8), 85, [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100]);

impl OsdGradientOpacity {
    pub(crate) fn fraction(self) -> f32 {
        super::Percent(self.0).fraction()
    }
}

impl OsdTrackMenuOpacity {
    pub(crate) fn fraction(self) -> f32 {
        super::Percent(self.0).fraction()
    }
}

/// OSD Button Style: the controls' fill, ink and focus border (Litefin's `data-osd-button-style`).
/// Follow global is Settings > Display's Button style (display-look slice), theme default under a
/// hidden focus border by default, which every build before the row drew.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OsdButtonStyle {
    #[default]
    FollowGlobal,
    ThemeDefault,
    ThemeInverted,
    MonochromeBw,
    MonochromeWb,
    WhiteAccent,
    BlackAccent,
    AccentWhite,
    AccentBlack,
}

impl OsdButtonStyle {
    pub(crate) const LADDER: [Self; 9] = [Self::FollowGlobal, Self::ThemeDefault, Self::ThemeInverted, Self::MonochromeBw,
        Self::MonochromeWb, Self::WhiteAccent, Self::BlackAccent, Self::AccentWhite, Self::AccentBlack];
}

/// OSD Focus Border Style: the 2 px line around a focused control. Follow global is the global
/// focus border, hidden in the household's Litefin.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OsdFocusBorder {
    #[default]
    FollowGlobal,
    Hidden,
    /// The button style's own focus border.
    FollowTheme,
    /// The button style's opposite ink.
    Inverted,
    White,
    Black,
}

impl OsdFocusBorder {
    pub(crate) const LADDER: [Self; 6] = [Self::FollowGlobal, Self::Hidden, Self::FollowTheme, Self::Inverted, Self::White, Self::Black];
}

/// OSD Button Shape. Litefin's organic leaf and hexagon need corner radii per corner and a polygon
/// fill the renderer does not have, so they are not offered.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OsdButtonShape {
    #[default]
    Circle,
    RoundedSquare,
    Squircle,
    /// No fill on focus: the focus border and the focused ink alone.
    Outline,
    /// No fill and no border on focus: the focused ink alone.
    IconOnly,
}

impl OsdButtonShape {
    pub(crate) const LADDER: [Self; 5] = [Self::Circle, Self::RoundedSquare, Self::Squircle, Self::Outline, Self::IconOnly];
}

/// OSD Unfocused Button Style: what a control at rest stands on.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OsdUnfocusedStyle {
    #[default]
    IconOnly,
    /// A 2 px white .20 ring.
    Outline,
    /// A white .10 fill.
    SemiTransparent,
}

impl OsdUnfocusedStyle {
    pub(crate) const LADDER: [Self; 3] = [Self::IconOnly, Self::Outline, Self::SemiTransparent];
}

/// One of the seek bar's inks (Litefin's `data-osd-thumb-color` / `data-osd-progress-color`).
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OsdSeekInk {
    White,
    Black,
    /// Settings > Display's primary button fill: the accent under the household's Theme Accent.
    ThemeAccent,
    /// That button's focused fill: the accent too under Theme Accent.
    ThemeInverted,
}

/// OSD Seek Bar Thumb Color, white by default.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub(crate) struct OsdThumbColor(pub(crate) OsdSeekInk);

impl Default for OsdThumbColor {
    fn default() -> Self {
        Self(OsdSeekInk::White)
    }
}

impl OsdThumbColor {
    pub(crate) const LADDER: [Self; 4] =
        [Self(OsdSeekInk::White), Self(OsdSeekInk::Black), Self(OsdSeekInk::ThemeAccent), Self(OsdSeekInk::ThemeInverted)];
}

/// OSD Seek Bar Progress Color, the accent by default.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub(crate) struct OsdProgressColor(pub(crate) OsdSeekInk);

impl Default for OsdProgressColor {
    fn default() -> Self {
        Self(OsdSeekInk::ThemeAccent)
    }
}

impl OsdProgressColor {
    pub(crate) const LADDER: [Self; 4] =
        [Self(OsdSeekInk::ThemeAccent), Self(OsdSeekInk::White), Self(OsdSeekInk::Black), Self(OsdSeekInk::ThemeInverted)];
}

/// Up Next Style. Litefin's compact and button styles are other cards, not offered here.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum UpNextStyle {
    #[default]
    Normal,
    /// The card without the still.
    NoImage,
}

impl UpNextStyle {
    pub(crate) const LADDER: [Self; 2] = [Self::Normal, Self::NoImage];
}

ladder!(
    /// Up Next Scale, percent of the card's 20 px base. Litefin's 0.5 and 0.75 would set its type
    /// under the 16 px rung the type scale stops at, so they are not offered.
    UpNextScale(u8), 100, [100, 125, 150]);

impl UpNextScale {
    pub(crate) fn factor(self) -> f32 {
        f32::from(self.0) / 100.0
    }
}

/// Font Weight of a text track's synthesized style. JellyRust has always drawn captions bold
/// (Litefin's default is normal).
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SubtitleWeight {
    Normal,
    #[default]
    Bold,
}

impl SubtitleWeight {
    pub(crate) const LADDER: [Self; 2] = [Self::Normal, Self::Bold];
}

/// Shadow Style: the caption's edge. JellyRust has always drawn a border (Litefin's default is a
/// uniform shadow). The subtitle-features slice adds Litefin's blurred and two-tone shadows, stored
/// under Litefin's own values.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SubtitleEdge {
    None,
    Uniform,
    #[default]
    Border,
    #[serde(rename = "uniform_border")]
    UniformBorder,
    #[serde(rename = "dropshadow")]
    DropShadow,
    Raised,
    Depressed,
}

impl SubtitleEdge {
    /// Litefin's dropdown order.
    pub(crate) const LADDER: [Self; 7] =
        [Self::None, Self::Uniform, Self::Border, Self::UniformBorder, Self::DropShadow, Self::Raised, Self::Depressed];
}

ladder!(
    /// Border Width in script pixels of the 1080-line screen, Litefin's 1 to 20. 2 is the outline
    /// every build before the row drew.
    SubtitleBorderWidth(u8), 2, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20]);
ladder!(
    /// Border Opacity, percent. 85 is the outline every build before the row drew.
    SubtitleBorderOpacity(u8), 85, [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100]);

/// Shadow Color: Litefin's seven subtitle colours and its four more. It tints the border too.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SubtitleShadowColor {
    White,
    LightGrey,
    DarkGrey,
    #[default]
    Black,
    Yellow,
    Cyan,
    Blue,
    Red,
    Green,
    Magenta,
    Grey,
}

impl SubtitleShadowColor {
    pub(crate) const LADDER: [Self; 11] = [Self::White, Self::LightGrey, Self::DarkGrey, Self::Black, Self::Yellow, Self::Cyan,
        Self::Blue, Self::Red, Self::Green, Self::Magenta, Self::Grey];

    /// The colour as `0xRRGGBB` (Litefin's hex values).
    pub(crate) fn rgb(self) -> u32 {
        match self {
            Self::White => 0xFF_FF_FF,
            Self::LightGrey => 0xD3_D3_D3,
            Self::DarkGrey => 0xA9_A9_A9,
            Self::Black => 0x00_00_00,
            Self::Yellow => 0xFF_FF_00,
            Self::Cyan => 0x00_FF_FF,
            Self::Blue => 0x00_00_FF,
            Self::Red => 0xFF_00_00,
            Self::Green => 0x00_FF_00,
            Self::Magenta => 0xFF_00_FF,
            Self::Grey => 0x80_80_80,
        }
    }
}
