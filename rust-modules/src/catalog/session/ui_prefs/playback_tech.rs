//! playback-tech slice: the option types and readers of Litefin's HDR overrides (OSD HDR Darker
//! White, HDR Text Color, HDR Text Opacity, PGS HDR Opacity), the two fMP4 HLS switches and MP2
//! Audio Force State (`docs/litefin-settings.md` 6, 7 and 8). Over an HDR picture the subtitles
//! draw what they drew before until an HDR row is picked: HDR Text Color is white, as every
//! build's text was, and the two HDR opacities follow their SDR rows. Every playback row defaults
//! to the stream every build before it asked for.
use serde::{Deserialize, Serialize};

/// HDR Text Color (`subtitleTextColorHdr`): Litefin's seven text colours, white by default.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum HdrTextColor {
    #[default]
    White,
    LightGrey,
    DarkGrey,
    Black,
    Yellow,
    Cyan,
    Blue,
}

impl HdrTextColor {
    pub(crate) const LADDER: [Self; 7] =
        [Self::White, Self::LightGrey, Self::DarkGrey, Self::Black, Self::Yellow, Self::Cyan, Self::Blue];

    /// The colour as `0xRRGGBB`, Litefin's hex values.
    pub(crate) fn rgb(self) -> u32 {
        match self {
            Self::White => 0xFF_FF_FF,
            Self::LightGrey => 0xD3_D3_D3,
            Self::DarkGrey => 0xA9_A9_A9,
            Self::Black => 0x00_00_00,
            Self::Yellow => 0xFF_FF_00,
            Self::Cyan => 0x00_FF_FF,
            Self::Blue => 0x00_00_FF,
        }
    }
}

impl super::UiPrefs {
    /// HDR Text Opacity, which follows Text opacity until it is picked.
    pub(crate) fn subtitle_text_opacity_hdr_or_sdr(&self) -> super::Percent {
        self.subtitle_text_opacity_hdr.unwrap_or(self.subtitle_text_opacity)
    }

    /// PGS HDR Opacity, which follows PGS opacity until it is picked.
    pub(crate) fn subtitle_pgs_opacity_hdr_or_sdr(&self) -> super::Percent {
        self.subtitle_pgs_opacity_hdr.unwrap_or(self.subtitle_pgs_opacity)
    }

    /// The text subtitles' opacity, percent: HDR Text Opacity while an HDR picture plays.
    pub(crate) fn subtitle_text_opacity_at(&self, hdr: bool) -> u8 {
        if hdr { self.subtitle_text_opacity_hdr_or_sdr().0 } else { self.subtitle_text_opacity.0 }
    }

    /// The image subtitles' alpha: PGS HDR Opacity while an HDR picture plays.
    pub(crate) fn subtitle_pgs_fraction_at(&self, hdr: bool) -> f32 {
        if hdr { self.subtitle_pgs_opacity_hdr_or_sdr().fraction() } else { self.subtitle_pgs_opacity.fraction() }
    }

    /// OSD HDR Darker White applies: the switch is on and an HDR picture plays.
    pub(crate) fn osd_darker_white_at(&self, hdr: bool) -> bool {
        hdr && !self.osd_hdr_darker_white_off
    }

    /// Does the adaptive ladder ask for fMP4 segments on a television of this webOS release major?
    /// Force always does; Prefer does where Litefin's webOS 6 gate passes (`WebOSProfile.js`: older
    /// sets stutter on fMP4 chunks). Off, MPEG-TS, every build's.
    pub(crate) fn hls_fmp4(&self, webos_major: u32) -> bool {
        self.force_fmp4_hls || (self.prefer_fmp4_hls && webos_major >= 6)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{ForceState, Percent, UiPrefs};
    use super::*;

    /// The playback rows default to today's stream and the HDR rows to what the subtitles drew
    /// over HDR before; neither writes anything; Litefin's stored names round-trip and an
    /// unreadable value is the default.
    #[test]
    fn the_defaults_write_nothing_and_keep_todays_stream() {
        let p = UiPrefs::default();
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
        assert_eq!((p.prefer_fmp4_hls, p.force_fmp4_hls, p.force_mp2), (false, false, ForceState::Auto));
        assert_eq!((p.subtitle_text_color_hdr, p.subtitle_text_opacity_hdr, p.subtitle_pgs_opacity_hdr), (HdrTextColor::White, None, None));
        assert!(!p.osd_hdr_darker_white_off, "Litefin's darker white is on");
        let names: Vec<String> = HdrTextColor::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect();
        assert_eq!(names, ["\"white\"", "\"light-grey\"", "\"dark-grey\"", "\"black\"", "\"yellow\"", "\"cyan\"", "\"blue\""]);
        let p: UiPrefs = serde_json::from_str(r#"{"subtitle_text_color_hdr":"cyan","force_mp2":"enable",
            "subtitle_pgs_opacity_hdr":55}"#).unwrap();
        assert_eq!((p.subtitle_text_color_hdr, p.force_mp2, p.subtitle_pgs_opacity_hdr), (HdrTextColor::Cyan, ForceState::Enable, Some(Percent(55))));
        let p: UiPrefs = serde_json::from_str(r#"{"subtitle_pgs_opacity_hdr":81}"#).unwrap();
        assert_eq!(p.subtitle_pgs_opacity_hdr, None, "an unoffered value follows the SDR row");
    }

    /// The HDR values apply only while an HDR picture plays; SDR reads the SDR rows.
    #[test]
    fn the_hdr_rows_apply_only_while_hdr_plays() {
        let p = UiPrefs { subtitle_text_opacity: Percent(90), subtitle_text_opacity_hdr: Some(Percent(40)),
            subtitle_pgs_opacity: Percent(100), subtitle_pgs_opacity_hdr: Some(Percent(50)), ..UiPrefs::default() };
        assert_eq!((p.subtitle_text_opacity_at(false), p.subtitle_text_opacity_at(true)), (90, 40));
        assert_eq!((p.subtitle_pgs_fraction_at(false), p.subtitle_pgs_fraction_at(true)), (1.0, 0.5));
        assert!(!p.osd_darker_white_at(false) && p.osd_darker_white_at(true));
        let off = UiPrefs { osd_hdr_darker_white_off: true, ..UiPrefs::default() };
        assert!(!off.osd_darker_white_at(true), "switched off, the whites stay");
    }

    /// Until an HDR opacity is picked, an HDR picture keeps the opacity the viewer picked for every
    /// picture before these rows: a stored Text opacity of 60 and PGS opacity of 50 stay 60 and 50.
    #[test]
    fn the_hdr_opacities_follow_the_sdr_rows_until_picked() {
        let stored: UiPrefs = serde_json::from_str(r#"{"subtitle_text_opacity":60,"subtitle_pgs_opacity":50}"#).unwrap();
        assert_eq!((stored.subtitle_text_opacity_at(true), stored.subtitle_pgs_fraction_at(true)), (60, 0.5));
        let picked = UiPrefs { subtitle_text_opacity_hdr: Some(Percent(100)), subtitle_pgs_opacity_hdr: Some(Percent(80)), ..stored };
        assert_eq!((picked.subtitle_text_opacity_at(true), picked.subtitle_pgs_fraction_at(true)), (100, 0.8));
        assert_eq!((picked.subtitle_text_opacity_at(false), picked.subtitle_pgs_fraction_at(false)), (60, 0.5));
    }

    /// Prefer asks for fMP4 on webOS 6 and later (an unknown release is 0), Force on every set.
    #[test]
    fn prefer_follows_litefins_webos_6_gate_and_force_always_asks() {
        let prefer = UiPrefs { prefer_fmp4_hls: true, ..UiPrefs::default() };
        let force = UiPrefs { force_fmp4_hls: true, ..UiPrefs::default() };
        for major in [0, 4, 5, 6, 10] {
            assert!(!UiPrefs::default().hls_fmp4(major), "off: MPEG-TS on webOS {major}");
            assert_eq!(prefer.hls_fmp4(major), major >= 6, "prefer on webOS {major}");
            assert!(force.hls_fmp4(major), "force on webOS {major}");
        }
    }
}
