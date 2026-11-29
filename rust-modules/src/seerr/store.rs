//! **The Seerr connection this television keeps**: the Settings switch, the server address and the
//! API key. Kept the way the Jellyfin access token is (`jf::store`): an extension of the session
//! record's PROTECTED half (`session::set_seerr_connection`), which on a television reaches the
//! DB8 helper with the other credentials; never in `UiPrefs` or any public preference. Read once
//! at boot ([`load`]); the process holds the live copy, and the storage half ([`persist`]) runs
//! on the storage worker. Delete all local data removes it ([`delete_all`]).
//!
//! Off, or without an address and a key, there is no [`connection`] and nothing is dialled. Over
//! plain http the key goes only to the address the person allowed on the page (`Stored::plaintext`,
//! asked as the Jellyfin sign-in asks), through its grant in `catalog::grant` ([`connection`]
//! mints it; a changed address or answer revokes it, [`set`]).
use super::client::{parse_url, ApiKey, Connection, SeerrError, Summary};
use crate::catalog::session::Session;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

/// What Settings > Plugins > Seerr holds. The address is kept as typed.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub api_key: String,
    /// The plain-http address (`Origin::base()`) the person allowed the key to go to without
    /// encryption, asked on the page ([`asks_consent`]): that exact origin alone, so another
    /// address is asked again. Empty for none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub plaintext: String,
}

impl std::fmt::Debug for Stored {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stored").field("enabled", &self.enabled).field("url", &self.url)
            .field("api_key", &if self.api_key.is_empty() { "" } else { "<redacted>" })
            .field("plaintext", &self.plaintext).finish()
    }
}

impl Stored {
    fn is_empty(&self) -> bool {
        *self == Stored::default()
    }
}

/// The live copy and the last connection check's answer for it, with the Jellyfin user it mapped
/// (its `Summary::viewer` names who requests go out as for that user only).
struct Live {
    stored: Stored,
    last: Option<(Option<String>, Result<Summary, SeerrError>)>,
}

static LIVE: Mutex<Live> = Mutex::new(Live {
    stored: Stored { enabled: false, url: String::new(), api_key: String::new(), plaintext: String::new() },
    last: None,
});
/// Moves on every change of the live copy, so a late check answer about an older setup is dropped.
static GENERATION: AtomicU64 = AtomicU64::new(0);
/// Moves on every change of the live copy and every recorded check, for a page that shows them.
static REVISION: AtomicU64 = AtomicU64::new(0);
/// Set for a run whose connection came from a dev trigger: [`persist`] writes nothing.
static MEMORY_ONLY: AtomicBool = AtomicBool::new(false);

fn live() -> std::sync::MutexGuard<'static, Live> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The connection kept in `session`, made the live one.
pub fn load(session: &Session) {
    let stored = crate::catalog::session::seerr_connection(session)
        .and_then(|v| serde_json::from_value::<Stored>(v.clone()).ok())
        .unwrap_or_default();
    set(stored);
}

pub fn current() -> Stored {
    live().stored.clone()
}

/// Make `next` the live connection (memory only; [`persist`] writes it). A change forgets the
/// last check, which was about the old one, and the client opened with the old key
/// (`live::forget`, once this lock is let go).
pub fn set(next: Stored) {
    let changed = {
        let mut live = live();
        let changed = live.stored != next;
        if live.stored.plaintext != next.plaintext || live.stored.url != next.url {
            // the answer was about the old address: its grant goes now, under the lock
            // [`connection`] mints under, and [`connection`] mints the new one's when there is one
            crate::catalog::grant::revoke(crate::catalog::grant::SEERR_MACHINE);
        }
        if changed {
            live.stored = next;
            live.last = None;
            GENERATION.fetch_add(1, Ordering::AcqRel);
            REVISION.fetch_add(1, Ordering::AcqRel);
        }
        changed
    };
    if changed {
        super::live::forget();
    }
}

/// The plain-http address the person must allow before the key goes to it, if `stored` has one:
/// its address reads as one (`parse_url`), `policy` sends no credential there by itself, and it
/// is not the address they allowed.
pub fn asks_consent(stored: &Stored, policy: crate::catalog::CredentialPolicy) -> Option<crate::catalog::Origin> {
    let origin = parse_url(&stored.url)?;
    (!policy.may_carry_credential(&origin) && stored.plaintext != origin.base()).then_some(origin)
}

/// Is `origin` maybe on the internet rather than a home network, for the question's wording only
/// (`jf::plaintext::on_internet`'s rule for a numeric address): a name is not resolved on the
/// page's thread, so it gets the stronger wording.
pub fn maybe_on_internet(origin: &crate::catalog::Origin) -> bool {
    use crate::catalog::probe::AddressScope;
    let scope = AddressScope::of(origin.host()).0;
    !(scope.is_private_network() || scope == AddressScope::Loopback)
}

/// [`REVISION`]: a change here is a reason to re-read [`current`] and [`last`].
pub fn revision() -> u64 {
    REVISION.load(Ordering::Acquire)
}

/// The signed-in Jellyfin user a check maps a Seerr user for (normalized), if any.
pub fn viewer_id() -> Option<String> {
    crate::jf::store::current().map(|s| crate::jf::ids::normalize(&s.user_id)).filter(|id| !id.is_empty())
}

/// The server and key to dial, or why there is none. Off, or no address or key, is
/// [`SeerrError::NotConfigured`].
pub fn connection() -> Result<Connection, SeerrError> {
    let live = live();
    let s = &live.stored;
    if !s.enabled || s.url.trim().is_empty() || s.api_key.is_empty() {
        return Err(SeerrError::NotConfigured);
    }
    let origin = parse_url(&s.url).ok_or(SeerrError::InvalidUrl)?;
    let key = ApiKey::new(&s.api_key).ok_or(SeerrError::BadKey)?;
    // The person allowed this plain-http address: its grant, minted again here once a sign-in or a
    // return to the foreground has moved the generations the last one was bound to. Under the live
    // lock, so a [`set`] that withdraws the answer cannot land between this read and the mint.
    if !origin.is_tls() && s.plaintext == origin.base()
        && crate::catalog::grant::granted_origin(crate::catalog::grant::SEERR_MACHINE).as_ref() != Some(&origin)
    {
        let _ = crate::catalog::grant::mint_seerr(&origin);
    }
    Ok(Connection { origin, key, generation: GENERATION.load(Ordering::Acquire) })
}

/// The last check's answer, while the connection is still the one it checked and the signed-in
/// Jellyfin user is still the one it mapped: a Who's watching switch or a sign-out forgets it.
pub fn last() -> Option<Result<Summary, SeerrError>> {
    last_for(viewer_id().as_deref())
}

fn last_for(viewer: Option<&str>) -> Option<Result<Summary, SeerrError>> {
    live().last.as_ref().filter(|(checked, _)| checked.as_deref() == viewer).map(|(_, outcome)| outcome.clone())
}

/// Record a check of `conn` made for the Jellyfin user `viewer`, unless the connection changed
/// since it was read.
pub fn record(conn: &Connection, viewer: Option<&str>, outcome: Result<Summary, SeerrError>) {
    let mut live = live();
    if GENERATION.load(Ordering::Acquire) == conn.generation {
        live.last = Some((viewer.map(str::to_owned), outcome));
        REVISION.fetch_add(1, Ordering::AcqRel);
    }
}

pub fn set_memory_only(on: bool) {
    MEMORY_ONLY.store(on, Ordering::Release);
}

/// Keep `stored` in the session record; nothing to keep removes it. Storage-worker IO. No file
/// fallback, unlike `jf::store::persist`: a key in a file of its own would be one more credential
/// at rest outside the protected half.
pub fn persist(stored: &Stored) -> bool {
    if MEMORY_ONLY.load(Ordering::Acquire) {
        return true;
    }
    let value = (!stored.is_empty()).then(|| serde_json::to_value(stored).ok()).flatten();
    let ok = crate::catalog::session::set_seerr_connection(value);
    if !ok {
        nj_base::eventlog::log("seerr: the session record did not take the connection - it lasts until the app closes");
    }
    ok
}

/// Delete all local data's part: the live connection now, the stored one on the storage worker.
pub fn delete_all() -> nj_base::storage_worker::TypedTicket<()> {
    set(Stored::default());
    nj_base::storage_worker::submit_retained(|| { persist(&Stored::default()); })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::session;

    /// A placeholder, no credential.
    const KEY: &str = "sample-seerr-key";

    fn stored() -> Stored {
        Stored { enabled: true, url: "https://seerr.example.org".into(), api_key: KEY.into(), ..Default::default() }
    }

    /// The connection rides the session record's extensions (the protected half), reads back
    /// whole on the next boot, and Delete all local data removes it from memory and the record.
    #[test]
    fn a_kept_connection_survives_a_reload_and_goes_with_delete_all() {
        let _g = nj_base::testlock::serial();
        let t = session::TempSession::new("seerr-store");
        set(stored());
        assert!(persist(&current()));
        let on_disk: serde_json::Value = serde_json::from_slice(&std::fs::read(t.path()).unwrap()).unwrap();
        assert_eq!(on_disk["seerr"]["api_key"], KEY, "beside the Jellyfin sign-in: {on_disk}");
        assert!(!on_disk.get("ui_prefs").is_some_and(|p| p.to_string().contains(KEY)), "never a UI preference");
        set(Stored::default());
        load(&session::load());
        assert_eq!(current(), stored());
        delete_all().wait_blocking().unwrap();
        assert_eq!(current(), Stored::default());
        assert!(session::seerr_connection(&session::load()).is_none());
        load(&session::load());
        assert_eq!(current(), Stored::default());
    }

    /// Only the protected half of the record carries the key; the public half, the plain
    /// preference payload, never does.
    #[test]
    fn the_key_is_in_the_protected_half_only() {
        let mut s = Session { client_id: "cid".into(), ..Default::default() };
        s.extensions.0.insert("seerr".into(), serde_json::to_value(stored()).unwrap());
        let (public, protected) = session::split_canonical(&s).unwrap();
        assert!(!serde_json::to_string(&public).unwrap().contains(KEY), "the public half carries no key");
        assert!(protected.contains(KEY), "the protected half does");
    }

    /// Off, or missing the address or the key, there is nothing to dial; a change forgets the
    /// last check, and a late check of an older setup is not recorded.
    #[test]
    fn nothing_is_dialable_until_on_with_an_address_and_a_key() {
        let _g = nj_base::testlock::serial();
        for s in [Stored::default(), Stored { enabled: false, ..stored() }, Stored { url: String::new(), ..stored() },
            Stored { api_key: String::new(), ..stored() }] {
            set(s);
            assert_eq!(connection().unwrap_err(), SeerrError::NotConfigured);
        }
        set(Stored { url: "ftp://x".into(), ..stored() });
        assert_eq!(connection().unwrap_err(), SeerrError::InvalidUrl);
        set(Stored { api_key: "has space".into(), ..stored() });
        assert_eq!(connection().unwrap_err(), SeerrError::BadKey);
        set(stored());
        let conn = connection().unwrap();
        assert_eq!(conn.origin.base(), "https://seerr.example.org:443");
        let ok = Summary { version: "2.7.3".into(), viewer: None, images: super::super::ImageSource::Tmdb };
        record(&conn, None, Ok(ok.clone()));
        assert_eq!(last_for(None), Some(Ok(ok.clone())));
        set(Stored { url: "https://other.example.org".into(), ..stored() });
        assert_eq!(last_for(None), None, "a new address forgets the old check");
        record(&conn, None, Ok(ok));
        assert_eq!(last_for(None), None, "a late answer about the old address is dropped");
        set(Stored::default());
    }

    /// A check names who requests go out as for the Jellyfin user it mapped, so another user on
    /// Who's watching, or nobody after a sign-out, sees no answer until the next check.
    #[test]
    fn a_check_holds_only_for_the_jellyfin_user_it_mapped() {
        let _g = nj_base::testlock::serial();
        let user = |id: &str| crate::jf::store::Stored { server: "https://jf.example.org:443".into(), token: "t".into(),
            user_id: id.into(), ..Default::default() };
        crate::jf::store::forget_everything();
        crate::jf::store::remember(user("AAAAAAAA-AAAA-AAAA-AAAA-AAAAAAAAAAAA"));
        set(stored());
        let seen = revision();
        let mapped = Summary { version: "2.7.3".into(), viewer: Some("alex".into()), images: super::super::ImageSource::Seerr };
        record(&connection().unwrap(), viewer_id().as_deref(), Ok(mapped.clone()));
        assert_ne!(revision(), seen, "a recorded check is news to the Plugins card");
        assert_eq!(last(), Some(Ok(mapped)), "the user it was made for");
        crate::jf::store::remember(user("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"));
        assert_eq!(last(), None, "another Jellyfin user is not alex");
        crate::jf::store::activate("https://jf.example.org:443", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa");
        assert!(last().is_some(), "back to the user it was made for");
        crate::jf::store::forget_everything();
        assert_eq!(last(), None, "signed out: nobody is alex");
        set(Stored::default());
    }

    /// A Seerr settings write is a routine one: it never takes the authority a fresh Jellyfin
    /// sign-in has to trade the protected half's encryption for durability.
    #[test]
    fn a_seerr_write_is_routine_never_a_fresh_sign_in() {
        let _g = nj_base::testlock::serial();
        let _t = session::TempSession::new("seerr-authority");
        for next in [stored(), Stored::default()] {
            session::reset_last_write_authority_for_test();
            assert!(persist(&next));
            assert_eq!(session::last_write_authority_for_test(), Some(session::SaveAuthority::Routine), "{next:?}");
        }
    }

    #[test]
    fn debug_never_prints_the_key() {
        let text = format!("{:?} {:?}", stored(), ApiKey::new(KEY).unwrap());
        assert!(!text.contains(KEY), "{text}");
    }
}
