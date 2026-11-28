//! performance-fixed slice: the option types of Litefin's Performance rows that JellyRust drew as
//! fixed behaviour (`docs/litefin-settings.md` 9). Each default is what every build before it did,
//! which is not always Litefin's default (the catalogue row says why); the stored names are
//! Litefin's own values.
use serde::{Deserialize, Deserializer, Serialize};

/// Vertical and Horizontal Scroll Animation. Litefin's `current`, `native` and `gpu` are three ways
/// a browser can animate one scroll; a GL app has one, so only `native` and `instant` are offered,
/// and a stored `current` or `gpu` reads as the animated default.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ScrollAnimation {
    #[default]
    Native,
    Instant,
}

impl ScrollAnimation {
    pub(crate) const LADDER: [Self; 2] = [Self::Native, Self::Instant];
}

/// Scroll Smoothing (Duration). `Smooth`, Litefin's default, is the pace every build before the
/// row scrolled at.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ScrollSmoothing {
    Instant,
    /// Litefin's "Fast".
    Current,
    #[default]
    Smooth,
    Slower,
}

impl ScrollSmoothing {
    pub(crate) const LADDER: [Self; 4] = [Self::Instant, Self::Current, Self::Smooth, Self::Slower];
}

/// Scroll Physics Engine. `Spring`, Litefin's default, is the critically damped spring every build
/// before the row scrolled with.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ScrollPhysics {
    Easing,
    #[default]
    Spring,
    Chase,
    Rail,
    Fling,
}

impl ScrollPhysics {
    pub(crate) const LADDER: [Self; 5] = [Self::Easing, Self::Spring, Self::Chase, Self::Rail, Self::Fling];
}

/// Scroll Focus Alignment: where Home's focused row rests. `Top` (Litefin's "Classic", the row's
/// top 40 px below the screen's) is what every build before the row drew; Litefin's default is
/// `Bottom`.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ScrollAlignment {
    Bottom,
    Middle,
    #[default]
    Top,
}

impl ScrollAlignment {
    pub(crate) const LADDER: [Self; 3] = [Self::Bottom, Self::Middle, Self::Top];
}

numeric_choice!(
    /// Items per page (Library): titles per grid request. 60 is what every build before it asked;
    /// the others are Litefin's. Litefin's Unlimited is its infinite scroll at 100 a request, which
    /// is how this grid always loads, so it is not offered apart from 100.
    LibraryPageSize, 60, [25, 50, 60, 75, 100, 150]);

#[cfg(test)]
mod tests {
    use super::super::UiPrefs;
    use super::*;

    /// Every default is today's behaviour and writes nothing; Litefin's stored names round-trip,
    /// and a name this build does not offer reads as its row's default.
    #[test]
    fn the_defaults_are_todays_and_write_nothing() {
        let p = UiPrefs::default();
        assert_eq!((p.vertical_scroll, p.horizontal_scroll), (ScrollAnimation::Native, ScrollAnimation::Native));
        assert_eq!((p.scroll_smoothing, p.scroll_physics), (ScrollSmoothing::Smooth, ScrollPhysics::Spring));
        assert_eq!((p.scroll_alignment, p.library_page_size.0), (ScrollAlignment::Top, 60));
        assert!(!(p.only_blurhash_backdrop || p.blurhash_off || p.focus_restore_off || p.home_cache_off || p.library_cache_off
            || p.search_hints));
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
        let p: UiPrefs = serde_json::from_str(r#"{"vertical_scroll":"instant","scroll_smoothing":"slower",
            "scroll_physics":"fling","scroll_alignment":"middle","library_page_size":25,"home_cache_off":true}"#).unwrap();
        assert_eq!((p.vertical_scroll, p.scroll_smoothing, p.scroll_physics), (ScrollAnimation::Instant, ScrollSmoothing::Slower,
            ScrollPhysics::Fling));
        assert_eq!((p.scroll_alignment, p.library_page_size.0, p.home_cache_off), (ScrollAlignment::Middle, 25, true));
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains(r#""scroll_physics":"fling""#) && json.contains(r#""library_page_size":25"#), "{json}");
        let p: UiPrefs = serde_json::from_str(r#"{"vertical_scroll":"gpu","horizontal_scroll":"current","library_page_size":"unlimited",
            "scroll_physics":"magnet"}"#).unwrap();
        assert_eq!(p, UiPrefs::default(), "a value this build does not offer is that row's default");
    }
}
