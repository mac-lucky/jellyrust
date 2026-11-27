//! **The signed-in Jellyfin user's account preferences**: the `UserConfiguration` fields Settings
//! reads and edits, one table ([`FIELDS`]) for all of them.
//!
//! The six playback fields (issue #41) are `AudioLanguagePreference`, `PlayDefaultAudioTrack`,
//! `SubtitleLanguagePreference`, `SubtitleMode`, and `RememberAudioSelections` /
//! `RememberSubtitleSelections` (the server keeps each film's last pick from the progress reports
//! and serves it back as that film's default track). Playback already ranks tracks against them
//! (`Jf::language_prefs` and the item's default streams, read per play), so a save takes effect
//! from the next playback without anything cached here.
//!
//! The Home and episode fields, as the server applies them (jellyfin/jellyfin `UserViewManager`,
//! `UserLibraryController`, `TvShowsController`, `Series`): `OrderedViews` orders and
//! `MyMediaExcludes` filters `/UserViews` (unless `includeHidden`); `GroupedFolders` folds the
//! movie and TV libraries it names into one combined view in that same list; `HidePlayedInLatest`
//! filters `/Items/Latest` when the request names no `IsPlayed`; `LatestItemsExcludes` filters only
//! an unscoped `/Items/Latest`, so Home (one request per library) skips those libraries itself;
//! `DisplayMissingEpisodes` adds the missing (virtual) episodes to `/Shows/{id}/Episodes` and
//! `/Seasons`. `EnableNextEpisodeAutoPlay` is a client setting the server only stores: Up Next
//! follows it through [`autoplay_off`]. `DisplayCollectionsView` is stored and read nowhere on the
//! server, so no row edits it; it is in the table because every account field is.
//!
//! They live on the server, per user, so every Jellyfin client of that user shares them.
//!
//! Languages are the server's own list (`GET /Localization/Cultures`), keyed by
//! `ThreeLetterISOLanguageName` (`eng`, `fre`), which is what the server stores and what it reports
//! on a stream; this is the list and the key jellyfin-web's settings page uses. The libraries, read
//! only by a load for the Home rows, are `/UserViews?includeHidden=true` (Home's own list with the
//! hidden views back in, so a hidden one can be shown again) and, for grouping,
//! `/UserViews/GroupingOptions` (a grouped library is gone from `/UserViews`, folded into the
//! combined view).
//!
//! **A save is read-modify-write.** `POST /Users/Configuration` REPLACES the whole configuration,
//! so a save reads the current one, writes only the fields the save changes and sends every other
//! key back exactly as the server gave it. If a field the save changes no longer matches what the
//! page showed (another client changed it), the save is refused as [`PreferenceError::Stale`] and
//! the page reloads, rather than overwriting a change the person never saw; the six playback
//! fields are guarded as one, so a change to any of them refuses a save of any of them.
//!
//! Blocking; runs on a worker (`app::preferences`). Every request is bound to the sign-in that was
//! active when it was captured, and the server's `/Users/Me` must name that same user before
//! anything is read or written.
use crate::http::Method;
use serde::Deserialize;
use serde_json::Value;
use std::sync::{Arc, Mutex};

/// One settings read or write at a time, so a save never interleaves with a reload.
static PREFERENCE_IO: Mutex<()> = Mutex::new(());

/// `UserConfiguration.SubtitleMode` (`SubtitlePlaybackMode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SubtitleMode {
    /// Follow the file's default and forced flags.
    #[default]
    Default,
    /// Subtitles in the preferred language when the audio is in another language.
    Smart,
    /// Subtitles in the preferred language whatever the audio.
    Always,
    /// Only tracks flagged forced.
    OnlyForced,
    /// No subtitles unless chosen during playback.
    None,
}

impl SubtitleMode {
    /// Picker order.
    pub(crate) const ALL: [Self; 5] = [Self::Default, Self::Smart, Self::Always, Self::OnlyForced, Self::None];

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Default => "Default",
            Self::Smart => "Smart",
            Self::Always => "Always",
            Self::OnlyForced => "OnlyForced",
            Self::None => "None",
        }
    }

    /// The server's value; anything unknown reads as the server's own default.
    pub(crate) fn parse(s: &str) -> Self {
        Self::ALL.into_iter().find(|m| m.as_str().eq_ignore_ascii_case(s)).unwrap_or_default()
    }
}

/// A language the server offers: its stored code and the name it gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Culture {
    pub code: String,
    pub name: String,
}

/// One of the user's views (a library, a combined view, Collections, Live TV), as the account
/// pages list it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Library {
    /// The view's id, normalized (`ids::normalize`), as the lists in [`FIELDS`] hold it.
    pub id: String,
    /// The server's name for it.
    pub name: String,
    /// Its `CollectionType` (`movies`, `tvshows`, `boxsets`, `livetv`, ...), when it has one.
    pub kind: Option<String>,
}

impl Library {
    /// Whether this view can have a Latest row at all (jellyfin-web leaves the same four out).
    pub(crate) fn has_latest(&self) -> bool {
        !matches!(self.kind.as_deref(), Some("playlists" | "livetv" | "boxsets" | "channels"))
    }
}

/// The edited fields of the user's configuration ([`FIELDS`] names each one's key), and the lists
/// their pickers choose from. A language is `None` when unset; a list holds normalized ids in the
/// server's order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct AudioPreferences {
    pub audio_language: Option<String>,
    pub play_default_audio_track: bool,
    pub subtitle_language: Option<String>,
    pub subtitle_mode: SubtitleMode,
    /// `RememberAudioSelections`: the server keeps each film's last audio track (from the progress
    /// reports) and serves it back as the film's `DefaultAudioStreamIndex`.
    pub remember_audio_selections: bool,
    /// `RememberSubtitleSelections`: the same for subtitles, Off included.
    pub remember_subtitle_selections: bool,
    /// `HidePlayedInLatest`: Latest leaves out what the user has watched.
    pub hide_played_in_latest: bool,
    /// `OrderedViews`: the order of the user's views; a view it does not name follows.
    pub ordered_views: Vec<String>,
    /// `MyMediaExcludes`: the views `/UserViews` leaves out.
    pub my_media_excludes: Vec<String>,
    /// `LatestItemsExcludes`: the libraries with no Latest row.
    pub latest_items_excludes: Vec<String>,
    /// `EnableNextEpisodeAutoPlay`: a client setting; off, the next episode never starts on its own.
    pub enable_next_episode_auto_play: bool,
    /// `DisplayMissingEpisodes`: a season lists the episodes the library lacks.
    pub display_missing_episodes: bool,
    /// `DisplayCollectionsView`: stored, and read by no server code.
    pub display_collections_view: bool,
    /// `GroupedFolders`: the movie and TV libraries `/UserViews` folds into one combined view.
    pub grouped_folders: Vec<String>,
    /// The server's languages, in its order. Shared by every snapshot of one load.
    pub cultures: Arc<Vec<Culture>>,
    /// Every view of the user, hidden ones included (`/UserViews?includeHidden=true`), in the
    /// server's order; empty when the server did not answer.
    pub libraries: Arc<Vec<Library>>,
    /// The libraries the server can group (`/UserViews/GroupingOptions`), by name; empty when the
    /// server did not answer.
    pub groupable: Arc<Vec<Library>>,
}

/// A field of [`FIELDS`], by name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AccountField {
    AudioLanguage,
    PlayDefaultAudioTrack,
    SubtitleLanguage,
    SubtitleMode,
    RememberAudioSelections,
    RememberSubtitleSelections,
    HidePlayedInLatest,
    OrderedViews,
    MyMediaExcludes,
    LatestItemsExcludes,
    EnableNextEpisodeAutoPlay,
    DisplayMissingEpisodes,
    DisplayCollectionsView,
    GroupedFolders,
}

impl AccountField {
    /// One of the six playback fields (issue #41), which a save guards together: any of them
    /// changed elsewhere refuses a save of any of them, as before the Home fields joined the table.
    fn playback(self) -> bool {
        matches!(self, Self::AudioLanguage | Self::PlayDefaultAudioTrack | Self::SubtitleLanguage | Self::SubtitleMode
            | Self::RememberAudioSelections | Self::RememberSubtitleSelections)
    }

    /// Whether a change shows on Home, which then fetches its rows again.
    pub(crate) fn shows_on_home(self) -> bool {
        matches!(self, Self::HidePlayedInLatest | Self::OrderedViews | Self::MyMediaExcludes
            | Self::LatestItemsExcludes | Self::GroupedFolders)
    }
}

/// One field's value, in the shape of its wire form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FieldValue {
    /// A language code; `None` (or `Some("")` in an update) is no preference.
    Language(Option<String>),
    Bool(bool),
    Mode(SubtitleMode),
    /// View ids, in order.
    List(Vec<String>),
}

/// How a field reads from a `UserConfiguration` object.
#[derive(Clone, Copy)]
enum Wire {
    Language,
    /// `absent` is the server's own default (its `UserConfiguration` constructor), for a server
    /// that leaves the key out.
    Bool { absent: bool },
    Mode,
    List,
}

/// One edited field: its key in the configuration, its wire shape, and its member of
/// [`AudioPreferences`].
struct Field {
    field: AccountField,
    key: &'static str,
    wire: Wire,
    get: fn(&AudioPreferences) -> FieldValue,
    set: fn(&mut AudioPreferences, FieldValue),
}

macro_rules! field {
    ($field:ident, $key:literal, $wire:expr, $member:ident, $variant:ident) => {
        Field { field: AccountField::$field, key: $key, wire: $wire,
            get: |p| FieldValue::$variant(p.$member.clone()),
            set: |p, v| if let FieldValue::$variant(v) = v { p.$member = v } }
    };
}

/// **Every `UserConfiguration` field Settings edits**: what a load reads, what the stale check
/// compares and what a save may write. A key it does not name rides through a save untouched.
static FIELDS: [Field; 14] = [
    field!(AudioLanguage, "AudioLanguagePreference", Wire::Language, audio_language, Language),
    field!(PlayDefaultAudioTrack, "PlayDefaultAudioTrack", Wire::Bool { absent: true }, play_default_audio_track, Bool),
    field!(SubtitleLanguage, "SubtitleLanguagePreference", Wire::Language, subtitle_language, Language),
    field!(SubtitleMode, "SubtitleMode", Wire::Mode, subtitle_mode, Mode),
    field!(RememberAudioSelections, "RememberAudioSelections", Wire::Bool { absent: true }, remember_audio_selections, Bool),
    field!(RememberSubtitleSelections, "RememberSubtitleSelections", Wire::Bool { absent: true }, remember_subtitle_selections, Bool),
    field!(HidePlayedInLatest, "HidePlayedInLatest", Wire::Bool { absent: true }, hide_played_in_latest, Bool),
    field!(OrderedViews, "OrderedViews", Wire::List, ordered_views, List),
    field!(MyMediaExcludes, "MyMediaExcludes", Wire::List, my_media_excludes, List),
    field!(LatestItemsExcludes, "LatestItemsExcludes", Wire::List, latest_items_excludes, List),
    field!(EnableNextEpisodeAutoPlay, "EnableNextEpisodeAutoPlay", Wire::Bool { absent: true }, enable_next_episode_auto_play, Bool),
    field!(DisplayMissingEpisodes, "DisplayMissingEpisodes", Wire::Bool { absent: false }, display_missing_episodes, Bool),
    field!(DisplayCollectionsView, "DisplayCollectionsView", Wire::Bool { absent: false }, display_collections_view, Bool),
    field!(GroupedFolders, "GroupedFolders", Wire::List, grouped_folders, List),
];

fn spec(field: AccountField) -> &'static Field {
    FIELDS.iter().find(|f| f.field == field).expect("every field is in the table")
}

impl Wire {
    fn read(self, v: Option<&Value>) -> FieldValue {
        match self {
            Wire::Language => FieldValue::Language(v.and_then(Value::as_str).map(str::trim)
                .filter(|s| !s.is_empty()).map(str::to_string)),
            Wire::Bool { absent } => FieldValue::Bool(v.and_then(Value::as_bool).unwrap_or(absent)),
            Wire::Mode => FieldValue::Mode(SubtitleMode::parse(v.and_then(Value::as_str).unwrap_or(""))),
            Wire::List => FieldValue::List(v.and_then(Value::as_array).map(|ids| ids.iter()
                .filter_map(Value::as_str).map(super::ids::normalize).filter(|id| !id.is_empty()).collect())
                .unwrap_or_default()),
        }
    }

    /// `value` checked against this field's shape: a language must look like a code the server
    /// offered, a list holds view ids (each once, at its first place).
    fn admit(self, value: FieldValue) -> Result<FieldValue, PreferenceError> {
        Ok(match (self, value) {
            (Wire::Language, FieldValue::Language(v)) => {
                let v = v.map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
                // The server's codes are short ASCII letters; anything else is not one it offered.
                if v.as_ref().is_some_and(|v| v.len() > 8 || !v.bytes().all(|b| b.is_ascii_alphabetic() || b == b'-')) {
                    return Err(PreferenceError::InvalidPreference);
                }
                FieldValue::Language(v)
            }
            (Wire::Bool { .. }, v @ FieldValue::Bool(_)) | (Wire::Mode, v @ FieldValue::Mode(_)) => v,
            (Wire::List, FieldValue::List(ids)) => {
                let mut out: Vec<String> = Vec::with_capacity(ids.len());
                for id in ids {
                    // A GUID, with or without its dashes.
                    if id.is_empty() || id.len() > 36 || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
                        return Err(PreferenceError::InvalidPreference);
                    }
                    let id = super::ids::normalize(&id);
                    if !out.contains(&id) {
                        out.push(id);
                    }
                }
                FieldValue::List(out)
            }
            _ => return Err(PreferenceError::InvalidPreference),
        })
    }
}

impl FieldValue {
    fn wire(&self) -> Value {
        match self {
            FieldValue::Language(v) => v.clone().map_or(Value::Null, Value::String),
            FieldValue::Bool(v) => Value::Bool(*v),
            FieldValue::Mode(m) => Value::String(m.as_str().into()),
            FieldValue::List(ids) => Value::Array(ids.iter().cloned().map(Value::String).collect()),
        }
    }
}

impl AudioPreferences {
    /// The edited fields of `config` (a `UserConfiguration` object); the lists are carried.
    fn read(config: &Value, cultures: Arc<Vec<Culture>>, libraries: Arc<Vec<Library>>, groupable: Arc<Vec<Library>>) -> Self {
        let mut p = Self { cultures, libraries, groupable, ..Default::default() };
        for f in &FIELDS {
            (f.set)(&mut p, f.wire.read(config.get(f.key)));
        }
        p
    }

    /// `field`'s value.
    pub(crate) fn value(&self, field: AccountField) -> FieldValue {
        (spec(field).get)(self)
    }

    /// Whether the edited fields equal `other`'s (the lists to choose from are not preferences).
    fn same_fields(&self, other: &Self) -> bool {
        FIELDS.iter().all(|f| (f.get)(self) == (f.get)(other))
    }

    /// Whether the fields `update` guards equal `other`'s: the ones it changes, and all six
    /// playback fields when it changes one of them.
    fn same_guarded(&self, other: &Self, update: &PreferenceUpdate) -> bool {
        let playback = update.0.iter().any(|(f, _)| f.playback());
        FIELDS.iter().filter(|f| update.value(f.field).is_some() || (playback && f.field.playback()))
            .all(|f| (f.get)(self) == (f.get)(other))
    }

    /// Write the fields that differ from `now` into `config`, leaving every other key as it is.
    fn write_changes(&self, now: &Self, config: &mut serde_json::Map<String, Value>) {
        for f in &FIELDS {
            let value = (f.get)(self);
            if value != (f.get)(now) {
                config.insert(f.key.into(), value.wire());
            }
        }
    }

    /// The views in the order Home lists them: [`Self::ordered_views`] first, then the rest in the
    /// server's order, as `UserViewManager` sorts them.
    pub(crate) fn ordered_libraries(&self) -> Vec<Library> {
        let at = |l: &Library| self.ordered_views.iter().position(|id| *id == l.id).unwrap_or(usize::MAX);
        let mut out: Vec<Library> = self.libraries.as_ref().clone();
        out.sort_by_key(at); // stable: the server's order breaks ties
        out
    }
}

/// The sign-in a load or save belongs to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PreferenceRequest {
    server: String,
    user_id: String,
}

/// What a load or save confirmed, for the sign-in it was made under.
#[derive(Clone, Debug)]
pub(crate) struct PreferenceSnapshot {
    pub preferences: AudioPreferences,
    owner: PreferenceRequest,
}

/// The fields to change, each once (a later value for the same field replaces an earlier one).
/// `FieldValue::Language(Some(""))` clears a language.
#[derive(Clone, Debug, Default)]
pub(crate) struct PreferenceUpdate(Vec<(AccountField, FieldValue)>);

impl PreferenceUpdate {
    /// An update of `field` alone.
    pub(crate) fn of(field: AccountField, value: FieldValue) -> Self {
        Self::default().and(field, value)
    }

    /// This update with `field` set to `value` too.
    pub(crate) fn and(mut self, field: AccountField, value: FieldValue) -> Self {
        self.0.retain(|(f, _)| *f != field);
        self.0.push((field, value));
        self
    }

    /// The value this update gives `field`, if it changes it.
    pub(crate) fn value(&self, field: AccountField) -> Option<&FieldValue> {
        self.0.iter().find(|(f, _)| *f == field).map(|(_, v)| v)
    }

    /// Whether any field it changes shows on Home.
    pub(crate) fn shows_on_home(&self) -> bool {
        self.0.iter().any(|(f, _)| f.shows_on_home())
    }

    /// Whether it changes which views `/UserViews` lists: one shown again, hidden or grouped.
    pub(crate) fn changes_views(&self) -> bool {
        self.value(AccountField::MyMediaExcludes).is_some() || self.value(AccountField::GroupedFolders).is_some()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PreferenceError {
    /// The sign-in changed, or the server's values changed since the page read them.
    Stale,
    Refused,
    TimedOut,
    Unavailable,
    InvalidResponse,
    InvalidPreference,
}

impl PreferenceError {
    pub(crate) fn message(self) -> &'static str {
        match self {
            Self::Stale => nj_platform::i18n::msg::browse_preferences_stale(),
            Self::Refused => nj_platform::i18n::msg::browse_preferences_refused(),
            Self::TimedOut => nj_platform::i18n::msg::browse_preferences_timed_out(),
            Self::Unavailable => nj_platform::i18n::msg::browse_preferences_unavailable(),
            Self::InvalidResponse => nj_platform::i18n::msg::browse_preferences_invalid_response(),
            Self::InvalidPreference => nj_platform::i18n::msg::browse_preferences_invalid_preference(),
        }
    }
}

/// A status and body from the server, or `None` when nothing answered.
pub(super) type Answer = Option<(i32, Vec<u8>)>;

impl PreferenceRequest {
    /// The active Jellyfin sign-in, or `None` when nobody is signed in.
    pub(crate) fn capture() -> Option<Self> {
        let live = super::store::current()?;
        if live.user_id.is_empty() || live.server.is_empty() { return None; }
        Some(Self { server: live.server, user_id: super::ids::normalize(&live.user_id) })
    }

    /// Still the active sign-in.
    pub(crate) fn is_current(&self) -> bool {
        Self::capture().as_ref() == Some(self)
    }

    /// A synthetic receipt for composed UI tests; nothing is read or fetched.
    #[cfg(test)]
    pub(crate) fn fixture_for_test(server: &str, user_id: &str, preferences: AudioPreferences)
        -> (Self, PreferenceSnapshot)
    {
        let request = Self { server: server.into(), user_id: super::ids::normalize(user_id) };
        (request.clone(), PreferenceSnapshot { preferences, owner: request })
    }

    /// The account's configuration; `libraries` also lists the user's views (only the Home rows
    /// need them).
    pub(crate) fn load(&self, libraries: bool) -> Result<PreferenceSnapshot, PreferenceError> {
        let _io = PREFERENCE_IO.lock().unwrap_or_else(|e| e.into_inner());
        self.with_server(|send| self.load_with(libraries, send))
    }

    pub(crate) fn save(&self, base: &PreferenceSnapshot, update: PreferenceUpdate)
        -> Result<PreferenceSnapshot, PreferenceError>
    {
        let _io = PREFERENCE_IO.lock().unwrap_or_else(|e| e.into_inner());
        self.with_server(|send| self.save_with(base, update, send))
    }

    /// The user the request is bound to, normalized.
    pub(super) fn user_id(&self) -> &str {
        &self.user_id
    }

    /// The server the request is bound to, as the sign-in keeps its address.
    pub(super) fn server(&self) -> &str {
        &self.server
    }

    /// Run `f` against the live server client, if it is still this request's sign-in.
    pub(super) fn with_server<T>(&self, f: impl FnOnce(&mut dyn FnMut(Method, &str, Option<&[u8]>) -> Answer)
        -> Result<T, PreferenceError>) -> Result<T, PreferenceError>
    {
        if !self.is_current() { return Err(PreferenceError::Stale); }
        let client = crate::catalog::client_opt().ok_or(PreferenceError::Unavailable)?;
        let jf = client.jf().ok_or(PreferenceError::Unavailable)?;
        if jf.origin().base() != self.server { return Err(PreferenceError::Stale); }
        let mut send = |method: Method, path: &str, body: Option<&[u8]>| {
            jf.reply(path, method, body).map(|r| (r.status, r.body))
        };
        f(&mut send)
    }

    fn load_with(&self, libraries: bool, send: &mut dyn FnMut(Method, &str, Option<&[u8]>) -> Answer)
        -> Result<PreferenceSnapshot, PreferenceError>
    {
        let config = self.configuration(send)?;
        let cultures = Arc::new(cultures(send)?);
        // Only the Home rows need these: a server that will not list them costs those rows alone.
        let (libraries, groupable) = if libraries {
            (Arc::new(self.libraries(send).unwrap_or_default()), Arc::new(self.groupable(send)))
        } else { Default::default() };
        Ok(self.snapshot(AudioPreferences::read(&Value::Object(config), cultures, libraries, groupable)))
    }

    fn save_with(&self, base: &PreferenceSnapshot, update: PreferenceUpdate,
        send: &mut dyn FnMut(Method, &str, Option<&[u8]>) -> Answer)
        -> Result<PreferenceSnapshot, PreferenceError>
    {
        if base.owner != *self { return Err(PreferenceError::Stale); }
        let regroups = update.value(AccountField::GroupedFolders).is_some();
        // Checked before any request: a value of the wrong shape is refused without one.
        let update = update.admitted()?;
        let mut config = self.configuration(send)?;
        let b = &base.preferences;
        let now = AudioPreferences::read(&Value::Object(config.clone()), b.cultures.clone(), b.libraries.clone(), b.groupable.clone());
        if !now.same_guarded(b, &update) { return Err(PreferenceError::Stale); }
        // Applied to what the server holds now, so a field another client changed meanwhile (and
        // this save does not guard) keeps that client's value.
        let mut next = update.apply(&now);
        if next.same_fields(&now) { return Ok(self.snapshot(next)); }
        next.write_changes(&now, &mut config);
        let body = serde_json::to_vec(&Value::Object(config)).map_err(|_| PreferenceError::InvalidPreference)?;
        let path = format!("/Users/Configuration?userId={}", self.user_id);
        accepted(send(Method::Post, &path, Some(&body)))?;
        if regroups {
            // A grouped library leaves `/UserViews` for the combined view: list the views again,
            // keeping the list the page has when the server does not answer.
            if let Some(views) = self.libraries(send) { next.libraries = Arc::new(views); }
        }
        Ok(self.snapshot(next))
    }

    /// `/Users/Me`'s `Configuration`, after proving the server's answer is this request's user.
    fn configuration(&self, send: &mut dyn FnMut(Method, &str, Option<&[u8]>) -> Answer)
        -> Result<serde_json::Map<String, Value>, PreferenceError>
    {
        let body = accepted(send(Method::Get, "/Users/Me", None))?;
        let me: Value = serde_json::from_slice(&body).map_err(|_| PreferenceError::InvalidResponse)?;
        let id = me.get("Id").and_then(Value::as_str).map(super::ids::normalize);
        if id.as_deref() != Some(self.user_id.as_str()) { return Err(PreferenceError::Stale); }
        match me.get("Configuration") {
            Some(Value::Object(config)) => Ok(config.clone()),
            _ => Err(PreferenceError::InvalidResponse),
        }
    }

    /// Every view of the user, hidden ones included, or `None` when the server will not say.
    fn libraries(&self, send: &mut dyn FnMut(Method, &str, Option<&[u8]>) -> Answer) -> Option<Vec<Library>> {
        #[derive(Deserialize)]
        struct Views {
            #[serde(default, rename = "Items")]
            items: Vec<LibraryDto>,
        }
        let path = format!("/UserViews?userId={}&includeHidden=true", self.user_id);
        accepted(send(Method::Get, &path, None)).ok()
            .and_then(|body| serde_json::from_slice::<Views>(&body).ok())
            .map(|v| libraries_of(v.items))
    }

    /// The libraries the server can group, or none when it will not say.
    fn groupable(&self, send: &mut dyn FnMut(Method, &str, Option<&[u8]>) -> Answer) -> Vec<Library> {
        let path = format!("/UserViews/GroupingOptions?userId={}", self.user_id);
        accepted(send(Method::Get, &path, None)).ok()
            .and_then(|body| serde_json::from_slice::<Vec<LibraryDto>>(&body).ok())
            .map(libraries_of).unwrap_or_default()
    }

    /// What a load or save confirmed; its autoplay switch is the one Up Next follows from now on.
    fn snapshot(&self, preferences: AudioPreferences) -> PreferenceSnapshot {
        note_autoplay(self, preferences.enable_next_episode_auto_play);
        PreferenceSnapshot { preferences, owner: self.clone() }
    }
}

/// A view as `/UserViews` and `/UserViews/GroupingOptions` name it.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(super) struct LibraryDto {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    collection_type: Option<String>,
}

/// The named, identified views, each once, in the server's order.
pub(super) fn libraries_of(list: Vec<LibraryDto>) -> Vec<Library> {
    let mut out: Vec<Library> = Vec::with_capacity(list.len());
    for v in list {
        let id = super::ids::normalize(&v.id);
        let name = v.name.trim();
        if id.is_empty() || name.is_empty() || out.iter().any(|o| o.id == id) { continue; }
        out.push(Library { id, name: name.to_string(), kind: v.collection_type.filter(|k| !k.is_empty()) });
    }
    out
}

/// The server's languages, named and de-duplicated by code, in the server's order.
fn cultures(send: &mut dyn FnMut(Method, &str, Option<&[u8]>) -> Answer)
    -> Result<Vec<Culture>, PreferenceError>
{
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct CultureDto {
        #[serde(default)]
        display_name: String,
        #[serde(default, rename = "ThreeLetterISOLanguageName")]
        three_letter: Option<String>,
    }
    let body = accepted(send(Method::Get, "/Localization/Cultures", None))?;
    let list: Vec<CultureDto> = serde_json::from_slice(&body).map_err(|_| PreferenceError::InvalidResponse)?;
    let mut out: Vec<Culture> = Vec::with_capacity(list.len());
    for c in list {
        let Some(code) = c.three_letter.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) else { continue };
        let name = c.display_name.trim();
        if name.is_empty() || out.iter().any(|o| o.code == code) { continue; }
        out.push(Culture { code, name: name.to_string() });
    }
    Ok(out)
}

pub(super) fn accepted(answer: Answer) -> Result<Vec<u8>, PreferenceError> {
    match answer {
        None => Err(PreferenceError::Unavailable),
        Some((200..=299, body)) => Ok(body),
        Some((401 | 403, _)) => Err(PreferenceError::Refused),
        Some(_) => Err(PreferenceError::Unavailable),
    }
}

impl PreferenceUpdate {
    /// Each value checked against its field's shape, and put in the form the server stores.
    fn admitted(self) -> Result<Self, PreferenceError> {
        self.0.into_iter().map(|(field, value)| Ok((field, spec(field).wire.admit(value)?))).collect::<Result<_, _>>().map(Self)
    }

    /// `previous` with this update's (admitted) values.
    fn apply(&self, previous: &AudioPreferences) -> AudioPreferences {
        let mut next = previous.clone();
        for (field, value) in &self.0 {
            (spec(*field).set)(&mut next, value.clone());
        }
        next
    }
}

/// The last `EnableNextEpisodeAutoPlay` a read of a user's configuration saw.
struct Autoplay {
    /// Whose configuration it was.
    owner: PreferenceRequest,
    on: bool,
    /// Whether `owner` was the active sign-in at the roster generation (`store::generation`)
    /// named, so a read per frame asks the roster again only after it changed.
    current_at: Option<(u32, bool)>,
}

static AUTOPLAY: Mutex<Option<Autoplay>> = Mutex::new(None);

fn note_autoplay(owner: &PreferenceRequest, on: bool) {
    *AUTOPLAY.lock().unwrap_or_else(|e| e.into_inner()) = Some(Autoplay { owner: owner.clone(), on, current_at: None });
}

/// Record `EnableNextEpisodeAutoPlay` from a `/Users/Me` read made elsewhere (`Jf::language_prefs`,
/// once per play), when `user_id` at `server` is the active sign-in.
pub(crate) fn note_server_autoplay(server: &str, user_id: &str, on: bool) {
    let owner = PreferenceRequest { server: server.to_string(), user_id: super::ids::normalize(user_id) };
    if owner.is_current() {
        note_autoplay(&owner, on);
    }
}

/// **The signed-in user turned next-episode autoplay off on their account**: Up Next then never
/// starts the next episode, whatever the local Next episode style says. False signed out, and
/// before the configuration was read for this sign-in. Read every frame of playback
/// (`appkit::player_hud::slot`): an uncontended lock and an atomic load, until the roster changes.
pub(crate) fn autoplay_off() -> bool {
    let mut seen = AUTOPLAY.lock().unwrap_or_else(|e| e.into_inner());
    let Some(noted) = seen.as_mut().filter(|n| !n.on) else { return false };
    let generation = super::store::generation();
    match noted.current_at {
        Some((at, current)) if at == generation => current,
        _ => {
            let current = noted.owner.is_current();
            noted.current_at = Some((generation, current));
            current
        }
    }
}

#[cfg(test)]
pub(crate) fn forget_autoplay_for_test() {
    *AUTOPLAY.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// A live Jellyfin sign-in for a test, restoring the previous one on drop. The caller holds
/// `testlock::serial()`.
#[cfg(test)]
pub(crate) struct LiveSignInForTest(Option<super::store::Stored>);

#[cfg(test)]
impl LiveSignInForTest {
    pub(crate) fn new(server: &str, user_id: &str) -> Self {
        let previous = super::store::current();
        let origin = crate::catalog::Origin::parse(server).expect("a test server URL");
        let mut stored = super::store::Stored::new(&origin, &Default::default());
        stored.token = "synthetic-token".into();
        stored.user_id = user_id.into();
        super::store::set_live(Some(stored));
        Self(previous)
    }

    /// Nobody signed in, until dropped.
    pub(crate) fn nobody() -> Self {
        let previous = super::store::current();
        super::store::set_live(None);
        Self(previous)
    }
}

#[cfg(test)]
impl Drop for LiveSignInForTest {
    fn drop(&mut self) {
        super::store::set_live(self.0.take());
    }
}

#[cfg(test)]
#[path = "preferences_tests.rs"]
mod tests;
