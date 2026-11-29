//! **The local UI preferences as Settings rows** - one declarative table, [`UI_PREF_ROWS`], read
//! by every category page: a row lists itself on its category's page (which the root then lists),
//! a Choice row opens the shared picker (`SettingsPage::Picker(PickerKind::Ui(key))`), and a Toggle
//! row flips in place. Both write through `PreferenceCmd::Ui`, whose executor finds the row here
//! by its key. A Page row opens a page of its own, which writes its own way (home-rows slice:
//! `screens::home_rows`). The recipe for a new setting is `catalog::session::ui_prefs`'s module doc.
//!
//! Not a screen: shared vocabulary, named through `super::` like `family`.
use std::sync::mpsc::{self, Receiver};

use crate::catalog::session::{TimeFormat, UiPrefs};
// player-settings slice
use crate::catalog::session::{AudioChannels, NextUpTrigger, ResumeRewind, SegmentAction, SkipInterval, TranscodeAudioCodec,
    UnofferedSegment, WatchedThreshold};
// subtitles-osd slice
use crate::catalog::session::{AssBottomOffset, AssFontScale, AssLetterSpacing, AssLineHeight, AssThickness, OsdFocusRestore,
    OsdLogoSize, OsdTimeDisplay, Percent, SubtitleBackground, SubtitleCustomPosition, SubtitleCustomSize};
// home-details slice
use crate::catalog::session::{HeroCount, HeroInterval, HomeInitialFocus, HomeRowsLimit, NextUpDays, OverviewLines, RichMetadata,
    ScoreVisibility, ShowDates};
// look-settings slice
use crate::catalog::session::{CardLabels, GridColumns, RailItem, SidebarFocus};
// osd-look slice
use crate::catalog::session::{OsdButtonShape, OsdButtonStyle, OsdFocusBorder, OsdGradientOpacity, OsdLayout, OsdProgressColor,
    OsdThumbColor, OsdTrackMenuOpacity, OsdUnfocusedStyle, SubtitleBorderOpacity, SubtitleBorderWidth, SubtitleEdge,
    SubtitleShadowColor, SubtitleWeight, UpNextScale, UpNextStyle};
// browse-look slice
use crate::catalog::session::ui_prefs::{BadgeStyle, CardLabelAlign, CardLabelScale, CardRatingIcon, CardRatingSource, CardSize, HeroIndicator,
    HeroVignette, SidebarAlign, SidebarCollapsed, SidebarSelected, SidebarUnselected};
// playback-look slice
use crate::catalog::session::{ForceState, PgsMode, SubtitleBurnIn, TrueHdForce};
// home-rows slice
use crate::catalog::session::ui_prefs::{RecoRowCount, TrendingCollection};
// playback-features slice
use crate::catalog::session::SegmentSource;
// theme-modes slice
use crate::catalog::session::ui_prefs::ThemeMode;
// performance-fixed slice
use crate::catalog::session::ui_prefs::{LibraryPageSize, ScrollAlignment, ScrollAnimation, ScrollPhysics, ScrollSmoothing};
// osd-features slice
use crate::catalog::session::OsdButtonsLocation;
// controls-debug slice
use crate::catalog::session::ui_prefs::{ColourAction, HudMode, HudPosition, OverlayPosition, OverlaySize};
// subtitle-features slice
use crate::catalog::session::ui_prefs::{SecondarySubtitlePosition, SecondarySubtitleSize, SubtitleShadowOpacity};
// display-misc slice
use crate::catalog::session::ui_prefs::{BackdropDim, ImageQuality, QualityOverride, ScreensaverDelay, ScreensaverStyle, TimeSource,
    TimezoneOffset};
// display-look slice
use crate::catalog::session::ui_prefs::{ButtonStyle, FocusBorderStyle, IconStyle, IconVariant, LoaderStyle, TextScale};
// sidebar-features slice
use crate::catalog::session::ui_prefs::{ActionTooltips, LogoSettings, SidebarBackButton, SidebarExpanded, SidebarLayout, SidebarLogoColor,
    SidebarMode};
// details-features slice
use crate::catalog::session::ui_prefs::{DetailsLayout, EpisodeLayout, TitleStyle};
// playback-tech slice
use crate::catalog::session::ui_prefs::HdrTextColor;
// profiles-library slice
use crate::catalog::session::ui_prefs::{AlphaPosition, LoginLayout};
// home-layouts slice
use crate::catalog::session::ui_prefs::{HeroStyle, MediaRowsLayout};
// library-modes slice
use crate::catalog::session::ui_prefs::{BannerColumns, LibraryThumbs, LibraryView, SmallPosterColumns, ThumbColumns};
use super::family::HomeRowsList;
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
    /// home-rows slice: a door onto a page of its own (a list the server supplies), reading out
    /// `value` of the preferences; `true` when that text is the server's (a collection's name).
    /// Its `get` and `set` reach only what an option index can name (`uiprefs=`).
    Page { page: SettingsPage, value: fn(&UiPrefs) -> (String, bool) },
    /// library-modes slice: a press that does one thing (Regenerate Thumbnails), reading out what
    /// it does; it writes through the Toggle's path, its `set` ignoring the value.
    Action(fn() -> &'static str),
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

// ---- home-details slice: row builders for the Home and Details rows below. `switch` is a
// Toggle over a bool (`!field` for a setting stored as its opposite), `choice` a Choice over an
// enum's `LADDER`, `number` one over a numeric ladder's.
macro_rules! switch {
    ($key:literal, $cat:ident, $title:path, $detail:path, !$field:ident) => {
        UiPrefRow { key: $key, category: SettingsCategory::$cat, kind: UiPrefKind::Toggle, title: $title, detail: $detail,
            get: |p| u8::from(!p.$field), set: |p, v| p.$field = v == 0 }
    };
    ($key:literal, $cat:ident, $title:path, $detail:path, $field:ident) => {
        UiPrefRow { key: $key, category: SettingsCategory::$cat, kind: UiPrefKind::Toggle, title: $title, detail: $detail,
            get: |p| u8::from(p.$field), set: |p, v| p.$field = v != 0 }
    };
}
macro_rules! choice {
    ($key:literal, $cat:ident, $title:path, $detail:path, $field:ident: $ty:ident, [$($label:expr),+ $(,)?]) => {
        UiPrefRow { key: $key, category: SettingsCategory::$cat, kind: UiPrefKind::Choice(&[$($label),+]), title: $title,
            detail: $detail, get: |p| $ty::LADDER.iter().position(|x| *x == p.$field).unwrap_or(0) as u8,
            set: |p, v| p.$field = $ty::LADDER.get(v as usize).copied().unwrap_or_default() }
    };
}
macro_rules! number {
    ($key:literal, $cat:ident, $title:path, $detail:path, $field:ident: $ty:ident, [$($label:expr),+ $(,)?]) => {
        UiPrefRow { key: $key, category: SettingsCategory::$cat, kind: UiPrefKind::Choice(&[$($label),+]), title: $title,
            detail: $detail, get: |p| $ty::LADDER.iter().position(|x| *x == p.$field.0).unwrap_or(0) as u8,
            set: |p, v| p.$field = $ty::LADDER.get(v as usize).map_or_else($ty::default, |&n| $ty(n)) }
    };
}
// look-settings slice: a rail item's place in Sidebar Order, `SidebarOrder::choice`'s numbering.
macro_rules! rail_place {
    ($key:literal, $item:ident, $title:path, $options:ident) => {
        UiPrefRow { key: $key, category: SettingsCategory::Sidebar, kind: UiPrefKind::Choice($options), title: $title,
            detail: msg::settings_look_place_detail, get: |p| p.sidebar_order.choice(RailItem::$item),
            set: |p, v| p.sidebar_order.choose(RailItem::$item, v) }
    };
}

// subtitles-osd slice: `number` over a label list shared by several rows.
macro_rules! numbers {
    ($key:literal, $labels:expr, $cat:ident, $title:path, $detail:path, $field:ident: $ty:ident) => {
        UiPrefRow { key: $key, category: SettingsCategory::$cat, kind: UiPrefKind::Choice($labels), title: $title,
            detail: $detail, get: |p| $ty::LADDER.iter().position(|x| *x == p.$field.0).unwrap_or(0) as u8,
            set: |p, v| p.$field = $ty::LADDER.get(v as usize).map_or_else($ty::default, |&n| $ty(n)) }
    };
}

// controls-debug slice: a colour button's action picker over the shared action list.
macro_rules! colour_row {
    ($key:literal, $title:path, $detail:path, $field:ident) => {
        UiPrefRow { key: $key, category: SettingsCategory::Controls, kind: UiPrefKind::Choice(COLOUR_ACTIONS), title: $title,
            detail: $detail, get: |p| pick(&ColourAction::LADDER, p.$field), set: |p, v| p.$field = at(&ColourAction::LADDER, v) }
    };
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
// ---- home-details slice: Litefin's Home tab, then its Details Page tab, each in Litefin's order
choice!("home_initial_focus", Home, msg::settings_home_initial_focus, msg::settings_home_initial_focus_detail,
    home_initial_focus: HomeInitialFocus, [msg::settings_home_initial_focus_first_row, msg::settings_home_initial_focus_carousel]),
number!("home_rows_limit", Home, msg::settings_home_rows_limit, msg::settings_home_rows_limit_detail, home_rows_limit: HomeRowsLimit, [
    msg::settings_home_rows_limit_n8, msg::settings_home_rows_limit_n10, msg::settings_home_rows_limit_n12,
    msg::settings_home_rows_limit_n15, msg::settings_home_rows_limit_n20, msg::settings_home_rows_limit_n25,
    msg::settings_home_rows_limit_n30, msg::settings_home_rows_limit_n50, msg::settings_home_rows_limit_n100,
    msg::settings_home_rows_limit_n200]),
switch!("prefer_episode_images", Home, msg::settings_home_prefer_episode_images, msg::settings_home_prefer_episode_images_detail,
    prefer_episode_images),
number!("next_up_days", Home, msg::settings_home_next_up_days, msg::settings_home_next_up_days_detail, next_up_days: NextUpDays, [
    msg::settings_home_next_up_days_d0, msg::settings_home_next_up_days_d1, msg::settings_home_next_up_days_d2,
    msg::settings_home_next_up_days_d3, msg::settings_home_next_up_days_d4, msg::settings_home_next_up_days_d5,
    msg::settings_home_next_up_days_d6, msg::settings_home_next_up_days_d7, msg::settings_home_next_up_days_d14,
    msg::settings_home_next_up_days_d21, msg::settings_home_next_up_days_d28, msg::settings_home_next_up_days_d30,
    msg::settings_home_next_up_days_d60, msg::settings_home_next_up_days_d90, msg::settings_home_next_up_days_d180,
    msg::settings_home_next_up_days_d365]),
switch!("hide_library_labels", Home, msg::settings_home_hide_library_labels, msg::settings_home_hide_library_labels_detail,
    hide_library_labels),
switch!("hero_carousel", Home, msg::settings_home_hero_carousel, msg::settings_home_hero_carousel_detail, !hero_carousel_off),
number!("hero_interval", Home, msg::settings_home_hero_interval, msg::settings_home_hero_interval_detail, hero_interval: HeroInterval, [
    msg::settings_home_hero_interval_s2, msg::settings_home_hero_interval_s4, msg::settings_home_hero_interval_s5,
    msg::settings_home_hero_interval_s8, msg::settings_home_hero_interval_s10, msg::settings_home_hero_interval_s15,
    msg::settings_home_hero_interval_s20, msg::settings_home_hero_interval_s25, msg::settings_home_hero_interval_s30,
    msg::settings_home_hero_interval_s40, msg::settings_home_hero_interval_s60]),
// Litefin labels the counts with the bare number.
number!("hero_count", Home, msg::settings_home_hero_count, msg::settings_home_hero_count_detail, hero_count: HeroCount, [
    || "1", || "2", || "3", || "4", || "5", || "6", || "7", || "8", || "9", || "10", || "12", || "15", || "20", || "25", || "30"]),
switch!("hero_ignore_watched", Home, msg::settings_home_hero_ignore_watched, msg::settings_home_hero_ignore_watched_detail,
    hero_ignore_watched),
switch!("hero_text_titles", Home, msg::settings_home_hero_text_titles, msg::settings_home_hero_text_titles_detail, hero_text_titles),
choice!("score_visibility", Details, msg::settings_details_score, msg::settings_details_score_detail, score_visibility: ScoreVisibility,
    [msg::settings_details_score_all, msg::settings_details_score_mystery, msg::settings_details_score_watched]),
number!("overview_lines", Details, msg::settings_details_overview_lines, msg::settings_details_overview_lines_detail,
    overview_lines: OverviewLines, [
    msg::settings_details_overview_lines_l2, msg::settings_details_overview_lines_l3, msg::settings_details_overview_lines_l4,
    msg::settings_details_overview_lines_l5, msg::settings_details_overview_lines_l6, msg::settings_details_overview_lines_l7,
    msg::settings_details_overview_lines_l8, msg::settings_details_overview_lines_l10, msg::settings_details_overview_lines_l12,
    msg::settings_details_overview_lines_l0]),
switch!("always_show_more", Details, msg::settings_details_always_show_more, msg::settings_details_always_show_more_detail,
    always_show_more),
switch!("hide_original_title", Details, msg::settings_details_hide_original_title, msg::settings_details_hide_original_title_detail,
    hide_original_title),
switch!("episode_accent", Details, msg::settings_details_episode_accent, msg::settings_details_episode_accent_detail,
    !episode_info_plain),
choice!("show_dates", Details, msg::settings_details_show_dates, msg::settings_details_show_dates_detail, show_dates: ShowDates, [
    msg::settings_details_show_dates_none, msg::settings_details_show_dates_both, msg::settings_details_show_dates_added,
    msg::settings_details_show_dates_aired]),
switch!("dates_include_year", Details, msg::settings_details_dates_year, msg::settings_details_dates_year_detail, dates_include_year),
switch!("technical_details", Details, msg::settings_details_technical, msg::settings_details_technical_detail, !hide_technical_details),
choice!("rich_metadata", Details, msg::settings_details_rich_metadata, msg::settings_details_rich_metadata_detail,
    rich_metadata: RichMetadata, [
    msg::settings_details_rich_metadata_all, msg::settings_details_rich_metadata_gsw, msg::settings_details_rich_metadata_gw,
    msg::settings_details_rich_metadata_genres, msg::settings_details_rich_metadata_none]),
switch!("hide_cast", Details, msg::settings_details_hide_cast, msg::settings_details_hide_cast_detail, hide_cast),
switch!("hide_similar", Details, msg::settings_details_hide_similar, msg::settings_details_hide_similar_detail, hide_similar),
// ---- end home-details slice
// ---- look-settings slice: Litefin's Layout tab, then its Sidebar tab, each in Litefin's order
number!("grid_columns", Layout, msg::settings_look_grid_columns, msg::settings_look_grid_columns_detail, grid_columns: GridColumns,
    [|| "4", || "5", || "6", || "7"]),
switch!("swap_episode_titles", Layout, msg::settings_look_swap_episode_titles, msg::settings_look_swap_episode_titles_detail,
    swap_episode_titles),
choice!("card_labels", Layout, msg::settings_look_card_labels, msg::settings_look_card_labels_detail, card_labels: CardLabels, [
    msg::settings_look_card_labels_title_and_subtitle, msg::settings_look_card_labels_title_only,
    msg::settings_look_card_labels_title_two_lines, msg::settings_look_card_labels_hidden]),
switch!("loop_text", Layout, msg::settings_look_loop_text, msg::settings_look_loop_text_detail, !loop_text_off),
switch!("hide_episode_counts", Layout, msg::settings_look_hide_episode_counts, msg::settings_look_hide_episode_counts_detail,
    hide_episode_counts),
switch!("hide_progress_bar", Layout, msg::settings_look_hide_progress_bar, msg::settings_look_hide_progress_bar_detail,
    hide_progress_bar),
switch!("episode_badges", Layout, msg::settings_look_episode_badges, msg::settings_look_episode_badges_detail, !episode_badges_off),
choice!("sidebar_focus", Sidebar, msg::settings_look_sidebar_focus, msg::settings_look_sidebar_focus_detail, sidebar_focus: SidebarFocus, [
    msg::settings_look_sidebar_focus_current_page, msg::sidebar_home, msg::sidebar_favorites, msg::sidebar_search, msg::sidebar_random,
    msg::sidebar_settings]),
rail_place!("sidebar_home", Home, msg::settings_look_place_home, PLACES),
rail_place!("sidebar_favorites", Favorites, msg::settings_look_place_favorites, PLACES_OR_HIDDEN),
rail_place!("sidebar_search", Search, msg::settings_look_place_search, PLACES_OR_HIDDEN),
rail_place!("sidebar_random", Random, msg::settings_look_place_random, PLACES_OR_HIDDEN),
rail_place!("sidebar_libraries", Libraries, msg::settings_look_place_libraries, PLACES_OR_HIDDEN),
rail_place!("sidebar_settings", Settings, msg::settings_look_place_settings, PLACES),
// ---- end look-settings slice
// ---- subtitles-osd slice: Litefin's Player OSD tab, then its Subtitles tab, each in Litefin's order
choice!("osd_focus_restore", Osd, msg::settings_osd_focus_restore, msg::settings_osd_focus_restore_detail,
    osd_focus_restore: OsdFocusRestore, [msg::settings_osd_focus_restore_always, msg::settings_osd_focus_restore_timeout,
    msg::settings_osd_focus_restore_remember, msg::settings_osd_focus_restore_seekbar]),
switch!("ok_shows_osd_only", Osd, msg::settings_osd_ok_only, msg::settings_osd_ok_only_detail, ok_shows_osd_only),
switch!("osd_hide_unfocused_progress", Osd, msg::settings_osd_hide_progress, msg::settings_osd_hide_progress_detail,
    osd_hide_unfocused_progress),
switch!("osd_hide_ends_at", Osd, msg::settings_osd_hide_ends_at, msg::settings_osd_hide_ends_at_detail, osd_hide_ends_at),
switch!("player_cursor", Osd, msg::settings_osd_cursor, msg::settings_osd_cursor_detail, !player_cursor_off),
switch!("osd_show_logo", Osd, msg::settings_osd_show_logo, msg::settings_osd_show_logo_detail, osd_show_logo),
choice!("osd_logo_size", Osd, msg::settings_osd_logo_size, msg::settings_osd_logo_size_detail, osd_logo_size: OsdLogoSize, [
    msg::settings_osd_logo_size_small, msg::settings_osd_logo_size_medium, msg::settings_osd_logo_size_large,
    msg::settings_osd_logo_size_extra_large, msg::settings_osd_logo_size_xxl]),
switch!("osd_hide_year", Osd, msg::settings_osd_hide_year, msg::settings_osd_hide_year_detail, osd_hide_year),
switch!("osd_hide_show_name", Osd, msg::settings_osd_hide_show_name, msg::settings_osd_hide_show_name_detail, osd_hide_show_name),
choice!("osd_time_display", Osd, msg::settings_osd_time_display, msg::settings_osd_time_display_detail,
    osd_time_display: OsdTimeDisplay, [msg::settings_osd_time_display_total, msg::settings_osd_time_display_remaining,
    msg::settings_osd_time_display_both]),
switch!("prefer_external_subtitles", Subtitles, msg::settings_subtitles_prefer_external,
    msg::settings_subtitles_prefer_external_detail, prefer_external_subtitles),
switch!("disable_ass_styling", Subtitles, msg::settings_subtitles_disable_ass, msg::settings_subtitles_disable_ass_detail,
    disable_ass_styling),
number!("subtitle_custom_size", Subtitles, msg::settings_subtitles_custom_size, msg::settings_subtitles_custom_size_detail,
    subtitle_custom_size: SubtitleCustomSize, [msg::settings_subtitles_off, || "1%", || "2%", || "3%", || "4%", || "5%",
    || "6%", || "7%", || "8%", || "9%", || "10%", || "11%", || "12%", || "13%", || "14%", || "15%", || "16%", || "17%",
    || "18%", || "19%", || "20%"]),
number!("subtitle_custom_position", Subtitles, msg::settings_subtitles_custom_position,
    msg::settings_subtitles_custom_position_detail, subtitle_custom_position: SubtitleCustomPosition,
    [msg::settings_subtitles_off, || "0%", || "5%", || "10%", || "15%", || "20%", || "25%", || "30%", || "35%", || "40%",
    || "45%", || "50%", || "55%", || "60%", || "65%", || "70%", || "75%", || "80%", || "85%", || "90%", || "95%", || "100%"]),
switch!("subtitle_override_colors", Subtitles, msg::settings_subtitles_override_colors,
    msg::settings_subtitles_override_colors_detail, !subtitle_keep_colors),
numbers!("subtitle_text_opacity", PERCENT, Subtitles, msg::settings_subtitles_text_opacity, msg::settings_subtitles_text_opacity_detail,
    subtitle_text_opacity: Percent),
numbers!("subtitle_pgs_opacity", PERCENT, Subtitles, msg::settings_subtitles_pgs_opacity, msg::settings_subtitles_pgs_opacity_detail,
    subtitle_pgs_opacity: Percent),
choice!("subtitle_background", Subtitles, msg::settings_subtitles_background, msg::settings_subtitles_background_detail,
    subtitle_background: SubtitleBackground, [msg::settings_subtitles_color_none, msg::settings_subtitles_color_white,
    msg::settings_subtitles_color_light_grey, msg::settings_subtitles_color_dark_grey, msg::settings_subtitles_color_black,
    msg::settings_subtitles_color_yellow, msg::settings_subtitles_color_cyan, msg::settings_subtitles_color_blue]),
numbers!("subtitle_background_opacity", PERCENT, Subtitles, msg::settings_subtitles_background_opacity,
    msg::settings_subtitles_background_opacity_detail, subtitle_background_opacity: Percent),
switch!("ass_overrides", Subtitles, msg::settings_subtitles_ass_overrides, msg::settings_subtitles_ass_overrides_detail,
    ass_overrides),
switch!("ass_override_fonts", Subtitles, msg::settings_subtitles_ass_fonts, msg::settings_subtitles_ass_fonts_detail,
    ass_override_fonts),
number!("ass_font_scale", Subtitles, msg::settings_subtitles_ass_font_scale, msg::settings_subtitles_ass_font_scale_detail,
    ass_font_scale: AssFontScale, [|| "0.5x", || "0.6x", || "0.7x", || "0.8x", || "0.9x", || "1.0x", || "1.1x", || "1.2x",
    || "1.3x", || "1.4x", || "1.5x", || "1.6x", || "1.7x", || "1.8x", || "1.9x", || "2.0x", || "2.1x", || "2.2x", || "2.3x",
    || "2.4x", || "2.5x", || "2.6x", || "2.7x", || "2.8x", || "2.9x", || "3.0x"]),
number!("ass_bottom_offset", Subtitles, msg::settings_subtitles_ass_offset, msg::settings_subtitles_ass_offset_detail,
    ass_bottom_offset: AssBottomOffset, [|| "-100 px", || "-75 px", || "-50 px", || "-25 px", || "0 px", || "25 px",
    || "50 px", || "75 px", || "100 px", || "125 px", || "150 px", || "175 px", || "200 px", || "225 px", || "250 px",
    || "275 px", || "300 px", || "325 px", || "350 px", || "375 px", || "400 px", || "425 px", || "450 px", || "475 px",
    || "500 px", || "525 px", || "550 px", || "575 px", || "600 px", || "625 px", || "650 px", || "675 px", || "700 px",
    || "725 px", || "750 px"]),
switch!("ass_override_outline_shadow", Subtitles, msg::settings_subtitles_ass_outline_shadow,
    msg::settings_subtitles_ass_outline_shadow_detail, ass_override_outline_shadow),
numbers!("ass_outline", THICKNESS, Subtitles, msg::settings_subtitles_ass_outline, msg::settings_subtitles_ass_outline_detail,
    ass_outline: AssThickness),
numbers!("ass_shadow", THICKNESS, Subtitles, msg::settings_subtitles_ass_shadow, msg::settings_subtitles_ass_shadow_detail,
    ass_shadow: AssThickness),
number!("ass_line_height", Subtitles, msg::settings_subtitles_ass_line_height, msg::settings_subtitles_ass_line_height_detail,
    ass_line_height: AssLineHeight, [|| "-50 px", || "-45 px", || "-40 px", || "-35 px", || "-30 px", || "-25 px",
    || "-20 px", || "-15 px", || "-10 px", || "-5 px", || "0 px", || "5 px", || "10 px", || "15 px", || "20 px", || "25 px",
    || "30 px", || "35 px", || "40 px", || "45 px", || "50 px"]),
number!("ass_letter_spacing", Subtitles, msg::settings_subtitles_ass_letter_spacing,
    msg::settings_subtitles_ass_letter_spacing_detail, ass_letter_spacing: AssLetterSpacing, [|| "-20 px", || "-18 px",
    || "-16 px", || "-14 px", || "-12 px", || "-10 px", || "-8 px", || "-6 px", || "-4 px", || "-2 px", || "0 px", || "2 px",
    || "4 px", || "6 px", || "8 px", || "10 px", || "12 px", || "14 px", || "16 px", || "18 px", || "20 px", || "22 px",
    || "24 px", || "26 px", || "28 px", || "30 px", || "32 px", || "34 px", || "36 px", || "38 px", || "40 px"]),
// ---- end subtitles-osd slice
// ---- seerr-discover slice: Litefin's Details-page Seerr rows, listed while Seerr is connected (`SEERR_ROWS`)
switch!("seerr_recommendations", Details, msg::settings_details_seerr_recommendations,
    msg::settings_details_seerr_recommendations_detail, !seerr_recommendations_off),
switch!("watch_providers", Details, msg::settings_details_watch_providers, msg::settings_details_watch_providers_detail,
    watch_providers),
UiPrefRow {
    key: "watch_region",
    category: SettingsCategory::Details,
    kind: UiPrefKind::Choice(REGIONS),
    title: msg::settings_details_watch_region,
    detail: msg::settings_details_watch_region_detail,
    get: |p| crate::catalog::session::ui_prefs::WATCH_REGIONS.iter().position(|r| *r == p.watch_region()).unwrap_or(0) as u8,
    // The TV's own country is stored as no choice, so it keeps following the locale.
    set: |p, v| {
        let code = crate::catalog::session::ui_prefs::WATCH_REGIONS.get(v as usize).copied();
        let own = crate::catalog::session::ui_prefs::locale_region(nj_platform::i18n::current().format_locale());
        p.watch_region = code.filter(|c| *c != own).map(str::to_owned);
    },
},
// ---- end seerr-discover slice
// ---- osd-look slice: Litefin's Player OSD look rows, then its Subtitles look rows; each page
// lists them among its rows in Litefin's order (`LITEFIN_ORDER`)
choice!("osd_layout", Osd, msg::settings_osd_layout, msg::settings_osd_layout_detail, osd_layout: OsdLayout,
    [msg::settings_osd_layout_left, msg::settings_osd_layout_centered]),
numbers!("osd_gradient_opacity", PERCENT, Osd, msg::settings_osd_gradient, msg::settings_osd_gradient_detail,
    osd_gradient_opacity: OsdGradientOpacity),
numbers!("osd_track_menu_opacity", PERCENT, Osd, msg::settings_osd_track_menu, msg::settings_osd_track_menu_detail,
    osd_track_menu_opacity: OsdTrackMenuOpacity),
choice!("osd_button_style", Osd, msg::settings_osd_button_style, msg::settings_osd_button_style_detail,
    osd_button_style: OsdButtonStyle, [msg::settings_osd_button_style_follow_global, msg::settings_osd_button_style_theme_default,
    msg::settings_osd_button_style_theme_inverted, msg::settings_osd_button_style_mono_bw, msg::settings_osd_button_style_mono_wb,
    msg::settings_osd_button_style_white_accent, msg::settings_osd_button_style_black_accent,
    msg::settings_osd_button_style_accent_white, msg::settings_osd_button_style_accent_black]),
choice!("osd_focus_border", Osd, msg::settings_osd_focus_border, msg::settings_osd_focus_border_detail,
    osd_focus_border: OsdFocusBorder, [msg::settings_osd_button_style_follow_global, msg::settings_osd_focus_border_hidden,
    msg::settings_osd_focus_border_follow_theme, msg::settings_osd_focus_border_inverted, msg::settings_osd_ink_white,
    msg::settings_osd_ink_black]),
choice!("osd_button_shape", Osd, msg::settings_osd_button_shape, msg::settings_osd_button_shape_detail,
    osd_button_shape: OsdButtonShape, [msg::settings_osd_button_shape_circle, msg::settings_osd_button_shape_rounded_square,
    msg::settings_osd_button_shape_squircle, msg::settings_osd_button_shape_outline, msg::settings_osd_button_shape_icon_only]),
choice!("osd_unfocused_style", Osd, msg::settings_osd_unfocused, msg::settings_osd_unfocused_detail,
    osd_unfocused_style: OsdUnfocusedStyle, [msg::settings_osd_button_shape_icon_only, msg::settings_osd_button_shape_outline,
    msg::settings_osd_unfocused_semi_transparent]),
choice!("osd_thumb_color", Osd, msg::settings_osd_thumb, msg::settings_osd_thumb_detail, osd_thumb_color: OsdThumbColor,
    [msg::settings_osd_ink_white, msg::settings_osd_ink_black, msg::settings_osd_ink_accent, msg::settings_osd_ink_inverted]),
choice!("osd_progress_color", Osd, msg::settings_osd_progress, msg::settings_osd_progress_detail,
    osd_progress_color: OsdProgressColor,
    [msg::settings_osd_ink_accent, msg::settings_osd_ink_white, msg::settings_osd_ink_black, msg::settings_osd_ink_inverted]),
choice!("up_next_style", Osd, msg::settings_osd_up_next_style, msg::settings_osd_up_next_style_detail, up_next_style: UpNextStyle,
    [msg::settings_osd_up_next_style_normal, msg::settings_osd_up_next_style_no_image]),
number!("up_next_scale", Osd, msg::settings_osd_up_next_scale, msg::settings_osd_up_next_scale_detail, up_next_scale: UpNextScale,
    [|| "1.0x", || "1.25x", || "1.5x"]),
switch!("subtitle_osd_dodging", Subtitles, msg::settings_subtitles_osd_dodging, msg::settings_subtitles_osd_dodging_detail,
    !subtitle_osd_dodging_off),
choice!("subtitle_weight", Subtitles, msg::settings_subtitles_weight, msg::settings_subtitles_weight_detail,
    subtitle_weight: SubtitleWeight, [msg::settings_subtitles_weight_normal, msg::settings_subtitles_weight_bold]),
choice!("subtitle_edge", Subtitles, msg::settings_subtitles_edge, msg::settings_subtitles_edge_detail, subtitle_edge: SubtitleEdge,
    // subtitle-features slice: Litefin's five shadows beside None and Border, in its order
    [msg::settings_subtitles_color_none, msg::settings_subtitle_features_edge_uniform, msg::settings_subtitles_edge_border,
    msg::settings_subtitle_features_edge_uniform_border, msg::settings_subtitle_features_edge_drop_shadow,
    msg::settings_subtitle_features_edge_raised, msg::settings_subtitle_features_edge_depressed]),
number!("subtitle_border_width", Subtitles, msg::settings_subtitles_border_width, msg::settings_subtitles_border_width_detail,
    subtitle_border_width: SubtitleBorderWidth, [|| "1 px", || "2 px", || "3 px", || "4 px", || "5 px", || "6 px", || "7 px",
    || "8 px", || "9 px", || "10 px", || "11 px", || "12 px", || "13 px", || "14 px", || "15 px", || "16 px", || "17 px",
    || "18 px", || "19 px", || "20 px"]),
numbers!("subtitle_border_opacity", PERCENT, Subtitles, msg::settings_subtitles_border_opacity,
    msg::settings_subtitles_border_opacity_detail, subtitle_border_opacity: SubtitleBorderOpacity),
choice!("subtitle_shadow_color", Subtitles, msg::settings_subtitles_shadow_color, msg::settings_subtitles_shadow_color_detail,
    subtitle_shadow_color: SubtitleShadowColor, [msg::settings_subtitles_color_white, msg::settings_subtitles_color_light_grey,
    msg::settings_subtitles_color_dark_grey, msg::settings_subtitles_color_black, msg::settings_subtitles_color_yellow,
    msg::settings_subtitles_color_cyan, msg::settings_subtitles_color_blue, msg::settings_subtitles_color_red,
    msg::settings_subtitles_color_green, msg::settings_subtitles_color_magenta, msg::settings_subtitles_color_grey]),
// ---- end osd-look slice
// ---- browse-look slice: Litefin's card, hero and rail looks; `BROWSE_LOOK_PLACES` seats each among
// its page's rows in Litefin's order (Card Size and Card Label Scale: `seat_library_modes`).
number!("card_size", Layout, msg::settings_browse_look_card_size, msg::settings_browse_look_card_size_detail,
    card_size: CardSize, [|| "100%", || "105%", || "110%", || "115%", || "120%", || "125%", || "130%", || "135%", || "140%",
    || "145%", || "150%"]),
number!("card_label_scale", Layout, msg::settings_browse_look_card_label_scale, msg::settings_browse_look_card_label_scale_detail,
    card_label_scale: CardLabelScale, [|| "100%", || "105%", || "110%", || "115%", || "120%", || "125%", || "130%", || "135%",
    || "140%", || "145%", || "150%"]),
choice!("card_label_align", Layout, msg::settings_browse_look_card_label_align, msg::settings_browse_look_card_label_align_detail,
    card_label_align: CardLabelAlign, [msg::settings_browse_look_align_center, msg::settings_browse_look_align_start,
    msg::settings_browse_look_align_end]),
choice!("badge_style", Layout, msg::settings_browse_look_badge_style, msg::settings_browse_look_badge_style_detail,
    badge_style: BadgeStyle, [msg::settings_browse_look_badge_style_auto, msg::settings_browse_look_badge_style_tinted,
    msg::settings_browse_look_badge_style_dark]),
switch!("card_ratings", Layout, msg::settings_browse_look_card_ratings, msg::settings_browse_look_card_ratings_detail, card_ratings),
choice!("card_rating_source", Layout, msg::settings_browse_look_rating_source, msg::settings_browse_look_rating_source_detail,
    card_rating_source: CardRatingSource, [msg::settings_browse_look_rating_source_community,
    msg::settings_browse_look_rating_source_critic]),
choice!("card_rating_icon", Layout, msg::settings_browse_look_rating_icon, msg::settings_browse_look_rating_icon_detail,
    card_rating_icon: CardRatingIcon, [msg::settings_browse_look_rating_icon_star, msg::settings_browse_look_rating_icon_source,
    msg::settings_browse_look_rating_icon_none]),
switch!("quality_badges", Layout, msg::settings_browse_look_quality_badges, msg::settings_browse_look_quality_badges_detail,
    quality_badges),
switch!("season_badges", Layout, msg::settings_browse_look_season_badges, msg::settings_browse_look_season_badges_detail,
    season_badges),
switch!("favorite_badges", Layout, msg::settings_browse_look_favorite_badges, msg::settings_browse_look_favorite_badges_detail,
    favorite_badges),
number!("hero_vignette", Home, msg::settings_browse_look_hero_vignette, msg::settings_browse_look_hero_vignette_detail,
    hero_vignette: HeroVignette, [msg::settings_browse_look_transparent, || "10%", || "20%", || "30%", || "40%", || "50%",
    || "60%", || "70%", || "80%", || "90%"]),
switch!("hero_zoom", Home, msg::settings_browse_look_hero_zoom, msg::settings_browse_look_hero_zoom_detail, !hero_zoom_off),
switch!("hero_blurhash_fill", Home, msg::settings_browse_look_hero_fill, msg::settings_browse_look_hero_fill_detail,
    hero_blurhash_fill),
choice!("hero_indicator", Home, msg::settings_browse_look_hero_indicator, msg::settings_browse_look_hero_indicator_detail,
    hero_indicator: HeroIndicator, [msg::settings_browse_look_hero_indicator_dots, msg::settings_browse_look_hero_indicator_lines,
    msg::settings_browse_look_hero_indicator_progress]),
switch!("hero_indicator_animation", Home, msg::settings_browse_look_hero_animation, msg::settings_browse_look_hero_animation_detail,
    hero_indicator_animation),
choice!("sidebar_align", Sidebar, msg::settings_browse_look_sidebar_align, msg::settings_browse_look_sidebar_align_detail,
    sidebar_align: SidebarAlign, [msg::settings_browse_look_align_top, msg::settings_browse_look_align_center,
    msg::settings_browse_look_align_bottom]),
choice!("sidebar_selected", Sidebar, msg::settings_browse_look_sidebar_selected, msg::settings_browse_look_sidebar_selected_detail,
    sidebar_selected: SidebarSelected, [msg::settings_browse_look_color_white, msg::settings_browse_look_color_accent,
    msg::settings_browse_look_color_grey, msg::settings_browse_look_color_black]),
choice!("sidebar_unselected", Sidebar, msg::settings_browse_look_sidebar_unselected,
    msg::settings_browse_look_sidebar_unselected_detail, sidebar_unselected: SidebarUnselected, [
    msg::settings_browse_look_color_grey, msg::settings_browse_look_color_white, msg::settings_browse_look_color_black,
    msg::settings_browse_look_color_accent]),
choice!("sidebar_collapsed", Sidebar, msg::settings_browse_look_sidebar_collapsed, msg::settings_browse_look_sidebar_collapsed_detail,
    sidebar_collapsed: SidebarCollapsed, [msg::settings_browse_look_plate_theme, msg::settings_browse_look_color_black,
    msg::settings_browse_look_plate_semi, msg::settings_browse_look_plate_tinted, msg::settings_browse_look_transparent]),
switch!("sidebar_icon_shadows", Sidebar, msg::settings_browse_look_sidebar_shadows, msg::settings_browse_look_sidebar_shadows_detail,
    sidebar_icon_shadows),
switch!("sidebar_animation_off", Sidebar, msg::settings_browse_look_sidebar_animation,
    msg::settings_browse_look_sidebar_animation_detail, sidebar_animation_off),
// ---- end browse-look slice
// ---- playback-look slice: Litefin's Playback rows JellyRust fixed, then the Subtitles page's
// delivery rows; each page lists them at Litefin's place (`PLAYBACK_ORDER`, `LITEFIN_ORDER`)
switch!("confirm_exit_player", Player, msg::settings_playback_look_confirm_exit, msg::settings_playback_look_confirm_exit_detail,
    confirm_exit_player),
switch!("pin_subtitle_offset", Player, msg::settings_playback_look_pin_offset, msg::settings_playback_look_pin_offset_detail,
    !subtitle_offset_unpinned),
choice!("force_hevc", Player, msg::settings_playback_look_hevc, msg::settings_playback_look_force_detail, force_hevc: ForceState,
    [msg::settings_playback_look_force_auto, msg::settings_playback_look_force_enable, msg::settings_playback_look_force_disable]),
choice!("force_hdr", Player, msg::settings_playback_look_hdr, msg::settings_playback_look_hdr_detail, force_hdr: ForceState,
    [msg::settings_playback_look_force_auto, msg::settings_playback_look_force_enable, msg::settings_playback_look_force_disable]),
choice!("force_dolby_vision", Player, msg::settings_playback_look_dolby_vision, msg::settings_playback_look_dolby_vision_detail,
    force_dolby_vision: ForceState,
    [msg::settings_playback_look_force_auto, msg::settings_playback_look_force_enable, msg::settings_playback_look_force_disable]),
choice!("force_av_one", Player, msg::settings_playback_look_av1, msg::settings_playback_look_force_detail, force_av1: ForceState,
    [msg::settings_playback_look_force_auto, msg::settings_playback_look_force_enable, msg::settings_playback_look_force_disable]),
choice!("force_vp_nine", Player, msg::settings_playback_look_vp9, msg::settings_playback_look_force_detail, force_vp9: ForceState,
    [msg::settings_playback_look_force_auto, msg::settings_playback_look_force_enable, msg::settings_playback_look_force_disable]),
choice!("force_dts", Player, msg::settings_playback_look_dts, msg::settings_playback_look_force_detail, force_dts: ForceState,
    [msg::settings_playback_look_force_auto, msg::settings_playback_look_force_enable, msg::settings_playback_look_force_disable]),
choice!("force_truehd", Player, msg::settings_playback_look_truehd, msg::settings_playback_look_truehd_detail,
    force_truehd: TrueHdForce, [msg::settings_playback_look_force_auto, msg::settings_playback_look_force_disable]),
choice!("force_eac_three", Player, msg::settings_playback_look_eac3, msg::settings_playback_look_force_detail, force_eac3: ForceState,
    [msg::settings_playback_look_force_auto, msg::settings_playback_look_force_enable, msg::settings_playback_look_force_disable]),
choice!("subtitle_delivery", Subtitles, msg::settings_playback_look_subtitle_delivery, msg::settings_playback_look_subtitle_delivery_detail,
    subtitle_burn_in: SubtitleBurnIn, [msg::settings_playback_look_subtitle_delivery_client,
    msg::settings_playback_look_subtitle_delivery_complex, msg::settings_playback_look_subtitle_delivery_all]),
choice!("pgs_engine", Subtitles, msg::settings_playback_look_pgs_engine, msg::settings_playback_look_pgs_engine_detail,
    pgs_mode: PgsMode, [msg::settings_playback_look_pgs_engine_client, msg::settings_playback_look_pgs_engine_burn,
    msg::settings_playback_look_pgs_engine_disable]),
// ---- end playback-look slice
// ---- home-rows slice: Litefin's extra Home rows, in its order after Home rows limit
// (`HOME_ROWS_AFTER`). Each is off by default; the pages are `screens::home_rows`.
UiPrefRow { key: "reco_rows", category: SettingsCategory::Home, kind: UiPrefKind::Toggle, title: msg::home_rows_settings_reco,
    detail: msg::home_rows_settings_reco_detail, get: |p| u8::from(p.reco_rows),
    // Litefin's switch turns Because You Watched on when it finds no kind on
    set: |p, v| {
        p.reco_rows = v != 0;
        if p.reco_rows && !(p.because_you_watched || p.reco_actors || p.reco_directors || p.reco_studios || p.reco_genres) {
            p.because_you_watched = true;
        }
    } },
switch!("because_you_watched", Home, msg::home_rows_settings_because, msg::home_rows_settings_because_detail, because_you_watched),
switch!("reco_actors", Home, msg::home_rows_settings_actors, msg::home_rows_settings_actors_detail, reco_actors),
switch!("reco_directors", Home, msg::home_rows_settings_directors, msg::home_rows_settings_directors_detail, reco_directors),
switch!("reco_studios", Home, msg::home_rows_settings_studios, msg::home_rows_settings_studios_detail, reco_studios),
switch!("reco_genres", Home, msg::home_rows_settings_genres, msg::home_rows_settings_genres_detail, reco_genres),
number!("reco_row_count", Home, msg::home_rows_settings_per_type, msg::home_rows_settings_per_type_detail, reco_row_count: RecoRowCount,
    [|| "1", || "2", || "3"]),
UiPrefRow { key: "collection_rows", category: SettingsCategory::Home, kind: UiPrefKind::Toggle,
    title: msg::home_rows_settings_collections, detail: msg::home_rows_settings_collections_detail,
    get: |p| u8::from(p.collection_rows),
    // Litefin's switch clears both Trending choices when it goes off
    set: |p, v| {
        p.collection_rows = v != 0;
        if !p.collection_rows {
            p.trending_movies = TrendingCollection::None;
            p.trending_series = TrendingCollection::None;
        }
    } },
UiPrefRow { key: "trending_movies", category: SettingsCategory::Home,
    kind: UiPrefKind::Page { page: SettingsPage::HomeRows(HomeRowsList::TrendingMovies), value: |p| trending_readout(&p.trending_movies) },
    title: msg::home_rows_settings_trending_movies, detail: msg::home_rows_settings_trending_movies_detail,
    get: |p| trending_option(&p.trending_movies), set: |p, v| set_trending(&mut p.trending_movies, v) },
UiPrefRow { key: "trending_series", category: SettingsCategory::Home,
    kind: UiPrefKind::Page { page: SettingsPage::HomeRows(HomeRowsList::TrendingSeries), value: |p| trending_readout(&p.trending_series) },
    title: msg::home_rows_settings_trending_series, detail: msg::home_rows_settings_trending_series_detail,
    get: |p| trending_option(&p.trending_series), set: |p, v| set_trending(&mut p.trending_series, v) },
switch!("trending_collection_name", Home, msg::home_rows_settings_collection_name, msg::home_rows_settings_collection_name_detail,
    trending_collection_name),
UiPrefRow { key: "custom_collections", category: SettingsCategory::Home,
    // picked on its page, by id (`homecollections=` presets them for a shot)
    kind: UiPrefKind::Page { page: SettingsPage::HomeRows(HomeRowsList::Collections), value: |p| (match p.custom_collections.len() {
        0 => msg::home_rows_settings_none().to_string(),
        n => msg::home_rows_settings_selected(n as i64),
    }, false) },
    title: msg::home_rows_settings_additional, detail: msg::home_rows_settings_additional_detail, get: |_| 0, set: |_, _| {} },
// ---- end home-rows slice
// ---- theme-accent slice: Litefin's Theme color (its picker is the swatch grid,
// `preferences::swatches`) and Rounded corners; `DISPLAY_ORDER` places them in Litefin's order.
UiPrefRow { key: THEME_COLOR, category: SettingsCategory::Display, kind: UiPrefKind::Choice(SWATCH_NAMES),
    title: msg::settings_theme_accent_color, detail: msg::settings_theme_accent_color_detail,
    get: |p| theme_swatch(p) as u8,
    set: |p, v| p.set_theme_rgb(crate::ui::theme::SWATCHES.get(usize::from(v)).copied().filter(|_| v != 0)) },
switch!("rounded_corners", Display, msg::settings_theme_accent_rounded, msg::settings_theme_accent_rounded_detail,
    !rounded_corners_off),
// ---- end theme-accent slice
// ---- playback-features slice: Instant Playback, Prefer Direct Play Audio and Segment data source,
// each at Litefin's place on the Playback page (`PLAYBACK_ORDER`)
switch!("prewarm", Player, msg::settings_playback_features_prewarm, msg::settings_playback_features_prewarm_detail, !prewarm_off),
switch!("prefer_direct_play_audio", Player, msg::settings_playback_features_prefer_audio,
    msg::settings_playback_features_prefer_audio_detail, !prefer_dp_audio_off),
choice!("segment_source", Player, msg::settings_playback_features_segment_source, msg::settings_playback_features_segment_source_detail,
    segment_source: SegmentSource, [msg::settings_playback_features_segment_source_both,
    msg::settings_playback_features_segment_source_server, msg::settings_playback_features_segment_source_chapters]),
// ---- end playback-features slice
// ---- theme-modes slice: Litefin's Theme Mode and the two switches only some modes offer
// (`theme_mode_offers`); `DISPLAY_ORDER` places them in Litefin's order.
choice!("theme_mode", Display, msg::settings_theme_modes_mode, msg::settings_theme_modes_mode_detail, theme_mode: ThemeMode, [
    msg::settings_theme_modes_black, msg::settings_theme_modes_ambient, msg::settings_theme_modes_ember,
    msg::settings_theme_modes_sunset, msg::settings_theme_modes_nocturne, msg::settings_theme_modes_abyss,
    msg::settings_theme_modes_cyberpunk, msg::settings_theme_modes_tinted, msg::settings_theme_light_tinted_light,
    msg::settings_theme_modes_classic_dark, msg::settings_theme_light_frost, msg::settings_theme_light_paper,
    msg::settings_theme_light_classic_light]),
switch!("lighter_background", Display, msg::settings_theme_modes_lighter, msg::settings_theme_modes_lighter_detail,
    lighter_background),
switch!("signature_accent", Display, msg::settings_theme_modes_signature, msg::settings_theme_modes_signature_detail,
    signature_accent),
// ---- end theme-modes slice
// ---- connection-features slice: Litefin's Wake-on-LAN (WOL) section, the last of its Display tab,
// in its order, then its Account tab's Reverse Proxy Headers. Off and empty by default, as in
// Litefin; the pages are `screens::connection`.
switch!("wol_on_startup", Display, msg::connection_wol_startup, msg::connection_wol_startup_detail, wol_on_startup),
switch!("wol_on_timeout", Display, msg::connection_wol_timeout, msg::connection_wol_timeout_detail, wol_on_timeout),
switch!("wol_on_discovery", Display, msg::connection_wol_discovery, msg::connection_wol_discovery_detail, wol_on_discovery),
switch!("wol_extended_wait", Display, msg::connection_wol_extended, msg::connection_wol_extended_detail, wol_extended_wait),
UiPrefRow { key: "wol_mac", category: SettingsCategory::Display,
    // typed on its page (`wolmac=` presets it for a shot)
    kind: UiPrefKind::Page { page: SettingsPage::WolMac, value: |p| match p.wol_mac.as_str() {
        "" => (msg::connection_wol_mac_none().to_string(), false),
        mac => (mac.to_string(), false),
    } },
    title: msg::connection_wol_mac, detail: msg::connection_wol_mac_detail, get: |_| 0, set: |_, _| {} },
UiPrefRow { key: "proxy_headers", category: SettingsCategory::Account,
    // per server, kept with the server's record (`jf::store`), not in these preferences
    kind: UiPrefKind::Page { page: SettingsPage::ProxyHeaders, value: |_| (proxy_headers_readout(), false) },
    title: msg::connection_headers_title, detail: msg::connection_headers_detail, get: |_| 0, set: |_, _| {} },
// ---- end connection-features slice
// ---- performance-fixed slice: Litefin's Performance rows JellyRust drew as fixed behaviour, in
// Litefin's order; each "Disable ..." switch is on = disabled, Use Items API for Search on = today's
switch!("use_items_search", Performance, msg::settings_performance_fixed_items_search,
    msg::settings_performance_fixed_items_search_detail, !search_hints),
choice!("vertical_scroll", Performance, msg::settings_performance_fixed_vertical, msg::settings_performance_fixed_vertical_detail,
    vertical_scroll: ScrollAnimation, [msg::settings_performance_fixed_animation_smooth, msg::settings_performance_fixed_animation_instant]),
choice!("horizontal_scroll", Performance, msg::settings_performance_fixed_horizontal, msg::settings_performance_fixed_horizontal_detail,
    horizontal_scroll: ScrollAnimation, [msg::settings_performance_fixed_animation_smooth, msg::settings_performance_fixed_animation_instant]),
choice!("scroll_smoothing", Performance, msg::settings_performance_fixed_smoothing, msg::settings_performance_fixed_smoothing_detail,
    scroll_smoothing: ScrollSmoothing, [msg::settings_performance_fixed_smoothing_instant, msg::settings_performance_fixed_smoothing_fast,
    msg::settings_performance_fixed_smoothing_smooth, msg::settings_performance_fixed_smoothing_slower]),
choice!("scroll_physics", Performance, msg::settings_performance_fixed_physics, msg::settings_performance_fixed_physics_detail,
    scroll_physics: ScrollPhysics, [msg::settings_performance_fixed_physics_easing, msg::settings_performance_fixed_physics_spring,
    msg::settings_performance_fixed_physics_chase, msg::settings_performance_fixed_physics_rail, msg::settings_performance_fixed_physics_fling]),
choice!("scroll_alignment", Performance, msg::settings_performance_fixed_alignment, msg::settings_performance_fixed_alignment_detail,
    scroll_alignment: ScrollAlignment, [msg::settings_performance_fixed_alignment_bottom, msg::settings_performance_fixed_alignment_middle,
    msg::settings_performance_fixed_alignment_top]),
number!("library_page_size", Performance, msg::settings_performance_fixed_page_size, msg::settings_performance_fixed_page_size_detail,
    library_page_size: LibraryPageSize, [|| "25", || "50", || "60", || "75", || "100", || "150"]),
switch!("only_blurhash_backdrop", Performance, msg::settings_performance_fixed_blurhash_backdrop,
    msg::settings_performance_fixed_blurhash_backdrop_detail, only_blurhash_backdrop),
switch!("disable_blurhash", Performance, msg::settings_performance_fixed_blurhash_off, msg::settings_performance_fixed_blurhash_off_detail,
    blurhash_off),
switch!("disable_focus_restore", Performance, msg::settings_performance_fixed_focus_restore,
    msg::settings_performance_fixed_focus_restore_detail, focus_restore_off),
switch!("disable_home_cache", Performance, msg::settings_performance_fixed_home_cache, msg::settings_performance_fixed_home_cache_detail,
    home_cache_off),
switch!("disable_library_cache", Performance, msg::settings_performance_fixed_library_cache,
    msg::settings_performance_fixed_library_cache_detail, library_cache_off),
// ---- end performance-fixed slice
// ---- osd-features slice: Litefin's Player OSD buttons rows and Hover Trickplay, its Playback scrub
// rows and its Controls tab's Confirm on Exit, each at Litefin's place (`LITEFIN_ORDER`,
// `PLAYBACK_ORDER`, `OSD_FEATURES_PLACES`)
choice!("osd_buttons_location", Osd, msg::settings_osd_features_buttons_location,
    msg::settings_osd_features_buttons_location_detail, osd_buttons_location: OsdButtonsLocation,
    [msg::settings_osd_features_buttons_location_above, msg::settings_osd_features_buttons_location_below]),
switch!("osd_hide_favorite", Osd, msg::settings_osd_features_hide_favorite, msg::settings_osd_features_hide_favorite_detail,
    !osd_show_favorite),
switch!("osd_hide_info", Osd, msg::settings_osd_features_hide_info, msg::settings_osd_features_hide_info_detail, !osd_show_info),
switch!("osd_hide_back", Osd, msg::settings_osd_features_hide_back, msg::settings_osd_features_hide_back_detail, !osd_show_back),
switch!("osd_combine_skip", Osd, msg::settings_osd_features_combine_skip, msg::settings_osd_features_combine_skip_detail,
    osd_combine_skip),
switch!("hover_trickplay", Osd, msg::settings_osd_features_hover_trickplay, msg::settings_osd_features_hover_trickplay_detail,
    hover_trickplay),
switch!("confirm_seek_ok", Player, msg::settings_osd_features_confirm_seek, msg::settings_osd_features_confirm_seek_detail,
    confirm_seek_ok),
switch!("pause_on_scrub", Player, msg::settings_osd_features_pause_on_scrub, msg::settings_osd_features_pause_on_scrub_detail,
    !scrub_pause_off),
switch!("reset_seek_speed", Player, msg::settings_osd_features_reset_seek_speed,
    msg::settings_osd_features_reset_seek_speed_detail, reset_seek_speed),
switch!("confirm_exit", Controls, msg::settings_osd_features_confirm_exit, msg::settings_osd_features_confirm_exit_detail,
    confirm_exit),
// ---- end osd-features slice
// ---- controls-debug slice: Litefin's remaining Controls rows and the Player OSD's Colored Buttons
// Reveal OSD (`CONTROLS_DEBUG_PLACES` seats them), its Skip Intro & Outro plugin, then its Debug tab
switch!("profiles_on_resume", Controls, msg::settings_controls_debug_profiles, msg::settings_controls_debug_profiles_detail,
    profiles_on_resume),
switch!("scroll_navigation", Controls, msg::settings_controls_debug_wheel, msg::settings_controls_debug_wheel_detail,
    !wheel_navigation_off),
colour_row!("remote_red", msg::settings_controls_debug_red, msg::settings_controls_debug_red_detail, remote_red),
colour_row!("remote_green", msg::settings_controls_debug_green, msg::settings_controls_debug_green_detail, remote_green),
colour_row!("remote_yellow", msg::settings_controls_debug_yellow, msg::settings_controls_debug_yellow_detail, remote_yellow),
colour_row!("remote_blue", msg::settings_controls_debug_blue, msg::settings_controls_debug_blue_detail, remote_blue),
switch!("colour_buttons_reveal", Osd, msg::settings_controls_debug_reveal, msg::settings_controls_debug_reveal_detail,
    !colour_reveal_off),
switch!("skip_intro_outro", Plugins, msg::settings_controls_debug_skip, msg::settings_controls_debug_skip_detail, !skip_segments_off),
switch!("debug_logs", Debug, msg::settings_controls_debug_logs, msg::settings_controls_debug_logs_detail, !debug_logs_off),
switch!("debug_overlay", Debug, msg::settings_controls_debug_overlay, msg::settings_controls_debug_overlay_detail, debug_overlay),
choice!("debug_overlay_width", Debug, msg::settings_controls_debug_width, msg::settings_controls_debug_width_detail,
    debug_overlay_width: OverlaySize, [msg::settings_controls_debug_size_small, msg::settings_controls_debug_size_medium,
    msg::settings_controls_debug_size_large, msg::settings_controls_debug_size_full]),
choice!("debug_overlay_height", Debug, msg::settings_controls_debug_height, msg::settings_controls_debug_height_detail,
    debug_overlay_height: OverlaySize, [msg::settings_controls_debug_size_small, msg::settings_controls_debug_size_medium,
    msg::settings_controls_debug_size_large, msg::settings_controls_debug_size_full]),
choice!("debug_overlay_position", Debug, msg::settings_controls_debug_position, msg::settings_controls_debug_position_detail,
    debug_overlay_position: OverlayPosition, [msg::settings_controls_debug_corner_top_left,
    msg::settings_controls_debug_corner_top_right, msg::settings_controls_debug_corner_bottom_left,
    msg::settings_controls_debug_corner_bottom_right]),
choice!("hud_mode", Debug, msg::settings_controls_debug_hud_mode, msg::settings_controls_debug_hud_mode_detail, hud_mode: HudMode,
    [msg::settings_controls_debug_hud_full, msg::settings_controls_debug_hud_compact]),
choice!("hud_position", Debug, msg::settings_controls_debug_hud_position, msg::settings_controls_debug_hud_position_detail,
    hud_position: HudPosition, [msg::settings_controls_debug_corner_top_right, msg::settings_controls_debug_corner_top_left,
    msg::settings_controls_debug_corner_bottom_right, msg::settings_controls_debug_corner_bottom_left]),
// ---- end controls-debug slice
// ---- subtitle-features slice: Litefin's Overlapping Subtitles & Signs, Shadow Opacity and secondary
// subtitle rows on the Subtitles page (`LITEFIN_ORDER`), and Favorite Languages leading the Display
// page (`DISPLAY_ORDER`)
switch!("subtitle_overlapping", Subtitles, msg::settings_subtitle_features_overlapping,
    msg::settings_subtitle_features_overlapping_detail, !subtitle_overlapping_off),
numbers!("subtitle_shadow_opacity", PERCENT, Subtitles, msg::settings_subtitle_features_shadow_opacity,
    msg::settings_subtitle_features_shadow_opacity_detail, subtitle_shadow_opacity: SubtitleShadowOpacity),
choice!("secondary_subtitle_size", Subtitles, msg::settings_subtitle_features_secondary_size,
    msg::settings_subtitle_features_secondary_size_detail, secondary_subtitle_size: SecondarySubtitleSize,
    [msg::settings_subtitle_features_size_smaller, msg::settings_subtitle_features_size_small, msg::settings_subtitle_features_size_medium,
    msg::settings_subtitle_features_size_medium_large, msg::settings_subtitle_features_size_large,
    msg::settings_subtitle_features_size_larger, msg::settings_subtitle_features_size_extra_large]),
numbers!("secondary_subtitle_position", PERCENT, Subtitles, msg::settings_subtitle_features_secondary_position,
    msg::settings_subtitle_features_secondary_position_detail, secondary_subtitle_position: SecondarySubtitlePosition),
UiPrefRow { key: "favorite_languages", category: SettingsCategory::Display,
    kind: UiPrefKind::Page { page: SettingsPage::FavoriteLanguages, value: |p| (favorite_languages_readout(p), false) },
    title: msg::settings_subtitle_features_favorite_languages, detail: msg::settings_subtitle_features_favorite_languages_detail,
    // `uiprefs=favorite_languages=0` clears the list; a language is picked on its page
    get: |p| u8::from(!p.favorite_languages.is_empty()), set: |p, v| if v == 0 { p.favorite_languages.clear() } },
// ---- end subtitle-features slice
// ---- display-misc slice: Litefin's Display rows JellyRust drew as fixed, then Home's Hero
// Background Quality, in Litefin's order; `DISPLAY_ORDER` and `seat_display_misc` put each at Litefin's place, and
// `display_misc_offers` lists Timezone Offset and the backdrop rows only where Litefin shows them.
UiPrefRow { key: "fallback_font", category: SettingsCategory::Display,
    // picked on its page, from the server's list (`screens::fallback_font`)
    kind: UiPrefKind::Page { page: SettingsPage::FallbackFont, value: |p| match p.fallback_font.as_str() {
        "" => (msg::settings_display_misc_none().to_string(), false),
        name => (name.to_string(), true),
    } },
    title: msg::settings_display_misc_font, detail: msg::settings_display_misc_font_detail, get: |_| 0, set: |_, _| {} },
UiPrefRow { key: "image_quality", category: SettingsCategory::Display, kind: UiPrefKind::Choice(QUALITIES),
    title: msg::settings_display_misc_image_quality, detail: msg::settings_display_misc_image_quality_detail,
    get: |p| pick(&ImageQuality::LADDER, p.image_quality), set: |p, v| p.image_quality = at(&ImageQuality::LADDER, v) },
UiPrefRow { key: "details_image_quality", category: SettingsCategory::Display, kind: UiPrefKind::Choice(QUALITY_OVERRIDES),
    title: msg::settings_display_misc_details_quality, detail: msg::settings_display_misc_details_quality_detail,
    get: |p| pick(&QualityOverride::LADDER, p.details_image_quality),
    set: |p, v| p.details_image_quality = at(&QualityOverride::LADDER, v) },
choice!("time_source", Display, msg::settings_display_misc_time_source, msg::settings_display_misc_time_source_detail,
    time_source: TimeSource, [msg::settings_display_misc_time_source_os, msg::settings_display_misc_time_source_server]),
UiPrefRow { key: "timezone_offset", category: SettingsCategory::Display, kind: UiPrefKind::Choice(TIMEZONES),
    title: msg::settings_display_misc_timezone, detail: msg::settings_display_misc_timezone_detail,
    get: |p| pick(TimezoneOffset::LADDER, p.timezone_offset.0),
    set: |p, v| p.timezone_offset = TimezoneOffset(at(TimezoneOffset::LADDER, v)) },
number!("screensaver_delay", Display, msg::settings_display_misc_delay, msg::settings_display_misc_delay_detail,
    screensaver_delay: ScreensaverDelay, [msg::settings_display_misc_delay_never, msg::settings_display_misc_delay_m1,
    msg::settings_display_misc_delay_m5, msg::settings_display_misc_delay_m10, msg::settings_display_misc_delay_m30]),
choice!("screensaver_style", Display, msg::settings_display_misc_style, msg::settings_display_misc_style_detail,
    screensaver_style: ScreensaverStyle, [msg::settings_display_misc_style_backdrop, msg::settings_display_misc_style_logo,
    msg::settings_display_misc_style_black]),
number!("backdrop_dim", Display, msg::settings_display_misc_dim, msg::settings_display_misc_dim_detail, backdrop_dim: BackdropDim, [
    msg::settings_display_misc_off, || "10%", || "20%", || "30%", || "40%", || "50%", || "60%", || "70%", || "80%", || "90%"]),
switch!("backdrop_hide_text", Display, msg::settings_display_misc_hide_text, msg::settings_display_misc_hide_text_detail,
    backdrop_hide_text),
switch!("backdrop_use_logo", Display, msg::settings_display_misc_use_logo, msg::settings_display_misc_use_logo_detail,
    !backdrop_logo_off),
switch!("screensaver_playback", Display, msg::settings_display_misc_prevent, msg::settings_display_misc_prevent_detail,
    screensaver_playback_prevent),
UiPrefRow { key: "hero_image_quality", category: SettingsCategory::Home, kind: UiPrefKind::Choice(QUALITY_OVERRIDES),
    title: msg::settings_display_misc_hero_quality, detail: msg::settings_display_misc_hero_quality_detail,
    get: |p| pick(&QualityOverride::LADDER, p.hero_image_quality),
    set: |p, v| p.hero_image_quality = at(&QualityOverride::LADDER, v) },
// ---- end display-misc slice
// ---- display-look slice: Litefin's Display rows JellyRust drew as fixed, each defaulting to that
// look; `DISPLAY_ORDER` places them in Litefin's order.
number!("text_scale", Display, msg::settings_display_look_text_scale, msg::settings_display_look_text_scale_detail,
    text_scale: TextScale, [|| "80%", || "85%", || "90%", || "95%", msg::settings_display_look_text_scale_normal, || "105%",
    || "110%", || "115%", || "120%", || "125%", || "130%", || "135%", || "140%"]),
choice!("icon_style", Display, msg::settings_display_look_icon_style, msg::settings_display_look_icon_style_detail,
    icon_style: IconStyle, [msg::settings_display_look_icon_style_default, msg::settings_display_look_icon_style_material]),
choice!("icon_variant", Display, msg::settings_display_look_icon_variant, msg::settings_display_look_icon_variant_detail,
    icon_variant: IconVariant, [msg::settings_display_look_icon_variant_dynamic, msg::settings_display_look_icon_variant_outlined,
    msg::settings_display_look_icon_variant_filled]),
choice!("loader_style", Display, msg::settings_display_look_loader, msg::settings_display_look_loader_detail,
    loader_style: LoaderStyle, [msg::settings_display_look_loader_fading_dots, msg::settings_display_look_loader_dots,
    msg::settings_display_look_loader_ring, msg::settings_display_look_loader_dual_ring, msg::settings_display_look_loader_orbit,
    msg::settings_display_look_loader_satellite, msg::settings_display_look_loader_triple_ring,
    msg::settings_display_look_loader_dotted_ring, msg::settings_display_look_loader_eclipse_sweep,
    msg::settings_display_look_loader_sonar_ring, msg::settings_display_look_loader_push_pulse,
    msg::settings_display_look_loader_horizontal_dots, msg::settings_display_look_loader_pulsing_grid]),
choice!("button_style", Display, msg::settings_display_look_button_style, msg::settings_display_look_button_style_detail,
    button_style: ButtonStyle, [msg::settings_osd_button_style_theme_default, msg::settings_osd_button_style_theme_inverted,
    msg::settings_osd_button_style_mono_bw, msg::settings_osd_button_style_mono_wb, msg::settings_osd_button_style_white_accent,
    msg::settings_osd_button_style_black_accent, msg::settings_osd_button_style_accent_white,
    msg::settings_osd_button_style_accent_black]),
switch!("hide_unfocused_borders", Display, msg::settings_display_look_hide_borders, msg::settings_display_look_hide_borders_detail,
    hide_unfocused_borders),
choice!("focus_border_style", Display, msg::settings_display_look_focus_border, msg::settings_display_look_focus_border_detail,
    focus_border_style: FocusBorderStyle, [msg::settings_osd_focus_border_hidden, msg::settings_osd_focus_border_follow_theme,
    msg::settings_osd_focus_border_inverted, msg::settings_osd_ink_white, msg::settings_osd_ink_black]),
// ---- end display-look slice
// ---- sidebar-features slice: Litefin's rail rows on the Sidebar page and Show Button Names Tooltip
// on the Details page, each at its place in Litefin's tab (`SIDEBAR_FEATURES_PLACES`)
choice!("sidebar_layout", Sidebar, msg::settings_sidebar_features_layout, msg::settings_sidebar_features_layout_detail,
    sidebar_layout: SidebarLayout, [msg::settings_sidebar_features_layout_classic, msg::settings_sidebar_features_layout_modern,
    msg::settings_sidebar_features_layout_modern_collapsed, msg::settings_sidebar_features_layout_floating_buttons,
    msg::settings_sidebar_features_layout_floating_island]),
choice!("sidebar_mode", Sidebar, msg::settings_sidebar_features_mode, msg::settings_sidebar_features_mode_detail,
    sidebar_mode: SidebarMode, [msg::settings_sidebar_features_mode_shown, msg::settings_sidebar_features_mode_collapsed,
    msg::settings_sidebar_features_mode_hidden, msg::settings_sidebar_features_mode_mixed]),
choice!("sidebar_expanded", Sidebar, msg::settings_sidebar_features_expanded, msg::settings_sidebar_features_expanded_detail,
    sidebar_expanded: SidebarExpanded, [msg::settings_browse_look_plate_theme, msg::settings_browse_look_color_black,
    msg::settings_browse_look_plate_semi, msg::settings_browse_look_plate_tinted, msg::settings_browse_look_transparent]),
choice!("logo_settings", Sidebar, msg::settings_sidebar_features_logo, msg::settings_sidebar_features_logo_detail,
    logo_settings: LogoSettings, [msg::settings_sidebar_features_logo_visible, msg::settings_sidebar_features_logo_settings,
    msg::settings_sidebar_features_logo_home, msg::settings_sidebar_features_logo_hidden]),
switch!("keep_sidebar_button", Sidebar, msg::settings_sidebar_features_keep_button, msg::settings_sidebar_features_keep_button_detail,
    keep_sidebar_button),
choice!("sidebar_back_button", Sidebar, msg::settings_sidebar_features_back_button, msg::settings_sidebar_features_back_button_detail,
    sidebar_back_button: SidebarBackButton, [msg::settings_sidebar_features_back_auto, msg::settings_sidebar_features_back_all,
    msg::settings_sidebar_features_back_disabled]),
choice!("sidebar_logo_color", Sidebar, msg::settings_sidebar_features_logo_color, msg::settings_sidebar_features_logo_color_detail,
    sidebar_logo_color: SidebarLogoColor, [msg::settings_sidebar_features_logo_color_icon_colors,
    msg::settings_sidebar_features_logo_color_follow_theme, msg::settings_browse_look_color_white, msg::settings_browse_look_color_black]),
switch!("collapsed_library_icons", Sidebar, msg::settings_sidebar_features_library_icons,
    msg::settings_sidebar_features_library_icons_detail, collapsed_library_icons),
switch!("hide_sidebar_library_header", Sidebar, msg::settings_sidebar_features_library_header,
    msg::settings_sidebar_features_library_header_detail, hide_sidebar_library_header),
choice!("action_tooltips", Details, msg::settings_sidebar_features_tooltips, msg::settings_sidebar_features_tooltips_detail,
    action_tooltips: ActionTooltips, [msg::settings_sidebar_features_tooltips_hidden, msg::settings_sidebar_features_tooltips_floating,
    msg::settings_sidebar_features_tooltips_cards]),
// ---- end sidebar-features slice
// ---- details-features slice: Litefin's Details Page layout and section rows, its Layout tab's
// Show Version Counts and its Performance tab's Disable Card Scaling; `DETAILS_FEATURES_PLACES`
// seats each at Litefin's place, and `details_features_offers` lists Title and Icon Style only
// where a poster layout draws it.
UiPrefRow { key: "details_layout", category: SettingsCategory::Details, kind: UiPrefKind::Choice(LAYOUTS),
    title: msg::settings_details_features_layout, detail: msg::settings_details_features_layout_detail,
    get: |p| pick(&DetailsLayout::LADDER, p.details_layout), set: |p, v| p.details_layout = at(&DetailsLayout::LADDER, v) },
// unpicked, it reads out (and follows) the movies layout, as Litefin's unset key does
UiPrefRow { key: "episode_details_layout", category: SettingsCategory::Details, kind: UiPrefKind::Choice(LAYOUTS),
    title: msg::settings_details_features_episode_pages, detail: msg::settings_details_features_episode_pages_detail,
    get: |p| pick(&DetailsLayout::LADDER, p.details_layout_for(true)),
    // the movies layout picked while it follows keeps it following
    set: |p, v| { let l = at(&DetailsLayout::LADDER, v); p.episode_details_layout = (p.episode_details_layout.is_some() || l != p.details_layout).then_some(l) } },
choice!("episode_layout", Details, msg::settings_details_features_episode_layout, msg::settings_details_features_episode_layout_detail,
    episode_layout: EpisodeLayout, [msg::settings_details_features_episode_layout_grid, msg::settings_details_features_episode_layout_list]),
choice!("title_style", Details, msg::settings_details_features_title_style, msg::settings_details_features_title_style_detail,
    title_style: TitleStyle, [msg::settings_details_features_title_style_both, msg::settings_details_features_title_style_logo_only,
    msg::settings_details_features_title_style_text_only]),
switch!("include_current_episode", Details, msg::settings_details_features_include_current,
    msg::settings_details_features_include_current_detail, include_current_episode),
switch!("hide_next_up", Details, msg::settings_details_features_hide_next_up, msg::settings_details_features_hide_next_up_detail,
    hide_next_up),
switch!("version_counts", Layout, msg::settings_details_features_version_counts, msg::settings_details_features_version_counts_detail,
    !version_counts_off),
switch!("disable_card_scaling", Performance, msg::settings_details_features_card_scaling,
    msg::settings_details_features_card_scaling_detail, card_scaling_off),
// ---- end details-features slice
// ---- playback-tech slice: Litefin's HDR overrides on the Player OSD and Subtitles pages
// (`LITEFIN_ORDER`), then the fMP4 HLS switches and MP2 Audio Force State on the Playback page
// (`PLAYBACK_ORDER`)
switch!("osd_hdr_darker_white", Osd, msg::settings_playback_tech_osd_hdr, msg::settings_playback_tech_osd_hdr_detail,
    !osd_hdr_darker_white_off),
choice!("subtitle_text_color_hdr", Subtitles, msg::settings_playback_tech_hdr_color, msg::settings_playback_tech_hdr_color_detail,
    subtitle_text_color_hdr: HdrTextColor, [msg::settings_subtitles_color_white, msg::settings_subtitles_color_light_grey,
    msg::settings_subtitles_color_dark_grey, msg::settings_subtitles_color_black, msg::settings_subtitles_color_yellow,
    msg::settings_subtitles_color_cyan, msg::settings_subtitles_color_blue]),
// the two HDR opacities read their SDR row until picked, so picking any value pins it
UiPrefRow { key: "subtitle_text_opacity_hdr", category: SettingsCategory::Subtitles, kind: UiPrefKind::Choice(PERCENT),
    title: msg::settings_playback_tech_hdr_opacity, detail: msg::settings_playback_tech_hdr_opacity_detail,
    get: |p| pick(Percent::LADDER, p.subtitle_text_opacity_hdr_or_sdr().0),
    set: |p, v| p.subtitle_text_opacity_hdr = Some(Percent(at(Percent::LADDER, v))) },
UiPrefRow { key: "subtitle_pgs_opacity_hdr", category: SettingsCategory::Subtitles, kind: UiPrefKind::Choice(PERCENT),
    title: msg::settings_playback_tech_pgs_hdr, detail: msg::settings_playback_tech_pgs_hdr_detail,
    get: |p| pick(Percent::LADDER, p.subtitle_pgs_opacity_hdr_or_sdr().0),
    set: |p, v| p.subtitle_pgs_opacity_hdr = Some(Percent(at(Percent::LADDER, v))) },
choice!("force_mp_two", Player, msg::settings_playback_tech_mp2, msg::settings_playback_tech_mp2_detail, force_mp2: ForceState,
    [msg::settings_playback_look_force_auto, msg::settings_playback_look_force_enable, msg::settings_playback_look_force_disable]),
switch!("prefer_fmp_four_hls", Player, msg::settings_playback_tech_prefer_fmp4, msg::settings_playback_tech_prefer_fmp4_detail,
    prefer_fmp4_hls),
switch!("force_fmp_four_hls", Player, msg::settings_playback_tech_force_fmp4, msg::settings_playback_tech_force_fmp4_detail,
    force_fmp4_hls),
// ---- end playback-tech slice
// ---- profiles-library slice: Login Page Layout and Alphabet Selector Position on the Layout page and
// Alphabet Quick-Jump Action on the Performance page, each at its place in Litefin's tab
// (`PROFILES_LIBRARY_PLACES`)
choice!("login_layout", Layout, msg::settings_profiles_library_login_layout, msg::settings_profiles_library_login_layout_detail,
    login_layout: LoginLayout, [msg::settings_profiles_library_login_layout_classic, msg::settings_profiles_library_login_layout_modern]),
choice!("alpha_position", Layout, msg::settings_profiles_library_alpha_position, msg::settings_profiles_library_alpha_position_detail,
    alpha_position: AlphaPosition, [msg::settings_profiles_library_alpha_position_top, msg::settings_profiles_library_alpha_position_right]),
switch!("alpha_quick_jump", Performance, msg::settings_profiles_library_alpha_jump, msg::settings_profiles_library_alpha_jump_detail,
    !alpha_filter),
// ---- end profiles-library slice
// ---- home-layouts slice: Litefin's Layout tab's Media Rows Layout and its two switches, its Home
// tab's Hero Style, Compact Mode and Home Screen Layout, and its Performance tab's Reduce Motion
// (Large Scrolls); `HOME_LAYOUTS_PLACES` seats each at Litefin's place and `home_layouts_offers`
// lists the two switches under the layouts Litefin lists them in.
choice!("media_rows_layout", Layout, msg::settings_home_layouts_rows, msg::settings_home_layouts_rows_detail,
    media_rows_layout: MediaRowsLayout, [msg::settings_home_layouts_rows_classic, msg::settings_home_layouts_rows_modern,
    msg::settings_home_layouts_rows_expanded, msg::settings_home_layouts_rows_modern_posters,
    msg::settings_home_layouts_rows_expanding]),
switch!("backdrops_over_thumbs", Layout, msg::settings_home_layouts_backdrops, msg::settings_home_layouts_backdrops_detail,
    backdrops_over_thumbs),
switch!("force_expandable_posters", Layout, msg::settings_home_layouts_force_posters,
    msg::settings_home_layouts_force_posters_detail, force_expandable_posters),
choice!("hero_style", Home, msg::settings_home_layouts_hero_style, msg::settings_home_layouts_hero_style_detail,
    hero_style: HeroStyle, [msg::settings_home_layouts_hero_style_banner, msg::settings_home_layouts_hero_style_semi,
    msg::settings_home_layouts_hero_style_immersive, msg::settings_home_layouts_hero_style_performance]),
switch!("hero_compact", Home, msg::settings_home_layouts_compact, msg::settings_home_layouts_compact_detail, hero_compact),
// the order is the profile's (`Session::home_layouts`), written by its page
UiPrefRow { key: "home_layout", category: SettingsCategory::Home,
    kind: UiPrefKind::Page { page: SettingsPage::HomeLayout, value: |_| (home_layout_readout(), false) },
    title: msg::settings_home_layouts_layout, detail: msg::settings_home_layouts_layout_detail, get: |_| 0, set: |_, _| {} },
switch!("snap_large_scrolls", Performance, msg::settings_home_layouts_snap, msg::settings_home_layouts_snap_detail,
    snap_large_scrolls),
// ---- end home-layouts slice
// ---- player-extras slice: Hide Ghost Mode Button on the Details page and Local Intros on the
// Plugins page (`PLAYER_EXTRAS_PLACES`), Playback Screen Lock on the Player OSD page (`LITEFIN_ORDER`)
switch!("hide_ghost_mode", Details, msg::settings_player_extras_hide_ghost, msg::settings_player_extras_hide_ghost_detail,
    hide_ghost_mode),
switch!("screen_lock", Osd, msg::settings_player_extras_screen_lock, msg::settings_player_extras_screen_lock_detail,
    screen_lock),
switch!("local_intros", Plugins, msg::settings_player_extras_local_intros, msg::settings_player_extras_local_intros_detail,
    local_intros),
// ---- end player-extras slice
// ---- library-modes slice: Default Library View Mode and the per-view Items per row on the Layout
// page, Library Thumbnails and Regenerate Thumbnails on the Home page and Disable BlurHash in Library
// on the Performance page, each at its place in Litefin's tab (`seat_library_modes`). Items per row
// is one row a view (`grid_columns` the poster's), listed only under its view, as Litefin swaps
// its options with the view and hides it for the list (`library_modes_offers`).
choice!("library_view", Layout, msg::settings_library_modes_view, msg::settings_library_modes_view_detail,
    library_view: LibraryView, [msg::settings_library_modes_view_poster, msg::settings_library_modes_view_small_poster,
    msg::settings_library_modes_view_thumb, msg::settings_library_modes_view_banner, msg::settings_library_modes_view_list]),
number!("small_poster_columns", Layout, msg::settings_look_grid_columns, msg::settings_library_modes_small_columns_detail,
    small_poster_columns: SmallPosterColumns, [|| "8", || "9", || "10", || "12"]),
number!("thumb_columns", Layout, msg::settings_look_grid_columns, msg::settings_library_modes_thumb_columns_detail,
    thumb_columns: ThumbColumns, [|| "3", || "4", || "5", || "6"]),
number!("banner_columns", Layout, msg::settings_look_grid_columns, msg::settings_library_modes_banner_columns_detail,
    banner_columns: BannerColumns, [|| "2", || "3"]),
choice!("library_thumbs", Home, msg::settings_library_modes_thumbs, msg::settings_library_modes_thumbs_detail,
    library_thumbs: LibraryThumbs, [msg::settings_library_modes_thumbs_off, msg::settings_library_modes_thumbs_static,
    msg::settings_library_modes_thumbs_dynamic]),
// A press forgets the kept static picks and moves the count they are drawn by (which refetches
// Home), whatever the value it carries.
UiPrefRow { key: "regenerate_thumbs", category: SettingsCategory::Home, kind: UiPrefKind::Action(msg::settings_library_modes_regenerate_action),
    title: msg::settings_library_modes_regenerate, detail: msg::settings_library_modes_regenerate_detail,
    get: |_| 0, set: |p, _| { p.library_thumb_seed = p.library_thumb_seed.wrapping_add(1); p.library_thumb_picks.clear(); } },
switch!("disable_library_blurhash", Performance, msg::settings_library_modes_blurhash, msg::settings_library_modes_blurhash_detail,
    !library_blurhash),
// ---- end library-modes slice
];

// ---- profiles-library slice
/// Where each of the slice's rows stands among its page's rows, Litefin's Layout and Performance
/// tabs' order: after the row named, or at the page's head for `None`. Alphabet Selector Position
/// follows Items per row (`seat_library_modes`).
const PROFILES_LIBRARY_PLACES: [(&str, Option<&str>); 2] = [
    ("login_layout", None),
    ("alpha_quick_jump", Some("library_page_size")),
];
// ---- end profiles-library slice

// ---- library-modes slice
/// Items per row's rows, one a view, in [`LibraryView::LADDER`]'s order (the list has none).
const LIBRARY_COLUMNS: [&str; 4] = ["grid_columns", "small_poster_columns", "thumb_columns", "banner_columns"];

/// Is `key` one of the slice's rows? (The older slices' order tests leave them out.)
#[cfg(test)]
pub(crate) fn library_modes_key(key: &str) -> bool {
    ["library_view", "small_poster_columns", "thumb_columns", "banner_columns", "library_thumbs", "regenerate_thumbs",
        "disable_library_blurhash"].contains(&key)
}

/// Whether the viewer's settings list the row `key`, as Litefin's tabs show it: Items per row in
/// the Default Library View Mode's own options and never for the list, Regenerate Thumbnails only
/// for static thumbnails; `None` for any other row.
fn library_modes_offers(key: &str) -> Option<bool> {
    let prefs = || crate::catalog::session::peek().ui_prefs.clone();
    if let Some(at) = LIBRARY_COLUMNS.iter().position(|k| *k == key) {
        return Some(LibraryView::LADDER[at] == prefs().library_view);
    }
    (key == "regenerate_thumbs").then(|| prefs().library_thumbs == LibraryThumbs::Static)
}

/// The slice's rows at Litefin's places: Default Library View Mode after Login Page Layout with its
/// Items per row under it, and what stood after the poster's Items per row (Alphabet Selector
/// Position, then Card Size and Card Label Scale) after whichever is listed; Library Thumbnails and
/// Regenerate Thumbnails before Hide Library Labels; Disable BlurHash in Library after Disable
/// BlurHash.
fn seat_library_modes(rows: Vec<(usize, &'static UiPrefRow)>) -> Vec<(usize, &'static UiPrefRow)> {
    let mut rows = seat_browse_look(rows, &[("library_view", Some("login_layout")), ("disable_library_blurhash", Some("disable_blurhash"))]);
    if rows.iter().any(|(_, r)| r.key == "library_view") {
        let cols = LIBRARY_COLUMNS.into_iter().find(|k| rows.iter().any(|(_, r)| r.key == *k)).unwrap_or("library_view");
        rows = seat_browse_look(rows, &[(cols, Some("library_view")), ("alpha_position", Some(cols)),
            ("card_size", Some("alpha_position")), ("card_label_scale", Some("card_size"))]);
    }
    for key in ["library_thumbs", "regenerate_thumbs"] {
        let (Some(from), Some(before)) = (rows.iter().position(|(_, r)| r.key == key),
            rows.iter().position(|(_, r)| r.key == "hide_library_labels")) else { continue };
        let row = rows.remove(from);
        rows.insert(if from < before { before - 1 } else { before }, row);
    }
    rows
}
// ---- end library-modes slice

// ---- sidebar-features slice
/// Where each of the slice's rows stands among its page's rows, Litefin's Sidebar and Details tabs'
/// order: after the row named, or at the page's head for `None`.
const SIDEBAR_FEATURES_PLACES: [(&str, Option<&str>); 10] = [
    ("sidebar_layout", None),
    ("sidebar_mode", Some("sidebar_layout")),
    ("sidebar_expanded", Some("sidebar_collapsed")),
    ("logo_settings", Some("sidebar_expanded")),
    ("keep_sidebar_button", Some("logo_settings")),
    ("sidebar_back_button", Some("keep_sidebar_button")),
    ("sidebar_logo_color", Some("sidebar_icon_shadows")),
    ("collapsed_library_icons", Some("sidebar_animation_off")),
    ("hide_sidebar_library_header", Some("collapsed_library_icons")),
    ("action_tooltips", Some("always_show_more")),
];
// ---- end sidebar-features slice

// ---- details-features slice
/// `DetailsLayout::LADDER`'s labels (Litefin's).
const LAYOUTS: &[fn() -> &'static str] = &[msg::settings_details_features_layout_poster_left,
    msg::settings_details_features_layout_poster_right, msg::settings_details_features_layout_backdrop_minimal,
    msg::settings_details_features_layout_backdrop_left];
/// Litefin's Details tab opens on its three layout rows and lists Title and Icon Style after Score
/// Visibility, the two section switches after Rich Metadata Display; its Layout tab, Show Version
/// Counts after Hide Progress Bar; its Performance tab, Disable Card Scaling after Only Use BlurHash
/// for Details Backdrop.
const DETAILS_FEATURES_PLACES: [(&str, Option<&str>); 8] = [("details_layout", None),
    ("episode_details_layout", Some("details_layout")), ("episode_layout", Some("episode_details_layout")),
    ("title_style", Some("score_visibility")), ("include_current_episode", Some("rich_metadata")),
    ("hide_next_up", Some("include_current_episode")), ("version_counts", Some("hide_progress_bar")),
    ("disable_card_scaling", Some("only_blurhash_backdrop"))];

/// Is `key` one of the slice's rows? (The older slices' order tests leave them out.)
#[cfg(test)]
pub(crate) fn details_features_key(key: &str) -> bool {
    DETAILS_FEATURES_PLACES.iter().any(|(k, _)| *k == key)
}

/// player-extras slice: is `key` one of the slice's seated rows? (The older order tests leave them out.)
#[cfg(test)]
pub(crate) fn player_extras_key(key: &str) -> bool {
    PLAYER_EXTRAS_PLACES.iter().any(|(k, _)| *k == key)
}

/// Whether the viewer's settings list the row `key`, as Litefin's tab shows it: Title and Icon
/// Style unless both layouts are cinematic backdrops, which always draw the logo alone; `None`
/// for any other row.
fn details_features_offers(key: &str) -> Option<bool> {
    (key == "title_style").then(|| {
        let p = crate::catalog::session::peek().ui_prefs.clone();
        !(p.details_layout_for(false).cinematic() && p.details_layout_for(true).cinematic())
    })
}
// ---- end details-features slice

// ---- home-layouts slice
/// Litefin's Layout tab opens on Media Rows Layout and its two switches; its Home tab lists Hero
/// Style and Compact Mode right after the carousel's own switch and closes on Home Screen Layout;
/// its Performance tab lists Reduce Motion (Large Scrolls) after Disable Card Scaling.
const HOME_LAYOUTS_PLACES: [(&str, Option<&str>); 7] = [("media_rows_layout", None),
    ("backdrops_over_thumbs", Some("media_rows_layout")), ("force_expandable_posters", Some("backdrops_over_thumbs")),
    ("hero_style", Some("hero_carousel")), ("hero_compact", Some("hero_style")),
    ("home_layout", Some("hero_indicator_animation")), ("snap_large_scrolls", Some("disable_card_scaling"))];

/// Is `key` one of the slice's rows? (The older slices' order tests leave them out.)
#[cfg(test)]
pub(crate) fn home_layouts_key(key: &str) -> bool {
    HOME_LAYOUTS_PLACES.iter().any(|(k, _)| *k == key)
}

/// Whether the viewer's settings list the row `key`, as Litefin's Layout tab shows it: Use
/// Backdrops Instead of Thumbs under Modern Cards and Expanding Posters, Force Expandable Posters
/// under Expanding Posters; `None` for any other row.
fn home_layouts_offers(key: &str) -> Option<bool> {
    let layout = || crate::catalog::session::peek().ui_prefs.media_rows_layout;
    match key {
        "backdrops_over_thumbs" => Some(matches!(layout(), MediaRowsLayout::Expanded | MediaRowsLayout::Expanding)),
        "force_expandable_posters" => Some(layout() == MediaRowsLayout::Expanding),
        _ => None,
    }
}

/// Home Screen Layout's read-out: the server's order until the profile lays Home out.
fn home_layout_readout() -> String {
    let session = crate::catalog::session::peek();
    let layout = session.layout_for(&crate::catalog::session::current_profile_key());
    match layout.iter().filter(|r| r.hidden).count() {
        _ if layout.is_empty() => msg::settings_home_layouts_layout_default().to_string(),
        0 => msg::settings_home_layouts_layout_custom().to_string(),
        n => msg::settings_home_layouts_layout_hidden(n as i64),
    }
}
// ---- end home-layouts slice
// ---- player-extras slice
/// Litefin's Details tab lists Hide Ghost Mode Button after Always Show Detailed View Button; its
/// Plugins tab, Local Intros before the MDBList and Skip Intro plugins (here the first switch, under
/// the Seerr and MDBList cards).
const PLAYER_EXTRAS_PLACES: [(&str, Option<&str>); 2] = [("hide_ghost_mode", Some("always_show_more")), ("local_intros", None)];
// ---- end player-extras slice

// ---- subtitle-features slice
/// Favorite Languages' read-out: how many languages, or All languages for none (Litefin's).
fn favorite_languages_readout(p: &UiPrefs) -> String {
    match p.favorite_languages.len() {
        0 => msg::settings_subtitle_features_all_languages().to_string(),
        n => msg::settings_subtitle_features_languages_selected(n as i64),
    }
}
// ---- end subtitle-features slice

// ---- display-misc slice
/// `ImageQuality::LADDER`'s labels (Litefin's).
const QUALITIES: &[fn() -> &'static str] = &[msg::settings_display_misc_quality_low, msg::settings_display_misc_quality_medium_low,
    msg::settings_display_misc_quality_medium, msg::settings_display_misc_quality_medium_high, msg::settings_display_misc_quality_high,
    msg::settings_display_misc_quality_very_high, msg::settings_display_misc_quality_ultra, msg::settings_display_misc_quality_original];
/// `QualityOverride::LADDER`'s labels: Default, then the presets.
const QUALITY_OVERRIDES: &[fn() -> &'static str] = &[msg::settings_display_misc_quality_default,
    msg::settings_display_misc_quality_low, msg::settings_display_misc_quality_medium_low,
    msg::settings_display_misc_quality_medium, msg::settings_display_misc_quality_medium_high, msg::settings_display_misc_quality_high,
    msg::settings_display_misc_quality_very_high, msg::settings_display_misc_quality_ultra, msg::settings_display_misc_quality_original];
/// `TimezoneOffset::LADDER`'s labels: Automatic, then Litefin's own, which it does not translate.
const TIMEZONES: &[fn() -> &'static str] = &[msg::settings_display_misc_timezone_auto,
    || "UTC-12:00 (Baker Island)", || "UTC-11:00 (Samoa, Niue)", || "UTC-10:00 (Hawaii, Tahiti)",
    || "UTC-09:30 (Marquesas Islands)", || "UTC-09:00 (Alaska)", || "UTC-08:00 (Pacific Time - US/Canada)",
    || "UTC-07:00 (Mountain Time - US/Canada)", || "UTC-06:00 (Central Time - US/Canada, Mexico)",
    || "UTC-05:00 (Eastern Time - US/Canada, Bogota)", || "UTC-04:00 (Atlantic Time, Santiago, Caracas)",
    || "UTC-03:30 (Newfoundland)", || "UTC-03:00 (Buenos Aires, Sao Paulo)", || "UTC-02:00 (South Georgia, Mid-Atlantic)",
    || "UTC-01:00 (Azores, Cape Verde)", || "UTC+00:00 (London, Dublin, Lisbon, Casablanca, UTC)",
    || "UTC+01:00 (Berlin, Paris, Rome, Madrid, Warsaw)", || "UTC+02:00 (Cairo, Athens, Jerusalem, Helsinki, Kyiv)",
    || "UTC+03:00 (Riyadh, Moscow, Istanbul, Nairobi, Baghdad)", || "UTC+03:30 (Tehran)",
    || "UTC+04:00 (Dubai, Baku, Tbilisi, Yerevan)", || "UTC+04:30 (Kabul)", || "UTC+05:00 (Karachi, Tashkent, Yekaterinburg)",
    || "UTC+05:30 (India Standard Time - New Delhi, Mumbai)", || "UTC+05:45 (Kathmandu)", || "UTC+06:00 (Dhaka, Almaty, Astana)",
    || "UTC+06:30 (Yangon, Cocos Islands)", || "UTC+07:00 (Bangkok, Jakarta, Hanoi)",
    || "UTC+08:00 (Singapore, Beijing, Hong Kong, Perth)", || "UTC+08:45 (Eucla)", || "UTC+09:00 (Tokyo, Seoul)",
    || "UTC+09:30 (Adelaide, Darwin)", || "UTC+10:00 (Sydney, Melbourne, Brisbane, Vladivostok)", || "UTC+10:30 (Lord Howe Island)",
    || "UTC+11:00 (Solomon Islands, Noumea)", || "UTC+12:00 (Auckland, Fiji, Kamchatka)", || "UTC+12:45 (Chatham Islands)",
    || "UTC+13:00 (Tonga, Samoa, Phoenix Islands)", || "UTC+14:00 (Line Islands, Kiritimati)"];

/// Whether the viewer's settings list the row `key`, as Litefin's tab shows it: Timezone Offset
/// only under the server time source, the backdrop rows only in the Backdrop style; `None` for any
/// other row.
fn display_misc_offers(key: &str) -> Option<bool> {
    let prefs = || crate::catalog::session::peek().ui_prefs.clone();
    match key {
        "timezone_offset" => Some(prefs().time_source == TimeSource::Server),
        "backdrop_dim" | "backdrop_hide_text" | "backdrop_use_logo" => Some(prefs().screensaver_style == ScreensaverStyle::Backdrop),
        _ => None,
    }
}

/// Litefin's Home tab lists Hero Background Quality after the hero's own switch; each chain follows
/// its anchor in order, a row the page does not list leaving no gap. The slice's Display rows
/// (the fallback font and the two image rows ahead of the theme rows, Time Source, Timezone Offset
/// and the screensaver after Time Format) stand at their places in `DISPLAY_ORDER`.
const DISPLAY_MISC_PLACES: [(Option<&str>, &[&str]); 1] = [
    (Some("hero_carousel"), &["hero_image_quality"]),
];

/// Is `key` one of the slice's rows? (The older slices' order tests leave them out.)
#[cfg(test)]
pub(crate) fn display_misc_key(key: &str) -> bool {
    ["fallback_font", "image_quality", "details_image_quality", "time_source", "timezone_offset", "screensaver_delay",
        "screensaver_style", "backdrop_dim", "backdrop_hide_text", "backdrop_use_logo", "screensaver_playback"].contains(&key)
        || DISPLAY_MISC_PLACES.iter().any(|(_, chain)| chain.contains(&key))
}

fn seat_display_misc(mut rows: Vec<(usize, &'static UiPrefRow)>) -> Vec<(usize, &'static UiPrefRow)> {
    for (anchor, chain) in DISPLAY_MISC_PLACES {
        let mut at = match anchor {
            None => 0,
            Some(a) => match rows.iter().position(|(_, r)| r.key == a) { Some(i) => i + 1, None => continue },
        };
        for key in chain {
            let Some(from) = rows.iter().position(|(_, r)| r.key == *key) else { continue };
            let row = rows.remove(from);
            let to = if from < at { at - 1 } else { at };
            rows.insert(to, row);
            at = to + 1;
        }
    }
    rows
}
// ---- end display-misc slice

// ---- connection-features slice
/// Reverse Proxy Headers' read-out: how many headers the server signed in to has.
fn proxy_headers_readout() -> String {
    let count = crate::jf::store::this_server().map_or(0, |s| crate::jf::store::headers_for(&s.server).len());
    if count == 0 { msg::connection_headers_none().to_owned() } else { msg::connection_headers_count(count as i64) }
}
// ---- end connection-features slice

// ---- performance-fixed slice
/// The scroll settings as `ui::scroll_motion` wears them.
pub(crate) fn scroll_motion(p: &UiPrefs) -> crate::ui::scroll_motion::ScrollMotion {
    use crate::ui::scroll_motion::{Curve, Pace, ScrollMotion};
    ScrollMotion {
        vertical_instant: p.vertical_scroll == ScrollAnimation::Instant,
        horizontal_instant: p.horizontal_scroll == ScrollAnimation::Instant,
        pace: match p.scroll_smoothing {
            ScrollSmoothing::Instant => Pace::Instant,
            ScrollSmoothing::Current => Pace::Fast,
            ScrollSmoothing::Smooth => Pace::Smooth,
            ScrollSmoothing::Slower => Pace::Slower,
        },
        curve: match p.scroll_physics {
            ScrollPhysics::Easing => Curve::Easing,
            ScrollPhysics::Spring => Curve::Spring,
            ScrollPhysics::Chase => Curve::Chase,
            ScrollPhysics::Rail => Curve::Rail,
            ScrollPhysics::Fling => Curve::Fling,
        },
        snap_large: p.snap_large_scrolls, // home-layouts slice
    }
}
// ---- end performance-fixed slice

// ---- controls-debug slice
/// `ColourAction::LADDER`'s labels.
const COLOUR_ACTIONS: &[fn() -> &'static str] = &[msg::settings_controls_debug_action_none,
    msg::settings_controls_debug_action_home, msg::settings_controls_debug_action_play_pause,
    msg::settings_controls_debug_action_subtitles, msg::settings_controls_debug_action_audio,
    msg::settings_controls_debug_action_settings, msg::settings_controls_debug_action_subtitle_offset,
    msg::settings_controls_debug_action_chapters, msg::settings_controls_debug_action_playback_info,
    msg::settings_controls_debug_action_show_osd, msg::settings_controls_debug_action_previous_chapter,
    msg::settings_controls_debug_action_next_chapter, msg::settings_controls_debug_action_send_wol,
    msg::settings_controls_debug_action_random_item];
/// Litefin's Controls tab lists Show profiles and Scroll Navigation after Confirm on Exit, ahead of
/// Focus first item in Library, and its Player OSD tab Colored Buttons Reveal OSD after OK Shows
/// OSD Only.
const CONTROLS_DEBUG_PLACES: [(&str, Option<&str>); 3] = [("profiles_on_resume", Some("confirm_exit")),
    ("scroll_navigation", Some("profiles_on_resume")), ("colour_buttons_reveal", Some("ok_shows_osd_only"))];
// ---- end controls-debug slice

// ---- osd-look slice: the Player OSD and Subtitles pages in Litefin's order. A page lists its
// rows by their place here; a row not named here follows, in table order. The Subtitles page's
// local fields (Text size, Vertical position) and the rows beside them are placed by
// `preferences::listed_after`, so only its other rows matter here.
const LITEFIN_ORDER: &[&str] = &["osd_layout", "osd_buttons_location", "osd_gradient_opacity", "osd_hide_favorite",
    "osd_hide_info", "osd_hide_back", "osd_combine_skip", "osd_focus_restore", "ok_shows_osd_only",
    "osd_hide_unfocused_progress", "osd_hide_ends_at", "player_cursor", "screen_lock", "hover_trickplay", "osd_hdr_darker_white", "osd_show_logo", "osd_logo_size", "osd_hide_year",
    "osd_hide_show_name", "osd_time_display", "osd_track_menu_opacity", "osd_button_style", "osd_focus_border",
    "osd_button_shape", "osd_unfocused_style", "osd_thumb_color", "osd_progress_color", "up_next_style", "up_next_scale",
    "subtitle_delivery", "prefer_external_subtitles", "disable_ass_styling", "pgs_engine", "subtitle_custom_size",
    "subtitle_custom_position",
    "subtitle_osd_dodging", "subtitle_overlapping", "subtitle_weight", "subtitle_text_color_hdr", "subtitle_override_colors", "subtitle_text_opacity",
    "subtitle_text_opacity_hdr", "subtitle_pgs_opacity", "subtitle_pgs_opacity_hdr",
    "subtitle_background", "subtitle_background_opacity", "subtitle_edge", "subtitle_border_width", "subtitle_border_opacity",
    "subtitle_shadow_color", "subtitle_shadow_opacity", "secondary_subtitle_size", "secondary_subtitle_position", "ass_overrides", "ass_override_fonts", "ass_font_scale", "ass_bottom_offset",
    "ass_override_outline_shadow", "ass_outline", "ass_shadow", "ass_line_height", "ass_letter_spacing"];
// ---- end osd-look slice

// ---- browse-look slice
/// Where each of the slice's rows stands on its page, Litefin's order among the rows already
/// there: after the row named, or at the page's head for `None`. The table lists the rows in that
/// order, so a row may follow one placed before it.
const BROWSE_LOOK_PLACES: [(&str, Option<&str>); 19] = [
    ("card_label_align", Some("card_labels")),
    ("badge_style", Some("loop_text")),
    ("card_ratings", Some("badge_style")),
    ("card_rating_source", Some("card_ratings")),
    ("card_rating_icon", Some("card_rating_source")),
    ("quality_badges", Some("hide_progress_bar")),
    ("season_badges", Some("episode_badges")),
    ("favorite_badges", Some("season_badges")),
    ("hero_vignette", Some("hero_text_titles")),
    ("hero_zoom", Some("hero_vignette")),
    ("hero_blurhash_fill", Some("hero_zoom")),
    ("hero_indicator", Some("hero_blurhash_fill")),
    ("hero_indicator_animation", Some("hero_indicator")),
    ("sidebar_align", None),
    ("sidebar_selected", Some("sidebar_focus")),
    ("sidebar_unselected", Some("sidebar_selected")),
    ("sidebar_collapsed", Some("sidebar_unselected")),
    ("sidebar_icon_shadows", Some("sidebar_collapsed")),
    ("sidebar_animation_off", Some("sidebar_icon_shadows")),
];

/// `rows` (one page's, in the table's order) with a slice's rows moved to their `places`; a row
/// whose anchor is not listed keeps its table place.
fn seat_browse_look(mut rows: Vec<(usize, &'static UiPrefRow)>, places: &[(&str, Option<&str>)]) -> Vec<(usize, &'static UiPrefRow)> {
    for &(key, after) in places {
        let Some(from) = rows.iter().position(|(_, r)| r.key == key) else { continue };
        let to = match after {
            None => 0,
            Some(anchor) => match rows.iter().position(|(_, r)| r.key == anchor) {
                Some(at) if at < from => at + 1,
                Some(at) => at,
                None => continue,
            },
        };
        let row = rows.remove(from);
        rows.insert(to.min(rows.len()), row);
    }
    rows
}
// ---- end browse-look slice
// ---- playback-look slice: the Playback page's rows in Litefin's order, after the pages
// `LITEFIN_ORDER` places (each key is on one page, so one list per page orders it)
const PLAYBACK_ORDER: &[&str] = &["prewarm", "prefer_direct_play_audio", "confirm_exit_player", "confirm_seek_ok",
    "pause_on_scrub", "seek_acceleration", "reset_seek_speed", "skip_back", "resume_rewind", "watched_threshold", "next_up_trigger", "trickplay", "pin_subtitle_offset",
    "max_audio_channels", "transcode_audio_channels", "vbr_audio", "segment_source", "intro_segment", "credits_segment", "recap_segment", "preview_segment",
    "force_hevc", "force_hdr", "force_dolby_vision", "force_av_one", "force_vp_nine", "force_dts", "force_truehd",
    "transcode_audio_codec", "force_eac_three",
    // playback-tech slice
    "force_mp_two", "prefer_fmp_four_hls", "force_fmp_four_hls"];
// ---- end playback-look slice

// ---- theme-accent slice
/// Theme color's row key; its picker is the swatch grid (`preferences::swatches`), not the list.
pub(crate) const THEME_COLOR: &str = "theme_color";
/// The swatch Theme color names: its place in `theme::SWATCHES`, the first (the default accent)
/// for none and for a code the picker does not offer, which the app then draws as the default.
pub(crate) fn theme_swatch(p: &UiPrefs) -> usize {
    p.theme_rgb().and_then(|c| crate::ui::theme::SWATCHES.iter().position(|s| *s == c)).unwrap_or(0)
}
/// `theme::SWATCHES`' names, in its order.
pub(crate) const SWATCH_NAMES: &[fn() -> &'static str] = &[
    msg::settings_theme_accent_swatch_litefin_purple_blue, msg::settings_theme_accent_swatch_jellyfin_blue,
    msg::settings_theme_accent_swatch_litefin_blue, msg::settings_theme_accent_swatch_royal_blue,
    msg::settings_theme_accent_swatch_deep_purple, msg::settings_theme_accent_swatch_lavender,
    msg::settings_theme_accent_swatch_purple_haze, msg::settings_theme_accent_swatch_magenta,
    msg::settings_theme_accent_swatch_pink, msg::settings_theme_accent_swatch_rose,
    msg::settings_theme_accent_swatch_red, msg::settings_theme_accent_swatch_orange,
    msg::settings_theme_accent_swatch_amber, msg::settings_theme_accent_swatch_yellow,
    msg::settings_theme_accent_swatch_lime, msg::settings_theme_accent_swatch_green,
    msg::settings_theme_accent_swatch_emerald, msg::settings_theme_accent_swatch_mint,
    msg::settings_theme_accent_swatch_teal, msg::settings_theme_accent_swatch_cyan,
    msg::settings_theme_accent_swatch_sky, msg::settings_theme_accent_swatch_ocean,
    msg::settings_theme_accent_swatch_slate, msg::settings_theme_accent_swatch_graphite,
    msg::settings_theme_accent_swatch_silver, msg::settings_theme_accent_swatch_coffee,
    msg::settings_theme_accent_swatch_brown, msg::settings_theme_accent_swatch_copper,
    msg::settings_theme_accent_swatch_gold, msg::settings_theme_accent_swatch_white,
    msg::settings_theme_accent_swatch_periwinkle, msg::settings_theme_accent_swatch_emerald_green,
    msg::settings_theme_accent_swatch_turquoise, msg::settings_theme_accent_swatch_warm_amber,
    msg::settings_theme_accent_swatch_rose_gold, msg::settings_theme_accent_swatch_midnight_indigo,
    msg::settings_theme_accent_swatch_coral, msg::settings_theme_accent_swatch_aqua_marine,
    msg::settings_theme_accent_swatch_fresh_mint, msg::settings_theme_accent_swatch_electric_lime,
    msg::settings_theme_accent_swatch_indigo, msg::settings_theme_accent_swatch_sea_green,
    msg::settings_theme_accent_swatch_cadet_blue, msg::settings_theme_accent_swatch_burnt_orange,
    msg::settings_theme_accent_swatch_dark_turquoise, msg::settings_theme_accent_swatch_firebrick,
    msg::settings_theme_accent_swatch_olive, msg::settings_theme_accent_swatch_plum,
    msg::settings_theme_accent_swatch_deep_sky, msg::settings_theme_accent_swatch_royal_purple,
];
// ---- end theme-accent slice

// ---- theme-modes slice
/// The theme's mode for the stored one (the two lists share Litefin's order).
pub(crate) fn theme_mode(m: ThemeMode) -> crate::ui::theme::Mode {
    crate::ui::theme::Mode::ALL[ThemeMode::LADDER.iter().position(|x| *x == m).unwrap_or(0)]
}
/// Whether the viewer's Theme Mode offers the switch `key`, as Litefin shows it: Lighter
/// Background where the mode has a lighter shade, Override Theme Color where it has a signature
/// colour; `None` for any other row.
fn theme_mode_offers(key: &str) -> Option<bool> {
    let mode = || theme_mode(crate::catalog::session::peek().ui_prefs.theme_mode);
    match key {
        "lighter_background" => Some(mode().offers_lighter()),
        "signature_accent" => Some(mode().signature().is_some()),
        _ => None,
    }
}
// ---- end theme-modes slice

// ---- osd-features slice
/// Confirm on Exit leads the Controls page, as it leads Litefin's Controls tab.
const OSD_FEATURES_PLACES: [(&str, Option<&str>); 1] = [("confirm_exit", None)];
// ---- end osd-features slice

// ---- display-look slice
/// The Display settings as `ui::theme::Look` wears them (each list in the same order as its
/// option type's `LADDER`).
pub(crate) fn display_look(p: &UiPrefs) -> crate::ui::theme::Look {
    use crate::ui::theme::{ButtonStyle as B, FocusBorder as F, IconStyle as S, IconVariant as V, Loader as L, Look};
    Look {
        buttons: B::ALL[usize::from(pick(&ButtonStyle::LADDER, p.button_style))],
        hide_unfocused_borders: p.hide_unfocused_borders,
        focus_border: F::ALL[usize::from(pick(&FocusBorderStyle::LADDER, p.focus_border_style))],
        loader: L::ALL[usize::from(pick(&LoaderStyle::LADDER, p.loader_style))],
        icon_style: S::ALL[usize::from(pick(&IconStyle::LADDER, p.icon_style))],
        icon_variant: V::ALL[usize::from(pick(&IconVariant::LADDER, p.icon_variant))],
        text_scale: p.text_scale.0,
    }
}
// ---- end display-look slice

// ---- subtitles-osd slice: the option labels its rows share. Numbers and units are not translated,
// as Litefin's sliders print them.
/// `Percent::LADDER`'s labels.
const PERCENT: &[fn() -> &'static str] = &[|| "0%", || "5%", || "10%", || "15%", || "20%", || "25%", || "30%", || "35%",
    || "40%", || "45%", || "50%", || "55%", || "60%", || "65%", || "70%", || "75%", || "80%", || "85%", || "90%", || "95%",
    || "100%"];
/// `AssThickness::LADDER`'s labels.
const THICKNESS: &[fn() -> &'static str] = &[|| "0.0 px", || "0.5 px", || "1.0 px", || "1.5 px", || "2.0 px", || "2.5 px",
    || "3.0 px", || "3.5 px", || "4.0 px", || "4.5 px", || "5.0 px"];
// ---- end subtitles-osd slice

// ---- seerr-discover slice
/// The rows that are Seerr's: listed only while Seerr is connected for the viewer.
const SEERR_ROWS: [&str; 3] = ["seerr_recommendations", "watch_providers", "watch_region"];
/// A row a category page lists now: Seerr's only while Seerr is connected for the viewer, and
/// Reverse Proxy Headers only while there is a server to set them for (`jf::store::this_server`:
/// the one signed in to, or the address the sign-in page opened them for).
pub(crate) fn listed(r: &UiPrefRow) -> bool {
    #[cfg(test)]
    if SEERR_LISTED.with(std::cell::Cell::get) { return true; }
    if let Some(offered) = theme_mode_offers(r.key) { return offered; } // theme-modes slice
    if let Some(offered) = display_misc_offers(r.key) { return offered; } // display-misc slice
    if let Some(offered) = details_features_offers(r.key) { return offered; } // details-features slice
    if let Some(offered) = home_layouts_offers(r.key) { return offered; } // home-layouts slice
    if let Some(offered) = library_modes_offers(r.key) { return offered; } // library-modes slice
    // connection-features slice: a server's headers, while there is a server to set them for
    if r.key == "proxy_headers" { return crate::jf::store::this_server().is_some(); }
    !SEERR_ROWS.contains(&r.key) || crate::seerr::live::connected()
}
#[cfg(test)]
thread_local! {
    // TEST ONLY: the Settings sweeps list Seerr's rows on this thread as if Seerr were connected.
    static SEERR_LISTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// While held, this thread's category pages list Seerr's rows as if Seerr were connected, so the
/// Settings sweeps (every row listed once, every detail line fits) cover them.
#[cfg(test)]
pub(crate) struct SeerrRowsListed;
#[cfg(test)]
pub(crate) fn list_seerr_rows_for_test() -> SeerrRowsListed {
    SEERR_LISTED.with(|c| c.set(true));
    SeerrRowsListed
}
#[cfg(test)]
impl Drop for SeerrRowsListed {
    fn drop(&mut self) {
        SEERR_LISTED.with(|c| c.set(false));
    }
}
/// [`crate::catalog::session::ui_prefs::WATCH_REGIONS`]' labels: the codes themselves.
const REGIONS: &[fn() -> &'static str] = &[|| "AR", || "AT", || "AU", || "BE", || "BR", || "BY", || "CA", || "CH", || "CL",
    || "CO", || "CZ", || "DE", || "DK", || "ES", || "FI", || "FR", || "GB", || "HU", || "IE", || "IN", || "IT", || "JP", || "KR",
    || "MX", || "NL", || "NO", || "NZ", || "PL", || "PT", || "RO", || "RU", || "SE", || "TR", || "UA", || "US", || "ZA"];
// ---- end seerr-discover slice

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

// look-settings slice: Sidebar Order's places, 1 at the top; Home and Settings cannot be hidden.
const PLACES: &[fn() -> &'static str] = &[|| "1", || "2", || "3", || "4", || "5", || "6"];
const PLACES_OR_HIDDEN: &[fn() -> &'static str] = &[|| "1", || "2", || "3", || "4", || "5", || "6", msg::settings_look_place_hidden];

// ---- home-rows slice
/// Where the slice's rows stand on the Home page: after this row, in table order.
const HOME_ROWS_AFTER: &str = "home_rows_limit";
const HOME_ROWS: [&str; 12] = ["reco_rows", "because_you_watched", "reco_actors", "reco_directors", "reco_studios", "reco_genres",
    "reco_row_count", "collection_rows", "trending_movies", "trending_series", "trending_collection_name", "custom_collections"];

/// `rows` with the slice's rows moved, in their order, right after [`HOME_ROWS_AFTER`]; on a page
/// without it they keep their table place.
fn seat_home_rows(rows: Vec<(usize, &'static UiPrefRow)>) -> Vec<(usize, &'static UiPrefRow)> {
    if !rows.iter().any(|(_, r)| r.key == HOME_ROWS_AFTER) {
        return rows;
    }
    let (mut mine, mut rest): (Vec<_>, Vec<_>) = rows.into_iter().partition(|(_, r)| HOME_ROWS.contains(&r.key));
    mine.sort_by_key(|(_, r)| HOME_ROWS.iter().position(|k| *k == r.key));
    let at = rest.iter().position(|(_, r)| r.key == HOME_ROWS_AFTER).map_or(0, |i| i + 1);
    rest.splice(at..at, mine);
    rest
}

/// A Trending row's choice as an option index: None, Auto, Top rated, then 3 for a collection.
/// `uiprefs=trending_movies=<n>` presets one of the first three.
fn trending_option(choice: &TrendingCollection) -> u8 {
    match choice {
        TrendingCollection::None => 0,
        TrendingCollection::Auto => 1,
        TrendingCollection::TopRated => 2,
        TrendingCollection::Collection(_) => 3,
    }
}
fn set_trending(choice: &mut TrendingCollection, v: u8) {
    match v {
        0 => *choice = TrendingCollection::None,
        1 => *choice = TrendingCollection::Auto,
        2 => *choice = TrendingCollection::TopRated,
        // a collection is picked on its page, by its id
        _ => {}
    }
}

/// A Trending row's read-out: its option, or the picked collection's name (the server's text).
fn trending_readout(choice: &TrendingCollection) -> (String, bool) {
    match choice {
        TrendingCollection::None => (msg::home_rows_settings_none().to_string(), false),
        TrendingCollection::Auto => (msg::home_rows_settings_auto().to_string(), false),
        TrendingCollection::TopRated => (msg::home_rows_settings_top_rated().to_string(), false),
        TrendingCollection::Collection(pick) => (pick.name.clone(), true),
    }
}
// ---- end home-rows slice

/// Litefin's Display tab, in its order: the Display page lists its rows by their place here, over
/// the seats the slices that added them made (several of them wanted the top of the page). App
/// Language and the other local rows stand above them; a row not named here follows, in table order.
const DISPLAY_ORDER: &[&str] = &["favorite_languages", "text_scale", "fallback_font", "icon_style", "icon_variant",
    "image_quality", "details_image_quality", "theme_mode", "theme_color", "lighter_background", "signature_accent",
    "loader_style", "button_style", "hide_unfocused_borders", "focus_border_style", "rounded_corners", "time_format",
    "time_source", "timezone_offset", "screensaver_delay", "screensaver_style", "backdrop_dim", "backdrop_hide_text",
    "backdrop_use_logo", "screensaver_playback", "wol_on_startup", "wol_on_timeout", "wol_on_discovery",
    "wol_extended_wait", "wol_mac"];

/// The production row named `key`.
pub(crate) fn row(key: &str) -> Option<&'static UiPrefRow> {
    UI_PREF_ROWS.iter().find(|r| r.key == key)
}

/// `table`'s rows for `category`, with each row's position in `table` (its focus key's offset), in
/// the order the page lists them: table order, except that the rows [`LITEFIN_ORDER`] and then
/// [`PLAYBACK_ORDER`] name come first, in their order.
pub(crate) fn rows_in(table: &'static [UiPrefRow], category: SettingsCategory) -> impl Iterator<Item = (usize, &'static UiPrefRow)> {
    let mut rows: Vec<_> = table.iter().enumerate().filter(|(_, r)| r.category == category && listed(r)).collect();
    rows.sort_by_key(|(_, r)| LITEFIN_ORDER.iter().chain(PLAYBACK_ORDER).position(|k| *k == r.key).unwrap_or(usize::MAX));
    let rows = seat_browse_look(rows, &BROWSE_LOOK_PLACES);
    let rows = seat_browse_look(rows, &OSD_FEATURES_PLACES); // osd-features slice
    let rows = seat_home_rows(rows);
    let rows = seat_browse_look(rows, &CONTROLS_DEBUG_PLACES); // controls-debug slice
    let rows = seat_browse_look(rows, &SIDEBAR_FEATURES_PLACES); // sidebar-features slice
    let rows = seat_browse_look(rows, &DETAILS_FEATURES_PLACES); // details-features slice
    let rows = seat_browse_look(rows, &PROFILES_LIBRARY_PLACES); // profiles-library slice
    let rows = seat_browse_look(rows, &PLAYER_EXTRAS_PLACES); // player-extras slice
    let rows = seat_library_modes(rows); // library-modes slice
    let rows = seat_display_misc(rows); // display-misc slice
    let mut rows = seat_browse_look(rows, &HOME_LAYOUTS_PLACES); // home-layouts slice
    // Litefin's Display tab in its order, over every slice's seat on that page
    if category == SettingsCategory::Display {
        rows.sort_by_key(|(_, r)| DISPLAY_ORDER.iter().position(|k| *k == r.key).unwrap_or(usize::MAX));
    }
    rows.into_iter()
}

impl UiPrefRow {
    pub(crate) fn choice(&self) -> Option<&'static [fn() -> &'static str]> {
        match self.kind {
            UiPrefKind::Choice(options) => Some(options),
            UiPrefKind::Toggle | UiPrefKind::Page { .. } | UiPrefKind::Action(_) => None,
        }
    }

    /// The row flips in place (rather than opening a page).
    pub(crate) fn toggles(&self) -> bool {
        matches!(self.kind, UiPrefKind::Toggle | UiPrefKind::Action(_))
    }

    /// What activating the row does: open its picker or page, or flip it in place.
    pub(crate) fn activation(&self) -> RowKind<SettingsPage> {
        match self.kind {
            UiPrefKind::Choice(_) => RowKind::Nav(SettingsPage::Picker(PickerKind::Ui(self.key))),
            UiPrefKind::Toggle => RowKind::Toggle,
            UiPrefKind::Page { page, .. } => RowKind::Nav(page),
            UiPrefKind::Action(_) => RowKind::Button,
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
            UiPrefKind::Action(label) => row.value(label()),
            UiPrefKind::Page { value, .. } => {
                let (text, server) = value(prefs);
                let row = row.value(text);
                if server { row.server_value() } else { row }
            }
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
            // home-rows slice: a door onto its own page edits nothing here; library-modes slice: nor
            // does a press (it carries no value: its own test)
            if matches!(r.kind, UiPrefKind::Page { .. } | UiPrefKind::Action(_)) { continue; }
            let n = r.choice().map_or(2, |o| o.len());
            for v in 0..n as u8 {
                let mut p = UiPrefs::default();
                (r.set)(&mut p, v);
                assert_eq!((r.get)(&p), v, "{} value {v}", r.key);
            }
            assert!(((r.get)(&UiPrefs::default()) as usize) < n, "{}: the default is one of the options", r.key);
            // Skip back follows Skip forward until it is picked, so picking any length pins it; the
            // playback-tech slice's two HDR opacities follow their SDR rows the same way
            if !matches!(r.key, "skip_back" | "subtitle_text_opacity_hdr" | "subtitle_pgs_opacity_hdr") {
                let mut p = UiPrefs::default();
                (r.set)(&mut p, (r.get)(&UiPrefs::default()));
                assert_eq!(p, UiPrefs::default(), "{}: the default reads back as itself", r.key);
            }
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

    // ---- seerr-discover slice

    /// Seerr's three Details rows are listed, after the rest, only while Seerr is connected for the
    /// viewer; their defaults are Litefin's (recommendations on, services off) and the country is the
    /// TV's own until one is picked.
    #[test]
    fn the_seerr_rows_are_listed_only_while_seerr_is_connected() {
        let _g = nj_base::testlock::serial();
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = || rows_in(UI_PREF_ROWS, SettingsCategory::Details).map(|(_, r)| r.key).collect::<Vec<_>>();
        crate::seerr::store::set(Default::default());
        assert!(!keys().iter().any(|k| SEERR_ROWS.contains(k)), "Seerr off: the page is as before");
        {
            let _listed = list_seerr_rows_for_test();
            assert_eq!(keys()[keys().len() - 3..], SEERR_ROWS);
        }
        let p = UiPrefs::default();
        let read = |key| { let t = row(key).unwrap().table_row(&p); t.value.map(|v| v.to_string()).or(t.toggle.map(|on| on.to_string())).unwrap() };
        assert_eq!(read("seerr_recommendations"), "true");
        assert_eq!(read("watch_providers"), "false");
        assert_eq!(read("watch_region"), p.watch_region());
        let r = row("watch_region").unwrap();
        let labels: Vec<&str> = r.choice().unwrap().iter().map(|label| label()).collect();
        assert_eq!(labels, crate::catalog::session::ui_prefs::WATCH_REGIONS, "each label names the country it stores");
        let mut q = UiPrefs::default();
        (r.set)(&mut q, crate::catalog::session::ui_prefs::WATCH_REGIONS.iter().position(|c| *c == "DE").unwrap() as u8);
        let own = p.watch_region().to_owned();
        assert_eq!(q.watch_region.as_deref(), (own != "DE").then_some("DE"));
        (r.set)(&mut q, (r.get)(&UiPrefs::default()));
        assert_eq!(q.watch_region, None, "picking the TV's own country follows the locale again");
    }

    // ---- home-details slice

    /// Litefin's Home and Details tabs, row for row in its order, each editing its own setting.
    #[test]
    fn the_home_and_details_rows_follow_litefins_tabs() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key)
            .filter(|k| !browse_look_key(k) && !HOME_ROWS.contains(k) && !display_misc_key(k) && !sidebar_features_key(k) && !details_features_key(k)
                && !home_layouts_key(k) && !player_extras_key(k) && !library_modes_key(k))
            .collect::<Vec<_>>();
        assert_eq!(keys(SettingsCategory::Home), ["home_initial_focus", "home_rows_limit", "prefer_episode_images", "next_up_days",
            "hide_library_labels", "hero_carousel", "hero_interval", "hero_count", "hero_ignore_watched", "hero_text_titles"]);
        assert_eq!(keys(SettingsCategory::Details), ["score_visibility", "overview_lines", "always_show_more", "hide_original_title",
            "episode_accent", "show_dates", "dates_include_year", "technical_details", "rich_metadata", "hide_cast", "hide_similar"]);
        let mut p = UiPrefs::default();
        let read = |p: &UiPrefs, key| {
            let row = row(key).unwrap();
            let t = row.table_row(p);
            t.value.map(|v| v.to_string()).or(t.toggle.map(|on| on.to_string())).unwrap()
        };
        assert_eq!(read(&p, "home_rows_limit"), "12 items");
        assert_eq!(read(&p, "next_up_days"), "1 year");
        assert_eq!(read(&p, "hero_interval"), "8 seconds");
        assert_eq!(read(&p, "hero_count"), "5");
        assert_eq!(read(&p, "overview_lines"), "6 lines");
        assert_eq!(read(&p, "show_dates"), "Show both");
        assert_eq!(read(&p, "rich_metadata"), "Hide tags only");
        assert_eq!(read(&p, "hero_carousel"), "true", "the carousel is on by default");
        assert_eq!(read(&p, "technical_details"), "true");
        assert_eq!(read(&p, "episode_accent"), "true");
        assert_eq!(read(&p, "hide_cast"), "false");
        (row("hero_carousel").unwrap().set)(&mut p, 0);
        assert!(p.hero_carousel_off, "switching the carousel off stores its opposite");
        (row("next_up_days").unwrap().set)(&mut p, 0);
        assert_eq!(p.next_up_days.0, 0, "Unlimited");
        (row("overview_lines").unwrap().set)(&mut p, 9);
        assert_eq!(p.overview_lines.0, 0, "Unlimited is Litefin's last option");
        (row("hero_count").unwrap().set)(&mut p, 14);
        assert_eq!(p.hero_count.0, 30);
        (row("rich_metadata").unwrap().set)(&mut p, 3);
        assert_eq!(p.rich_metadata, RichMetadata::GenresOnly);
        (row("hide_similar").unwrap().set)(&mut p, 1);
        assert!(p.hide_similar);
        for r in UI_PREF_ROWS {
            if let Some(options) = r.choice() {
                let ladder = match r.key {
                    "home_rows_limit" => HomeRowsLimit::LADDER.len(),
                    "next_up_days" => NextUpDays::LADDER.len(),
                    "hero_interval" => HeroInterval::LADDER.len(),
                    "hero_count" => HeroCount::LADDER.len(),
                    "overview_lines" => OverviewLines::LADDER.len(),
                    "home_initial_focus" => HomeInitialFocus::LADDER.len(),
                    "score_visibility" => ScoreVisibility::LADDER.len(),
                    "show_dates" => ShowDates::LADDER.len(),
                    "rich_metadata" => RichMetadata::LADDER.len(),
                    _ => continue,
                };
                assert_eq!(options.len(), ladder, "{}: one label per option", r.key);
            }
        }
    }

    // ---- look-settings slice

    /// Litefin's Layout and Sidebar tabs, row for row in its order, each editing its own setting.
    #[test]
    fn the_layout_and_sidebar_rows_follow_litefins_tabs() {
        // library-modes slice: whether Items per row is listed follows the live view, which
        // other tests set under the serial lock
        let _serial = nj_base::testlock::serial();
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key).filter(|k| !browse_look_key(k) && !sidebar_features_key(k) && !details_features_key(k) && !profiles_library_key(k) && !home_layouts_key(k) && !library_modes_key(k))
            .collect::<Vec<_>>();
        assert_eq!(keys(SettingsCategory::Layout), ["grid_columns", "swap_episode_titles", "card_labels", "loop_text",
            "hide_episode_counts", "hide_progress_bar", "episode_badges"]);
        assert_eq!(keys(SettingsCategory::Sidebar), ["sidebar_focus", "sidebar_home", "sidebar_favorites", "sidebar_search",
            "sidebar_random", "sidebar_libraries", "sidebar_settings"]);
        let read = |p: &UiPrefs, key| {
            let t = row(key).unwrap().table_row(p);
            t.value.map(|v| v.to_string()).or(t.toggle.map(|on| on.to_string())).unwrap()
        };
        let mut p = UiPrefs::default();
        assert_eq!(read(&p, "grid_columns"), "7");
        assert_eq!(read(&p, "card_labels"), "Title and subtitle");
        assert_eq!(read(&p, "loop_text"), "true", "Litefin loops by default, as this build did");
        assert_eq!(read(&p, "episode_badges"), "true");
        assert_eq!(read(&p, "hide_progress_bar"), "false");
        assert_eq!(read(&p, "sidebar_focus"), "Current page");
        assert_eq!(["sidebar_home", "sidebar_favorites", "sidebar_libraries", "sidebar_settings"].map(|k| read(&p, k)), ["1", "2", "5", "6"]);
        (row("grid_columns").unwrap().set)(&mut p, 0);
        assert_eq!(p.grid_columns.0, 4);
        (row("loop_text").unwrap().set)(&mut p, 0);
        assert!(p.loop_text_off, "switching the loop off stores its opposite");
        (row("episode_badges").unwrap().set)(&mut p, 0);
        assert!(p.episode_badges_off);
        (row("card_labels").unwrap().set)(&mut p, 2);
        assert_eq!(p.card_labels, CardLabels::TitleTwoLines);
        (row("sidebar_focus").unwrap().set)(&mut p, 3);
        assert_eq!(p.sidebar_focus, SidebarFocus::Search);
        (row("sidebar_random").unwrap().set)(&mut p, 6);
        assert_eq!(read(&p, "sidebar_random"), "Hidden");
        (row("sidebar_settings").unwrap().set)(&mut p, 0);
        assert_eq!((read(&p, "sidebar_settings"), read(&p, "sidebar_home")), ("1".into(), "5".into()),
            "the two swap places, on a rail of five with Random hidden");
        assert_eq!(row("sidebar_home").unwrap().choice().unwrap().len(), 6, "Home cannot be hidden");
        assert_eq!(row("sidebar_settings").unwrap().choice().unwrap().len(), 6, "nor can Settings");
        assert_eq!(row("sidebar_search").unwrap().choice().unwrap().len(), 7);
        assert_eq!(row("card_labels").unwrap().choice().unwrap().len(), CardLabels::LADDER.len());
        assert_eq!(row("sidebar_focus").unwrap().choice().unwrap().len(), SidebarFocus::LADDER.len());
        assert_eq!(row("grid_columns").unwrap().choice().unwrap().len(), GridColumns::LADDER.len());
        assert_eq!(RailItem::ALL.len(), 6, "one place row per rail item");
    }

    // ---- subtitles-osd slice

    /// Litefin's Player OSD and Subtitles tabs, row for row in its order, each editing its own
    /// setting, with one label per option.
    #[test]
    fn the_osd_and_subtitles_rows_follow_litefins_tabs() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key).collect::<Vec<_>>();
        // osd-look slice: its look rows among them, in Litefin's places
        // controls-debug slice: Colored buttons reveal OSD after OK shows OSD only, as in Litefin's tab
        assert_eq!(keys(SettingsCategory::Osd), ["osd_layout", "osd_buttons_location", "osd_gradient_opacity", "osd_hide_favorite",
            "osd_hide_info", "osd_hide_back", "osd_combine_skip", "osd_focus_restore", "ok_shows_osd_only", "colour_buttons_reveal",
            "osd_hide_unfocused_progress", "osd_hide_ends_at", "player_cursor", "screen_lock", "hover_trickplay", "osd_hdr_darker_white", "osd_show_logo",
            "osd_logo_size", "osd_hide_year",
            "osd_hide_show_name", "osd_time_display", "osd_track_menu_opacity", "osd_button_style", "osd_focus_border",
            "osd_button_shape", "osd_unfocused_style", "osd_thumb_color", "osd_progress_color", "up_next_style", "up_next_scale"]);
        assert_eq!(keys(SettingsCategory::Subtitles), ["subtitle_delivery", "prefer_external_subtitles", "disable_ass_styling",
            "pgs_engine", "subtitle_custom_size", "subtitle_custom_position", "subtitle_osd_dodging", "subtitle_overlapping", "subtitle_weight",
            "subtitle_text_color_hdr", "subtitle_override_colors", "subtitle_text_opacity", "subtitle_text_opacity_hdr", "subtitle_pgs_opacity",
            "subtitle_pgs_opacity_hdr", "subtitle_background", "subtitle_background_opacity",
            "subtitle_edge", "subtitle_border_width", "subtitle_border_opacity", "subtitle_shadow_color", "subtitle_shadow_opacity",
            "secondary_subtitle_size", "secondary_subtitle_position", "ass_overrides", "ass_override_fonts",
            "ass_font_scale", "ass_bottom_offset", "ass_override_outline_shadow", "ass_outline", "ass_shadow", "ass_line_height",
            "ass_letter_spacing"]);
        let read = |p: &UiPrefs, key| {
            let t = row(key).unwrap().table_row(p);
            t.value.map(|v| v.to_string()).or(t.toggle.map(|on| on.to_string())).unwrap()
        };
        let p = UiPrefs::default();
        for (key, want) in [("osd_focus_restore", "Always on Play/Pause"), ("player_cursor", "true"), ("osd_logo_size", "Medium"),
            ("osd_time_display", "Total duration"), ("subtitle_custom_size", "Off"), ("subtitle_custom_position", "Off"),
            ("subtitle_override_colors", "true"), ("subtitle_text_opacity", "100%"), ("subtitle_background", "None"),
            ("ass_font_scale", "1.0x"), ("ass_bottom_offset", "0 px"), ("ass_outline", "1.0 px"), ("ass_line_height", "0 px"),
            ("ass_letter_spacing", "0 px"), ("ass_overrides", "false")] {
            assert_eq!(read(&p, key), want, "{key}");
        }
        let mut p = UiPrefs::default();
        (row("player_cursor").unwrap().set)(&mut p, 0);
        assert!(p.player_cursor_off, "switching the cursor off stores its opposite");
        (row("subtitle_override_colors").unwrap().set)(&mut p, 0);
        assert!(p.subtitle_keep_colors);
        (row("subtitle_custom_position").unwrap().set)(&mut p, 1);
        assert_eq!(p.subtitle_custom_position.0, Some(0), "the first value after Off is 0 %");
        (row("ass_bottom_offset").unwrap().set)(&mut p, 34);
        assert_eq!(p.ass_bottom_offset.0, 750);
        (row("ass_shadow").unwrap().set)(&mut p, 10);
        assert_eq!(p.ass_shadow.0, 50, "5.0 px");
        for r in UI_PREF_ROWS {
            let Some(options) = r.choice() else { continue };
            let ladder = match r.key {
                "osd_focus_restore" => OsdFocusRestore::LADDER.len(),
                "osd_logo_size" => OsdLogoSize::LADDER.len(),
                "osd_time_display" => OsdTimeDisplay::LADDER.len(),
                "subtitle_custom_size" => SubtitleCustomSize::LADDER.len(),
                "subtitle_custom_position" => SubtitleCustomPosition::LADDER.len(),
                "subtitle_text_opacity" | "subtitle_pgs_opacity" | "subtitle_background_opacity" | "subtitle_text_opacity_hdr"
                | "subtitle_pgs_opacity_hdr" => Percent::LADDER.len(),
                "subtitle_background" => SubtitleBackground::LADDER.len(),
                "ass_font_scale" => AssFontScale::LADDER.len(),
                "ass_bottom_offset" => AssBottomOffset::LADDER.len(),
                "ass_outline" | "ass_shadow" => AssThickness::LADDER.len(),
                "ass_line_height" => AssLineHeight::LADDER.len(),
                "ass_letter_spacing" => AssLetterSpacing::LADDER.len(),
                _ => continue,
            };
            assert_eq!(options.len(), ladder, "{}: one label per option", r.key);
        }
    }

    // ---- osd-look slice

    /// The Player OSD and Subtitles look rows read out the look every build before them drew, with
    /// one label per option.
    #[test]
    fn the_osd_look_rows_read_out_todays_look() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let read = |p: &UiPrefs, key| {
            let t = row(key).unwrap().table_row(p);
            t.value.map(|v| v.to_string()).or(t.toggle.map(|on| on.to_string())).unwrap()
        };
        let p = UiPrefs::default();
        for (key, want) in [("osd_layout", "Left aligned"), ("osd_gradient_opacity", "75%"), ("osd_track_menu_opacity", "85%"),
            ("osd_button_style", "Follow global"), ("osd_focus_border", "Follow global"), ("osd_button_shape", "Circle"),
            ("osd_unfocused_style", "Icon only"), ("osd_thumb_color", "White"), ("osd_progress_color", "Theme accent"),
            ("up_next_style", "Normal"), ("up_next_scale", "1.0x"), ("subtitle_osd_dodging", "true"), ("subtitle_weight", "Bold"),
            ("subtitle_edge", "Border"), ("subtitle_border_width", "2 px"), ("subtitle_border_opacity", "85%"),
            ("subtitle_shadow_color", "Black")] {
            assert_eq!(read(&p, key), want, "{key}");
        }
        for (key, n) in [("osd_layout", OsdLayout::LADDER.len()), ("osd_gradient_opacity", OsdGradientOpacity::LADDER.len()),
            ("osd_track_menu_opacity", OsdTrackMenuOpacity::LADDER.len()), ("osd_button_style", OsdButtonStyle::LADDER.len()),
            ("osd_focus_border", OsdFocusBorder::LADDER.len()), ("osd_button_shape", OsdButtonShape::LADDER.len()),
            ("osd_unfocused_style", OsdUnfocusedStyle::LADDER.len()), ("osd_thumb_color", OsdThumbColor::LADDER.len()),
            ("osd_progress_color", OsdProgressColor::LADDER.len()), ("up_next_style", UpNextStyle::LADDER.len()),
            ("up_next_scale", UpNextScale::LADDER.len()), ("subtitle_weight", SubtitleWeight::LADDER.len()),
            ("subtitle_edge", SubtitleEdge::LADDER.len()), ("subtitle_border_width", SubtitleBorderWidth::LADDER.len()),
            ("subtitle_border_opacity", SubtitleBorderOpacity::LADDER.len()), ("subtitle_shadow_color", SubtitleShadowColor::LADDER.len())] {
            assert_eq!(row(key).unwrap().choice().unwrap().len(), n, "{key}: one label per option");
        }
        // the opacities are `Percent`s with defaults of their own, so they share its options and labels
        for ladder in [OsdGradientOpacity::LADDER, OsdTrackMenuOpacity::LADDER, SubtitleBorderOpacity::LADDER] {
            assert_eq!(ladder, Percent::LADDER);
        }
        let mut p = UiPrefs::default();
        (row("subtitle_osd_dodging").unwrap().set)(&mut p, 0);
        assert!(p.subtitle_osd_dodging_off, "switching dodging off stores its opposite");
        (row("osd_gradient_opacity").unwrap().set)(&mut p, 0);
        assert_eq!(p.osd_gradient_opacity.0, 0, "0 % is the first option");
        (row("subtitle_shadow_color").unwrap().set)(&mut p, 7);
        assert_eq!(p.subtitle_shadow_color, SubtitleShadowColor::Red);
    }

    /// **Every page's rows at the defaults, in full**: the order each Settings category lists the
    /// local rows in, whatever slice seated them, so a change to the seat tables that moves no row
    /// is proven to move none (and one that does says which page).
    #[test]
    fn every_pages_rows_stand_in_their_order_at_the_defaults() {
        let _serial = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("settings-page-orders");
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key).collect::<Vec<_>>();
        assert_eq!(keys(SettingsCategory::Display), [
            "favorite_languages", "text_scale", "fallback_font", "icon_style", "icon_variant", "image_quality",
            "details_image_quality", "theme_mode", "theme_color", "loader_style", "button_style",
            "hide_unfocused_borders", "focus_border_style", "rounded_corners", "time_format", "time_source",
            "screensaver_delay", "screensaver_style", "backdrop_dim", "backdrop_hide_text", "backdrop_use_logo",
            "screensaver_playback", "wol_on_startup", "wol_on_timeout", "wol_on_discovery", "wol_extended_wait",
            "wol_mac"
        ], "Display");
        assert_eq!(keys(SettingsCategory::Layout), [
            "media_rows_layout", "login_layout", "library_view", "grid_columns", "alpha_position", "card_size",
            "card_label_scale", "swap_episode_titles", "card_labels", "card_label_align", "loop_text", "badge_style",
            "card_ratings", "card_rating_source", "card_rating_icon", "hide_episode_counts", "hide_progress_bar",
            "version_counts", "quality_badges", "episode_badges", "season_badges", "favorite_badges"
        ], "Layout");
        assert_eq!(keys(SettingsCategory::Home), [
            "home_initial_focus", "home_rows_limit", "reco_rows", "because_you_watched", "reco_actors",
            "reco_directors", "reco_studios", "reco_genres", "reco_row_count", "collection_rows", "trending_movies",
            "trending_series", "trending_collection_name", "custom_collections", "prefer_episode_images",
            "next_up_days", "library_thumbs", "hide_library_labels", "hero_carousel", "hero_style", "hero_compact",
            "hero_image_quality", "hero_interval", "hero_count", "hero_ignore_watched", "hero_text_titles",
            "hero_vignette", "hero_zoom", "hero_blurhash_fill", "hero_indicator", "hero_indicator_animation",
            "home_layout"
        ], "Home");
        assert_eq!(keys(SettingsCategory::Details), [
            "details_layout", "episode_details_layout", "episode_layout", "score_visibility", "title_style",
            "overview_lines", "always_show_more", "hide_ghost_mode", "action_tooltips", "hide_original_title",
            "episode_accent", "show_dates", "dates_include_year", "technical_details", "rich_metadata",
            "include_current_episode", "hide_next_up", "hide_cast", "hide_similar"
        ], "Details");
        assert_eq!(keys(SettingsCategory::Sidebar), [
            "sidebar_layout", "sidebar_mode", "sidebar_align", "sidebar_focus", "sidebar_selected",
            "sidebar_unselected", "sidebar_collapsed", "sidebar_expanded", "logo_settings", "keep_sidebar_button",
            "sidebar_back_button", "sidebar_icon_shadows", "sidebar_logo_color", "sidebar_animation_off",
            "collapsed_library_icons", "hide_sidebar_library_header", "sidebar_home", "sidebar_favorites",
            "sidebar_search", "sidebar_random", "sidebar_libraries", "sidebar_settings"
        ], "Sidebar");
        assert_eq!(keys(SettingsCategory::Osd), [
            "osd_layout", "osd_buttons_location", "osd_gradient_opacity", "osd_hide_favorite", "osd_hide_info",
            "osd_hide_back", "osd_combine_skip", "osd_focus_restore", "ok_shows_osd_only", "colour_buttons_reveal",
            "osd_hide_unfocused_progress", "osd_hide_ends_at", "player_cursor", "screen_lock", "hover_trickplay",
            "osd_hdr_darker_white", "osd_show_logo", "osd_logo_size", "osd_hide_year", "osd_hide_show_name",
            "osd_time_display", "osd_track_menu_opacity", "osd_button_style", "osd_focus_border", "osd_button_shape",
            "osd_unfocused_style", "osd_thumb_color", "osd_progress_color", "up_next_style", "up_next_scale"
        ], "Osd");
        assert_eq!(keys(SettingsCategory::Player), [
            "prewarm", "prefer_direct_play_audio", "confirm_exit_player", "confirm_seek_ok", "pause_on_scrub",
            "seek_acceleration", "reset_seek_speed", "skip_back", "resume_rewind", "watched_threshold",
            "next_up_trigger", "trickplay", "pin_subtitle_offset", "max_audio_channels", "transcode_audio_channels",
            "vbr_audio", "segment_source", "intro_segment", "credits_segment", "recap_segment", "preview_segment",
            "force_hevc", "force_hdr", "force_dolby_vision", "force_av_one", "force_vp_nine", "force_dts",
            "force_truehd", "transcode_audio_codec", "force_eac_three", "force_mp_two", "prefer_fmp_four_hls",
            "force_fmp_four_hls"
        ], "Player");
        assert_eq!(keys(SettingsCategory::Subtitles), [
            "subtitle_delivery", "prefer_external_subtitles", "disable_ass_styling", "pgs_engine",
            "subtitle_custom_size", "subtitle_custom_position", "subtitle_osd_dodging", "subtitle_overlapping",
            "subtitle_weight", "subtitle_text_color_hdr", "subtitle_override_colors", "subtitle_text_opacity",
            "subtitle_text_opacity_hdr", "subtitle_pgs_opacity", "subtitle_pgs_opacity_hdr", "subtitle_background",
            "subtitle_background_opacity", "subtitle_edge", "subtitle_border_width", "subtitle_border_opacity",
            "subtitle_shadow_color", "subtitle_shadow_opacity", "secondary_subtitle_size",
            "secondary_subtitle_position", "ass_overrides", "ass_override_fonts", "ass_font_scale",
            "ass_bottom_offset", "ass_override_outline_shadow", "ass_outline", "ass_shadow", "ass_line_height",
            "ass_letter_spacing"
        ], "Subtitles");
        assert_eq!(keys(SettingsCategory::Performance), [
            "use_items_search", "vertical_scroll", "horizontal_scroll", "scroll_smoothing", "scroll_physics",
            "scroll_alignment", "library_page_size", "alpha_quick_jump", "only_blurhash_backdrop",
            "disable_card_scaling", "snap_large_scrolls", "disable_blurhash", "disable_library_blurhash",
            "disable_focus_restore", "disable_home_cache", "disable_library_cache"
        ], "Performance");
        assert_eq!(keys(SettingsCategory::Controls), [
            "confirm_exit", "profiles_on_resume", "scroll_navigation", "focus_first_item", "remote_red",
            "remote_green", "remote_yellow", "remote_blue"
        ], "Controls");
        assert_eq!(keys(SettingsCategory::Plugins), [
            "local_intros", "skip_intro_outro"
        ], "Plugins");
        assert!(keys(SettingsCategory::Account).is_empty(), "Account");
        assert!(keys(SettingsCategory::Libraries).is_empty(), "Libraries");
        assert!(keys(SettingsCategory::About).is_empty(), "About");
        assert_eq!(keys(SettingsCategory::Debug), [
            "debug_logs", "debug_overlay", "debug_overlay_width", "debug_overlay_height", "debug_overlay_position",
            "hud_mode", "hud_position"
        ], "Debug");
    }

    // ---- browse-look slice

    pub(super) fn browse_look_key(key: &str) -> bool {
        ["card_size", "card_label_scale"].contains(&key) || BROWSE_LOOK_PLACES.iter().any(|(k, _)| *k == key)
    }

    // sidebar-features slice
    pub(super) fn sidebar_features_key(key: &str) -> bool {
        SIDEBAR_FEATURES_PLACES.iter().any(|(k, _)| *k == key)
    }

    // profiles-library slice
    pub(super) fn profiles_library_key(key: &str) -> bool {
        key == "alpha_position" || PROFILES_LIBRARY_PLACES.iter().any(|(k, _)| *k == key)
    }

    /// profiles-library slice: Login page layout leads the Layout page and Alphabet selector
    /// position follows Items per row, Alphabet quick-jump follows Items per page on the Performance
    /// page, Litefin's places; each reads today's sign-in and alphabet at its default and writes its
    /// own field.
    #[test]
    fn the_profiles_library_rows_stand_at_litefins_places() {
        use crate::catalog::session::ui_prefs::{AlphaPosition, LoginLayout};
        // library-modes slice: whether Items per row is listed follows the live view, which
        // other tests set under the serial lock
        let _serial = nj_base::testlock::serial();
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key).collect::<Vec<_>>();
        let layout = keys(SettingsCategory::Layout);
        // after Media Rows Layout (home-layouts slice), as Litefin's Layout tab lists it
        assert_eq!(layout[..2], ["media_rows_layout", "login_layout"]);
        let at = |key: &str| layout.iter().position(|k| *k == key).unwrap();
        assert_eq!(at("alpha_position"), at("grid_columns") + 1);
        let performance = keys(SettingsCategory::Performance);
        let at = |key: &str| performance.iter().position(|k| *k == key).unwrap();
        assert_eq!(at("alpha_quick_jump"), at("library_page_size") + 1);
        let defaults = UiPrefs::default();
        let shown = |key| row(key).unwrap().table_row(&defaults);
        let value = |key| shown(key).value.unwrap_or_default();
        assert_eq!(value("login_layout"), "Modern", "the sign-in every build drew (and the household's)");
        assert_eq!(value("alpha_position"), "Top");
        assert_eq!(shown("alpha_quick_jump").toggle, Some(true), "on: a letter jumps, as it always has");
        let mut p = UiPrefs::default();
        (row("login_layout").unwrap().set)(&mut p, 0);
        (row("alpha_position").unwrap().set)(&mut p, 1);
        (row("alpha_quick_jump").unwrap().set)(&mut p, 0);
        assert_eq!((p.login_layout, p.alpha_position, p.alpha_filter), (LoginLayout::Classic, AlphaPosition::Right, true));
        let text = serde_json::to_value(&p).unwrap();
        assert_eq!((text["login_layout"].as_str(), text["alpha_position"].as_str()), (Some("classic"), Some("right")),
            "Litefin's own values");
        assert!(serde_json::to_value(UiPrefs::default()).unwrap().get("login_layout").is_none(), "a default is not written");
    }

    /// Litefin's Layout, Home and Sidebar tabs, row for row in its order around the rows other
    /// slices placed, each new row reading today's look at its default.
    #[test]
    fn the_browse_look_rows_stand_in_litefins_order() {
        // library-modes slice: whether Items per row is listed follows the live view, which
        // other tests set under the serial lock
        let _serial = nj_base::testlock::serial();
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key).filter(|k| !HOME_ROWS.contains(k) && !display_misc_key(k) && !sidebar_features_key(k) && !details_features_key(k) && !profiles_library_key(k) && !home_layouts_key(k) && !library_modes_key(k))
            .collect::<Vec<_>>();
        assert_eq!(keys(SettingsCategory::Layout), ["grid_columns", "card_size", "card_label_scale", "swap_episode_titles", "card_labels",
            "card_label_align", "loop_text", "badge_style", "card_ratings", "card_rating_source", "card_rating_icon",
            "hide_episode_counts", "hide_progress_bar", "quality_badges", "episode_badges", "season_badges", "favorite_badges"]);
        assert_eq!(keys(SettingsCategory::Home), ["home_initial_focus", "home_rows_limit", "prefer_episode_images", "next_up_days",
            "hide_library_labels", "hero_carousel", "hero_interval", "hero_count", "hero_ignore_watched", "hero_text_titles",
            "hero_vignette", "hero_zoom", "hero_blurhash_fill", "hero_indicator", "hero_indicator_animation"]);
        assert_eq!(keys(SettingsCategory::Sidebar), ["sidebar_align", "sidebar_focus", "sidebar_selected", "sidebar_unselected",
            "sidebar_collapsed", "sidebar_icon_shadows", "sidebar_animation_off", "sidebar_home", "sidebar_favorites",
            "sidebar_search", "sidebar_random", "sidebar_libraries", "sidebar_settings"]);
        assert!(BROWSE_LOOK_PLACES.iter().all(|(k, _)| row(k).is_some()), "every placed row is a row");
        let p = UiPrefs::default();
        let read = |key| { let t = row(key).unwrap().table_row(&p); t.value.map(|v| v.to_string()).or(t.toggle.map(|on| on.to_string())).unwrap() };
        for (key, want) in [("card_size", "100%"), ("card_label_scale", "100%"), ("card_label_align", "Start"), ("badge_style", "Auto"), ("card_ratings", "false"),
            ("card_rating_source", "Community"), ("card_rating_icon", "Star"), ("quality_badges", "false"), ("season_badges", "false"),
            ("favorite_badges", "false"), ("hero_vignette", "Transparent"), ("hero_zoom", "true"), ("hero_blurhash_fill", "false"),
            ("hero_indicator", "Dots"), ("hero_indicator_animation", "false"), ("sidebar_align", "Center"),
            ("sidebar_selected", "White"), ("sidebar_unselected", "Grey"), ("sidebar_collapsed", "Transparent"),
            ("sidebar_icon_shadows", "false"), ("sidebar_animation_off", "false")] {
            assert_eq!(read(key), want, "{key}");
        }
        let mut q = UiPrefs::default();
        (row("hero_zoom").unwrap().set)(&mut q, 0);
        assert!(q.hero_zoom_off, "switching the zoom off stores its opposite");
        (row("card_size").unwrap().set)(&mut q, 10);
        assert_eq!(q.card_size.0, 150);
        (row("card_label_scale").unwrap().set)(&mut q, 4);
        assert_eq!(q.card_label_scale.0, 120);
        (row("hero_vignette").unwrap().set)(&mut q, 7);
        assert_eq!(q.hero_vignette.0, 70);
        (row("sidebar_collapsed").unwrap().set)(&mut q, 3);
        assert_eq!(q.sidebar_collapsed, SidebarCollapsed::TintedSemi);
        let ladders = [("card_size", CardSize::LADDER.len()), ("card_label_scale", CardLabelScale::LADDER.len()),
            ("card_label_align", CardLabelAlign::LADDER.len()),
            ("badge_style", BadgeStyle::LADDER.len()), ("card_rating_source", CardRatingSource::LADDER.len()),
            ("card_rating_icon", CardRatingIcon::LADDER.len()), ("hero_vignette", HeroVignette::LADDER.len()),
            ("hero_indicator", HeroIndicator::LADDER.len()), ("sidebar_align", SidebarAlign::LADDER.len()),
            ("sidebar_selected", SidebarSelected::LADDER.len()), ("sidebar_unselected", SidebarUnselected::LADDER.len()),
            ("sidebar_collapsed", SidebarCollapsed::LADDER.len())];
        for (key, n) in ladders {
            assert_eq!(row(key).unwrap().choice().unwrap().len(), n, "{key}: one label per option");
        }
    }

    // ---- playback-look slice

    /// The Playback page lists every row in Litefin's tab order, the slice's at their places; each
    /// reads out what JellyRust did before it, with one label per option, and writes its own field.
    #[test]
    fn the_playback_look_rows_sit_at_litefins_places_and_read_out_todays_behaviour() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        assert_eq!(rows_in(UI_PREF_ROWS, SettingsCategory::Player).map(|(_, r)| r.key).collect::<Vec<_>>(), ["prewarm",
            "prefer_direct_play_audio", "confirm_exit_player", "confirm_seek_ok", "pause_on_scrub",
            "seek_acceleration", "reset_seek_speed", "skip_back", "resume_rewind", "watched_threshold", "next_up_trigger", "trickplay",
            "pin_subtitle_offset", "max_audio_channels", "transcode_audio_channels", "vbr_audio", "segment_source", "intro_segment",
            "credits_segment", "recap_segment", "preview_segment", "force_hevc", "force_hdr", "force_dolby_vision",
            "force_av_one", "force_vp_nine", "force_dts", "force_truehd", "transcode_audio_codec", "force_eac_three",
            // playback-tech slice
            "force_mp_two", "prefer_fmp_four_hls", "force_fmp_four_hls"]);
        let read = |p: &UiPrefs, key| {
            let t = row(key).unwrap().table_row(p);
            t.value.map(|v| v.to_string()).or(t.toggle.map(|on| on.to_string())).unwrap()
        };
        let p = UiPrefs::default();
        for (key, want) in [("confirm_exit_player", "false"), ("pin_subtitle_offset", "true"), ("force_hevc", "Auto"),
            ("force_hdr", "Auto"), ("force_dolby_vision", "Auto"), ("force_av_one", "Auto"), ("force_vp_nine", "Auto"),
            ("force_dts", "Auto"), ("force_truehd", "Auto"), ("force_eac_three", "Auto"), ("subtitle_delivery", "Client renders"),
            ("pgs_engine", "Client rendering")] {
            assert_eq!(read(&p, key), want, "{key}");
        }
        for (key, n) in [("force_hevc", 3), ("force_hdr", 3), ("force_dolby_vision", 3), ("force_av_one", 3), ("force_vp_nine", 3),
            ("force_dts", 3), ("force_truehd", TrueHdForce::LADDER.len()), ("force_eac_three", ForceState::LADDER.len()),
            ("subtitle_delivery", SubtitleBurnIn::LADDER.len()), ("pgs_engine", PgsMode::LADDER.len())] {
            assert_eq!(row(key).unwrap().choice().unwrap().len(), n, "{key}: one label per option");
        }
        let mut p = UiPrefs::default();
        (row("pin_subtitle_offset").unwrap().set)(&mut p, 0);
        assert!(p.subtitle_offset_unpinned, "unpinning stores its opposite");
        (row("force_av_one").unwrap().set)(&mut p, 1);
        (row("force_vp_nine").unwrap().set)(&mut p, 2);
        (row("force_truehd").unwrap().set)(&mut p, 1);
        (row("force_eac_three").unwrap().set)(&mut p, 2);
        assert_eq!((p.force_av1, p.force_vp9, p.force_truehd.0, p.force_eac3),
            (ForceState::Enable, ForceState::Disable, ForceState::Disable, ForceState::Disable));
        (row("subtitle_delivery").unwrap().set)(&mut p, 1);
        (row("pgs_engine").unwrap().set)(&mut p, 2);
        assert_eq!((p.subtitle_burn_in, p.pgs_mode), (SubtitleBurnIn::Complex, PgsMode::Disable));
        assert_eq!(row("subtitle_delivery").unwrap().category, SettingsCategory::Subtitles);
    }

    // ---- theme-accent slice
    /// Litefin's Display tab: Theme color, then Rounded corners, both ahead of Time Format; the
    /// defaults read out as every build before them drew, and a pick stores Litefin's code.
    #[test]
    fn the_theme_accent_rows_lead_the_display_page() {
        // theme-modes slice: the page lists Theme Mode's switches by the session's mode
        // (`theme_mode_offers`), so it reads a scratch session no other test is writing
        let _serial = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("theme-accent-display");
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = rows_in(UI_PREF_ROWS, SettingsCategory::Display).map(|(_, r)| r.key).collect::<Vec<_>>();
        // display-misc slice: its rows stand at their own places (its own test), so leave them out
        let keys: Vec<_> = keys.into_iter().filter(|k| !display_misc_key(k)).collect();
        assert_eq!(keys, ["favorite_languages", "text_scale", "icon_style", "icon_variant", "theme_mode", "theme_color",
            "loader_style", "button_style", "hide_unfocused_borders", "focus_border_style", "rounded_corners", "time_format",
            "wol_on_startup", "wol_on_timeout", "wol_on_discovery", "wol_extended_wait", "wol_mac"],
            "Litefin's Display tab (DISPLAY_ORDER): Favorite Languages, Text scale and the icon rows, Theme Mode, the button and \
            border rows before Rounded corners, Wake-on-LAN at the end");
        let read = |p: &UiPrefs, key| {
            let t = row(key).unwrap().table_row(p);
            t.value.map(|v| v.to_string()).or(t.toggle.map(|on| on.to_string())).unwrap()
        };
        let mut p = UiPrefs::default();
        assert_eq!((read(&p, "theme_color"), read(&p, "rounded_corners")), ("Litefin Purple Blue".to_string(), "true".to_string()));
        assert_eq!(row(THEME_COLOR).unwrap().choice().unwrap().len(), crate::ui::theme::SWATCHES.len(), "one name per swatch");
        (row(THEME_COLOR).unwrap().set)(&mut p, 13);
        (row("rounded_corners").unwrap().set)(&mut p, 0);
        assert_eq!((p.theme_color.as_deref(), p.rounded_corners_off), (Some("#ffeb3b"), true));
        assert_eq!((read(&p, "theme_color"), theme_swatch(&p)), ("Yellow".to_string(), 13));
        p.theme_color = Some("#123456".into());
        assert_eq!(theme_swatch(&p), 0, "a code the picker does not offer is drawn as the default accent");
        let activation = row(THEME_COLOR).unwrap().activation();
        assert_eq!(activation, RowKind::Nav(SettingsPage::Picker(PickerKind::Ui(THEME_COLOR))), "its picker is the swatch grid's page");
    }

    // ---- playback-features slice

    /// Instant playback and Prefer direct play audio head the Playback page and Segment data source
    /// stands before the segment actions, as in Litefin's tab; each reads out Litefin's default and
    /// writes its own field (a switch that is on by default stored as its opposite).
    #[test]
    fn the_playback_features_rows_sit_at_litefins_places_with_litefins_defaults() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys: Vec<&str> = rows_in(UI_PREF_ROWS, SettingsCategory::Player).map(|(_, r)| r.key).collect();
        assert_eq!(keys[..2], ["prewarm", "prefer_direct_play_audio"]);
        let at = |k: &str| keys.iter().position(|x| *x == k).unwrap();
        assert_eq!(at("segment_source") + 1, at("intro_segment"));
        assert_eq!(at("vbr_audio") + 1, at("segment_source"));
        let p = UiPrefs::default();
        let shown = |key| row(key).unwrap().table_row(&p);
        assert_eq!((shown("prewarm").toggle, shown("prefer_direct_play_audio").toggle), (Some(true), Some(true)));
        assert_eq!(shown("segment_source").value.as_deref(), Some("Server and chapters"));
        assert_eq!(row("segment_source").unwrap().choice().unwrap().len(), SegmentSource::LADDER.len());
        let mut p = UiPrefs::default();
        (row("prewarm").unwrap().set)(&mut p, 0);
        (row("prefer_direct_play_audio").unwrap().set)(&mut p, 0);
        (row("segment_source").unwrap().set)(&mut p, 2);
        assert!(p.prewarm_off && p.prefer_dp_audio_off);
        assert_eq!(p.segment_source, SegmentSource::Chapters);
    }

    // ---- performance-fixed slice

    /// Every Performance row reads out today's behaviour at its default, and each of its values
    /// writes its own field and nothing else; the scroll rows reach `ui::scroll_motion` as the
    /// default motion until one moves.
    #[test]
    fn the_performance_rows_read_out_todays_behaviour_and_write_their_own_fields() {
        use crate::ui::scroll_motion::{Curve, Pace, ScrollMotion};
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let p = UiPrefs::default();
        let shown = |key| row(key).unwrap().table_row(&p);
        let value = |key| shown(key).value.unwrap_or_default();
        assert_eq!([value("vertical_scroll"), value("horizontal_scroll"), value("scroll_smoothing"), value("scroll_physics"),
            value("scroll_alignment"), value("library_page_size")],
            ["Smooth (native)", "Smooth (native)", "Smooth (default)", "Spring (Apple TV, default)", "Top (classic)", "60"]);
        for key in ["only_blurhash_backdrop", "disable_blurhash", "disable_focus_restore", "disable_home_cache", "disable_library_cache"] {
            assert_eq!(shown(key).toggle, Some(false), "{key}: off is today's behaviour");
        }
        assert_eq!(shown("use_items_search").toggle, Some(true), "the Items API search is today's");
        let mut hints = UiPrefs::default();
        (row("use_items_search").unwrap().set)(&mut hints, 0);
        assert!(hints.search_hints, "off asks Search Hints");
        assert_eq!(scroll_motion(&p), ScrollMotion::default());
        let performance: Vec<_> = rows_in(UI_PREF_ROWS, SettingsCategory::Performance)
            .filter(|(_, r)| !details_features_key(r.key) && !profiles_library_key(r.key) && !home_layouts_key(r.key) && !library_modes_key(r.key)).collect();
        assert_eq!(performance.len(), 12);
        for (_, r) in &performance {
            for v in 0..r.choice().map_or(2, |o| o.len()) as u8 {
                let mut p = UiPrefs::default();
                (r.set)(&mut p, v);
                assert_eq!((r.get)(&p), v, "{}={v} round-trips", r.key);
                let touched = performance.iter().filter(|(_, o)| (o.get)(&p) != (o.get)(&UiPrefs::default())).count();
                assert!(touched <= 1, "{}={v} writes only its own field", r.key);
            }
        }
        let mut p = UiPrefs::default();
        for (key, v) in [("vertical_scroll", 1), ("scroll_smoothing", 3), ("scroll_physics", 4), ("library_page_size", 0)] {
            (row(key).unwrap().set)(&mut p, v);
        }
        assert_eq!(scroll_motion(&p), ScrollMotion { vertical_instant: true, horizontal_instant: false, pace: Pace::Slower,
            curve: Curve::Fling, snap_large: false });
        assert_eq!(p.library_page_size.0, 25);
    }

    // ---- osd-features slice

    /// The slice's rows stand at Litefin's places on the Player OSD, Playback and Controls pages,
    /// read out Litefin's defaults (the three Hide switches and Pause while scrubbing on) and each
    /// write only its own field.
    #[test]
    fn the_osd_features_rows_sit_at_litefins_places_with_litefins_defaults() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key).collect::<Vec<_>>();
        assert_eq!(keys(SettingsCategory::Controls)[0], "confirm_exit", "Confirm on Exit leads the Controls page");
        let p = UiPrefs::default();
        let shown = |key| row(key).unwrap().table_row(&p);
        assert_eq!(shown("osd_buttons_location").value.as_deref(), Some("Above seek bar"));
        for (key, on) in [("osd_hide_favorite", true), ("osd_hide_info", true), ("osd_hide_back", true),
            ("osd_combine_skip", false), ("hover_trickplay", false), ("confirm_seek_ok", false), ("pause_on_scrub", true),
            ("reset_seek_speed", false), ("confirm_exit", false)] {
            assert_eq!(shown(key).toggle, Some(on), "{key}");
        }
        assert_eq!(row("osd_buttons_location").unwrap().choice().unwrap().len(), OsdButtonsLocation::LADDER.len());
        let flip = |key: &str| {
            let r = row(key).unwrap();
            let mut q = UiPrefs::default();
            let v = u8::from((r.get)(&q) == 0);
            (r.set)(&mut q, v);
            q
        };
        assert_eq!(flip("osd_buttons_location").osd_buttons_location, OsdButtonsLocation::Below);
        let only = |q: UiPrefs, edit: fn(&mut UiPrefs)| { let mut want = UiPrefs::default(); edit(&mut want); q == want };
        assert!(only(flip("osd_hide_favorite"), |p| p.osd_show_favorite = true));
        assert!(only(flip("osd_hide_info"), |p| p.osd_show_info = true));
        assert!(only(flip("osd_hide_back"), |p| p.osd_show_back = true));
        assert!(only(flip("osd_combine_skip"), |p| p.osd_combine_skip = true));
        assert!(only(flip("hover_trickplay"), |p| p.hover_trickplay = true));
        assert!(only(flip("confirm_seek_ok"), |p| p.confirm_seek_ok = true));
        assert!(only(flip("pause_on_scrub"), |p| p.scrub_pause_off = true));
        assert!(only(flip("reset_seek_speed"), |p| p.reset_seek_speed = true));
        assert!(only(flip("confirm_exit"), |p| p.confirm_exit = true));
    }

    // ---- controls-debug slice

    /// The slice's rows read out what every build did at their defaults (no colour button action,
    /// the wheel stepping focus, the app resuming where it was, Skip Intro on, the event log on,
    /// no overlay, Stats for nerds full at the top left), with one label per option, and each
    /// value writes its own field and nothing else.
    #[test]
    fn the_controls_debug_rows_read_out_todays_behaviour_and_write_their_own_fields() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let p = UiPrefs::default();
        let shown = |key| row(key).unwrap().table_row(&p);
        for key in ["remote_red", "remote_green", "remote_yellow", "remote_blue"] {
            assert_eq!(shown(key).value.as_deref(), Some("None"), "{key}");
            assert_eq!(row(key).unwrap().choice().unwrap().len(), ColourAction::LADDER.len(), "{key}: one label per action");
        }
        for (key, on) in [("profiles_on_resume", false), ("scroll_navigation", true), ("colour_buttons_reveal", true),
            ("skip_intro_outro", true), ("debug_logs", true), ("debug_overlay", false)] {
            assert_eq!(shown(key).toggle, Some(on), "{key}");
        }
        for (key, want) in [("debug_overlay_width", "Small"), ("debug_overlay_height", "Small"),
            ("debug_overlay_position", "Bottom right"), ("hud_mode", "Full"), ("hud_position", "Top left")] {
            assert_eq!(shown(key).value.as_deref(), Some(want), "{key}");
        }
        for (key, n) in [("debug_overlay_width", OverlaySize::LADDER.len()), ("debug_overlay_height", OverlaySize::LADDER.len()),
            ("debug_overlay_position", OverlayPosition::LADDER.len()), ("hud_mode", HudMode::LADDER.len()),
            ("hud_position", HudPosition::LADDER.len())] {
            assert_eq!(row(key).unwrap().choice().unwrap().len(), n, "{key}: one label per option");
        }
        // the slice's own block, first row to last: a block appended after it is not this test's
        let at = |key: &str| UI_PREF_ROWS.iter().position(|r| r.key == key).unwrap();
        let mine: Vec<_> = UI_PREF_ROWS[at("profiles_on_resume")..=at("hud_position")].iter().collect();
        assert_eq!(mine.len(), 15);
        for r in &mine {
            for v in 0..r.choice().map_or(2, |o| o.len()) as u8 {
                let mut p = UiPrefs::default();
                (r.set)(&mut p, v);
                assert_eq!((r.get)(&p), v, "{}={v} round-trips", r.key);
                let touched = mine.iter().filter(|o| (o.get)(&p) != (o.get)(&UiPrefs::default())).count();
                assert!(touched <= 1, "{}={v} writes only its own field", r.key);
            }
        }
        let mut q = UiPrefs::default();
        (row("remote_blue").unwrap().set)(&mut q, 12);
        (row("scroll_navigation").unwrap().set)(&mut q, 0);
        (row("hud_position").unwrap().set)(&mut q, 2);
        assert_eq!((q.remote_blue, q.wheel_navigation_off, q.hud_position), (ColourAction::SendWol, true, HudPosition::BottomRight));
    }

    // ---- display-misc slice

    /// The slice's rows stand at Litefin's places: the font and the two image rows ahead of Theme
    /// Mode, Time Source and the screensaver rows after Time Format, Hero Background Quality after
    /// the hero's switch; Timezone Offset is listed only under the server source and the backdrop
    /// rows only in the Backdrop style. Every default reads out what every build did, and each
    /// value writes its own field alone.
    #[test]
    fn the_display_misc_rows_sit_at_litefins_places_and_read_out_todays_behaviour() {
        let _serial = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("display-misc-rows");
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key).collect::<Vec<_>>();
        let display = keys(SettingsCategory::Display);
        assert_eq!(display[..8], ["favorite_languages", "text_scale", "fallback_font", "icon_style", "icon_variant", "image_quality",
            "details_image_quality", "theme_mode"]);
        let at = |k: &str| display.iter().position(|x| *x == k).unwrap_or_else(|| panic!("{k} listed"));
        assert_eq!(display[at("time_format") + 1..at("time_format") + 8], ["time_source", "screensaver_delay", "screensaver_style",
            "backdrop_dim", "backdrop_hide_text", "backdrop_use_logo", "screensaver_playback"], "no Timezone Offset on the TV's clock");
        assert_eq!(display[at("screensaver_playback") + 1], "wol_on_startup", "Wake-on-LAN still ends the page");
        let home: Vec<_> = keys(SettingsCategory::Home).into_iter().filter(|k| !home_layouts_key(k)).collect();
        let hero = home.iter().position(|k| *k == "hero_carousel").unwrap();
        assert_eq!(home[hero + 1], "hero_image_quality");
        crate::catalog::session::ui_prefs::save(|p| {
            p.time_source = TimeSource::Server;
            p.screensaver_style = ScreensaverStyle::Logo;
        });
        let display = keys(SettingsCategory::Display);
        let at = |k: &str| display.iter().position(|x| *x == k);
        assert_eq!(at("timezone_offset"), at("time_source").map(|i| i + 1), "the zone follows the server source");
        assert!(["backdrop_dim", "backdrop_hide_text", "backdrop_use_logo"].iter().all(|k| at(k).is_none()), "no backdrop rows for the logo");
        let p = UiPrefs::default();
        let read = |key| { let t = row(key).unwrap().table_row(&p); t.value.map(|v| v.to_string()).or(t.toggle.map(|on| on.to_string())).unwrap() };
        for (key, want) in [("fallback_font", "None"), ("image_quality", "Medium"), ("details_image_quality", "Default"),
            ("hero_image_quality", "Default"), ("time_source", "Device OS"), ("timezone_offset", "Automatic (device timezone)"),
            ("screensaver_delay", "Never"), ("screensaver_style", "Backdrop"), ("backdrop_dim", "30%"), ("backdrop_hide_text", "false"),
            ("backdrop_use_logo", "true"), ("screensaver_playback", "false")] {
            assert_eq!(read(key), want, "{key}");
        }
        assert_eq!(row("image_quality").unwrap().choice().unwrap().len(), ImageQuality::LADDER.len());
        assert_eq!(row("details_image_quality").unwrap().choice().unwrap().len(), QualityOverride::LADDER.len());
        assert_eq!(row("timezone_offset").unwrap().choice().unwrap().len(), TimezoneOffset::LADDER.len());
        let at = |key: &str| UI_PREF_ROWS.iter().position(|r| r.key == key).unwrap();
        let mine: Vec<_> = UI_PREF_ROWS[at("fallback_font")..=at("hero_image_quality")].iter().collect();
        assert_eq!(mine.len(), 12);
        for r in mine.iter().filter(|r| !matches!(r.kind, UiPrefKind::Page { .. })) {
            for v in 0..r.choice().map_or(2, |o| o.len()) as u8 {
                let mut p = UiPrefs::default();
                (r.set)(&mut p, v);
                assert_eq!((r.get)(&p), v, "{}={v} round-trips", r.key);
                let touched = mine.iter().filter(|o| (o.get)(&p) != (o.get)(&UiPrefs::default())).count();
                assert!(touched <= 1, "{}={v} writes only its own field", r.key);
            }
        }
        let mut q = UiPrefs::default();
        (row("timezone_offset").unwrap().set)(&mut q, 17);
        (row("backdrop_use_logo").unwrap().set)(&mut q, 0);
        (row("screensaver_delay").unwrap().set)(&mut q, 2);
        assert_eq!((q.timezone_offset.0, q.backdrop_logo_off, q.screensaver_delay.0), (Some(120), true, 300));
        let mut font = UiPrefs::default();
        font.fallback_font = "NotoSansThai-Bold.ttf".into();
        let t = row("fallback_font").unwrap().table_row(&font);
        assert_eq!(t.value.as_deref(), Some("NotoSansThai-Bold.ttf"), "the server's file name, as the server's text");
        assert_eq!(row("fallback_font").unwrap().activation(), RowKind::Nav(SettingsPage::FallbackFont));
    }

    // ---- display-look slice
    /// Each display-look row reads today's look by default, writes only its own field, and reaches
    /// `ui::theme::Look` as the option of the same name.
    #[test]
    fn the_display_look_rows_read_todays_look_and_reach_the_theme() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let p = UiPrefs::default();
        let shown = |key| row(key).unwrap().table_row(&p);
        for (key, value) in [("text_scale", "Normal (100%)"), ("icon_style", "Default"), ("icon_variant", "Dynamic (outlined/filled)"),
            ("loader_style", "Fading dots"), ("button_style", "Theme accent"), ("focus_border_style", "Hidden")] {
            assert_eq!(shown(key).value.as_deref(), Some(value), "{key}");
        }
        assert_eq!(shown("hide_unfocused_borders").toggle, Some(false));
        assert_eq!(display_look(&p), crate::ui::theme::Look::DEFAULT, "the defaults are today's look");
        for key in ["text_scale", "icon_style", "icon_variant", "loader_style", "button_style", "hide_unfocused_borders", "focus_border_style"] {
            let r = row(key).unwrap();
            assert_eq!(r.category, SettingsCategory::Display, "{key}");
            for v in 0..r.choice().map_or(2, |o| o.len()) as u8 {
                let mut q = UiPrefs::default();
                (r.set)(&mut q, v);
                assert_eq!((r.get)(&q), v, "{key}={v} reads back");
                let mut others = q.clone();
                (r.set)(&mut others, (r.get)(&UiPrefs::default()));
                assert_eq!(others, UiPrefs::default(), "{key}={v} writes its own field only");
                let look = display_look(&q);
                let name = |d: &dyn std::fmt::Debug| format!("{d:?}");
                let (want, got) = match key {
                    "button_style" => (name(&q.button_style), name(&look.buttons)),
                    "focus_border_style" => (name(&q.focus_border_style), name(&look.focus_border)),
                    "loader_style" => (name(&q.loader_style), name(&look.loader)),
                    "icon_style" => (name(&q.icon_style), name(&look.icon_style)),
                    "icon_variant" => (name(&q.icon_variant), name(&look.icon_variant)),
                    "text_scale" => (q.text_scale.0.to_string(), look.text_scale.to_string()),
                    _ => (q.hide_unfocused_borders.to_string(), look.hide_unfocused_borders.to_string()),
                };
                assert_eq!(want, got, "{key}={v}");
            }
        }
        let scales: Vec<u8> = TextScale::LADDER.to_vec();
        assert_eq!(scales, (80..=140).step_by(5).collect::<Vec<u8>>(), "Litefin's 0.8 to 1.4 in 0.05 steps");
    }

    /// Text scale grows and shrinks the Display page's type (the drawn runs measure at the scaled
    /// size) and keeps every run of the page apart at 0.8, 1.0 and 1.4: no title, description or
    /// read-out runs into another or out of its row.
    #[test]
    fn the_display_page_keeps_its_rows_apart_at_every_text_scale() {
        use crate::ui::draw_census::capture_runs;
        use crate::ui::fixture::FixtureMeasure as M;
        use crate::ui::table::{Section, TableView};
        use crate::ui::Rect;
        use nj_machine::machine::Measure as _;
        let _serial = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("display-look-scale");
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let frame = crate::ui::route_screen::RouteLayout::panel().sectioned_table();
        let p = UiPrefs::default();
        let mut widths = Vec::new();
        for pct in [80u8, 100, 140] {
            let _look = crate::ui::theme::wear_look_for_test(crate::ui::theme::Look { text_scale: pct, ..crate::ui::theme::Look::DEFAULT });
            let mut t = TableView::new();
            super::super::family::style_page_table(&mut t);
            let rows = rows_in(UI_PREF_ROWS, SettingsCategory::Display).map(|(_, r)| r.table_row(&p));
            t.set_sections(vec![rows.fold(Section::new(""), Section::row)], 0, false);
            let tall = Rect::new(frame.x, frame.y, frame.w, t.measured_height().max(frame.h));
            let runs = capture_runs(|| t.draw(crate::ui::Painter::recording(), tall, &M));
            assert!(!runs.is_empty(), "{pct}%: the page draws");
            // each run's box: its drawn advance across, its line box down from its draw y
            let boxes: Vec<(String, Rect)> = runs.iter()
                .map(|r| (r.text.clone(), Rect::new(r.at.x, r.at.y, r.at.w, M.line_h(r.size) * 0.9)))
                .collect();
            for (i, (a, ra)) in boxes.iter().enumerate() {
                for (b, rb) in &boxes[i + 1..] {
                    let apart = ra.x + ra.w <= rb.x + 0.5 || rb.x + rb.w <= ra.x + 0.5
                        || ra.y + ra.h <= rb.y + 0.5 || rb.y + rb.h <= ra.y + 0.5;
                    assert!(apart, "{pct}%: \"{a}\" {ra:?} runs into \"{b}\" {rb:?}");
                }
            }
            widths.push(runs.iter().find(|r| r.text == "Text scale").map(|r| r.at.w).expect("the Text scale row"));
        }
        assert!(widths[0] < widths[1] && widths[1] < widths[2], "the type is drawn larger as the scale grows: {widths:?}");
    }

    // ---- player-extras slice

    /// Hide Ghost Mode Button follows Always Show Detailed View Button on the Details page,
    /// Playback Screen Lock follows Enable Player Cursor on the Player OSD page, and Local Intros is
    /// the Plugins page's first switch, as Litefin's tabs list them; each reads Litefin's default
    /// (off), edits its own field alone, and the defaults write nothing.
    #[test]
    fn the_player_extras_rows_stand_in_litefins_places() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key).collect::<Vec<_>>();
        let after = |c, k: &str| {
            let ks = keys(c);
            ks[ks.iter().position(|x| *x == k).unwrap() + 1]
        };
        assert_eq!(after(SettingsCategory::Details, "always_show_more"), "hide_ghost_mode");
        assert_eq!(after(SettingsCategory::Details, "hide_ghost_mode"), "action_tooltips");
        assert_eq!(after(SettingsCategory::Osd, "player_cursor"), "screen_lock");
        assert_eq!(keys(SettingsCategory::Plugins).first(), Some(&"local_intros"));
        for key in ["hide_ghost_mode", "screen_lock", "local_intros"] {
            let row = row(key).unwrap();
            assert!(row.toggles(), "{key}: a switch");
            assert_eq!((row.get)(&UiPrefs::default()), 0, "{key}: off by default, Litefin's");
            let mut p = UiPrefs::default();
            (row.set)(&mut p, 1);
            assert_eq!((row.get)(&p), 1);
            assert_eq!([p.hide_ghost_mode, p.screen_lock, p.local_intros].iter().filter(|on| **on).count(), 1, "{key} alone");
        }
        assert_eq!(serde_json::to_value(UiPrefs::default()).unwrap(), serde_json::json!({}), "the defaults write nothing");
    }

    // ---- sidebar-features slice

    /// Litefin's Sidebar tab, row for row: Sidebar Layout and Mode lead, Expanded Sidebar Color
    /// follows the collapsed one, the logo and back rows follow it, Sidebar Logo Color follows the
    /// icon shadows and the two library switches end the switches; Show Button Names Tooltip
    /// follows Always Show Detailed View Button on the Details page. Every row reads Litefin's
    /// default and each value round-trips through its own field alone.
    #[test]
    fn the_sidebar_features_rows_stand_in_litefins_order() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key).filter(|k| !HOME_ROWS.contains(k)).collect::<Vec<_>>();
        assert_eq!(keys(SettingsCategory::Sidebar), ["sidebar_layout", "sidebar_mode", "sidebar_align", "sidebar_focus",
            "sidebar_selected", "sidebar_unselected", "sidebar_collapsed", "sidebar_expanded", "logo_settings", "keep_sidebar_button",
            "sidebar_back_button", "sidebar_icon_shadows", "sidebar_logo_color", "sidebar_animation_off", "collapsed_library_icons",
            "hide_sidebar_library_header", "sidebar_home", "sidebar_favorites", "sidebar_search", "sidebar_random",
            "sidebar_libraries", "sidebar_settings"]);
        let details: Vec<_> = keys(SettingsCategory::Details).into_iter().filter(|k| !player_extras_key(k)).collect();
        let at = |k: &str| details.iter().position(|x| *x == k).unwrap();
        assert_eq!(at("action_tooltips"), at("always_show_more") + 1);
        let p = UiPrefs::default();
        let read = |key| { let t = row(key).unwrap().table_row(&p); t.value.map(|v| v.to_string()).or(t.toggle.map(|on| on.to_string())).unwrap() };
        for (key, want) in [("sidebar_layout", "Modern collapsed"), ("sidebar_mode", "Always shown"), ("sidebar_expanded", "Theme"),
            ("logo_settings", "Visible"), ("keep_sidebar_button", "false"), ("sidebar_back_button", "Desktop and web only"),
            ("sidebar_logo_color", "Icon colors"), ("collapsed_library_icons", "false"), ("hide_sidebar_library_header", "false"),
            ("action_tooltips", "Floating")] {
            assert_eq!(read(key), want, "{key}");
        }
        let at = |key: &str| UI_PREF_ROWS.iter().position(|r| r.key == key).unwrap();
        let mine: Vec<_> = UI_PREF_ROWS[at("sidebar_layout")..=at("action_tooltips")].iter().collect();
        assert_eq!(mine.len(), SIDEBAR_FEATURES_PLACES.len());
        assert!(mine.iter().all(|r| sidebar_features_key(r.key)), "the block is the placed rows");
        for r in &mine {
            for v in 0..r.choice().map_or(2, |o| o.len()) as u8 {
                let mut p = UiPrefs::default();
                (r.set)(&mut p, v);
                assert_eq!((r.get)(&p), v, "{}={v} round-trips", r.key);
                let touched = mine.iter().filter(|o| (o.get)(&p) != (o.get)(&UiPrefs::default())).count();
                assert!(touched <= 1, "{}={v} writes only its own field", r.key);
            }
        }
        for (key, n) in [("sidebar_layout", SidebarLayout::LADDER.len()), ("sidebar_mode", SidebarMode::LADDER.len()),
            ("sidebar_expanded", SidebarExpanded::LADDER.len()), ("logo_settings", LogoSettings::LADDER.len()),
            ("sidebar_back_button", SidebarBackButton::LADDER.len()), ("sidebar_logo_color", SidebarLogoColor::LADDER.len()),
            ("action_tooltips", ActionTooltips::LADDER.len())] {
            assert_eq!(row(key).unwrap().choice().unwrap().len(), n, "{key}: one label per option");
        }
    }

    // ---- details-features slice

    /// The slice's rows stand at Litefin's places: the three layout rows lead the Details page,
    /// Title and Icon Style follows Score Visibility, the two section switches Rich Metadata
    /// Display, Show Version Counts Hide Progress Bar and Disable Card Scaling Only Use BlurHash for
    /// Details Backdrop. Every default is Litefin's, the episode layout follows the movies layout
    /// until it is picked, and Title and Icon Style leaves the page once both layouts are backdrops.
    #[test]
    fn the_details_features_rows_sit_at_litefins_places_and_read_out_litefins_defaults() {
        let _serial = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("details-features-rows");
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key).collect::<Vec<_>>();
        let details = keys(SettingsCategory::Details);
        assert_eq!(details[..6], ["details_layout", "episode_details_layout", "episode_layout", "score_visibility", "title_style",
            "overview_lines"]);
        let at = |list: &[&str], k: &str| list.iter().position(|x| *x == k).unwrap_or_else(|| panic!("{k} listed"));
        assert_eq!(details[at(&details, "rich_metadata") + 1..at(&details, "rich_metadata") + 4],
            ["include_current_episode", "hide_next_up", "hide_cast"]);
        let layout = keys(SettingsCategory::Layout);
        assert_eq!(layout[at(&layout, "hide_progress_bar") + 1], "version_counts");
        assert_eq!(layout[at(&layout, "version_counts") + 1], "quality_badges");
        let performance = keys(SettingsCategory::Performance);
        assert_eq!(performance[at(&performance, "only_blurhash_backdrop") + 1], "disable_card_scaling");
        let p = UiPrefs::default();
        let read = |p: &UiPrefs, key| { let t = row(key).unwrap().table_row(p); t.value.map(|v| v.to_string()).or(t.toggle.map(|on| on.to_string())).unwrap() };
        for (key, want) in [("details_layout", "Poster left aligned"), ("episode_details_layout", "Poster left aligned"),
            ("episode_layout", "List with details"), ("title_style", "Text title and icon"), ("include_current_episode", "false"),
            ("hide_next_up", "false"), ("version_counts", "true"), ("disable_card_scaling", "false")] {
            assert_eq!(read(&p, key), want, "{key}");
        }
        let mut q = UiPrefs::default();
        (row("details_layout").unwrap().set)(&mut q, 2);
        assert_eq!(read(&q, "episode_details_layout"), "Cinematic backdrop (centered)", "follows the movies layout");
        (row("episode_details_layout").unwrap().set)(&mut q, 1);
        assert_eq!((q.details_layout, q.episode_details_layout), (DetailsLayout::BackdropMinimal, Some(DetailsLayout::PosterRight)));
        (row("version_counts").unwrap().set)(&mut q, 0);
        assert!(q.version_counts_off, "switching the counts off stores its opposite");
        for (key, n) in [("details_layout", DetailsLayout::LADDER.len()), ("episode_details_layout", DetailsLayout::LADDER.len()),
            ("episode_layout", EpisodeLayout::LADDER.len()), ("title_style", TitleStyle::LADDER.len())] {
            assert_eq!(row(key).unwrap().choice().unwrap().len(), n, "{key}: one label per option");
        }
        let mine: Vec<_> = DETAILS_FEATURES_PLACES.iter().map(|(k, _)| row(k).unwrap()).collect();
        for r in &mine {
            for v in 0..r.choice().map_or(2, |o| o.len()) as u8 {
                let mut p = UiPrefs::default();
                (r.set)(&mut p, v);
                assert_eq!((r.get)(&p), v, "{}={v} round-trips", r.key);
            }
        }
        crate::catalog::session::ui_prefs::save(|p| {
            p.details_layout = DetailsLayout::BackdropLeft;
            p.episode_details_layout = Some(DetailsLayout::BackdropMinimal);
        });
        assert!(!keys(SettingsCategory::Details).contains(&"title_style"), "both layouts draw the logo alone");
        crate::catalog::session::ui_prefs::save(|p| p.episode_details_layout = Some(DetailsLayout::PosterRight));
        assert!(keys(SettingsCategory::Details).contains(&"title_style"), "the episode pages draw a title again");
    }

    // ---- home-layouts slice

    /// Litefin's places: Media Rows Layout heads the Layout page with its two switches listed only
    /// under the layouts Litefin lists them in; Hero Style and Compact Mode follow the carousel's
    /// own switch and Home Screen Layout closes the Home page; Reduce Motion (Large Scrolls) follows
    /// Disable Card Scaling. Every default is today's Home, and each row writes its own field.
    #[test]
    fn the_home_layouts_rows_sit_at_litefins_places_with_todays_defaults() {
        let _serial = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("home-layouts-rows");
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key).collect::<Vec<_>>();
        let at = |list: &[&str], k: &str| list.iter().position(|x| *x == k).unwrap_or_else(|| panic!("{k} listed"));
        let layout = keys(SettingsCategory::Layout);
        assert_eq!(layout[0], "media_rows_layout");
        assert!(!layout.contains(&"backdrops_over_thumbs") && !layout.contains(&"force_expandable_posters"), "not under classic");
        let home = keys(SettingsCategory::Home);
        assert_eq!(home[at(&home, "hero_carousel") + 1..at(&home, "hero_carousel") + 4], ["hero_style", "hero_compact", "hero_image_quality"]);
        assert_eq!(home[at(&home, "hero_indicator_animation") + 1], "home_layout");
        let performance = keys(SettingsCategory::Performance);
        assert_eq!(performance[at(&performance, "disable_card_scaling") + 1], "snap_large_scrolls");
        crate::catalog::session::ui_prefs::save(|p| p.media_rows_layout = MediaRowsLayout::Expanding);
        assert_eq!(keys(SettingsCategory::Layout)[..3], ["media_rows_layout", "backdrops_over_thumbs", "force_expandable_posters"]);
        crate::catalog::session::ui_prefs::save(|p| p.media_rows_layout = MediaRowsLayout::Expanded);
        // then Login Page Layout (profiles-library slice), as in Litefin's tab
        assert_eq!(keys(SettingsCategory::Layout)[..3], ["media_rows_layout", "backdrops_over_thumbs", "login_layout"]);
        let p = UiPrefs::default();
        let read = |key| { let t = row(key).unwrap().table_row(&p); t.value.map(|v| v.to_string()).or(t.toggle.map(|on| on.to_string())).unwrap() };
        for (key, want) in [("media_rows_layout", "Classic"), ("hero_style", "Immersive (performance)"), ("hero_compact", "false"),
            ("snap_large_scrolls", "false"), ("backdrops_over_thumbs", "false"), ("force_expandable_posters", "false"),
            ("home_layout", "Server order")] {
            assert_eq!(read(key), want, "{key}");
        }
        assert_eq!(row("media_rows_layout").unwrap().choice().unwrap().len(), MediaRowsLayout::LADDER.len());
        assert_eq!(row("hero_style").unwrap().choice().unwrap().len(), HeroStyle::LADDER.len());
        let mine: Vec<_> = HOME_LAYOUTS_PLACES.iter().map(|(k, _)| row(k).unwrap()).filter(|r| !matches!(r.kind, UiPrefKind::Page { .. })).collect();
        for r in &mine {
            for v in 0..r.choice().map_or(2, |o| o.len()) as u8 {
                let mut q = UiPrefs::default();
                (r.set)(&mut q, v);
                assert_eq!((r.get)(&q), v, "{}={v} round-trips", r.key);
                let touched = mine.iter().filter(|o| (o.get)(&q) != (o.get)(&UiPrefs::default())).count();
                assert!(touched <= 1, "{}={v} writes only its own field", r.key);
            }
        }
        let mut q = UiPrefs::default();
        (row("snap_large_scrolls").unwrap().set)(&mut q, 1);
        assert!(scroll_motion(&q).snap_large, "the switch reaches the scrolls");
    }

    /// Every value of the slice's rows reads out beside its label, and every option of its two
    /// pickers fits, in every shipped language.
    #[test]
    fn the_home_layouts_rows_and_pickers_fit_in_every_language() {
        use crate::ui::table::{Section, TableView};
        let _serial = nj_base::testlock::serial();
        let w = crate::ui::route_screen::RouteLayout::panel().sectioned_table().w;
        let table_of = |section: Section| {
            let mut table = TableView::new();
            super::super::family::style_page_table(&mut table);
            table.set_sections(vec![section], 0, false);
            table
        };
        let mut out = Vec::new();
        for language in nj_platform::i18n::SHIPPED {
            let _language = nj_platform::i18n::language_on_this_thread_for_test(language);
            let tag = language.tag();
            for (key, _) in HOME_LAYOUTS_PLACES {
                let r = row(key).unwrap();
                let mut section = Section::new("");
                for v in 0..r.choice().map_or(2, |o| o.len()) as u8 {
                    let mut p = UiPrefs::default();
                    (r.set)(&mut p, v);
                    section = section.row(r.table_row(&p));
                }
                out.extend(table_of(section).app_fit_failures(w, &format!("{tag} {key}")));
                if let Some(options) = r.choice() {
                    let picker = options.iter().fold(Section::new(""), |s, label| s.row(crate::ui::table::Row::new(label())));
                    out.extend(table_of(picker).app_fit_failures(w, &format!("{tag} {key} picker")));
                }
            }
        }
        crate::ui::table::assert_no_fit_failures(&out);
    }

    // ---- library-modes slice
    /// Default library view mode after Login page layout with the default view's own Items per row
    /// under it (none for the list) and what followed the poster's after that; Library thumbnails
    /// and, for static thumbnails, Regenerate thumbnails before Hide library labels; Disable BlurHash
    /// in Library after Disable BlurHash: each reads today's Library and My Media at its default.
    #[test]
    fn the_library_modes_rows_stand_at_litefins_places() {
        use crate::catalog::session::ui_prefs::{save, LibraryThumbs, LibraryView};
        let _serial = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("library-modes-rows");
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let keys = |c| rows_in(UI_PREF_ROWS, c).map(|(_, r)| r.key).collect::<Vec<_>>();
        let head = |cols: Option<&'static str>| {
            let layout = keys(SettingsCategory::Layout);
            let at = layout.iter().position(|k| *k == "library_view").expect("listed");
            assert_eq!(layout[at - 1], "login_layout");
            let want: Vec<&str> = ["library_view"].into_iter().chain(cols).chain(["alpha_position", "card_size", "card_label_scale"]).collect();
            assert_eq!(&layout[at..at + want.len()], want.as_slice(), "{layout:?}");
            for other in LIBRARY_COLUMNS.into_iter().filter(|k| Some(*k) != cols) {
                assert!(!layout.contains(&other), "{other} is another view's");
            }
        };
        head(Some("grid_columns"));
        for (view, cols) in [(LibraryView::SmallPoster, Some("small_poster_columns")), (LibraryView::Thumb, Some("thumb_columns")),
            (LibraryView::Banner, Some("banner_columns")), (LibraryView::List, None), (LibraryView::Poster, Some("grid_columns"))] {
            assert!(save(|p| p.library_view = view));
            head(cols);
        }
        let home = keys(SettingsCategory::Home);
        let at = |v: &[&str], k: &str| v.iter().position(|x| *x == k);
        assert_eq!(at(&home, "library_thumbs").map(|i| i + 1), at(&home, "hide_library_labels"));
        assert!(!home.contains(&"regenerate_thumbs"), "Regenerate is the static thumbnails' row");
        assert!(save(|p| p.library_thumbs = LibraryThumbs::Static));
        let home = keys(SettingsCategory::Home);
        assert_eq!(at(&home, "regenerate_thumbs"), at(&home, "library_thumbs").map(|i| i + 1));
        assert_eq!(at(&home, "regenerate_thumbs").map(|i| i + 1), at(&home, "hide_library_labels"));
        let performance = keys(SettingsCategory::Performance);
        assert_eq!(at(&performance, "disable_library_blurhash"), at(&performance, "disable_blurhash").map(|i| i + 1));

        let p = UiPrefs::default();
        let shown = |key| row(key).unwrap().table_row(&p);
        assert_eq!(shown("library_view").value.as_deref(), Some("Poster"));
        assert_eq!(shown("library_thumbs").value.as_deref(), Some("From Jellyfin"));
        assert_eq!(shown("disable_library_blurhash").toggle, Some(true), "on: no placeholder, today's Library");
        assert_eq!(shown("regenerate_thumbs").value.as_deref(), Some("Regenerate"));
        for (key, n) in [("small_poster_columns", 4), ("thumb_columns", 4), ("banner_columns", 2), ("library_view", 5), ("library_thumbs", 3)] {
            assert_eq!(row(key).unwrap().choice().unwrap().len(), n, "{key}: one label per option");
        }
        let mut q = UiPrefs::default();
        for (key, v) in [("library_view", 4), ("small_poster_columns", 3), ("thumb_columns", 2), ("banner_columns", 0), ("library_thumbs", 2)] {
            (row(key).unwrap().set)(&mut q, v);
        }
        assert_eq!((q.library_view, q.small_poster_columns.0, q.thumb_columns.0, q.banner_columns.0, q.library_thumbs),
            (LibraryView::List, 12, 5, 2, LibraryThumbs::Dynamic));
        (row("disable_library_blurhash").unwrap().set)(&mut q, 0);
        assert!(q.library_blurhash, "switching it off stores its opposite");
        let regenerate = row("regenerate_thumbs").unwrap();
        assert_eq!(regenerate.activation(), RowKind::Button);
        assert!(regenerate.toggles(), "a press writes through the toggle's path");
        for n in 1..4 {
            q.library_thumb_picks.insert("a".repeat(32), "/library/metadata/1/art/x".into());
            (regenerate.set)(&mut q, 1);
            assert_eq!(q.library_thumb_seed, n, "each press moves the count");
            assert!(q.library_thumb_picks.is_empty(), "and forgets the kept picks");
        }
    }
}
