//! **The Seerr client the app's workers share**: the kept connection, opened once (the check in
//! [`Client::open`]) for the signed-in Jellyfin user and reused by every Discover read and request
//! until the connection or the user changes. Each open is a connection check, recorded in
//! [`store`] the way Test connection's is, so the rail, Settings and Discover read one answer.
//!
//! [`connected`] is the frame's question (no IO); [`ensure_checked`] starts a check on a worker
//! when Seerr is on and set up, someone is signed in, and nothing has answered for them yet, or
//! the last check found nothing answering and [`RETRY`] has passed; [`client`] and [`check`] are
//! the workers' (blocking). Nothing here dials while Seerr is off or has no address and key:
//! [`store::connection`] answers `NotConfigured` first. The kept client holds the key, so a change
//! of the connection (Seerr off, Delete all local data) drops it ([`forget`]).
use super::client::{Client, Connection, ImageSource, SeerrError, Summary};
use super::store;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

struct Open {
    generation: u64,
    viewer: Option<String>,
    client: Arc<Client>,
}

/// The kept client. Only ever held for a moment ([`forget`] takes it on the UI thread); it may be
/// taken before the live connection's lock, never after it.
static OPEN: Mutex<Option<Open>> = Mutex::new(None);
/// Held while a client opens (network IO), so a second worker waits for that open rather than
/// making its own.
static OPENING: Mutex<()> = Mutex::new(());
/// A background check is on a worker.
static CHECKING: AtomicBool = AtomicBool::new(false);
/// `(store revision, Jellyfin roster generation)` and what [`connected`] answered for it.
static SEEN: Mutex<Option<((u64, u32), bool)>> = Mutex::new(None);
/// `(store revision, Jellyfin roster generation)` no automatic check is owed for, until the
/// instant when there is one: [`ensure_checked`]'s answer, kept so a frame asks no more than this.
static QUIET: Mutex<Option<((u64, u32), Option<Instant>)>> = Mutex::new(None);

/// A check that found nothing answering, or a server error (the server restarting, the network
/// not up yet after a wake), is made again after this long. Any other failure waits for the
/// connection or the user to change, or for Settings to test again.
pub const RETRY: Duration = Duration::from_secs(60);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn key() -> (u64, u32) {
    (store::revision(), crate::jf::store::generation())
}

/// A failure that may mend on its own, with nothing changed here.
fn passing(e: SeerrError) -> bool {
    matches!(e, SeerrError::Unreachable | SeerrError::Status(_))
}

/// **Is Seerr connected for the signed-in viewer?** On, set up, and its last check, made for this
/// Jellyfin user, succeeded. Re-read only when the connection, a check or the roster moved.
pub fn connected() -> bool {
    let key = key();
    let mut seen = lock(&SEEN);
    if let Some((k, v)) = *seen {
        if k == key {
            return v;
        }
    }
    let v = store::connection().is_ok() && matches!(store::last(), Some(Ok(_)));
    *seen = Some((key, v));
    v
}

/// Start a connection check on a worker when one is owed ([`owed`]). Called every frame a rail
/// page draws.
pub fn ensure_checked() {
    let Some((conn, viewer)) = owed() else { return };
    if CHECKING.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = nj_base::task::spawn_small("seerr check", move || {
        let _ = check(&conn, Some(&viewer));
        CHECKING.store(false, Ordering::Release);
        nj_machine::idle::invalidate();
    });
    if !spawned {
        CHECKING.store(false, Ordering::Release);
    }
}

/// The check owed now, and what to make it with: Seerr on and set up, a Jellyfin user signed in,
/// no check running, and either no answer recorded for them or one that found nothing answering,
/// [`RETRY`] ago. "Nothing owed" is kept until the connection, a check or the roster moves (or the
/// retry is due), so a frame pays one lock for it.
fn owed() -> Option<(Connection, String)> {
    if connected() || CHECKING.load(Ordering::Acquire) {
        return None;
    }
    let key = key();
    if lock(&QUIET).is_some_and(|(k, until)| k == key && until.is_none_or(|t| Instant::now() < t)) {
        return None;
    }
    let quiet = || {
        *lock(&QUIET) = Some((key, None));
        None
    };
    let Ok(conn) = store::connection() else { return quiet() };
    let Some(viewer) = store::viewer_id() else { return quiet() };
    if store::last().is_some_and(|last| !matches!(last, Err(e) if passing(e))) {
        return quiet();
    }
    Some((conn, viewer))
}

/// **The connection check** for `viewer`: open the client, log the outcome alone (no address, key
/// or user), record it in [`store`], and keep the opened client for the workers. Blocking.
pub fn check(conn: &Connection, viewer: Option<&str>) -> Result<Summary, SeerrError> {
    let _opening = lock(&OPENING);
    open_and_record(conn, viewer)
}

/// [`check`]'s work, with [`OPENING`] held.
fn open_and_record(conn: &Connection, viewer: Option<&str>) -> Result<Summary, SeerrError> {
    let outcome = Client::open(conn, viewer);
    nj_base::eventlog::log(&match &outcome {
        Ok((_, s)) => format!("seerr: connected images={} viewer={}",
            if s.images == ImageSource::Seerr { "seerr" } else { "tmdb" },
            if s.viewer.is_some() { "mapped" } else { "none" }),
        Err(e) => format!("seerr: check failed: {}", e.code()),
    });
    let (client, summary) = match outcome {
        Ok((client, summary)) => (Some(client), Ok(summary)),
        Err(e) => (None, Err(e)),
    };
    record(conn, viewer, &summary);
    if let Some(client) = client {
        let mut open = lock(&OPEN);
        // A change since dropped the kept client ([`forget`]); one opened with the old key is not
        // kept either.
        if current(conn) {
            *open = Some(Open { generation: conn.generation, viewer: viewer.map(str::to_owned), client: Arc::new(client) });
        }
    }
    summary
}

/// `conn` is still the connection Settings holds.
fn current(conn: &Connection) -> bool {
    store::connection().is_ok_and(|c| c.generation == conn.generation)
}

/// Record a check of `conn` for `viewer`; a failure also says when the next automatic one is due.
fn record(conn: &Connection, viewer: Option<&str>, summary: &Result<Summary, SeerrError>) {
    store::record(conn, viewer, summary.clone());
    if let Err(e) = summary {
        if current(conn) && store::viewer_id().as_deref() == viewer {
            let until = passing(*e).then(|| Instant::now() + RETRY);
            *lock(&QUIET) = Some((key(), until));
        }
    }
}

/// The opened client for the kept connection and the signed-in user, opening (and so checking)
/// it when the connection or the user changed since. Blocking: a worker's.
pub fn client() -> Result<Arc<Client>, SeerrError> {
    let conn = store::connection()?;
    let viewer = store::viewer_id();
    let kept = || lock(&OPEN).as_ref().filter(|o| o.generation == conn.generation && o.viewer == viewer).map(|o| o.client.clone());
    if let Some(client) = kept() {
        return Ok(client);
    }
    let _opening = lock(&OPENING);
    // Another worker may have opened it while this one waited.
    if let Some(client) = kept() {
        return Ok(client);
    }
    open_and_record(&conn, viewer.as_deref())?;
    kept().ok_or(SeerrError::NotConfigured)
}

/// **Drop the kept client**, and the key it holds: the connection changed, Seerr was switched off
/// or Delete all local data ran (`store::set`). Never blocks on an open in flight; that worker
/// keeps nothing, its connection no longer being the current one.
pub fn forget() {
    *lock(&OPEN) = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use store::Stored;

    const KEY: &str = "sample-seerr-key"; // a placeholder, no credential

    fn user(id: &str) -> crate::jf::store::Stored {
        crate::jf::store::Stored { server: "https://jf.example.org:443".into(), token: "t".into(), user_id: id.into(), ..Default::default() }
    }

    fn summary() -> Summary {
        Summary { version: "2.7.3".into(), viewer: Some("alex".into()), images: ImageSource::Seerr }
    }

    /// Off, not set up, a failed check, a check made for another Jellyfin user: not connected. Only
    /// a successful check for the user signed in now is.
    #[test]
    fn connected_means_on_set_up_and_checked_for_this_viewer() {
        let _g = nj_base::testlock::serial();
        crate::jf::store::forget_everything();
        crate::jf::store::remember(user("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
        let on = Stored { enabled: true, url: "https://seerr.example.org".into(), api_key: KEY.into(), ..Default::default() };
        store::set(Stored { enabled: false, ..on.clone() });
        assert!(!connected(), "off");
        store::set(Stored { api_key: String::new(), ..on.clone() });
        assert!(!connected(), "no key");
        store::set(on.clone());
        assert!(!connected(), "set up but never checked");
        store::record(&store::connection().unwrap(), store::viewer_id().as_deref(), Err(SeerrError::Unreachable));
        assert!(!connected(), "the last check failed");
        store::record(&store::connection().unwrap(), Some("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"), Ok(summary()));
        assert!(!connected(), "a check for another viewer");
        store::record(&store::connection().unwrap(), store::viewer_id().as_deref(), Ok(summary()));
        assert!(connected(), "checked for this viewer");
        crate::jf::store::remember(user("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"));
        assert!(!connected(), "a Who's watching switch");
        store::set(Stored::default());
        crate::jf::store::forget_everything();
        assert!(!connected());
    }

    /// Seerr's artwork id is past the Jellyfin registry's table: it resolves to no server (and the
    /// lookup does not overflow the slot mask).
    #[test]
    fn the_artwork_id_names_no_server() {
        assert!(crate::catalog::client_for(crate::catalog::ServerId::from_raw(crate::seerr::ART_SRV)).is_none());
    }

    /// A check that found nothing answering (the server restarting, the network not up after a
    /// wake) is owed again once [`RETRY`] has passed; one the key or the address failed waits for
    /// a change; off, nothing is ever owed.
    #[test]
    fn a_check_nothing_answered_is_made_again_after_the_retry() {
        let _g = nj_base::testlock::serial();
        crate::jf::store::forget_everything();
        crate::jf::store::remember(user("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
        let due = || {
            if let Some((_, until)) = lock(&QUIET).as_mut() {
                *until = until.map(|_| Instant::now());
            }
        };
        store::set(Stored { enabled: true, url: "https://seerr.example.org".into(), api_key: KEY.into(), ..Default::default() });
        assert!(owed().is_some(), "never checked");
        let conn = store::connection().unwrap();
        let viewer = store::viewer_id();
        record(&conn, viewer.as_deref(), &Err(SeerrError::Unreachable));
        assert!(owed().is_none(), "nothing answered just now: not yet");
        due();
        assert!(owed().is_some(), "nothing answered, RETRY ago: checked again");
        record(&conn, viewer.as_deref(), &Err(SeerrError::Status(502)));
        assert!(owed().is_none());
        due();
        assert!(owed().is_some(), "a server error mends on its own too");
        record(&conn, viewer.as_deref(), &Err(SeerrError::BadKey));
        due();
        assert!(owed().is_none(), "a refused key waits for a change");
        store::set(Stored { enabled: true, url: "https://seerr2.example.org".into(), api_key: KEY.into(), ..Default::default() });
        assert!(owed().is_some(), "a new address is checked");
        store::set(Stored::default());
        assert!(owed().is_none(), "off: nothing is owed");
        crate::jf::store::forget_everything();
    }

    /// The kept client holds the key: switching Seerr off, a new key or Delete all local data (an
    /// empty connection, `store::delete_all`) drops it, and a client opened with a connection that changed meanwhile is not kept.
    #[test]
    fn a_change_of_connection_drops_the_kept_client() {
        let _g = nj_base::testlock::serial();
        let on = Stored { enabled: true, url: "https://seerr.example.org".into(), api_key: KEY.into(), ..Default::default() };
        let keep = |conn: &Connection| *lock(&OPEN) = Some(Open { generation: conn.generation, viewer: None,
            client: Arc::new(Client::with(conn, super::super::client::Http, crate::catalog::CredentialPolicy::HttpsOnly)) });
        for gone in [Stored { enabled: false, ..on.clone() }, Stored { api_key: "other-sample-key".into(), ..on.clone() },
            Stored::default()] {
            store::set(on.clone());
            keep(&store::connection().unwrap());
            store::set(gone.clone());
            assert!(lock(&OPEN).is_none(), "{gone:?}: the old key's client is dropped");
        }
        store::set(on.clone());
        let old = store::connection().unwrap();
        store::set(Stored { url: "https://seerr2.example.org".into(), ..on });
        assert!(!current(&old), "an open made before the change is not the current connection's");
        store::set(Stored::default());
    }

    /// Off or not set up, a worker's client dials nothing.
    #[test]
    fn without_a_connection_there_is_no_client() {
        let _g = nj_base::testlock::serial();
        store::set(Stored::default());
        assert_eq!(client().err(), Some(SeerrError::NotConfigured));
        ensure_checked();
        assert!(!CHECKING.load(Ordering::Acquire), "nothing to check");
    }
}
