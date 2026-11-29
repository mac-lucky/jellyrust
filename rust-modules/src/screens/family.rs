//! **The Settings family's shared plumbing** (restructure spec §6.2 `SettingsSurface`, phase 5b):
//! the surface's INNER host and its argument vocabulary ([`SettingsPage`]), the conversions a
//! surface makes when it steps a page of its own stack under the outer dispatcher's context, and
//! the two things every page in the family does the same way — seating a `TableView` on the
//! engine's focus and naming its element keys.
//!
//! Not a screen: `screens/mod.rs`'s rule that a screen never names a sibling is what this module
//! exists to satisfy — Legal pushes a document, the root pushes all of
//! them, and each names the destination through this vocabulary rather than through the module
//! that implements it.

use crate::ui::form::{Activation, FormTable, RowKey};
use nj_machine::machine::{
    Canon, Chrome, Cx, Effects, Fx, GroupId, Host, LogicalState, NavOp, ScreenId,
};
use crate::ui::screen::ScreenArg;
use crate::ui::widgets::ControlPalette;

use super::registry::{AppFx, AppMsg, DirectoryLike};

/// A first-run background may mount before the persisted hero seed arrives. Keep the same
/// generation cursor as other session-derived views, while a live hub seed remains authoritative.
pub(crate) struct SessionGround {
    ground: crate::ui::route_screen::RouteGround,
    watch: crate::catalog::session::VisibleSessionWatch,
    from_session: bool,
    seed: Option<[[f32; 3]; 4]>,
}
impl SessionGround {
    pub(crate) fn new() -> Self {
        Self { ground: crate::ui::route_screen::RouteGround::new(), watch: Default::default(),
            from_session: false, seed: None }
    }
    pub(crate) fn refresh(&mut self) -> bool {
        if !self.from_session || !self.watch.changed() { return false; }
        let Some(session) = crate::catalog::session::peek_settled() else { return false; };
        if self.seed == stored_hero(&session) { return false; }
        self.seed = stored_hero(&session);
        self.ground = crate::ui::route_screen::RouteGround::for_home(self.seed);
        true
    }
}
impl std::ops::Deref for SessionGround {
    type Target = crate::ui::route_screen::RouteGround;
    fn deref(&self) -> &Self::Target { &self.ground }
}
impl std::ops::DerefMut for SessionGround {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.ground }
}

/// performance-fixed slice: the persisted hero's colours come from a BlurHash, so Disable BlurHash
/// takes none of them.
fn stored_hero(session: &crate::catalog::session::Session) -> Option<[[f32; 3]; 4]> {
    session.last_hero_blur.filter(|_| !session.ui_prefs.blurhash_off)
}

/// Prefer the already-published Home hero; otherwise observe the persisted seed as it lands.
pub(crate) fn pre_home_ground(hubs: crate::catalog_fetch::HubsView<'_>) -> SessionGround {
    let live = hubs.hero(0).filter(|hero| hero.item.has_blur).map(|hero| hero.item.blur);
    if let Some(blur) = live {
        let _ = nj_base::storage_worker::submit_retained(move || crate::catalog::session::record_last_hero(blur));
    }
    let seed = live.or_else(|| stored_hero(&crate::catalog::session::peek()));
    SessionGround { ground: crate::ui::route_screen::RouteGround::for_home(seed),
        watch: Default::default(), from_session: live.is_none(), seed }
}

/// **The Settings root's categories, in Litefin's order** (`docs/litefin-look.md` 9). The number
/// is the category's hashed code (`SettingsPage::Category`'s logical state): append only, never
/// renumber. The root lists a category only while its page has a row to show.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SettingsCategory {
    Display = 0,
    Layout = 1,
    Home = 2,
    Details = 3,
    Sidebar = 4,
    Osd = 5,
    Player = 6,
    Subtitles = 7,
    Performance = 8,
    Controls = 9,
    Plugins = 10,
    Account = 11,
    Libraries = 12,
    About = 13,
    /// controls-debug slice: Litefin's Debug tab, after About.
    Debug = 14,
}

impl SettingsCategory {
    /// Every category, in the order the root lists them.
    pub(crate) const ALL: [Self; 15] = [
        Self::Display, Self::Layout, Self::Home, Self::Details, Self::Sidebar, Self::Osd,
        Self::Player, Self::Subtitles, Self::Performance, Self::Controls, Self::Plugins,
        Self::Account, Self::Libraries, Self::About, Self::Debug,
    ];

    /// The word a boot target names it by (`nativejelly-settings=cat-<word>`) and its probe says.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Display => "display",
            Self::Layout => "layout",
            Self::Home => "home",
            Self::Details => "details",
            Self::Sidebar => "sidebar",
            Self::Osd => "osd",
            Self::Player => "player",
            Self::Subtitles => "subtitles",
            Self::Performance => "performance",
            Self::Controls => "controls",
            Self::Plugins => "plugins",
            Self::Account => "account",
            Self::Libraries => "libraries",
            Self::About => "about",
            Self::Debug => "debug",
        }
    }

    pub(crate) fn title(self) -> &'static str {
        use nj_platform::i18n::msg;
        match self {
            Self::Display => msg::settings_category_display(),
            Self::Layout => msg::settings_category_layout(),
            Self::Home => msg::settings_category_home(),
            Self::Details => msg::settings_category_details(),
            Self::Sidebar => msg::settings_category_sidebar(),
            Self::Osd => msg::settings_category_osd(),
            Self::Player => msg::settings_category_player(),
            Self::Subtitles => msg::settings_category_subtitles(),
            Self::Performance => msg::settings_category_performance(),
            Self::Controls => msg::settings_category_controls(),
            Self::Plugins => msg::settings_category_plugins(),
            Self::Account => msg::settings_category_account(),
            Self::Libraries => msg::settings_category_libraries(),
            Self::About => msg::settings_category_about(),
            Self::Debug => msg::settings_controls_debug_category(),
        }
    }

    /// What the category holds: the content panel's subtitle under its title.
    pub(crate) fn detail(self) -> &'static str {
        use nj_platform::i18n::msg;
        match self {
            Self::Display => msg::settings_category_display_detail(),
            Self::Layout => msg::settings_category_layout_detail(),
            Self::Home => msg::settings_category_home_detail(),
            Self::Details => msg::settings_category_details_detail(),
            Self::Sidebar => msg::settings_category_sidebar_detail(),
            Self::Osd => msg::settings_category_osd_detail(),
            Self::Player => msg::settings_category_player_detail(),
            Self::Subtitles => msg::settings_category_subtitles_detail(),
            Self::Performance => msg::settings_category_performance_detail(),
            Self::Controls => msg::settings_category_controls_detail(),
            Self::Plugins => msg::settings_category_plugins_detail(),
            Self::Account => msg::settings_category_account_detail(),
            Self::Libraries => msg::settings_category_libraries_detail(),
            Self::About => msg::settings_category_about_detail(),
            Self::Debug => msg::settings_controls_debug_category_detail(),
        }
    }

    /// The page the root's row for the category opens: its own page for the administrator's
    /// Libraries, the shared category page for every other.
    pub(crate) fn page(self) -> SettingsPage {
        match self {
            Self::Libraries => SettingsPage::AdminLibraries,
            c => SettingsPage::Category(c),
        }
    }

    /// Litefin's mark for the category (`src/utils/Icons.js` `settingsIcons`): the outline idle,
    /// the filled cut while the category is focused or open.
    pub(crate) fn icon(self) -> (crate::ui::icons::Icon, crate::ui::icons::Icon) {
        use crate::ui::icons::Icon;
        match self {
            Self::Display => (Icon::Display, Icon::DisplayFill),
            Self::Layout => (Icon::Layout, Icon::LayoutFill),
            Self::Home => (Icon::Home2, Icon::Home2Fill),
            Self::Details => (Icon::Details, Icon::DetailsFill),
            Self::Sidebar => (Icon::Sidebar, Icon::SidebarFill),
            Self::Osd => (Icon::Osd, Icon::OsdFill),
            Self::Player => (Icon::PlayCircle, Icon::PlayCircleFill),
            Self::Subtitles => (Icon::Subtitles, Icon::SubtitlesFill),
            Self::Performance => (Icon::Performance, Icon::PerformanceFill),
            Self::Controls => (Icon::Controls, Icon::ControlsFill),
            Self::Plugins => (Icon::Plugins, Icon::PluginsFill),
            Self::Account => (Icon::AccountCircle, Icon::AccountCircleFill),
            Self::Libraries => (Icon::Libraries, Icon::LibrariesFill),
            Self::About => (Icon::About, Icon::AboutFill),
            Self::Debug => (Icon::Debug, Icon::DebugFill),
        }
    }
}

/// A page of the surface's own stack (spec 6.2: root, then a category, then its doors and pickers).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum SettingsPage {
    /// The Settings root: the category list (`screens::settings`'s `RootPage`).
    Root,
    /// Install-wide language choice, applied next launch.
    Language,
    /// Translation contribution guide with an offline QR link.
    Contribute,
    /// Favorite libraries — the onboard screen in Settings mode.
    Favourites,
    /// Privacy & data.
    Privacy,
    /// The Legal index.
    Legal,
    /// About JellyRust, a document the About category opens.
    About,
    /// One Legal document, by index into `screens::legal`'s page list.
    Document(u8),
    /// One preference's choice list, pushed from the category page that lists it.
    Picker(PickerKind),
    /// What BACK does at a root (`screens::root_back`).
    RootBack,
    /// One category's page, pushed from the root's list.
    Category(SettingsCategory),
    /// One of the Home page's library lists, saved to the Jellyfin account (`screens::preferences`'
    /// `LibraryPage`).
    Libraries(LibraryList),
    /// The Seerr connection (`screens::seerr`), pushed from the Plugins page.
    Seerr,
    /// mdblist slice: the MDBList connection (`screens::mdblist`), pushed from the Plugins page.
    MdbList,
    // admin-libraries slice
    /// The administrator's Libraries category (`screens::admin_libraries`): Scan All Libraries and
    /// one Refresh per library. Not [`SettingsPage::Libraries`], the Home page's library lists.
    AdminLibraries,
    /// The refresh mode picker of the library at this position of the Libraries page's list.
    AdminRefresh(u8),
    // home-rows slice
    /// One of the Home page's collection pickers (`screens::home_rows`): a Trending row's source,
    /// or the additional collections.
    HomeRows(HomeRowsList),
    // connection-features slice
    /// Settings > Display > Server MAC Address (`screens::connection`).
    WolMac,
    /// Settings > Account > Reverse Proxy Headers of the server signed in to (`screens::connection`).
    ProxyHeaders,
    /// The sign-in page's Proxy Headers: the same page for the typed address, ALONE. It has no
    /// parent, so the surface holds no category list to walk to, and no rail
    /// (`AppArg::chrome`): with nobody signed in, BACK returns to the sign-in page and nothing
    /// on the way reaches Home, Favorites, Search or the account menu.
    SignInHeaders,
    // controls-debug slice
    /// About > Device Specifications (`screens::device_info`): what this television is and what it
    /// plays.
    DeviceInfo,
    // subtitle-features slice
    /// Settings > Display > Favorite Languages (`screens::preferences`' `FavoriteLanguagesPage`).
    FavoriteLanguages,
    // display-misc slice
    /// Settings > Display > Jellyfin fallback font file (`screens::fallback_font`): None, then the
    /// server's font files.
    FallbackFont,
    // home-layouts slice
    /// Settings > Home > Home Screen Layout (`screens::home_layout`): every Home row, moved and
    /// hidden for the profile signed in.
    HomeLayout,
}

/// home-rows slice: which list a [`SettingsPage::HomeRows`] page edits. The number is hashed:
/// append only.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum HomeRowsList {
    TrendingMovies = 0,
    TrendingSeries = 1,
    /// Additional Collections on Home Screen: one switch per collection or playlist.
    Collections = 2,
}

impl HomeRowsList {
    /// The `UI_PREF_ROWS` row that opens it.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::TrendingMovies => "trending_movies",
            Self::TrendingSeries => "trending_series",
            Self::Collections => "custom_collections",
        }
    }
}

/// Which list a [`SettingsPage::Libraries`] page edits. The number is hashed: append only.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum LibraryList {
    /// `OrderedViews`: each view opens a picker of its place.
    Order = 0,
    /// `MyMediaExcludes`: one switch per view.
    MyMedia = 1,
    /// `LatestItemsExcludes`: one switch per library that can have a Latest row.
    Latest = 2,
    /// `GroupedFolders`: one switch per library the server can group.
    Grouped = 3,
}

/// Which preference a [`SettingsPage::Picker`] edits. The parent page ([`PickerKind::parent`]) and
/// the page's own title/options live in `screens::preferences`; the NAME of the field lives here
/// because the parent pushes it through this vocabulary rather than through the module that
/// implements it (the module doc's rule). [`PickerKind::code`] is hashed: never renumber.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PickerKind {
    Quality,
    DirectPlay,
    SubtitleSize,
    SubtitlePosition,
    NextEpisode,
    SkipInterval,
    AudioLanguage,
    SubtitleMode,
    SubtitleLanguage,
    DefaultAudioTrack,
    /// Jellyfin's `RememberAudioSelections`.
    RememberAudio,
    /// Jellyfin's `RememberSubtitleSelections`.
    RememberSubtitles,
    InstantDpadSeeking,
    EpisodeNavigation,
    /// Dubbing or lektor (`route::VoicePreference`): local, beside the account audio rows.
    Voice,
    /// A Choice row of the local UI preferences, by its stable key in
    /// `screens::ui_pref_rows::UI_PREF_ROWS`.
    Ui(&'static str),
    // account slice: the Home and Details pickers saved to the Jellyfin account
    /// Jellyfin's `HidePlayedInLatest`.
    HidePlayedInLatest,
    /// Jellyfin's `DisplayMissingEpisodes`.
    DisplayMissingEpisodes,
    /// The place of the view at this position of the Library order list (`OrderedViews`).
    LibraryPosition(u8),
    // playback-features slice
    /// Audio fallback language 1, 2 or 3 (`0` to `2`): local, over the server's culture list.
    AudioFallback(u8),
}

impl SettingsPage {
    /// The page an interactive visit opens this one from: a category's door or picker, the root's
    /// category, and nothing above the root.
    pub(crate) fn parent(self) -> Option<SettingsPage> {
        use SettingsCategory as C;
        Some(match self {
            SettingsPage::Root => return None,
            SettingsPage::Category(_) => SettingsPage::Root,
            SettingsPage::Language => SettingsPage::Category(C::Display),
            SettingsPage::Contribute => SettingsPage::Language,
            SettingsPage::Favourites => SettingsPage::Category(C::Home),
            SettingsPage::RootBack => SettingsPage::Category(C::Controls),
            SettingsPage::Privacy | SettingsPage::Legal | SettingsPage::About => SettingsPage::Category(C::About),
            SettingsPage::Document(_) => SettingsPage::Legal,
            SettingsPage::Picker(kind) => kind.parent(),
            SettingsPage::Libraries(_) => SettingsPage::Category(C::Home),
            SettingsPage::Seerr => SettingsPage::Category(C::Plugins),
            SettingsPage::MdbList => SettingsPage::Category(C::Plugins),
            SettingsPage::AdminLibraries => SettingsPage::Root,
            SettingsPage::AdminRefresh(_) => SettingsPage::AdminLibraries,
            SettingsPage::HomeRows(_) => SettingsPage::Category(C::Home),
            SettingsPage::WolMac => SettingsPage::Category(C::Display),
            SettingsPage::ProxyHeaders => SettingsPage::Category(C::Account),
            SettingsPage::SignInHeaders => return None,
            SettingsPage::DeviceInfo => SettingsPage::Category(C::About),
            SettingsPage::FavoriteLanguages => SettingsPage::Category(C::Display),
            SettingsPage::FallbackFont => SettingsPage::Category(C::Display),
            SettingsPage::HomeLayout => SettingsPage::Category(C::Home),
        })
    }

    /// The category this page belongs to: the one the root's list marks while it is open.
    pub(crate) fn category(self) -> Option<SettingsCategory> {
        match self {
            SettingsPage::Category(c) => Some(c),
            SettingsPage::AdminLibraries => Some(SettingsCategory::Libraries),
            page => page.parent()?.category(),
        }
    }

    /// The pages a boot target opens the surface over, root first, so BACK from it lands where an
    /// interactive visit would and the Settings root's category list stands beside it: the page's
    /// [`parent`](Self::parent) chain, then the page. The root is booted alone.
    pub(crate) fn boot_trail(self) -> Vec<SettingsPage> {
        let mut trail = vec![self];
        while let Some(parent) = trail.last().and_then(|p| p.parent()) {
            trail.push(parent);
        }
        trail.reverse();
        trail
    }

    /// The page a `nativejelly-settings=<value>` boot target names: `root`, a page's word, the
    /// pickers by field, and `cat-<category>`. Every value a release has accepted keeps landing on
    /// the page that now holds its rows (`playback` and `audio` open the Playback category).
    pub(crate) fn boot_target(value: &str) -> Option<SettingsPage> {
        use SettingsCategory as C;
        Some(match value {
            "" | "root" => SettingsPage::Root,
            "home" => SettingsPage::Favourites,
            "privacy" => SettingsPage::Privacy,
            "legal" => SettingsPage::Legal,
            "language" => SettingsPage::Language,
            "root-back" => SettingsPage::RootBack,
            "contribute" => SettingsPage::Contribute,
            "playback" | "audio" => SettingsPage::Category(C::Player),
            "picker-quality" => SettingsPage::Picker(PickerKind::Quality),
            "picker-next-episode" => SettingsPage::Picker(PickerKind::NextEpisode),
            "picker-skip-interval" => SettingsPage::Picker(PickerKind::SkipInterval),
            "picker-instant-dpad-seeking" => SettingsPage::Picker(PickerKind::InstantDpadSeeking),
            "picker-episode-navigation" => SettingsPage::Picker(PickerKind::EpisodeNavigation),
            "libraries-order" => SettingsPage::Libraries(LibraryList::Order),
            "libraries-my-media" => SettingsPage::Libraries(LibraryList::MyMedia),
            "libraries-latest" => SettingsPage::Libraries(LibraryList::Latest),
            "libraries-grouped" => SettingsPage::Libraries(LibraryList::Grouped),
            "picker-library-position" => SettingsPage::Picker(PickerKind::LibraryPosition(0)),
            "picker-hide-played-in-latest" => SettingsPage::Picker(PickerKind::HidePlayedInLatest),
            "picker-display-missing-episodes" => SettingsPage::Picker(PickerKind::DisplayMissingEpisodes),
            "seerr" => SettingsPage::Seerr,
            "mdblist" => SettingsPage::MdbList,
            "admin-refresh" => SettingsPage::AdminRefresh(0),
            "home-rows-trending-movies" => SettingsPage::HomeRows(HomeRowsList::TrendingMovies),
            "home-rows-trending-series" => SettingsPage::HomeRows(HomeRowsList::TrendingSeries),
            "home-rows-collections" => SettingsPage::HomeRows(HomeRowsList::Collections),
            // playback-features slice
            "picker-audio-fallback" => SettingsPage::Picker(PickerKind::AudioFallback(0)),
            "wol-mac" => SettingsPage::WolMac,
            "proxy-headers" => SettingsPage::ProxyHeaders,
            "device-info" => SettingsPage::DeviceInfo,
            // subtitle-features slice
            "favorite-languages" => SettingsPage::FavoriteLanguages,
            "picker-audio-language" => SettingsPage::Picker(PickerKind::AudioLanguage),
            "fallback-font" => SettingsPage::FallbackFont,
            "home-layout" => SettingsPage::HomeLayout, // home-layouts slice
            other => {
                if let Some(word) = other.strip_prefix("cat-") {
                    return C::ALL.into_iter().find(|c| c.word() == word).map(C::page);
                }
                // `picker-<key>` for every local UI preference's choice list, `_` spelt `-`
                let key = other.strip_prefix("picker-")?;
                let row = super::ui_pref_rows::UI_PREF_ROWS.iter()
                    .find(|r| r.key.replace('_', "-") == key && r.choice().is_some())?;
                SettingsPage::Picker(PickerKind::Ui(row.key))
            }
        })
    }
}

impl PickerKind {
    /// The category page that lists this field (its picker is pushed from there and returns there).
    pub(crate) fn parent(self) -> SettingsPage {
        use SettingsCategory as C;
        SettingsPage::Category(match self {
            PickerKind::LibraryPosition(_) => return SettingsPage::Libraries(LibraryList::Order),
            PickerKind::HidePlayedInLatest => C::Home,
            PickerKind::DisplayMissingEpisodes => C::Details,
            PickerKind::Quality | PickerKind::DirectPlay | PickerKind::NextEpisode | PickerKind::SkipInterval
                | PickerKind::InstantDpadSeeking | PickerKind::EpisodeNavigation | PickerKind::AudioLanguage
                | PickerKind::DefaultAudioTrack | PickerKind::RememberAudio | PickerKind::Voice
                | PickerKind::AudioFallback(_) => C::Player,
            PickerKind::SubtitleSize | PickerKind::SubtitlePosition | PickerKind::SubtitleMode
                | PickerKind::SubtitleLanguage | PickerKind::RememberSubtitles => C::Subtitles,
            PickerKind::Ui(key) => super::ui_pref_rows::row(key).map_or(C::Display, |r| r.category),
        })
    }

    /// The field's hashed code: each fieldless kind's declaration index, as it always was, and one
    /// code for every UI preference (its key is hashed beside it).
    pub(crate) fn code(self) -> u8 {
        match self {
            PickerKind::Quality => 0,
            PickerKind::DirectPlay => 1,
            PickerKind::SubtitleSize => 2,
            PickerKind::SubtitlePosition => 3,
            PickerKind::NextEpisode => 4,
            PickerKind::SkipInterval => 5,
            PickerKind::AudioLanguage => 6,
            PickerKind::SubtitleMode => 7,
            PickerKind::SubtitleLanguage => 8,
            PickerKind::DefaultAudioTrack => 9,
            PickerKind::RememberAudio => 10,
            PickerKind::RememberSubtitles => 11,
            PickerKind::InstantDpadSeeking => 12,
            PickerKind::EpisodeNavigation => 13,
            PickerKind::Voice => 14,
            PickerKind::Ui(_) => 15,
            PickerKind::HidePlayedInLatest => 16,
            PickerKind::DisplayMissingEpisodes => 17,
            PickerKind::LibraryPosition(_) => 18,
            PickerKind::AudioFallback(_) => 19,
        }
    }
}

impl ScreenArg for SettingsPage {
    fn chrome(&self) -> Chrome {
        Chrome::None
    }
    fn id(&self) -> ScreenId {
        ScreenId(match self {
            SettingsPage::Root => 100,
            // 108 and 109 were the Playback and Audio & Subtitles pages: retired, never reused
            SettingsPage::Language => 110,
            SettingsPage::Contribute => 111,
            SettingsPage::Favourites => 101,
            SettingsPage::Privacy => 102,
            SettingsPage::Legal => 103,
            SettingsPage::About => 104,
            SettingsPage::Document(_) => 105,
            SettingsPage::Picker(_) => 112,
            SettingsPage::RootBack => 113,
            SettingsPage::Category(_) => 114,
            SettingsPage::Libraries(_) => 115,
            SettingsPage::Seerr => 116,
            SettingsPage::MdbList => 117,
            SettingsPage::AdminLibraries => 118,
            SettingsPage::AdminRefresh(_) => 119,
            SettingsPage::HomeRows(_) => 125,
            SettingsPage::WolMac => 126,
            SettingsPage::ProxyHeaders => 127,
            SettingsPage::SignInHeaders => 128,
            SettingsPage::DeviceInfo => 140,
            SettingsPage::FavoriteLanguages => 140, // subtitle-features slice
            SettingsPage::FallbackFont => 152,
            SettingsPage::HomeLayout => 160, // home-layouts slice
        })
    }
    fn title(&self) -> Option<&str> {
        None
    }
    fn same_instance(&self, other: &Self) -> bool {
        self == other
    }
}

/// **A page's canonical encoding, for the surface's own logical state** (§5.4).
///
/// `screens::settings`'s `RouteSurface` hashes its inner stack entry by entry, and one entry is
/// distinguished from its neighbour by WHICH page it is — so both halves have to be written, and
/// they are written HERE rather than at the hash site so that a variant added to this enum is
/// answered by a census `match` beside its own declaration. A `_ =>` arm at a distant call site
/// would silently hash two different documents as one, which is exactly the class of miss the
/// recorder exists to catch.
///
/// The kind is [`ScreenArg::id`]'s number rather than a second numbering of the same question —
/// that is already the id the container keys page KIND on. The index is written for EVERY variant,
/// `0` where there is none, so a payload-less variant that later grows one cannot keep hashing
/// identically to its old self.
impl LogicalState for SettingsPage {
    fn write(&self, w: &mut Canon) {
        w.discriminant(ScreenArg::id(self).0);
        w.u8(match self {
            SettingsPage::Root
            | SettingsPage::Language
            | SettingsPage::Contribute
            | SettingsPage::Favourites
            | SettingsPage::Privacy
            | SettingsPage::Legal
            | SettingsPage::About
            | SettingsPage::RootBack
            | SettingsPage::Seerr
            | SettingsPage::MdbList
            | SettingsPage::AdminLibraries
            | SettingsPage::WolMac
            | SettingsPage::ProxyHeaders
            | SettingsPage::SignInHeaders
            | SettingsPage::DeviceInfo
            | SettingsPage::FavoriteLanguages
            | SettingsPage::FallbackFont
            | SettingsPage::HomeLayout => 0,
            SettingsPage::Document(i) | SettingsPage::AdminRefresh(i) => *i,
            SettingsPage::Picker(kind) => kind.code(),
            SettingsPage::Category(c) => *c as u8,
            SettingsPage::Libraries(list) => *list as u8,
            SettingsPage::HomeRows(list) => *list as u8,
        });
        if let SettingsPage::Picker(PickerKind::Ui(key)) = self {
            w.str(key);
        }
        if let SettingsPage::Picker(PickerKind::LibraryPosition(i) | PickerKind::AudioFallback(i)) = self {
            w.u8(*i);
        }
    }
    fn probe(&self, out: &mut String) {
        out.push_str(match self {
            SettingsPage::Root => "root",
            SettingsPage::Language => "language",
            SettingsPage::Contribute => "contribute",
            SettingsPage::Favourites => "favourites",
            SettingsPage::Privacy => "privacy",
            SettingsPage::Legal => "legal",
            SettingsPage::About => "about",
            SettingsPage::Document(_) => "document",
            SettingsPage::Picker(_) => "picker",
            SettingsPage::RootBack => "root-back",
            SettingsPage::Category(_) => "category",
            SettingsPage::Libraries(_) => "libraries",
            SettingsPage::Seerr => "seerr",
            SettingsPage::MdbList => "mdblist",
            SettingsPage::AdminLibraries => "admin-libraries",
            SettingsPage::AdminRefresh(_) => "admin-refresh",
            SettingsPage::HomeRows(_) => "home-rows",
            SettingsPage::WolMac => "wol-mac",
            SettingsPage::ProxyHeaders => "proxy-headers",
            SettingsPage::SignInHeaders => "sign-in-headers",
            SettingsPage::DeviceInfo => "device-info",
            SettingsPage::FavoriteLanguages => "favorite-languages",
            SettingsPage::FallbackFont => "fallback-font",
            SettingsPage::HomeLayout => "home-layout",
        });
        if let SettingsPage::Document(i) | SettingsPage::AdminRefresh(i) = self {
            out.push_str(&format!("[{i}]"));
        }
        match self {
            SettingsPage::Picker(PickerKind::Ui(key)) => out.push_str(&format!("[{}:{key}]", PickerKind::Ui(key).code())),
            SettingsPage::Picker(kind @ (PickerKind::LibraryPosition(i) | PickerKind::AudioFallback(i))) =>
                out.push_str(&format!("[{}:{i}]", kind.code())),
            SettingsPage::Picker(kind) => out.push_str(&format!("[{}]", kind.code())),
            SettingsPage::Category(c) => out.push_str(&format!("[{}]", c.word())),
            SettingsPage::Libraries(list) => out.push_str(&format!("[{}]", *list as u8)),
            SettingsPage::HomeRows(list) => out.push_str(&format!("[{}]", *list as u8)),
            _ => {}
        }
    }
}

/// The inner host: the same bundle, the family's own argument, and the retained Browse directory
/// its Onboard child reads. It has no initial conditions of its own (the surface's `LogicalState`
/// covers its pages).
pub(crate) struct InnerHost;

#[derive(Default)]
pub(crate) struct NoInit;

impl LogicalState for NoInit {
    fn write(&self, _w: &mut Canon) {}
    fn probe(&self, _out: &mut String) {}
}

impl Host for InnerHost {
    type Arg = SettingsPage;
    type Fx = AppFx;
    type Msg = AppMsg;
    type Elem = u32;
    type Views<'a> = crate::stores::browse::DirectoryView<'a>;
    type Init = NoInit;
    // No family page remembers anything on its own `ReturnState` today (`machine/src/machine.rs`'s
    // `Host::Memory` doc) — the surface's own `NavStack<InnerHost>` restores its child pages by
    // focus alone.
    type Memory = ();
}

impl DirectoryLike for InnerHost {
    fn directory<'a>(cx: &Cx<'a, Self>) -> crate::stores::browse::DirectoryView<'a> {
        cx.views
    }
}

/// The outer context as the inner pages see it, carrying the same retained Browse directory the
/// outer host published for this frame.
/// The output lifetime is FREE (`'o`, bounded by the measure's): `Cx` is invariant in its
/// lifetime through the `Views` projection, so a caller must be able to shape one to a local
/// borrow to hand it to a `DrawFrame`.
pub(crate) fn inner_cx<'o, 'a: 'o, H: DirectoryLike>(cx: &Cx<'a, H>) -> Cx<'o, InnerHost> {
    Cx {
        views: H::directory(cx),
        tick: cx.tick,
        measure: cx.measure,
        press: cx.press,
        focus: cx.focus.clone(),
        owner: cx.owner,
    }
}

/// **A Settings-family page's table, as Litefin draws it**: setting rows in the content panel of
/// [`RouteLayout::panel`](crate::ui::route_screen::RouteLayout::panel) (`docs/litefin-look.md` 9).
/// Every page that lists rows takes this at each rebuild, and its text-fit test grades the same.
pub(crate) fn style_page_table(table: &mut crate::ui::table::TableView) {
    table.compact = false;
    table.set_style(crate::ui::table::TableStyle::Settings);
}

/// Seat a form-backed page's table on the engine's focus: a row key parks the selection on that row
/// and lights the list; the elem is a row's [`RowKey`] number, not its index. A key the form does
/// not know (the band, the alert, a row that left) dims the list. Every page answers `FocusMoved`
/// with this, so the drawn selection and the engine never disagree.
pub(crate) fn form_focus<Id, A, Dest>(form: &mut FormTable<Id, A, Dest>, elem: u32)
where
    Id: PartialEq + Clone,
    A: Clone,
    Dest: Clone,
{
    let on_table = form.index_of_key(RowKey(elem)).filter(|_| elem < super::registry::BAND);
    form.note_engine_key(on_table.map(|_| RowKey(elem)));
    match on_table {
        Some(i) => {
            form.table.sel = i as i32;
            form.table.list_focused = true;
        }
        None => form.table.list_focused = false,
    }
}

/// The band's group in every page of the family; the table is `GroupId(0)`, an alert `GroupId(2)`.
pub(crate) const TABLE_GROUP: GroupId = GroupId(0);
pub(crate) const BAND_GROUP: GroupId = GroupId(1);
pub(crate) const ALERT_GROUP: GroupId = GroupId(2);

/// **The ONE activation path of every form page in the family** (docs/settings-form.md,
/// "Navigation"): resolve the focus key to its row and either push the row's destination — a
/// `Nav` item emits `Fx::Nav(NavOp::Push(dest))` itself and answers `None` — or hand back the
/// row's action for the page's own `match`. No page pushes through a private path, and no page
/// owns a `RoutePush`: the surface is the only stack executor.
pub(crate) fn form_activate<Id, A>(
    form: &FormTable<Id, A, SettingsPage>,
    key: u32,
    fx: &mut Effects<'_, InnerHost>,
) -> Option<A>
where
    Id: PartialEq + Clone,
    A: Clone,
{
    let index = form.index_of_key(RowKey(key))?;
    match form.activate(index)? {
        Activation::Push(dest) => {
            fx.push(Fx::Nav(NavOp::Push(dest)));
            None
        }
        Activation::Action(action) => Some(action),
    }
}

/// Rule 8 (RIGHT on a row that opens nested content enters it, exactly as OK does): the focus key
/// of the row RIGHT should activate, if the focused row opens something.
pub(crate) fn form_right_target<Id, A, Dest>(form: &FormTable<Id, A, Dest>, key: u32) -> Option<u32>
where
    Id: PartialEq + Clone,
    A: Clone,
    Dest: Clone,
{
    let i = form.index_of_key(RowKey(key))?;
    form.table.row_opens(i as i32).then_some(key)
}

thread_local! {
    /// The surface's ground palette, published for the frame so the pages' controls are keyed to
    /// the ground they sit on (what `settings::control_palette` answered). RENDER state: set by
    /// the surface at draw, read by the pages' draws, never hashed.
    static PALETTE: std::cell::Cell<Option<ControlPalette>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn set_palette(p: ControlPalette) {
    PALETTE.with(|c| c.set(Some(p)));
}

pub(crate) fn palette() -> ControlPalette {
    PALETTE.with(|c| c.get()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    /// [`super::SettingsPage`]'s `ScreenId`s are what a `NavStack` uses to decide whether two
    /// requests name "the same instance" (`same_instance` is bare equality here, but `NavOp::Root`
    /// elsewhere in the library also keys eviction bookkeeping off `id()`) — two variants sharing
    /// one id by a copy-paste slip would let the container conflate two different pages.
    #[test]
    fn every_settings_page_variant_has_its_own_screen_id() {
        let pages = [
            SettingsPage::Root,
            SettingsPage::Language,
            SettingsPage::Contribute,
            SettingsPage::Favourites,
            SettingsPage::Privacy,
            SettingsPage::Legal,
            SettingsPage::About,
            SettingsPage::Document(0),
            SettingsPage::Picker(PickerKind::Quality),
            SettingsPage::RootBack,
            SettingsPage::Category(SettingsCategory::Display),
            SettingsPage::Libraries(LibraryList::Order),
            SettingsPage::Seerr,
            SettingsPage::MdbList,
            SettingsPage::AdminLibraries,
            SettingsPage::AdminRefresh(0),
            SettingsPage::HomeRows(HomeRowsList::Collections),
            SettingsPage::WolMac,
            SettingsPage::ProxyHeaders,
            SettingsPage::SignInHeaders,
            SettingsPage::DeviceInfo,
        ];
        let mut ids: Vec<u32> = pages.iter().map(|p| crate::ui::screen::ScreenArg::id(p).0).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), pages.len(), "two SettingsPage variants must not share a ScreenId");
    }

    /// `Document` carries an index that does not change WHICH kind of page
    /// they are — the id is the variant's, not the index's — so two different documents still
    /// name the same `ScreenId` (which is exactly right: `NavStack::apply`'s `NavOp::Root` arm
    /// compares `same_instance`, not `id()`, for identity, and `id()` alone is only ever a KIND).
    #[test]
    fn an_indexed_variant_s_id_does_not_vary_with_its_index() {
        use crate::ui::screen::ScreenArg;
        assert_eq!(SettingsPage::Document(0).id(), SettingsPage::Document(5).id());
        // …but `same_instance` still tells them apart, since it is bare equality here:
        assert!(!SettingsPage::Document(0).same_instance(&SettingsPage::Document(1)));
    }
}

#[cfg(test)]
mod category_tests {
    use super::*;

    /// The codes a recording hashed before the UI preferences joined `PickerKind` are unchanged.
    #[test]
    fn picker_codes_keep_their_declaration_numbers() {
        let kinds = [PickerKind::Quality, PickerKind::DirectPlay, PickerKind::SubtitleSize, PickerKind::SubtitlePosition,
            PickerKind::NextEpisode, PickerKind::SkipInterval, PickerKind::AudioLanguage, PickerKind::SubtitleMode,
            PickerKind::SubtitleLanguage, PickerKind::DefaultAudioTrack, PickerKind::RememberAudio,
            PickerKind::RememberSubtitles, PickerKind::InstantDpadSeeking, PickerKind::EpisodeNavigation, PickerKind::Voice];
        for (i, kind) in kinds.into_iter().enumerate() {
            assert_eq!(kind.code() as usize, i, "{kind:?}");
        }
        let (a, b) = (SettingsPage::Picker(PickerKind::Ui("a")), SettingsPage::Picker(PickerKind::Ui("b")));
        assert_ne!(nj_machine::machine::LogicalState::hash(&a), nj_machine::machine::LogicalState::hash(&b),
            "two UI preference pickers hash apart by key");
    }

    /// Every category has its own code and word, in Litefin's order.
    #[test]
    fn the_categories_are_litefins_in_order() {
        let words: Vec<&str> = SettingsCategory::ALL.iter().map(|c| c.word()).collect();
        assert_eq!(words, ["display", "layout", "home", "details", "sidebar", "osd", "player", "subtitles",
            "performance", "controls", "plugins", "account", "libraries", "about", "debug"]);
        for (i, c) in SettingsCategory::ALL.into_iter().enumerate() {
            assert_eq!(c as usize, i, "{c:?}: the code is the list position");
        }
    }

    /// A boot trail is the page's parent chain from the root, so BACK walks it as a visit would.
    #[test]
    fn a_boot_trail_is_the_parent_chain_from_the_root() {
        use SettingsCategory as C;
        assert_eq!(SettingsPage::Root.boot_trail(), [SettingsPage::Root]);
        assert_eq!(SettingsPage::Category(C::Player).boot_trail(), [SettingsPage::Root, SettingsPage::Category(C::Player)]);
        assert_eq!(SettingsPage::Picker(PickerKind::Quality).boot_trail(),
            [SettingsPage::Root, SettingsPage::Category(C::Player), SettingsPage::Picker(PickerKind::Quality)]);
        assert_eq!(SettingsPage::Picker(PickerKind::SubtitleSize).boot_trail(),
            [SettingsPage::Root, SettingsPage::Category(C::Subtitles), SettingsPage::Picker(PickerKind::SubtitleSize)]);
        assert_eq!(SettingsPage::Document(2).boot_trail(),
            [SettingsPage::Root, SettingsPage::Category(C::About), SettingsPage::Legal, SettingsPage::Document(2)]);
        assert_eq!(SettingsPage::Contribute.boot_trail(),
            [SettingsPage::Root, SettingsPage::Category(C::Display), SettingsPage::Language, SettingsPage::Contribute]);
        assert_eq!(SettingsPage::Favourites.category(), Some(C::Home));
        assert_eq!(SettingsPage::RootBack.category(), Some(C::Controls));
        assert_eq!(SettingsPage::Picker(PickerKind::Ui("time_format")).category(), Some(C::Display));
        assert_eq!(SettingsPage::Root.category(), None);
        // account slice: a library place is under Library order, under Home
        assert_eq!(SettingsPage::Picker(PickerKind::LibraryPosition(2)).boot_trail(), [SettingsPage::Root,
            SettingsPage::Category(C::Home), SettingsPage::Libraries(LibraryList::Order), SettingsPage::Picker(PickerKind::LibraryPosition(2))]);
        assert_eq!(SettingsPage::Picker(PickerKind::DisplayMissingEpisodes).category(), Some(C::Details));
        assert_eq!(SettingsPage::Picker(PickerKind::HidePlayedInLatest).category(), Some(C::Home));
        // seerr-client slice: the Seerr page is under Plugins, and boots by its own name
        assert_eq!(SettingsPage::Seerr.boot_trail(), [SettingsPage::Root, SettingsPage::Category(C::Plugins), SettingsPage::Seerr]);
        assert_eq!(SettingsPage::boot_target("seerr"), Some(SettingsPage::Seerr));
        // mdblist slice: so is the MDBList page
        assert_eq!(SettingsPage::MdbList.boot_trail(), [SettingsPage::Root, SettingsPage::Category(C::Plugins), SettingsPage::MdbList]);
        assert_eq!(SettingsPage::boot_target("mdblist"), Some(SettingsPage::MdbList));
        assert_eq!(SettingsPage::boot_target("cat-plugins"), Some(SettingsPage::Category(C::Plugins)));
        // admin-libraries slice: the administrator's Libraries is the root's door itself, and is
        // not the Home page's library lists
        assert_eq!(SettingsPage::boot_target("cat-libraries"), Some(SettingsPage::AdminLibraries));
        assert_eq!(SettingsPage::boot_target("admin-refresh"), Some(SettingsPage::AdminRefresh(0)));
        assert_eq!(C::Libraries.page(), SettingsPage::AdminLibraries);
        assert_eq!(SettingsPage::AdminRefresh(1).boot_trail(),
            [SettingsPage::Root, SettingsPage::AdminLibraries, SettingsPage::AdminRefresh(1)]);
        assert_eq!(SettingsPage::AdminRefresh(1).category(), Some(C::Libraries));
        assert_eq!(SettingsPage::Libraries(LibraryList::Order).category(), Some(C::Home));
        let hash = |p: SettingsPage| nj_machine::machine::LogicalState::hash(&p);
        assert_ne!(hash(SettingsPage::AdminRefresh(0)), hash(SettingsPage::AdminRefresh(1)));
        // home-rows slice: the collection pickers are under Home, boot by name and hash apart
        assert_eq!(SettingsPage::boot_target("home-rows-collections").map(SettingsPage::boot_trail),
            Some(vec![SettingsPage::Root, SettingsPage::Category(C::Home), SettingsPage::HomeRows(HomeRowsList::Collections)]));
        assert_eq!(SettingsPage::boot_target("home-rows-trending-series"), Some(SettingsPage::HomeRows(HomeRowsList::TrendingSeries)));
        assert_ne!(hash(SettingsPage::HomeRows(HomeRowsList::TrendingMovies)), hash(SettingsPage::HomeRows(HomeRowsList::TrendingSeries)));
        assert_ne!(hash(SettingsPage::AdminLibraries), hash(SettingsPage::Category(C::Libraries)));
    }

    /// The account pages' boot names land on them; two places of the order hash apart.
    #[test]
    fn the_account_pages_have_boot_names() {
        for (name, page) in [("libraries-order", SettingsPage::Libraries(LibraryList::Order)),
            ("libraries-my-media", SettingsPage::Libraries(LibraryList::MyMedia)),
            ("libraries-latest", SettingsPage::Libraries(LibraryList::Latest)),
            ("libraries-grouped", SettingsPage::Libraries(LibraryList::Grouped)),
            ("picker-library-position", SettingsPage::Picker(PickerKind::LibraryPosition(0))),
            ("picker-hide-played-in-latest", SettingsPage::Picker(PickerKind::HidePlayedInLatest)),
            ("picker-display-missing-episodes", SettingsPage::Picker(PickerKind::DisplayMissingEpisodes))] {
            assert_eq!(SettingsPage::boot_target(name), Some(page), "{name}");
        }
        let hash = |p: SettingsPage| nj_machine::machine::LogicalState::hash(&p);
        assert_ne!(hash(SettingsPage::Picker(PickerKind::LibraryPosition(0))), hash(SettingsPage::Picker(PickerKind::LibraryPosition(1))));
        assert_ne!(hash(SettingsPage::Libraries(LibraryList::MyMedia)), hash(SettingsPage::Libraries(LibraryList::Latest)));
    }

    /// playback-features slice: the three audio fallback pickers hash and probe apart by slot.
    #[test]
    fn the_audio_fallback_pickers_hash_and_probe_apart() {
        use nj_machine::machine::LogicalState;
        let page = |slot| SettingsPage::Picker(PickerKind::AudioFallback(slot));
        let probe = |p: SettingsPage| { let mut out = String::new(); p.probe(&mut out); out };
        assert_ne!(LogicalState::hash(&page(0)), LogicalState::hash(&page(1)));
        assert_ne!(LogicalState::hash(&page(1)), LogicalState::hash(&page(2)));
        assert_eq!(probe(page(1)), "picker[19:1]");
        assert_ne!(probe(page(0)), probe(page(2)));
    }
}

#[cfg(test)]
mod session_tests {
    #[test]
    fn session_refresh_restores_first_run_ground() {
        let _serial = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("first-run-seed-refresh");
        let mut saved = (*crate::catalog::session::peek()).clone();
        saved.last_hero_blur = Some([[0.2, 0.3, 0.4]; 4]);
        crate::catalog::session::install_transient_for_test(true);
        let mut ground = super::pre_home_ground(crate::catalog_fetch::HubsSnapshot::empty_for_test().view());
        assert!(ground.seed.is_none());
        crate::catalog::session::save(&saved);
        assert!(ground.refresh());
        assert_eq!(ground.seed, saved.last_hero_blur);
        assert!(!ground.refresh());
    }

    /// performance-fixed slice: with Disable BlurHash the screens before Home take no colours from
    /// the hero recorded on an earlier run.
    #[test]
    fn disable_blurhash_takes_no_colours_from_the_stored_hero() {
        let _serial = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("performance-fixed-stored-hero");
        let mut saved = (*crate::catalog::session::peek()).clone();
        saved.last_hero_blur = Some([[0.2, 0.3, 0.4]; 4]);
        crate::catalog::session::save(&saved);
        let seed = || super::pre_home_ground(crate::catalog_fetch::HubsSnapshot::empty_for_test().view()).seed;
        assert_eq!(seed(), saved.last_hero_blur);
        assert!(crate::catalog::session::ui_prefs::save(|p| p.blurhash_off = true));
        assert_eq!(seed(), None);
    }
}
