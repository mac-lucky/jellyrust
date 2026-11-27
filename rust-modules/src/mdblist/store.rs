//! **The MDBList connection this television keeps**: the Settings switch, the API key and whether
//! the Home hero shows the ratings. Kept the way the Seerr connection is (`seerr::store`): an
//! extension of the session record's PROTECTED half (`session::set_mdblist_connection`), which on
//! a television reaches the DB8 helper with the other credentials; never in `UiPrefs` or any
//! public preference. Read once at boot ([`load`]); the process holds the live copy, and the
//! storage half ([`persist`]) runs on the storage worker. Delete all local data removes it
//! ([`delete_all`]).
//!
//! Off, or without a key, there is no [`connection`] and nothing is dialled.
use super::client::{api_origin, ApiKey, Connection, MdbError};
use super::models::Account;
use crate::catalog::session::Session;
use crate::catalog::Origin;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;

/// What Settings > Plugins > MDBList holds. `hero_off` is Litefin's Show MDB Ratings & Awards
/// (`pref:heroCarouselMdbList`, on by default) stored as its opposite, so the default is `false`.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub api_key: String,
    #[serde(default)]
    pub hero_off: bool,
}

impl std::fmt::Debug for Stored {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stored").field("enabled", &self.enabled)
            .field("api_key", &if self.api_key.is_empty() { "" } else { "<redacted>" }).field("hero_off", &self.hero_off).finish()
    }
}

impl Stored {
    fn is_empty(&self) -> bool {
        *self == Stored::default()
    }
}

/// The live copy and the last connection check's answer for it.
struct Live {
    stored: Stored,
    last: Option<Result<Account, MdbError>>,
    /// A developer build's mock in place of MDBList ([`set_dev_origin`]).
    origin: Option<Origin>,
}

static LIVE: Mutex<Live> = Mutex::new(Live {
    stored: Stored { enabled: false, api_key: String::new(), hero_off: false },
    last: None,
    origin: None,
});
/// Moves on every change of the live copy, so a late answer about an older setup is dropped and
/// the ratings asked with an older key are forgotten (`super::cache`).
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
    let stored = crate::catalog::session::mdblist_connection(session)
        .and_then(|v| serde_json::from_value::<Stored>(v.clone()).ok())
        .unwrap_or_default();
    set(stored);
}

pub fn current() -> Stored {
    live().stored.clone()
}

/// Make `next` the live connection (memory only; [`persist`] writes it). A change forgets the
/// last check, which was about the old one.
pub fn set(next: Stored) {
    let mut live = live();
    if live.stored != next {
        // a switch for the hero alone keeps the check and the ratings: the key did not change
        let same_key = live.stored.enabled == next.enabled && live.stored.api_key == next.api_key;
        live.stored = next;
        if !same_key {
            live.last = None;
            GENERATION.fetch_add(1, Ordering::AcqRel);
        }
        REVISION.fetch_add(1, Ordering::AcqRel);
    }
}

/// [`REVISION`]: a change here is a reason to re-read [`current`] and [`last`].
pub fn revision() -> u64 {
    REVISION.load(Ordering::Acquire)
}

pub(crate) fn generation() -> u64 {
    GENERATION.load(Ordering::Acquire)
}

/// The origin and key to dial, or why there is none. Off, or no key, is
/// [`MdbError::NotConfigured`].
pub fn connection() -> Result<Connection, MdbError> {
    let live = live();
    let s = &live.stored;
    if !s.enabled || s.api_key.is_empty() {
        return Err(MdbError::NotConfigured);
    }
    let key = ApiKey::new(&s.api_key).ok_or(MdbError::BadKey)?;
    Ok(Connection { origin: live.origin.clone().unwrap_or_else(api_origin), key, generation: generation() })
}

/// Whether the Home hero shows MDBList's ratings: MDBList is set up and the hero switch is on.
pub fn on_hero() -> bool {
    let live = live();
    live.stored.enabled && !live.stored.api_key.is_empty() && !live.stored.hero_off
}

/// The last check's answer, while the connection is still the one it checked.
pub fn last() -> Option<Result<Account, MdbError>> {
    live().last
}

/// Record a check of `conn`, unless the connection changed since it was read.
pub fn record(conn: &Connection, outcome: Result<Account, MdbError>) {
    let mut live = live();
    if generation() == conn.generation {
        live.last = Some(outcome);
        REVISION.fetch_add(1, Ordering::AcqRel);
    }
}

pub fn set_memory_only(on: bool) {
    MEMORY_ONLY.store(on, Ordering::Release);
}

/// A developer build's trigger: dial `origin` (the mock) instead of MDBList for this run.
pub fn set_dev_origin(origin: Option<Origin>) {
    live().origin = origin;
    GENERATION.fetch_add(1, Ordering::AcqRel);
}

/// Keep `stored` in the session record; nothing to keep removes it. Storage-worker IO. No file
/// fallback, as for Seerr: a key in a file of its own would be one more credential at rest outside
/// the protected half.
pub fn persist(stored: &Stored) -> bool {
    if MEMORY_ONLY.load(Ordering::Acquire) {
        return true;
    }
    let value = (!stored.is_empty()).then(|| serde_json::to_value(stored).ok()).flatten();
    let ok = crate::catalog::session::set_mdblist_connection(value);
    if !ok {
        nj_base::eventlog::log("mdblist: the session record did not take the connection - it lasts until the app closes");
    }
    ok
}

/// Delete all local data's part: the live connection and the ratings held in memory now, the
/// stored connection on the storage worker.
pub fn delete_all() -> nj_base::storage_worker::TypedTicket<()> {
    set(Stored::default());
    super::cache::clear();
    nj_base::storage_worker::submit_retained(|| { persist(&Stored::default()); })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::session;

    /// A placeholder, no credential.
    const KEY: &str = "sample-mdblist-key";

    fn stored() -> Stored {
        Stored { enabled: true, api_key: KEY.into(), hero_off: false }
    }

    /// The connection rides the session record's extensions (the protected half), reads back
    /// whole on the next boot, and Delete all local data removes it from memory and the record.
    #[test]
    fn a_kept_connection_survives_a_reload_and_goes_with_delete_all() {
        let _g = nj_base::testlock::serial();
        let t = session::TempSession::new("mdblist-store");
        let kept = Stored { hero_off: true, ..stored() };
        set(kept.clone());
        assert!(persist(&current()));
        let on_disk: serde_json::Value = serde_json::from_slice(&std::fs::read(t.path()).unwrap()).unwrap();
        assert_eq!(on_disk["mdblist"]["api_key"], KEY, "beside the Jellyfin sign-in: {on_disk}");
        assert!(!on_disk.get("ui_prefs").is_some_and(|p| p.to_string().contains(KEY)), "never a UI preference");
        set(Stored::default());
        load(&session::load());
        assert_eq!(current(), kept);
        delete_all().wait_blocking().unwrap();
        assert_eq!(current(), Stored::default());
        assert!(session::mdblist_connection(&session::load()).is_none());
        load(&session::load());
        assert_eq!(current(), Stored::default());
    }

    /// Only the protected half of the record carries the key.
    #[test]
    fn the_key_is_in_the_protected_half_only() {
        let mut s = Session { client_id: "cid".into(), ..Default::default() };
        s.extensions.0.insert("mdblist".into(), serde_json::to_value(stored()).unwrap());
        let (public, protected) = session::split_canonical(&s).unwrap();
        assert!(!serde_json::to_string(&public).unwrap().contains(KEY), "the public half carries no key");
        assert!(protected.contains(KEY), "the protected half does");
    }

    /// Off, or without a key, there is nothing to dial; MDBList's own https origin otherwise. A
    /// new key forgets the last check and a late check of the old one is not recorded; the hero
    /// switch alone keeps it.
    #[test]
    fn nothing_is_dialable_until_on_with_a_key() {
        let _g = nj_base::testlock::serial();
        for s in [Stored::default(), Stored { enabled: false, ..stored() }, Stored { api_key: String::new(), ..stored() }] {
            set(s);
            assert_eq!(connection().unwrap_err(), MdbError::NotConfigured);
            assert!(!on_hero());
        }
        set(Stored { api_key: "has space".into(), ..stored() });
        assert_eq!(connection().unwrap_err(), MdbError::BadKey);
        set(stored());
        let conn = connection().unwrap();
        assert_eq!(conn.origin.base(), "https://api.mdblist.com:443");
        assert!(on_hero());
        let ok = Account { limit: Some(1000), used: Some(4) };
        record(&conn, Ok(ok));
        assert_eq!(last(), Some(Ok(ok)));
        set(Stored { hero_off: true, ..stored() });
        assert!(!on_hero());
        assert_eq!(last(), Some(Ok(ok)), "the hero switch keeps the check");
        set(Stored { api_key: "another-sample-key".into(), ..stored() });
        assert_eq!(last(), None, "a new key forgets the old check");
        record(&conn, Ok(ok));
        assert_eq!(last(), None, "a late answer about the old key is dropped");
        set(Stored::default());
    }

    /// An MDBList settings write is a routine one, never the authority a fresh Jellyfin sign-in
    /// takes.
    #[test]
    fn an_mdblist_write_is_routine_never_a_fresh_sign_in() {
        let _g = nj_base::testlock::serial();
        let _t = session::TempSession::new("mdblist-authority");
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
