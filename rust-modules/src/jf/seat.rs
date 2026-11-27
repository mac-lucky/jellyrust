//! **Which origins are Jellyfin servers**, and what this process has learned about each.
//!
//! The app reaches every server through one `plex::Client` per registry slot, and that client is
//! what every store, screen and worker already holds. A Jellyfin server is a `Client` too — its
//! token rides `Client::token`, its address `Client::origin` — and this table is the one bit that
//! makes the client speak Jellyfin instead of PMS: `Client::jf()` asks it.
//!
//! Keyed by ORIGIN (scheme + host + port), not machine id, because a dev boot installs a server
//! before anything has asked it who it is, and a Jellyfin server's `Id` is learned from the same
//! anonymous probe that classifies it. An origin is not shared between a PMS and a Jellyfin
//! server: one listening socket answers as one product.
//!
//! The user id is learned lazily from `GET /Users/Me` (the token names the user), so a seat needs
//! nothing at registration beyond the origin. So is whether that user administers the server
//! ([`note_policy`], from the `/Users/Me` reads Home and the dev sign-in already make): Settings
//! lists its admin Libraries category only while [`administrator`] says so.
use crate::catalog::Origin;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Debug, Default)]
pub struct Seat {
    /// `UserDto.Id` of the signed-in user — `""` until `/Users/Me` has answered.
    pub user_id: String,
    /// `PublicSystemInfo.Id`, `""` until probed.
    pub server_id: String,
    pub server_name: String,
    pub server_version: String,
    /// The user's display name, as `/Users/Me` or the sign-in answered it.
    pub user_name: String,
    /// The name `DeviceId` is derived from, fixed for the life of the token: the username typed
    /// at a password sign-in, `""` for QuickConnect (the user is unknown when the device asks).
    /// Kept apart from `user_name` so learning the display name cannot re-key the device.
    pub device_user: String,
    /// `UserPolicy.IsAdministrator` of `user_id`, as `/Users/Me` last answered it; false until it
    /// has, and after the server refused an administrator's request ([`demote`]).
    pub is_administrator: bool,
}

fn table() -> &'static Mutex<HashMap<String, Seat>> {
    static T: OnceLock<Mutex<HashMap<String, Seat>>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(HashMap::new()))
}

fn key(origin: &Origin) -> String {
    origin.base().to_ascii_lowercase()
}

/// Mark `origin` as a Jellyfin server. Idempotent; keeps what was already learned.
pub fn register(origin: &Origin) {
    if let Ok(mut t) = table().lock() {
        t.entry(key(origin)).or_default();
    }
}

/// Mark `origin` as Jellyfin with what a sign-in already established.
pub fn register_with(origin: &Origin, seat: Seat) {
    if let Ok(mut t) = table().lock() {
        let admin = seat.is_administrator;
        if t.insert(key(origin), seat).is_some_and(|old| old.is_administrator) != admin {
            REVISION.fetch_add(1, Ordering::Relaxed);
        }
    }
}

pub fn forget(origin: &Origin) {
    if let Ok(mut t) = table().lock() {
        if t.remove(&key(origin)).is_some_and(|old| old.is_administrator) {
            REVISION.fetch_add(1, Ordering::Relaxed);
        }
    }
}

pub fn is_jf(origin: &Origin) -> bool {
    table().lock().map(|t| t.contains_key(&key(origin))).unwrap_or(false)
}

pub fn get(origin: &Origin) -> Option<Seat> {
    table().lock().ok()?.get(&key(origin)).cloned()
}

/// Apply `f` to the seat in place; no-op for an origin that is not Jellyfin.
pub fn update(origin: &Origin, f: impl FnOnce(&mut Seat)) {
    if let Ok(mut t) = table().lock() {
        if let Some(s) = t.get_mut(&key(origin)) {
            f(s);
        }
    }
}

/// Moves whenever a seat's administrator bit changes, so a page listing the admin category asks
/// [`administrator`] again only then.
static REVISION: AtomicU64 = AtomicU64::new(0);

pub fn revision() -> u64 {
    REVISION.load(Ordering::Relaxed)
}

/// Record whether `user_id` administers the server at `origin`, when that user is the seat's. With
/// [`register_with`], the one way the bit changes: both move [`REVISION`] when it does.
pub(crate) fn set_administrator(origin: &Origin, user_id: &str, admin: bool) {
    let id = super::ids::normalize(user_id);
    update(origin, |s| {
        if super::ids::normalize(&s.user_id) == id && s.is_administrator != admin {
            s.is_administrator = admin;
            REVISION.fetch_add(1, Ordering::Relaxed);
        }
    });
}

/// Record what a `/Users/Me` answer says of its user's rights, when that user is the seat's.
pub fn note_policy(origin: &Origin, me: &super::models::UserDto) {
    set_administrator(origin, &me.id, me.policy.is_administrator);
}

/// The server at `server` refused `user_id` an administrator's request (401 or 403): they are not
/// one any more, whatever `/Users/Me` said earlier. Whoever signed in there since keeps their bit.
pub(crate) fn demote(server: &str, user_id: &str) {
    if let Some(origin) = Origin::parse(server) {
        set_administrator(&origin, user_id, false);
    }
}

/// Whether the signed-in Jellyfin user administers their server: false signed out, and until
/// `/Users/Me` has said so for this user at this seat.
pub fn administrator() -> bool {
    let Some(live) = super::store::current() else { return false };
    let id = super::ids::normalize(&live.user_id);
    live.origin().and_then(|o| get(&o))
        .is_some_and(|s| s.is_administrator && !id.is_empty() && super::ids::normalize(&s.user_id) == id)
}

/// Is ANY Jellyfin seat registered — the UI's "this install speaks Jellyfin" question.
pub fn any() -> bool {
    table().lock().map(|t| !t.is_empty()).unwrap_or(false)
}

/// `user_id` signed in at `server`, an administrator of it or not, for a test; put back on drop.
/// The caller holds `testlock::serial()`.
#[cfg(test)]
pub(crate) struct AdministratorForTest {
    origin: Origin,
    _signed_in: Option<super::preferences::LiveSignInForTest>,
}

#[cfg(test)]
impl AdministratorForTest {
    pub(crate) fn new(server: &str, user_id: &str, admin: bool) -> Self {
        let signed_in = super::preferences::LiveSignInForTest::new(server, user_id);
        let mut fixture = Self::seat_only(server, user_id, admin);
        fixture._signed_in = Some(signed_in);
        fixture
    }

    /// `user_id`'s seat at `server` and nothing else: whoever is signed in (or nobody) stays.
    pub(crate) fn seat_only(server: &str, user_id: &str, admin: bool) -> Self {
        let origin = Origin::parse(server).expect("a test server URL");
        register_with(&origin, Seat { user_id: user_id.into(), is_administrator: admin, ..Default::default() });
        Self { origin, _signed_in: None }
    }
}

#[cfg(test)]
impl Drop for AdministratorForTest {
    fn drop(&mut self) {
        forget(&self.origin);
    }
}

#[cfg(test)]
pub fn reset_for_test() {
    if let Ok(mut t) = table().lock() {
        t.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seat_is_keyed_by_the_whole_origin() {
        let _g = nj_base::testlock::serial();
        reset_for_test();
        let a = Origin::parse("http://10.0.0.2:8096").unwrap();
        let other_port = Origin::parse("http://10.0.0.2:32400").unwrap();
        let other_scheme = Origin::parse("https://10.0.0.2:8096").unwrap();
        register(&a);
        assert!(is_jf(&a));
        assert!(!is_jf(&other_port) && !is_jf(&other_scheme));
        update(&a, |s| s.user_id = "u1".into());
        register(&a);
        assert_eq!(get(&a).unwrap().user_id, "u1", "re-registering keeps what was learned");
        forget(&a);
        assert!(!is_jf(&a));
    }

    /// The administrator bit is the signed-in user's, as `/Users/Me` said it, and a refusal ends it.
    #[test]
    fn the_administrator_is_the_signed_in_user_as_users_me_says() {
        let _g = nj_base::testlock::serial();
        reset_for_test();
        let user = "eeee0000-eeee-0000-eeee-0000eeee0000";
        let fixture = AdministratorForTest::new("http://10.0.0.2:8096", user, false);
        let origin = Origin::parse("http://10.0.0.2:8096").unwrap();
        assert!(!administrator(), "not until the server says so");
        let me = |id: &str, admin: bool| super::super::models::UserDto { id: id.into(),
            policy: super::super::models::UserPolicy { is_administrator: admin, ..Default::default() }, ..Default::default() };
        let before = revision();
        note_policy(&origin, &me("ffff0000ffff0000ffff0000ffff0000", true));
        assert!(!administrator(), "another user's answer says nothing of this one");
        assert_eq!(revision(), before);
        note_policy(&origin, &me("EEEE0000EEEE0000EEEE0000EEEE0000", true));
        assert!(administrator(), "the same user, however the server spells the id");
        assert_ne!(revision(), before, "a page listing the category hears of it");
        demote("http://10.0.0.2:8096", "ffff0000ffff0000ffff0000ffff0000");
        assert!(administrator(), "another user's refusal says nothing of this one");
        demote("http://10.0.0.2:8096", user);
        assert!(!administrator(), "a refused request ends it");
        drop(fixture);
    }

    /// **An administrator's seat says nothing of anyone else's sign-in.** The seat outlives a
    /// sign-out and a switch to another server or user, and must not list the category for them.
    #[test]
    fn an_administrator_seat_left_behind_is_not_the_signed_in_user() {
        let _g = nj_base::testlock::serial();
        reset_for_test();
        let (x, admin) = ("http://10.0.0.2:8096", "eeee0000eeee0000eeee0000eeee0000");
        let _left = AdministratorForTest::seat_only(x, admin, true);
        {
            let _nobody = super::super::preferences::LiveSignInForTest::nobody();
            assert!(!administrator(), "signed out");
        }
        {
            let _plain = AdministratorForTest::new("http://10.0.0.3:8096", "dddd0000dddd0000dddd0000dddd0000", false);
            assert!(!administrator(), "a plain user signed in at another server");
        }
        {
            let _other = super::super::preferences::LiveSignInForTest::new(x, "dddd0000dddd0000dddd0000dddd0000");
            assert!(!administrator(), "another user signed in at the same server");
        }
        let _back = super::super::preferences::LiveSignInForTest::new(x, admin);
        assert!(administrator(), "the administrator, signed in again");
    }
}
