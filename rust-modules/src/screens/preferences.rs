//! Playback defaults and Jellyfin user preferences on the shared Settings table: the two category
//! pages that list them (Playback and Subtitles) and, in [`picker`], the choice list each field
//! pushes, a local UI preference's included (`super::ui_pref_rows`).
//!
//! **One navigation architecture.** A field row is a `Nav` item of the page's [`FormTable`]:
//! activating it pushes `SettingsPage::Picker(field)` through [`form_activate`], the family's one
//! activation path, so the surface's stack executor and its one push spring (`RouteSurface`'s
//! `Push`) carry a picker exactly as they carry Legal or Privacy. This page owns no submenu, no
//! second table and no `RoutePush`.
//!
//! **The picker owns its transaction.** [`PickerPage`] (a child module, so it shares this file's
//! private `Value`/option/readout helpers without a screen naming a sibling) loads or adopts the
//! confirmed snapshot, runs the Direct Play *Forced* acknowledgement, submits the write and pops on
//! a durable receipt. The field-list page keeps no pending write of its own for a pick; it learns
//! the new confirmed value through [`Txn::adopt_shared`] — the snapshot a landed load or save
//! publishes to the UI thread's shared cell — and Local values (quality, direct play) through the
//! session reads every tick already makes. The confirmed snapshot stays with the screens; workers
//! return receipts and never mutate the UI, and a failed save leaves the confirmed value intact.
use std::borrow::Cow;
use std::cell::RefCell;
use std::sync::mpsc::{self, Receiver};
use crate::jf::preferences::{AccountField, AudioPreferences, FieldValue, PreferenceError, PreferenceRequest, PreferenceSnapshot, PreferenceUpdate, SubtitleMode};
use crate::route::{DirectPlayMode, NextEpisodeMode, Quality, SkipInterval, InstantDpadSeeking, EpisodeNavigation, SubtitlePosition, SubtitleSize, VoicePreference};
use crate::ui::form::{Form, FormId, FormSection, FormTable, RowKey, RowKind};
use crate::ui::frame::Budget;
use nj_machine::machine::{Canon, Cx, Delivery, Edge, Effects, EntryId, FocusKey, Fx, GroupId,
    Handled, InputEvent, InputKind, InstanceId, Key, LogicalState, Machine, MachineId};
use crate::ui::screen::{DrawFrame, Enter, FocusSource, FocusTarget, HitSource, RenderStrategy,
    Screen, ScreenEvent};
use crate::ui::table::Row;
use crate::ui::table_screen::{Header, TableScreen};
use crate::ui::route_screen::RouteLayout;
use crate::ui::Rect;
use super::family::{form_activate, form_focus, form_right_target, InnerHost, LibraryList, PickerKind, SettingsCategory, SettingsPage};
use super::ui_pref_rows::{UiPrefRow, UiWrite, UI_PREF_ROWS};
use super::registry::{word, AccountPreferenceReply, AppFx, PreferenceCmd, BAND};

mod picker;
pub(crate) use picker::{PickerPage, SHAPE as PICKER_SHAPE};
mod libraries;
pub(crate) use libraries::{library_row_key, LibraryPage, SHAPE as LIBRARIES_SHAPE};
// theme-accent slice: Theme color's swatch grid, mounted for its picker
mod swatches;
pub(crate) use swatches::SwatchPage;
// theme-modes slice: the Theme mode picker's names
#[cfg(test)]
mod theme_modes_tests;
// subtitle-features slice: Favorite Languages, a page of its own
mod favorite_languages;
pub(crate) use favorite_languages::FavoriteLanguagesPage;
// display-look slice: the Display page's new pickers
#[cfg(test)]
mod display_look_tests;
#[cfg(test)]
pub(crate) use libraries::library_nav_items_for_test;

pub(crate) const SHAPE: &str = "PreferencesV4{kind:u8,selection:u32,busy:bool,status:str,quality:u8,direct_play:u8,values:[str],ui_pending:Option<(str,u8)>,ui:[u8]}";

/// Which category page a [`PreferencesPage`] is: the two that list playback and account fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind { Player, Subtitles }
impl PickerKind {
    fn title(self) -> &'static str { match self {
        Self::Ui(key) => super::ui_pref_rows::row(key).map_or("", |r| (r.title)()),
        Self::Quality => nj_platform::i18n::msg::settings_playback_quality(), Self::DirectPlay => nj_platform::i18n::msg::settings_playback_direct_play(),
        Self::SubtitleSize => nj_platform::i18n::msg::settings_playback_subtitle_size(), Self::SubtitlePosition => nj_platform::i18n::msg::settings_playback_subtitle_position(),
        Self::NextEpisode => nj_platform::i18n::msg::settings_playback_next_episode(),
        Self::InstantDpadSeeking => nj_platform::i18n::msg::settings_playback_instant_dpad_seeking(),
        Self::EpisodeNavigation => nj_platform::i18n::msg::settings_playback_episode_navigation(),
        Self::SkipInterval => nj_platform::i18n::msg::settings_playback_skip_interval(),
        Self::AudioLanguage => nj_platform::i18n::msg::settings_audio_language(), Self::SubtitleMode => nj_platform::i18n::msg::settings_audio_subtitles(),
        Self::SubtitleLanguage => nj_platform::i18n::msg::settings_audio_subtitle_language(), Self::DefaultAudioTrack => nj_platform::i18n::msg::settings_audio_default_track(),
        Self::RememberAudio => nj_platform::i18n::msg::settings_audio_remember_audio(),
        Self::RememberSubtitles => nj_platform::i18n::msg::settings_audio_remember_subtitles(),
        Self::Voice => nj_platform::i18n::msg::settings_audio_voice(),
        Self::HidePlayedInLatest => nj_platform::i18n::msg::settings_account_hide_played(),
        Self::DisplayMissingEpisodes => nj_platform::i18n::msg::settings_account_missing_episodes(),
        Self::LibraryPosition(_) => nj_platform::i18n::msg::settings_account_library_order(),
        // playback-features slice
        Self::AudioFallback(0) => nj_platform::i18n::msg::settings_playback_features_fallback_1(),
        Self::AudioFallback(1) => nj_platform::i18n::msg::settings_playback_features_fallback_2(),
        Self::AudioFallback(_) => nj_platform::i18n::msg::settings_playback_features_fallback_3(),
    }}
    /// What this field's picker says about it under its title. The six account fields share the
    /// account note (it is about where those values are saved); each local one has its own.
    fn copy(self) -> &'static str { match self {
        Self::Ui(key) => super::ui_pref_rows::row(key).map_or("", |r| (r.detail)()),
        Self::Quality => nj_platform::i18n::msg::settings_playback_quality_copy(),
        Self::DirectPlay => nj_platform::i18n::msg::settings_playback_direct_play_copy(),
        Self::SubtitleSize => nj_platform::i18n::msg::settings_playback_subtitle_size_copy(),
        Self::SubtitlePosition => nj_platform::i18n::msg::settings_playback_subtitle_position_copy(),
        Self::NextEpisode => nj_platform::i18n::msg::settings_playback_next_episode_copy(),
        Self::InstantDpadSeeking => nj_platform::i18n::msg::settings_playback_instant_dpad_seeking_copy(),
        Self::EpisodeNavigation => nj_platform::i18n::msg::settings_playback_episode_navigation_copy(),
        Self::SkipInterval => nj_platform::i18n::msg::settings_playback_skip_interval_copy(),
        Self::Voice => nj_platform::i18n::msg::settings_audio_voice_copy(),
        Self::HidePlayedInLatest => nj_platform::i18n::msg::settings_account_hide_played_detail(),
        Self::DisplayMissingEpisodes => nj_platform::i18n::msg::settings_account_missing_episodes_detail(),
        Self::LibraryPosition(_) => nj_platform::i18n::msg::settings_account_library_position_copy(),
        Self::AudioFallback(_) => nj_platform::i18n::msg::settings_playback_features_fallback_copy(),
        Self::AudioLanguage | Self::SubtitleMode | Self::SubtitleLanguage | Self::DefaultAudioTrack
            | Self::RememberAudio | Self::RememberSubtitles => nj_platform::i18n::msg::settings_audio_account_note(),
    }}
    /// The category page that lists this field.
    fn category(self) -> SettingsCategory {
        SettingsPage::Picker(self).category().unwrap_or(SettingsCategory::Display)
    }
    /// What its picker's crumb names: the page it opened from.
    fn crumb(self) -> &'static str {
        match self {
            Self::LibraryPosition(_) => nj_platform::i18n::msg::settings_account_library_order(),
            field => field.category().title(),
        }
    }
    /// Saved in the Jellyfin user's configuration (its picker loads and writes the account), rather
    /// than on this television.
    fn account(self) -> bool {
        matches!(self, Self::AudioLanguage | Self::SubtitleMode | Self::SubtitleLanguage | Self::DefaultAudioTrack
            | Self::RememberAudio | Self::RememberSubtitles
            | Self::HidePlayedInLatest | Self::DisplayMissingEpisodes | Self::LibraryPosition(_))
    }
    /// Its picker reads the account: an account field, and Next episode while signed in (its Off is
    /// the account's `EnableNextEpisodeAutoPlay`).
    fn uses_account(self) -> bool {
        self.account() || (self == Self::NextEpisode && account_live()) || self.lists_cultures()
    }
    /// playback-features slice: a local field whose options are the account's culture list, so
    /// its picker loads the account to list them.
    fn lists_cultures(self) -> bool {
        matches!(self, Self::AudioFallback(_))
    }
}
impl Kind {
    /// The page `category` mounts, when it is one of these two.
    pub(crate) fn of(category: SettingsCategory) -> Option<Kind> {
        match category {
            SettingsCategory::Player => Some(Kind::Player),
            SettingsCategory::Subtitles => Some(Kind::Subtitles),
            _ => None,
        }
    }
    fn category(self) -> SettingsCategory {
        match self { Kind::Player => SettingsCategory::Player, Kind::Subtitles => SettingsCategory::Subtitles }
    }
    fn title(self) -> &'static str { self.category().title() }
    fn word(self) -> &'static str {
        match self { Kind::Player => word::PLAYBACK, Kind::Subtitles => word::SUBTITLES }
    }
}

/// A Jellyfin user is signed in: the account fields can load. Signed out, a page lists its local
/// rows alone and never asks for the account.
fn account_live() -> bool {
    crate::jf::store::current().is_some()
}
#[derive(Clone, Debug, PartialEq, Eq)]
enum Value { Quality(Quality), DirectPlay(DirectPlayMode), SubtitleSize(SubtitleSize), SubtitlePosition(SubtitlePosition), NextEpisode(NextEpisodeMode), SkipInterval(SkipInterval), EpisodeNavigation(EpisodeNavigation), InstantDpadSeeking(InstantDpadSeeking), Language(String), Mode(SubtitleMode), DefaultTrack(bool), Remember(bool), Voice(VoicePreference),
    /// A UI preference's option: its row key and the option's position.
    Ui(&'static str, u8),
    /// A view's place in the Library order, from 0 (account slice).
    Position(u8),
    /// playback-features slice: an audio fallback language's save, its slot and code (its picker
    /// lists [`Value::Language`]s).
    Fallback(u8, String),
    /// subtitle-features slice: Favorite Languages' save, the whole list.
    Favorites(Vec<String>) }

/// The hashed half of a transaction: what the page shows while a load or save is in flight.
struct Io { busy: bool, status: String }

/// What the copy under a title explains: a field-list page, or one field's picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Subject { Page(Kind), Picker(PickerKind) }
impl Subject {
    /// Whether Force Direct Play changes what this page is about: the Playback list itself, and the
    /// two pickers whose outcome it overrides (Quality is pinned to Original, Direct Play is the
    /// setting). The other four Playback pickers are untouched by it.
    fn overridden_by_force(self) -> bool {
        matches!(self, Self::Page(Kind::Player) | Self::Picker(PickerKind::Quality | PickerKind::DirectPlay))
    }
}

/// The copy under the title: the failure / progress status (with the Force note while Forced is
/// on and matters here), else the Force note itself, else the subject's own explanation — a
/// picker explains its own setting, never its page's.
fn copy_text<'a>(subject: Subject, status: &'a str, direct_play: DirectPlayMode) -> Cow<'a, str> {
    let forced = direct_play == DirectPlayMode::Forced && subject.overridden_by_force();
    if !status.is_empty() {
        return if forced {
            Cow::Owned(format!("{}\n\n{}", status, nj_platform::i18n::msg::settings_playback_force_note()))
        } else { Cow::Borrowed(status) };
    }
    if forced { return Cow::Borrowed(nj_platform::i18n::msg::settings_playback_force_note()); }
    Cow::Borrowed(match subject {
        Subject::Page(kind) => kind.category().detail(),
        Subject::Picker(field) => field.copy(),
    })
}

enum Pending {
    Account(Receiver<AccountPreferenceReply>),
    Local(Receiver<bool>),
}

thread_local! {
    /// The last confirmed account snapshot a landed load or save published, with a generation that
    /// moves on every publish. The field list and its pickers are pages of ONE stack on the UI
    /// thread; this is how a picker starts from the snapshot its parent confirmed (no second
    /// load under a sliding page) and how the parent learns what the picker's save confirmed.
    static CONFIRMED: RefCell<(u64, Option<(PreferenceRequest, PreferenceSnapshot)>)> = const { RefCell::new((0, None)) };
}

/// A load/save in flight plus the confirmed account snapshot it edits — one implementation for
/// the field list (initial load, Retry) and the pickers (writes).
struct Txn {
    request: Option<PreferenceRequest>,
    snapshot: Option<PreferenceSnapshot>,
    pending: Option<Pending>,
    retry: Option<PreferenceUpdate>,
    /// The pending receipt answers a WRITE rather than a load.
    saving: bool,
    /// The [`CONFIRMED`] generation this transaction has already taken.
    seen: u64,
    /// Its loads list the user's views too: the Home rows' (the others need no library list).
    libraries: bool,
}
/// What one [`Txn::poll`] found.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Landed { Nothing, Changed, Saved }

impl Txn {
    fn new(adopt_existing: bool, libraries: bool) -> Self {
        let mut txn = Self { request: None, snapshot: None, pending: None, retry: None, saving: false,
            seen: if adopt_existing { 0 } else { CONFIRMED.with(|c| c.borrow().0) }, libraries };
        txn.adopt_shared();
        txn
    }
    fn prefs(&self) -> Option<&AudioPreferences> { self.snapshot.as_ref().map(|s| &s.preferences) }
    fn stale(&self) -> bool { self.request.as_ref().is_some_and(|r| !r.is_current()) }
    /// Publish the confirmed snapshot for the other page of the pair.
    fn publish(&mut self) {
        let (Some(request), Some(snapshot)) = (self.request.clone(), self.snapshot.clone()) else { return; };
        self.seen = CONFIRMED.with(|c| {
            let mut c = c.borrow_mut();
            c.0 = c.0.wrapping_add(1);
            c.1 = Some((request, snapshot));
            c.0
        });
    }
    /// Take a newer published snapshot, unless a load/save of our own is in flight. True when taken.
    fn adopt_shared(&mut self) -> bool {
        if self.pending.is_some() { return false; }
        let taken = CONFIRMED.with(|c| {
            let c = c.borrow();
            (c.0 != self.seen).then(|| (c.0, c.1.clone()))
        });
        let Some((generation, shared)) = taken else { return false; };
        self.seen = generation;
        match shared {
            Some((request, snapshot)) if request.is_current() => {
                self.request = Some(request); self.snapshot = Some(snapshot); self.retry = None; true
            }
            _ => false,
        }
    }
    fn load(&mut self, io: &mut Io, fx: &mut Effects<'_, InnerHost>) {
        self.request = None;
        self.retry = None;
        self.start_account(io, None, fx);
    }
    fn start_account(&mut self, io: &mut Io, update: Option<PreferenceUpdate>, fx: &mut Effects<'_, InnerHost>) {
        if self.pending.is_some() { return; }
        self.retry = update.clone();
        let (reply, rx) = mpsc::channel();
        let command = match (update, self.request.clone(), self.snapshot.clone()) {
            (Some(update), Some(request), Some(base)) => PreferenceCmd::Save { request, base, update, reply },
            _ => PreferenceCmd::Load { libraries: self.libraries, reply },
        };
        self.saving = matches!(&command, PreferenceCmd::Save { .. });
        io.status = if self.saving {
            nj_platform::i18n::msg::settings_audio_saving()
        } else { nj_platform::i18n::msg::settings_audio_loading() }.into();
        self.pending = Some(Pending::Account(rx)); io.busy = true;
        fx.push(Fx::App(AppFx::Preferences(command)));
    }
    fn save_local(&mut self, io: &mut Io, value: Value, fx: &mut Effects<'_, InnerHost>) {
        let (reply, rx) = mpsc::channel();
        let command = match value {
            Value::Quality(quality) => PreferenceCmd::Quality { quality, reply },
            Value::DirectPlay(mode) => PreferenceCmd::DirectPlay { mode, reply },
            Value::SubtitleSize(size) => PreferenceCmd::SubtitleSize { size, reply },
            Value::SubtitlePosition(position) => PreferenceCmd::SubtitlePosition { position, reply },
            Value::NextEpisode(mode) => PreferenceCmd::NextEpisode { mode, reply },
            Value::InstantDpadSeeking(value) => PreferenceCmd::InstantDpadSeeking { value, reply },
            Value::EpisodeNavigation(value) => PreferenceCmd::EpisodeNavigation { value, reply },
            Value::SkipInterval(interval) => PreferenceCmd::SkipInterval { interval, reply },
            Value::Voice(value) => PreferenceCmd::VoicePreference { value, reply },
            Value::Ui(key, value) => PreferenceCmd::Ui { key, value, reply },
            Value::Fallback(slot, language) => PreferenceCmd::AudioFallback { slot, language, reply },
            Value::Favorites(codes) => PreferenceCmd::FavoriteLanguages { codes, reply }, // subtitle-features slice
            _ => return,
        };
        self.pending = Some(Pending::Local(rx)); io.busy = true; self.saving = true;
        io.status = nj_platform::i18n::msg::settings_playback_saving().into();
        fx.push(Fx::App(AppFx::Preferences(command)));
    }
    /// The request no longer names the active profile: drop the snapshot and any in-flight
    /// receipt and load again.
    fn recover_stale(&mut self, io: &mut Io, fx: &mut Effects<'_, InnerHost>) {
        self.snapshot = None; self.pending = None; io.busy = false;
        self.load(io, fx);
    }
    fn poll(&mut self, io: &mut Io, fx: &mut Effects<'_, InnerHost>) -> Landed {
        enum Receipt { Account(AccountPreferenceReply), Local(bool), Failed }
        let receipt = match &self.pending {
            Some(Pending::Account(rx)) => match rx.try_recv() {
                Ok(result) => Some(Receipt::Account(result)),
                Err(mpsc::TryRecvError::Disconnected) => Some(Receipt::Failed), _ => None,
            },
            Some(Pending::Local(ticket)) => match ticket.try_recv() {
                Ok(result) => Some(Receipt::Local(result)),
                Err(mpsc::TryRecvError::Disconnected) => Some(Receipt::Failed), _ => None,
            },
            None => None,
        };
        let Some(receipt) = receipt else { return Landed::Nothing; };
        self.pending = None; io.busy = false;
        let was_write = std::mem::take(&mut self.saving);
        let mut landed = Landed::Changed;
        match receipt {
            Receipt::Account(reply) => {
                if reply.request.as_ref().is_some_and(|request| !request.is_current()) {
                    self.snapshot = None; self.load(io, fx);
                } else if let Some(request) = reply.request {
                    self.request = Some(request);
                    match reply.outcome {
                        Ok(snapshot) => {
                            // Home shows these: it fetches its rows again, so Settings closes onto them.
                            if was_write && self.retry.as_ref().is_some_and(PreferenceUpdate::shows_on_home) {
                                fx.push(Fx::App(AppFx::Store(crate::stores::StoreId::Hubs,
                                    crate::stores::StoreCmd::Hubs(crate::stores::hubs::HubsCmd::RefetchHubs))));
                            }
                            // A view Home now lists must be one a library page can open.
                            if was_write && self.retry.as_ref().is_some_and(PreferenceUpdate::changes_views) {
                                fx.push(Fx::App(AppFx::Store(crate::stores::StoreId::Browse,
                                    crate::stores::StoreCmd::Browse(crate::stores::browse::BrowseCmd::ViewsChanged {
                                        sid: crate::catalog::current_server() }))));
                            }
                            self.snapshot = Some(snapshot); self.retry = None; io.status.clear();
                            self.publish();
                            if was_write { landed = Landed::Saved; }
                        }
                        Err(error) => {
                            if error == PreferenceError::Stale { self.retry = None; }
                            io.status = nj_platform::i18n::msg::settings_audio_error_retry(error.message());
                        }
                    }
                } else {
                    self.request = None; self.snapshot = None; self.retry = None;
                    io.status = nj_platform::i18n::msg::settings_audio_sign_in_again().into();
                }
            }
            Receipt::Local(true) => { io.status.clear(); if was_write { landed = Landed::Saved; } }
            Receipt::Local(false) | Receipt::Failed => io.status = nj_platform::i18n::msg::settings_playback_save_failed().into(),
        }
        landed
    }
}

/// **A category page's account rows** (Home, Details - account slice): the field list's own
/// transaction, so a picker or library page they open starts from the same confirmed snapshot, and
/// the rows it lists. Signed out, or on a category with no account rows, it loads nothing and
/// lists nothing.
pub(crate) struct AccountRows { category: SettingsCategory, txn: Txn, io: Io }

/// One account row of a category page: its focus key (unique among these rows), where it leads,
/// and what it draws.
pub(crate) struct AccountRow {
    pub(crate) key: u32,
    pub(crate) dest: SettingsPage,
    title: &'static str,
    detail: &'static str,
    /// The trailing read-out, for a switch's picker.
    pub(crate) value: Option<String>,
    dim: bool,
}

impl AccountRow {
    /// The row as the page draws it: a door onto its picker or list.
    pub(crate) fn row(&self) -> Row {
        let row = Row::new(self.title).detail(self.detail).chevron(true).dim(self.dim);
        match &self.value {
            Some(value) => row.value(value),
            None => row,
        }
    }
}

impl AccountRows {
    pub(crate) fn new(category: SettingsCategory) -> Self {
        Self { category, txn: Txn::new(false, category == SettingsCategory::Home), io: Io { busy: false, status: String::new() } }
    }
    fn start_initial_load(&mut self, fx: &mut Effects<'_, InnerHost>) -> bool {
        let lists = !account_rows(self.category, Some(&AudioPreferences::default()), false).is_empty();
        let idle = self.txn.request.is_none() && self.txn.snapshot.is_none() && self.txn.pending.is_none();
        if lists && account_live() && idle && self.io.status.is_empty() {
            self.txn.load(&mut self.io, fx);
            true
        } else { false }
    }
    /// A return from a page these rows opened, whose save may have confirmed a newer snapshot.
    /// True when the rows changed.
    pub(crate) fn enter(&mut self, fx: &mut Effects<'_, InnerHost>) -> bool {
        let adopted = self.txn.adopt_shared();
        self.start_initial_load(fx) || adopted
    }
    /// One tick: the first load, a stale request reloaded, a newer snapshot adopted, a receipt
    /// polled. True when the rows changed.
    pub(crate) fn tick(&mut self, fx: &mut Effects<'_, InnerHost>) -> bool {
        let started = self.start_initial_load(fx);
        let stale = self.txn.stale();
        if stale { self.txn.recover_stale(&mut self.io, fx); }
        let adopted = self.txn.adopt_shared();
        let landed = self.txn.poll(&mut self.io, fx) != Landed::Nothing;
        started || stale || adopted || landed
    }
    /// The Retry row: the failed load again.
    pub(crate) fn retry(&mut self, fx: &mut Effects<'_, InnerHost>) {
        if !self.io.busy { self.txn.load(&mut self.io, fx); }
    }
    /// The loading or failure message, empty at rest.
    pub(crate) fn status(&self) -> &str { &self.io.status }
    pub(crate) fn busy(&self) -> bool { self.io.busy }
    /// The Retry row is shown: a load failed and nothing is in flight.
    pub(crate) fn show_retry(&self) -> bool { !self.io.busy && !self.io.status.is_empty() }
    /// The rows the category lists now.
    pub(crate) fn rows(&self) -> Vec<AccountRow> {
        account_rows(self.category, self.txn.prefs(), self.io.busy)
    }
}

/// The account rows `category` lists for `prefs`, none until they have loaded: Home's
/// hide-watched switch and its library lists (a list only while the server named its libraries),
/// Details' missing-episodes switch. Built from plain inputs, so a test drives it directly.
pub(crate) fn account_rows(category: SettingsCategory, prefs: Option<&AudioPreferences>, busy: bool) -> Vec<AccountRow> {
    let Some(p) = prefs else { return Vec::new() };
    let pick = |kind: PickerKind| AccountRow {
        key: u32::from(kind.code()), dest: SettingsPage::Picker(kind), title: kind.title(), detail: kind.copy(),
        value: Some(field_readout(kind, Quality::Original, DirectPlayMode::Auto, prefs)), dim: busy,
    };
    let list = |list: LibraryList| AccountRow {
        key: 100 + list as u32, dest: SettingsPage::Libraries(list), title: list.title(), detail: list.detail(),
        value: None, dim: busy,
    };
    match category {
        SettingsCategory::Home => {
            let mut rows = vec![pick(PickerKind::HidePlayedInLatest)];
            if !p.libraries.is_empty() {
                rows.extend([LibraryList::Order, LibraryList::MyMedia, LibraryList::Latest].map(list));
            }
            if !p.groupable.is_empty() {
                rows.push(list(LibraryList::Grouped));
            }
            rows
        }
        SettingsCategory::Details => vec![pick(PickerKind::DisplayMissingEpisodes)],
        _ => Vec::new(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowId { Field(PickerKind), Retry, UiToggle(&'static str) }
/// The first focus key of a page's UI preference rows: past every field's code. A row's key is
/// this plus its position in the row table, so it is unique on any page.
const UI_KEY_BASE: u32 = 200;
/// playback-features slice: the fallback language rows' keys, past every field's code and Retry.
const FALLBACK_KEY_BASE: u32 = 190;
/// playback-features slice: the Playback page's fallback language rows, under the account rows.
const FALLBACKS: [PickerKind; 3] = [PickerKind::AudioFallback(0), PickerKind::AudioFallback(1), PickerKind::AudioFallback(2)];
impl FormId for RowId {
    /// Hand-assigned: a field's key is its [`PickerKind::code`], unique across both pages, and Retry
    /// takes a number past them. A UI preference row is keyed by its table position (`item_keyed`).
    fn key(&self) -> RowKey {
        RowKey(match self {
            Self::Field(PickerKind::Ui(_)) | Self::UiToggle(_) => UI_KEY_BASE,
            // playback-features slice: one code, three rows
            Self::Field(PickerKind::AudioFallback(slot)) => FALLBACK_KEY_BASE + u32::from(*slot),
            Self::Field(kind) => u32::from(kind.code()),
            Self::Retry => 99,
        })
    }
}
/// The focus key of the row on a Playback or Subtitles page that opens `kind`'s picker.
pub(super) fn field_key(kind: PickerKind) -> u32 {
    match kind {
        PickerKind::Ui(key) => UI_PREF_ROWS.iter().position(|r| r.key == key).map_or(UI_KEY_BASE, |i| UI_KEY_BASE + i as u32),
        kind => RowId::Field(kind).key().0,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action { Open, Retry, UiToggle(&'static str) }

struct State {
    kind: Kind, selected: u32, io: Io,
    quality: Quality, direct_play: DirectPlayMode, values: Vec<String>,
    /// A UI preference Toggle's write in flight (key, value), shown before its receipt lands.
    ui_pending: Option<(&'static str, u8)>,
    /// Each of this category's UI preference rows' shown value, in row order.
    ui: Vec<u8>,
}
impl LogicalState for State {
    fn write(&self, c: &mut Canon) {
        c.u8(self.kind as u8).u32(self.selected).bool(self.io.busy).str(&self.io.status)
            .u8(self.quality as u8).u8(self.direct_play as u8).u32(self.values.len() as u32);
        for v in &self.values { c.str(v); }
        c.option(self.ui_pending.as_ref(), |c, (key, value)| { c.str(key).u8(*value); });
        c.seq(self.ui.len());
        for &v in &self.ui { c.u8(v); }
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("preferences {:?} sel={} busy={}", self.kind, self.selected, self.io.busy));
    }
}

pub(crate) struct PreferencesPage {
    entry: EntryId,
    form: FormTable<RowId, Action, SettingsPage>,
    state: State,
    copy: String,
    txn: Txn,
    /// The caption Size/Position the rows were last built from. Not canonical state: it only
    /// notices a pick made elsewhere (the player's Style pages, or this page's picker, which
    /// publish the live value before their write lands) so the cached read-outs are rebuilt.
    look: (SubtitleSize, SubtitlePosition),
    /// The next-episode mode and skip interval the rows were last built from (not canonical
    /// state, like `look`).
    next_episode: NextEpisodeMode,
    skip_interval: SkipInterval,
    episode_navigation: EpisodeNavigation,
    instant_dpad_seeking: InstantDpadSeeking,
    voice: VoicePreference,
    /// The UI preferences the rows were last built from (not canonical state, like `look`).
    ui: crate::catalog::session::UiPrefs,
    /// The table the page's UI preference rows come from ([`UI_PREF_ROWS`]; a test's own).
    ui_rows: &'static [UiPrefRow],
    ui_write: UiWrite,
}
impl PreferencesPage {
    pub(crate) fn new(entry: EntryId, kind: Kind) -> Self {
        Self::with_ui_rows(entry, kind, UI_PREF_ROWS)
    }
    pub(super) fn with_ui_rows(entry: EntryId, kind: Kind, ui_rows: &'static [UiPrefRow]) -> Self {
        let mut s = Self { entry, form: FormTable::new(BAND),
            state: State { kind, selected: 0, io: Io { busy: false, status: String::new() },
                quality: crate::route::quality(), direct_play: crate::route::direct_play_mode(), values: Vec::new(),
                ui_pending: None, ui: Vec::new() },
            copy: String::new(), txn: Txn::new(false, false),
            look: (crate::route::subtitle_size(), crate::route::subtitle_position()),
            next_episode: crate::route::next_episode_mode(), skip_interval: crate::route::skip_interval(), instant_dpad_seeking: crate::route::instant_dpad_seeking(), episode_navigation: crate::route::episode_navigation(),
            voice: crate::route::voice_preference(), ui: Default::default(), ui_rows, ui_write: UiWrite::default() };
        s.rebuild(None);
        s
    }
    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(Header::new(RouteLayout::panel(), Some(nj_platform::i18n::msg::settings_title()),
            self.state.kind.title(), &self.copy), &self.form.table, GroupId(0), self.entry).keyed(&self.form)
    }
    fn focus(&self, fx: &mut Effects<'_, InnerHost>) {
        let key = self.form.key_at(self.form.table.sel.max(0) as usize).map_or(0, |k| k.0);
        fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)),
            Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::Elem(FocusKey { entry: self.entry, elem: key }) }))));
    }
    fn start_initial_load(&mut self, fx: &mut Effects<'_, InnerHost>) -> bool {
        if account_live() && self.txn.request.is_none()
            && self.txn.snapshot.is_none() && self.txn.pending.is_none() && self.state.io.status.is_empty() {
            self.txn.load(&mut self.state.io, fx);
            true
        } else { false }
    }
    /// Rebuild the field list from the confirmed values, keeping the row the cursor is on by identity.
    fn rebuild(&mut self, keep: Option<RowId>) {
        self.state.quality = crate::route::quality();
        self.state.direct_play = crate::route::direct_play_mode();
        self.look = (crate::route::subtitle_size(), crate::route::subtitle_position());
        self.next_episode = crate::route::next_episode_mode();
        self.instant_dpad_seeking = crate::route::instant_dpad_seeking();
        self.episode_navigation = crate::route::episode_navigation();
        self.voice = crate::route::voice_preference();
        self.skip_interval = crate::route::skip_interval();
        self.ui = crate::catalog::session::peek().ui_prefs.clone();
        self.state.ui_pending = self.ui_write.pending();
        self.copy = copy_text(Subject::Page(self.state.kind), &self.state.io.status, self.state.direct_play).into_owned();
        let shown: Vec<_> = self.ui_rows.iter().map(|r| (r.get)(&self.ui_write.shown(&self.ui, r))).collect();
        self.state.ui = super::ui_pref_rows::rows_in(self.ui_rows, self.state.kind.category()).map(|(i, _)| shown[i]).collect();
        let inputs = FieldListInputs {
            kind: self.state.kind, quality: self.state.quality, direct_play: self.state.direct_play,
            prefs: self.txn.prefs(), busy: self.state.io.busy, show_retry: !self.state.io.status.is_empty(),
            ui_rows: self.ui_rows, ui_values: &shown,
        };
        self.state.values = fields_of(&inputs).iter()
            .map(|&f| field_readout(f, inputs.quality, inputs.direct_play, inputs.prefs)).collect();
        super::family::style_page_table(&mut self.form.table); self.form.table.list_focused = true;
        self.form.set(field_form(&inputs), keep.as_ref());
        self.state.selected = self.form.key_at(self.form.table.sel.max(0) as usize).map_or(0, |k| k.0);
    }
    fn rebuild_keeping(&mut self) {
        let keep = self.form.selected_id().copied();
        self.rebuild(keep);
    }
    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        // Account I/O holds only the rows it is about: the local rows never wait for the server.
        let waits = self.form.index_of_key(RowKey(key)).and_then(|i| self.form.id_at(i))
            .is_none_or(|id| matches!(id, RowId::Retry) || matches!(id, RowId::Field(f) if f.account()));
        if self.state.io.busy && waits { return; }
        match form_activate(&self.form, key, fx) {
            Some(Action::Retry) => {
                if let Some(update) = self.txn.retry.clone() { self.txn.start_account(&mut self.state.io, Some(update), fx); }
                else { self.txn.load(&mut self.state.io, fx); }
                self.rebuild_keeping();
                fx.invalidate(nj_machine::present::Provenance::Input);
            }
            Some(Action::UiToggle(key)) => {
                let Some(row) = self.ui_rows.iter().find(|r| r.key == key) else { return };
                let command = self.ui_write.toggle(row, &self.ui);
                fx.push(Fx::App(AppFx::Preferences(command)));
                self.rebuild_keeping();
                fx.invalidate(nj_machine::present::Provenance::Input);
            }
            Some(Action::Open) | None => {}
        }
    }
}

/// The fields saved on this television, which each page always lists, first.
fn local_fields(kind: Kind) -> &'static [PickerKind] {
    match kind {
        Kind::Player => &[PickerKind::Quality, PickerKind::DirectPlay, PickerKind::NextEpisode, PickerKind::SkipInterval,
            PickerKind::InstantDpadSeeking, PickerKind::EpisodeNavigation, PickerKind::Voice],
        Kind::Subtitles => &[PickerKind::SubtitleSize, PickerKind::SubtitlePosition],
    }
}
/// The Jellyfin user's fields, listed once a snapshot has loaded: UNDER the local rows, so the
/// cursor a fresh page seats on its first row stays put when they land.
fn account_fields(kind: Kind) -> &'static [PickerKind] {
    match kind {
        Kind::Player => &[PickerKind::AudioLanguage, PickerKind::DefaultAudioTrack, PickerKind::RememberAudio],
        Kind::Subtitles => &[PickerKind::SubtitleMode, PickerKind::SubtitleLanguage, PickerKind::RememberSubtitles],
    }
}
/// Which fields `kind`'s list shows, in order.
fn fields_of(inputs: &FieldListInputs<'_>) -> Vec<PickerKind> {
    let mut fields = local_fields(inputs.kind).to_vec();
    if inputs.prefs.is_some() {
        fields.extend_from_slice(account_fields(inputs.kind));
    }
    fields
}
/// `PickerKind`'s current [`Value`] from the two locally-saved settings plus the account preferences, if
/// loaded. Free rather than a page method so [`field_section`] needs no page and no globals.
fn resolve_value(field: PickerKind, quality: Quality, direct_play: DirectPlayMode, prefs: Option<&AudioPreferences>) -> Value {
    match field {
        PickerKind::Quality => Value::Quality(quality),
        PickerKind::DirectPlay => Value::DirectPlay(direct_play),
        PickerKind::SubtitleSize => Value::SubtitleSize(crate::route::subtitle_size()),
        PickerKind::SubtitlePosition => Value::SubtitlePosition(crate::route::subtitle_position()),
        PickerKind::NextEpisode => Value::NextEpisode(next_episode_value(crate::route::next_episode_mode(), prefs)),
        PickerKind::InstantDpadSeeking => Value::InstantDpadSeeking(crate::route::instant_dpad_seeking()),
        PickerKind::EpisodeNavigation => Value::EpisodeNavigation(crate::route::episode_navigation()),
        PickerKind::SkipInterval => Value::SkipInterval(crate::route::skip_interval()),
        PickerKind::AudioLanguage => Value::Language(prefs.and_then(|p| p.audio_language.clone()).unwrap_or_default()),
        PickerKind::SubtitleLanguage => Value::Language(prefs.and_then(|p| p.subtitle_language.clone()).unwrap_or_default()),
        PickerKind::SubtitleMode => Value::Mode(prefs.map_or(SubtitleMode::Default, |p| p.subtitle_mode)),
        // The server's own default for a user who never set it.
        PickerKind::DefaultAudioTrack => Value::DefaultTrack(prefs.is_none_or(|p| p.play_default_audio_track)),
        PickerKind::RememberAudio => Value::Remember(prefs.is_none_or(|p| p.remember_audio_selections)),
        PickerKind::RememberSubtitles => Value::Remember(prefs.is_none_or(|p| p.remember_subtitle_selections)),
        PickerKind::Voice => Value::Voice(crate::route::voice_preference()),
        PickerKind::Ui(key) => Value::Ui(key, super::ui_pref_rows::row(key)
            .map_or(0, |r| (r.get)(&crate::catalog::session::peek().ui_prefs))),
        // The server's own defaults (hide watched on, missing episodes off) for an unread account;
        // an On/Off switch, like the two Remember fields.
        PickerKind::HidePlayedInLatest => Value::Remember(prefs.is_none_or(|p| p.hide_played_in_latest)),
        PickerKind::DisplayMissingEpisodes => Value::Remember(prefs.is_some_and(|p| p.display_missing_episodes)),
        PickerKind::LibraryPosition(i) => Value::Position(i),
        PickerKind::AudioFallback(slot) => Value::Language(crate::catalog::session::peek().ui_prefs.audio_fallbacks
            .get(usize::from(slot)).map(|l| l.trim().to_string()).unwrap_or_default()),
    }
}
/// The Next episode value Settings shows: the local style, or Off while the signed-in account has
/// next-episode autoplay off (`EnableNextEpisodeAutoPlay`). Signed out (`prefs` unread), the local
/// style alone.
fn next_episode_value(local: NextEpisodeMode, prefs: Option<&AudioPreferences>) -> NextEpisodeMode {
    if prefs.is_some_and(|p| !p.enable_next_episode_auto_play) { NextEpisodeMode::Off } else { local }
}
/// A view's new place in the Library order: the whole order as Home lists it, with the view at
/// `from` moved to `to` (both positions in that order; `to` past the end is the end).
fn moved_order(prefs: &AudioPreferences, from: usize, to: usize) -> Vec<String> {
    let mut order: Vec<String> = prefs.ordered_libraries().into_iter().map(|l| l.id).collect();
    if from < order.len() {
        let id = order.remove(from);
        order.insert(to.min(order.len()), id);
    }
    order
}
/// `PickerKind`'s picker options.
fn field_options(field: PickerKind, quality: Quality, direct_play: DirectPlayMode, prefs: Option<&AudioPreferences>) -> Vec<(String, Value)> {
    match field {
        PickerKind::Quality => crate::route::available_quality_ladder().iter()
            .map(|q| (q.label().into(), Value::Quality(*q))).collect(),
        PickerKind::DirectPlay => [DirectPlayMode::Auto, DirectPlayMode::Forced, DirectPlayMode::Disabled]
            .into_iter().map(|m| (mode_label(m).into(), Value::DirectPlay(m))).collect(),
        PickerKind::SubtitleSize => SubtitleSize::LADDER.into_iter()
            .map(|s| (subtitle_size_label(s).into(), Value::SubtitleSize(s))).collect(),
        PickerKind::SubtitlePosition => SubtitlePosition::LADDER.into_iter()
            .map(|p| (subtitle_position_label(p).into(), Value::SubtitlePosition(p))).collect(),
        PickerKind::NextEpisode => NextEpisodeMode::LADDER.into_iter()
            .map(|m| (next_episode_label(m).into(), Value::NextEpisode(m))).collect(),
        PickerKind::InstantDpadSeeking => InstantDpadSeeking::LADDER.into_iter()
            .map(|v| ((if v == InstantDpadSeeking::On { nj_platform::i18n::msg::settings_playback_instant_dpad_seeking_on() }
                else { nj_platform::i18n::msg::settings_playback_instant_dpad_seeking_off() }).into(), Value::InstantDpadSeeking(v))).collect(),
        PickerKind::EpisodeNavigation => EpisodeNavigation::LADDER.into_iter()
            .map(|v| ((if v == EpisodeNavigation::On { nj_platform::i18n::msg::settings_playback_instant_dpad_seeking_on() }
                else { nj_platform::i18n::msg::settings_playback_instant_dpad_seeking_off() }).into(), Value::EpisodeNavigation(v))).collect(),
        PickerKind::SkipInterval => SkipInterval::LADDER.into_iter()
            .map(|i| (skip_interval_label(i), Value::SkipInterval(i))).collect(),
        PickerKind::SubtitleMode => SubtitleMode::ALL.into_iter()
            .map(|mode| (subtitle_mode_label(mode).into(), Value::Mode(mode))).collect(),
        PickerKind::DefaultAudioTrack => [true, false].into_iter()
            .map(|on| (default_track_label(on).into(), Value::DefaultTrack(on))).collect(),
        PickerKind::RememberAudio | PickerKind::RememberSubtitles
            | PickerKind::HidePlayedInLatest | PickerKind::DisplayMissingEpisodes => [true, false].into_iter()
            .map(|on| ((if on { nj_platform::i18n::msg::settings_playback_instant_dpad_seeking_on() }
                else { nj_platform::i18n::msg::settings_playback_instant_dpad_seeking_off() }).into(), Value::Remember(on))).collect(),
        // One place per view, each read out with the view that holds it now (the server's name).
        PickerKind::LibraryPosition(_) => prefs.map(AudioPreferences::ordered_libraries).unwrap_or_default().iter()
            .enumerate().map(|(i, l)| (nj_platform::i18n::msg::settings_account_library_place(i as i64 + 1, &l.name), Value::Position(i as u8)))
            .collect(),
        PickerKind::Voice => VoicePreference::LADDER.into_iter()
            .map(|v| (voice_label(v).into(), Value::Voice(v))).collect(),
        PickerKind::Ui(key) => super::ui_pref_rows::row(key).and_then(|r| r.choice()).unwrap_or_default().iter()
            .enumerate().map(|(i, label)| (label().into(), Value::Ui(key, i as u8))).collect(),
        // The server's languages (`jf::preferences`), keyed by the code it stores.
        PickerKind::AudioLanguage | PickerKind::SubtitleLanguage | PickerKind::AudioFallback(_) => {
            let mut result = vec![(nj_platform::i18n::msg::settings_audio_no_preference().into(), Value::Language(String::new()))];
            result.extend(prefs.into_iter().flat_map(|p| p.cultures.iter())
                .map(|c| (c.name.clone(), Value::Language(c.code.clone()))));
            let current = resolve_value(field, quality, direct_play, prefs);
            if !result.iter().any(|(_, v)| *v == current) {
                if let Value::Language(code) = current { result.push((code.clone(), Value::Language(code))); }
            }
            result
        }
    }
}
/// The trailing read-out `PickerKind`'s row shows for its current value. Direct Play, Default audio
/// track and three of the Subtitles modes show a short form of the picker's label
/// ([`direct_play_readout`], [`default_track_readout`], [`subtitle_mode_readout`]); every other
/// field shows the picker's own label.
fn field_readout(field: PickerKind, quality: Quality, direct_play: DirectPlayMode, prefs: Option<&AudioPreferences>) -> String {
    match field {
        PickerKind::DirectPlay => direct_play_readout(direct_play).into(),
        PickerKind::DefaultAudioTrack => default_track_readout(prefs.is_none_or(|p| p.play_default_audio_track)).into(),
        PickerKind::SubtitleMode => subtitle_mode_readout(prefs.map_or(SubtitleMode::Default, |p| p.subtitle_mode)).into(),
        PickerKind::SubtitleSize => subtitle_size_label(crate::route::subtitle_size()).into(),
        PickerKind::SubtitlePosition => subtitle_position_label(crate::route::subtitle_position()).into(),
        _ => {
            let current = resolve_value(field, quality, direct_play, prefs);
            field_options(field, quality, direct_play, prefs).into_iter().find(|(_, v)| *v == current)
                .map_or_else(|| nj_platform::i18n::msg::settings_audio_not_set().into(), |(s, _)| s)
        }
    }
}

/// The inputs [`field_form`] builds a `Kind`'s field list from, so the builder reads no global.
struct FieldListInputs<'a> {
    kind: Kind,
    quality: Quality,
    direct_play: DirectPlayMode,
    /// The signed-in account's audio/subtitle preferences, once a snapshot has loaded.
    prefs: Option<&'a AudioPreferences>,
    /// An account load or save is in flight: the account rows dim (the local rows stay live).
    busy: bool,
    /// Show the Retry row: the account kind has a non-empty status message and nothing is in flight.
    show_retry: bool,
    /// The UI preference rows' table, and each row's shown value (by position in it).
    ui_rows: &'static [UiPrefRow],
    ui_values: &'a [u8],
}
/// The page's field list as a [`Form`]: each field a `Nav` item onto its picker page, the
/// category's UI preference rows after the local fields (or beside one, [`listed_after`]), then -
/// under the header that says they are the Jellyfin account's - the account fields and the Retry
/// button, built from [`FieldListInputs`] alone.
fn field_form(inputs: &FieldListInputs<'_>) -> Form<RowId, Action, SettingsPage> {
    let mut section = FormSection::new("");
    let fields = fields_of(inputs);
    let (local, account) = fields.split_at(local_fields(inputs.kind).len());
    let beside = |row: &UiPrefRow| listed_after(row.key).filter(|f| local.contains(f));
    for &field in local {
        section = field_rows(section, inputs, &[field]);
        for (i, row) in super::ui_pref_rows::rows_in(inputs.ui_rows, inputs.kind.category()).filter(|(_, r)| beside(r) == Some(field)) {
            section = ui_pref_item(section, inputs, i, row);
        }
    }
    for (i, row) in super::ui_pref_rows::rows_in(inputs.ui_rows, inputs.kind.category()).filter(|(_, r)| beside(r).is_none()) {
        section = ui_pref_item(section, inputs, i, row);
    }
    let retry = !inputs.busy && inputs.show_retry;
    let saved = field_rows(account_section(!account.is_empty() || retry), inputs, account)
        .item_if(retry, RowId::Retry, RowKind::Button, Action::Retry, retry_row());
    // playback-features slice: the fallback languages pick over the account's culture list, so
    // they are listed once it has loaded; they are saved on this TV, under a header of their own.
    let listed = inputs.kind == Kind::Player && inputs.prefs.is_some();
    let fallbacks = field_rows(FormSection::new(nj_platform::i18n::msg::settings_playback_features_fallbacks()).visible(listed),
        inputs, if listed { &FALLBACKS } else { &[] });
    Form::new().section(section).section(saved).section(fallbacks)
}
/// The section the account rows sit in, headed by where they are saved; dropped (header and all)
/// while it has nothing to list.
fn account_section<Id, A>(shown: bool) -> FormSection<Id, A, SettingsPage> {
    FormSection::new(nj_platform::i18n::msg::settings_account_section()).visible(shown)
}
/// The Retry button of a failed account load or save.
pub(super) fn retry_row() -> Row {
    Row::new(nj_platform::i18n::msg::settings_audio_retry()).detail(nj_platform::i18n::msg::settings_audio_retry_detail())
}
/// The local field a UI preference row is listed right after, rather than after the whole local
/// block: Litefin lists Skip back length beside Skip forward length, Custom size and Absolute
/// position under the size and position they stand in for, and Subtitle OSD Dodging and Font
/// Weight under the position too.
fn listed_after(key: &str) -> Option<PickerKind> {
    match key {
        "skip_back" => Some(PickerKind::SkipInterval),
        "subtitle_custom_size" => Some(PickerKind::SubtitleSize),
        "subtitle_custom_position" => Some(PickerKind::SubtitlePosition),
        // osd-look slice
        "subtitle_osd_dodging" | "subtitle_weight" => Some(PickerKind::SubtitlePosition),
        "subtitle_overlapping" => Some(PickerKind::SubtitlePosition), // subtitle-features slice
        _ => None,
    }
}
/// The UI preference row at `i` in [`FieldListInputs::ui_rows`].
fn ui_pref_item(section: FormSection<RowId, Action, SettingsPage>, inputs: &FieldListInputs<'_>, i: usize, row: &UiPrefRow)
    -> FormSection<RowId, Action, SettingsPage> {
    let mut prefs = crate::catalog::session::UiPrefs::default();
    (row.set)(&mut prefs, inputs.ui_values.get(i).copied().unwrap_or(0));
    let (id, action) = match row.choice() {
        Some(_) => (RowId::Field(PickerKind::Ui(row.key)), Action::Open),
        None => (RowId::UiToggle(row.key), Action::UiToggle(row.key)),
    };
    section.item_keyed(id, RowKey(UI_KEY_BASE + i as u32), row.activation(), action, row.table_row(&prefs))
}
fn field_rows(mut section: FormSection<RowId, Action, SettingsPage>, inputs: &FieldListInputs<'_>, fields: &[PickerKind])
    -> FormSection<RowId, Action, SettingsPage> {
    for &field in fields {
        let value = field_readout(field, inputs.quality, inputs.direct_play, inputs.prefs);
        let mut row = Row::new(field.title()).value(&value).chevron(true).dim(inputs.busy && field.account());
        // A language's name is the server's text, not the app's.
        if matches!(resolve_value(field, inputs.quality, inputs.direct_play, inputs.prefs), Value::Language(code) if !code.is_empty()) {
            row = row.server_value();
        }
        if field == PickerKind::Quality && inputs.direct_play == DirectPlayMode::Forced {
            row = row.detail(nj_platform::i18n::msg::settings_playback_overridden());
        }
        section = section.item(RowId::Field(field), RowKind::Nav(SettingsPage::Picker(field)), Action::Open, row);
    }
    section
}
fn mode_label(mode: DirectPlayMode) -> &'static str {
    match mode { DirectPlayMode::Auto => nj_platform::i18n::msg::settings_playback_auto(), DirectPlayMode::Forced => nj_platform::i18n::msg::settings_playback_forced(), DirectPlayMode::Disabled => nj_platform::i18n::msg::settings_playback_disabled() }
}
use crate::appkit::track_menu::{subtitle_position_label, subtitle_size_label};
fn next_episode_label(mode: NextEpisodeMode) -> &'static str {
    match mode {
        NextEpisodeMode::Countdown => nj_platform::i18n::msg::settings_playback_next_episode_countdown(),
        NextEpisodeMode::AfterCredits => nj_platform::i18n::msg::settings_playback_next_episode_after_credits(),
        NextEpisodeMode::Off => nj_platform::i18n::msg::settings_playback_next_episode_off(),
    }
}
/// A Dubbing and voice-over option, as the picker lists it.
fn voice_label(value: VoicePreference) -> &'static str {
    match value {
        VoicePreference::Any => nj_platform::i18n::msg::settings_audio_no_preference(),
        VoicePreference::DubbingFirst => nj_platform::i18n::msg::settings_audio_voice_dubbing_first(),
        VoicePreference::DubbingNoLektor => nj_platform::i18n::msg::settings_audio_voice_dubbing_no_lektor(),
        VoicePreference::NoAiLektor => nj_platform::i18n::msg::settings_audio_voice_no_ai_lektor(),
    }
}
fn skip_interval_label(interval: SkipInterval) -> String {
    nj_platform::i18n::msg::settings_playback_skip_interval_seconds(interval.seconds())
}
/// The Direct Play row's trailing read-out. `mode_label`'s Forced string is long enough to squeeze
/// the row's label, so Forced alone takes the short form; the picker lists the full strings.
fn direct_play_readout(mode: DirectPlayMode) -> &'static str {
    match mode {
        DirectPlayMode::Forced => nj_platform::i18n::msg::settings_playback_forced_short(),
        _ => mode_label(mode),
    }
}
/// A Subtitles option, as the picker lists it (Jellyfin's `SubtitleMode`).
fn subtitle_mode_label(mode: SubtitleMode) -> &'static str {
    match mode {
        SubtitleMode::Default => nj_platform::i18n::msg::settings_audio_mode_default(),
        SubtitleMode::Smart => nj_platform::i18n::msg::settings_audio_foreign(),
        SubtitleMode::Always => nj_platform::i18n::msg::settings_audio_always(),
        SubtitleMode::OnlyForced => nj_platform::i18n::msg::settings_audio_only_forced(),
        SubtitleMode::None => nj_platform::i18n::msg::settings_audio_manual(),
    }
}
/// The Subtitles row's trailing read-out: a short form where the picker's sentence is long.
fn subtitle_mode_readout(mode: SubtitleMode) -> &'static str {
    match mode {
        SubtitleMode::Default => nj_platform::i18n::msg::settings_audio_mode_default_short(),
        SubtitleMode::Smart => nj_platform::i18n::msg::settings_audio_foreign_short(),
        SubtitleMode::OnlyForced => nj_platform::i18n::msg::settings_audio_only_forced_short(),
        mode => subtitle_mode_label(mode),
    }
}
/// A Default audio track option (Jellyfin's `PlayDefaultAudioTrack`).
fn default_track_label(on: bool) -> &'static str {
    if on { nj_platform::i18n::msg::settings_audio_default_track_on() } else { nj_platform::i18n::msg::settings_audio_default_track_off() }
}
/// The Default audio track row's trailing read-out.
fn default_track_readout(on: bool) -> &'static str {
    if on { nj_platform::i18n::msg::settings_audio_default_track_on_short() } else { nj_platform::i18n::msg::settings_audio_default_track_off_short() }
}
impl Machine<InnerHost> for PreferencesPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match ev {
            ScreenEvent::Enter(_) => {
                // A return from a picker: its save may have confirmed a new snapshot.
                let adopted = self.txn.adopt_shared();
                if self.start_initial_load(fx) || adopted {
                    self.rebuild_keeping(); fx.invalidate(nj_machine::present::Provenance::Input);
                }
                Handled::No
            }
            ScreenEvent::Tick(t) => {
                let started = self.start_initial_load(fx);
                let stale = self.txn.stale();
                if stale { self.txn.recover_stale(&mut self.state.io, fx); }
                let adopted = self.txn.adopt_shared();
                let had_rows = self.form.table.n_rows() > 0;
                let landed = self.txn.poll(&mut self.state.io, fx) != Landed::Nothing;
                let ui_landed = self.ui_write.poll();
                if landed || stale || started || adopted || ui_landed || self.state.quality != crate::route::quality()
                    || self.state.direct_play != crate::route::direct_play_mode()
                    || self.look != (crate::route::subtitle_size(), crate::route::subtitle_position())
                    || self.next_episode != crate::route::next_episode_mode()
                    || self.instant_dpad_seeking != crate::route::instant_dpad_seeking()
                    || self.episode_navigation != crate::route::episode_navigation()
                    || self.voice != crate::route::voice_preference()
                    || self.skip_interval != crate::route::skip_interval()
                    || self.ui != crate::catalog::session::peek().ui_prefs {
                    self.rebuild_keeping();
                    // An empty loading table had no engine seat. Give its first landing (or
                    // Retry row) one so OK works immediately, without moving an existing
                    // cursor when an ordinary save completes or another page owns focus.
                    if !had_rows && self.form.table.n_rows() > 0 && cx.focus.current.is_none() {
                        self.focus(fx);
                    }
                    fx.invalidate(nj_machine::present::Provenance::Landing(MachineId::Session));
                }
                self.form.table.update(t.dt(), RouteLayout::panel().sectioned_table().h);
                Handled::Yes
            }
            ScreenEvent::FocusMoved { to, .. } => {
                form_focus(&mut self.form, to.elem);
                self.state.selected = self.form.key_at(self.form.table.sel.max(0) as usize).map_or(0, |k| k.0);
                Handled::Yes
            }
            ScreenEvent::Activate(key) => { self.activate(*key, fx); Handled::Yes }
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Right, at_edge: true, .. }, .. }) => {
                if let Some(key) = cx.focus.current.and_then(|k| form_right_target(&self.form, k.elem)) {
                    self.activate(key, fx);
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

crate::focusable_via_view!(PreferencesPage, InnerHost, view);

impl Screen<InnerHost> for PreferencesPage {
    fn name(&self) -> &'static str { self.state.kind.word() }
    fn state(&self) -> &dyn LogicalState {
        &self.state
    }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(nj_platform::i18n::msg::settings_title()))
    }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        crate::ui::screen::Part::<InnerHost>::draw(&mut self.view(), f, Rect::FULL);
    }
    fn render(&self) -> RenderStrategy {
        RenderStrategy::Page
    }
    fn focus_source(&self) -> FocusSource {
        FocusSource::Engine
    }
    fn hit_source(&self) -> HitSource {
        HitSource::Engine
    }
}

/// The `(focus key, destination)` of every `Nav` row a page lists for `prefs` — the structural
/// navigation test's expectation, built by the page's own form builder.
#[cfg(test)]
pub(super) fn nav_items_for_test(kind: Kind, prefs: Option<&AudioPreferences>) -> Vec<(u32, SettingsPage)> {
    let mut form: FormTable<RowId, Action, SettingsPage> = FormTable::new(BAND);
    form.set(field_form(&FieldListInputs { kind, quality: Quality::Original, direct_play: DirectPlayMode::Auto,
        prefs, busy: false, show_retry: false, ui_rows: UI_PREF_ROWS, ui_values: &[] }), None);
    (0..form.table.n_rows() as usize).filter_map(|i| match form.binding_at(i)?.kind.clone() {
        RowKind::Nav(dest) => Some((form.key_at(i)?.0, dest)),
        _ => None,
    }).collect()
}

#[cfg(test)]
#[path = "preferences_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "preferences_text_fit_tests.rs"]
mod text_fit_tests;
