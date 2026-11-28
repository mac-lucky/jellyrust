//! controls-debug slice: the option types of Litefin's Controls and Debug rows
//! (`docs/litefin-settings.md` 10 and 16). The stored names are Litefin's own values; each default
//! is what every build before the row did.
use serde::{Deserialize, Serialize};

/// What a colour button does (Litefin's Red, Green, Yellow and Blue Button Action), the actions
/// of Litefin's list JellyRust has a counterpart for. Litefin's Toggle Screensaver, Sleep Timer,
/// Player: Open Queue Menu and Player: Toggle Stealth Mode have none (`docs/litefin-settings.md`
/// 10 says why); a stored one reads as None.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ColourAction {
    #[default]
    None,
    /// Back to Home, off the player.
    Home,
    /// The remote's Play/Pause key, wherever it is pressed.
    PlayPause,
    PlayerSubtitles,
    PlayerAudio,
    /// The player's More menu (Litefin's player settings menu).
    PlayerSettings,
    /// The Subtitle Timing capsule.
    PlayerSubtitleOffset,
    PlayerChapters,
    /// Stats for nerds (Litefin's Toggle Playback Info).
    PlayerPlaybackInfo,
    /// Bring the transport up.
    PlayerShowOsd,
    PlayerPreviousChapter,
    PlayerNextChapter,
    /// A Wake-on-LAN packet to the Server MAC Address (`jf::wol`).
    SendWol,
    /// The rail's Random pick, off the player.
    RandomItem,
}

impl ColourAction {
    /// Every option, in Litefin's order.
    pub(crate) const LADDER: [Self; 14] = [Self::None, Self::Home, Self::PlayPause, Self::PlayerSubtitles, Self::PlayerAudio,
        Self::PlayerSettings, Self::PlayerSubtitleOffset, Self::PlayerChapters, Self::PlayerPlaybackInfo, Self::PlayerShowOsd,
        Self::PlayerPreviousChapter, Self::PlayerNextChapter, Self::SendWol, Self::RandomItem];
}

/// Overlay Width and Overlay Height (Litefin's `debug_width`, `debug_height`).
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum OverlaySize {
    #[default]
    Small,
    Medium,
    Large,
    Full,
}

impl OverlaySize {
    pub(crate) const LADDER: [Self; 4] = [Self::Small, Self::Medium, Self::Large, Self::Full];
}

/// A corner of the screen, as the two panels below take it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Corner {
    pub(crate) left: bool,
    pub(crate) top: bool,
}

/// Overlay Position (`debug_position`), Litefin's order and default.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OverlayPosition {
    TopLeft,
    TopRight,
    BottomLeft,
    #[default]
    BottomRight,
}

impl OverlayPosition {
    pub(crate) const LADDER: [Self; 4] = [Self::TopLeft, Self::TopRight, Self::BottomLeft, Self::BottomRight];

    pub(crate) fn corner(self) -> Corner {
        Corner { left: matches!(self, Self::TopLeft | Self::BottomLeft), top: matches!(self, Self::TopLeft | Self::TopRight) }
    }
}

/// HUD Display Mode (`debug_perf_mode`) for Stats for nerds: the whole read-out, or its head alone.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum HudMode {
    #[default]
    Full,
    Compact,
}

impl HudMode {
    pub(crate) const LADDER: [Self; 2] = [Self::Full, Self::Compact];
}

/// HUD Screen Position (`debug_perf_position`), in Litefin's order. The default is the top left,
/// where Stats for nerds has always stood, not Litefin's top right.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum HudPosition {
    TopRight,
    #[default]
    TopLeft,
    BottomRight,
    BottomLeft,
}

impl HudPosition {
    pub(crate) const LADDER: [Self; 4] = [Self::TopRight, Self::TopLeft, Self::BottomRight, Self::BottomLeft];

    pub(crate) fn corner(self) -> Corner {
        Corner { left: matches!(self, Self::TopLeft | Self::BottomLeft), top: matches!(self, Self::TopLeft | Self::TopRight) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stored names are Litefin's, so a value Litefin wrote reads back as the same option.
    #[test]
    fn the_stored_names_are_litefins() {
        let name = |v: serde_json::Value| v.as_str().unwrap().to_string();
        assert_eq!(name(serde_json::to_value(ColourAction::PlayPause).unwrap()), "playPause");
        assert_eq!(name(serde_json::to_value(ColourAction::PlayerSubtitleOffset).unwrap()), "playerSubtitleOffset");
        assert_eq!(name(serde_json::to_value(ColourAction::SendWol).unwrap()), "sendWol");
        assert_eq!(name(serde_json::to_value(OverlayPosition::BottomRight).unwrap()), "bottom-right");
        assert_eq!(name(serde_json::to_value(HudPosition::TopLeft).unwrap()), "top-left");
        assert_eq!(name(serde_json::to_value(OverlaySize::Full).unwrap()), "full");
        assert_eq!(name(serde_json::to_value(HudMode::Compact).unwrap()), "compact");
        for p in OverlayPosition::LADDER {
            let back: OverlayPosition = serde_json::from_value(serde_json::to_value(p).unwrap()).unwrap();
            assert_eq!(back, p);
        }
        assert_eq!(HudPosition::default().corner(), Corner { left: true, top: true }, "where Stats for nerds always stood");
        assert_eq!(OverlayPosition::default().corner(), Corner { left: false, top: false });
    }
}
