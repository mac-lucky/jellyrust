//! playback-features slice: the option type of Segment Data Source and the readers of the slice's
//! fields (`docs/litefin-settings.md` 7). Every default is Litefin's.
use serde::{Deserialize, Serialize};

/// Segment Data Source (Litefin's `skipSegmentSource`): where the intro, credits and recap
/// segments come from.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SegmentSource {
    /// The server's MediaSegments, plus the chapter-named segments of each kind it has none of.
    #[default]
    Both,
    /// The server's MediaSegments alone, which is all JellyRust read before the row.
    Server,
    /// The chapter-named segments alone; the server is not asked.
    Chapters,
}

impl SegmentSource {
    pub(crate) const LADDER: [Self; 3] = [Self::Both, Self::Server, Self::Chapters];

    /// The server's MediaSegments are read.
    pub(crate) fn server(self) -> bool {
        self != Self::Chapters
    }

    /// Segments are derived from chapter names.
    pub(crate) fn chapters(self) -> bool {
        self != Self::Server
    }
}

impl super::UiPrefs {
    /// The audio fallback languages that are set, in their order.
    pub(crate) fn audio_fallback_languages(&self) -> impl Iterator<Item = &str> {
        self.audio_fallbacks.iter().map(|l| l.trim()).filter(|l| !l.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::super::UiPrefs;
    use super::*;

    /// Litefin's defaults (prewarm on, direct-play audio preferred, both sources, no fallback) write
    /// nothing; Litefin's stored names round-trip.
    #[test]
    fn the_defaults_are_litefins_and_write_nothing() {
        let p = UiPrefs::default();
        assert!(!p.prewarm_off && !p.prefer_dp_audio_off);
        assert_eq!(p.segment_source, SegmentSource::Both);
        assert_eq!(p.audio_fallback_languages().count(), 0);
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
        let names: Vec<String> = SegmentSource::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect();
        assert_eq!(names, ["\"both\"", "\"server\"", "\"chapters\""]);
        let p: UiPrefs = serde_json::from_str(r#"{"segment_source":"chapters","audio_fallbacks":["eng"," ","fre"],
            "prewarm_off":true}"#).unwrap();
        assert_eq!(p.segment_source, SegmentSource::Chapters);
        assert_eq!(p.audio_fallback_languages().collect::<Vec<_>>(), ["eng", "fre"]);
        assert!(p.prewarm_off);
        let p: UiPrefs = serde_json::from_str(r#"{"segment_source":"plugin","audio_fallbacks":"eng"}"#).unwrap();
        assert_eq!((p.segment_source, p.audio_fallback_languages().count()), (SegmentSource::Both, 0),
            "an unreadable value is that setting's default");
    }
}
