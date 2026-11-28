//! The Seerr DTOs this client reads and writes, from the server's `seerr-api.yml` and, where the
//! spec leaves a field out, the entity it serializes (`server/entity/User.ts` `jellyfinUserId`,
//! `server/entity/Media.ts` `jellyfinMediaId`, `server/entity/Season.ts`). Every field defaults,
//! so a server that omits one, or sends it as `null` (TMDB values pass through: an undated
//! series' `firstAirDate`), costs that field, not the answer.
use serde::{Deserialize, Deserializer, Serialize};

/// A field's value, or its default for `null`: `#[serde(default)]` alone covers only a missing one.
fn nullable<'de, D: Deserializer<'de>, T: Default + Deserialize<'de>>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// `GET /api/v1/status`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    #[serde(default, deserialize_with = "nullable")]
    pub version: String,
}

/// The one field of `GET /api/v1/settings/public` this client reads: whether the server proxies
/// TMDB images under `/imageproxy/tmdb/` (`main.cacheImages`; the web client asks the same).
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PublicSettings {
    #[serde(default, deserialize_with = "nullable")]
    pub cache_images: bool,
}

/// A Seerr user (`User`), as `/auth/me` and `/user` answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct User {
    #[serde(default, deserialize_with = "nullable")]
    pub id: i64,
    #[serde(default, deserialize_with = "nullable")]
    pub display_name: String,
    /// The Jellyfin user this Seerr user signs in as, when it is a Jellyfin user.
    #[serde(default)]
    pub jellyfin_user_id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PageInfo {
    #[serde(default, deserialize_with = "nullable")]
    pub pages: i64,
    #[serde(default, deserialize_with = "nullable")]
    pub results: i64,
}

/// `GET /api/v1/user?take=&skip=`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UserPage {
    #[serde(default, deserialize_with = "nullable")]
    pub page_info: PageInfo,
    #[serde(default, deserialize_with = "nullable")]
    pub results: Vec<User>,
}

/// Movie or series: the `mediaType` Seerr writes (`movie`, `tv`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Movie,
    Series,
}

impl MediaKind {
    pub fn wire(self) -> &'static str {
        match self {
            MediaKind::Movie => "movie",
            MediaKind::Series => "tv",
        }
    }
}

/// `MediaInfo.status` (`server/constants/media.ts` `MediaStatus`): where Seerr has the item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MediaStatus {
    #[default]
    Unknown,
    Pending,
    Processing,
    PartiallyAvailable,
    Available,
    Blocklisted,
    Deleted,
}

impl MediaStatus {
    fn of(n: i64) -> Self {
        match n {
            2 => Self::Pending,
            3 => Self::Processing,
            4 => Self::PartiallyAvailable,
            5 => Self::Available,
            6 => Self::Blocklisted,
            7 => Self::Deleted,
            _ => Self::Unknown,
        }
    }
}

impl<'de> Deserialize<'de> for MediaStatus {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self::of(i64::deserialize(d).unwrap_or(1)))
    }
}

/// `MediaRequest.status` (`MediaRequestStatus`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RequestStatus {
    #[default]
    Pending,
    Approved,
    Declined,
    Failed,
    Completed,
}

impl<'de> Deserialize<'de> for RequestStatus {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match i64::deserialize(d).unwrap_or(1) {
            2 => Self::Approved,
            3 => Self::Declined,
            4 => Self::Failed,
            5 => Self::Completed,
            _ => Self::Pending,
        })
    }
}

impl RequestStatus {
    /// Still on its way: pending or approved. A completed request stays on a title Seerr later
    /// marks deleted, and Seerr files a new request over it (and over a declined one).
    pub fn live(self) -> bool {
        matches!(self, Self::Pending | Self::Approved)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestedSeason {
    #[serde(default, deserialize_with = "nullable")]
    pub season_number: i64,
}

/// A request (`MediaRequest`): what `POST /request` answers and `mediaInfo.requests` lists.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaRequest {
    #[serde(default, deserialize_with = "nullable")]
    pub id: i64,
    #[serde(default, deserialize_with = "nullable")]
    pub status: RequestStatus,
    #[serde(default, deserialize_with = "nullable")]
    pub is4k: bool,
    #[serde(default)]
    pub requested_by: Option<User>,
    #[serde(default, deserialize_with = "nullable")]
    pub seasons: Vec<RequestedSeason>,
}

/// One season's availability inside `mediaInfo.seasons`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeasonStatus {
    #[serde(default, deserialize_with = "nullable")]
    pub season_number: i64,
    #[serde(default, deserialize_with = "nullable")]
    pub status: MediaStatus,
}

/// What Seerr knows of an item it tracks (`MediaInfo`): its status, its requests and, once the
/// item is in the Jellyfin library, its Jellyfin id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaInfo {
    #[serde(default, deserialize_with = "nullable")]
    pub id: i64,
    #[serde(default, deserialize_with = "nullable")]
    pub tmdb_id: i64,
    #[serde(default, deserialize_with = "nullable")]
    pub status: MediaStatus,
    #[serde(default)]
    pub jellyfin_media_id: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub requests: Vec<MediaRequest>,
    #[serde(default, deserialize_with = "nullable")]
    pub seasons: Vec<SeasonStatus>,
}

/// One Discover card: a movie or a series (`MovieResult`, `TvResult`; people are dropped).
#[derive(Clone, Debug, PartialEq)]
pub struct DiscoverItem {
    pub kind: MediaKind,
    pub tmdb_id: i64,
    pub title: String,
    pub overview: String,
    /// TMDB image paths (`/abc.jpg`); [`super::Client::image_url`] makes them URLs.
    pub poster_path: Option<String>,
    pub backdrop_path: Option<String>,
    /// `releaseDate` of a movie, `firstAirDate` of a series.
    pub date: String,
    pub vote_average: f64,
    pub media_info: Option<MediaInfo>,
}

/// The wire shape of both result kinds at once.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResultDto {
    #[serde(default, deserialize_with = "nullable")]
    id: i64,
    #[serde(default)]
    media_type: Option<String>,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    overview: Option<String>,
    #[serde(default)]
    poster_path: Option<String>,
    #[serde(default)]
    backdrop_path: Option<String>,
    #[serde(default)]
    release_date: Option<String>,
    #[serde(default)]
    first_air_date: Option<String>,
    #[serde(default)]
    vote_average: Option<f64>,
    #[serde(default)]
    media_info: Option<MediaInfo>,
}

/// `{page, totalPages, totalResults, results}`, every Discover list's answer.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PageDto {
    #[serde(default, deserialize_with = "nullable")]
    page: i64,
    #[serde(default, deserialize_with = "nullable")]
    total_pages: i64,
    #[serde(default, deserialize_with = "nullable")]
    total_results: i64,
    #[serde(default, deserialize_with = "nullable")]
    results: Vec<serde_json::Value>,
}

/// One page of a Discover list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DiscoverPage {
    pub page: i64,
    pub total_pages: i64,
    pub total_results: i64,
    pub items: Vec<DiscoverItem>,
}

impl PageDto {
    /// `fallback` is the kind of a list that holds one kind (a movie list's rows may omit
    /// `mediaType`); a row of any other type (a person in Trending) or one that will not parse is
    /// left out.
    pub(crate) fn page(self, fallback: Option<MediaKind>) -> DiscoverPage {
        let items = self.results.into_iter().filter_map(|v| {
            let r: ResultDto = serde_json::from_value(v).ok()?;
            let kind = match r.media_type.as_deref() {
                Some("movie") => MediaKind::Movie,
                Some("tv") => MediaKind::Series,
                None => fallback?,
                Some(_) => return None,
            };
            let (title, date) = match kind {
                MediaKind::Movie => (r.title, r.release_date),
                MediaKind::Series => (r.name, r.first_air_date),
            };
            (r.id > 0).then(|| DiscoverItem {
                kind,
                tmdb_id: r.id,
                title: title.unwrap_or_default(),
                overview: r.overview.unwrap_or_default(),
                poster_path: r.poster_path.filter(|p| !p.is_empty()),
                backdrop_path: r.backdrop_path.filter(|p| !p.is_empty()),
                date: date.unwrap_or_default(),
                vote_average: r.vote_average.unwrap_or_default(),
                media_info: r.media_info,
            })
        }).collect();
        DiscoverPage { page: self.page, total_pages: self.total_pages, total_results: self.total_results, items }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Genre {
    #[serde(default, deserialize_with = "nullable")]
    pub name: String,
}

/// `GET /api/v1/movie/{id}` (`MovieDetails`), the fields a detail page draws.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieDetails {
    #[serde(default, rename = "id", deserialize_with = "nullable")]
    pub tmdb_id: i64,
    #[serde(default, deserialize_with = "nullable")]
    pub title: String,
    #[serde(default, deserialize_with = "nullable")]
    pub overview: String,
    #[serde(default, deserialize_with = "nullable")]
    pub tagline: String,
    #[serde(default)]
    pub poster_path: Option<String>,
    #[serde(default)]
    pub backdrop_path: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub release_date: String,
    /// Minutes.
    #[serde(default)]
    pub runtime: Option<i64>,
    #[serde(default, deserialize_with = "nullable")]
    pub vote_average: f64,
    #[serde(default, deserialize_with = "nullable")]
    pub genres: Vec<Genre>,
    #[serde(default)]
    pub media_info: Option<MediaInfo>,
    #[serde(default, deserialize_with = "nullable")]
    pub watch_providers: Vec<WatchProviders>,
}

/// A season of a series (`Season`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Season {
    #[serde(default, deserialize_with = "nullable")]
    pub season_number: i64,
    #[serde(default, deserialize_with = "nullable")]
    pub name: String,
    #[serde(default, deserialize_with = "nullable")]
    pub episode_count: i64,
    #[serde(default)]
    pub air_date: Option<String>,
    #[serde(default)]
    pub poster_path: Option<String>,
}

/// `GET /api/v1/tv/{id}` (`TvDetails`), the fields a detail page and a season picker draw.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesDetails {
    #[serde(default, rename = "id", deserialize_with = "nullable")]
    pub tmdb_id: i64,
    #[serde(default, deserialize_with = "nullable")]
    pub name: String,
    #[serde(default, deserialize_with = "nullable")]
    pub overview: String,
    #[serde(default, deserialize_with = "nullable")]
    pub tagline: String,
    #[serde(default)]
    pub poster_path: Option<String>,
    #[serde(default)]
    pub backdrop_path: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub first_air_date: String,
    #[serde(default, deserialize_with = "nullable")]
    pub vote_average: f64,
    #[serde(default, deserialize_with = "nullable")]
    pub genres: Vec<Genre>,
    #[serde(default, deserialize_with = "nullable")]
    pub seasons: Vec<Season>,
    #[serde(default)]
    pub media_info: Option<MediaInfo>,
    #[serde(default, deserialize_with = "nullable")]
    pub watch_providers: Vec<WatchProviders>,
}

/// One streaming service TMDB lists for a title (`WatchProviderDetails`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchProvider {
    #[serde(default, deserialize_with = "nullable")]
    pub id: i64,
    #[serde(default, deserialize_with = "nullable")]
    pub name: String,
    #[serde(default, deserialize_with = "nullable")]
    pub display_priority: i64,
}

/// A title's services in one country (`WatchProviders`): by subscription and to buy.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchProviders {
    #[serde(default, rename = "iso_3166_1", deserialize_with = "nullable")]
    pub region: String,
    #[serde(default, deserialize_with = "nullable")]
    pub flatrate: Vec<WatchProvider>,
    #[serde(default, deserialize_with = "nullable")]
    pub buy: Vec<WatchProvider>,
}

/// The service names a title lists in `region` alone, `(subscription, buy)`, each in TMDB's display
/// order with no name twice: another country's services are never shown in its place.
pub fn providers_in(all: &[WatchProviders], region: &str) -> (Vec<String>, Vec<String>) {
    let names = |list: &[WatchProvider]| {
        let mut sorted: Vec<&WatchProvider> = list.iter().filter(|p| !p.name.trim().is_empty()).collect();
        sorted.sort_by_key(|p| p.display_priority);
        let mut out: Vec<String> = Vec::new();
        for p in sorted {
            if !out.iter().any(|n| n == p.name.trim()) {
                out.push(p.name.trim().to_owned());
            }
        }
        out
    };
    all.iter().find(|w| w.region.eq_ignore_ascii_case(region))
        .map_or_else(Default::default, |w| (names(&w.flatrate), names(&w.buy)))
}

/// One Discover card as a page draws it: its identity, label, artwork URL and Seerr's status.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub kind: MediaKind,
    pub tmdb_id: i64,
    pub title: String,
    /// The release (or first air) year, empty when Seerr has no date.
    pub year: String,
    pub poster: Option<String>,
    pub status: MediaStatus,
    /// The Jellyfin item, once Seerr has it in the library.
    pub jellyfin_id: Option<String>,
}

impl Card {
    /// The Jellyfin item to open instead of a Seerr page: Seerr has the title in the library.
    pub fn in_library(&self) -> Option<&str> {
        matches!(self.status, MediaStatus::Available | MediaStatus::PartiallyAvailable)
            .then_some(self.jellyfin_id.as_deref()).flatten().filter(|id| !id.is_empty())
    }
}

/// One season of a series as its request picker lists it, with Seerr's status for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SeasonRow {
    pub number: i64,
    pub name: String,
    pub episodes: i64,
    pub status: MediaStatus,
}

/// A title as the Seerr detail page draws it, movie or series.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Title {
    pub tmdb_id: i64,
    pub title: String,
    pub year: String,
    /// Minutes, a movie's.
    pub runtime: Option<i64>,
    /// A series' seasons, specials left out.
    pub seasons: Vec<SeasonRow>,
    pub genres: Vec<String>,
    pub overview: String,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub media: MediaInfo,
    pub watch_providers: Vec<WatchProviders>,
}

impl Title {
    /// Seerr's status for the title: a live request (pending or approved) reads as requested
    /// whatever the media record says yet.
    pub fn status(&self) -> MediaStatus {
        let live = self.media.requests.iter().any(|r| r.status.live());
        match self.media.status {
            MediaStatus::Unknown | MediaStatus::Deleted if live => MediaStatus::Pending,
            s => s,
        }
    }
}

impl MediaInfo {
    /// A season's status: the season's own, else the series' when it is in the library whole.
    pub fn season(&self, number: i64) -> MediaStatus {
        let own = self.seasons.iter().find(|s| s.season_number == number).map(|s| s.status);
        let requested = self.requests.iter()
            .filter(|r| r.status.live())
            .any(|r| r.seasons.iter().any(|s| s.season_number == number));
        match own {
            Some(s) if s != MediaStatus::Unknown => s,
            _ if requested => MediaStatus::Pending,
            _ if self.status == MediaStatus::Available => MediaStatus::Available,
            _ => MediaStatus::Unknown,
        }
    }
}

/// A request to create (`POST /api/v1/request`): a movie, or the chosen seasons of a series.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NewRequest {
    Movie { tmdb_id: i64 },
    Series { tmdb_id: i64, seasons: Vec<i64> },
}

/// The request body, exactly the fields the spec requires and the seasons a series names.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RequestBody {
    pub media_type: &'static str,
    pub media_id: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seasons: Option<Vec<i64>>,
}

impl NewRequest {
    pub(crate) fn body(&self) -> RequestBody {
        match self {
            NewRequest::Movie { tmdb_id } => RequestBody { media_type: "movie", media_id: *tmdb_id, seasons: None },
            NewRequest::Series { tmdb_id, seasons } => {
                RequestBody { media_type: "tv", media_id: *tmdb_id, seasons: Some(seasons.clone()) }
            }
        }
    }
}
