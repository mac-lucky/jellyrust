//! display-misc slice: the option types of Litefin's Display rows JellyRust drew as fixed (Image
//! Quality, Details Image Quality, Time Source, Timezone Offset, the screensaver rows, Jellyfin
//! Fallback Font File) and Home's Hero Background Quality (`docs/litefin-settings.md` 1 and 3).
//! Each default is what every build before it did; the stored names are Litefin's.
use serde::{Deserialize, Deserializer, Serialize};

use super::UiPrefs;

/// Image Quality's presets (`pref:imageQuality`). `Medium`, Litefin's default, is the rule every
/// build before the row followed: each image asked at the box it fills, quality 90.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ImageQuality {
    Low,
    MediumLow,
    #[default]
    Medium,
    MediumHigh,
    High,
    VeryHigh,
    Ultra,
    Original,
}

/// The largest scale any preset asks of a box. Ultra (2.0) and Original (the source, unbounded)
/// would put Home's on-screen set (the hero's 1280x720 backdrop and logo, `tex::ON_SCREEN_ART_MAX`
/// cards) over the texture pool's 44 MiB (`tex::TEX_RESIDENT_BYTES_MAX`), where 1.5 keeps it at
/// about 33 MiB, so both stop there (`the_texture_budget_holds_at_every_preset`).
pub(crate) const MAX_SCALE: f64 = 1.5;

impl ImageQuality {
    pub(crate) const LADDER: [Self; 8] =
        [Self::Low, Self::MediumLow, Self::Medium, Self::MediumHigh, Self::High, Self::VeryHigh, Self::Ultra, Self::Original];

    /// The share of its box a card, a logo or a detail page's picture asks for: Litefin's scale map
    /// (`ImageService.getPresetScale`), by which its row and details sizes grow.
    fn scale(self) -> f64 {
        match self {
            Self::Low => 0.75,
            Self::MediumLow => 0.9,
            Self::Medium => 1.0,
            Self::MediumHigh => 1.1,
            Self::High => 1.2,
            Self::VeryHigh => 1.5,
            Self::Ultra => 2.0,
            Self::Original => MAX_SCALE,
        }
    }

    /// The share Home's hero backdrop asks for: Litefin's `hero-immersive-performance` widths
    /// (450, 800, 1150, 1200, 1280, 1600, 2560) over its Medium 1150, the hero JellyRust draws. Its
    /// logo is not: Litefin sizes `hero-logo` as `logo` (280 to 800 over 400), [`Self::scale`].
    fn hero_scale(self) -> f64 {
        let width = match self {
            Self::Low => 450.0,
            Self::MediumLow => 800.0,
            Self::Medium => 1150.0,
            Self::MediumHigh => 1200.0,
            Self::High => 1280.0,
            Self::VeryHigh => 1600.0,
            Self::Ultra => 2560.0,
            Self::Original => return MAX_SCALE,
        };
        width / 1150.0
    }

    /// Litefin's JPEG quality for the preset; `None` for Original, which asks for none.
    fn quality(self) -> Option<u8> {
        match self {
            Self::Low => Some(80),
            Self::MediumLow => Some(85),
            Self::Medium | Self::MediumHigh => Some(90),
            Self::High | Self::VeryHigh => Some(95),
            Self::Ultra => Some(99),
            Self::Original => None,
        }
    }

    /// The request for a `w`x`h` box (already in device pixels) at this preset, `hero` for Home's
    /// hero backdrop. The scale stops at [`MAX_SCALE`], so Original, Litefin's untouched source,
    /// is the cap's box with no quality, the server's own; Medium asks the box itself at 90, the
    /// request every build before the row made. Every preset covers its box (`fillWidth`), as
    /// every card's crop assumes.
    pub(crate) fn ask(self, hero: bool, w: i64, h: i64) -> crate::jf::images::Ask {
        let s = if hero { self.hero_scale() } else { self.scale() }.min(MAX_SCALE);
        let at = |n: i64| ((n as f64 * s).round() as i64).max(1);
        crate::jf::images::Ask { w: at(w), h: at(h), quality: self.quality() }
    }
}

/// Details Image Quality (`pref:detailsImageQuality`) and Hero Background Quality
/// (`pref:heroImageQuality`): `None` is Litefin's Default, which follows Image Quality.
/// Default is what every build before the rows drew (Litefin's Details default is Very High).
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub(crate) struct QualityOverride(pub(crate) Option<ImageQuality>);

impl QualityOverride {
    pub(crate) const LADDER: [Self; 9] = [Self(None), Self(Some(ImageQuality::Low)), Self(Some(ImageQuality::MediumLow)),
        Self(Some(ImageQuality::Medium)), Self(Some(ImageQuality::MediumHigh)), Self(Some(ImageQuality::High)),
        Self(Some(ImageQuality::VeryHigh)), Self(Some(ImageQuality::Ultra)), Self(Some(ImageQuality::Original))];
}

/// Where an image is drawn, which picks the preset that sizes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImageSurface {
    /// Every image but the two below: Image Quality.
    Any,
    /// The detail page's own pictures (backdrop, poster, logo, episode stills): Details Image Quality.
    Details,
    /// Home's hero backdrop and its logo: Hero Background Quality.
    Hero,
}

impl UiPrefs {
    /// The preset an image on `surface` is asked at.
    pub(crate) fn image_preset(&self, surface: ImageSurface) -> ImageQuality {
        let over = match surface {
            ImageSurface::Any => None,
            ImageSurface::Details => self.details_image_quality.0,
            ImageSurface::Hero => self.hero_image_quality.0,
        };
        over.unwrap_or(self.image_quality)
    }
}

/// Time Source (`player:timeSource`). A native app has no browser clock: Litefin's Browser and
/// Device OS both name the TV's own clock (the C library's local time, every build's clock), so a
/// stored `browser` reads as `Os` and the picker offers the two that differ.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum TimeSource {
    #[default]
    #[serde(alias = "browser")]
    Os,
    /// The Jellyfin server's UTC time (`jf::server_time`), shown in Timezone Offset's zone.
    Server,
}

impl TimeSource {
    pub(crate) const LADDER: [Self; 2] = [Self::Os, Self::Server];
}

ladder!(
    /// Timezone Offset (`player:timeZoneOffset`), minutes east of UTC; `None` is Automatic, the
    /// TV's own zone. Litefin's 38 offsets, in its order. Read only under the server time source.
    TimezoneOffset(Option<i16>), None, [None, Some(-720), Some(-660), Some(-600), Some(-570), Some(-540), Some(-480),
    Some(-420), Some(-360), Some(-300), Some(-240), Some(-210), Some(-180), Some(-120), Some(-60), Some(0), Some(60),
    Some(120), Some(180), Some(210), Some(240), Some(270), Some(300), Some(330), Some(345), Some(360), Some(390), Some(420),
    Some(480), Some(525), Some(540), Some(570), Some(600), Some(630), Some(660), Some(720), Some(765), Some(780), Some(840)]);

impl UiPrefs {
    /// The instant the viewer's clock shows for the TV's `unix_s`, as a Unix time the C library's
    /// local time reads as the wall clock: `unix_s` itself on the TV's own clock; under the server
    /// source, the server's time (`server_offset_s` ahead of the TV, once measured), moved from the
    /// TV's zone (`tv_gmtoff_s` east of UTC) into Timezone Offset's when one is picked. Before the
    /// server answers, the TV's own clock, as Litefin's falls back to the browser's.
    pub(crate) fn clock_unix(&self, unix_s: i64, server_offset_s: Option<i64>, tv_gmtoff_s: i64) -> i64 {
        match (self.time_source, server_offset_s) {
            (TimeSource::Server, Some(offset)) => {
                let zone = self.timezone_offset.0.map_or(0, |east| i64::from(east) * 60 - tv_gmtoff_s);
                unix_s + offset + zone
            }
            _ => unix_s,
        }
    }

    /// [`Self::clock_unix`] for the TV's clock now: the server offset `jf::server_time` measured
    /// and the TV zone's offset at that instant.
    pub(crate) fn clock_now(&self, unix_s: i64) -> i64 {
        if self.time_source == TimeSource::Os {
            return unix_s;
        }
        self.clock_unix(unix_s, crate::jf::server_time::offset_s(), tv_gmtoff(unix_s))
    }
}

/// The TV zone's offset east of UTC at `unix_s`, in seconds (0 without a zone).
fn tv_gmtoff(unix_s: i64) -> i64 {
    let t = unix_s as libc::time_t;
    // SAFETY: `localtime_r` writes only the `tm` it is handed and reads `t`; both are locals.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    if unsafe { libc::localtime_r(&t, &mut tm) }.is_null() { 0 } else { i64::from(tm.tm_gmtoff) }
}

numeric_choice!(
    /// Display time (`pref:screensaverDelay`): seconds of no input before the screensaver; 0 is
    /// Never, Litefin's default and every build's (there was no screensaver).
    ScreensaverDelay, 0, [0, 60, 300, 600, 1800]);

/// Screensaver style (`pref:screensaverType`).
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ScreensaverStyle {
    /// The library's backdrops, one after another, with their titles.
    #[default]
    Backdrop,
    /// The app's mark on black.
    Logo,
    Black,
}

impl ScreensaverStyle {
    pub(crate) const LADDER: [Self; 3] = [Self::Backdrop, Self::Logo, Self::Black];
}

ladder!(
    /// Backdrop dim level (`pref:backdropDimmer`), in percent; 0 is Off. Litefin's 30.
    BackdropDim(u8), 30, [0, 10, 20, 30, 40, 50, 60, 70, 80, 90]);

#[cfg(test)]
mod tests {
    use super::*;

    /// Every default is today's behaviour and writes nothing; Litefin's stored names round-trip,
    /// and a name this build does not offer reads as its row's default.
    #[test]
    fn the_defaults_are_todays_and_write_nothing() {
        let p = UiPrefs::default();
        assert_eq!((p.image_quality, p.details_image_quality, p.hero_image_quality),
            (ImageQuality::Medium, QualityOverride(None), QualityOverride(None)));
        assert_eq!((p.time_source, p.timezone_offset, p.screensaver_delay.0), (TimeSource::Os, TimezoneOffset(None), 0));
        assert_eq!((p.screensaver_style, p.backdrop_dim.0), (ScreensaverStyle::Backdrop, 30));
        assert!(!(p.backdrop_hide_text || p.backdrop_logo_off || p.screensaver_playback_prevent));
        assert!(p.fallback_font.is_empty());
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
        let p: UiPrefs = serde_json::from_str(r#"{"image_quality":"very-high","details_image_quality":"original",
            "hero_image_quality":"low","time_source":"server","timezone_offset":-210,"screensaver_delay":300,
            "screensaver_style":"black","backdrop_dim":70,"fallback_font":"NotoSansThai.ttf"}"#).unwrap();
        assert_eq!((p.image_quality, p.details_image_quality.0, p.hero_image_quality.0),
            (ImageQuality::VeryHigh, Some(ImageQuality::Original), Some(ImageQuality::Low)));
        assert_eq!((p.time_source, p.timezone_offset.0, p.screensaver_delay.0, p.screensaver_style, p.backdrop_dim.0),
            (TimeSource::Server, Some(-210), 300, ScreensaverStyle::Black, 70));
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains(r#""image_quality":"very-high""#) && json.contains(r#""timezone_offset":-210"#), "{json}");
        let p: UiPrefs = serde_json::from_str(r#"{"time_source":"browser","image_quality":"extreme","timezone_offset":17,
            "screensaver_delay":45,"backdrop_dim":35,"screensaver_style":"aquarium"}"#).unwrap();
        assert_eq!(p, UiPrefs::default(), "Browser is the TV's clock, and a value this build does not offer is the default");
    }

    /// Medium asks every box as it is at 90, as every build did; the other presets scale it by
    /// Litefin's map (the hero by its own widths), never past [`MAX_SCALE`], with Litefin's quality,
    /// and Original asks the cap's box with no quality.
    #[test]
    fn each_preset_sizes_each_surface_by_litefins_map() {
        use crate::jf::images::Ask;
        let ask = |q: ImageQuality, hero| { let a = q.ask(hero, 228, 351); (a.w, a.h, a.quality) };
        assert_eq!(ImageQuality::Medium.ask(false, 228, 351), Ask { w: 228, h: 351, quality: Some(90) });
        assert_eq!(ImageQuality::Medium.ask(true, 1280, 720), Ask { w: 1280, h: 720, quality: Some(90) });
        assert_eq!(ask(ImageQuality::Low, false), (171, 263, Some(80)), "Litefin's low home-poster is 171");
        assert_eq!(ask(ImageQuality::MediumLow, false), (205, 316, Some(85)));
        assert_eq!(ask(ImageQuality::MediumHigh, false), (251, 386, Some(90)));
        assert_eq!(ask(ImageQuality::High, false), (274, 421, Some(95)));
        assert_eq!(ask(ImageQuality::VeryHigh, false), (342, 527, Some(95)));
        assert_eq!(ask(ImageQuality::Ultra, false), (342, 527, Some(99)), "Ultra stops at the cap");
        assert_eq!(ask(ImageQuality::Original, false), (342, 527, None));
        let hero = |q: ImageQuality| { let a = q.ask(true, 1280, 720); (a.w, a.h) };
        assert_eq!(hero(ImageQuality::Low), (501, 282), "450 of Litefin's 1150");
        assert_eq!(hero(ImageQuality::High), (1425, 801));
        assert_eq!(hero(ImageQuality::VeryHigh), (1781, 1002));
        assert_eq!(hero(ImageQuality::Ultra), (1920, 1080), "the hero stops at the panel's 1080p too");
        let mut p = UiPrefs::default();
        assert!([ImageSurface::Any, ImageSurface::Details, ImageSurface::Hero].iter().all(|s| p.image_preset(*s) == ImageQuality::Medium));
        p.image_quality = ImageQuality::Low;
        p.hero_image_quality = QualityOverride(Some(ImageQuality::High));
        assert_eq!((p.image_preset(ImageSurface::Any), p.image_preset(ImageSurface::Details), p.image_preset(ImageSurface::Hero)),
            (ImageQuality::Low, ImageQuality::Low, ImageQuality::High), "Default follows Image Quality");
        p.details_image_quality = QualityOverride(Some(ImageQuality::Original));
        assert_eq!(p.image_preset(ImageSurface::Details), ImageQuality::Original);
    }

    /// The TV's clock is the instant itself; the server's moves it by the measured offset, and a
    /// picked zone replaces the TV's (Litefin's `adjustmentMs`); unmeasured, the TV's clock.
    #[test]
    fn the_time_source_and_zone_move_the_clock() {
        let mut p = UiPrefs::default();
        let noon = 12 * 3600;
        assert_eq!(p.clock_unix(noon, Some(90), 3600), noon, "the TV's clock ignores the server");
        p.time_source = TimeSource::Server;
        assert_eq!(p.clock_unix(noon, None, 3600), noon, "before the server answers, the TV's clock");
        assert_eq!(p.clock_unix(noon, Some(90), 3600), noon + 90, "the server's, in the TV's zone");
        p.timezone_offset = TimezoneOffset(Some(330));
        assert_eq!(p.clock_unix(noon, Some(90), 3600), noon + 90 + 330 * 60 - 3600, "UTC+05:30 in place of the TV's UTC+01:00");
        p.timezone_offset = TimezoneOffset(Some(-300));
        assert_eq!(p.clock_unix(noon, Some(-30), 0), noon - 30 - 300 * 60);
        assert_eq!(TimezoneOffset::LADDER.len(), 39, "Automatic and Litefin's 38 offsets");
    }
}
