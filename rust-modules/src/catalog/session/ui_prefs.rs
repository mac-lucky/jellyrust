//! **The local look-and-feel preferences**: one serde struct held as the single `ui_prefs` field
//! of the session's public preferences, so a setting that lives only on this television needs no
//! field, copy or soft parser of its own in `session.rs`.
//!
//! Adding a local setting takes three edits, each in a file of its own:
//!
//! 1. a field on [`UiPrefs`] with `#[serde(deserialize_with = "soft", skip_serializing_if =
//!    "is_default")]` (its type `Default + PartialEq`, the default being what every build before
//!    it did, so an absent key is that default and no migration is needed);
//! 2. a row in `screens::ui_pref_rows::UI_PREF_ROWS`: its stable key, its Settings category,
//!    Toggle or Choice with the option labels, and the get/set functions over this struct;
//! 3. its strings in every `locales/<lang>/` catalog (`settings_categories.json` holds the first).
//!
//! The category page lists the row, a Choice row opens the shared picker, and the write goes
//! through `PreferenceCmd::Ui` to [`save`]. Readers take `session::peek().ui_prefs`.
//!
//! shortcut: signed out, `peek` is a default session (a cleared record keeps only the language,
//! `session_of`), so the sign-in pages read the defaults until the next sign-in; carry `ui_prefs`
//! through `ReadState::Cleared` and the revoked cache if a local setting must hold there.
use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;

/// Every local preference. Each field is omitted at its default, so a session that never changed
/// one serializes exactly as before this struct existed. Unknown keys (a field a newer build
/// added) ride in `extensions` and are written back unchanged.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(default)]
pub(crate) struct UiPrefs {
    /// How the rail clock, the player clock and "Ends at" show the time.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) time_format: TimeFormat,
    // ---- player-settings slice: the Playback and Controls pages ----
    /// Skip back length. `None` until it is picked or the forward length moves (which pins the old
    /// one here, `route::set_skip_interval`): the Skip forward length (the one Skip interval every
    /// build before the split saved) then sets both directions, so nothing migrates.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) skip_back: Option<super::SkipInterval>,
    /// Accelerate seek speed, switched off: a held Left/Right scrubs at the base rate throughout.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) seek_acceleration_off: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) resume_rewind: ResumeRewind,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) watched_threshold: WatchedThreshold,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) next_up_trigger: NextUpTrigger,
    /// Thumbnail Preview, switched off: the seek tooltip shows the time without a still.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) trickplay_off: bool,
    /// Maximum Audio Channels: the bound every playback asks the server for.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) max_audio_channels: AudioChannels,
    /// Transcoding Max Audio Channels: the bound on audio the server re-encodes.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) transcode_audio_channels: AudioChannels,
    /// Disable VBR audio encoding: the server encodes audio for this client at a constant rate.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) vbr_audio_off: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) intro_segment: SegmentAction,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) credits_segment: SegmentAction,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) recap_segment: UnofferedSegment,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) preview_segment: UnofferedSegment,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) transcode_audio_codec: TranscodeAudioCodec,
    /// Focus first item in Library, switched off: a library opens on its tabs.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) focus_first_item_off: bool,
    // ---- end of the player-settings slice ----
    #[serde(flatten)]
    pub(crate) extensions: BTreeMap<String, Value>,
}

impl UiPrefs {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// The clock's format. `H24` is what every build before the setting drew.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TimeFormat {
    #[default]
    H24,
    H12,
    /// No clock and no "Ends at".
    None,
}

impl TimeFormat {
    /// Every option, in the order the picker lists them.
    pub(crate) const LADDER: [Self; 3] = [Self::H24, Self::H12, Self::None];

    /// A minute of the day as this format writes it: `13:06`, `1:06 PM`, or nothing.
    pub(crate) fn clock(self, minute_of_day: u32) -> Option<String> {
        let m = minute_of_day % (24 * 60);
        let (h, min) = (m / 60, m % 60);
        match self {
            Self::H24 => Some(format!("{h:02}:{min:02}")),
            Self::H12 => {
                let suffix = if h < 12 {
                    nj_platform::i18n::msg::settings_time_format_am()
                } else {
                    nj_platform::i18n::msg::settings_time_format_pm()
                };
                let h12 = if h % 12 == 0 { 12 } else { h % 12 };
                Some(format!("{h12}:{min:02} {suffix}"))
            }
            Self::None => None,
        }
    }
}

// ---- player-settings slice: the option types of the Playback and Controls rows ----

/// Resume rewind: how far before its saved position a resumed playback starts. `None` is what
/// every build before the setting did.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResumeRewind {
    #[default]
    #[serde(rename = "none")]
    None,
    #[serde(rename = "5s")]
    S5,
    #[serde(rename = "10s")]
    S10,
    #[serde(rename = "15s")]
    S15,
    #[serde(rename = "20s")]
    S20,
    #[serde(rename = "30s")]
    S30,
}

impl ResumeRewind {
    pub(crate) const LADDER: [Self; 6] = [Self::None, Self::S5, Self::S10, Self::S15, Self::S20, Self::S30];

    pub(crate) fn ns(self) -> i64 {
        let s = match self { Self::None => 0, Self::S5 => 5, Self::S10 => 10, Self::S15 => 15, Self::S20 => 20, Self::S30 => 30 };
        s * 1_000_000_000
    }
}

/// Mark as Watched Threshold: the share of an item a stop must reach for this client to mark it
/// played. `Server` leaves it to the server's `MaxResumePct`, which is all builds before the
/// setting did; Litefin's default is 80.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WatchedThreshold {
    #[serde(rename = "server")]
    Server,
    #[default]
    #[serde(rename = "80")]
    P80,
    #[serde(rename = "85")]
    P85,
    #[serde(rename = "90")]
    P90,
    #[serde(rename = "95")]
    P95,
    #[serde(rename = "100")]
    P100,
}

impl WatchedThreshold {
    pub(crate) const LADDER: [Self; 6] = [Self::Server, Self::P80, Self::P85, Self::P90, Self::P95, Self::P100];

    /// Does a stop at `pos_ms` of `dur_ms` reach the threshold? Never for `Server`, nor when the
    /// duration is unknown.
    pub(crate) fn reached(self, pos_ms: i64, dur_ms: i64) -> bool {
        let pct = match self { Self::Server => return false, Self::P80 => 80, Self::P85 => 85, Self::P90 => 90, Self::P95 => 95, Self::P100 => 100 };
        dur_ms > 0 && pos_ms.saturating_mul(100) >= dur_ms.saturating_mul(pct)
    }
}

/// Up Next Trigger Point: what puts the Up Next card up. `Default` is the final credits segment,
/// else the time-based tail, which is what every build before the setting did.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NextUpTrigger {
    #[default]
    #[serde(rename = "default")]
    Default,
    /// The time-based tail alone, whatever the segments say.
    #[serde(rename = "time_fallback")]
    TimeOnly,
    #[serde(rename = "seconds_20")]
    Last20,
    #[serde(rename = "seconds_30")]
    Last30,
}

impl NextUpTrigger {
    pub(crate) const LADDER: [Self; 4] = [Self::Default, Self::TimeOnly, Self::Last20, Self::Last30];
}

/// An audio channel bound: `Auto` leaves the bound to the television's own probe.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AudioChannels {
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "7.1")]
    C71,
    #[serde(rename = "5.1")]
    C51,
    #[serde(rename = "2.0")]
    C20,
    #[serde(rename = "1.0")]
    C10,
}

impl AudioChannels {
    pub(crate) const LADDER: [Self; 5] = [Self::Auto, Self::C71, Self::C51, Self::C20, Self::C10];

    /// The channel count this bound names; `None` for `Auto`.
    pub(crate) fn count(self) -> Option<u32> {
        match self { Self::Auto => None, Self::C71 => Some(8), Self::C51 => Some(6), Self::C20 => Some(2), Self::C10 => Some(1) }
    }

    /// `probed` (the television's own bound, if measured) under this one.
    pub(crate) fn bound(self, probed: Option<u32>) -> Option<u32> {
        match (self.count(), probed) {
            (Some(n), Some(p)) => Some(n.min(p)),
            (n, p) => n.or(p),
        }
    }
}

/// What the player does with a skippable segment. `AskToSkip` is the Skip button every build
/// before the setting showed for intros and credits.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SegmentAction {
    /// No Skip button for the segment.
    None,
    #[default]
    AskToSkip,
    /// Skip it as soon as playback enters it.
    Skip,
}

impl SegmentAction {
    pub(crate) const LADDER: [Self; 3] = [Self::None, Self::AskToSkip, Self::Skip];
}

/// The action of a segment kind no build before the setting offered (recaps, previews): `None` by
/// default, which is also Litefin's default for both.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub(crate) struct UnofferedSegment(pub(crate) SegmentAction);

impl Default for UnofferedSegment {
    fn default() -> Self {
        Self(SegmentAction::None)
    }
}

/// Transcode Audio Codec: the codec the server re-encodes audio to. `Auto` is the television's
/// own list, surround first, which is what every build before the setting asked for.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum TranscodeAudioCodec {
    #[default]
    Auto,
    PreferAc3,
    PreferAac,
    ForceEac3,
    ForceAc3,
    ForceAac,
}

impl TranscodeAudioCodec {
    pub(crate) const LADDER: [Self; 6] = [Self::Auto, Self::PreferAc3, Self::PreferAac, Self::ForceEac3, Self::ForceAc3, Self::ForceAac];

    /// The transcode target list for `available` (the television's own, preferred first). A
    /// preference moves its codec to the head (Prefer AC3 keeps only AAC behind it, Litefin's "with
    /// AAC fallback"); a forced codec is the whole list. A codec the television cannot take is
    /// never asked for: the choice then falls back to `available`.
    pub(crate) fn targets(self, available: &[&'static str]) -> Vec<&'static str> {
        let has = |c: &str| available.contains(&c);
        match self {
            Self::PreferAc3 if has("ac3") => ["ac3", "aac"].into_iter().filter(|c| has(c)).collect(),
            Self::PreferAac if has("aac") => std::iter::once("aac").chain(available.iter().copied().filter(|c| *c != "aac")).collect(),
            Self::ForceEac3 if has("eac3") => vec!["eac3"],
            Self::ForceAc3 if has("ac3") => vec!["ac3"],
            Self::ForceAac if has("aac") => vec!["aac"],
            _ => available.to_vec(),
        }
    }
}

impl UiPrefs {
    /// The Skip back length, given the Skip forward length: the forward one until either is moved.
    pub(crate) fn skip_back_or(&self, forward: super::SkipInterval) -> super::SkipInterval {
        self.skip_back.unwrap_or(forward)
    }
}
// ---- end of the player-settings slice ----

/// An unreadable value costs that one preference, never the session.
pub(super) fn soft<'de, D: Deserializer<'de>, T: DeserializeOwned + Default>(d: D) -> Result<T, D::Error> {
    let Ok(v) = Value::deserialize(d) else { return Ok(T::default()) };
    Ok(serde_json::from_value(v).unwrap_or_default())
}

fn is_default<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// Apply `edit` to the stored preferences through the session's write door. True once the write
/// is durable; a failed write leaves the stored value (and so every reader) as it was.
pub(crate) fn save(edit: impl FnOnce(&mut UiPrefs)) -> bool {
    super::update_with_outcome(|current| {
        let mut next = current.clone();
        edit(&mut next.ui_prefs);
        Some(next)
    })
    .is_some_and(|write| matches!(write.classify(), super::async_persistence::CompletionOutcome::Durable(_)))
}

#[cfg(test)]
mod tests {
    use super::super::{join_canonical, public_session, split_canonical, Session};
    use super::*;

    #[test]
    fn the_default_is_omitted_and_a_missing_key_is_the_default() {
        assert!(!serde_json::to_string(&Session::default()).unwrap().contains("ui_prefs"));
        let (public, _) = split_canonical(&Session::default()).unwrap();
        assert!(public.preferences.get("ui_prefs").is_none());
        let s: Session = serde_json::from_str("{}").unwrap();
        assert_eq!(s.ui_prefs, UiPrefs::default());
        assert_eq!(s.ui_prefs.time_format, TimeFormat::H24, "the household's 24-hour clock");
    }

    #[test]
    fn a_non_default_value_round_trips_through_every_door() {
        for format in TimeFormat::LADDER {
            let mut s = Session::default();
            s.ui_prefs.time_format = format;
            let (public, protected) = split_canonical(&s).unwrap();
            for restored in [join_canonical(&public, &protected).unwrap(), public_session(&public),
                serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap()] {
                assert_eq!(restored.ui_prefs.time_format, format);
            }
            let written = public.preferences.get("ui_prefs").is_some();
            assert_eq!(written, format != TimeFormat::H24, "{format:?}: only a change is written");
        }
    }

    /// A malformed value costs that preference alone; an unknown key (a newer build's field)
    /// survives a rewrite by this one.
    #[test]
    fn a_bad_value_softens_and_an_unknown_key_is_kept() {
        let s: Session = serde_json::from_str(r#"{"ui_prefs":{"time_format":"sundial","theme":"x"}}"#).unwrap();
        assert_eq!(s.ui_prefs.time_format, TimeFormat::H24);
        assert_eq!(s.ui_prefs.extensions.get("theme"), Some(&Value::from("x")));
        let (public, protected) = split_canonical(&s).unwrap();
        assert_eq!(public.preferences["ui_prefs"]["theme"], "x");
        assert_eq!(join_canonical(&public, &protected).unwrap().ui_prefs, s.ui_prefs);
        for raw in ["null", "42", "\"h12\"", "[1]"] {
            let s: Session = serde_json::from_str(&format!(r#"{{"ui_prefs":{raw},"auto_sign_in":true}}"#)).unwrap();
            assert_eq!(s.ui_prefs, UiPrefs::default(), "{raw}");
            assert!(s.auto_sign_in, "{raw}: the neighbouring preference survives");
        }
    }

    #[test]
    fn the_clock_formats_each_way() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let at = |h: u32, m: u32| h * 60 + m;
        assert_eq!(TimeFormat::H24.clock(at(0, 0)).as_deref(), Some("00:00"));
        assert_eq!(TimeFormat::H24.clock(at(9, 5)).as_deref(), Some("09:05"));
        assert_eq!(TimeFormat::H24.clock(at(13, 6)).as_deref(), Some("13:06"));
        assert_eq!(TimeFormat::H24.clock(at(23, 59)).as_deref(), Some("23:59"));
        assert_eq!(TimeFormat::H24.clock(at(24, 1)).as_deref(), Some("00:01"), "a day wraps");
        assert_eq!(TimeFormat::H12.clock(at(0, 0)).as_deref(), Some("12:00 AM"), "midnight");
        assert_eq!(TimeFormat::H12.clock(at(0, 30)).as_deref(), Some("12:30 AM"));
        assert_eq!(TimeFormat::H12.clock(at(9, 5)).as_deref(), Some("9:05 AM"));
        assert_eq!(TimeFormat::H12.clock(at(12, 0)).as_deref(), Some("12:00 PM"), "noon");
        assert_eq!(TimeFormat::H12.clock(at(13, 6)).as_deref(), Some("1:06 PM"));
        assert_eq!(TimeFormat::H12.clock(at(23, 59)).as_deref(), Some("11:59 PM"));
        assert_eq!(TimeFormat::None.clock(at(13, 6)), None, "hidden");
    }

    /// The write door: the stored value moves only once the write is durable.
    #[test]
    fn a_ui_preference_is_stored_only_by_a_durable_write() {
        let _g = nj_base::testlock::serial();
        let session = super::super::TempSession::new("ui-prefs-write");
        assert!(save(|p| p.time_format = TimeFormat::H12));
        assert_eq!(super::super::peek().ui_prefs.time_format, TimeFormat::H12, "readers see it at once");
        assert_eq!(super::super::load().ui_prefs.time_format, TimeFormat::H12, "and it survives a restart");
        let blocker = std::env::temp_dir().join(format!("nj-ui-prefs-blocker-{}", std::process::id()));
        std::fs::write(&blocker, b"x").unwrap();
        super::super::redirect_for_test(Some(blocker.join("auth.json")));
        let failed = save(|p| p.time_format = TimeFormat::None);
        super::super::redirect_for_test(Some(session.path()));
        std::fs::remove_file(blocker).unwrap();
        assert!(!failed, "the write could not land");
        assert_eq!(super::super::load().ui_prefs.time_format, TimeFormat::H12, "a failed write stores nothing");
    }

    // ---- player-settings slice ----

    /// An unknown value of any of the slice's options reads as that option's default; a known
    /// one next to it still reads.
    #[test]
    fn a_player_setting_softens_to_its_default() {
        let s: Session = serde_json::from_str(r#"{"ui_prefs":{"skip_back":"9s","resume_rewind":"7s",
            "watched_threshold":"42","next_up_trigger":"never","max_audio_channels":"3.0",
            "transcode_audio_channels":5,"intro_segment":"maybe","credits_segment":"skip",
            "recap_segment":"ask_to_skip","preview_segment":["x"],"transcode_audio_codec":"force_mp3",
            "trickplay_off":"yes","vbr_audio_off":true,"focus_first_item_off":1,"seek_acceleration_off":true}}"#).unwrap();
        let p = &s.ui_prefs;
        assert_eq!(p.skip_back, None);
        assert_eq!(p.resume_rewind, ResumeRewind::None);
        assert_eq!(p.watched_threshold, WatchedThreshold::P80);
        assert_eq!(p.next_up_trigger, NextUpTrigger::Default);
        assert_eq!((p.max_audio_channels, p.transcode_audio_channels), (AudioChannels::Auto, AudioChannels::Auto));
        assert_eq!(p.intro_segment, SegmentAction::AskToSkip);
        assert_eq!(p.credits_segment, SegmentAction::Skip, "a known value beside an unknown one reads");
        assert_eq!(p.recap_segment, UnofferedSegment(SegmentAction::AskToSkip));
        assert_eq!(p.preview_segment, UnofferedSegment(SegmentAction::None));
        assert_eq!(p.transcode_audio_codec, TranscodeAudioCodec::Auto);
        assert!(!p.trickplay_off && !p.focus_first_item_off, "a non-bool is the default");
        assert!(p.vbr_audio_off && p.seek_acceleration_off);
    }

    /// Every option of every ladder is stored under its own name and reads back as itself: the
    /// names are the saved format, so a rename (or two options sharing one) would turn a saved pick
    /// into another option after a restart.
    #[test]
    fn every_player_setting_option_has_its_own_stored_name() {
        fn names<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(ladder: &[T], want: &[&str]) {
            let got: Vec<String> = ladder.iter().map(|v| serde_json::to_string(v).unwrap()).collect();
            assert_eq!(got, want.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>());
            for (v, json) in ladder.iter().zip(&got) {
                assert_eq!(&serde_json::from_str::<T>(json).unwrap(), v, "{json}");
            }
        }
        names(&super::super::SkipInterval::LADDER, &["5s", "10s", "15s", "20s", "30s", "60s"]);
        names(&ResumeRewind::LADDER, &["none", "5s", "10s", "15s", "20s", "30s"]);
        names(&WatchedThreshold::LADDER, &["server", "80", "85", "90", "95", "100"]);
        names(&NextUpTrigger::LADDER, &["default", "time_fallback", "seconds_20", "seconds_30"]);
        names(&AudioChannels::LADDER, &["auto", "7.1", "5.1", "2.0", "1.0"]);
        names(&SegmentAction::LADDER, &["none", "ask_to_skip", "skip"]);
        names(&TranscodeAudioCodec::LADDER, &["auto", "prefer_ac3", "prefer_aac", "force_eac3", "force_ac3", "force_aac"]);
    }

    /// The defaults write nothing, and a set of picks round-trips through the stored preferences.
    #[test]
    fn the_player_settings_round_trip_and_omit_their_defaults() {
        let mut p = UiPrefs::default();
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
        p.skip_back = Some(super::super::SkipInterval::Seconds20);
        p.recap_segment = UnofferedSegment(SegmentAction::Skip);
        p.watched_threshold = WatchedThreshold::Server;
        p.max_audio_channels = AudioChannels::C51;
        p.transcode_audio_codec = TranscodeAudioCodec::PreferAac;
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<UiPrefs>(&json).unwrap(), p, "{json}");
        assert!(json.contains(r#""skip_back":"20s""#) && json.contains(r#""recap_segment":"skip""#)
            && json.contains(r#""watched_threshold":"server""#) && json.contains(r#""max_audio_channels":"5.1""#)
            && json.contains(r#""transcode_audio_codec":"prefer_aac""#), "{json}");
    }

    #[test]
    fn the_watched_threshold_reads_the_share_of_the_item() {
        assert!(WatchedThreshold::P80.reached(80_000, 100_000));
        assert!(!WatchedThreshold::P80.reached(79_999, 100_000));
        assert!(!WatchedThreshold::P95.reached(90_000, 100_000));
        assert!(WatchedThreshold::P100.reached(100_000, 100_000));
        assert!(!WatchedThreshold::Server.reached(100_000, 100_000), "the server's MaxResumePct decides");
        assert!(!WatchedThreshold::P80.reached(5_000, 0), "an unknown duration marks nothing");
    }

    #[test]
    fn an_audio_channel_bound_never_raises_the_probe() {
        assert_eq!(AudioChannels::Auto.bound(Some(6)), Some(6));
        assert_eq!(AudioChannels::Auto.bound(None), None);
        assert_eq!(AudioChannels::C20.bound(Some(6)), Some(2));
        assert_eq!(AudioChannels::C71.bound(Some(6)), Some(6), "the television's own bound stays");
        assert_eq!(AudioChannels::C10.bound(None), Some(1));
    }

    #[test]
    fn the_transcode_audio_codec_orders_the_televisions_list() {
        let tv = ["ac3", "eac3", "aac", "dts"];
        assert_eq!(TranscodeAudioCodec::Auto.targets(&tv), tv);
        assert_eq!(TranscodeAudioCodec::PreferAc3.targets(&tv), ["ac3", "aac"]);
        assert_eq!(TranscodeAudioCodec::PreferAac.targets(&tv), ["aac", "ac3", "eac3", "dts"]);
        assert_eq!(TranscodeAudioCodec::ForceEac3.targets(&tv), ["eac3"]);
        assert_eq!(TranscodeAudioCodec::ForceAc3.targets(&tv), ["ac3"]);
        assert_eq!(TranscodeAudioCodec::ForceAac.targets(&tv), ["aac"]);
        assert_eq!(TranscodeAudioCodec::ForceEac3.targets(&["ac3", "aac"]), ["ac3", "aac"], "never a codec the television lacks");
    }

    #[test]
    fn the_skip_back_length_follows_forward_until_picked() {
        use super::super::SkipInterval as S;
        let mut p = UiPrefs::default();
        assert_eq!(p.skip_back_or(S::Seconds30), S::Seconds30, "a saved single interval reads as both");
        p.skip_back = Some(S::Seconds5);
        assert_eq!(p.skip_back_or(S::Seconds30), S::Seconds5);
        assert_eq!(ResumeRewind::S20.ns(), 20_000_000_000);
        assert_eq!(ResumeRewind::None.ns(), 0);
    }
}
