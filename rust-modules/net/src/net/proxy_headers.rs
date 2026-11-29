//! **Reverse proxy headers** (Litefin's Configure Headers): extra request headers a person sets
//! for ONE server, which every request to that server's exact origin carries, over both
//! transports, control and media plane alike, and no request to any other origin does.
//!
//! The table is filled by its one writer (`jf::store`, from the server records it keeps) and read
//! by the three places a request head is built: the plaintext socket (`stream::perform_http_request`),
//! the libcurl easy funnel (`net::request_tls_evidence`) and the media plane's multi handle
//! (`curlio`). Each asks with the origin it is about to dial, so a redirect to another origin
//! is asked about again and gets nothing. While the table is empty every request is byte-identical
//! to what it was before this module existed, and asking costs one atomic load.
//!
//! A plain-http origin's headers cross the network in the clear, so they go to it only while the
//! writer's rule admits it, asked as each request is built ([`gate_plaintext`]: `jf::store` installs
//! the person's plaintext consent for that origin, so they go where they allowed a Jellyfin token).
//!
//! The values may be secrets (a Cloudflare Access client secret): no line here logs one, and
//! [`replace`] registers them with the event log's value redaction
//! (`nj_base::eventlog::set_secret_values`).
use super::origin::Origin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::RwLock;

/// Names a person may not set: the Jellyfin credential headers (Litefin's reserved list) and the
/// ones the transports frame the request with, which a second copy would contradict (`range` is
/// how a seek asks for its bytes).
const RESERVED: [&str; 9] = [
    "authorization", "x-emby-authorization", "x-emby-token", "x-mediabrowser-token",
    "host", "content-length", "transfer-encoding", "connection", "range",
];

/// A header name is an RFC 7230 token, and not one of [`RESERVED`].
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
        && !RESERVED.iter().any(|r| name.eq_ignore_ascii_case(r))
}

/// A header value carries no CR, LF or other control character (a horizontal tab excepted), so
/// it can never end its line or start another.
pub fn valid_value(value: &str) -> bool {
    !value.chars().any(|c| c.is_control() && c != '\t')
}

struct Entry {
    /// `Origin::base()`, lowercased: the key every reader builds the same way ([`key`]).
    origin: String,
    /// `Name: value`, each already validated.
    lines: Vec<String>,
}

static TABLE: RwLock<Vec<Entry>> = RwLock::new(Vec::new());
static ANY: AtomicBool = AtomicBool::new(false);
/// May a plain-http origin's headers go to it ([`gate_plaintext`])? Asked per request, never under
/// the table's lock. Every origin may until the writer installs its rule.
static PLAINTEXT: RwLock<fn(&Origin) -> bool> = RwLock::new(any_origin);

fn any_origin(_: &Origin) -> bool {
    true
}

/// The rule a plain-http origin's headers answer to: they cross the network in the clear, so they
/// go to it only when `gate` says so at the moment the request is built (the writer's consent
/// rule, which can change after the table was filled).
pub fn gate_plaintext(gate: fn(&Origin) -> bool) {
    *PLAINTEXT.write().unwrap_or_else(|e| e.into_inner()) = gate;
}

fn key(origin: &Origin) -> String {
    origin.base().to_ascii_lowercase()
}

/// Replace the whole table: for each server origin, its headers as `(name, value)` pairs. A pair
/// whose name or value is not valid is left out, an empty value too (Litefin sends none), and of
/// two pairs with the same name (case-insensitively) the first wins. The values are registered
/// for redaction.
pub fn replace(servers: &[(Origin, Vec<(String, String)>)]) {
    let mut table = Vec::new();
    let mut secrets = Vec::new();
    for (origin, pairs) in servers {
        let mut names: Vec<String> = Vec::new();
        let mut lines = Vec::new();
        for (name, value) in pairs {
            let (name, value) = (name.trim(), value.trim());
            if value.is_empty() || !valid_name(name) || !valid_value(value) {
                continue;
            }
            if names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                continue;
            }
            names.push(name.to_owned());
            lines.push(format!("{name}: {value}"));
            secrets.push(value.to_owned());
        }
        if !lines.is_empty() {
            table.push(Entry { origin: key(origin), lines });
        }
    }
    nj_base::eventlog::set_secret_values(secrets);
    let any = !table.is_empty();
    *TABLE.write().unwrap_or_else(|e| e.into_inner()) = table;
    ANY.store(any, Ordering::Release);
}

/// How many origins have headers in the table.
pub fn server_count() -> usize {
    if !ANY.load(Ordering::Acquire) {
        return 0;
    }
    TABLE.read().unwrap_or_else(|e| e.into_inner()).len()
}

/// The header lines (`Name: value`, no CRLF) every request to `origin` carries; empty for an
/// origin with none, and for a plain-http origin its rule does not admit ([`gate_plaintext`]).
pub fn lines_for(origin: &Origin) -> Vec<String> {
    if !ANY.load(Ordering::Acquire) {
        return Vec::new();
    }
    let k = key(origin);
    let lines = TABLE.read().unwrap_or_else(|e| e.into_inner()).iter().find(|e| e.origin == k).map(|e| e.lines.clone())
        .unwrap_or_default();
    let plaintext = *PLAINTEXT.read().unwrap_or_else(|e| e.into_inner());
    if lines.is_empty() || origin.is_tls() || plaintext(origin) { lines } else { Vec::new() }
}

/// [`lines_for`] the origin of an absolute `http://` or `https://` URL.
pub fn lines_for_url(url: &str) -> Vec<String> {
    if !ANY.load(Ordering::Acquire) {
        return Vec::new();
    }
    let lower = url.get(..8).unwrap_or(url).to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Vec::new();
    }
    lines_for(&super::origin::split(url).0)
}

/// Tests share one process-global table; this empties it between them.
#[cfg(any(test, feature = "test-support"))]
pub fn clear() {
    replace(&[]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o(url: &str) -> Origin {
        Origin::parse(url).unwrap()
    }

    #[test]
    fn names_are_tokens_and_values_hold_no_line_break() {
        for good in ["CF-Access-Client-Id", "P-Access-Token", "X_Custom.1", "a!#$%&'*+-.^_`|~z"] {
            assert!(valid_name(good), "{good}");
        }
        for bad in ["", "Has Space", "Colon:", "Bad\r\nName", "\u{dc}nicode", "(paren)", "Authorization", "HOST", "x-emby-token", "Range"] {
            assert!(!valid_name(bad), "{bad}");
        }
        assert!(valid_value("abc def\t123") && valid_value(""));
        for bad in ["a\rb", "a\nb", "a\r\nInjected: 1", "nul\0"] {
            assert!(!valid_value(bad), "{bad:?}");
        }
    }

    /// Headers reach the configured origin only: not another port, not another scheme, not another
    /// host, and an invalid, empty or repeated pair is dropped.
    #[test]
    fn only_the_configured_origin_gets_its_headers() {
        let _g = nj_base::testlock::serial();
        replace(&[(o("https://Jf.Example:8920"), vec![
            ("CF-Access-Client-Id".into(), "id-123".into()),
            ("cf-access-client-id".into(), "second".into()),
            ("Bad Name".into(), "x".into()),
            ("X-Empty".into(), "  ".into()),
            ("X-Injected".into(), "a\r\nHost: evil".into()),
            ("CF-Access-Client-Secret".into(), " secret-456 ".into()),
        ])]);
        assert_eq!(lines_for(&o("https://jf.example:8920")),
            ["CF-Access-Client-Id: id-123", "CF-Access-Client-Secret: secret-456"]);
        assert_eq!(lines_for_url("https://JF.example:8920/Items?x=1"), lines_for(&o("https://jf.example:8920")));
        for other in ["https://jf.example:443", "http://jf.example:8920", "https://seerr.example:8920", "https://api.mdblist.com:443",
            "https://image.tmdb.org:443"] {
            assert!(lines_for(&o(other)).is_empty(), "{other}");
            assert!(lines_for_url(&format!("{other}/x")).is_empty(), "{other}");
        }
        assert!(lines_for_url("ftp://jf.example:8920/x").is_empty());
        clear();
        assert!(lines_for(&o("https://jf.example:8920")).is_empty(), "an empty table sends nothing");
    }

    /// A plain-http origin's headers go to it only while its rule admits it, asked per request; an
    /// https origin's never ask.
    #[test]
    fn a_plaintext_origins_headers_wait_for_its_rule() {
        let _g = nj_base::testlock::serial();
        replace(&[(o("http://10.0.0.2:8096"), vec![("P-Access-Token".into(), "pangolin-token-1".into())]),
            (o("https://jf.example:443"), vec![("CF-Access-Client-Id".into(), "id-1".into())])]);
        fn refuse(_: &Origin) -> bool { false }
        gate_plaintext(refuse);
        assert!(lines_for(&o("http://10.0.0.2:8096")).is_empty(), "not over plain http without it");
        assert!(lines_for_url("http://10.0.0.2:8096/System/Info/Public").is_empty(), "the anonymous probe included");
        assert_eq!(lines_for(&o("https://jf.example:443")), ["CF-Access-Client-Id: id-1"]);
        fn only_lan(o: &Origin) -> bool { o.host() == "10.0.0.2" }
        gate_plaintext(only_lan);
        assert_eq!(lines_for(&o("http://10.0.0.2:8096")), ["P-Access-Token: pangolin-token-1"], "asked again per request");
        gate_plaintext(any_origin);
        clear();
    }

    /// The values are redacted from the event log by value, whatever their header is called.
    #[test]
    fn the_values_are_registered_for_redaction() {
        let _g = nj_base::testlock::serial();
        replace(&[(o("http://10.0.0.2:8096"), vec![("P-Access-Token".into(), "pangolin-token-1".into())])]);
        assert!(!nj_base::eventlog::redact_tokens("sent P-Access-Token: pangolin-token-1").contains("pangolin-token-1"));
        clear();
        assert!(nj_base::eventlog::redact_tokens("pangolin-token-1").contains("pangolin-token-1"));
    }
}
