//! subtitle-features slice: the option types of Litefin's Secondary Text Size, Secondary Subtitle
//! Position and Shadow Opacity rows (`docs/litefin-settings.md` 8). Each default is Litefin's.
use serde::{Deserialize, Deserializer, Serialize};

/// Secondary Text Size: Litefin's seven sizes for the second subtitle track.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SecondarySubtitleSize {
    Smaller,
    Small,
    #[default]
    Medium,
    MediumLarge,
    Large,
    Larger,
    ExtraLarge,
}

impl SecondarySubtitleSize {
    pub(crate) const LADDER: [Self; 7] =
        [Self::Smaller, Self::Small, Self::Medium, Self::MediumLarge, Self::Large, Self::Larger, Self::ExtraLarge];

    /// The size against the caption's Medium, in percent: Litefin's 3, 4, 5, 5.5, 6, 7 and 8 vh
    /// over its medium 5 vh, so a Medium secondary is as large as a Medium caption, as in Litefin.
    pub(crate) fn percent(self) -> u8 {
        match self {
            Self::Smaller => 60,
            Self::Small => 80,
            Self::Medium => 100,
            Self::MediumLarge => 110,
            Self::Large => 120,
            Self::Larger => 140,
            Self::ExtraLarge => 160,
        }
    }
}

ladder!(
    /// Secondary Subtitle Position: the secondary line's foot this percent of the screen above its
    /// bottom edge, Litefin's 0 to 100 slider at a step of 5; Litefin's 80 by default.
    SecondarySubtitlePosition(u8), 80, [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100]);

impl SecondarySubtitlePosition {
    /// Litefin's hemisphere rule: below half the screen the secondary dodges the transport with the
    /// captions (`isSecondarySubtitleInBottomHalf`).
    pub(crate) fn bottom_half(self) -> bool {
        self.0 < 50
    }
}

ladder!(
    /// Shadow Opacity, percent: the alpha of the blurred and two-tone shadow styles. Litefin's 20.
    SubtitleShadowOpacity(u8), 20, [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100]);
