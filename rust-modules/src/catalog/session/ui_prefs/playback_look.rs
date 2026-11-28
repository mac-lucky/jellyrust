//! playback-look slice: the option types of Litefin's Playback rows JellyRust used to fix (the
//! codec force states) and of the Subtitles page's Subtitle Delivery and PGS Subtitle Engine
//! (`docs/litefin-settings.md` 7 and 8). Every default is what JellyRust did before the row.
use serde::{Deserialize, Serialize};

/// A codec force state: Auto is the television's own probe, which every build before the row
/// used; Enable claims the codec when the probe found none, Disable withdraws it when it did.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ForceState {
    #[default]
    Auto,
    Enable,
    Disable,
}

impl ForceState {
    pub(crate) const LADDER: [Self; 3] = [Self::Auto, Self::Enable, Self::Disable];

    /// `probed` under this state.
    pub(crate) fn over(self, probed: bool) -> bool {
        match self {
            Self::Auto => probed,
            Self::Enable => true,
            Self::Disable => false,
        }
    }
}

/// TrueHD's force state, Auto or Disable: JellyRust converts TrueHD to AC-3 on the television, and
/// the Load names no TrueHD codec, so Litefin's Enable (the bitstream to the TV) is not offered.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub(crate) struct TrueHdForce(pub(crate) ForceState);

impl TrueHdForce {
    pub(crate) const LADDER: [Self; 2] = [Self(ForceState::Auto), Self(ForceState::Disable)];
}

/// Subtitle Delivery (Litefin's `subtitleBurnIn`): which subtitle formats the server burns into
/// the picture rather than handing the client to draw.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SubtitleBurnIn {
    /// The client draws every format it can; the server burns only what it cannot.
    #[default]
    Client,
    /// ASS/SSA and the picture formats (PGS, VobSub, DVB) burned, plain text drawn.
    #[serde(rename = "allcomplex")]
    Complex,
    All,
}

impl SubtitleBurnIn {
    pub(crate) const LADDER: [Self; 3] = [Self::Client, Self::Complex, Self::All];

    /// Is `format` (a DeviceProfile subtitle format) burned under this delivery?
    pub(crate) fn burns(self, format: &str) -> bool {
        match self {
            Self::Client => false,
            Self::Complex => matches!(format, "ass" | "ssa") || is_picture_format(format),
            Self::All => true,
        }
    }
}

/// PGS Subtitle Engine (Litefin's `pgsPlaybackMode`): the client draws picture subtitles, the
/// server burns them, or PGS tracks are left out of every pick and the track menu.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PgsMode {
    #[default]
    Client,
    /// The picture formats burned, as Litefin's `burn` (PGS, VobSub and DVB alike).
    Burn,
    Disable,
}

impl PgsMode {
    pub(crate) const LADDER: [Self; 3] = [Self::Client, Self::Burn, Self::Disable];

    pub(crate) fn burns(self, format: &str) -> bool {
        self == Self::Burn && is_picture_format(format)
    }

    /// Is a track of `codec` (any spelling: the app's `pgs`, Jellyfin's `pgssub`) left out?
    pub(crate) fn hides(self, codec: &str) -> bool {
        self == Self::Disable && matches!(codec.to_ascii_lowercase().as_str(), "pgs" | "pgssub" | "hdmv_pgs_subtitle")
    }
}

/// The DeviceProfile's picture subtitle formats (`catalog::capabilities::BITMAP_SUBTITLES`).
fn is_picture_format(format: &str) -> bool {
    crate::catalog::capabilities::BITMAP_SUBTITLES.contains(&format)
}

#[cfg(test)]
mod tests {
    use super::super::UiPrefs;
    use super::*;

    /// Every row's default is what JellyRust did before it, and none of them is written.
    #[test]
    fn the_playback_look_defaults_are_todays_behaviour() {
        let p = UiPrefs::default();
        assert!(!p.confirm_exit_player && !p.subtitle_offset_unpinned, "no exit question, the Timing capsule pinned");
        for state in [p.force_hevc, p.force_hdr, p.force_dolby_vision, p.force_av1, p.force_vp9, p.force_dts, p.force_eac3,
            p.force_truehd.0] {
            assert_eq!(state, ForceState::Auto, "the probe decides");
        }
        assert_eq!((p.subtitle_burn_in, p.pgs_mode), (SubtitleBurnIn::Client, PgsMode::Client), "the client draws");
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
    }

    /// The stored names are Litefin's values, each option its own, and a value no picker offers
    /// reads as that one row's default.
    #[test]
    fn every_option_has_its_own_stored_name_and_an_unknown_one_softens() {
        let names = |v: Vec<String>, want: &[&str]| assert_eq!(v, want.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>());
        names(ForceState::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect(), &["auto", "enable", "disable"]);
        names(TrueHdForce::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect(), &["auto", "disable"]);
        names(SubtitleBurnIn::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect(), &["client", "allcomplex", "all"]);
        names(PgsMode::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect(), &["client", "burn", "disable"]);
        let s: super::super::super::Session = serde_json::from_str(r#"{"ui_prefs":{"force_hevc":"on","force_dts":"enable",
            "subtitle_burn_in":"auto","pgs_mode":"disable","confirm_exit_player":"yes","subtitle_offset_unpinned":true}}"#).unwrap();
        let p = &s.ui_prefs;
        assert_eq!((p.force_hevc, p.force_dts), (ForceState::Auto, ForceState::Enable));
        assert_eq!((p.subtitle_burn_in, p.pgs_mode), (SubtitleBurnIn::Client, PgsMode::Disable));
        assert!(!p.confirm_exit_player && p.subtitle_offset_unpinned);
        let json = serde_json::to_string(p).unwrap();
        assert_eq!(serde_json::from_str::<UiPrefs>(&json).unwrap(), *p, "{json}");
    }

    #[test]
    fn delivery_and_the_pgs_engine_name_the_formats_they_burn_and_hide() {
        for f in ["srt", "subrip", "vtt", "mov_text"] {
            assert!(!SubtitleBurnIn::Complex.burns(f) && SubtitleBurnIn::All.burns(f), "{f}");
        }
        for f in ["ass", "ssa", "pgssub", "dvdsub", "dvbsub"] {
            assert!(SubtitleBurnIn::Complex.burns(f) && !SubtitleBurnIn::Client.burns(f), "{f}");
        }
        assert!(PgsMode::Burn.burns("pgssub") && PgsMode::Burn.burns("dvdsub") && !PgsMode::Burn.burns("ass"));
        assert!(!PgsMode::Client.burns("pgssub") && !PgsMode::Disable.burns("pgssub"));
        assert!(PgsMode::Disable.hides("pgs") && PgsMode::Disable.hides("PGSSUB") && PgsMode::Disable.hides("hdmv_pgs_subtitle"));
        assert!(!PgsMode::Disable.hides("dvdsub") && !PgsMode::Burn.hides("pgs") && !PgsMode::Client.hides("pgs"));
        assert_eq!(ForceState::LADDER.map(|s| (s.over(false), s.over(true))), [(false, true), (true, true), (false, false)]);
    }
}
