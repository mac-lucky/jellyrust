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
//!    Toggle or Choice with the option labels (or Page, a door onto a page of its own for a value
//!    no option list can hold), and the get/set functions over this struct;
//! 3. its strings in every `locales/<lang>/` catalog (`settings_categories.json` holds the first).
//!
//! On the Player OSD and Subtitles pages, also name the key in `ui_pref_rows::LITEFIN_ORDER` at
//! its place in Litefin's tab: those pages sort their rows by that list, and a key it does not name
//! falls to the bottom of its page.
//!
//! The category page lists the row, a Choice row opens the shared picker (Theme color's is the
//! swatch grid, `screens::preferences::swatches`), and the write goes through `PreferenceCmd::Ui`
//! to [`save`]. Readers take `session::peek().ui_prefs`.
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
    // ---- home-details slice: Litefin's Home and Details Page settings (`docs/litefin-settings.md`
    // 3 and 4). A switch whose Litefin default is on is stored as its opposite, so `false` is the
    // default like every other field here.
    /// Where Home seats focus when it opens with the hero carousel on.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) home_initial_focus: HomeInitialFocus,
    /// Items asked of each Home row's endpoint.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) home_rows_limit: HomeRowsLimit,
    /// Next Up cards show the episode's own still rather than the series' backdrop.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) prefer_episode_images: bool,
    /// How long ago a series may have been watched and still be in Next Up.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) next_up_days: NextUpDays,
    /// My Media tiles draw their picture without the library's name under it.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hide_library_labels: bool,
    /// Home without its hero carousel: the page opens on the rows.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_carousel_off: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_interval: HeroInterval,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_count: HeroCount,
    /// The hero pool leaves out what the user has watched.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_ignore_watched: bool,
    /// The hero writes its title instead of drawing the clear logo.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_text_titles: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) score_visibility: ScoreVisibility,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) overview_lines: OverviewLines,
    /// The Show more pill stays under an overview that fits.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) always_show_more: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hide_original_title: bool,
    /// The episode line under a detail title in the primary ink rather than the accent.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) episode_info_plain: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) show_dates: ShowDates,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) dates_include_year: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hide_technical_details: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) rich_metadata: RichMetadata,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hide_cast: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hide_similar: bool,
    // ---- end home-details slice
    // ---- look-settings slice: Litefin's Layout and Sidebar settings (`docs/litefin-settings.md` 2
    // and 5). A switch whose Litefin default is on is stored as its opposite.
    /// Default Items Per Row: the Library's poster grid columns.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) grid_columns: GridColumns,
    /// Swap Episode Title & Subtitle: an episode card names the episode over its show.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) swap_episode_titles: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) card_labels: CardLabels,
    /// Loop Overflowing Text, switched off: a focused title that overflows elides like a resting one.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) loop_text_off: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hide_episode_counts: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hide_progress_bar: bool,
    /// Show Episode Badges, switched off: an episode's code is written into its label instead.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) episode_badges_off: bool,
    /// Initial Sidebar Focus: the item the rail is entered on.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_focus: SidebarFocus,
    /// Sidebar Order: the rail's items, top first, and which of them it leaves out.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_order: SidebarOrder,
    // ---- end look-settings slice
    // ---- subtitles-osd slice: Litefin's Player OSD and Subtitles settings (`docs/litefin-settings.md`
    // 6 and 8). A switch whose Litefin default is on is stored as its opposite.
    /// Where the HUD's ring lands when a hidden transport comes back.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_focus_restore: OsdFocusRestore,
    /// OK on a hidden transport only shows it.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) ok_shows_osd_only: bool,
    /// The seek row's fill, thumb, times and "Ends at" show only while the seek bar has the ring.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_hide_unfocused_progress: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_hide_ends_at: bool,
    /// Enable Player Cursor, switched off: pointer motion no longer raises the transport.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) player_cursor_off: bool,
    /// The header draws the item's clear logo in place of its name, once the logo is resident.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_show_logo: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_logo_size: OsdLogoSize,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_hide_year: bool,
    /// An episode's header leaves out the show's name (and its logo).
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_hide_show_name: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_time_display: OsdTimeDisplay,
    /// The automatic Always pick ranks external tracks first.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) prefer_external_subtitles: bool,
    /// ASS/SSA tracks render as plain text in the viewer's caption style.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) disable_ass_styling: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_custom_size: SubtitleCustomSize,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_custom_position: SubtitleCustomPosition,
    /// Override Colors, switched off: a text track's own colours survive conversion.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_keep_colors: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_text_opacity: Percent,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_pgs_opacity: Percent,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_background: SubtitleBackground,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_background_opacity: Percent,
    /// The master switch of the authored-ASS overrides below.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) ass_overrides: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) ass_override_fonts: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) ass_font_scale: AssFontScale,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) ass_bottom_offset: AssBottomOffset,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) ass_override_outline_shadow: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) ass_outline: AssThickness,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) ass_shadow: AssThickness,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) ass_line_height: AssLineHeight,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) ass_letter_spacing: AssLetterSpacing,
    // ---- end subtitles-osd slice
    // ---- seerr-discover slice: the Details page's Seerr rows (`docs/litefin-settings.md` 4)
    /// Seerr recommendations, switched off: Litefin's default is on.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) seerr_recommendations_off: bool,
    /// Show streaming services: where to watch a title, from Seerr (Litefin's default is off).
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) watch_providers: bool,
    /// Streaming availability country, one of [`WATCH_REGIONS`]; `None` follows the TV's locale
    /// ([`UiPrefs::watch_region`]).
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) watch_region: Option<String>,
    // ---- end seerr-discover slice
    // ---- osd-look slice: Litefin's Player OSD look and subtitle look settings
    // (`docs/litefin-settings.md` 6 and 8), each defaulting to what JellyRust drew before it.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_layout: OsdLayout,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_gradient_opacity: OsdGradientOpacity,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_track_menu_opacity: OsdTrackMenuOpacity,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_button_style: OsdButtonStyle,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_focus_border: OsdFocusBorder,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_button_shape: OsdButtonShape,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_unfocused_style: OsdUnfocusedStyle,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_thumb_color: OsdThumbColor,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_progress_color: OsdProgressColor,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) up_next_style: UpNextStyle,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) up_next_scale: UpNextScale,
    /// Subtitle OSD Dodging, switched off: captions stay where they are while the transport is up.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_osd_dodging_off: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_weight: SubtitleWeight,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_edge: SubtitleEdge,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_border_width: SubtitleBorderWidth,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_border_opacity: SubtitleBorderOpacity,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_shadow_color: SubtitleShadowColor,
    // ---- end osd-look slice
    // ---- browse-look slice: Litefin's card, hero and rail looks (`docs/litefin-settings.md` 2, 3
    // and 5). Each default is the look every build before it drew; a switch whose default is on is
    // stored as its opposite.
    /// Card Size Scale: Home's row cards, in percent.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) card_size: CardSize,
    /// Card Label Scale: the type under Home's row cards, in percent.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) card_label_scale: CardLabelScale,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) card_label_align: CardLabelAlign,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) badge_style: BadgeStyle,
    /// Show Rating Badges on Cards.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) card_ratings: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) card_rating_source: CardRatingSource,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) card_rating_icon: CardRatingIcon,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) quality_badges: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) season_badges: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) favorite_badges: bool,
    /// Text Vignette Contrast, in percent; 0 is Transparent.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_vignette: HeroVignette,
    /// Enable Zoom Effect, switched off: the hero's backdrop holds still.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_zoom_off: bool,
    /// BlurHash Color Fill: the slide's BlurHash colours fill the hero around its backdrop.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_blurhash_fill: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_indicator: HeroIndicator,
    /// Indicator Animation: the Progress pill fills over the switch timer.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_indicator_animation: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_align: SidebarAlign,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_selected: SidebarSelected,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_unselected: SidebarUnselected,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_collapsed: SidebarCollapsed,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_icon_shadows: bool,
    /// Disable Sidebar Animation: the rail's pop, colours, label and popover change at once.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_animation_off: bool,
    // ---- end browse-look slice
    // ---- playback-look slice: Litefin's Playback rows and the Subtitles page's delivery rows that
    // JellyRust fixed (`docs/litefin-settings.md` 7 and 8), each defaulting to what it did before.
    /// Confirm before exiting player: BACK on the player asks first.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) confirm_exit_player: bool,
    /// Pin Subtitle Offset, switched off: the Timing capsule closes when the transport would hide.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_offset_unpinned: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) force_hevc: ForceState,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) force_hdr: ForceState,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) force_dolby_vision: ForceState,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) force_av1: ForceState,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) force_vp9: ForceState,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) force_dts: ForceState,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) force_truehd: TrueHdForce,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) force_eac3: ForceState,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_burn_in: SubtitleBurnIn,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) pgs_mode: PgsMode,
    // ---- end playback-look slice
    // ---- home-rows slice: Litefin's extra Home rows (`docs/litefin-settings.md` 3), each off by
    // default as in Litefin, so Home is unchanged until one is turned on.
    /// Enable Recommendation Rows: the master switch of the five rows below.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) reco_rows: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) because_you_watched: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) reco_actors: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) reco_directors: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) reco_studios: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) reco_genres: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) reco_row_count: RecoRowCount,
    /// Enable Collection Rows in Home Screen: the master switch of the collection rows.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) collection_rows: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) trending_movies: TrendingCollection,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) trending_series: TrendingCollection,
    /// Use Collection Name as Header: a Trending row fed by a collection is headed with its name.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) trending_collection_name: bool,
    /// Additional Collections on Home Screen, in the order they were picked.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) custom_collections: Vec<CollectionPick>,
    // ---- end home-rows slice
    // ---- theme-accent slice: Settings > Display's Theme color and Rounded corners
    // (`docs/litefin-settings.md` 1), each defaulting to what every build before it drew.
    /// Theme Color as Litefin stores it (`litefin:themeColor`), `#rrggbb`; `None` is the default
    /// accent, Litefin Purple Blue ([`UiPrefs::theme_rgb`]).
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) theme_color: Option<String>,
    /// Rounded Corners, switched off: square corners in place of 12 and 16.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) rounded_corners_off: bool,
    // ---- end theme-accent slice
    // ---- playback-features slice: Instant Playback, Prefer Direct Play Audio, Segment Data Source
    // and the audio fallback languages (`docs/litefin-settings.md` 7). Each default is Litefin's; a
    // switch whose default is on is stored as its opposite.
    /// Instant Playback (Prewarm), switched off: Play negotiates its stream only when pressed.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) prewarm_off: bool,
    /// Prefer Direct Play Audio, switched off: the track the language ranking names plays, whatever
    /// its codec costs (`route::plan` `build_stream`).
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) prefer_dp_audio_off: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) segment_source: SegmentSource,
    /// Audio fallback languages 1 to 3, the codes the server's culture list stores (`""` is none),
    /// ranked after the account's one audio language.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) audio_fallbacks: [String; 3],
    // ---- end playback-features slice
    // ---- theme-modes slice: Settings > Display's Theme Mode, Lighter Background and Override
    // Theme Color (`docs/litefin-settings.md` 1), each defaulting to what every build before it drew.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) theme_mode: ThemeMode,
    /// Lighter Background (`litefin:lighterBackground`): the page swapped with its alternate shade
    /// in the modes that offer it.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) lighter_background: bool,
    /// Override Theme Color (`litefin:signatureAccent`): the mode's signature colour in place of
    /// the Theme color, in the modes that have one.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) signature_accent: bool,
    // ---- end theme-modes slice
    // ---- connection-features slice: Litefin's Wake-on-LAN switches and Server MAC Address
    // (`docs/litefin-settings.md` 1), off and empty by default as in Litefin (`jf::wol`).
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) wol_on_startup: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) wol_on_timeout: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) wol_on_discovery: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) wol_extended_wait: bool,
    /// The server's MAC address as `AA:BB:CC:DD:EE:FF` (`jf::wol::Mac`'s spelling), or empty.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) wol_mac: String,
    // ---- end connection-features slice
    // ---- performance-fixed slice: Litefin's Performance rows JellyRust drew as fixed behaviour
    // (`docs/litefin-settings.md` 9), each defaulting to what every build before it did. A switch
    // is stored as Litefin's "Disable ..." wording, so `false` is today's behaviour.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) vertical_scroll: ScrollAnimation,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) horizontal_scroll: ScrollAnimation,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) scroll_smoothing: ScrollSmoothing,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) scroll_physics: ScrollPhysics,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) scroll_alignment: ScrollAlignment,
    /// Items per page (Library): how many titles one Library grid request asks for.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) library_page_size: LibraryPageSize,
    /// Only Use BlurHash for Details Backdrop: the detail page paints the backdrop's BlurHash
    /// colours in place of its picture.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) only_blurhash_backdrop: bool,
    /// Disable BlurHash: no item's colours are taken from its BlurHash (`jf::images::ultra_blur`).
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) blurhash_off: bool,
    /// Disable Focus Restoration: a page the viewer navigates off and back to opens at its first
    /// control (a closing modal still hands focus back).
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) focus_restore_off: bool,
    /// Disable Home Screen Caching: Home reads its rows again each time the viewer comes back to it
    /// from a page.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) home_cache_off: bool,
    /// Disable Library Cache: closing the Library lets go of its loaded pages.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) library_cache_off: bool,
    /// Use Items API for Search, inverted: search asks `/Search/Hints` (Litefin's default) in place
    /// of `/Items`, which every build before the row asked (`jf::Jf::search_results`).
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) search_hints: bool,
    // ---- end performance-fixed slice
    // ---- osd-features slice: Litefin's OSD buttons, scrub rules and Confirm on Exit
    // (`docs/litefin-settings.md` 6, 7 and 10). Each default is Litefin's; a switch whose default is
    // on is stored as its opposite.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_buttons_location: OsdButtonsLocation,
    /// Hide Favorite Button, switched off: the controls row carries the favourite toggle.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_show_favorite: bool,
    /// Hide Info Button, switched off: the controls row carries the Info card's button.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_show_info: bool,
    /// Hide Back Button, switched off: the header carries a back arrow.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_show_back: bool,
    /// Combine Navigation Buttons: rewind and forward count their presses in place of the chapter
    /// and item buttons.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_combine_skip: bool,
    /// Hover Trickplay: a pointer over the seek bar shows the seek tooltip at its time.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hover_trickplay: bool,
    /// Confirm seeking with OK: a scrub preview waits for OK.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) confirm_seek_ok: bool,
    /// Pause playback while scrubbing, switched off.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) scrub_pause_off: bool,
    /// Reset seek speed on direction change: a scrub that reverses restarts at the base rate.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) reset_seek_speed: bool,
    /// Confirm on Exit: BACK at Home asks before the app is left.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) confirm_exit: bool,
    // ---- end osd-features slice
    // ---- controls-debug slice: Litefin's remaining Controls, Plugins and Debug rows
    // (`docs/litefin-settings.md` 6, 10, 11 and 16), each defaulting to what every build before it
    // did. A switch whose default is on is stored as its opposite.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) remote_red: ColourAction,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) remote_green: ColourAction,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) remote_yellow: ColourAction,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) remote_blue: ColourAction,
    /// Colored Buttons Reveal OSD, switched off: a colour button's action in the player leaves the
    /// transport as it was.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) colour_reveal_off: bool,
    /// Scroll Navigation (wheel), switched off: a wheel notch scrolls the page under it rather
    /// than stepping focus.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) wheel_navigation_off: bool,
    /// Show profiles when returning to the app: Who's watching comes up after the background.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) profiles_on_resume: bool,
    /// Skip Intro & Outro (the plugin), switched off: no Skip pill and no auto-skip.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) skip_segments_off: bool,
    /// Enable Debug Logs, switched off: the app's own lines stop reaching the event log (the C
    /// writers' lines do not, `nj_base::eventlog::set_enabled`).
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) debug_logs_off: bool,
    /// Show Debug Overlay: the event log's latest lines on screen.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) debug_overlay: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) debug_overlay_width: OverlaySize,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) debug_overlay_height: OverlaySize,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) debug_overlay_position: OverlayPosition,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hud_mode: HudMode,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hud_position: HudPosition,
    // ---- end controls-debug slice
    // ---- subtitle-features slice: Litefin's secondary subtitles, Overlapping Subtitles & Signs, Shadow
    // Opacity and Favorite Languages (`docs/litefin-settings.md` 1 and 8). Each default is Litefin's; a
    // switch whose default is on is stored as its opposite.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) secondary_subtitle_size: SecondarySubtitleSize,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) secondary_subtitle_position: SecondarySubtitlePosition,
    /// Overlapping Subtitles & Signs, switched off: a text track shows one cue at a time, its signs
    /// at the bottom.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_overlapping_off: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_shadow_opacity: SubtitleShadowOpacity,
    /// Favorite Languages: the server culture codes the language pickers and track menus list first,
    /// in the order they were picked; empty is every language.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) favorite_languages: Vec<String>,
    // ---- end subtitle-features slice
    // ---- display-misc slice: Litefin's Display rows JellyRust drew as fixed and Home's Hero
    // Background Quality (`docs/litefin-settings.md` 1 and 3), each defaulting to what every build
    // before it did. A switch whose Litefin default is on is stored as its opposite.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) image_quality: ImageQuality,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) details_image_quality: QualityOverride,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_image_quality: QualityOverride,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) time_source: TimeSource,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) timezone_offset: TimezoneOffset,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) screensaver_delay: ScreensaverDelay,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) screensaver_style: ScreensaverStyle,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) backdrop_dim: BackdropDim,
    /// Hide title and catchphrase: the backdrop screensaver draws its pictures alone.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) backdrop_hide_text: bool,
    /// Use Logo for Title, switched off: the backdrop screensaver writes each title.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) backdrop_logo_off: bool,
    /// Prevent screensaver during playback: the screensaver stays off the player, paused too.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) screensaver_playback_prevent: bool,
    /// Jellyfin Fallback Font File: the server's font file (`/FallbackFont/Fonts`) by name, or
    /// empty for none; the text system draws what the bundled faces lack with it.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) fallback_font: String,
    // ---- end display-misc slice
    // ---- display-look slice: Settings > Display's Button Style, Hide Unfocused Borders, Focus
    // Border Style, Loading Indicator Style, Icon Style, Icon Variant Preference and Text scale
    // (`docs/litefin-settings.md` 1), each defaulting to what every build before it drew.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) button_style: ButtonStyle,
    /// Hide Unfocused Borders: a control at rest draws its border transparent.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hide_unfocused_borders: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) focus_border_style: FocusBorderStyle,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) loader_style: LoaderStyle,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) icon_style: IconStyle,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) icon_variant: IconVariant,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) text_scale: TextScale,
    // ---- end display-look slice
    // ---- sidebar-features slice: Litefin's rail layouts, Sidebar Mode, Expanded Sidebar Color, the
    // logo and back controls, the library icons and the action row's names (`docs/litefin-settings.md`
    // 4 and 5). Each default is Litefin's, which is the rail and the action row every build drew.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_layout: SidebarLayout,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_mode: SidebarMode,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_expanded: SidebarExpanded,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) logo_settings: LogoSettings,
    /// Keep Dedicated Sidebar Button: the item the logo stands for stays on the rail.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) keep_sidebar_button: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_back_button: SidebarBackButton,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) sidebar_logo_color: SidebarLogoColor,
    /// Show Collapsed Library Icons: each library is a rail item of its own.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) collapsed_library_icons: bool,
    /// Hide Sidebar Library Header: the classic sidebar's My Media title is left out.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hide_sidebar_library_header: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) action_tooltips: ActionTooltips,
    // ---- end sidebar-features slice
    // ---- details-features slice: Litefin's Details Page layout and section rows, Show Version
    // Counts and Disable Card Scaling (`docs/litefin-settings.md` 2, 4 and 9). Each default is
    // Litefin's; a switch whose default is on is stored as its opposite.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) details_layout: DetailsLayout,
    /// Seasons & Episodes Details Layout: `None` follows the movies layout, as Litefin's unset key.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) episode_details_layout: Option<DetailsLayout>,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) episode_layout: EpisodeLayout,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) title_style: TitleStyle,
    /// Hide Next Up: a series page draws no Next Up row.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hide_next_up: bool,
    /// Include Current Episode in More From Season.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) include_current_episode: bool,
    /// Show Version Counts, switched off: no card counts its item's versions.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) version_counts_off: bool,
    /// Disable Card Scaling: a focused card keeps its size (its ring still shows).
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) card_scaling_off: bool,
    // ---- end details-features slice
    // ---- playback-tech slice: Litefin's HDR overrides, fMP4 HLS and MP2 Audio Force State
    // (`docs/litefin-settings.md` 6, 7 and 8). Over HDR the subtitles draw what they drew before
    // until an HDR row is picked; the playback rows default to the stream every build asked for. A
    // switch whose Litefin default is on is stored as its opposite.
    /// OSD HDR Darker White, switched off: the OSD keeps its whites over an HDR picture.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) osd_hdr_darker_white_off: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_text_color_hdr: HdrTextColor,
    /// HDR Text Opacity; `None` follows Text opacity, as every build drew HDR text.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_text_opacity_hdr: Option<Percent>,
    /// PGS HDR Opacity; `None` follows PGS opacity, as every build drew HDR image subtitles.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) subtitle_pgs_opacity_hdr: Option<Percent>,
    /// Prefer fMP4 HLS Container: the adaptive ladder asks for fMP4 segments on webOS 6 and later.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) prefer_fmp4_hls: bool,
    /// Force fMP4 HLS Container: the adaptive ladder asks for fMP4 segments on every set.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) force_fmp4_hls: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) force_mp2: ForceState,
    // ---- end playback-tech slice
    // ---- profiles-library slice: Litefin's Login Page Layout, Alphabet Selector Position and
    // Alphabet Quick-Jump Action (`docs/litefin-settings.md` 2 and 9), each defaulting to what every
    // build before it drew. A switch whose Litefin default is on is stored as its opposite.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) login_layout: LoginLayout,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) alpha_position: AlphaPosition,
    /// Alphabet Quick-Jump Action, switched off: a letter filters the Library's grid to its titles.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) alpha_filter: bool,
    // ---- end profiles-library slice
    // ---- home-layouts slice: Litefin's Media Rows Layout, Hero Style, Compact Mode and Reduce
    // Motion (Large Scrolls) (`docs/litefin-settings.md` 2, 3 and 9), each defaulting to the Home
    // every build before them drew. (Home Screen Layout is per profile: `Session::home_layouts`.)
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) media_rows_layout: MediaRowsLayout,
    /// Use Backdrops Instead of Thumbs: a wide card draws the backdrop ahead of the 16:9 thumb.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) backdrops_over_thumbs: bool,
    /// Force Expandable Posters: the landscape rows but My Media draw posters.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) force_expandable_posters: bool,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_style: HeroStyle,
    /// Compact Mode: the hero's short form. Litefin's default is on, the household's off.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hero_compact: bool,
    /// Reduce Motion (Large Scrolls): a long scroll jumps rather than glides.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) snap_large_scrolls: bool,
    // ---- end home-layouts slice
    // ---- player-extras slice: Litefin's Hide Ghost Mode Button, Playback Screen Lock and Local
    // Intros (`docs/litefin-settings.md` 4, 6 and 11), each at Litefin's default.
    /// Hide Ghost Mode Button: the details page offers no Ghost Mode.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) hide_ghost_mode: bool,
    /// Playback Screen Lock: the OSD carries the lock control.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) screen_lock: bool,
    /// Local Intros: a film or episode played from its start plays the server's intros for it first.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) local_intros: bool,
    // ---- end player-extras slice
    // ---- library-modes slice: Litefin's Default Library View Mode with its per-mode Items per
    // row, Library Thumbnails and Disable BlurHash in Library (`docs/litefin-settings.md` 2, 3 and
    // 9), each defaulting to Litefin's, which is what every build before them drew. A switch whose
    // Litefin default is on is stored as its opposite.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) library_view: LibraryView,
    /// The Library's View Mode menu's picks, per library and listing type ([`view_pick_key`]);
    /// a listing with none draws `library_view` (Litefin's `pref:library:viewMode:<id>[:<tab>]`).
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) library_view_picks: BTreeMap<String, LibraryView>,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) small_poster_columns: SmallPosterColumns,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) thumb_columns: ThumbColumns,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) banner_columns: BannerColumns,
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) library_thumbs: LibraryThumbs,
    /// Regenerate Thumbnails' count: each press moves it, so a static thumbnail picks again.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) library_thumb_seed: u32,
    /// Each library's static thumbnail by server, user and Jellyfin id (`jf::library_tiles`), so a
    /// profile never wears another's pick, the backdrop it wears until Regenerate Thumbnails
    /// forgets them all (Litefin's `libThumb:<id>`). A key of the id alone, as an older build kept
    /// it, matches no library and is drawn again.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) library_thumb_picks: BTreeMap<String, String>,
    /// Disable BlurHash in Library, switched off: a loading Library card wears its BlurHash.
    #[serde(deserialize_with = "soft", skip_serializing_if = "is_default")]
    pub(crate) library_blurhash: bool,
    // ---- end library-modes slice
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

// ---- home-details slice: the Home and Details Page choices ----------------------------------

/// A number picked from Litefin's fixed list, stored as the number. A stored number that is not
/// on the list fails to parse, so [`soft`] reads it as the default.
macro_rules! numeric_choice {
    ($(#[$doc:meta])* $name:ident, $default:expr, [$($v:expr),+ $(,)?]) => {
        $(#[$doc])*
        #[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
        #[serde(transparent)]
        pub(crate) struct $name(pub(crate) u16);
        impl Default for $name {
            fn default() -> Self { Self($default) }
        }
        impl $name {
            /// Every option, in the order the picker lists them.
            pub(crate) const LADDER: &'static [u16] = &[$($v),+];
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let v = u16::deserialize(d)?;
                Self::LADDER.contains(&v).then_some(Self(v)).ok_or_else(|| serde::de::Error::custom("not an option"))
            }
        }
    };
}

numeric_choice!(
    /// Litefin's Home Rows Limit: items per row. 12 is what every build before it asked.
    HomeRowsLimit, 12, [8, 10, 12, 15, 20, 25, 30, 50, 100, 200]);
numeric_choice!(
    /// Litefin's Max days in Next Up; 0 is Unlimited. 365 is what every build before it asked.
    NextUpDays, 365, [0, 1, 2, 3, 4, 5, 6, 7, 14, 21, 28, 30, 60, 90, 180, 365]);
numeric_choice!(
    /// Litefin's Carousel Switch Timer, in seconds.
    HeroInterval, 8, [2, 4, 5, 8, 10, 15, 20, 25, 30, 40, 60]);
numeric_choice!(
    /// Litefin's Carousel Item Count.
    HeroCount, 5, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 15, 20, 25, 30]);
numeric_choice!(
    /// Litefin's Overview Max Lines; 0 is Unlimited (Litefin's `none`, listed last).
    OverviewLines, 6, [2, 3, 4, 5, 6, 7, 8, 10, 12, 0]);

/// Where Home seats focus when it opens with the hero on. Litefin's default is the first row, but
/// Litefin keeps the hero on screen above a focused first row and this Home rises to the rows and
/// folds the hero away, so the default stays the hero every build before the setting opened on.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum HomeInitialFocus {
    FirstRow,
    #[default]
    Carousel,
}

impl HomeInitialFocus {
    pub(crate) const LADDER: [Self; 2] = [Self::FirstRow, Self::Carousel];
}

/// When the detail page shows its community and critic scores.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ScoreVisibility {
    #[default]
    All,
    /// Litefin's mystery mode: never.
    Mystery,
    /// Only once the item is watched.
    Watched,
}

impl ScoreVisibility {
    pub(crate) const LADDER: [Self; 3] = [Self::All, Self::Mystery, Self::Watched];

    pub(crate) fn shows(self, watched: bool) -> bool {
        match self {
            Self::All => true,
            Self::Mystery => false,
            Self::Watched => watched,
        }
    }
}

/// Which of the added and aired dates the detail page's meta row carries. The household shows
/// both, which is what every build before the setting drew.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ShowDates {
    None,
    #[default]
    Both,
    Added,
    Aired,
}

impl ShowDates {
    pub(crate) const LADDER: [Self; 4] = [Self::None, Self::Both, Self::Added, Self::Aired];

    pub(crate) fn added(self) -> bool {
        matches!(self, Self::Both | Self::Added)
    }

    pub(crate) fn aired(self) -> bool {
        matches!(self, Self::Both | Self::Aired)
    }
}

/// Which crew and catalogue rows the detail page's rich-metadata table lists, Litefin's
/// `richMetadataStyle`. JellyRust has no Tags row, so `All` lists what `GenresStudiosWriters` does.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum RichMetadata {
    All,
    #[default]
    GenresStudiosWriters,
    GenresWriters,
    GenresOnly,
    None,
}

impl RichMetadata {
    pub(crate) const LADDER: [Self; 5] =
        [Self::All, Self::GenresStudiosWriters, Self::GenresWriters, Self::GenresOnly, Self::None];

    pub(crate) fn genres(self) -> bool {
        self != Self::None
    }

    /// Directors and writers: every style that keeps more than the genres.
    pub(crate) fn crew(self) -> bool {
        matches!(self, Self::All | Self::GenresStudiosWriters | Self::GenresWriters)
    }

    pub(crate) fn studios(self) -> bool {
        matches!(self, Self::All | Self::GenresStudiosWriters)
    }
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

// ---- look-settings slice: the Layout and Sidebar choices ---------------------------------------

numeric_choice!(
    /// Litefin's Default Items Per Row in the poster view (its only view here), 4 to 7. 7 is what
    /// every build before it drew.
    GridColumns, 7, [4, 5, 6, 7]);

/// Litefin's Card Labels: what a catalog card's label block says.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum CardLabels {
    #[default]
    TitleAndSubtitle,
    TitleOnly,
    /// The title alone, wrapped onto a second line in the subtitle's place.
    TitleTwoLines,
    Hidden,
}

impl CardLabels {
    pub(crate) const LADDER: [Self; 4] = [Self::TitleAndSubtitle, Self::TitleOnly, Self::TitleTwoLines, Self::Hidden];
}

/// One of the rail's nav items, as the sidebar settings name it.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum RailItem {
    Home,
    Favorites,
    Search,
    Random,
    Libraries,
    Settings,
}

impl RailItem {
    /// The rail's order every build before Sidebar Order drew, Litefin's modern one.
    pub(crate) const ALL: [Self; 6] = [Self::Home, Self::Favorites, Self::Search, Self::Random, Self::Libraries, Self::Settings];

    /// Home and Settings cannot be hidden (Litefin's `isItemLocked`, modern layouts).
    pub(crate) fn locked(self) -> bool {
        matches!(self, Self::Home | Self::Settings)
    }
}

/// Initial Sidebar Focus. Litefin enters its sidebar on Home unless told otherwise; this rail has
/// always entered on the current page's item, so that stays the default, and the other options
/// are Litefin's visible items (Libraries is not one, as in Litefin).
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SidebarFocus {
    #[default]
    CurrentPage,
    Home,
    Favorites,
    Search,
    Random,
    Settings,
}

impl SidebarFocus {
    pub(crate) const LADDER: [Self; 6] = [Self::CurrentPage, Self::Home, Self::Favorites, Self::Search, Self::Random, Self::Settings];

    /// The item it names; `None` for the current page's.
    pub(crate) fn item(self) -> Option<RailItem> {
        Some(match self {
            Self::CurrentPage => return None,
            Self::Home => RailItem::Home,
            Self::Favorites => RailItem::Favorites,
            Self::Search => RailItem::Search,
            Self::Random => RailItem::Random,
            Self::Settings => RailItem::Settings,
        })
    }
}

/// Sidebar Order: every rail item once, top first, and the ones left out. Stored as written and
/// mended when it is read (`From<RawSidebarOrder>`), so a list that lost or repeated an item, or
/// hides a locked one, still names each item once and never hides Home or Settings.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(from = "RawSidebarOrder")]
pub(crate) struct SidebarOrder {
    order: Vec<RailItem>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    hidden: Vec<RailItem>,
}

#[derive(Deserialize)]
struct RawSidebarOrder {
    #[serde(default)]
    order: Vec<RailItem>,
    #[serde(default)]
    hidden: Vec<RailItem>,
}

impl From<RawSidebarOrder> for SidebarOrder {
    fn from(raw: RawSidebarOrder) -> Self {
        let mut order = Vec::with_capacity(RailItem::ALL.len());
        for item in raw.order.into_iter().chain(RailItem::ALL) {
            if !order.contains(&item) { order.push(item); }
        }
        let mut hidden: Vec<RailItem> = Vec::new();
        for item in raw.hidden.into_iter().filter(|i| !i.locked()) {
            if !hidden.contains(&item) { hidden.push(item); }
        }
        hidden.sort_by_key(|i| RailItem::ALL.iter().position(|a| a == i));
        Self { order, hidden }
    }
}

impl Default for SidebarOrder {
    fn default() -> Self {
        Self { order: RailItem::ALL.to_vec(), hidden: Vec::new() }
    }
}

impl SidebarOrder {
    /// The items the rail lists, top first.
    pub(crate) fn shown(&self) -> impl Iterator<Item = RailItem> + '_ {
        self.order.iter().copied().filter(|i| !self.hidden.contains(i))
    }

    pub(crate) fn is_hidden(&self, item: RailItem) -> bool {
        self.hidden.contains(&item)
    }

    /// `item`'s Settings choice: its place among the items the rail lists (0 is the top), or one
    /// past the last place there can be while it is hidden.
    pub(crate) fn choice(&self, item: RailItem) -> u8 {
        if self.is_hidden(item) { return RailItem::ALL.len() as u8; }
        self.shown().position(|i| i == item).unwrap_or(0) as u8
    }

    /// Choose for `item`: a place among the listed items moves it there, the item standing there
    /// taking its old place (a hidden item comes back in at that place, the rest moving down; a
    /// place past the last listed one is the last); one past the last place there can be hides
    /// it (never Home or Settings).
    pub(crate) fn choose(&mut self, item: RailItem, v: u8) {
        let at = v as usize;
        if at >= RailItem::ALL.len() {
            if !item.locked() && !self.hidden.contains(&item) {
                self.hidden.push(item);
                self.hidden.sort_by_key(|i| RailItem::ALL.iter().position(|a| a == i));
            }
            return;
        }
        let was_hidden = self.is_hidden(item);
        self.hidden.retain(|i| *i != item);
        let mut shown: Vec<RailItem> = self.shown().collect();
        let (from, at) = (shown.iter().position(|i| *i == item).unwrap_or(0), at.min(shown.len() - 1));
        if was_hidden {
            shown.remove(from);
            shown.insert(at, item);
        } else {
            shown.swap(from, at);
        }
        // a hidden item keeps no place: the hidden ones follow the listed ones
        self.order = shown.into_iter().chain(self.hidden.iter().copied()).collect();
    }
}
// ---- end look-settings slice

// ---- subtitles-osd slice: the Player OSD and Subtitles choices ------------------------------

/// A number picked from a fixed list (Litefin's slider range at a picker's step), stored as the
/// number; one off the list reads as the default ([`soft`]).
macro_rules! ladder {
    ($(#[$doc:meta])* $name:ident($t:ty), $default:expr, [$($v:expr),+ $(,)?]) => {
        $(#[$doc])*
        #[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
        #[serde(transparent)]
        pub(crate) struct $name(pub(crate) $t);
        impl Default for $name {
            fn default() -> Self { Self($default) }
        }
        impl $name {
            /// Every option, in the order the picker lists them.
            pub(crate) const LADDER: &'static [$t] = &[$($v),+];
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                let v = <$t>::deserialize(d)?;
                Self::LADDER.contains(&v).then_some(Self(v)).ok_or_else(|| serde::de::Error::custom("not an option"))
            }
        }
    };
}

ladder!(
    /// An opacity in percent, Litefin's 0 to 100 slider at its step of 5.
    Percent(u8), 100, [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90, 95, 100]);
ladder!(
    /// Litefin's Custom Size: the caption's face as a percent of the screen height (vh). 0 is Off,
    /// the Text size pick, which is what Litefin draws until its Text size is Custom.
    SubtitleCustomSize(u8), 0, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20]);
ladder!(
    /// Litefin's Absolute Position: the caption's foot this percent of the screen above its bottom
    /// edge, at a step of 5. `None` is Off, the Vertical position pick.
    SubtitleCustomPosition(Option<u8>), None,
    [None, Some(0), Some(5), Some(10), Some(15), Some(20), Some(25), Some(30), Some(35), Some(40), Some(45), Some(50),
        Some(55), Some(60), Some(65), Some(70), Some(75), Some(80), Some(85), Some(90), Some(95), Some(100)]);
ladder!(
    /// The ASS Font Scale in tenths, 0.5 to 3.0.
    AssFontScale(u8), 10, [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30]);
ladder!(
    /// The ASS Vertical Offset in pixels of the 1080-line screen, -100 to 750 at a step of 25; up
    /// is positive.
    AssBottomOffset(i16), 0, [-100, -75, -50, -25, 0, 25, 50, 75, 100, 125, 150, 175, 200, 225, 250, 275, 300, 325, 350,
        375, 400, 425, 450, 475, 500, 525, 550, 575, 600, 625, 650, 675, 700, 725, 750]);
ladder!(
    /// An ASS outline or shadow thickness in tenths of a script pixel, 0 to 5 at a step of 0.5.
    AssThickness(u8), 10, [0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50]);
ladder!(
    /// The ASS Line Height: pixels added between lines, -50 to 50 at a step of 5.
    AssLineHeight(i8), 0, [-50, -45, -40, -35, -30, -25, -20, -15, -10, -5, 0, 5, 10, 15, 20, 25, 30, 35, 40, 45, 50]);
ladder!(
    /// The ASS Letter Spacing: pixels added between letters, -20 to 40 at a step of 2.
    AssLetterSpacing(i8), 0, [-20, -18, -16, -14, -12, -10, -8, -6, -4, -2, 0, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20, 22, 24,
        26, 28, 30, 32, 34, 36, 38, 40]);

impl Percent {
    pub(crate) fn fraction(self) -> f32 {
        f32::from(self.0.min(100)) / 100.0
    }
}

/// Where the HUD's ring lands when a hidden transport comes back (Litefin's OSD Focus Restore).
/// Every build before the setting landed on the seek bar for an arrow and toggled play/pause on OK,
/// which is `Seekbar`; Litefin's default parks on Play/Pause.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum OsdFocusRestore {
    #[default]
    Always,
    /// Play/Pause after 10 s hidden, else where it was.
    Timeout,
    Remember,
    Seekbar,
}

impl OsdFocusRestore {
    pub(crate) const LADDER: [Self; 4] = [Self::Always, Self::Timeout, Self::Remember, Self::Seekbar];
    /// How long the transport must have been hidden before `Timeout` parks on Play/Pause.
    pub(crate) const TIMEOUT_MS: u32 = 10_000;

    /// Does a transport hidden for `hidden_ms` come back on Play/Pause (true), the seek bar
    /// (false), or where its ring was (`None`)?
    pub(crate) fn lands_on_play(self, hidden_ms: u32) -> Option<bool> {
        match self {
            Self::Always => Some(true),
            Self::Timeout => (hidden_ms >= Self::TIMEOUT_MS).then_some(true),
            Self::Remember => None,
            Self::Seekbar => Some(false),
        }
    }
}

/// The OSD logo's box (Litefin's `.osd-title-logo.logo-*`): the logo is contained in it.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum OsdLogoSize {
    Small,
    #[default]
    Medium,
    Large,
    ExtraLarge,
    Xxl,
}

impl OsdLogoSize {
    pub(crate) const LADDER: [Self; 5] = [Self::Small, Self::Medium, Self::Large, Self::ExtraLarge, Self::Xxl];

    /// The box's `(max width, max height)`.
    pub(crate) fn bounds(self) -> (f32, f32) {
        match self {
            Self::Small => (140.0, 36.0),
            Self::Medium => (200.0, 52.0),
            Self::Large => (260.0, 68.0),
            Self::ExtraLarge => (320.0, 84.0),
            Self::Xxl => (380.0, 100.0),
        }
    }
}

/// What the seek row's right-hand time says. `Total` is what every build before the setting drew.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum OsdTimeDisplay {
    #[default]
    Total,
    Remaining,
    /// The total on the seek row, the remaining time beside "Ends at".
    Both,
}

impl OsdTimeDisplay {
    pub(crate) const LADDER: [Self; 3] = [Self::Total, Self::Remaining, Self::Both];
}

/// Litefin's subtitle Background Color: none, or a box in one of its seven subtitle colours.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SubtitleBackground {
    #[default]
    None,
    White,
    LightGrey,
    DarkGrey,
    Black,
    Yellow,
    Cyan,
    Blue,
}

impl SubtitleBackground {
    pub(crate) const LADDER: [Self; 8] =
        [Self::None, Self::White, Self::LightGrey, Self::DarkGrey, Self::Black, Self::Yellow, Self::Cyan, Self::Blue];

    /// The colour as `0xRRGGBB` (Litefin's hex values); `None` for no box.
    pub(crate) fn rgb(self) -> Option<u32> {
        Some(match self {
            Self::None => return None,
            Self::White => 0xFF_FF_FF,
            Self::LightGrey => 0xD3_D3_D3,
            Self::DarkGrey => 0xA9_A9_A9,
            Self::Black => 0x00_00_00,
            Self::Yellow => 0xFF_FF_00,
            Self::Cyan => 0x00_FF_FF,
            Self::Blue => 0x00_00_FF,
        })
    }
}
// ---- end subtitles-osd slice
// ---- seerr-discover slice: the streaming availability country ------------------------------

/// The countries Streaming availability country offers, as ISO 3166-1 codes (TMDB's watch
/// provider regions the households of the shipped languages are in, and the large markets).
pub(crate) const WATCH_REGIONS: [&str; 36] = ["AR", "AT", "AU", "BE", "BR", "BY", "CA", "CH", "CL", "CO", "CZ", "DE",
    "DK", "ES", "FI", "FR", "GB", "HU", "IE", "IN", "IT", "JP", "KR", "MX", "NL", "NO", "NZ", "PL", "PT", "RO", "RU", "SE",
    "TR", "UA", "US", "ZA"];

/// The country a locale (`pl-PL`, `en_US`) names, when it is one of [`WATCH_REGIONS`]; else US.
/// Litefin falls back to one fixed country (`WatchProviders.js`, IT); the television's own locale
/// is the better guess for a household, so that is the default here.
pub(crate) fn locale_region(locale: &str) -> &'static str {
    let code = locale.split(['-', '_']).nth(1).unwrap_or("").to_ascii_uppercase();
    WATCH_REGIONS.iter().find(|r| **r == code).copied().unwrap_or("US")
}

impl UiPrefs {
    /// The country whose streaming services are shown: the one picked, else the TV's.
    pub(crate) fn watch_region(&self) -> &str {
        self.watch_region.as_deref().filter(|r| WATCH_REGIONS.contains(r))
            .unwrap_or_else(|| locale_region(nj_platform::i18n::current().format_locale()))
    }
}
// ---- end seerr-discover slice
// ---- browse-look slice: the card, hero and rail looks -----------------------------------------

numeric_choice!(
    /// Litefin's Card Size Scale, 100% to 150% in steps of 5.
    CardSize, 100, [100, 105, 110, 115, 120, 125, 130, 135, 140, 145, 150]);
numeric_choice!(
    /// Litefin's Card Label Scale from 100% up, in steps of 5 (its 80% to 95% set a subtitle below
    /// the type ladder).
    CardLabelScale, 100, [100, 105, 110, 115, 120, 125, 130, 135, 140, 145, 150]);
numeric_choice!(
    /// Litefin's Text Vignette Contrast; 0 is Transparent. The household's hero style draws no
    /// vignette at any level, so Transparent is the look every build before the setting drew.
    HeroVignette, 0, [0, 10, 20, 30, 40, 50, 60, 70, 80, 90]);

/// Card Label Alignment, in Litefin's order.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum CardLabelAlign {
    Center,
    #[default]
    Start,
    End,
}

/// Badge Style. Auto follows the rows' layout, and JellyRust's classic rows are tinted.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum BadgeStyle {
    #[default]
    Auto,
    Tinted,
    Dark,
}

#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum CardRatingSource {
    #[default]
    Community,
    Critic,
}

/// Card Rating Icon: a star, the source's own mark (the tomato for a critic score), or none.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum CardRatingIcon {
    #[default]
    Star,
    Source,
    None,
}

/// The hero's Indicator Style.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum HeroIndicator {
    #[default]
    Dots,
    Lines,
    Progress,
}

/// Sidebar Items Alignment: where the item block sits between the logo and the account.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SidebarAlign {
    Top,
    #[default]
    Center,
    Bottom,
}

/// Sidebar Selected Color: the current page's icon at rest.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SidebarSelected {
    #[default]
    White,
    Accent,
    Grey,
    Black,
}

/// Sidebar Unselected Color: every other icon at rest.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SidebarUnselected {
    #[default]
    Grey,
    White,
    Black,
    Accent,
}

/// Collapsed Sidebar Color: the plate behind the rail.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum SidebarCollapsed {
    Theme,
    Black,
    Semi,
    TintedSemi,
    #[default]
    Transparent,
}

impl CardLabelAlign {
    pub(crate) const LADDER: [Self; 3] = [Self::Center, Self::Start, Self::End];
}
impl BadgeStyle {
    pub(crate) const LADDER: [Self; 3] = [Self::Auto, Self::Tinted, Self::Dark];
}
impl CardRatingSource {
    pub(crate) const LADDER: [Self; 2] = [Self::Community, Self::Critic];
}
impl CardRatingIcon {
    pub(crate) const LADDER: [Self; 3] = [Self::Star, Self::Source, Self::None];
}
impl HeroIndicator {
    pub(crate) const LADDER: [Self; 3] = [Self::Dots, Self::Lines, Self::Progress];
}
impl SidebarAlign {
    pub(crate) const LADDER: [Self; 3] = [Self::Top, Self::Center, Self::Bottom];
}
impl SidebarSelected {
    pub(crate) const LADDER: [Self; 4] = [Self::White, Self::Accent, Self::Grey, Self::Black];
}
impl SidebarUnselected {
    pub(crate) const LADDER: [Self; 4] = [Self::Grey, Self::White, Self::Black, Self::Accent];
}
impl SidebarCollapsed {
    pub(crate) const LADDER: [Self; 5] = [Self::Theme, Self::Black, Self::Semi, Self::TintedSemi, Self::Transparent];
}
// ---- end browse-look slice

// ---- theme-accent slice
impl UiPrefs {
    /// Theme Color's code; `None` for the default accent, and for a stored value that is not
    /// `#rrggbb`, which reads as the default.
    pub(crate) fn theme_rgb(&self) -> Option<[u8; 3]> {
        let hex = self.theme_color.as_deref()?.strip_prefix('#')?;
        let byte = |i: usize| hex.get(i..i + 2).and_then(|b| u8::from_str_radix(b, 16).ok());
        if hex.len() != 6 {
            return None;
        }
        Some([byte(0)?, byte(2)?, byte(4)?])
    }

    /// Store `rgb` as Theme Color (`None`, the default accent, stores nothing).
    pub(crate) fn set_theme_rgb(&mut self, rgb: Option<[u8; 3]>) {
        self.theme_color = rgb.map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}"));
    }
}
// ---- end theme-accent slice

// ---- theme-modes slice
/// Theme Mode as Litefin stores it (`litefin:themeMode`); [`ThemeMode::LADDER`] is its picker's
/// order, the light modes among the dark ones (theme-light slice).
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ThemeMode {
    #[default]
    Black,
    Ambient,
    Ember,
    Sunset,
    Nocturne,
    Abyss,
    Cyberpunk,
    Tinted,
    ClassicDark,
    TintedLight,
    Frost,
    Paper,
    ClassicLight,
}

impl ThemeMode {
    pub(crate) const LADDER: [Self; 13] = [Self::Black, Self::Ambient, Self::Ember, Self::Sunset, Self::Nocturne, Self::Abyss,
        Self::Cyberpunk, Self::Tinted, Self::TintedLight, Self::ClassicDark, Self::Frost, Self::Paper, Self::ClassicLight];
}
// ---- end theme-modes slice

// osd-look slice: its option types live beside this file (after `ladder!`, which they use)
mod osd_look;
pub(crate) use osd_look::*;
// playback-look slice
mod playback_look;
pub(crate) use playback_look::*;
// home-rows slice
mod home_rows;
pub(crate) use home_rows::*;
// playback-features slice
mod playback_features;
pub(crate) use playback_features::*;
// performance-fixed slice
mod performance_fixed;
pub(crate) use performance_fixed::*;
// osd-features slice
mod osd_features;
pub(crate) use osd_features::*;
// controls-debug slice
mod controls_debug;
pub(crate) use controls_debug::*;
// subtitle-features slice
mod subtitle_features;
pub(crate) use subtitle_features::*;
// display-misc slice
mod display_misc;
pub(crate) use display_misc::*;
// display-look slice
mod display_look;
pub(crate) use display_look::*;
// sidebar-features slice
mod sidebar_features;
pub(crate) use sidebar_features::*;
// details-features slice
mod details_features;
pub(crate) use details_features::*;
// playback-tech slice
mod playback_tech;
pub(crate) use playback_tech::*;
// profiles-library slice
mod profiles_library;
pub(crate) use profiles_library::*;
// home-layouts slice
mod home_layouts;
pub(crate) use home_layouts::*;
// library-modes slice
mod library_modes;
pub(crate) use library_modes::*;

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

    // ---- home-details slice

    /// The defaults are what every build before these settings did, or Litefin's default where
    /// the catalogue lists that as a change; none of them is written.
    #[test]
    fn the_home_and_details_defaults() {
        let p = UiPrefs::default();
        assert_eq!(p.home_rows_limit.0, 12);
        assert_eq!(p.next_up_days.0, 365);
        assert_eq!(p.hero_interval.0, 8);
        assert_eq!(p.hero_count.0, 5);
        assert_eq!(p.overview_lines.0, 6);
        assert_eq!(p.show_dates, ShowDates::Both, "the household's both dates");
        assert_eq!(p.rich_metadata, RichMetadata::GenresStudiosWriters);
        assert_eq!(p.home_initial_focus, HomeInitialFocus::Carousel);
        assert!(!p.hero_carousel_off && !p.hide_technical_details && !p.episode_info_plain, "the on-by-default switches");
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
    }

    /// A value a picker never offers (an unknown word, a number off the list, a wrong type) reads
    /// as that one setting's default; the neighbours keep theirs.
    #[test]
    fn an_unknown_home_or_details_value_reads_as_the_default() {
        let raw = r#"{"ui_prefs":{"home_rows_limit":13,"next_up_days":"7","hero_interval":2,"hero_count":-1,
            "overview_lines":0,"score_visibility":"secret","show_dates":"aired","rich_metadata":"tags",
            "home_initial_focus":"first-row","hide_cast":"yes","hide_similar":true}}"#;
        let s: Session = serde_json::from_str(raw).unwrap();
        let p = &s.ui_prefs;
        assert_eq!(p.home_rows_limit, HomeRowsLimit::default(), "13 is no option");
        assert_eq!(p.next_up_days, NextUpDays::default(), "a string is no number");
        assert_eq!(p.hero_interval.0, 2);
        assert_eq!(p.hero_count, HeroCount::default());
        assert_eq!(p.overview_lines.0, 0, "Unlimited");
        assert_eq!(p.score_visibility, ScoreVisibility::All);
        assert_eq!(p.show_dates, ShowDates::Aired);
        assert_eq!(p.rich_metadata, RichMetadata::GenresStudiosWriters);
        assert_eq!(p.home_initial_focus, HomeInitialFocus::FirstRow);
        assert!(!p.hide_cast && p.hide_similar);
        let sizes = [HomeRowsLimit::LADDER, NextUpDays::LADDER, HeroInterval::LADDER, HeroCount::LADDER, OverviewLines::LADDER]
            .map(<[u16]>::len);
        assert_eq!(sizes, [10, 16, 11, 15, 10], "Litefin's option counts");
        let mut p = UiPrefs::default();
        p.hero_count = HeroCount(30);
        p.show_dates = ShowDates::None;
        let back: UiPrefs = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p, "a stored choice round-trips");
    }

    /// seerr-discover slice: the streaming country follows the TV's locale until one is picked,
    /// and a locale whose country is not offered reads as US.
    #[test]
    fn the_streaming_country_defaults_to_the_locales_own() {
        assert_eq!(locale_region("pl-PL"), "PL");
        assert_eq!(locale_region("be_BY"), "BY");
        assert_eq!(locale_region("es-mx"), "MX");
        assert_eq!(locale_region("en"), "US", "no country in the locale");
        assert_eq!(locale_region("xx-ZZ"), "US", "a country not offered");
        let p = UiPrefs::default();
        assert!(!p.seerr_recommendations_off && !p.watch_providers, "Litefin's defaults: recommendations on, services off");
        assert_eq!(p.watch_region(), locale_region(nj_platform::i18n::current().format_locale()));
        let picked = UiPrefs { watch_region: Some("DE".into()), ..Default::default() };
        assert_eq!(picked.watch_region(), "DE");
        let stale = UiPrefs { watch_region: Some("QQ".into()), ..Default::default() };
        assert_eq!(stale.watch_region(), p.watch_region(), "a code no longer offered follows the locale");
    }

    #[test]
    fn each_style_keeps_litefins_rows() {
        use RichMetadata as R;
        let rows = |s: R| (s.genres(), s.crew(), s.studios());
        assert_eq!(rows(R::All), (true, true, true));
        assert_eq!(rows(R::GenresStudiosWriters), (true, true, true));
        assert_eq!(rows(R::GenresWriters), (true, true, false));
        assert_eq!(rows(R::GenresOnly), (true, false, false));
        assert_eq!(rows(R::None), (false, false, false));
        assert_eq!(ShowDates::LADDER.map(|d| (d.added(), d.aired())), [(false, false), (true, true), (true, false), (false, true)]);
        assert_eq!(ScoreVisibility::LADDER.map(|v| (v.shows(false), v.shows(true))), [(true, true), (false, false), (false, true)]);
    }

    // ---- look-settings slice

    /// The defaults are what every build before these settings drew, and none of them is written.
    #[test]
    fn the_layout_and_sidebar_defaults() {
        let p = UiPrefs::default();
        assert_eq!(p.grid_columns.0, 7);
        assert_eq!(p.card_labels, CardLabels::TitleAndSubtitle);
        assert_eq!(p.sidebar_focus, SidebarFocus::CurrentPage);
        assert_eq!(p.sidebar_order.shown().collect::<Vec<_>>(), RailItem::ALL);
        assert!(!p.loop_text_off && !p.episode_badges_off && !p.hide_episode_counts && !p.hide_progress_bar && !p.swap_episode_titles);
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
    }

    /// A value a picker never offers reads as that one setting's default; the neighbours keep theirs.
    #[test]
    fn an_unknown_layout_or_sidebar_value_reads_as_the_default() {
        let raw = r#"{"ui_prefs":{"grid_columns":8,"card_labels":"marquee","sidebar_focus":"discover",
            "sidebar_order":{"order":["syncplay"]},"swap_episode_titles":"yes","hide_progress_bar":true}}"#;
        let s: Session = serde_json::from_str(raw).unwrap();
        let p = &s.ui_prefs;
        assert_eq!(p.grid_columns, GridColumns::default(), "8 is no option");
        assert_eq!(p.card_labels, CardLabels::TitleAndSubtitle);
        assert_eq!(p.sidebar_focus, SidebarFocus::CurrentPage);
        assert_eq!(p.sidebar_order, SidebarOrder::default(), "an item the rail does not have");
        assert!(!p.swap_episode_titles && p.hide_progress_bar);
        let s: Session = serde_json::from_str(r#"{"ui_prefs":{"grid_columns":5,"card_labels":"title-two-lines",
            "sidebar_focus":"search"}}"#).unwrap();
        assert_eq!((s.ui_prefs.grid_columns.0, s.ui_prefs.card_labels, s.ui_prefs.sidebar_focus),
            (5, CardLabels::TitleTwoLines, SidebarFocus::Search));
    }

    /// A stored order that lost or repeated an item, or hides a locked one, still lists every item
    /// once and never hides Home or Settings; a choice round-trips through the stored form.
    #[test]
    fn the_sidebar_order_reads_back_whole() {
        use RailItem as R;
        let s: Session = serde_json::from_str(r#"{"ui_prefs":{"sidebar_order":{"order":["search","search","home"],
            "hidden":["settings","random","random"]}}}"#).unwrap();
        let o = &s.ui_prefs.sidebar_order;
        assert_eq!(o.shown().collect::<Vec<_>>(), [R::Search, R::Home, R::Favorites, R::Libraries, R::Settings]);
        assert!(o.is_hidden(R::Random) && !o.is_hidden(R::Settings));
        let mut p = UiPrefs::default();
        p.sidebar_order.choose(R::Settings, 0);
        p.sidebar_order.choose(R::Favorites, 6);
        p.sidebar_order.choose(R::Home, 6);
        let json = serde_json::to_string(&p).unwrap();
        let back: UiPrefs = serde_json::from_str(&json).unwrap();
        assert_eq!(back, p, "{json}");
        assert_eq!(back.sidebar_order.shown().collect::<Vec<_>>(), [R::Settings, R::Search, R::Random, R::Libraries, R::Home]);
        assert_eq!(back.sidebar_order.choice(R::Favorites), 6, "hidden");
        assert_eq!(back.sidebar_order.choice(R::Home), 4, "Home cannot be hidden: it keeps the place it was swapped to, the fifth of five");
        p.sidebar_order.choose(R::Favorites, 1);
        assert_eq!(p.sidebar_order.choice(R::Favorites), 1, "a place shows it again, there");
    }

    /// A place is a place on the rail as it is drawn: the hidden items take none, so the read-outs
    /// count the listed items and a move always moves something the reader can see.
    #[test]
    fn sidebar_places_count_the_listed_items_alone() {
        use RailItem as R;
        let mut o = SidebarOrder::default();
        o.choose(R::Favorites, 6);
        assert_eq!([R::Home, R::Search, R::Settings].map(|i| o.choice(i)), [0, 1, 4], "five places on a five-item rail");
        o.choose(R::Search, 2);
        assert_eq!(o.shown().collect::<Vec<_>>(), [R::Home, R::Random, R::Search, R::Libraries, R::Settings],
            "the third place swaps Search with Random, not with the hidden Favorites");
        o.choose(R::Settings, 5);
        assert_eq!(o.choice(R::Settings), 4, "a place past the rail's end is its last");
        o.choose(R::Favorites, 0);
        assert_eq!(o.shown().collect::<Vec<_>>(), [R::Favorites, R::Home, R::Random, R::Search, R::Libraries, R::Settings],
            "a hidden item comes back in at its place, the rest moving down");
    }

    #[test]
    fn every_layout_and_sidebar_option_has_its_own_stored_name() {
        let names = |v: Vec<String>, want: &[&str]| assert_eq!(v, want.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>());
        names(CardLabels::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect(),
            &["title-and-subtitle", "title-only", "title-two-lines", "hidden"]);
        names(SidebarFocus::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect(),
            &["current-page", "home", "favorites", "search", "random", "settings"]);
        names(RailItem::ALL.iter().map(|v| serde_json::to_string(v).unwrap()).collect(),
            &["home", "favorites", "search", "random", "libraries", "settings"]);
        assert_eq!(GridColumns::LADDER, [4, 5, 6, 7], "Litefin's poster columns");
    }

    // ---- subtitles-osd slice

    /// The defaults are Litefin's (`docs/litefin-settings.md` 6 and 8); none of them is written.
    #[test]
    fn the_osd_and_subtitle_defaults_are_litefins() {
        let p = UiPrefs::default();
        assert_eq!(p.osd_focus_restore, OsdFocusRestore::Always);
        assert_eq!((p.osd_logo_size, p.osd_time_display), (OsdLogoSize::Medium, OsdTimeDisplay::Total));
        assert!(!p.player_cursor_off && !p.subtitle_keep_colors, "Enable Player Cursor and Override Colors are on");
        assert!(!p.ok_shows_osd_only && !p.osd_show_logo && !p.prefer_external_subtitles && !p.disable_ass_styling && !p.ass_overrides);
        assert_eq!((p.subtitle_custom_size.0, p.subtitle_custom_position.0), (0, None), "Off: the size and position picks");
        assert_eq!((p.subtitle_text_opacity.0, p.subtitle_pgs_opacity.0, p.subtitle_background_opacity.0), (100, 100, 100));
        assert_eq!(p.subtitle_background, SubtitleBackground::None);
        assert_eq!((p.ass_font_scale.0, p.ass_outline.0, p.ass_shadow.0), (10, 10, 10), "1.0, 1.0 px, 1.0 px");
        assert_eq!((p.ass_bottom_offset.0, p.ass_line_height.0, p.ass_letter_spacing.0), (0, 0, 0));
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
    }

    /// A value no picker offers (an unknown word, a number off the list, a wrong type) reads as that
    /// one setting's default; the neighbours keep theirs.
    #[test]
    fn an_unknown_osd_or_subtitle_value_reads_as_the_default() {
        let raw = r#"{"ui_prefs":{"osd_focus_restore":"nowhere","osd_logo_size":"xxl","osd_time_display":7,
            "subtitle_custom_size":21,"subtitle_custom_position":12,"subtitle_text_opacity":55,"subtitle_pgs_opacity":"50",
            "subtitle_background":"magenta","subtitle_background_opacity":0,"ass_font_scale":31,"ass_bottom_offset":-75,
            "ass_outline":3,"ass_shadow":50,"ass_line_height":-50,"ass_letter_spacing":3,"ok_shows_osd_only":"yes",
            "player_cursor_off":true}}"#;
        let s: Session = serde_json::from_str(raw).unwrap();
        let p = &s.ui_prefs;
        assert_eq!(p.osd_focus_restore, OsdFocusRestore::Always);
        assert_eq!(p.osd_logo_size, OsdLogoSize::Xxl, "a known value beside unknown ones reads");
        assert_eq!(p.osd_time_display, OsdTimeDisplay::Total);
        assert_eq!(p.subtitle_custom_size, SubtitleCustomSize::default(), "21 vh is past the slider");
        assert_eq!(p.subtitle_custom_position, SubtitleCustomPosition::default(), "12 is off the step of 5");
        assert_eq!((p.subtitle_text_opacity.0, p.subtitle_pgs_opacity.0, p.subtitle_background_opacity.0), (55, 100, 0));
        assert_eq!(p.subtitle_background, SubtitleBackground::None);
        assert_eq!((p.ass_font_scale.0, p.ass_bottom_offset.0), (10, -75));
        assert_eq!((p.ass_outline.0, p.ass_shadow.0, p.ass_line_height.0, p.ass_letter_spacing.0), (10, 50, -50, 0));
        assert!(!p.ok_shows_osd_only && p.player_cursor_off);
        let mut p = UiPrefs::default();
        p.subtitle_custom_position = SubtitleCustomPosition(Some(0));
        p.osd_focus_restore = OsdFocusRestore::Seekbar;
        p.subtitle_background = SubtitleBackground::LightGrey;
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<UiPrefs>(&json).unwrap(), p, "{json}");
        assert!(json.contains(r#""osd_focus_restore":"seekbar""#) && json.contains(r#""subtitle_background":"light-grey""#)
            && json.contains(r#""subtitle_custom_position":0"#), "{json}");
    }

    #[test]
    fn the_osd_and_subtitle_ladders_mirror_litefins_ranges() {
        assert_eq!(OsdFocusRestore::LADDER.len(), 4);
        assert_eq!(OsdLogoSize::LADDER.map(OsdLogoSize::bounds), [(140.0, 36.0), (200.0, 52.0), (260.0, 68.0), (320.0, 84.0),
            (380.0, 100.0)], "Litefin's .osd-title-logo boxes");
        assert_eq!(SubtitleBackground::LADDER.map(SubtitleBackground::rgb), [None, Some(0xFFFFFF), Some(0xD3D3D3), Some(0xA9A9A9),
            Some(0), Some(0xFFFF00), Some(0x00FFFF), Some(0x0000FF)], "none, then Litefin's seven colours");
        let ends = |l: &[u8]| (l[0], l[l.len() - 1]);
        assert_eq!((ends(Percent::LADDER), ends(SubtitleCustomSize::LADDER), ends(AssFontScale::LADDER), ends(AssThickness::LADDER)),
            ((0, 100), (0, 20), (5, 30), (0, 50)));
        assert_eq!((AssBottomOffset::LADDER[0], *AssBottomOffset::LADDER.last().unwrap()), (-100, 750));
        assert_eq!((AssLineHeight::LADDER[0], *AssLineHeight::LADDER.last().unwrap()), (-50, 50));
        assert_eq!((AssLetterSpacing::LADDER[0], *AssLetterSpacing::LADDER.last().unwrap()), (-20, 40));
        assert_eq!(SubtitleCustomPosition::LADDER.len(), 22, "Off, then 0 to 100 at a step of 5");
        assert_eq!(Percent(35).fraction(), 0.35);
        assert_eq!(OsdFocusRestore::LADDER.map(|m| (m.lands_on_play(0), m.lands_on_play(10_000))),
            [(Some(true), Some(true)), (None, Some(true)), (None, None), (Some(false), Some(false))]);
    }

    // ---- browse-look slice

    /// Every default is the look every build before these settings drew, and none is written.
    #[test]
    fn the_browse_look_defaults_are_todays_look() {
        let p = UiPrefs::default();
        assert_eq!((p.card_size.0, p.card_label_scale.0, p.hero_vignette.0), (100, 100, 0));
        assert_eq!((p.card_label_align, p.badge_style), (CardLabelAlign::Start, BadgeStyle::Auto));
        assert_eq!((p.card_rating_source, p.card_rating_icon), (CardRatingSource::Community, CardRatingIcon::Star));
        assert!(!p.card_ratings && !p.quality_badges && !p.season_badges && !p.favorite_badges);
        assert!(!p.hero_zoom_off && !p.hero_blurhash_fill && !p.hero_indicator_animation);
        assert_eq!(p.hero_indicator, HeroIndicator::Dots);
        assert_eq!((p.sidebar_align, p.sidebar_selected, p.sidebar_unselected, p.sidebar_collapsed),
            (SidebarAlign::Center, SidebarSelected::White, SidebarUnselected::Grey, SidebarCollapsed::Transparent));
        assert!(!p.sidebar_icon_shadows && !p.sidebar_animation_off);
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
    }

    /// Litefin's stored names round-trip; a value no picker offers reads as that setting's default.
    #[test]
    fn a_browse_look_value_round_trips_and_an_unknown_one_softens() {
        let s: Session = serde_json::from_str(r#"{"ui_prefs":{"card_size":125,"card_label_align":"center","badge_style":"dark",
            "card_rating_source":"critic","card_rating_icon":"source","hero_vignette":70,"hero_indicator":"progress",
            "sidebar_align":"bottom","sidebar_selected":"accent","sidebar_unselected":"white","sidebar_collapsed":"tinted-semi"}}"#)
            .unwrap();
        let p = &s.ui_prefs;
        assert_eq!((p.card_size.0, p.hero_vignette.0), (125, 70));
        assert_eq!((p.card_label_align, p.badge_style, p.card_rating_icon), (CardLabelAlign::Center, BadgeStyle::Dark, CardRatingIcon::Source));
        assert_eq!((p.hero_indicator, p.sidebar_align, p.sidebar_collapsed), (HeroIndicator::Progress, SidebarAlign::Bottom, SidebarCollapsed::TintedSemi));
        let back: UiPrefs = serde_json::from_str(&serde_json::to_string(p).unwrap()).unwrap();
        assert_eq!(&back, p);
        let s: Session = serde_json::from_str(r#"{"ui_prefs":{"card_size":123,"hero_vignette":75,"hero_indicator":"bars",
            "sidebar_selected":"red","quality_badges":true}}"#).unwrap();
        let p = &s.ui_prefs;
        assert_eq!((p.card_size, p.hero_vignette, p.hero_indicator), (CardSize::default(), HeroVignette::default(), HeroIndicator::Dots));
        assert_eq!(p.sidebar_selected, SidebarSelected::White);
        assert!(p.quality_badges, "a neighbour keeps its value");
    }

    #[test]
    fn the_browse_look_ladders_are_litefins() {
        assert_eq!(CardSize::LADDER.len(), 11);
        assert_eq!((CardSize::LADDER[0], CardSize::LADDER[10]), (100, 150));
        assert_eq!(HeroVignette::LADDER, [0, 10, 20, 30, 40, 50, 60, 70, 80, 90]);
        let names = |v: Vec<String>, want: &[&str]| assert_eq!(v, want.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>());
        names(CardLabelAlign::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect(), &["center", "start", "end"]);
        names(BadgeStyle::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect(), &["auto", "tinted", "dark"]);
        names(HeroIndicator::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect(), &["dots", "lines", "progress"]);
        names(SidebarSelected::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect(), &["white", "accent", "grey", "black"]);
        names(SidebarUnselected::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect(), &["grey", "white", "black", "accent"]);
        names(SidebarCollapsed::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect(),
            &["theme", "black", "semi", "tinted-semi", "transparent"]);
    }

    // ---- theme-accent slice
    #[test]
    fn theme_color_is_stored_as_litefin_stores_it() {
        let mut p = UiPrefs::default();
        assert_eq!((p.theme_rgb(), p.rounded_corners_off), (None, false), "the default accent, corners on");
        p.set_theme_rgb(Some([0xff, 0xeb, 0x3b]));
        p.rounded_corners_off = true;
        let json = serde_json::to_string(&p).unwrap();
        assert!(json.contains(r##""theme_color":"#ffeb3b""##) && json.contains(r#""rounded_corners_off":true"#), "{json}");
        let back: UiPrefs = serde_json::from_str(&json).unwrap();
        assert_eq!((back.theme_rgb(), back.rounded_corners_off), (Some([0xff, 0xeb, 0x3b]), true));
        p.set_theme_rgb(None);
        assert_eq!(p.theme_color, None, "the default stores nothing");
        for bad in [r#"{"theme_color":"ffeb3b"}"#, r##"{"theme_color":"#ffeb3"}"##, r##"{"theme_color":"#gg0000"}"##, r#"{"theme_color":7}"#] {
            let q: UiPrefs = serde_json::from_str(bad).unwrap();
            assert_eq!(q.theme_rgb(), None, "{bad} reads as the default accent");
        }
        assert_eq!(serde_json::from_str::<UiPrefs>(r##"{"theme_color":"#FFBF00"}"##).unwrap().theme_rgb(), Some([0xff, 0xbf, 0x00]),
            "Litefin writes some of its swatches in capitals");
    }
}
