//! display-look slice: the option types of Settings > Display's Button Style, Focus Border Style,
//! Loading Indicator Style, Icon Style, Icon Variant Preference and Text scale
//! (`docs/litefin-settings.md` 1). Hide Unfocused Borders is a switch on `UiPrefs` itself. Each
//! default is what JellyRust drew before its row existed; the stored spellings are Litefin's.
use serde::{Deserialize, Deserializer, Serialize};

/// Button Style (`litefin:buttonStyle`): the primary buttons' fill and label.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ButtonStyle {
    #[default]
    ThemeDefault,
    ThemeInverted,
    MonochromeBw,
    MonochromeWb,
    WhiteAccent,
    BlackAccent,
    AccentWhite,
    AccentBlack,
}

impl ButtonStyle {
    pub(crate) const LADDER: [Self; 8] = [Self::ThemeDefault, Self::ThemeInverted, Self::MonochromeBw, Self::MonochromeWb,
        Self::WhiteAccent, Self::BlackAccent, Self::AccentWhite, Self::AccentBlack];
}

/// Focus Border Style (`litefin:focusBorderStyle`): the line around a focused primary button.
/// Hidden is Litefin's default and what JellyRust drew.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum FocusBorderStyle {
    #[default]
    Hidden,
    FollowTheme,
    Inverted,
    White,
    Black,
}

impl FocusBorderStyle {
    pub(crate) const LADDER: [Self; 5] = [Self::Hidden, Self::FollowTheme, Self::Inverted, Self::White, Self::Black];
}

/// Loading Indicator Style (`litefin:loaderStyle`). `FadingDots` is JellyRust's own ring of fading
/// dots, which every build before the row drew; the other twelve are Litefin's, in its order.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum LoaderStyle {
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

impl LoaderStyle {
    pub(crate) const LADDER: [Self; 13] = [Self::FadingDots, Self::Dots, Self::Ring, Self::DualRing, Self::Orbit,
        Self::Satellite, Self::TripleRing, Self::DottedRing, Self::EclipseSweep, Self::SonarRing, Self::PushPulse,
        Self::HorizontalDots, Self::PulsingGrid];
}

/// Icon Style (`pref:iconStyle`): JellyRust's own set, or Material Symbols where one fits.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum IconStyle {
    #[default]
    #[serde(rename = "default")]
    Default,
    #[serde(rename = "material3")]
    Material3,
}

impl IconStyle {
    pub(crate) const LADDER: [Self; 2] = [Self::Default, Self::Material3];
}

/// Icon Variant Preference (`pref:iconVariant`): which face of an outline/filled pair is drawn.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum IconVariant {
    /// Outline at rest, filled when current or focused.
    #[default]
    Dynamic,
    Outlined,
    Filled,
}

impl IconVariant {
    pub(crate) const LADDER: [Self; 3] = [Self::Dynamic, Self::Outlined, Self::Filled];
}

ladder!(
    /// Text scale (`litefin:textScale`), in percent: Litefin's 0.8 to 1.4 in steps of 0.05.
    TextScale(u8), 100, [80, 85, 90, 95, 100, 105, 110, 115, 120, 125, 130, 135, 140]);

#[cfg(test)]
mod tests {
    use super::super::UiPrefs;
    use super::*;

    /// Every row of the slice reads today's look from an empty record, writes only its own field,
    /// stores Litefin's spelling, and reads an unknown value as the default.
    #[test]
    fn the_display_look_defaults_are_todays_and_each_field_round_trips() {
        let p = UiPrefs::default();
        assert_eq!((p.button_style, p.focus_border_style, p.loader_style), (ButtonStyle::ThemeDefault,
            FocusBorderStyle::Hidden, LoaderStyle::FadingDots));
        assert_eq!((p.icon_style, p.icon_variant, p.text_scale.0, p.hide_unfocused_borders),
            (IconStyle::Default, IconVariant::Dynamic, 100, false));
        let json = r#"{"button_style":"monochrome-bw","hide_unfocused_borders":true,"focus_border_style":"follow-theme",
            "loader_style":"pulsing-grid","icon_style":"material3","icon_variant":"filled","text_scale":140}"#;
        let q: UiPrefs = serde_json::from_str(json).unwrap();
        assert_eq!((q.button_style, q.focus_border_style, q.loader_style), (ButtonStyle::MonochromeBw,
            FocusBorderStyle::FollowTheme, LoaderStyle::PulsingGrid));
        assert_eq!((q.icon_style, q.icon_variant, q.text_scale.0, q.hide_unfocused_borders),
            (IconStyle::Material3, IconVariant::Filled, 140, true));
        let back: UiPrefs = serde_json::from_str(&serde_json::to_string(&q).unwrap()).unwrap();
        assert_eq!(back, q);
        assert_eq!(serde_json::to_string(&UiPrefs::default()).unwrap(), "{}", "nothing is written at the defaults");
        let soft: UiPrefs = serde_json::from_str(r#"{"loader_style":"hourglass","text_scale":150,"icon_style":"emoji"}"#).unwrap();
        assert_eq!((soft.loader_style, soft.text_scale.0, soft.icon_style), (LoaderStyle::FadingDots, 100, IconStyle::Default));
        assert_eq!(TextScale::LADDER.len(), 13, "0.8 to 1.4 in 0.05 steps");
    }
}
