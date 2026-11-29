//! **The Jellyfin sign-in this install keeps**: which server, and the access token it minted for
//! this television. Kept inside the session record (`session::set_jellyfin_sign_in`), so on a
//! television it reaches the DB8 helper with the Plex credentials; read once at boot and replaced
//! on every sign-in. Its own file (`paths::jellyfin_candidates`, 0600, the session file's atomic
//! door) is the fallback for a record that cannot take it, and the one earlier builds wrote.
//!
//! The process also holds the live copy ([`current`]), because the account chip and the sign-out
//! path ask "who is signed in" every frame and must not read storage to answer it. Only [`load`]
//! and the memory writers ([`set_live`], [`remember`], [`activate`], [`forget_user`]) change it,
//! so a test that never calls them sees nobody signed in. The storage half ([`persist`],
//! [`erase`]) is IO and belongs on the storage worker.
//!
//! **More than one user of the same server** can be kept ([`Roster`]): every sign-in this
//! television has made, each with its own token and DeviceId basis, and which of them is
//! active. The record is written so that an OLDER build reading it still finds a sign-in: the
//! active user's own fields stay at the top level, exactly where a version-1 record kept them,
//! and the whole list rides beside them under `users` — a field an older build ignores. A
//! version-1 record reads back as a roster of one.
//!
//! **The server survives a sign-out** ([`RecentServer`]): its address, name and id — never a
//! token or a user — stay behind when the last user signs out, so the sign-in screen can offer
//! it as *Recent*. Only Delete all local data ([`forget_everything`] + [`erase`]) removes it. A
//! record holding nothing else carries no top-level sign-in fields, so no build reads it as one.
//!
//! **A server's reverse proxy headers** ([`ServerHeaders`], Settings > Account > Reverse Proxy
//! Headers) are kept here too, per server address, beside the token they may be as secret as; like
//! the plaintext answers they outlive every sign-out (the server needs them to sign anyone in
//! again) and go only with Delete all local data. Every write to the live roster hands them to the
//! transports (`nj_net::net::proxy_headers`, [`project_headers`]).
//!
//! **A profile's PIN** ([`ProfilePin`], Settings > Account > Require PIN for this profile) is a
//! field of that user's own entry, so it is kept where their token is (the protected half of the
//! session record) and goes with them: signing them out, or Delete all local data, removes it.
//! A sign-in the server refused is not a sign-out: the user is forgotten but their PIN is kept
//! for their next sign-in ([`forget_refused`]). It is a salted PBKDF2 verifier, never the digits.
//! The wrong-PIN back-off ([`pin_wait`]) and which profile has been let in past its PIN
//! ([`profile_open`], [`profile_locked`]) are this process's alone.
use super::auth::SignedIn;
use super::seat::Seat;
use crate::catalog::session::Session;
use crate::catalog::Origin;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;

/// The record shape this build writes: version 2 is version 1's fields for the ACTIVE user plus
/// `users`, the whole roster.
const VERSION: u32 = 2;

/// At most this many users are kept. A sign-in past it replaces the user signed in longest ago.
pub const MAX_USERS: usize = 12;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stored {
    #[serde(default)]
    pub version: u32,
    /// `Origin::base()` of the server — scheme, host and port, never a path.
    pub server: String,
    pub token: String,
    pub user_id: String,
    #[serde(default)]
    pub user_name: String,
    #[serde(default)]
    pub server_id: String,
    #[serde(default)]
    pub server_name: String,
    #[serde(default)]
    pub server_version: String,
    /// The DeviceId basis the token was minted under ([`Seat::device_user`]). Restored verbatim:
    /// a different basis would present the token from a device the server never issued it to.
    #[serde(default)]
    pub device_user: String,
    /// profiles-library slice: Require PIN for this profile, its verifier; absent while off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pin: Option<ProfilePin>,
}

// ---- profiles-library slice: Require PIN for this profile
/// **A profile's PIN as something a PIN is checked against, never the PIN** (Litefin's
/// `pinManager`, which keeps a salted digest per user): `session::PinVerifier`'s salted
/// PBKDF2-HMAC-SHA-256, the Plex Home PIN's verifier. Its `Debug` names no salt or hash, so a
/// [`Stored`] printed anywhere carries neither.
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ProfilePin(pub crate::catalog::session::PinVerifier);

impl ProfilePin {
    /// A verifier for `digits` under a fresh salt. Slow by design (PBKDF2): call it off the frame
    /// thread.
    pub fn new(digits: &str) -> Self {
        Self(crate::catalog::session::PinVerifier::new(digits))
    }

    /// Do `digits` reproduce this verifier? Slow by design, as [`ProfilePin::new`].
    pub fn verify(&self, digits: &str) -> bool {
        self.0.verify(digits)
    }
}

impl std::fmt::Debug for ProfilePin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ProfilePin(..)")
    }
}

impl PartialEq for ProfilePin {
    fn eq(&self, other: &Self) -> bool {
        (&self.0.salt, &self.0.hash, self.0.iters) == (&other.0.salt, &other.0.hash, other.0.iters)
    }
}

impl Eq for ProfilePin {}
// ---- end profiles-library slice

impl Stored {
    /// The profile key this user's pins, searches and offsets are filed under.
    pub fn profile_key(&self) -> String {
        crate::catalog::session::jellyfin_profile_key(&super::ids::normalize(&self.user_id))
    }

    pub fn new(origin: &Origin, s: &SignedIn) -> Self {
        Self {
            version: VERSION,
            server: origin.base(),
            token: s.token.clone(),
            user_id: s.user_id.clone(),
            user_name: s.user_name.clone(),
            server_id: s.server_id.clone(),
            server_name: s.server_name.clone(),
            server_version: s.server_version.clone(),
            device_user: s.device_user.clone(),
            pin: None,
        }
    }

    pub fn origin(&self) -> Option<Origin> {
        Origin::parse(&self.server)
    }

    pub fn seat(&self) -> Seat {
        Seat {
            user_id: self.user_id.clone(),
            server_id: super::ids::normalize(&self.server_id),
            server_name: self.server_name.clone(),
            server_version: self.server_version.clone(),
            user_name: self.user_name.clone(),
            device_user: self.device_user.clone(),
            // learned from `/Users/Me` once the server is installed (`seat::note_policy`)
            is_administrator: false,
        }
    }

    fn usable(&self) -> bool {
        !self.token.is_empty() && self.origin().is_some()
    }

    /// Whether `self` and `other` are the same person on the same server — the roster's identity.
    /// The server is compared by origin AND by its own id when both know it, so one server reached
    /// at two addresses is still one server's user.
    pub fn same_user(&self, other: &Stored) -> bool {
        let ids = |a: &str, b: &str| super::ids::normalize(a) == super::ids::normalize(b);
        let same_server = self.server == other.server
            || (!self.server_id.is_empty() && !other.server_id.is_empty() && ids(&self.server_id, &other.server_id));
        same_server && !self.user_id.is_empty() && ids(&self.user_id, &other.user_id)
    }
}

/// **The server this television last signed in to**: what names it and reaches it, nothing that
/// signs anyone in. Kept after a sign-out for the sign-in screen's *Recent* row.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentServer {
    /// `Origin::base()` of the server.
    pub server: String,
    #[serde(default)]
    pub server_id: String,
    #[serde(default)]
    pub server_name: String,
}

impl RecentServer {
    fn of(s: &Stored) -> Self {
        Self { server: s.server.clone(), server_id: s.server_id.clone(), server_name: s.server_name.clone() }
    }

    pub fn origin(&self) -> Option<Origin> {
        Origin::parse(&self.server)
    }
}

/// **The person's answer about connecting to one Jellyfin server without encryption** — by the
/// server's own id (normalized) AND the exact plaintext origin they were asked about, so the same
/// server at another address, or another server at this one, is asked again. No user, no token:
/// it outlives every sign-out, and only Delete all local data (or Settings) removes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaintextAllow {
    pub server_id: String,
    /// `Origin::base()` of the plaintext origin.
    pub server: String,
    #[serde(default)]
    pub server_name: String,
    pub allowed: bool,
}

// ---- connection-features slice: Reverse Proxy Headers
/// One extra request header for a server: Litefin's `{key, value, enabled}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyHeader {
    pub name: String,
    #[serde(default)]
    pub value: String,
    #[serde(default = "enabled_by_default")]
    pub enabled: bool,
}

fn enabled_by_default() -> bool {
    true
}

/// The reverse proxy headers of the server at `server` (`Origin::base()`), in the order the
/// person added them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerHeaders {
    pub server: String,
    #[serde(default)]
    pub headers: Vec<ProxyHeader>,
}
// ---- end connection-features slice

/// **Every Jellyfin user this television keeps a sign-in for**, which one is active, and the
/// server signed in to last.
///
/// Ordered most recently signed in first; `active` indexes `users` and is `None` while nobody is
/// signed in (a roster of users kept for the who's-watching picker, with none of them chosen yet).
/// `recent` outlives the users: signing everyone out leaves it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Roster {
    pub users: Vec<Stored>,
    pub active: Option<usize>,
    pub recent: Option<RecentServer>,
    /// The person's answers about unencrypted connections, one per (server, origin).
    pub plaintext: Vec<PlaintextAllow>,
    /// connection-features slice: each server's reverse proxy headers, one entry per address.
    pub headers: Vec<ServerHeaders>,
    /// profiles-library slice: the PINs of users whose sign-in the server refused
    /// ([`Roster::forget_refused`]), each a [`Stored`] holding only who it is and the PIN, until
    /// they sign in again ([`Roster::remember`] gives it back).
    pub refused_pins: Vec<Stored>,
}

impl Roster {
    /// The active user, if any.
    pub fn current(&self) -> Option<&Stored> {
        self.active.and_then(|i| self.users.get(i))
    }

    /// Keep `s` and make it the active user: it replaces the same user's older sign-in (a fresh
    /// token) and moves to the front. Past [`MAX_USERS`] the user at the back is dropped. Answers
    /// the sign-ins it pushed out, whose tokens this television no longer holds.
    pub fn remember(&mut self, s: Stored) -> Vec<Stored> {
        let (mut gone, kept): (Vec<Stored>, Vec<Stored>) = std::mem::take(&mut self.users).into_iter().partition(|u| u.same_user(&s));
        self.users = kept;
        // profiles-library slice: a fresh sign-in of a user kept here keeps their profile's PIN
        let refused = self.refused_pins.iter().position(|p| p.same_user(&s)).map(|i| self.refused_pins.remove(i));
        let s = Stored { pin: s.pin.clone().or_else(|| gone.iter().find_map(|u| u.pin.clone())).or(refused.and_then(|p| p.pin)), ..s };
        self.recent = Some(RecentServer::of(&s));
        self.users.insert(0, s);
        gone.extend(self.users.drain(MAX_USERS.min(self.users.len())..));
        self.active = Some(0);
        gone
    }

    /// Make the kept user `user_id` (on `server`) the active one. `false` when no such user is kept.
    pub fn activate(&mut self, server: &str, user_id: &str) -> bool {
        let probe = Stored { server: server.to_owned(), user_id: user_id.to_owned(), ..Stored::default() };
        match self.users.iter().position(|u| u.same_user(&probe)) {
            Some(i) => {
                self.active = Some(i);
                true
            }
            None => false,
        }
    }

    /// Stop keeping the user `user_id` (on `server`). The active one leaves nobody active.
    pub fn forget(&mut self, server: &str, user_id: &str) -> bool {
        let probe = Stored { server: server.to_owned(), user_id: user_id.to_owned(), ..Stored::default() };
        let Some(i) = self.users.iter().position(|u| u.same_user(&probe)) else { return false };
        self.users.remove(i);
        self.active = match self.active {
            Some(a) if a == i => None,
            Some(a) if a > i => Some(a - 1),
            a => a,
        };
        true
    }

    /// profiles-library slice: stop keeping a user whose sign-in the server refused (revoked, or
    /// expired), keeping their profile's PIN for when they sign in again: a refused token is not a
    /// sign-out, which is what takes a PIN away.
    pub fn forget_refused(&mut self, server: &str, user_id: &str) -> bool {
        let probe = Stored { server: server.to_owned(), user_id: user_id.to_owned(), ..Stored::default() };
        let kept = self.users.iter().find(|u| u.same_user(&probe)).and_then(|u| {
            let pin = u.pin.clone()?;
            Some(Stored { server: u.server.clone(), server_id: u.server_id.clone(), user_id: u.user_id.clone(), pin: Some(pin),
                ..Stored::default() })
        });
        if let Some(kept) = kept {
            self.refused_pins.retain(|p| !p.same_user(&kept));
            self.refused_pins.push(kept);
            let over = self.refused_pins.len().saturating_sub(MAX_USERS);
            self.refused_pins.drain(..over);
        }
        self.forget(server, user_id)
    }

    /// Sign every user out and keep only the server signed in to last.
    pub fn sign_out_all(&mut self) {
        self.users.clear();
        self.active = None;
    }

    /// The record this roster is kept as: the active user's fields at the top (where a version-1
    /// reader looks), the whole list under `users`, the last server under `recent_server`. With no
    /// users it is `version` and `recent_server` alone — no field an older build reads as a
    /// sign-in. `None` when there is nothing at all to keep.
    fn to_value(&self) -> Option<serde_json::Value> {
        let recent = self.recent.as_ref().map(serde_json::to_value).transpose().ok()?;
        let plaintext = (!self.plaintext.is_empty()).then(|| serde_json::to_value(&self.plaintext).ok()).flatten();
        // connection-features slice
        let headers = (!self.headers.is_empty()).then(|| serde_json::to_value(&self.headers).ok()).flatten();
        // profiles-library slice
        let refused = (!self.refused_pins.is_empty()).then(|| serde_json::to_value(&self.refused_pins).ok()).flatten();
        if self.users.is_empty() {
            if recent.is_none() && plaintext.is_none() && headers.is_none() && refused.is_none() {
                return None;
            }
            let mut value = serde_json::json!({ "version": VERSION });
            let object = value.as_object_mut()?;
            if let Some(recent) = recent {
                object.insert("recent_server".into(), recent);
            }
            if let Some(plaintext) = plaintext {
                object.insert("plaintext".into(), plaintext);
            }
            if let Some(headers) = headers {
                object.insert("proxy_headers".into(), headers);
            }
            if let Some(refused) = refused {
                object.insert("refused_pins".into(), refused);
            }
            return Some(value);
        }
        let top = self.current().cloned().unwrap_or_default();
        let mut value = serde_json::to_value(Stored { version: VERSION, ..top }).ok()?;
        let users: Vec<Stored> = self.users.iter().map(|u| Stored { version: VERSION, ..u.clone() }).collect();
        let object = value.as_object_mut()?;
        object.insert("users".into(), serde_json::to_value(users).ok()?);
        if let Some(recent) = recent {
            object.insert("recent_server".into(), recent);
        }
        if let Some(plaintext) = plaintext {
            object.insert("plaintext".into(), plaintext);
        }
        if let Some(headers) = headers {
            object.insert("proxy_headers".into(), headers);
        }
        if let Some(refused) = refused {
            object.insert("refused_pins".into(), refused);
        }
        Some(value)
    }

    /// Read a kept record of either version. A version-1 record is a roster of one, active; in a
    /// version-2 record the active user is the one whose fields sit at the top. Entries without a
    /// token or a server are not anyone and are dropped. A record without `recent_server` (one
    /// written before it existed) takes the active user's server, else the newest user's.
    fn from_value(value: &serde_json::Value) -> Option<Roster> {
        let top = serde_json::from_value::<Stored>(value.clone()).ok();
        let listed = value
            .get("users")
            .and_then(|u| serde_json::from_value::<Vec<Stored>>(u.clone()).ok())
            .unwrap_or_default();
        let mut users: Vec<Stored> = if listed.is_empty() { top.iter().cloned().collect() } else { listed };
        users.retain(Stored::usable);
        users.truncate(MAX_USERS);
        let active = top.filter(Stored::usable).and_then(|t| users.iter().position(|u| u.same_user(&t)));
        let recent = value
            .get("recent_server")
            .and_then(|r| serde_json::from_value::<RecentServer>(r.clone()).ok())
            .filter(|r| r.origin().is_some())
            .or_else(|| active.or(if users.is_empty() { None } else { Some(0) }).map(|i| RecentServer::of(&users[i])));
        let plaintext: Vec<PlaintextAllow> = value
            .get("plaintext")
            .and_then(|p| serde_json::from_value::<Vec<PlaintextAllow>>(p.clone()).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|p| !p.server_id.is_empty() && Origin::parse(&p.server).is_some())
            .collect();
        // connection-features slice: an entry with no server address is no server's
        let headers: Vec<ServerHeaders> = value
            .get("proxy_headers")
            .and_then(|h| serde_json::from_value::<Vec<ServerHeaders>>(h.clone()).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|h| Origin::parse(&h.server).is_some() && !h.headers.is_empty())
            .collect();
        // profiles-library slice: a kept PIN names its user
        let refused_pins: Vec<Stored> = value
            .get("refused_pins")
            .and_then(|r| serde_json::from_value::<Vec<Stored>>(r.clone()).ok())
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.pin.is_some() && !p.user_id.is_empty())
            .collect();
        if users.is_empty() && recent.is_none() && plaintext.is_empty() && headers.is_empty() && refused_pins.is_empty() {
            return None;
        }
        Some(Roster { users, active, recent, plaintext, headers, refused_pins })
    }
}

static ROSTER: Mutex<Roster> =
    Mutex::new(Roster { users: Vec::new(), active: None, recent: None, plaintext: Vec::new(), headers: Vec::new(),
        refused_pins: Vec::new() });

/// Moves on every write to the live roster ([`changed`]), so a reader that keeps an answer about
/// the active user can tell, from one atomic load, that it has to ask again.
static GENERATION: AtomicU32 = AtomicU32::new(0);

/// The live roster's [`GENERATION`].
pub fn generation() -> u32 {
    GENERATION.load(Ordering::Acquire)
}

/// Set for a run whose live roster is not the one kept on this television (the `jfaccount` dev
/// trigger's injected account): [`persist`] and [`erase`] then write nothing, so that run can
/// neither replace the kept sign-ins nor keep its own.
static MEMORY_ONLY: AtomicBool = AtomicBool::new(false);

/// Keep this run's roster in memory only ([`MEMORY_ONLY`]); `false` writes again.
pub fn set_memory_only(on: bool) {
    MEMORY_ONLY.store(on, Ordering::Release);
}

fn memory_only() -> bool {
    let on = MEMORY_ONLY.load(Ordering::Acquire);
    if on {
        nj_base::eventlog::log("jf: this run's sign-in is held in memory only - nothing is written");
    }
    on
}

/// Every change to the live roster goes through here, so the profile key the rest of the app
/// files history under (`session::current_profile_key`) always names the active user.
fn with_roster<T>(f: impl FnOnce(&mut Roster) -> T) -> T {
    let mut roster = ROSTER.lock().unwrap_or_else(|e| e.into_inner());
    let out = f(&mut roster);
    let active = roster.current().map(|u| super::ids::normalize(&u.user_id));
    crate::catalog::session::set_jellyfin_profile(active.as_deref());
    out
}

/// [`with_roster`] for a write: moves [`GENERATION`] once the change is in place, and hands the
/// proxy headers to the transports.
fn changed<T>(f: impl FnOnce(&mut Roster) -> T) -> T {
    let out = with_roster(|r| {
        let was = r.current().map(Stored::profile_key); // profiles-library slice
        let out = f(r);
        project_headers(r);
        let now = r.current().map(Stored::profile_key);
        if now != was {
            relock_unless(now);
        }
        out
    });
    GENERATION.fetch_add(1, Ordering::AcqRel);
    out
}

// ---- connection-features slice: Reverse Proxy Headers
/// The roster's proxy headers, the enabled ones, as the transports' table
/// (`nj_net::net::proxy_headers`, which also drops an invalid pair and registers each value for
/// redaction). The names alone are logged.
///
/// While the sign-in page's lookup tries one typed address ([`trying_sign_in`]), the headers kept
/// for it go to every address tried that [`reaches`] allows. A plain-http origin's go to it only
/// where the person allowed a Jellyfin token to ([`plaintext_headers_allowed`]), asked as each
/// request is built.
fn project_headers(r: &Roster) {
    nj_net::net::proxy_headers::gate_plaintext(plaintext_headers_allowed);
    let mut table: Vec<(Origin, Vec<(String, String)>)> = r
        .headers
        .iter()
        .filter_map(|h| {
            let pairs: Vec<(String, String)> =
                h.headers.iter().filter(|p| p.enabled).map(|p| (p.name.clone(), p.value.clone())).collect();
            Some((Origin::parse(&h.server)?, pairs))
        })
        .collect();
    if let (_, Some((key, tried))) = &*TRYING.lock().unwrap_or_else(|e| e.into_inner()) {
        if let Some(pairs) = table.iter().find(|(o, _)| o.base() == *key).map(|(_, p)| p.clone()) {
            let to: Vec<&Origin> = tried.iter().filter(|o| reaches(key, o)).collect();
            table.retain(|(o, _)| !to.contains(&o));
            table.extend(to.into_iter().map(|o| (o.clone(), pairs.clone())));
        }
    }
    let before = nj_net::net::proxy_headers::server_count();
    nj_net::net::proxy_headers::replace(&table);
    let after = nj_net::net::proxy_headers::server_count();
    if before != after {
        nj_base::eventlog::log(&format!("jf: reverse proxy headers in use for {after} server(s)"));
    }
}

/// May a header set cross plain http to `origin`? Its values are typically a gateway's secrets,
/// so only where the person allowed credentials to go: a developer build, a live grant for that
/// exact origin (`catalog::grant`), or their kept answer allowing it, so the identity re-proof
/// that mints the grant again at boot and after a network change (`jf::plaintext::admit`) gets
/// through a gateway that wants them. Never on the anonymous probe before the first consent.
fn plaintext_headers_allowed(origin: &Origin) -> bool {
    headers_may_cross(crate::catalog::CredentialPolicy::build(), origin)
}

fn headers_may_cross(policy: crate::catalog::CredentialPolicy, origin: &Origin) -> bool {
    // the roster is read directly, not through `with_roster`: this runs as each request is built
    crate::catalog::grant::allowed_under(policy, origin) || {
        let base = origin.base();
        ROSTER.lock().unwrap_or_else(|e| e.into_inner()).plaintext.iter().any(|p| p.allowed && p.server == base)
    }
}

/// The reverse proxy headers kept for the server at `server` (`Origin::base()`).
pub fn headers_for(server: &str) -> Vec<ProxyHeader> {
    with_roster(|r| r.headers.iter().find(|h| h.server == server).map(|h| h.headers.clone()).unwrap_or_default())
}

/// Keep `headers` for the server at `server`, replacing what it had; none removes its entry.
/// Memory only (the transports see it at once); [`persist`] writes it.
pub fn set_headers(server: &str, headers: Vec<ProxyHeader>) {
    changed(|r| {
        r.headers.retain(|h| h.server != server);
        if !headers.is_empty() {
            r.headers.push(ServerHeaders { server: server.to_owned(), headers });
        }
    });
}

/// The address the sign-in page last opened Reverse Proxy Headers for (its *Proxy Headers*
/// button, Litefin's server step), as typed: a gateway in front of a server refuses its first
/// request without them, so they are set before anyone is signed in to it.
static SIGN_IN_SERVER: Mutex<Option<RecentServer>> = Mutex::new(None);

/// The sign-in page asks for the headers of the address typed as `typed`, kept under `server`
/// (`Origin::base()`, its [`sign_in_key`]), before signing in to it.
pub fn set_sign_in_server(server: &str, typed: &str) {
    let asked = RecentServer { server: server.to_owned(), server_name: typed.trim().to_owned(), ..Default::default() };
    *SIGN_IN_SERVER.lock().unwrap_or_else(|e| e.into_inner()) = Some(asked);
}

/// The address the sign-in page asked about ([`set_sign_in_server`]), named as typed: what its
/// Proxy Headers configures, whoever else is signed in (*Add a user* can change the server).
pub fn sign_in_server() -> Option<RecentServer> {
    SIGN_IN_SERVER.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// The server a Settings page about "this server" means: the active user's; with nobody signed
/// in, the address the sign-in page asked about ([`sign_in_server`]).
pub fn this_server() -> Option<RecentServer> {
    with_roster(|r| r.current().map(RecentServer::of)).or_else(sign_in_server)
}

/// The number of the sign-in's latest lookup, and while it tries them, one typed address's
/// candidates (`jf::address`, in the order the sign-in tries them) with the one of them its headers
/// are kept under. The number is what lets only that lookup settle them: a lookup the page
/// abandoned (BACK while connecting) keeps running on its worker after a newer Connect began.
static TRYING: Mutex<(u64, Option<(String, Vec<Origin>)>)> = Mutex::new((0, None));

/// Which of one typed address's `candidates` the sign-in page keeps its headers under: the first
/// that has some (they moved to the one that answered before, [`settle_sign_in`]), else the first.
/// Litefin finds a server's headers by the address typed, whatever its scheme.
pub fn sign_in_key(candidates: &[Origin]) -> Option<String> {
    let kept = with_roster(|r| candidates.iter().map(Origin::base).find(|b| r.headers.iter().any(|h| h.server == *b)));
    kept.or_else(|| candidates.first().map(Origin::base))
}

/// May the headers kept under the sign-in key `key` go to the candidate `to`? Not when that drops
/// the encryption they were kept under: a bare domain's candidates mix https and plain http, and a
/// gateway's secret set for the https one must not cross the network in the clear. A plain-http
/// key's headers go to every candidate, none of which is less protected than it.
fn reaches(key: &str, to: &Origin) -> bool {
    to.is_tls() || !Origin::parse(key).is_some_and(|k| k.is_tls())
}

/// The sign-in's lookup is about to try `candidates`: the headers kept under their
/// [`sign_in_key`] go to each of them [`reaches`] allows until [`settle_sign_in`] is called with
/// the lookup number this returns. A newer lookup takes the slot over from an older one.
#[must_use]
pub fn trying_sign_in(candidates: &[Origin]) -> u64 {
    let key = sign_in_key(candidates);
    let lookup = {
        let mut trying = TRYING.lock().unwrap_or_else(|e| e.into_inner());
        trying.0 += 1;
        trying.1 = key.map(|key| (key, candidates.to_vec()));
        trying.0
    };
    with_roster(|r| project_headers(r));
    lookup
}

/// The lookup numbered `lookup` is over. The address that `answered` keeps the headers from now
/// on (moved there and stored) when they could go to it ([`reaches`]); otherwise they stay where
/// they were. Either way the other candidates get them no more. A lookup a newer one replaced
/// settles nothing.
pub fn settle_sign_in(lookup: u64, answered: Option<&Origin>) {
    let open = {
        let mut trying = TRYING.lock().unwrap_or_else(|e| e.into_inner());
        if trying.0 == lookup { trying.1.take() } else { None }
    };
    let Some((key, _)) = open else { return };
    let to = answered.filter(|o| reaches(&key, o)).map(Origin::base).filter(|to| *to != key);
    let moved = changed(|r| {
        let (Some(to), Some(at)) = (to, r.headers.iter().position(|h| h.server == key)) else { return false };
        let mut entry = r.headers.remove(at);
        r.headers.retain(|h| h.server != to);
        entry.server = to;
        r.headers.push(entry);
        true
    });
    if moved {
        let _ = persist(&roster());
    }
}

/// The proxy headers the roster holds now, held for the transports past [`forget_everything`]:
/// Delete all local data's sign-outs go out after the roster is gone, and a gateway in front of
/// the server refuses them without its headers.
pub fn hold_headers() -> std::sync::Arc<HeldHeaders> {
    std::sync::Arc::new(HeldHeaders(with_roster(|r| r.headers.clone())))
}

/// [`hold_headers`]' headers. Once the last clone drops (the last sign-out sent), the transports
/// hold what the live roster holds again.
pub struct HeldHeaders(Vec<ServerHeaders>);

impl HeldHeaders {
    /// The held headers back in the transports' table, after the roster that kept them went.
    pub fn reinstate(&self) {
        project_headers(&Roster { headers: self.0.clone(), ..Roster::default() });
    }
}

impl Drop for HeldHeaders {
    fn drop(&mut self) {
        with_roster(|r| project_headers(r));
    }
}
// ---- end connection-features slice

/// Make `s` the sign-in this process runs on, keeping it in the roster (`None`: nobody is signed
/// in and no user is kept; the server signed in to last stays, for *Recent*). Memory only.
pub fn set_live(s: Option<Stored>) {
    changed(|r| match s {
        Some(s) => {
            r.remember(s);
        }
        None => r.sign_out_all(),
    });
}

/// Forget every user AND the server signed in to last — Delete all local data. Memory only; the
/// caller removes the stored copies ([`erase`]).
pub fn forget_everything() {
    // connection-features slice
    TRYING.lock().unwrap_or_else(|e| e.into_inner()).1 = None;
    changed(|r| *r = Roster::default());
    // connection-features slice
    *SIGN_IN_SERVER.lock().unwrap_or_else(|e| e.into_inner()) = None;
    lock_profiles(); // profiles-library slice: nobody is let in any more
}

/// The server signed in to last, kept through a sign-out for the sign-in screen's *Recent* row.
pub fn recent_server() -> Option<RecentServer> {
    with_roster(|r| r.recent.clone())
}

/// The person's answer about the server `server_id` (normalized) at `origin`, if they gave one.
pub fn plaintext_choice(server_id: &str, origin: &Origin) -> Option<bool> {
    let base = origin.base();
    with_roster(|r| r.plaintext.iter().find(|p| p.server_id == server_id && p.server == base).map(|p| p.allowed))
}

/// Record the person's answer about `server_id` at `origin`. Memory only; [`persist`] writes it.
pub fn set_plaintext(server_id: &str, server_name: &str, origin: &Origin, allowed: bool) {
    let base = origin.base();
    with_roster(|r| {
        r.plaintext.retain(|p| !(p.server_id == server_id && p.server == base));
        r.plaintext.push(PlaintextAllow { server_id: server_id.to_owned(), server: base, server_name: server_name.to_owned(), allowed });
    });
}

/// Every answer given, for Settings' *Unencrypted connections*.
pub fn plaintext_answers() -> Vec<PlaintextAllow> {
    with_roster(|r| r.plaintext.clone())
}

/// Keep `s` beside the users already kept and make it the active one, answering the sign-ins it
/// pushed out ([`Roster::remember`]). Memory only.
pub fn remember(s: Stored) -> Vec<Stored> {
    changed(|r| r.remember(s))
}

/// Make the kept user `user_id` on `server` the active one. Memory only.
pub fn activate(server: &str, user_id: &str) -> bool {
    changed(|r| r.activate(server, user_id))
}

/// Stop keeping the user `user_id` on `server`. Memory only; [`persist`] writes the result.
pub fn forget_user(server: &str, user_id: &str) -> bool {
    changed(|r| r.forget(server, user_id))
}

/// profiles-library slice: [`forget_user`] for a sign-in the server refused, which keeps the
/// user's PIN for their next sign-in ([`Roster::forget_refused`]). Memory only.
pub fn forget_refused(server: &str, user_id: &str) -> bool {
    changed(|r| r.forget_refused(server, user_id))
}

/// Every user kept, most recently signed in first, and which one is active.
pub fn roster() -> Roster {
    with_roster(|r| r.clone())
}

/// The sign-in this process is running on, if it is a Jellyfin one.
pub fn current() -> Option<Stored> {
    with_roster(|r| r.current().cloned())
}

/// The name the account chip shows while a Jellyfin sign-in is live.
pub fn signed_in_name() -> Option<String> {
    current().map(|s| if s.user_name.is_empty() { s.server_name } else { s.user_name })
}

// ---- profiles-library slice: Require PIN for this profile
/// Give the kept user `user_id` (on `server`) the PIN `pin`, or none. Memory only; [`persist`]
/// writes it. `false` when no such user is kept.
pub fn set_pin(server: &str, user_id: &str, pin: Option<ProfilePin>) -> bool {
    let probe = Stored { server: server.to_owned(), user_id: user_id.to_owned(), ..Stored::default() };
    changed(|r| match r.users.iter_mut().find(|u| u.same_user(&probe)) {
        Some(user) => {
            user.pin = pin;
            true
        }
        None => false,
    })
}

/// Wrong PINs in a row before the pad makes the next try wait ([`PIN_WAIT_MS`]).
pub const PIN_TRIES: u32 = 5;
/// How long the pad waits after [`PIN_TRIES`] wrong PINs in a row, in frame milliseconds.
pub const PIN_WAIT_MS: u32 = 30_000;

/// Each profile's wrong PINs in a row and when its wait ends (frame ms), by profile key. This
/// process's alone: a relaunch starts the count afresh. A convenience lock like Litefin's (which
/// keeps no count at all), not a guard against someone who can relaunch the app.
static PIN_FAILS: Mutex<Vec<(String, u32, u32)>> = Mutex::new(Vec::new());

/// How long the pad for the profile `key` still waits at frame time `now`, in ms; 0 for none.
pub fn pin_wait(key: &str, now: u32) -> u32 {
    let fails = PIN_FAILS.lock().unwrap_or_else(|e| e.into_inner());
    fails.iter().find(|(k, ..)| k == key).map_or(0, |&(_, _, until)| until.saturating_sub(now))
}

/// A wrong PIN for the profile `key` at frame time `now`: the wait it starts, 0 until the
/// [`PIN_TRIES`]th in a row (and each one after it) starts [`PIN_WAIT_MS`].
pub fn pin_failed(key: &str, now: u32) -> u32 {
    let mut fails = PIN_FAILS.lock().unwrap_or_else(|e| e.into_inner());
    let at = match fails.iter().position(|(k, ..)| k == key) {
        Some(at) => at,
        None => {
            fails.push((key.to_owned(), 0, 0));
            fails.len() - 1
        }
    };
    let entry = &mut fails[at];
    entry.1 += 1;
    if entry.1 >= PIN_TRIES {
        entry.2 = now.saturating_add(PIN_WAIT_MS);
        PIN_WAIT_MS
    } else {
        0
    }
}

/// The right PIN for the profile `key`: its count starts again.
pub fn pin_passed(key: &str) {
    PIN_FAILS.lock().unwrap_or_else(|e| e.into_inner()).retain(|(k, ..)| k != key);
}

/// The one profile let in past its PIN since the app started or last came back
/// ([`lock_profiles`]), by key: its PIN was entered or set at this television ([`pin_entered`]),
/// and it is the active profile or on its way to being it. Every other profile with a PIN waits
/// for it, so the app starts locked, and another profile becoming the active one locks it again
/// ([`changed`]).
static LET_IN: Mutex<Option<String>> = Mutex::new(None);

/// The PIN of the profile `key` was entered (or set) here: the app may go on as it.
pub fn pin_entered(key: &str) {
    *LET_IN.lock().unwrap_or_else(|e| e.into_inner()) = Some(key.to_owned());
}

/// Every profile with a PIN waits for it again (the app back from the background).
pub fn lock_profiles() {
    *LET_IN.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// May the app go on as `user` without asking their PIN? Yes without one, else only once it was
/// entered ([`pin_entered`]). Every way into a kept user checks this (`app::jf_login::pick_user`;
/// a fresh sign-in, through [`profile_locked`] in `app::bridge::follow_auth_landing`).
pub fn profile_open(user: &Stored) -> bool {
    user.pin.is_none() || LET_IN.lock().unwrap_or_else(|e| e.into_inner()).as_deref() == Some(user.profile_key().as_str())
}

/// Does the active profile wait for its PIN?
pub fn profile_locked() -> bool {
    current().is_some_and(|u| !profile_open(&u))
}

/// Another profile became the active one: the one let in stays so only if it is that profile.
fn relock_unless(active: Option<String>) {
    let mut let_in = LET_IN.lock().unwrap_or_else(|e| e.into_inner());
    if *let_in != active {
        *let_in = None;
    }
}
// ---- end profiles-library slice

fn candidates() -> Vec<PathBuf> {
    nj_base::paths::jellyfin_candidates()
}

/// Read the kept roster — the one `session` (the record boot just loaded) carries, else the first
/// file candidate holding a usable one — and make it the live one. Answers the active user.
pub fn load(session: &Session) -> Option<Stored> {
    let roster = from_session(session).or_else(|| load_from(&candidates())).unwrap_or_default();
    let active = roster.current().cloned();
    changed(|r| *r = roster);
    active
}

/// Keep `roster` in the session record, else in the first file candidate that takes it; a roster
/// with nothing to keep, not even a recent server, removes every copy ([`erase`]). `false` when neither held it: the sign-ins still hold
/// for this run, they just will not survive a restart.
pub fn persist(roster: &Roster) -> bool {
    if memory_only() {
        return true;
    }
    let Some(value) = roster.to_value() else {
        erase();
        return true;
    };
    let in_record = crate::catalog::session::set_jellyfin_sign_in(Some(value.clone()));
    let ok = if in_record {
        // A file copy left behind would be one more token at rest, and stale at the next sign-in.
        forget_at(&candidates());
        true
    } else {
        nj_base::eventlog::log("jf: the session record did not take the sign-in — trying its own file");
        save_to(&candidates(), &value)
    };
    if !ok {
        nj_base::eventlog::log("jf: the sign-in could not be saved — it lasts until the app closes");
    }
    ok
}

/// Remove every stored copy.
pub fn erase() {
    if memory_only() {
        return;
    }
    let _ = crate::catalog::session::set_jellyfin_sign_in(None);
    forget_at(&candidates());
}

fn from_session(session: &Session) -> Option<Roster> {
    Roster::from_value(crate::catalog::session::jellyfin_sign_in(session)?)
}

fn load_from(paths: &[PathBuf]) -> Option<Roster> {
    paths.iter().find_map(|p| {
        let bytes = std::fs::read(p).ok()?;
        Roster::from_value(&serde_json::from_slice::<serde_json::Value>(&bytes).ok()?)
    })
}

fn save_to(paths: &[PathBuf], value: &serde_json::Value) -> bool {
    let Ok(json) = serde_json::to_vec_pretty(value) else { return false };
    for (i, p) in paths.iter().enumerate() {
        if crate::catalog::session::write_atomic(p, &json).is_ok() {
            // A copy left at a better candidate would win the next `load` over this one.
            forget_at(&paths[..i]);
            return true;
        }
    }
    false
}

fn forget_at(paths: &[PathBuf]) {
    for p in paths {
        let _ = std::fs::remove_file(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signed_in() -> SignedIn {
        SignedIn {
            token: "tok".into(),
            user_id: "u1".into(),
            user_name: "Cursor".into(),
            server_id: "AB-CD".into(),
            server_name: "Home".into(),
            server_version: "12.0.0".into(),
            device_user: "cursor".into(),
        }
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("nj-store-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_saved_sign_in_reads_back_whole_and_private() {
        use std::os::unix::fs::PermissionsExt;
        let d = temp_dir("roundtrip");
        let origin = Origin::parse("http://10.0.0.2:8096").unwrap();
        let s = Stored::new(&origin, &signed_in());
        let paths = [d.join("jellyfin.json")];
        let mut roster = Roster::default();
        roster.remember(s.clone());
        assert!(save_to(&paths, &roster.to_value().unwrap()));
        let back = load_from(&paths).unwrap();
        assert_eq!(back, roster);
        let back = back.current().unwrap().clone();
        assert_eq!(back, s);
        assert_eq!(back.origin().unwrap().base(), "http://10.0.0.2:8096");
        assert_eq!(back.seat().server_id, "abcd");
        let mode = std::fs::metadata(&paths[0]).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "a token at rest is private");
        forget_at(&paths);
        assert!(load_from(&paths).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_save_skips_a_candidate_it_cannot_write_and_replaces_the_stale_copy() {
        let d = temp_dir("fallback");
        let origin = Origin::parse("https://jf.example:443").unwrap();
        let stale = Stored { token: "old".into(), ..Stored::new(&origin, &signed_in()) };
        let first = d.join("first.json");
        std::fs::write(&first, serde_json::to_vec(&stale).unwrap()).unwrap();
        let paths = [d.join("missing-dir").join("x.json"), first.clone(), d.join("second.json")];
        let mut fresh = Roster::default();
        fresh.remember(Stored::new(&origin, &signed_in()));
        assert!(save_to(&paths, &fresh.to_value().unwrap()));
        assert_eq!(load_from(&paths).unwrap().current().unwrap().token, "tok");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_sign_in_kept_in_the_session_record_survives_a_reload_and_goes_with_erase() {
        use crate::catalog::session;
        let _g = nj_base::testlock::serial();
        let t = session::TempSession::new("jf-store");
        let s = Stored::new(&Origin::parse("http://10.0.0.2:8096").unwrap(), &signed_in());
        assert!(session::set_jellyfin_sign_in(Some(serde_json::to_value(&s).unwrap())));
        let on_disk: serde_json::Value = serde_json::from_slice(&std::fs::read(t.path()).unwrap()).unwrap();
        assert_eq!(on_disk["client_id"], "cid-test", "the rest of the record is kept");
        assert_eq!(on_disk["jellyfin"]["token"], "tok");
        assert_eq!(from_session(&session::load()).and_then(|r| r.current().cloned()), Some(s.clone()));
        assert!(session::set_jellyfin_sign_in(Some(serde_json::to_value(&s).unwrap())),
            "the same sign-in again is already held");
        assert!(session::set_jellyfin_sign_in(None));
        assert!(from_session(&session::load()).is_none());
        let on_disk: serde_json::Value = serde_json::from_slice(&std::fs::read(t.path()).unwrap()).unwrap();
        assert!(on_disk.get("jellyfin").is_none());
    }

    #[test]
    fn a_record_with_nothing_readable_does_not_take_a_sign_in() {
        use crate::catalog::session;
        let _g = nj_base::testlock::serial();
        let _t = session::TempSession::new("jf-store-empty");
        session::save(&session::Session::default());
        let s = Stored::new(&Origin::parse("http://10.0.0.2:8096").unwrap(), &signed_in());
        assert!(!session::set_jellyfin_sign_in(Some(serde_json::to_value(&s).unwrap())),
            "without a client_id the record may be a session that failed to read");
    }

    /// A run whose roster is held in memory only (the `jfaccount` dev trigger's injected account)
    /// neither replaces the sign-ins kept in the record nor erases them: a sign-out or a plaintext
    /// answer made in it persists nothing.
    #[test]
    fn a_memory_only_run_leaves_the_kept_sign_ins_alone() {
        use crate::catalog::session;
        let _g = nj_base::testlock::serial();
        let t = session::TempSession::new("jf-store-memory-only");
        let kept = Stored::new(&Origin::parse("http://10.0.0.2:8096").unwrap(), &signed_in());
        assert!(session::set_jellyfin_sign_in(Some(serde_json::to_value(&kept).unwrap())));
        let before = std::fs::read(t.path()).unwrap();
        struct Off;
        impl Drop for Off { fn drop(&mut self) { set_memory_only(false); } }
        let _off = Off;
        set_memory_only(true);
        let mut dev = Roster::default();
        dev.remember(user("dev", "t-dev"));
        assert!(persist(&dev), "the run goes on as if it were kept");
        assert!(persist(&Roster::default()));
        erase();
        assert_eq!(std::fs::read(t.path()).unwrap(), before, "the record is untouched");
        set_memory_only(false);
        assert!(persist(&dev));
        assert_ne!(std::fs::read(t.path()).unwrap(), before, "a run that keeps its roster writes it");
    }

    fn user(id: &str, token: &str) -> Stored {
        Stored {
            token: token.into(),
            user_id: id.into(),
            user_name: id.to_uppercase(),
            device_user: id.into(),
            ..Stored::new(&Origin::parse("http://10.0.0.2:8096").unwrap(), &signed_in())
        }
    }

    /// A record an earlier build wrote — one sign-in, no `users` — is a roster of one, active.
    #[test]
    fn a_version_one_record_is_a_roster_of_one() {
        let v1 = serde_json::json!({"version":1,"server":"http://10.0.0.2:8096","token":"tok","user_id":"u1",
            "user_name":"Cursor","server_id":"AB-CD","server_name":"Home","server_version":"12.0.0","device_user":"cursor"});
        let r = Roster::from_value(&v1).unwrap();
        assert_eq!(r.users.len(), 1);
        assert_eq!(r.current().unwrap().token, "tok");
    }

    /// The record keeps the ACTIVE user's sign-in where a version-1 reader looks, so going back to
    /// an older build keeps that user signed in instead of signing everyone out.
    #[test]
    fn an_older_build_reading_the_record_finds_the_active_user() {
        let mut r = Roster::default();
        r.remember(user("alex", "t-alex"));
        r.remember(user("sam", "t-sam"));
        assert!(r.activate("http://10.0.0.2:8096", "alex"));
        let value = r.to_value().unwrap();
        let as_v1: Stored = serde_json::from_value(value.clone()).unwrap();
        assert_eq!((as_v1.user_id.as_str(), as_v1.token.as_str()), ("alex", "t-alex"));
        assert!(as_v1.usable());
        assert_eq!(Roster::from_value(&value).unwrap(), r, "and this build reads the whole roster back");
    }

    /// Signing a user in again refreshes their token in place and brings them to the front; a
    /// different user joins the list; past the limit the oldest one goes.
    #[test]
    fn remembering_replaces_the_same_user_and_keeps_the_others() {
        let mut r = Roster::default();
        r.remember(user("alex", "t1"));
        r.remember(user("sam", "t2"));
        r.remember(user("alex", "t3"));
        let order: Vec<(&str, &str)> = r.users.iter().map(|u| (u.user_id.as_str(), u.token.as_str())).collect();
        assert_eq!(order, [("alex", "t3"), ("sam", "t2")]);
        assert_eq!(r.current().unwrap().user_id, "alex");
        for i in 0..MAX_USERS + 3 {
            r.remember(user(&format!("u{i}"), "t"));
        }
        assert_eq!(r.users.len(), MAX_USERS);
        assert!(r.users.iter().all(|u| u.user_id != "sam"), "the user signed in longest ago went");
    }

    /// What a sign-in pushed out is answered, so its token can be revoked at the server rather
    /// than left valid there with nobody on this television holding it: the same user's older
    /// sign-in, and the user signed in longest ago once more than [`MAX_USERS`] are kept.
    #[test]
    fn remembering_answers_the_sign_ins_it_pushed_out() {
        let mut r = Roster::default();
        assert!(r.remember(user("alex", "t1")).is_empty());
        assert!(r.remember(user("sam", "t2")).is_empty());
        let gone = r.remember(user("alex", "t3"));
        assert_eq!(gone.iter().map(|u| u.token.as_str()).collect::<Vec<_>>(), ["t1"]);
        for i in 0..MAX_USERS - 2 {
            assert!(r.remember(user(&format!("u{i}"), "t")).is_empty(), "{i}");
        }
        let gone = r.remember(user("new", "tn"));
        assert_eq!(gone.iter().map(|u| u.user_id.as_str()).collect::<Vec<_>>(), ["sam"]);
        assert_eq!(r.users.len(), MAX_USERS);
    }

    /// Switching makes another kept user active; forgetting the active one leaves nobody active
    /// and the rest kept; an unknown user changes nothing.
    #[test]
    fn activating_and_forgetting_move_the_active_user() {
        let mut r = Roster::default();
        r.remember(user("alex", "ta"));
        r.remember(user("sam", "ts"));
        assert!(r.activate("http://10.0.0.2:8096", "alex"));
        assert_eq!(r.current().unwrap().user_id, "alex");
        assert!(!r.activate("http://10.0.0.2:8096", "nobody"));
        assert!(!r.activate("http://10.9.9.9:8096", "sam"), "another server's user is not this one");
        assert!(r.forget("http://10.0.0.2:8096", "alex"));
        assert!(r.current().is_none());
        assert_eq!(r.users.len(), 1);
        assert!(r.activate("http://10.0.0.2:8096", "sam"));
        assert!(r.forget("http://10.0.0.2:8096", "sam"));
        let value = r.to_value().unwrap();
        assert!(value.get("users").is_none() && value.get("token").is_none(), "no user is kept: {value}");
        assert_eq!(value["recent_server"]["server"], "http://10.0.0.2:8096", "only the server is");
        assert!(Roster::default().to_value().is_none(), "an empty roster keeps nothing");
    }

    /// A kept user with no token is not anyone, in either version of the record.
    #[test]
    fn a_roster_drops_users_without_a_token() {
        let value = serde_json::json!({"version":2,"server":"http://10.0.0.2:8096","token":"ta","user_id":"alex",
            "users":[{"server":"http://10.0.0.2:8096","token":"ta","user_id":"alex"},
                     {"server":"http://10.0.0.2:8096","token":"","user_id":"sam"}]});
        let r = Roster::from_value(&value).unwrap();
        assert_eq!(r.users.len(), 1);
        assert_eq!(r.current().unwrap().user_id, "alex");
    }

    /// The live roster: a sign-in is kept beside the others, `set_live(None)` (today's sign-out)
    /// still forgets every user — but not the server, which only `forget_everything` drops.
    #[test]
    fn the_live_roster_keeps_every_sign_in_until_a_sign_out() {
        let _g = nj_base::testlock::serial();
        forget_everything();
        assert!(recent_server().is_none());
        set_live(Some(user("alex", "ta")));
        remember(user("sam", "ts"));
        assert_eq!(current().unwrap().user_id, "sam");
        assert_eq!(roster().users.len(), 2);
        assert!(activate("http://10.0.0.2:8096", "alex"));
        assert_eq!(current().unwrap().user_id, "alex");
        assert!(forget_user("http://10.0.0.2:8096", "sam"));
        assert_eq!(roster().users.len(), 1);
        set_live(None);
        assert!(current().is_none() && roster().users.is_empty());
        assert_eq!(recent_server().unwrap().server, "http://10.0.0.2:8096");
        forget_everything();
        assert!(recent_server().is_none());
    }

    /// After everyone signs out the record keeps the server and nothing that signs anyone in: no
    /// token, no user, and no top-level field an older build would read as a sign-in.
    #[test]
    fn signing_everyone_out_keeps_only_the_server() {
        let mut r = Roster::default();
        r.remember(user("alex", "ta"));
        r.remember(user("sam", "ts"));
        r.sign_out_all();
        let value = r.to_value().unwrap();
        let text = value.to_string();
        assert!(!text.contains("\"ta\"") && !text.contains("\"ts\"") && !text.contains("alex"), "{text}");
        assert!(serde_json::from_value::<Stored>(value.clone()).is_err(), "an older build sees no sign-in");
        let back = Roster::from_value(&value).unwrap();
        assert!(back.users.is_empty() && back.current().is_none());
        assert_eq!(back.recent, Some(RecentServer {
            server: "http://10.0.0.2:8096".into(), server_id: "AB-CD".into(), server_name: "Home".into() }));
    }

    /// The answers about unencrypted connections are kept per (server, address), outlive every
    /// sign-out in a record with no user and no token, and go with Delete all local data.
    #[test]
    fn plaintext_answers_outlive_a_sign_out_and_go_with_everything() {
        let mut r = Roster::default();
        r.remember(user("alex", "ta"));
        r.plaintext.push(PlaintextAllow { server_id: "abcd".into(), server: "http://10.0.0.2:8096".into(),
            server_name: "Home".into(), allowed: true });
        r.sign_out_all();
        let value = r.to_value().unwrap();
        assert!(value.get("token").is_none() && value.get("users").is_none(), "{value}");
        let back = Roster::from_value(&value).unwrap();
        assert_eq!(back.plaintext, r.plaintext);
        let mut only = Roster::default();
        only.plaintext = r.plaintext.clone();
        assert!(Roster::from_value(&only.to_value().unwrap()).is_some(), "an answer alone is kept");

        let _g = nj_base::testlock::serial();
        forget_everything();
        let origin = Origin::parse("http://10.0.0.2:8096").unwrap();
        assert_eq!(plaintext_choice("abcd", &origin), None);
        set_plaintext("abcd", "Home", &origin, true);
        set_plaintext("abcd", "Home", &origin, false);
        assert_eq!(plaintext_choice("abcd", &origin), Some(false), "one answer per server and address");
        assert_eq!(plaintext_choice("abcd", &Origin::parse("http://10.0.0.3:8096").unwrap()), None, "another address is asked again");
        assert_eq!(plaintext_answers().len(), 1);
        forget_everything();
        assert!(plaintext_answers().is_empty());
    }

    /// **A header set crosses plain http only where the person allowed a token to**: in a store
    /// build, not to a plaintext origin the person has not allowed (the anonymous probe before the
    /// consent included), to it once its consented grant is live, and to an https origin always;
    /// the transports ask the rule per request, so the grant counts from the moment it is minted.
    /// Their kept answer admits them with no grant live, so the re-proof that mints it again at
    /// boot or after a network change reaches a server behind a gateway that wants them.
    #[test]
    fn proxy_headers_cross_plain_http_only_with_the_consented_grant() {
        use crate::catalog::CredentialPolicy::HttpsOnly;
        let _g = nj_base::testlock::serial();
        crate::catalog::grant::reset_for_test();
        forget_everything();
        let plain = Origin::parse("http://192.168.1.20:8096").unwrap();
        assert!(!headers_may_cross(HttpsOnly, &plain), "no grant: nothing over plain http");
        assert!(headers_may_cross(HttpsOnly, &Origin::parse("https://jf.example.org:443").unwrap()));
        crate::catalog::grant::mint_jellyfin(crate::catalog::grant::scope(), "abc", &plain).unwrap();
        assert!(headers_may_cross(HttpsOnly, &plain), "the consented grant admits them");
        assert!(!headers_may_cross(HttpsOnly, &Origin::parse("http://192.168.1.21:8096").unwrap()), "that origin alone");
        crate::catalog::grant::identity_changed();
        assert!(!headers_may_cross(HttpsOnly, &plain), "and they stop with it");
        set_plaintext("abc", "Living Room", &plain, false);
        assert!(!headers_may_cross(HttpsOnly, &plain), "a kept no admits nothing");
        set_plaintext("abc", "Living Room", &plain, true);
        crate::catalog::grant::network_changed();
        assert!(headers_may_cross(HttpsOnly, &plain), "a kept yes admits them before the re-proof mints the grant");
        assert!(!headers_may_cross(HttpsOnly, &Origin::parse("http://192.168.1.20:8097").unwrap()), "for that origin alone");
        crate::catalog::grant::reset_for_test();
        forget_everything();
        set_headers(&plain.base(), vec![ProxyHeader { name: "P-Access-Token".into(), value: "p-token-1".into(), enabled: true }]);
        let sent = nj_net::net::proxy_headers::lines_for(&plain);
        assert_eq!(sent.is_empty(), crate::catalog::CredentialPolicy::build() == HttpsOnly,
            "the transports ask the build's rule: a developer build sends them, as it sends a token: {sent:?}");
        forget_everything();
    }

    /// connection-features slice: a server's reverse proxy headers are kept in the record per
    /// address, outlive a sign-out in a record with no user and no token, read back whole, go
    /// with Delete all local data, and reach the transports for that address alone, the enabled
    /// ones only.
    #[test]
    fn proxy_headers_are_kept_per_server_and_reach_the_transports() {
        let _g = nj_base::testlock::serial();
        let header = |name: &str, value: &str, enabled| ProxyHeader { name: name.into(), value: value.into(), enabled };
        let mut r = Roster::default();
        r.remember(user("alex", "ta"));
        r.headers.push(ServerHeaders { server: "http://10.0.0.2:8096".into(),
            headers: vec![header("CF-Access-Client-Id", "id-1", true), header("X-Off", "off-value", false)] });
        r.sign_out_all();
        let value = r.to_value().unwrap();
        assert!(value.get("token").is_none() && value.get("users").is_none(), "{value}");
        assert_eq!(Roster::from_value(&value).unwrap().headers, r.headers, "kept through a sign-out");
        let mut only = Roster::default();
        only.headers = r.headers.clone();
        assert_eq!(Roster::from_value(&only.to_value().unwrap()).unwrap().headers, r.headers, "headers alone are kept");
        let legacy = serde_json::json!({"version":2,"proxy_headers":[{"server":"http://10.0.0.2:8096","headers":[{"name":"A-B"}]},
            {"server":"","headers":[{"name":"C"}]}]});
        let read = Roster::from_value(&legacy).unwrap().headers;
        assert_eq!(read.len(), 1, "an entry with no address is dropped");
        assert!(read[0].headers[0].enabled && read[0].headers[0].value.is_empty(), "absent fields read as Litefin's defaults");

        forget_everything();
        let origin = Origin::parse("http://10.0.0.2:8096").unwrap();
        set_headers("http://10.0.0.2:8096", r.headers[0].headers.clone());
        assert_eq!(headers_for("http://10.0.0.2:8096").len(), 2);
        assert_eq!(nj_net::net::proxy_headers::lines_for(&origin), ["CF-Access-Client-Id: id-1"], "the enabled one only");
        assert!(nj_net::net::proxy_headers::lines_for(&Origin::parse("http://10.0.0.3:8096").unwrap()).is_empty());
        set_headers("http://10.0.0.2:8096", Vec::new());
        assert!(roster().headers.is_empty() && nj_net::net::proxy_headers::lines_for(&origin).is_empty(), "none removes the entry");
        set_headers("http://10.0.0.2:8096", r.headers[0].headers.clone());
        forget_everything();
        assert!(nj_net::net::proxy_headers::lines_for(&origin).is_empty(), "Delete all local data takes them");
    }

    /// A record written before `recent_server` existed still offers its server as *Recent*.
    #[test]
    fn an_earlier_record_offers_its_server_as_recent() {
        let v1 = serde_json::json!({"version":1,"server":"http://10.0.0.2:8096","token":"tok","user_id":"u1",
            "server_name":"Home"});
        let r = Roster::from_value(&v1).unwrap();
        assert_eq!(r.recent.unwrap().server_name, "Home");
    }

    /// The active Jellyfin user is the profile every per-user list is filed under: switching
    /// moves the key, signing everyone out clears it.
    #[test]
    fn each_jellyfin_user_files_history_under_their_own_key() {
        use crate::catalog::session::current_profile_key;
        let _g = nj_base::testlock::serial();
        let (alex, sam) = (user("alex", "ta"), user("sam", "ts"));
        assert_ne!(alex.profile_key(), sam.profile_key());
        set_live(Some(alex.clone()));
        assert_eq!(current_profile_key(), alex.profile_key());
        remember(sam.clone());
        assert_eq!(current_profile_key(), sam.profile_key());
        assert!(activate("http://10.0.0.2:8096", "alex"));
        assert_eq!(current_profile_key(), alex.profile_key());
        set_live(None);
        let after = current_profile_key();
        assert!(after != alex.profile_key() && after != sam.profile_key(), "nobody is active: {after}");
        forget_everything();
    }

    /// An install upgraded from one Jellyfin user kept that user's history under the empty key; it
    /// becomes the active user's, list by list, and never over a list that user already has.
    #[test]
    fn earlier_history_becomes_the_active_users_and_never_overwrites_theirs() {
        use crate::catalog::session::{adopt_unscoped_profile, HomePins, LastLibrary, RecentSearches, Session};
        let key = user("alex", "ta").profile_key();
        let s = Session {
            home_pins: vec![HomePins { user: String::new(), asked: true, ..Default::default() }],
            recent_searches: vec![
                RecentSearches { user: String::new(), terms: vec!["old".into()], ..Default::default() },
                RecentSearches { user: key.clone(), terms: vec!["mine".into()], ..Default::default() },
            ],
            last_library: vec![LastLibrary { user: "jf-someone-else".into(), ..Default::default() }],
            ..Default::default()
        };
        let next = adopt_unscoped_profile(&s, &key).expect("the pins move");
        assert_eq!(next.home_pins[0].user, key);
        assert!(next.pins_for(&key).is_some_and(|p| p.asked), "the answer moved with the pins");
        let mine: Vec<_> = next.recent_searches.iter().filter(|r| r.user == key).collect();
        assert_eq!(mine.len(), 1, "their own searches stay theirs alone");
        assert_eq!(mine[0].terms, ["mine"]);
        assert_eq!(next.last_library[0].user, "jf-someone-else");
        assert!(adopt_unscoped_profile(&next, &key).is_none(), "nothing left to move");
        assert!(adopt_unscoped_profile(&s, "").is_none());
    }

    #[test]
    fn a_file_without_a_token_or_server_is_nobody() {
        let d = temp_dir("unusable");
        let p = d.join("jellyfin.json");
        std::fs::write(&p, br#"{"server":"http://10.0.0.2:8096","token":"","user_id":"u"}"#).unwrap();
        assert!(load_from(std::slice::from_ref(&p)).is_none());
        std::fs::write(&p, br#"{"server":"","token":"t","user_id":"u"}"#).unwrap();
        assert!(load_from(std::slice::from_ref(&p)).is_none());
        std::fs::write(&p, b"not json").unwrap();
        assert!(load_from(std::slice::from_ref(&p)).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    // ---- profiles-library slice

    /// **A profile's PIN at rest is its salted verifier, never the digits**: it is kept on the
    /// user's own entry in the session record's protected half, reads back whole and still answers
    /// for the digits, and an older build's record without one reads as no PIN.
    #[test]
    fn a_profile_pin_is_kept_as_a_salted_verifier_with_the_sign_in() {
        use crate::catalog::session;
        const DIGITS: &str = "7395"; // test digits, no one's PIN
        let _g = nj_base::testlock::serial();
        let t = session::TempSession::new("jf-store-pin");
        forget_everything();
        let alex = user("alex", "ta");
        set_live(Some(alex.clone()));
        assert!(set_pin(&alex.server, &alex.user_id, Some(ProfilePin::new(DIGITS))));
        assert!(!set_pin(&alex.server, "nobody", None), "only a kept user has a PIN");
        assert!(persist(&roster()));
        let text = String::from_utf8(std::fs::read(t.path()).unwrap()).unwrap();
        assert!(!text.contains(&format!("\"{DIGITS}\"")), "the digits are not kept: {text}");
        let on_disk: serde_json::Value = serde_json::from_str(&text).unwrap();
        let pin = &on_disk["jellyfin"]["users"][0]["pin"];
        let mut keys: Vec<&str> = pin.as_object().unwrap().keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["hash", "iters", "salt"], "a salt, a hash and a count: {pin}");
        assert_eq!(pin["salt"].as_str().unwrap().len(), 32);
        let back = from_session(&session::load()).and_then(|r| r.current().cloned()).unwrap();
        assert!(back.pin.as_ref().is_some_and(|p| p.verify(DIGITS) && !p.verify("7396")));
        assert_eq!(format!("{back:?}").matches("ProfilePin(..)").count(), 1, "its Debug names no salt or hash");
        let older: Stored = serde_json::from_value(serde_json::json!({"server": alex.server, "token": "t", "user_id": "u"})).unwrap();
        assert!(older.pin.is_none());
        forget_everything();
    }

    /// The PIN is the user's: a fresh sign-in of the same person keeps it, signing them out takes
    /// it away, and Delete all local data takes every one.
    #[test]
    fn a_profile_pin_goes_with_its_user() {
        let _g = nj_base::testlock::serial();
        forget_everything();
        let (alex, sam) = (user("alex", "ta"), user("sam", "ts"));
        remember(sam.clone());
        remember(alex.clone());
        let pin = ProfilePin::new("2468");
        assert!(set_pin(&alex.server, &alex.user_id, Some(pin.clone())));
        remember(Stored { token: "ta2".into(), ..alex.clone() });
        assert_eq!(current().and_then(|u| u.pin), Some(pin), "a fresh sign-in keeps the PIN");
        assert_eq!(roster().users.iter().find(|u| u.user_id == sam.user_id).unwrap().pin, None, "only theirs");
        assert!(forget_user(&alex.server, &alex.user_id));
        remember(alex.clone());
        assert_eq!(current().and_then(|u| u.pin), None, "signed out, the PIN went with them");
        set_pin(&sam.server, &sam.user_id, Some(ProfilePin::new("1357")));
        forget_everything();
        assert!(roster().users.is_empty(), "Delete all local data keeps no one, and no PIN");
    }

    /// The fifth wrong PIN in a row starts the wait, each wrong one after it starts it again, the
    /// wait runs out on the frame clock, and the right PIN starts the count afresh.
    #[test]
    fn wrong_pins_in_a_row_start_a_wait() {
        let _g = nj_base::testlock::serial();
        let key = "jf:store-backoff";
        pin_passed(key);
        for _ in 1..PIN_TRIES {
            assert_eq!(pin_failed(key, 1_000), 0);
        }
        assert_eq!(pin_wait(key, 1_000), 0, "no wait before the last try");
        assert_eq!(pin_failed(key, 1_000), PIN_WAIT_MS);
        assert_eq!(pin_wait(key, 2_000), PIN_WAIT_MS - 1_000);
        assert_eq!(pin_wait("jf:someone-else", 2_000), 0, "each profile counts its own");
        assert_eq!(pin_wait(key, 1_000 + PIN_WAIT_MS), 0);
        assert_eq!(pin_failed(key, 40_000), PIN_WAIT_MS, "a wrong PIN after the wait waits again");
        pin_passed(key);
        assert_eq!(pin_wait(key, 40_001), 0);
        assert_eq!(pin_failed(key, 40_001), 0, "the count starts afresh");
        pin_passed(key);
    }

    /// **A profile with a PIN waits for it until it is entered**, and only that profile is let in:
    /// the app back from the background locks it again, and so does another profile becoming the
    /// active one in between; a kept user who is not the active one is open only once their own
    /// PIN was entered (a pick on Who's watching), and never through another's.
    #[test]
    fn only_the_profile_whose_pin_was_entered_is_let_in() {
        let _g = nj_base::testlock::serial();
        forget_everything();
        lock_profiles();
        let (alex, sam) = (user("alex", "ta"), user("sam", "ts"));
        remember(sam.clone());
        set_live(Some(alex.clone()));
        assert!(!profile_locked(), "no PIN, nothing to wait for");
        set_pin(&alex.server, &alex.user_id, Some(ProfilePin::new("2468")));
        set_pin(&sam.server, &sam.user_id, Some(ProfilePin::new("1357")));
        assert!(profile_locked(), "a PIN is asked for until it is entered");
        let kept = |name: &Stored| roster().users.into_iter().find(|u| u.user_id == name.user_id).unwrap();
        pin_entered(&alex.profile_key());
        assert!(!profile_locked() && profile_open(&kept(&alex)));
        assert!(!profile_open(&kept(&sam)), "Alex's PIN opens nobody else");
        lock_profiles();
        assert!(profile_locked(), "back from the background it is asked again");
        pin_entered(&alex.profile_key());
        set_pin(&alex.server, &alex.user_id, Some(ProfilePin::new("2469")));
        assert!(!profile_locked(), "a write that leaves Alex active keeps them let in");
        assert!(activate(&sam.server, &sam.user_id) && activate(&alex.server, &alex.user_id));
        assert!(profile_locked(), "Sam was active in between: Alex waits again");
        pin_entered(&sam.profile_key());
        assert!(profile_open(&kept(&sam)) && profile_locked(), "Sam's PIN, entered on the way to Sam, opens Sam alone");
        assert!(activate(&sam.server, &sam.user_id));
        assert!(!profile_locked(), "and Sam goes on as themselves");
        forget_everything();
        assert!(!profile_open(&Stored { pin: Some(ProfilePin::new("1357")), ..sam }), "Delete all local data lets no one in");
    }

    /// **A sign-in the server refused keeps its PIN**: the user is no longer kept, but their PIN
    /// waits, at rest in the record, for their next sign-in, which takes it back; signing them out
    /// then takes it away, and Delete all local data takes any still waiting.
    #[test]
    fn a_refused_sign_in_keeps_its_pin_for_the_next_one() {
        use crate::catalog::session;
        let _g = nj_base::testlock::serial();
        let _t = session::TempSession::new("jf-store-refused-pin");
        forget_everything();
        let (alex, sam) = (user("alex", "ta"), user("sam", "ts"));
        remember(sam.clone());
        remember(alex.clone());
        let pin = ProfilePin::new("2468");
        assert!(set_pin(&alex.server, &alex.user_id, Some(pin.clone())));
        assert!(forget_refused(&alex.server, &alex.user_id));
        assert!(forget_refused(&sam.server, &sam.user_id), "Sam had no PIN to keep");
        assert!(roster().users.is_empty(), "neither sign-in is kept");
        assert_eq!(roster().refused_pins.len(), 1, "only Alex's PIN waits");
        assert!(persist(&roster()));
        forget_everything();
        let reloaded = from_session(&session::load()).expect("the PIN keeps the record");
        assert!(reloaded.users.is_empty() && reloaded.refused_pins[0].token.is_empty(), "no token at rest with it");
        changed(|r| *r = reloaded);
        remember(Stored { token: "ta2".into(), ..alex.clone() });
        assert_eq!(current().and_then(|u| u.pin), Some(pin), "signed in again, the PIN is back");
        assert!(roster().refused_pins.is_empty());
        assert!(forget_user(&alex.server, &alex.user_id));
        remember(alex.clone());
        assert_eq!(current().and_then(|u| u.pin), None, "a sign-out still takes it away");
        set_pin(&alex.server, &alex.user_id, Some(ProfilePin::new("1357")));
        forget_refused(&alex.server, &alex.user_id);
        forget_everything();
        assert!(roster().refused_pins.is_empty(), "Delete all local data keeps no PIN");
    }
}
