//! Signing in to a Jellyfin server: the anonymous probe that classifies an address, password and
//! QuickConnect sign-in, and sign-out.
//!
//! Every call goes through an unregistered `plex::Client` for the origin, so it takes the same
//! transport, resolve pin and plaintext-credential authority as everything after it. A password
//! is sent only in the JSON body of `POST /Users/AuthenticateByName` — never in a URL — and
//! [`SignedIn::token`] is the one secret the caller has to keep.
use super::api::Jf;
use super::models::*;
use super::seat;
use crate::http::Method;
use crate::catalog::Origin;
use serde_json::json;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthError {
    /// Nothing answered (or the credential authority refused a plaintext send).
    Unreachable,
    /// Something answered, but not as a Jellyfin server.
    NotJellyfin,
    /// The server has not finished its first-run wizard.
    NotSetUp,
    BadCredentials,
    QuickConnectDisabled,
    /// Any other HTTP status.
    Refused(i32),
    Malformed,
    /// The server speaks only plain http and the person has not allowed sending a credential over
    /// it (`super::plaintext`). Nothing was sent.
    NeedsConsent,
}

/// Refuse, before anything is sent, a credential-bearing request this build would refuse at the
/// transport anyway — so the person is told why, rather than that nothing answered.
fn credential_may_go(origin: &Origin) -> Result<(), AuthError> {
    if crate::catalog::grant::credential_allowed(origin) { Ok(()) } else { Err(AuthError::NeedsConsent) }
}

#[derive(Debug, Clone, Default)]
pub struct SignedIn {
    pub token: String,
    pub user_id: String,
    pub user_name: String,
    pub server_id: String,
    pub server_name: String,
    pub server_version: String,
    /// The DeviceId basis the token was minted under (see [`seat::Seat::device_user`]).
    pub device_user: String,
}

impl SignedIn {
    /// The seat this sign-in establishes for `origin` — register it before installing the client.
    pub fn seat(&self) -> seat::Seat {
        seat::Seat {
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
}

/// Is `origin` a Jellyfin server, and what does it call itself? Anonymous.
pub fn probe(origin: &Origin, client_id: &str) -> Result<PublicSystemInfo, AuthError> {
    let c = crate::catalog::unregistered_client(origin.clone(), "", client_id);
    let r = c
        .jf_send("/System/Info/Public", Method::Get, &[crate::http::ACCEPT_JSON], None)
        .ok_or(AuthError::Unreachable)?;
    if !r.ok() {
        return Err(AuthError::NotJellyfin);
    }
    let info: PublicSystemInfo = serde_json::from_slice(&r.body).map_err(|_| AuthError::NotJellyfin)?;
    if info.id.is_empty() || !info.product_name.to_ascii_lowercase().contains("jellyfin") {
        return Err(AuthError::NotJellyfin);
    }
    if !info.startup_wizard_completed {
        return Err(AuthError::NotSetUp);
    }
    Ok(info)
}

fn finish(info: &PublicSystemInfo, a: AuthenticationResult, device_user: &str) -> Result<SignedIn, AuthError> {
    if a.access_token.is_empty() || a.user.id.is_empty() {
        return Err(AuthError::Malformed);
    }
    Ok(SignedIn {
        token: a.access_token,
        user_id: a.user.id,
        user_name: a.user.name,
        server_id: if a.server_id.is_empty() { info.id.clone() } else { a.server_id },
        server_name: info.server_name.clone(),
        server_version: info.version.clone(),
        device_user: device_user.to_string(),
    })
}

fn status_error(status: i32) -> AuthError {
    match status {
        401 | 403 => AuthError::BadCredentials,
        s => AuthError::Refused(s),
    }
}

/// `POST /Users/AuthenticateByName` — username and password in the body.
pub fn sign_in_with_password(origin: &Origin, client_id: &str, username: &str, password: &str) -> Result<SignedIn, AuthError> {
    credential_may_go(origin)?;
    let info = probe(origin, client_id)?;
    let device_user = username.trim().to_lowercase();
    let c = crate::catalog::unregistered_client(origin.clone(), "", client_id);
    let j = Jf::for_sign_in(&c, &device_user);
    let body = serde_json::to_vec(&json!({ "Username": username.trim(), "Pw": password })).map_err(|_| AuthError::Malformed)?;
    let auth = j.auth_header();
    let r = c
        .jf_send("/Users/AuthenticateByName", Method::Post,
            &[crate::http::ACCEPT_JSON, auth.as_str(), "Content-Type: application/json"], Some(&body))
        .ok_or(AuthError::Unreachable)?;
    if !r.ok() {
        return Err(status_error(r.status));
    }
    let a: AuthenticationResult = serde_json::from_slice(&r.body).map_err(|_| AuthError::Malformed)?;
    finish(&info, a, &device_user)
}

/// A QuickConnect request in flight: show [`Self::code`], poll [`quick_connect_poll`].
#[derive(Debug, Clone)]
pub struct QuickConnect {
    pub code: String,
    secret: String,
    info: PublicSystemInfo,
}

/// `GET /QuickConnect/Enabled` then `POST /QuickConnect/Initiate`.
pub fn quick_connect_start(origin: &Origin, client_id: &str) -> Result<QuickConnect, AuthError> {
    credential_may_go(origin)?;
    let info = probe(origin, client_id)?;
    let c = crate::catalog::unregistered_client(origin.clone(), "", client_id);
    let j = Jf::for_sign_in(&c, "");
    let auth = j.auth_header();
    let headers = [crate::http::ACCEPT_JSON, auth.as_str()];
    let enabled = c.jf_send("/QuickConnect/Enabled", Method::Get, &headers, None).ok_or(AuthError::Unreachable)?;
    if !enabled.ok() || enabled.body.trim_ascii() != b"true" {
        return Err(AuthError::QuickConnectDisabled);
    }
    let r = c.jf_send("/QuickConnect/Initiate", Method::Post, &headers, None).ok_or(AuthError::Unreachable)?;
    if !r.ok() {
        return Err(if r.status == 401 { AuthError::QuickConnectDisabled } else { AuthError::Refused(r.status) });
    }
    let q: QuickConnectResult = serde_json::from_slice(&r.body).map_err(|_| AuthError::Malformed)?;
    if q.secret.is_empty() || q.code.is_empty() {
        return Err(AuthError::Malformed);
    }
    Ok(QuickConnect { code: q.code, secret: q.secret, info })
}

/// One poll: `Ok(None)` while the code is not yet approved, `Ok(Some)` once it is.
pub fn quick_connect_poll(origin: &Origin, client_id: &str, qc: &QuickConnect) -> Result<Option<SignedIn>, AuthError> {
    credential_may_go(origin)?;
    let c = crate::catalog::unregistered_client(origin.clone(), "", client_id);
    let j = Jf::for_sign_in(&c, "");
    let auth = j.auth_header();
    let path = super::api::Q::new("/QuickConnect/Connect").s("secret", &qc.secret).build();
    let r = c.jf_send(&path, Method::Get, &[crate::http::ACCEPT_JSON, auth.as_str()], None).ok_or(AuthError::Unreachable)?;
    if !r.ok() {
        return Err(status_error(r.status));
    }
    let state: QuickConnectResult = serde_json::from_slice(&r.body).map_err(|_| AuthError::Malformed)?;
    if !state.authenticated {
        return Ok(None);
    }
    let body = serde_json::to_vec(&json!({ "Secret": qc.secret })).map_err(|_| AuthError::Malformed)?;
    let r = c
        .jf_send("/Users/AuthenticateWithQuickConnect", Method::Post,
            &[crate::http::ACCEPT_JSON, auth.as_str(), "Content-Type: application/json"], Some(&body))
        .ok_or(AuthError::Unreachable)?;
    if !r.ok() {
        return Err(status_error(r.status));
    }
    let a: AuthenticationResult = serde_json::from_slice(&r.body).map_err(|_| AuthError::Malformed)?;
    finish(&qc.info, a, "").map(Some)
}

/// Someone a server lists on its sign-in screen (`GET /Users/Public`): who they are and whether
/// signing in as them asks for a password. Never a token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublicUser {
    pub id: String,
    pub name: String,
    pub has_password: bool,
}

/// `GET /Users/Public` — the people the server shows on its own sign-in screen. Anonymous. An
/// administrator can hide users from it, so an empty list is an ordinary answer: the caller asks
/// for a username instead.
pub fn public_users(origin: &Origin, client_id: &str) -> Result<Vec<PublicUser>, AuthError> {
    credential_may_go(origin)?;
    let c = crate::catalog::unregistered_client(origin.clone(), "", client_id);
    let j = Jf::for_sign_in(&c, "");
    let auth = j.auth_header();
    let r = c
        .jf_send("/Users/Public", Method::Get, &[crate::http::ACCEPT_JSON, auth.as_str()], None)
        .ok_or(AuthError::Unreachable)?;
    if !r.ok() {
        return Err(AuthError::Refused(r.status));
    }
    parse_public_users(&r.body)
}

fn parse_public_users(body: &[u8]) -> Result<Vec<PublicUser>, AuthError> {
    let users: Vec<UserDto> = serde_json::from_slice(body).map_err(|_| AuthError::Malformed)?;
    Ok(users
        .into_iter()
        .filter(|u| !u.id.is_empty() && !u.name.trim().is_empty())
        .map(|u| PublicUser { id: u.id, name: u.name, has_password: u.has_password })
        .collect())
}

/// Probe each of `candidates` in turn ([`super::address::candidates`]) and answer with the first
/// that is a Jellyfin server. When none is, the most telling failure wins: a server that is not set
/// up says more than one that is not Jellyfin, which says more than silence.
pub fn probe_first(candidates: &[Origin], client_id: &str) -> Result<(Origin, PublicSystemInfo), AuthError> {
    // connection-features slice: the reverse proxy headers kept for the typed address reach each
    // candidate looked at, and stay with the one that answers (`jf::store::trying_sign_in`)
    let lookup = super::store::trying_sign_in(candidates);
    let found = look_up(candidates, client_id);
    super::store::settle_sign_in(lookup, found.as_ref().ok().map(|(origin, _)| origin));
    found
}

/// [`probe_first`]'s lookup.
fn look_up(candidates: &[Origin], client_id: &str) -> Result<(Origin, PublicSystemInfo), AuthError> {
    // connection-features slice: Wake-on-LAN on Server Discovery sends as the lookup starts; with
    // Wake-on-LAN on Startup, a lookup nothing answered waits for the server and looks again
    // (`jf::wol`, Litefin's connect retries). Both off, this is one pass, as before.
    super::wol::on_discovery();
    let first = probe_pass(candidates, client_id);
    if !matches!(first, Err(AuthError::Unreachable)) {
        return first;
    }
    let mut found = None;
    if super::wol::recover(super::wol::Trigger::SignIn, || match probe_pass(candidates, client_id) {
        Err(AuthError::Unreachable) => false,
        other => {
            found = Some(other);
            true
        }
    }) {
        return found.unwrap_or_else(|| probe_pass(candidates, client_id));
    }
    first
}

/// One look at each of `candidates`, [`probe_first`]'s pass.
fn probe_pass(candidates: &[Origin], client_id: &str) -> Result<(Origin, PublicSystemInfo), AuthError> {
    let rank = |e: &AuthError| match e {
        AuthError::NotSetUp => 3,
        AuthError::NotJellyfin => 2,
        AuthError::Unreachable => 0,
        _ => 1,
    };
    let mut worst: Option<AuthError> = None;
    for origin in candidates {
        match probe(origin, client_id) {
            Ok(info) => return Ok((origin.clone(), info)),
            Err(e) => {
                if worst.as_ref().is_none_or(|w| rank(&e) > rank(w)) {
                    worst = Some(e);
                }
            }
        }
    }
    Err(worst.unwrap_or(AuthError::Unreachable))
}

/// How long [`check_token`] waits: it stands in front of a boot, so a server that is off must not
/// hold the app for a full request timeout.
const CHECK_TIMEOUT_S: i32 = 4;

/// Does the server still honour `token` (minted under `device_user`)? `GET /Users/Me`: a 401 is
/// [`AuthError::BadCredentials`] (the sign-in was revoked or has expired), and silence is
/// [`AuthError::Unreachable`]. A 403 is [`AuthError::Refused`], not a dead token: Jellyfin
/// answers a VALID one so outside the user's parental access schedule, or for a remote request
/// with remote access off (`DefaultAuthorizationHandler`). The boot and the who's-watching screen
/// ask before installing a user, so a revoked one is asked to sign in again rather than shown a
/// server that "cannot be reached", and a refused one is kept.
pub fn check_token(origin: &Origin, client_id: &str, token: &str, device_user: &str) -> Result<(), AuthError> {
    credential_may_go(origin)?;
    let c = crate::catalog::unregistered_client(origin.clone(), token, client_id);
    let auth = Jf::for_sign_in(&c, device_user).auth_header();
    match crate::http::request_probe(origin, "/Users/Me", Method::Get, &[crate::http::ACCEPT_JSON, auth.as_str()],
        64 * 1024, CHECK_TIMEOUT_S, None) {
        Err(_) => Err(AuthError::Unreachable),
        Ok(r) if (200..300).contains(&r.status) => Ok(()),
        Ok(r) if r.status == 401 => Err(AuthError::BadCredentials),
        Ok(r) => Err(AuthError::Refused(r.status)),
    }
}

/// [`sign_out`] for a token no registered client holds any more — a sign-out revokes the registry
/// before this worker gets to send. `device_user` is the basis the token was minted under.
pub fn sign_out_detached(origin: &Origin, client_id: &str, token: &str, device_user: &str) -> bool {
    let c = crate::catalog::unregistered_client(origin.clone(), token, client_id);
    Jf::for_sign_in(&c, device_user)
        .status("/Sessions/Logout", Method::Post, None)
        .is_some_and(|s| (200..300).contains(&s))
}

/// `POST /Sessions/Logout` — revoke this device's token on the server. Best effort.
pub fn sign_out(c: &crate::catalog::Client) -> bool {
    match c.jf() {
        Some(j) => j.status("/Sessions/Logout", Method::Post, None).is_some_and(|s| (200..300).contains(&s)),
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The server's own list: names and whether a password is asked, entries without an id or a
    /// name dropped, and anything that is not that list a malformed answer.
    #[test]
    fn a_public_user_list_reads_names_and_password_flags() {
        let body = br#"[{"Name":"Alex","Id":"a1","HasPassword":true},{"Name":"Kids","Id":"k2","HasPassword":false},
            {"Name":"","Id":"x"},{"Name":"Ghost"}]"#;
        let users = parse_public_users(body).unwrap();
        assert_eq!(users, vec![
            PublicUser { id: "a1".into(), name: "Alex".into(), has_password: true },
            PublicUser { id: "k2".into(), name: "Kids".into(), has_password: false },
        ]);
        assert_eq!(parse_public_users(b"[]").unwrap(), vec![]);
        assert_eq!(parse_public_users(b"{}"), Err(AuthError::Malformed));
    }

    #[test]
    fn a_sign_in_becomes_the_seat_its_client_reads() {
        let s = SignedIn {
            token: "t".into(),
            user_id: "u".into(),
            user_name: "Cursor".into(),
            server_id: "AB-CD".into(),
            server_name: "Home".into(),
            server_version: "12.0.0".into(),
            device_user: "cursor".into(),
        };
        let seat = s.seat();
        assert_eq!((seat.server_id.as_str(), seat.device_user.as_str()), ("abcd", "cursor"));
    }

    #[test]
    fn statuses_map_to_what_the_login_screen_says() {
        assert_eq!(status_error(401), AuthError::BadCredentials);
        assert_eq!(status_error(500), AuthError::Refused(500));
    }
}
