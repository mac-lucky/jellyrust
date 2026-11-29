//! Every call against an in-process fake: the request (method, path, headers, body) and the parse.
use super::*;
use serde_json::{json, Value};
use std::cell::RefCell;

/// A placeholder, no credential.
const KEY: &str = "sample-seerr-key";
const JF_USER: &str = "5c0fe2b1a8d84b0e9f3a6c7d8e9f0a1b";

#[derive(Clone, Debug)]
struct Call {
    method: Method,
    path: String,
    headers: Vec<String>,
    body: Option<Value>,
}

impl Call {
    fn has(&self, header: &str) -> bool {
        self.headers.iter().any(|h| h == header)
    }
    fn names(&self, name: &str) -> bool {
        self.headers.iter().any(|h| h.split_once(':').is_some_and(|(n, _)| n.eq_ignore_ascii_case(name)))
    }
}

/// A Seerr server in a closure: answers by method and path, records every call.
struct Fake {
    calls: RefCell<Vec<Call>>,
    answer: Box<dyn Fn(Method, &str) -> Answer>,
}

impl Fake {
    fn new(answer: impl Fn(Method, &str) -> Answer + 'static) -> Self {
        Self { calls: RefCell::new(Vec::new()), answer: Box::new(answer) }
    }
    fn calls(&self) -> Vec<Call> {
        self.calls.borrow().clone()
    }
}

impl Transport for &Fake {
    fn send(&self, _origin: &Origin, method: Method, path: &str, headers: &[&str], body: Option<&[u8]>) -> Answer {
        self.calls.borrow_mut().push(Call {
            method,
            path: path.into(),
            headers: headers.iter().map(|h| h.to_string()).collect(),
            body: body.map(|b| serde_json::from_slice(b).unwrap()),
        });
        (self.answer)(method, path)
    }
}

fn ok(v: Value) -> Answer {
    Some((200, serde_json::to_vec(&v).unwrap()))
}

fn users(range: std::ops::Range<i64>, total: i64, linked: Option<(i64, &str)>) -> Value {
    let results: Vec<Value> = range.map(|i| match linked {
        Some((at, id)) if at == i => json!({"id": i, "displayName": "alex", "jellyfinUserId": id}),
        _ => json!({"id": i, "displayName": format!("user{i}"), "jellyfinUserId": format!("{:032x}", i)}),
    }).collect();
    json!({"pageInfo": {"pages": (total + 49) / 50, "pageSize": 50, "results": total, "page": 1}, "results": results})
}

/// The mock server: Seerr 2.7.3 with image caching on, and 60 users of whom #57 is the Jellyfin
/// user (dashed and upper-case, as a GUID may be written).
fn seerr(method: Method, path: &str) -> Answer {
    match (method, path) {
        (Method::Get, "/api/v1/status") => ok(json!({"version": "2.7.3", "commitTag": "v2.7.3"})),
        (Method::Get, "/api/v1/auth/me") => ok(json!({"id": 1, "displayName": "admin", "email": "admin@example.org"})),
        (Method::Get, "/api/v1/settings/public") => ok(json!({"initialized": true, "cacheImages": true})),
        (Method::Get, "/api/v1/user?take=50&skip=0") => ok(users(0..50, 60, None)),
        (Method::Get, "/api/v1/user?take=50&skip=50") => ok(users(50..60, 60, Some((57, "5C0FE2B1-A8D8-4B0E-9F3A-6C7D8E9F0A1B")))),
        (Method::Get, p) if p.starts_with("/api/v1/discover/trending?") => ok(json!({"page": 1, "totalPages": 3, "totalResults": 60,
            "results": [
                {"id": 603, "mediaType": "movie", "title": "The Matrix", "releaseDate": "1999-03-31", "posterPath": "/m.jpg",
                 "backdropPath": "/mb.jpg", "voteAverage": 8.2, "mediaInfo": {"id": 9, "tmdbId": 603, "status": 5, "jellyfinMediaId": "abcd"}},
                {"id": 1399, "mediaType": "tv", "name": "Some Series", "firstAirDate": "2011-04-17", "posterPath": "/s.jpg"},
                {"id": 31, "mediaType": "person", "name": "Someone"}]})),
        (Method::Get, p) if p.starts_with("/api/v1/discover/") => ok(json!({"page": 2, "totalPages": 5, "totalResults": 100,
            "results": [{"id": 11, "title": "Listed", "name": "Listed"}]})),
        (Method::Get, "/api/v1/movie/603") => ok(json!({"id": 603, "title": "The Matrix", "overview": "o", "runtime": 136,
            "genres": [{"id": 28, "name": "Action"}], "posterPath": "/m.jpg",
            "mediaInfo": {"id": 9, "tmdbId": 603, "status": 5, "jellyfinMediaId": "abcd",
                "requests": [{"id": 4, "status": 2, "requestedBy": {"id": 57, "displayName": "alex"}}]}})),
        (Method::Get, "/api/v1/tv/1399") => ok(json!({"id": 1399, "name": "Some Series", "seasons": [
                {"seasonNumber": 1, "name": "Season 1", "episodeCount": 10},
                {"seasonNumber": 2, "name": "Season 2", "episodeCount": 8}],
            "mediaInfo": {"id": 10, "tmdbId": 1399, "status": 4, "seasons": [{"seasonNumber": 1, "status": 5}]}})),
        (Method::Get, "/api/v1/movie/1") => ok(json!({"id": 1, "title": "Untracked"})),
        (Method::Get, "/api/v1/movie/603/recommendations?page=1") => ok(json!({"page": 1, "totalPages": 1, "totalResults": 2,
            "results": [{"id": 604, "title": "Reloaded", "releaseDate": "2003-05-15", "posterPath": "/r.jpg",
                         "mediaInfo": {"status": 3}},
                        {"id": 605, "title": "Revolutions", "releaseDate": null}]})),
        (Method::Get, "/api/v1/tv/1399/recommendations?page=1") => ok(json!({"page": 1, "totalPages": 1, "totalResults": 1,
            "results": [{"id": 1400, "name": "Another"}]})),
        (Method::Get, "/api/v1/movie/700") => ok(json!({"id": 700, "title": "Watchable", "releaseDate": "2020-01-02", "runtime": 0,
            "watchProviders": [{"iso_3166_1": "US", "flatrate": [{"id": 8, "name": "sstream", "displayPriority": 1}], "buy": null},
                               {"iso_3166_1": "PL", "flatrate": [], "buy": [{"id": 9, "name": "sbuy", "displayPriority": 2}]}]})),
        (Method::Post, "/api/v1/request") => Some((201, serde_json::to_vec(&json!({"id": 77, "status": 1, "is4k": false})).unwrap())),
        _ => Some((404, Vec::new())),
    }
}

fn conn(base: &str) -> Connection {
    Connection { origin: Origin::parse(base).unwrap(), key: ApiKey::new(KEY).unwrap(), generation: 0 }
}

fn client(fake: &Fake) -> Client<&Fake> {
    Client::with(&conn("https://seerr.example.org:443"), fake, CredentialPolicy::HttpsOnly)
}

fn opened(fake: &Fake) -> Client<&Fake> {
    let (c, _) = client(fake).opened(Some(JF_USER)).expect("opens");
    fake.calls.borrow_mut().clear();
    c
}

const API_KEY: &str = "X-Api-Key: sample-seerr-key";

#[test]
fn status_and_whoami_carry_the_key_and_parse() {
    let fake = Fake::new(seerr);
    let c = client(&fake);
    assert_eq!(c.status().unwrap().version, "2.7.3");
    assert_eq!(c.whoami().unwrap(), User { id: 1, display_name: "admin".into(), jellyfin_user_id: None });
    let calls = fake.calls();
    assert_eq!(calls.iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), ["/api/v1/status", "/api/v1/auth/me"]);
    for call in &calls {
        assert_eq!(call.method, Method::Get);
        assert!(call.has(API_KEY) && call.has("Accept: application/json"), "{call:?}");
        assert!(!call.names("X-Api-User"), "nobody is mapped yet: {call:?}");
    }
}

/// **Open is the connection check**: status, the key, the image probe and the viewer, once.
#[test]
fn open_checks_the_server_the_key_the_images_and_the_viewer() {
    let fake = Fake::new(seerr);
    let (c, summary) = client(&fake).opened(Some(JF_USER)).unwrap();
    assert_eq!(summary, Summary { version: "2.7.3".into(), viewer: Some("alex".into()), images: ImageSource::Seerr });
    assert_eq!(c.viewer().map(|u| u.id), Some(57));
    let paths: Vec<String> = fake.calls().into_iter().map(|c| c.path).collect();
    assert_eq!(paths, ["/api/v1/status", "/api/v1/auth/me", "/api/v1/settings/public",
        "/api/v1/user?take=50&skip=0", "/api/v1/user?take=50&skip=50"]);
    assert!(fake.calls().iter().all(|c| c.has(API_KEY)), "X-Api-Key on every call");
    // and from then on the calls made for the viewer say who they are
    fake.calls.borrow_mut().clear();
    c.whoami().unwrap();
    c.discover(DiscoverList::Trending, 1).unwrap();
    assert!(fake.calls().iter().all(|c| c.has("X-Api-User: 57") && c.has(API_KEY)), "{:?}", fake.calls());
}

#[test]
fn open_without_a_jellyfin_user_maps_nobody_and_still_reads() {
    let fake = Fake::new(seerr);
    let (c, summary) = client(&fake).opened(None).unwrap();
    assert_eq!(summary.viewer, None);
    assert!(!fake.calls().iter().any(|c| c.path.starts_with("/api/v1/user")), "no user list without a Jellyfin user");
    assert_eq!(c.discover(DiscoverList::PopularMovies, 1).unwrap().items.len(), 1, "Discover still reads");
}

#[test]
fn a_refused_key_is_bad_key_and_a_dead_server_is_unreachable() {
    let fake = Fake::new(|m, p| if p == "/api/v1/auth/me" { Some((403, br#"{"status":403}"#.to_vec())) } else { seerr(m, p) });
    assert_eq!(client(&fake).opened(Some(JF_USER)).err(), Some(SeerrError::BadKey));
    assert_eq!(fake.calls().len(), 2, "nothing after the refusal");
    let fake = Fake::new(|_, _| None);
    assert_eq!(client(&fake).opened(None).err(), Some(SeerrError::Unreachable));
    let fake = Fake::new(|_, _| Some((200, b"<html>not seerr</html>".to_vec())));
    assert_eq!(client(&fake).opened(None).err(), Some(SeerrError::InvalidResponse));
    let fake = Fake::new(|_, _| Some((500, Vec::new())));
    assert_eq!(client(&fake).status().err(), Some(SeerrError::Status(500)));
}

/// The image probe not answering fails the check: it never falls back to TMDB direct, an extra
/// network peer, for a server that may well proxy its images.
#[test]
fn an_image_probe_that_fails_fails_the_check() {
    for (answer, want) in [(Some((502, Vec::new())), SeerrError::Status(502)), (None, SeerrError::Unreachable),
        (Some((200, b"<html>".to_vec())), SeerrError::InvalidResponse)] {
        let fake = Fake::new(move |m, p| if p == "/api/v1/settings/public" { answer.clone() } else { seerr(m, p) });
        assert_eq!(client(&fake).opened(None).err(), Some(want));
    }
}

/// TMDB passes `null` through for an undated or untold field; the answer still parses.
#[test]
fn a_null_field_costs_that_field_not_the_answer() {
    let fake = Fake::new(|_, p| match p {
        "/api/v1/tv/7" => ok(json!({"id": 7, "name": "Undated", "firstAirDate": null, "tagline": null, "overview": null,
            "voteAverage": null, "genres": null, "seasons": [{"seasonNumber": 1, "name": null, "episodeCount": null, "airDate": null}],
            "mediaInfo": {"id": 3, "tmdbId": 7, "status": null, "requests": null, "seasons": null}})),
        "/api/v1/movie/8" => ok(json!({"id": 8, "title": null, "releaseDate": null, "runtime": null})),
        _ => Some((404, Vec::new())),
    });
    let c = client(&fake);
    let s = c.series(7).unwrap();
    assert_eq!((s.name.as_str(), s.first_air_date.as_str(), s.tagline.as_str()), ("Undated", "", ""));
    assert_eq!((s.seasons[0].season_number, s.seasons[0].episode_count), (1, 0));
    assert_eq!(s.media_info.unwrap().status, MediaStatus::Unknown);
    let m = c.movie(8).unwrap();
    assert_eq!((m.tmdb_id, m.title.as_str(), m.release_date.as_str(), m.runtime), (8, "", "", None));
}

#[test]
fn images_come_from_tmdb_when_the_server_does_not_proxy_them() {
    let fake = Fake::new(|m, p| if p == "/api/v1/settings/public" { ok(json!({"cacheImages": false})) } else { seerr(m, p) });
    let (c, summary) = client(&fake).opened(None).unwrap();
    assert_eq!(summary.images, ImageSource::Tmdb);
    assert_eq!(c.image_url("/m.jpg", "w500").as_deref(), Some("https://image.tmdb.org/t/p/w500/m.jpg"));
    let fake = Fake::new(seerr);
    let (c, _) = client(&fake).opened(None).unwrap();
    assert_eq!(c.image_url("/m.jpg", "w500").as_deref(), Some("https://seerr.example.org:443/imageproxy/tmdb/t/p/w500/m.jpg"));
    for bad in ["m.jpg", "/../x", "//evil.example/x", "/a?b", ""] {
        assert_eq!(c.image_url(bad, "w500"), None, "{bad:?}");
    }
    assert_eq!(c.image_url("/m.jpg", "../w500"), None);
}

/// The viewer is the Seerr user whose `jellyfinUserId` is the Jellyfin user: found on the
/// second page, matched however the GUID is written; nobody when no user is them, and the walk
/// stops at the last page.
#[test]
fn the_viewer_is_found_across_pages_or_is_nobody() {
    let fake = Fake::new(seerr);
    let c = client(&fake);
    assert_eq!(c.map_viewer(JF_USER).unwrap().map(|u| (u.id, u.display_name)), Some((57, "alex".into())));
    fake.calls.borrow_mut().clear();
    assert_eq!(c.map_viewer("ffffffffffffffffffffffffffffffff").unwrap(), None);
    assert_eq!(fake.calls().len(), 2, "both pages read, then stopped: {:?}", fake.calls());
    assert!(fake.calls().iter().all(|c| !c.names("X-Api-User")), "the list is not read as anyone");
    let fake = Fake::new(|_, _| ok(json!({"pageInfo": {"pages": 0, "results": 0}, "results": []})));
    assert_eq!(client(&fake).map_viewer(JF_USER).unwrap(), None);
    assert_eq!(fake.calls().len(), 1);
    assert_eq!(client(&fake).map_viewer("").unwrap(), None);
}

#[test]
fn discover_lists_reach_their_paths_and_parse_both_kinds() {
    let fake = Fake::new(seerr);
    let c = opened(&fake);
    let page = c.discover(DiscoverList::Trending, 1).unwrap();
    assert_eq!((page.page, page.total_pages, page.total_results), (1, 3, 60));
    assert_eq!(page.items.len(), 2, "the person is left out");
    let movie = &page.items[0];
    assert_eq!((movie.kind, movie.tmdb_id, movie.title.as_str(), movie.date.as_str()), (MediaKind::Movie, 603, "The Matrix", "1999-03-31"));
    assert_eq!((movie.poster_path.as_deref(), movie.backdrop_path.as_deref()), (Some("/m.jpg"), Some("/mb.jpg")));
    let info = movie.media_info.as_ref().unwrap();
    assert_eq!((info.status, info.jellyfin_media_id.as_deref()), (MediaStatus::Available, Some("abcd")));
    let series = &page.items[1];
    assert_eq!((series.kind, series.title.as_str(), series.date.as_str()), (MediaKind::Series, "Some Series", "2011-04-17"));
    for (list, path, kind) in [
        (DiscoverList::PopularMovies, "/api/v1/discover/movies?page=2", MediaKind::Movie),
        (DiscoverList::PopularSeries, "/api/v1/discover/tv?page=2", MediaKind::Series),
        (DiscoverList::UpcomingMovies, "/api/v1/discover/movies/upcoming?page=2", MediaKind::Movie),
        (DiscoverList::UpcomingSeries, "/api/v1/discover/tv/upcoming?page=2", MediaKind::Series),
    ] {
        fake.calls.borrow_mut().clear();
        let page = c.discover(list, 2).unwrap();
        assert_eq!(fake.calls()[0].path, path);
        assert_eq!(page.items[0].kind, kind, "{list:?}: a one-kind list's rows are that kind");
    }
    assert_eq!(page.page, 1);
}

#[test]
fn movie_and_series_details_parse_seasons_and_library_status() {
    let fake = Fake::new(seerr);
    let c = opened(&fake);
    let m = c.movie(603).unwrap();
    assert_eq!((m.tmdb_id, m.title.as_str(), m.runtime, m.genres[0].name.as_str()), (603, "The Matrix", Some(136), "Action"));
    let info = m.media_info.unwrap();
    assert_eq!((info.status, info.jellyfin_media_id.as_deref()), (MediaStatus::Available, Some("abcd")));
    assert_eq!(info.requests[0].status, RequestStatus::Approved);
    let s = c.series(1399).unwrap();
    assert_eq!(s.seasons.iter().map(|s| (s.season_number, s.episode_count)).collect::<Vec<_>>(), [(1, 10), (2, 8)]);
    assert_eq!(s.media_info.unwrap().seasons, [SeasonStatus { season_number: 1, status: MediaStatus::Available }]);
    assert_eq!(fake.calls().iter().map(|c| c.path.as_str()).collect::<Vec<_>>(), ["/api/v1/movie/603", "/api/v1/tv/1399"]);
    assert!(fake.calls().iter().all(|c| c.has("X-Api-User: 57")));
}

#[test]
fn request_status_is_the_items_media_info_or_unknown() {
    let fake = Fake::new(seerr);
    let c = opened(&fake);
    let movie = c.request_status(MediaKind::Movie, 603).unwrap();
    assert_eq!((movie.status, movie.requests.len()), (MediaStatus::Available, 1));
    assert_eq!(c.request_status(MediaKind::Series, 1399).unwrap().status, MediaStatus::PartiallyAvailable);
    assert_eq!(c.request_status(MediaKind::Movie, 1).unwrap(), MediaInfo::default(), "never tracked: nothing requested");
    assert_eq!(c.request_status(MediaKind::Movie, 2).err(), Some(SeerrError::NotFound));
}

/// The body is the spec's: a movie by its TMDB id, a series with the chosen seasons, sent as
/// the viewer.
#[test]
fn a_request_sends_the_movie_or_the_chosen_seasons_as_the_viewer() {
    let fake = Fake::new(seerr);
    let c = opened(&fake);
    assert_eq!(c.request(&NewRequest::Movie { tmdb_id: 603 }).unwrap().id, 77);
    c.request(&NewRequest::Series { tmdb_id: 1399, seasons: vec![1, 2] }).unwrap();
    let calls = fake.calls();
    assert_eq!(calls[0].body, Some(json!({"mediaType": "movie", "mediaId": 603})));
    assert_eq!(calls[1].body, Some(json!({"mediaType": "tv", "mediaId": 1399, "seasons": [1, 2]})));
    for call in &calls {
        assert_eq!((call.method, call.path.as_str()), (Method::Post, "/api/v1/request"));
        assert!(call.has(API_KEY) && call.has("X-Api-User: 57") && call.has("Content-Type: application/json"), "{call:?}");
    }
}

/// Only a 201 filed a request: Seerr's 202 (every season asked for is requested or available)
/// and its 409 (a duplicate) are their own reasons, never a request that was made.
#[test]
fn a_request_seerr_did_not_file_is_a_typed_reason() {
    for (status, body, want) in [
        (202, &br#"{"message":"No seasons available to request"}"#[..], SeerrError::NothingToRequest),
        (409, &br#"{"message":"Request for this media already exists."}"#[..], SeerrError::AlreadyRequested),
        (403, &br#"{"message":"Quota exceeded."}"#[..], SeerrError::Refused),
        (200, &br#"{"id":5}"#[..], SeerrError::InvalidResponse),
    ] {
        let fake = Fake::new(move |m, p| if m == Method::Post { Some((status, body.to_vec())) } else { seerr(m, p) });
        let c = opened(&fake);
        assert_eq!(c.request(&NewRequest::Series { tmdb_id: 1399, seasons: vec![1] }).err(), Some(want), "{status}");
    }
}

#[test]
fn without_a_viewer_a_request_is_refused_and_nothing_is_sent() {
    let fake = Fake::new(|m, p| if p.starts_with("/api/v1/user") { ok(users(0..3, 3, None)) } else { seerr(m, p) });
    let (c, summary) = client(&fake).opened(Some(JF_USER)).unwrap();
    assert_eq!(summary.viewer, None);
    fake.calls.borrow_mut().clear();
    assert_eq!(c.request(&NewRequest::Movie { tmdb_id: 603 }).err(), Some(SeerrError::NoViewer));
    assert!(fake.calls().is_empty(), "nothing sent");
    assert!(c.discover(DiscoverList::Trending, 1).is_ok(), "but it still reads");
}

/// A plaintext origin carries the key only where the consent policy would let a Jellyfin token
/// go: a store build refuses before anything is sent, TLS always passes, a developer build passes.
#[test]
fn the_key_never_travels_unencrypted_without_consent() {
    let fake = Fake::new(seerr);
    let plain = Client::with(&conn("http://192.168.1.5:5055"), &fake, CredentialPolicy::HttpsOnly);
    assert_eq!(plain.opened(None).err(), Some(SeerrError::PlaintextRefused));
    assert!(fake.calls().is_empty(), "nothing was sent");
    assert!(client(&fake).status().is_ok(), "https passes");
    let dev = Client::with(&conn("http://192.168.1.5:5055"), &fake, CredentialPolicy::AllowPlaintext);
    assert!(dev.status().is_ok(), "a developer build allows plaintext, as for Jellyfin");
}

/// A live consent for exactly this plaintext origin (a Jellyfin grant: `grant::allowed_under`'s
/// grant half) lets the key travel there, and to no other port or host of it.
#[test]
fn a_consented_plaintext_origin_admits_the_key_and_only_that_origin() {
    let _g = nj_base::testlock::serial();
    crate::catalog::grant::reset_for_test();
    let granted = Origin::parse("http://192.168.1.5:5055").unwrap();
    crate::catalog::grant::mint_jellyfin(crate::catalog::grant::scope(), "abc", &granted).unwrap();
    let fake = Fake::new(seerr);
    let at = |base: &str| Client::with(&conn(base), &fake, CredentialPolicy::HttpsOnly).status().err();
    assert_eq!(at("http://192.168.1.5:5055"), None, "the consented origin");
    assert_eq!(at("http://192.168.1.5:5056"), Some(SeerrError::PlaintextRefused), "another port");
    assert_eq!(at("http://192.168.1.6:5055"), Some(SeerrError::PlaintextRefused), "another host");
    assert_eq!(fake.calls().len(), 1, "only the consented origin was dialled");
    crate::catalog::grant::reset_for_test();
}

/// **A Seerr on a bare LAN host works once the person allows it, and only then.** The bare host is
/// `http://host:5055`; under the store's rule its key is refused before anything is dialled until
/// the page's answer for that exact address is kept (`Stored::plaintext`), whose grant the
/// connection mints, after a sign-in too; a changed address revokes it and is asked again.
#[test]
fn a_bare_lan_seerr_takes_the_key_once_its_address_is_allowed() {
    use super::super::store::{self, Stored};
    let _g = nj_base::testlock::serial();
    let _t = crate::catalog::session::TempSession::new("seerr-plaintext-consent");
    crate::catalog::grant::reset_for_test();
    let fake = Fake::new(seerr);
    let bare = Stored { enabled: true, url: "192.168.1.5".into(), api_key: KEY.into(), ..Default::default() };
    store::set(bare.clone());
    let open = |fake: &Fake| Client::with(&store::connection().unwrap(), fake, CredentialPolicy::HttpsOnly).opened(None).err();
    let origin = store::connection().unwrap().origin;
    assert_eq!(origin.base(), "http://192.168.1.5:5055");
    assert_eq!(store::asks_consent(&bare, CredentialPolicy::HttpsOnly), Some(origin.clone()), "the page asks");
    assert_eq!(store::asks_consent(&bare, CredentialPolicy::AllowPlaintext), None, "a developer build sends it anyway");
    assert_eq!(open(&fake), Some(SeerrError::PlaintextRefused));
    assert!(fake.calls().is_empty(), "nothing was sent without the answer");
    let allowed = Stored { plaintext: origin.base(), ..bare.clone() };
    assert_eq!(store::asks_consent(&allowed, CredentialPolicy::HttpsOnly), None, "asked once");
    store::set(allowed.clone());
    assert_eq!(open(&fake), None, "allowed: the check goes through");
    assert!(!fake.calls().is_empty() && fake.calls().iter().all(|c| c.has(API_KEY)));
    crate::catalog::grant::identity_changed();
    assert_eq!(open(&fake), None, "a sign-in moved the generations: the kept answer mints it again");
    store::set(Stored { url: "192.168.1.6".into(), ..allowed });
    assert!(!crate::catalog::grant::allowed_under(CredentialPolicy::HttpsOnly, &origin), "a changed address revokes it");
    store::set(Stored::default());
    crate::catalog::grant::reset_for_test();
}

/// The key header is a credential at the request door too, so a plaintext send is refused there
/// even if a caller skipped the client's own check.
#[test]
fn the_request_door_counts_the_key_header_as_a_credential() {
    let origin = Origin::parse("http://192.168.1.5:5055").unwrap();
    assert!(!crate::http::credential_transport_allowed_by_policy(&origin, "/api/v1/status",
        &[crate::http::ACCEPT_JSON, API_KEY], CredentialPolicy::HttpsOnly));
    assert!(crate::http::credential_transport_allowed_by_policy(&origin, "/api/v1/status",
        &[crate::http::ACCEPT_JSON], CredentialPolicy::HttpsOnly), "without the key nothing is held back");
}

#[test]
fn a_typed_address_reads_as_seerrs_origin() {
    let base = |s: &str| parse_url(s).map(|o| o.base());
    assert_eq!(base("https://seerr.example.org").as_deref(), Some("https://seerr.example.org:443"));
    assert_eq!(base(" HTTPS://seerr.example.org:8443/ ").as_deref(), Some("https://seerr.example.org:8443"));
    assert_eq!(base("http://192.168.1.5").as_deref(), Some("http://192.168.1.5:80"));
    assert_eq!(base("192.168.1.5:5055").as_deref(), Some("http://192.168.1.5:5055"));
    assert_eq!(base("192.168.1.5").as_deref(), Some("http://192.168.1.5:5055"));
    assert_eq!(base("seerr.local").as_deref(), Some("http://seerr.local:5055"));
    assert_eq!(base("seerr.example.org").as_deref(), Some("https://seerr.example.org:443"));
    assert_eq!(base("seerr.example.org:443").as_deref(), Some("https://seerr.example.org:443"));
    assert_eq!(base("[fd00::5]:5055").as_deref(), Some("http://[fd00::5]:5055"));
    for bad in ["", "  ", "ftp://x", "https://", "https://seerr.example.org/seerr", "a b", "x:99999", "u@host"] {
        assert_eq!(parse_url(bad), None, "{bad:?}");
    }
}

#[test]
fn an_api_key_is_one_word_of_visible_ascii() {
    assert!(ApiKey::new(" sample-seerr-key= ").is_some(), "trimmed");
    for bad in ["", "two words", "line\r\nX-Evil: 1", "tab\there"] {
        assert!(ApiKey::new(bad).is_none(), "{bad:?}");
    }
}

// ---- seerr-discover slice

/// Recommendations are the title's own path as the viewer, one kind; a card carries its poster
/// through the image source, Seerr's status and the year.
#[test]
fn recommendations_read_as_cards_with_their_status_and_poster() {
    let fake = Fake::new(seerr);
    let c = opened(&fake);
    let page = c.recommendations(MediaKind::Movie, 603).unwrap();
    let cards: Vec<Card> = page.items.iter().map(|i| c.card(i)).collect();
    assert_eq!(cards[0], Card { kind: MediaKind::Movie, tmdb_id: 604, title: "Reloaded".into(), year: "2003".into(),
        poster: Some("https://seerr.example.org:443/imageproxy/tmdb/t/p/w342/r.jpg".into()), status: MediaStatus::Processing,
        jellyfin_id: None });
    assert_eq!((cards[1].year.as_str(), cards[1].poster.as_ref()), ("", None), "no date, no poster");
    assert_eq!(c.recommendations(MediaKind::Series, 1399).unwrap().items[0].kind, MediaKind::Series);
    let calls = fake.calls();
    assert_eq!(calls[0].path, "/api/v1/movie/603/recommendations?page=1");
    assert_eq!(calls[1].path, "/api/v1/tv/1399/recommendations?page=1");
    assert!(calls.iter().all(|c| c.has("X-Api-User: 57")));
}

/// A title for the Seerr page: a movie's runtime and genres, a series' seasons with each one's
/// status (its own, or a live request's), and the watch providers as Seerr lists them.
#[test]
fn a_title_reads_its_meta_seasons_status_and_providers() {
    let fake = Fake::new(seerr);
    let c = opened(&fake);
    let m = c.title(MediaKind::Movie, 603).unwrap();
    assert_eq!((m.title.as_str(), m.runtime, m.genres.clone()), ("The Matrix", Some(136), vec!["Action".to_owned()]));
    assert_eq!(m.poster.as_deref(), Some("https://seerr.example.org:443/imageproxy/tmdb/t/p/w342/m.jpg"));
    assert_eq!(m.media.jellyfin_media_id.as_deref(), Some("abcd"));
    let s = c.title(MediaKind::Series, 1399).unwrap();
    assert_eq!(s.seasons.iter().map(|x| (x.number, x.status)).collect::<Vec<_>>(),
        [(1, MediaStatus::Available), (2, MediaStatus::Unknown)]);
    let w = c.title(MediaKind::Movie, 700).unwrap();
    assert_eq!(w.runtime, None, "a zero runtime is none");
    assert_eq!(w.year, "2020");
    assert_eq!(crate::seerr::models::providers_in(&w.watch_providers, "us"), (vec!["sstream".to_owned()], vec![]));
    assert_eq!(crate::seerr::models::providers_in(&w.watch_providers, "PL"), (vec![], vec!["sbuy".to_owned()]));
    let mut asked = MediaInfo::default();
    asked.requests = vec![MediaRequest { seasons: vec![RequestedSeason { season_number: 2 }], ..Default::default() }];
    assert_eq!(asked.season(2), MediaStatus::Pending, "a season in a live request");
    assert_eq!(asked.season(3), MediaStatus::Unknown);
    asked.requests[0].status = RequestStatus::Completed;
    assert_eq!(asked.season(2), MediaStatus::Unknown, "a completed request is not one on its way");
}

/// A card is in the library only when Seerr says available (or partly) AND names the Jellyfin item.
#[test]
fn a_card_is_in_the_library_only_with_a_status_and_an_id() {
    let card = |status, id: Option<&str>| Card { kind: MediaKind::Movie, tmdb_id: 1, title: String::new(), year: String::new(),
        poster: None, status, jellyfin_id: id.map(str::to_owned) };
    assert_eq!(card(MediaStatus::Available, Some("abcd")).in_library(), Some("abcd"));
    assert_eq!(card(MediaStatus::PartiallyAvailable, Some("abcd")).in_library(), Some("abcd"));
    assert_eq!(card(MediaStatus::Available, None).in_library(), None);
    assert_eq!(card(MediaStatus::Available, Some("")).in_library(), None);
    assert_eq!(card(MediaStatus::Processing, Some("abcd")).in_library(), None);
}
