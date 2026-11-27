//! The MDBList calls, over the app's one request door ([`crate::http`]: libcurl with peer and host
//! verification for https, no redirect ever followed). A shipping build dials one origin,
//! `https://api.mdblist.com` ([`api_origin`]); a certificate that does not verify is a failure,
//! never bypassed.
//!
//! MDBList takes its API key in the query, `?apikey=` (api.mdblist.com docs, Authentication). That
//! is the one query parameter the request door already counts as a credential
//! (`jf::url::has_api_key`), so an origin the credential policy does not let a Jellyfin token reach
//! refuses it before a byte leaves ([`MdbError::PlaintextRefused`]), and the event log's scrub
//! (`apikey=` in `nj_base::eventlog`) redacts it on any line that carries it. No call site logs a
//! URL. Blocking: call it from a worker.
use super::models::{Account, Mark};
use crate::catalog::{CredentialPolicy, Origin, Scheme};
use crate::http::Method;

/// MDBList's API host.
pub const API_HOST: &str = "api.mdblist.com";

/// The origin every call goes to, unless a developer build's trigger points it at a mock
/// (`store::set_dev_origin`).
pub fn api_origin() -> Origin {
    Origin::new(Scheme::Https, API_HOST, 443)
}

/// Why an MDBList call did not answer. Each is a line the Settings status can show
/// ([`MdbError::message`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MdbError {
    /// MDBList is off, or has no key: nothing was dialled.
    NotConfigured,
    /// The key would travel unencrypted: nothing was sent.
    PlaintextRefused,
    /// Nothing answered, or the certificate did not verify.
    Unreachable,
    /// MDBList refused the key (401), or the account is blocked (403); or the text cannot be a key.
    BadKey,
    /// MDBList's daily or 5-minute request limit is spent (429).
    RateLimited,
    /// MDBList does not know the title.
    NotFound,
    /// Any other HTTP status.
    Status(i32),
    /// Something answered, but not as MDBList.
    InvalidResponse,
}

impl MdbError {
    pub fn message(self) -> &'static str {
        use nj_platform::i18n::msg;
        match self {
            Self::NotConfigured => msg::settings_mdblist_error_not_configured(),
            Self::PlaintextRefused => msg::settings_mdblist_error_plaintext(),
            Self::Unreachable => msg::settings_mdblist_error_unreachable(),
            Self::BadKey => msg::settings_mdblist_error_bad_key(),
            Self::RateLimited => msg::settings_mdblist_error_rate_limited(),
            Self::NotFound | Self::Status(_) | Self::InvalidResponse => msg::settings_mdblist_error_not_mdblist(),
        }
    }

    /// The log's word for it: no key, no title.
    pub fn code(self) -> &'static str {
        match self {
            Self::NotConfigured => "not-configured",
            Self::PlaintextRefused => "plaintext-refused",
            Self::Unreachable => "unreachable",
            Self::BadKey => "bad-key",
            Self::RateLimited => "rate-limited",
            Self::NotFound => "not-found",
            Self::Status(_) => "status",
            Self::InvalidResponse => "invalid-response",
        }
    }
}

/// An API key: never printed, never logged. `None` for text that cannot be one.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    pub fn new(text: &str) -> Option<Self> {
        let t = text.trim();
        (!t.is_empty() && t.bytes().all(|b| b.is_ascii_graphic())).then(|| Self(t.to_owned()))
    }

    /// The query parameter that carries it, encoded.
    fn param(&self) -> String {
        format!("apikey={}", crate::catalog::urlenc_str(&self.0))
    }
}

impl std::fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ApiKey(<redacted>)")
    }
}

/// The origin and the key, as Settings keeps them (`super::store::connection`).
#[derive(Clone, Debug)]
pub struct Connection {
    pub origin: Origin,
    pub key: ApiKey,
    /// The store's generation this was read at, so a late answer cannot describe a newer setup.
    pub(crate) generation: u64,
}

/// What MDBList calls a movie and a series in its paths.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MediaKind {
    Movie,
    Show,
}

/// Which of the title's ids the lookup names: IMDb's, else TMDB's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Provider {
    Imdb,
    Tmdb,
}

/// The id MDBList is asked by, from a Jellyfin item's type and `ProviderIds`: a movie or a series
/// only (an episode or a season asks as its series, `super::cache`), IMDb's id when there is one,
/// else TMDB's (TMDB numbers films and series separately, so the kind goes with it).
pub(crate) fn choose(kind: &str, ids: &std::collections::HashMap<String, String>) -> Option<(MediaKind, Provider, String)> {
    let kind = match kind {
        "Movie" => MediaKind::Movie,
        "Series" => MediaKind::Show,
        _ => return None,
    };
    let id = |name: &str| ids.iter().find(|(k, v)| k.eq_ignore_ascii_case(name) && !v.trim().is_empty()).map(|(_, v)| v.trim().to_owned());
    id("Imdb").map(|v| (kind, Provider::Imdb, v)).or_else(|| id("Tmdb").map(|v| (kind, Provider::Tmdb, v)))
}

/// A status and body, or `None` when nothing answered.
pub(crate) type Answer = Option<(i32, Vec<u8>)>;

/// The wire. [`Http`] is the app's request door; a test hands in a fake.
pub(crate) trait Transport {
    fn get(&self, origin: &Origin, path: &str) -> Answer;
}

/// [`crate::http`], with its API deadlines.
pub(crate) struct Http;

impl Transport for Http {
    fn get(&self, origin: &Origin, path: &str) -> Answer {
        let reply = crate::http::request(origin, path, Method::Get, &[crate::http::ACCEPT_JSON], None)?;
        Some((reply.status, reply.body))
    }
}

/// MDBList, its key and the credential policy it is held to.
pub struct Client<T: Transport = Http> {
    origin: Origin,
    key: ApiKey,
    policy: CredentialPolicy,
    transport: T,
}

impl Client<Http> {
    pub fn new(conn: &Connection) -> Self {
        Self::with(conn, Http, CredentialPolicy::build())
    }
}

impl<T: Transport> Client<T> {
    pub(crate) fn with(conn: &Connection, transport: T, policy: CredentialPolicy) -> Self {
        Self { origin: conn.origin.clone(), key: conn.key.clone(), policy, transport }
    }

    /// **The connection check**, `GET /user`: whether MDBList takes the key, and the account's
    /// daily request limit and use.
    pub fn account(&self) -> Result<Account, MdbError> {
        Account::parse(&self.get("/user")?).ok_or(MdbError::InvalidResponse)
    }

    /// `GET /{provider}/{kind}/{id}/`: one title's ratings ([`super::models::marks`]). An id that
    /// is not a plain IMDb or TMDB id is never put in a path.
    pub fn ratings(&self, kind: MediaKind, provider: Provider, id: &str) -> Result<Vec<Mark>, MdbError> {
        if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return Err(MdbError::NotFound);
        }
        let provider = match provider { Provider::Imdb => "imdb", Provider::Tmdb => "tmdb" };
        let kind = match kind { MediaKind::Movie => "movie", MediaKind::Show => "show" };
        super::models::marks(&self.get(&format!("/{provider}/{kind}/{id}/"))?).ok_or(MdbError::InvalidResponse)
    }

    /// One call: the policy first, then the key in the query. A 2xx answers its body.
    fn get(&self, path: &str) -> Result<Vec<u8>, MdbError> {
        if !crate::catalog::grant::allowed_under(self.policy, &self.origin) {
            return Err(MdbError::PlaintextRefused);
        }
        match self.transport.get(&self.origin, &format!("{path}?{}", self.key.param())) {
            None => Err(MdbError::Unreachable),
            Some((200..=299, body)) => Ok(body),
            Some((401 | 403, _)) => Err(MdbError::BadKey),
            Some((404, _)) => Err(MdbError::NotFound),
            Some((429, _)) => Err(MdbError::RateLimited),
            Some((status, _)) => Err(MdbError::Status(status)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// A placeholder, no credential.
    const KEY: &str = "sample-mdblist-key";

    struct Fake {
        paths: RefCell<Vec<(String, String)>>,
        answer: Box<dyn Fn(&str) -> Answer>,
    }

    impl Transport for &Fake {
        fn get(&self, origin: &Origin, path: &str) -> Answer {
            self.paths.borrow_mut().push((origin.base(), path.to_owned()));
            (self.answer)(path)
        }
    }

    fn fake(answer: impl Fn(&str) -> Answer + 'static) -> Fake {
        Fake { paths: RefCell::new(Vec::new()), answer: Box::new(answer) }
    }

    fn conn(origin: Origin) -> Connection {
        Connection { origin, key: ApiKey::new(KEY).unwrap(), generation: 0 }
    }

    fn ok(body: &str) -> Answer {
        Some((200, body.as_bytes().to_vec()))
    }

    /// The account check is `GET /user` on MDBList's https origin with the key in the query; a
    /// title is `GET /{provider}/{kind}/{id}/` as MDBList's schema spells the route, the key last.
    #[test]
    fn each_call_names_its_route_and_carries_the_key_in_the_query() {
        let f = fake(|path| if path.starts_with("/user") { ok(r#"{"api_requests":1000,"api_requests_count":3}"#) }
            else { ok(r#"{"ratings":[{"source":"imdb","value":7.1,"score":71}]}"#) });
        let c = Client::with(&conn(api_origin()), &f, CredentialPolicy::HttpsOnly);
        assert_eq!(c.account().unwrap(), Account { limit: Some(1000), used: Some(3) });
        assert_eq!(c.ratings(MediaKind::Movie, Provider::Imdb, "tt0073195").unwrap(),
            [Mark { source: "imdb".into(), score: crate::mdblist::Score::Tenths(71) }]);
        c.ratings(MediaKind::Show, Provider::Tmdb, "1399").unwrap();
        let paths = f.paths.borrow().clone();
        assert_eq!(paths, [
            ("https://api.mdblist.com:443".to_owned(), format!("/user?apikey={KEY}")),
            ("https://api.mdblist.com:443".to_owned(), format!("/imdb/movie/tt0073195/?apikey={KEY}")),
            ("https://api.mdblist.com:443".to_owned(), format!("/tmdb/show/1399/?apikey={KEY}")),
        ]);
        assert!(crate::jf::url::has_api_key(&paths[0].1), "the request door counts it as a credential");
    }

    /// The key is encoded into the query; an id that is not a plain id never reaches a path.
    #[test]
    fn the_key_is_encoded_and_an_odd_id_is_never_dialled() {
        let f = fake(|_| ok("{}"));
        let odd = Connection { key: ApiKey::new("a+b&c=d").unwrap(), ..conn(api_origin()) };
        let c = Client::with(&odd, &f, CredentialPolicy::HttpsOnly);
        c.account().unwrap();
        assert_eq!(f.paths.borrow()[0].1, "/user?apikey=a%2Bb%26c%3Dd");
        for id in ["", "../user", "tt1 2", "tt1?x=1"] {
            assert_eq!(c.ratings(MediaKind::Movie, Provider::Imdb, id), Err(MdbError::NotFound), "{id:?}");
        }
        assert_eq!(f.paths.borrow().len(), 1);
        assert!(ApiKey::new("has space").is_none() && ApiKey::new("  ").is_none());
    }

    /// MDBList's statuses (api.mdblist.com docs: 401 a bad key, 403 a blocked account, 404, 429
    /// a spent limit) and silence each map to their own error.
    #[test]
    fn statuses_map_to_their_errors() {
        for (status, want) in [(401, MdbError::BadKey), (403, MdbError::BadKey), (404, MdbError::NotFound),
            (429, MdbError::RateLimited), (500, MdbError::Status(500))] {
            let f = fake(move |_| Some((status, br#"{"error":"x"}"#.to_vec())));
            let c = Client::with(&conn(api_origin()), &f, CredentialPolicy::HttpsOnly);
            assert_eq!(c.account(), Err(want), "{status}");
            assert_eq!(c.ratings(MediaKind::Movie, Provider::Imdb, "tt1"), Err(want), "{status}");
        }
        let silent = fake(|_| None);
        assert_eq!(Client::with(&conn(api_origin()), &silent, CredentialPolicy::HttpsOnly).account(), Err(MdbError::Unreachable));
        let html = fake(|_| ok("<html>"));
        assert_eq!(Client::with(&conn(api_origin()), &html, CredentialPolicy::HttpsOnly).account(), Err(MdbError::InvalidResponse));
    }

    /// Over plain http no consent covers, nothing is sent; a developer build may (the mock).
    #[test]
    fn the_key_never_goes_over_plain_http_in_a_shipping_build() {
        let f = fake(|_| ok("{}"));
        let mock = conn(Origin::new(Scheme::Http, "127.0.0.1", 18080));
        assert_eq!(Client::with(&mock, &f, CredentialPolicy::HttpsOnly).account(), Err(MdbError::PlaintextRefused));
        assert!(f.paths.borrow().is_empty(), "nothing was dialled");
        assert!(Client::with(&mock, &f, CredentialPolicy::AllowPlaintext).account().is_ok());
    }

    /// IMDb's id, else TMDB's, for a movie or a series; nothing for any other kind or no id.
    #[test]
    fn the_lookup_takes_imdb_then_tmdb_for_a_movie_or_a_series() {
        let ids = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        assert_eq!(choose("Movie", &ids(&[("Tmdb", "578"), ("Imdb", "tt0073195")])),
            Some((MediaKind::Movie, Provider::Imdb, "tt0073195".into())));
        assert_eq!(choose("Series", &ids(&[("Tmdb", "1399"), ("Imdb", " ")])), Some((MediaKind::Show, Provider::Tmdb, "1399".into())));
        assert_eq!(choose("Series", &ids(&[("imdb", "tt0944947")])), Some((MediaKind::Show, Provider::Imdb, "tt0944947".into())));
        assert_eq!(choose("Movie", &ids(&[("Tvdb", "81189")])), None);
        assert_eq!(choose("Episode", &ids(&[("Imdb", "tt1")])), None, "an episode asks as its series");
    }

    #[test]
    fn debug_never_prints_the_key() {
        let text = format!("{:?}", conn(api_origin()));
        assert!(!text.contains(KEY), "{text}");
    }
}
