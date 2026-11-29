//! profiles-library slice: the option types of Litefin's Login Page Layout and Alphabet Selector
//! Position (`docs/litefin-settings.md` 2). The stored names are Litefin's own values; each default
//! is the sign-in page and the alphabet bar every build before these rows drew (Login Page Layout's
//! Modern is also the household's value).
use serde::{Deserialize, Serialize};

/// Login Page Layout: the sign-in page's design.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum LoginLayout {
    /// One centred column under the app's name.
    Classic,
    /// The brand pane on the left and the form beside it.
    #[default]
    Modern,
}

impl LoginLayout {
    pub(crate) const LADDER: [Self; 2] = [Self::Classic, Self::Modern];
}

/// Alphabet Selector Position: the Library's A to Z letters above the grid, or down the right.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum AlphaPosition {
    #[default]
    Top,
    Right,
}

impl AlphaPosition {
    pub(crate) const LADDER: [Self; 2] = [Self::Top, Self::Right];
}
