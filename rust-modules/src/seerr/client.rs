//! The Seerr operations, over the app's one request door ([`crate::http`]: libcurl with peer and
//! host verification for https, the plaintext socket for http, no redirect ever followed).
//!
//! Every call carries `X-Api-Key`; a call made for the viewer also carries `X-Api-User`, the
//! Seerr user whose `jellyfinUserId` is the signed-in Jellyfin user ([`Client::map_viewer`]).
//! Without one the client still reads (Discover can show) and refuses to create a request
//! ([`SeerrError::NoViewer`]). Before any byte leaves, the origin must be one the credential
//! policy lets a Jellyfin token reach (`catalog::grant`: TLS, a developer build, or a live
//! consented grant for exactly that plaintext origin); otherwise [`SeerrError::PlaintextRefused`]
//! and nothing is dialled. Blocking: call it from a worker.
use super::models::*;
use crate::catalog::{CredentialPolicy, Origin, Scheme};
use crate::http::Method;
use serde::de::DeserializeOwned;

/// TMDB's image host: where artwork comes from when the Seerr server does not proxy it.
pub const TMDB_IMAGES: &str = "https://image.tmdb.org";

/// TMDB's image sizes a card's poster and a page's backdrop are asked at.
const POSTER_SIZE: &str = "w342";
const BACKDROP_SIZE: &str = "w1280";

/// The year of a TMDB date (`2026-05-01`), empty without one.
fn year_of(date: &str) -> String {
    date.get(..4).filter(|y| y.bytes().all(|b| b.is_ascii_digit())).unwrap_or("").to_owned()
}

/// `/user` page size, and the most pages a viewer lookup reads (2000 users).
const USER_PAGE: i64 = 50;
const MAX_USER_PAGES: i64 = 40;

/// Why a Seerr call did not answer. Each is a line the Settings status can show
/// ([`SeerrError::message`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeerrError {
    /// Seerr is off, or has no address or key: nothing was dialled.
    NotConfigured,
    /// The address is not one this client can dial.
    InvalidUrl,
    /// The key would travel unencrypted to an origin no consent covers: nothing was sent.
    PlaintextRefused,
    /// Nothing answered, or the server's certificate did not verify.
    Unreachable,
    /// The server refused the API key (or the key cannot be one).
    BadKey,
    /// A 401 or 403 to a call the key is valid for: the user may not do this.
    Refused,
    NotFound,
    /// Any other HTTP status.
    Status(i32),
    /// Something answered, but not as Seerr.
    InvalidResponse,
    /// No Seerr user is linked to the signed-in Jellyfin user, so nothing can be requested.
    NoViewer,
    /// The item, or every season asked for, is already requested (Seerr's 409).
    AlreadyRequested,
    /// None of the seasons asked for can be requested: each is requested or in the library
    /// already (Seerr's 202, with no request made).
    NothingToRequest,
}

impl SeerrError {
    pub fn message(self) -> &'static str {
        use nj_platform::i18n::msg;
        match self {
            Self::NotConfigured => msg::settings_seerr_error_not_configured(),
            Self::InvalidUrl => msg::settings_seerr_error_invalid_url(),
            Self::PlaintextRefused => msg::settings_seerr_error_plaintext(),
            Self::Unreachable => msg::settings_seerr_error_unreachable(),
            Self::BadKey => msg::settings_seerr_error_bad_key(),
            Self::Refused => msg::settings_seerr_error_refused(),
            Self::NotFound | Self::Status(_) | Self::InvalidResponse => msg::settings_seerr_error_not_seerr(),
            Self::NoViewer => msg::settings_seerr_error_no_viewer(),
            Self::AlreadyRequested => msg::settings_seerr_error_already_requested(),
            Self::NothingToRequest => msg::settings_seerr_error_nothing_to_request(),
        }
    }

    /// The log's word for it: no address, no key, no user.
    pub fn code(self) -> &'static str {
        match self {
            Self::NotConfigured => "not-configured",
            Self::InvalidUrl => "invalid-url",
            Self::PlaintextRefused => "plaintext-refused",
            Self::Unreachable => "unreachable",
            Self::BadKey => "bad-key",
            Self::Refused => "refused",
            Self::NotFound => "not-found",
            Self::Status(_) => "status",
            Self::InvalidResponse => "invalid-response",
            Self::NoViewer => "no-viewer",
            Self::AlreadyRequested => "already-requested",
            Self::NothingToRequest => "nothing-to-request",
        }
    }
}

/// Where poster and backdrop URLs point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageSource {
    /// The Seerr server's own `/imageproxy/tmdb/` (its `cacheImages` setting is on).
    Seerr,
    /// TMDB's image host directly: one more network peer.
    #[default]
    Tmdb,
}

/// An API key: never printed, never logged. `None` for text that cannot be one (whitespace or a
/// control character would also break the header it rides in).
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    pub fn new(text: &str) -> Option<Self> {
        let t = text.trim();
        (!t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic())).then(|| Self(t.to_owned()))
    }
}

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

/// A server and its key, as Settings keeps them (`super::store::connection`).
#[derive(Clone, Debug)]
pub struct Connection {
    pub origin: Origin,
    pub key: ApiKey,
    /// The store's generation this was read at, so a late answer cannot describe a newer setup.
    pub(crate) generation: u64,
}

/// What Test connection shows: the server's version, who requests are made as, and where images
/// come from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Summary {
    pub version: String,
    /// The linked Seerr user's display name; `None` when no Seerr user is the Jellyfin user.
    pub viewer: Option<String>,
    pub images: ImageSource,
}

/// **A typed address read as Seerr's origin.** A written scheme and port are taken as written,
/// with the scheme's own port when none is (443, 80). With no scheme, a written port means plain
/// http (Seerr's own 5055 is), except 443; a bare host on this network is Seerr itself at
/// `http://host:5055`, and any other bare name is `https://name`. Seerr serves from the root of
/// its origin, so an address with a path is refused rather than guessed at.
pub fn parse_url(input: &str) -> Option<Origin> {
    let s = input.trim();
    let (scheme, rest) = match s.split_once("://") {
        Some((scheme, rest)) => match scheme.to_ascii_lowercase().as_str() {
            "http" => (Some(Scheme::Http), rest),
            "https" => (Some(Scheme::Https), rest),
            _ => return None,
        },
        None => (None, s),
    };
    let authority = rest.strip_suffix('/').unwrap_or(rest);
    if authority.is_empty() || authority.contains(['/', '?', '#', '@']) || authority.chars().any(char::is_whitespace) {
        return None;
    }
    let (host, port) = split_host_port(authority)?;
    if host.is_empty() {
        return None;
    }
    let (scheme, port) = match (scheme, port) {
        (Some(scheme), Some(port)) => (scheme, port),
        (Some(Scheme::Https), None) => (Scheme::Https, 443),
        (Some(Scheme::Http), None) => (Scheme::Http, 80),
        (None, Some(443)) => (Scheme::Https, 443),
        (None, Some(port)) => (Scheme::Http, port),
        (None, None) if looks_local(host) => (Scheme::Http, 5055),
        (None, None) => (Scheme::Https, 443),
    };
    Some(Origin::new(scheme, host, port))
}

/// `host[:port]`, a v6 literal bracketed. `None` for a written port that is not dialable.
fn split_host_port(authority: &str) -> Option<(&str, Option<i32>)> {
    let port = |p: &str| p.parse::<i32>().ok().filter(|p| (1..=65535).contains(p));
    if let Some(rest) = authority.strip_prefix('[') {
        let (host, after) = rest.split_once(']')?;
        return match after.strip_prefix(':') {
            Some(p) => Some((host, Some(port(p)?))),
            None if after.is_empty() => Some((host, None)),
            None => None,
        };
    }
    match authority.matches(':').count() {
        0 => Some((authority, None)),
        1 => {
            let (host, p) = authority.split_once(':')?;
            Some((host, Some(port(p)?)))
        }
        _ => Some((authority, None)),
    }
}

/// An IP literal, `localhost`, a dotless name or a `.local`/`.lan`/`.home`/`.internal` name.
fn looks_local(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    h.parse::<std::net::IpAddr>().is_ok()
        || !h.contains('.')
        || [".local", ".lan", ".home", ".internal"].iter().any(|s| h.ends_with(s))
}

/// A status and body, or `None` when nothing answered.
pub(crate) type Answer = Option<(i32, Vec<u8>)>;

/// The wire. [`Http`] is the app's request door; a test hands in a fake.
pub(crate) trait Transport {
    fn send(&self, origin: &Origin, method: Method, path: &str, headers: &[&str], body: Option<&[u8]>) -> Answer;
}

/// [`crate::http`]: the API deadlines for a read, the bulk policy for a write with a body.
pub(crate) struct Http;

impl Transport for Http {
    fn send(&self, origin: &Origin, method: Method, path: &str, headers: &[&str], body: Option<&[u8]>) -> Answer {
        let reply = match body {
            Some(body) => crate::http::request_with_body(origin, path, method, headers, body, None),
            None => crate::http::request(origin, path, method, headers, None),
        }?;
        Some((reply.status, reply.body))
    }
}

/// The five Discover lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiscoverList {
    Trending,
    PopularMovies,
    PopularSeries,
    UpcomingMovies,
    UpcomingSeries,
}

impl DiscoverList {
    /// The Discover page's rows, in Litefin's order (`pages/discover/DiscoverRowSet.js`).
    pub const ROWS: [Self; 5] = [Self::Trending, Self::PopularMovies, Self::UpcomingMovies, Self::PopularSeries, Self::UpcomingSeries];

    fn path(self) -> &'static str {
        match self {
            Self::Trending => "/api/v1/discover/trending",
            Self::PopularMovies => "/api/v1/discover/movies",
            Self::PopularSeries => "/api/v1/discover/tv",
            Self::UpcomingMovies => "/api/v1/discover/movies/upcoming",
            Self::UpcomingSeries => "/api/v1/discover/tv/upcoming",
        }
    }

    /// The kind every row of a one-kind list is.
    fn kind(self) -> Option<MediaKind> {
        match self {
            Self::Trending => None,
            Self::PopularMovies | Self::UpcomingMovies => Some(MediaKind::Movie),
            Self::PopularSeries | Self::UpcomingSeries => Some(MediaKind::Series),
        }
    }
}

/// A Seerr server, its key, and once [`Client::open`]ed, who it acts for and where its images
/// come from.
pub struct Client<T: Transport = Http> {
    origin: Origin,
    key: ApiKey,
    policy: CredentialPolicy,
    transport: T,
    viewer: Option<User>,
    images: ImageSource,
}

impl Client<Http> {
    /// Check the server, the key and the viewer once (see [`Client::opened`]) and keep the answer.
    pub fn open(conn: &Connection, jellyfin_user: Option<&str>) -> Result<(Self, Summary), SeerrError> {
        Self::with(conn, Http, CredentialPolicy::build()).opened(jellyfin_user)
    }
}

impl<T: Transport> Client<T> {
    pub(crate) fn with(conn: &Connection, transport: T, policy: CredentialPolicy) -> Self {
        Self { origin: conn.origin.clone(), key: conn.key.clone(), policy, transport, viewer: None, images: ImageSource::Tmdb }
    }

    /// **The connection check**: the server answers as Seerr (`/status`), takes the key
    /// (`/auth/me`), says whether it proxies images (`/settings/public`, probed once here) and,
    /// for a signed-in Jellyfin user, which Seerr user is them. A probe that does not answer fails
    /// the check rather than guess: TMDB direct is an extra network peer, chosen only when the
    /// server says it does not proxy.
    pub(crate) fn opened(mut self, jellyfin_user: Option<&str>) -> Result<(Self, Summary), SeerrError> {
        let status = self.status()?;
        if status.version.is_empty() {
            return Err(SeerrError::InvalidResponse);
        }
        match self.whoami() {
            Err(SeerrError::Refused) => return Err(SeerrError::BadKey),
            Err(e) => return Err(e),
            Ok(_) => {}
        }
        let public: PublicSettings = self.get("/api/v1/settings/public", false)?;
        self.images = if public.cache_images { ImageSource::Seerr } else { ImageSource::Tmdb };
        self.viewer = match jellyfin_user {
            Some(id) => self.map_viewer(id)?,
            None => None,
        };
        let summary = Summary { version: status.version, viewer: self.viewer.as_ref().map(|u| u.display_name.clone()), images: self.images };
        Ok((self, summary))
    }

    pub fn viewer(&self) -> Option<&User> {
        self.viewer.as_ref()
    }

    pub fn images(&self) -> ImageSource {
        self.images
    }

    /// `GET /api/v1/status` (public).
    pub fn status(&self) -> Result<Status, SeerrError> {
        self.get("/api/v1/status", false)
    }

    /// `GET /api/v1/auth/me`: who the key acts as (the viewer once one is mapped).
    pub fn whoami(&self) -> Result<User, SeerrError> {
        self.get("/api/v1/auth/me", true)
    }

    /// **The Seerr user who is the Jellyfin user `jellyfin_user_id`**, paging `GET /api/v1/user`
    /// until one's `jellyfinUserId` matches (ids compared as Jellyfin GUIDs: case and dashes do
    /// not matter). `None` when nobody is.
    pub fn map_viewer(&self, jellyfin_user_id: &str) -> Result<Option<User>, SeerrError> {
        let want = crate::jf::ids::normalize(jellyfin_user_id);
        if want.is_empty() {
            return Ok(None);
        }
        for n in 0..MAX_USER_PAGES {
            let page: UserPage = self.get(&format!("/api/v1/user?take={USER_PAGE}&skip={}", n * USER_PAGE), false)?;
            if let Some(user) = page.results.iter()
                .find(|u| u.jellyfin_user_id.as_deref().is_some_and(|id| crate::jf::ids::normalize(id) == want)) {
                return Ok(Some(user.clone()));
            }
            if page.results.is_empty() || (n + 1) * USER_PAGE >= page.page_info.results {
                break;
            }
        }
        Ok(None)
    }

    /// One page (from 1) of a Discover list.
    pub fn discover(&self, list: DiscoverList, page: u32) -> Result<DiscoverPage, SeerrError> {
        let dto: PageDto = self.get(&format!("{}?page={}", list.path(), page.max(1)), true)?;
        Ok(dto.page(list.kind()))
    }

    /// The first page of Seerr's recommendations for a title (`/movie/{id}/recommendations`,
    /// `/tv/{id}/recommendations`), as the viewer.
    pub fn recommendations(&self, kind: MediaKind, tmdb_id: i64) -> Result<DiscoverPage, SeerrError> {
        let dto: PageDto = self.get(&format!("/api/v1/{}/{tmdb_id}/recommendations?page=1", kind.wire()), true)?;
        Ok(dto.page(Some(kind)))
    }

    /// A Discover row as a page draws it: the poster at the card's size, through [`Self::image_url`].
    pub fn card(&self, item: &DiscoverItem) -> Card {
        let info = item.media_info.as_ref();
        Card {
            kind: item.kind,
            tmdb_id: item.tmdb_id,
            title: item.title.clone(),
            year: year_of(&item.date),
            poster: item.poster_path.as_deref().and_then(|p| self.image_url(p, POSTER_SIZE)),
            status: info.map(|i| i.status).unwrap_or_default(),
            jellyfin_id: info.and_then(|i| i.jellyfin_media_id.clone()),
        }
    }

    /// A movie or a series as the Seerr detail page draws it, with its status and the requests it
    /// has (`GET /api/v1/movie/{id}` or `/tv/{id}`).
    pub fn title(&self, kind: MediaKind, tmdb_id: i64) -> Result<Title, SeerrError> {
        let image = |p: &Option<String>, size| p.as_deref().and_then(|p| self.image_url(p, size));
        let genres = |g: &[Genre]| g.iter().map(|g| g.name.clone()).filter(|n| !n.is_empty()).collect();
        Ok(match kind {
            MediaKind::Movie => {
                let m = self.movie(tmdb_id)?;
                Title { tmdb_id, year: year_of(&m.release_date), runtime: m.runtime.filter(|r| *r > 0), seasons: Vec::new(),
                    genres: genres(&m.genres), poster: image(&m.poster_path, POSTER_SIZE), backdrop: image(&m.backdrop_path, BACKDROP_SIZE),
                    media: m.media_info.unwrap_or_default(), watch_providers: m.watch_providers, title: m.title, overview: m.overview }
            }
            MediaKind::Series => {
                let s = self.series(tmdb_id)?;
                let media = s.media_info.unwrap_or_default();
                let seasons = s.seasons.iter().filter(|x| x.season_number > 0).map(|x| SeasonRow { number: x.season_number,
                    name: x.name.clone(), episodes: x.episode_count, status: media.season(x.season_number) }).collect();
                Title { tmdb_id, year: year_of(&s.first_air_date), runtime: None, seasons, genres: genres(&s.genres),
                    poster: image(&s.poster_path, POSTER_SIZE), backdrop: image(&s.backdrop_path, BACKDROP_SIZE), media,
                    watch_providers: s.watch_providers, title: s.name, overview: s.overview }
            }
        })
    }

    /// `GET /api/v1/movie/{id}`.
    pub fn movie(&self, tmdb_id: i64) -> Result<MovieDetails, SeerrError> {
        self.get(&format!("/api/v1/movie/{tmdb_id}"), true)
    }

    /// `GET /api/v1/tv/{id}`, seasons and all.
    pub fn series(&self, tmdb_id: i64) -> Result<SeriesDetails, SeerrError> {
        self.get(&format!("/api/v1/tv/{tmdb_id}"), true)
    }

    /// What Seerr knows of the item now: its status, its requests and its Jellyfin id. An item
    /// Seerr has never tracked is [`MediaStatus::Unknown`] with nothing requested.
    pub fn request_status(&self, kind: MediaKind, tmdb_id: i64) -> Result<MediaInfo, SeerrError> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct WithMedia {
            #[serde(default)]
            media_info: Option<MediaInfo>,
        }
        let path = match kind {
            MediaKind::Movie => format!("/api/v1/movie/{tmdb_id}"),
            MediaKind::Series => format!("/api/v1/tv/{tmdb_id}"),
        };
        Ok(self.get::<WithMedia>(&path, true)?.media_info.unwrap_or_default())
    }

    /// `POST /api/v1/request` as the viewer: a movie, or the chosen seasons of a series. Refused,
    /// with nothing sent, while no Seerr user is the Jellyfin user. Only a 201 made a request
    /// (`server/routes/request.ts`): a 202 is Seerr's "no seasons available" and a 409 a
    /// duplicate, both with nothing filed.
    pub fn request(&self, request: &NewRequest) -> Result<MediaRequest, SeerrError> {
        if self.viewer.is_none() {
            return Err(SeerrError::NoViewer);
        }
        let body = serde_json::to_vec(&request.body()).map_err(|_| SeerrError::InvalidResponse)?;
        match self.send(Method::Post, "/api/v1/request", Some(&body), true) {
            Ok((201, reply)) => serde_json::from_slice(&reply).map_err(|_| SeerrError::InvalidResponse),
            Ok((202, _)) => Err(SeerrError::NothingToRequest),
            Ok(_) => Err(SeerrError::InvalidResponse),
            Err(SeerrError::Status(409)) => Err(SeerrError::AlreadyRequested),
            Err(e) => Err(e),
        }
    }

    /// The URL of a TMDB image `path` (`/abc.jpg`) at `size` (`w500`, `original`): the server's
    /// proxy when it serves one, else TMDB's host. `None` for a path that is not a plain image
    /// path, so nothing a server returns can steer the URL elsewhere.
    pub fn image_url(&self, path: &str, size: &str) -> Option<String> {
        let plain = |s: &str| !s.is_empty() && s != "." && s != ".."
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'));
        let rest = path.strip_prefix('/')?;
        if !plain(size) || !rest.split('/').all(plain) {
            return None;
        }
        Some(match self.images {
            ImageSource::Seerr => format!("{}/imageproxy/tmdb/t/p/{size}/{rest}", self.origin.base()),
            ImageSource::Tmdb => format!("{TMDB_IMAGES}/t/p/{size}/{rest}"),
        })
    }

    fn get<D: DeserializeOwned>(&self, path: &str, as_viewer: bool) -> Result<D, SeerrError> {
        let (_, body) = self.send(Method::Get, path, None, as_viewer)?;
        serde_json::from_slice(&body).map_err(|_| SeerrError::InvalidResponse)
    }

    /// One call: the policy first, then the key (and the viewer, for a call made for them). A 2xx
    /// answers its status and body.
    fn send(&self, method: Method, path: &str, body: Option<&[u8]>, as_viewer: bool) -> Result<(i32, Vec<u8>), SeerrError> {
        if !crate::catalog::grant::allowed_under(self.policy, &self.origin) {
            return Err(SeerrError::PlaintextRefused);
        }
        let key = format!("X-Api-Key: {}", self.key.0);
        let user = self.viewer.as_ref().filter(|_| as_viewer).map(|u| format!("X-Api-User: {}", u.id));
        let mut headers = vec![crate::http::ACCEPT_JSON, key.as_str()];
        if let Some(user) = &user {
            headers.push(user);
        }
        if body.is_some() {
            headers.push("Content-Type: application/json");
        }
        match self.transport.send(&self.origin, method, path, &headers, body) {
            None => Err(SeerrError::Unreachable),
            Some((status @ 200..=299, body)) => Ok((status, body)),
            Some((401 | 403, _)) => Err(SeerrError::Refused),
            Some((404, _)) => Err(SeerrError::NotFound),
            Some((status, _)) => Err(SeerrError::Status(status)),
        }
    }
}

#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;
