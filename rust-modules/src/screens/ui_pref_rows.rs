//! **The local UI preferences as Settings rows** - one declarative table, [`UI_PREF_ROWS`], read
//! by every category page: a row lists itself on its category's page (which the root then lists),
//! a Choice row opens the shared picker (`SettingsPage::Picker(PickerKind::Ui(key))`), and a Toggle
//! row flips in place. Both write through `PreferenceCmd::Ui`, whose executor finds the row here
//! by its key. The recipe for a new setting is `catalog::session::ui_prefs`'s module doc.
//!
//! Not a screen: shared vocabulary, named through `super::` like `family`.
use std::sync::mpsc::{self, Receiver};

use crate::catalog::session::{TimeFormat, UiPrefs};
// player-settings slice
use crate::catalog::session::{AudioChannels, NextUpTrigger, ResumeRewind, SegmentAction, SkipInterval, TranscodeAudioCodec,
    UnofferedSegment, WatchedThreshold};
use crate::ui::form::RowKind;
use crate::ui::table::Row;
use nj_platform::i18n::msg;

use super::family::{PickerKind, SettingsCategory, SettingsPage};
use super::registry::PreferenceCmd;

/// How a row edits its value. A value is a `u8`: the option's position for a Choice, `0`/`1` for a
/// Toggle.
pub(crate) enum UiPrefKind {
    Toggle,
    /// The option labels, in [`UiPrefRow::get`]'s order.
    Choice(&'static [fn() -> &'static str]),
}

/// One local setting's row.
pub(crate) struct UiPrefRow {
    /// Stable: the write command names the row by it, a recording hashes its picker by it, and
    /// `nativejelly-settings=picker-<key>` (with `-` for `_`) boots its picker.
    pub(crate) key: &'static str,
    pub(crate) category: SettingsCategory,
    pub(crate) kind: UiPrefKind,
    pub(crate) title: fn() -> &'static str,
    /// The row's description, which a Choice's picker also shows under its title.
    pub(crate) detail: fn() -> &'static str,
    pub(crate) get: fn(&UiPrefs) -> u8,
    pub(crate) set: fn(&mut UiPrefs, u8),
}

/// Every local setting, in the order each category page lists its own.
pub(crate) static UI_PREF_ROWS: &[UiPrefRow] = &[UiPrefRow {
    key: "time_format",
    category: SettingsCategory::Display,
    kind: UiPrefKind::Choice(&[msg::settings_time_format_h24, msg::settings_time_format_h12, msg::settings_time_format_none]),
    title: msg::settings_time_format,
    detail: msg::settings_time_format_detail,
    get: |p| TimeFormat::LADDER.iter().position(|f| *f == p.time_format).unwrap_or(0) as u8,
    set: |p, v| p.time_format = TimeFormat::LADDER.get(v as usize).copied().unwrap_or_default(),
},
    // ---- player-settings slice: the Playback page in Litefin's tab order, then Controls ----
    UiPrefRow {
        key: "seek_acceleration",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Toggle,
        title: msg::settings_player_seek_acceleration,
        detail: msg::settings_player_seek_acceleration_detail,
        get: |p| u8::from(!p.seek_acceleration_off),
        set: |p, v| p.seek_acceleration_off = v == 0,
    },
    UiPrefRow {
        key: "skip_back",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Choice(SECONDS),
        title: msg::settings_player_skip_back,
        detail: msg::settings_player_skip_back_detail,
        get: |p| pick(&SkipInterval::LADDER, p.skip_back_or(crate::route::skip_interval())),
        set: |p, v| p.skip_back = Some(at(&SkipInterval::LADDER, v)),
    },
    UiPrefRow {
        key: "resume_rewind",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Choice(&[msg::settings_player_none, msg::settings_player_seconds_5, msg::settings_player_seconds_10,
            msg::settings_player_seconds_15, msg::settings_player_seconds_20, msg::settings_player_seconds_30]),
        title: msg::settings_player_resume_rewind,
        detail: msg::settings_player_resume_rewind_detail,
        get: |p| pick(&ResumeRewind::LADDER, p.resume_rewind),
        set: |p, v| p.resume_rewind = at(&ResumeRewind::LADDER, v),
    },
    UiPrefRow {
        key: "watched_threshold",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Choice(&[msg::settings_player_watched_threshold_server, msg::settings_player_watched_threshold_p80,
            msg::settings_player_watched_threshold_p85, msg::settings_player_watched_threshold_p90,
            msg::settings_player_watched_threshold_p95, msg::settings_player_watched_threshold_p100]),
        title: msg::settings_player_watched_threshold,
        detail: msg::settings_player_watched_threshold_detail,
        get: |p| pick(&WatchedThreshold::LADDER, p.watched_threshold),
        set: |p, v| p.watched_threshold = at(&WatchedThreshold::LADDER, v),
    },
    UiPrefRow {
        key: "next_up_trigger",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Choice(&[msg::settings_player_next_up_trigger_default, msg::settings_player_next_up_trigger_time,
            msg::settings_player_next_up_trigger_last_20, msg::settings_player_next_up_trigger_last_30]),
        title: msg::settings_player_next_up_trigger,
        detail: msg::settings_player_next_up_trigger_detail,
        get: |p| pick(&NextUpTrigger::LADDER, p.next_up_trigger),
        set: |p, v| p.next_up_trigger = at(&NextUpTrigger::LADDER, v),
    },
    UiPrefRow {
        key: "trickplay",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Toggle,
        title: msg::settings_player_trickplay,
        detail: msg::settings_player_trickplay_detail,
        get: |p| u8::from(!p.trickplay_off),
        set: |p, v| p.trickplay_off = v == 0,
    },
    UiPrefRow {
        key: "max_audio_channels",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Choice(&[msg::settings_player_channels_auto, msg::settings_player_channels_c71,
            msg::settings_player_channels_c51, msg::settings_player_channels_c20, msg::settings_player_channels_c10]),
        title: msg::settings_player_max_audio_channels,
        detail: msg::settings_player_max_audio_channels_detail,
        get: |p| pick(&AudioChannels::LADDER, p.max_audio_channels),
        set: |p, v| p.max_audio_channels = at(&AudioChannels::LADDER, v),
    },
    UiPrefRow {
        key: "transcode_audio_channels",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Choice(&[msg::settings_player_channels_auto_transcode, msg::settings_player_channels_c71,
            msg::settings_player_channels_c51, msg::settings_player_channels_c20, msg::settings_player_channels_c10]),
        title: msg::settings_player_transcode_audio_channels,
        detail: msg::settings_player_transcode_audio_channels_detail,
        get: |p| pick(&AudioChannels::LADDER, p.transcode_audio_channels),
        set: |p, v| p.transcode_audio_channels = at(&AudioChannels::LADDER, v),
    },
    UiPrefRow {
        key: "vbr_audio",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Toggle,
        title: msg::settings_player_vbr_audio,
        detail: msg::settings_player_vbr_audio_detail,
        get: |p| u8::from(p.vbr_audio_off),
        set: |p, v| p.vbr_audio_off = v != 0,
    },
    UiPrefRow {
        key: "intro_segment",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Choice(SEGMENT),
        title: msg::settings_player_intro_segment,
        detail: msg::settings_player_segment_detail,
        get: |p| pick(&SegmentAction::LADDER, p.intro_segment),
        set: |p, v| p.intro_segment = at(&SegmentAction::LADDER, v),
    },
    UiPrefRow {
        key: "credits_segment",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Choice(SEGMENT),
        title: msg::settings_player_credits_segment,
        detail: msg::settings_player_segment_detail,
        get: |p| pick(&SegmentAction::LADDER, p.credits_segment),
        set: |p, v| p.credits_segment = at(&SegmentAction::LADDER, v),
    },
    UiPrefRow {
        key: "recap_segment",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Choice(SEGMENT),
        title: msg::settings_player_recap_segment,
        detail: msg::settings_player_segment_detail,
        get: |p| pick(&SegmentAction::LADDER, p.recap_segment.0),
        set: |p, v| p.recap_segment = UnofferedSegment(SegmentAction::LADDER.get(v as usize).copied().unwrap_or(SegmentAction::None)),
    },
    UiPrefRow {
        key: "preview_segment",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Choice(SEGMENT),
        title: msg::settings_player_preview_segment,
        detail: msg::settings_player_segment_detail,
        get: |p| pick(&SegmentAction::LADDER, p.preview_segment.0),
        set: |p, v| p.preview_segment = UnofferedSegment(SegmentAction::LADDER.get(v as usize).copied().unwrap_or(SegmentAction::None)),
    },
    UiPrefRow {
        key: "transcode_audio_codec",
        category: SettingsCategory::Player,
        kind: UiPrefKind::Choice(&[msg::settings_player_codec_auto, msg::settings_player_codec_prefer_ac3,
            msg::settings_player_codec_prefer_aac, msg::settings_player_codec_force_eac3, msg::settings_player_codec_force_ac3,
            msg::settings_player_codec_force_aac]),
        title: msg::settings_player_transcode_audio_codec,
        detail: msg::settings_player_transcode_audio_codec_detail,
        get: |p| pick(&TranscodeAudioCodec::LADDER, p.transcode_audio_codec),
        set: |p, v| p.transcode_audio_codec = at(&TranscodeAudioCodec::LADDER, v),
    },
    UiPrefRow {
        key: "focus_first_item",
        category: SettingsCategory::Controls,
        kind: UiPrefKind::Toggle,
        title: msg::settings_player_focus_first_item,
        detail: msg::settings_player_focus_first_item_detail,
        get: |p| u8::from(!p.focus_first_item_off),
        set: |p, v| p.focus_first_item_off = v == 0,
    },
    // ---- end of the player-settings slice ----
];

// ---- player-settings slice: the option lists and ladder helpers its rows share ----
/// `SkipInterval::LADDER`'s labels.
const SECONDS: &[fn() -> &'static str] = &[msg::settings_player_seconds_5, msg::settings_player_seconds_10,
    msg::settings_player_seconds_15, msg::settings_player_seconds_20, msg::settings_player_seconds_30, msg::settings_player_seconds_60];
/// `SegmentAction::LADDER`'s labels.
const SEGMENT: &[fn() -> &'static str] = &[msg::settings_player_segment_none, msg::settings_player_segment_ask,
    msg::settings_player_segment_skip];
/// `v`'s position on `ladder` (its first option when absent, which no ladder here allows).
fn pick<T: PartialEq>(ladder: &[T], v: T) -> u8 {
    ladder.iter().position(|o| *o == v).unwrap_or(0) as u8
}
/// Option `i` of `ladder`, the type's default past its end.
fn at<T: Copy + Default>(ladder: &[T], i: u8) -> T {
    ladder.get(i as usize).copied().unwrap_or_default()
}
// ---- end of the player-settings slice ----

/// The production row named `key`.
pub(crate) fn row(key: &str) -> Option<&'static UiPrefRow> {
    UI_PREF_ROWS.iter().find(|r| r.key == key)
}

/// `table`'s rows for `category`, with each row's position in `table` (its focus key's offset).
pub(crate) fn rows_in(table: &'static [UiPrefRow], category: SettingsCategory) -> impl Iterator<Item = (usize, &'static UiPrefRow)> {
    table.iter().enumerate().filter(move |(_, r)| r.category == category)
}

impl UiPrefRow {
    pub(crate) fn choice(&self) -> Option<&'static [fn() -> &'static str]> {
        match self.kind {
            UiPrefKind::Choice(options) => Some(options),
            UiPrefKind::Toggle => None,
        }
    }

    /// What activating the row does: open its picker, or flip it in place.
    pub(crate) fn activation(&self) -> RowKind<SettingsPage> {
        match self.kind {
            UiPrefKind::Choice(_) => RowKind::Nav(SettingsPage::Picker(PickerKind::Ui(self.key))),
            UiPrefKind::Toggle => RowKind::Toggle,
        }
    }

    /// The row as a category page draws it over `prefs`: a Choice reads out its option, a Toggle
    /// is a switch.
    pub(crate) fn table_row(&self, prefs: &UiPrefs) -> Row {
        let value = (self.get)(prefs);
        let row = Row::new((self.title)()).detail((self.detail)());
        match self.kind {
            UiPrefKind::Choice(options) => row.value(options.get(value as usize).map_or("", |label| label())),
            UiPrefKind::Toggle => row.toggle(value != 0),
        }
    }
}

/// A Toggle row's write in flight: the page shows the flipped value until the receipt lands, then
/// whatever the session holds (the new value once durable, the old one after a failure).
#[derive(Default)]
pub(crate) struct UiWrite {
    pending: Option<(&'static str, u8, Receiver<bool>)>,
}

impl UiWrite {
    /// Flip `row` over `prefs` and answer the write to send.
    pub(crate) fn toggle(&mut self, row: &'static UiPrefRow, prefs: &UiPrefs) -> PreferenceCmd {
        let value = u8::from((row.get)(&self.shown(prefs, row)) == 0);
        let (reply, receipt) = mpsc::channel();
        self.pending = Some((row.key, value, receipt));
        PreferenceCmd::Ui { key: row.key, value, reply }
    }

    /// `prefs` with the pending value of `row` applied.
    pub(crate) fn shown(&self, prefs: &UiPrefs, row: &UiPrefRow) -> UiPrefs {
        let mut shown = prefs.clone();
        if let Some((key, value, _)) = &self.pending {
            if *key == row.key {
                (row.set)(&mut shown, *value);
            }
        }
        shown
    }

    /// Did the pending write's receipt land (or its sender go away) since the last poll?
    pub(crate) fn poll(&mut self) -> bool {
        let landed = self.pending.as_ref()
            .is_some_and(|(_, _, receipt)| !matches!(receipt.try_recv(), Err(mpsc::TryRecvError::Empty)));
        if landed {
            self.pending = None;
        }
        landed
    }

    /// The pending write's key and value, for a page's logical state.
    pub(crate) fn pending(&self) -> Option<(&'static str, u8)> {
        self.pending.as_ref().map(|(key, value, _)| (*key, *value))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A table with a Toggle beside a Choice, for the pages' Toggle path on a page of its own (the
    /// Details page lists no shipped row). It edits the time format, so it needs no field of its own.
    pub(crate) static TEST_ROWS: &[UiPrefRow] = &[
        UiPrefRow {
            key: "time_format",
            category: SettingsCategory::Display,
            kind: UiPrefKind::Choice(&[msg::settings_time_format_h24, msg::settings_time_format_h12, msg::settings_time_format_none]),
            title: msg::settings_time_format,
            detail: msg::settings_time_format_detail,
            get: |p| TimeFormat::LADDER.iter().position(|f| *f == p.time_format).unwrap_or(0) as u8,
            set: |p, v| p.time_format = TimeFormat::LADDER.get(v as usize).copied().unwrap_or_default(),
        },
        UiPrefRow {
            key: "test_clock_hidden",
            category: SettingsCategory::Details,
            kind: UiPrefKind::Toggle,
            title: msg::settings_time_format_none,
            detail: msg::settings_time_format_detail,
            get: |p| u8::from(p.time_format == TimeFormat::None),
            set: |p, v| p.time_format = if v != 0 { TimeFormat::None } else { TimeFormat::H24 },
        },
    ];

    #[test]
    fn every_key_is_unique_and_every_choice_round_trips() {
        for (i, r) in UI_PREF_ROWS.iter().enumerate() {
            assert!(UI_PREF_ROWS.iter().skip(i + 1).all(|o| o.key != r.key), "{} is listed twice", r.key);
            assert!(r.key.bytes().all(|b| b.is_ascii_lowercase() || b == b'_'), "{}: a key is snake_case", r.key);
            let n = r.choice().map_or(2, |o| o.len());
            for v in 0..n as u8 {
                let mut p = UiPrefs::default();
                (r.set)(&mut p, v);
                assert_eq!((r.get)(&p), v, "{} value {v}", r.key);
            }
            assert!(((r.get)(&UiPrefs::default()) as usize) < n, "{}: the default is one of the options", r.key);
        }
    }

    #[test]
    fn the_time_format_row_reads_out_its_option_and_opens_its_picker() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let r = row("time_format").expect("the time format row");
        assert_eq!(r.category, SettingsCategory::Display);
        assert_eq!(r.activation(), RowKind::Nav(SettingsPage::Picker(PickerKind::Ui("time_format"))));
        let mut p = UiPrefs::default();
        assert_eq!(r.table_row(&p).value.as_deref(), Some("24-hour"));
        p.time_format = TimeFormat::None;
        assert_eq!(r.table_row(&p).value.as_deref(), Some("Hide"));
        assert_eq!(r.table_row(&p).label, "Time format");
    }

    #[test]
    fn a_toggle_shows_its_flip_until_the_receipt_lands() {
        let toggle = &TEST_ROWS[1];
        let prefs = UiPrefs::default();
        let mut write = UiWrite::default();
        assert_eq!(toggle.table_row(&write.shown(&prefs, toggle)).toggle, Some(false));
        let PreferenceCmd::Ui { key, value, reply } = write.toggle(toggle, &prefs) else { panic!("a Ui write") };
        assert_eq!((key, value), ("test_clock_hidden", 1));
        assert_eq!(toggle.table_row(&write.shown(&prefs, toggle)).toggle, Some(true), "shown flipped at once");
        assert!(!write.poll(), "nothing landed yet");
        reply.send(false).unwrap();
        assert!(write.poll());
        assert_eq!(toggle.table_row(&write.shown(&prefs, toggle)).toggle, Some(false),
            "a refused write shows the stored value again");
    }
}
