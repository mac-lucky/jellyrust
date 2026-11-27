//! **A server administrator's library commands** (Settings > Libraries, Litefin's admin Libraries
//! tab): the user's libraries (`/UserViews`, the list Litefin shows), a scan of every library
//! (`POST /Library/Refresh`) and one library's refresh (`POST /Items/{id}/Refresh`) in one of
//! Litefin's three [`RefreshMode`]s.
//!
//! The server answers both writes for an administrator's token only (`RequiresElevation`, 403 for
//! anyone else). Settings lists the page only while `seat::administrator` says the signed-in user
//! is one, and [`run`] refuses either write, without a request, when it does not. Blocking; runs on
//! a worker (`app::preferences`), bound to the sign-in it was captured under like the account
//! preferences, through the same client, headers and plaintext consent.
use super::preferences::{accepted, libraries_of, Answer, Library, LibraryDto, PreferenceError, PreferenceRequest};
use crate::http::Method;
use serde::Deserialize;

/// What a library refresh asks the server to do, in Litefin's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RefreshMode {
    /// Scan for new and updated files.
    ScanFiles = 0,
    /// Search for missing metadata.
    MissingMetadata = 1,
    /// Replace all metadata (and images).
    ReplaceAll = 2,
}

impl RefreshMode {
    pub(crate) const ALL: [Self; 3] = [Self::ScanFiles, Self::MissingMetadata, Self::ReplaceAll];

    /// The query string Litefin sends for the mode.
    pub(crate) fn query(self) -> &'static str {
        match self {
            Self::ScanFiles => "MetadataRefreshMode=ValidationOnly&ImageRefreshMode=ValidationOnly\
                &ReplaceAllMetadata=false&ReplaceAllImages=false&Recursive=true",
            Self::MissingMetadata => "MetadataRefreshMode=Default&ImageRefreshMode=Default\
                &ReplaceAllMetadata=false&ReplaceAllImages=false&Recursive=true",
            Self::ReplaceAll => "MetadataRefreshMode=FullRefresh&ImageRefreshMode=FullRefresh\
                &ReplaceAllMetadata=true&ReplaceAllImages=true&Recursive=true",
        }
    }
}

/// One command of the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AdminOp {
    Libraries,
    ScanAll,
    /// `id` is a library's normalized id, as [`Library::id`] holds it.
    Refresh { id: String, mode: RefreshMode },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AdminAnswer {
    Libraries(Vec<Library>),
    /// The server took the scan or the refresh (it runs on the server afterwards).
    Queued,
}

/// A refusal (`Refused`, the server's 401 or 403) means the user is not an administrator now.
pub(crate) type AdminReply = Result<AdminAnswer, PreferenceError>;

/// Run `op` for the sign-in `request` was captured under.
pub(crate) fn run(request: &PreferenceRequest, op: AdminOp) -> AdminReply {
    if op != AdminOp::Libraries && !super::seat::administrator() {
        return Err(PreferenceError::Refused);
    }
    request.with_server(|send| run_with(request, op, send))
}

/// [`run`] against `send`. A server's refusal demotes the request's own user before the answer
/// goes back, so Settings stops listing the category even when no page is left to read it.
fn run_with(request: &PreferenceRequest, op: AdminOp, send: &mut dyn FnMut(Method, &str, Option<&[u8]>) -> Answer)
    -> AdminReply
{
    let reply = send_op(request.user_id(), op, send);
    if reply == Err(PreferenceError::Refused) {
        super::seat::demote(request.server(), request.user_id());
    }
    reply
}

fn send_op(user_id: &str, op: AdminOp, send: &mut dyn FnMut(Method, &str, Option<&[u8]>) -> Answer) -> AdminReply {
    match op {
        AdminOp::Libraries => {
            #[derive(Deserialize)]
            struct Views {
                #[serde(default, rename = "Items")]
                items: Vec<LibraryDto>,
            }
            let body = accepted(send(Method::Get, &format!("/UserViews?userId={user_id}"), None))?;
            let views: Views = serde_json::from_slice(&body).map_err(|_| PreferenceError::InvalidResponse)?;
            Ok(AdminAnswer::Libraries(libraries_of(views.items)))
        }
        AdminOp::ScanAll => {
            accepted(send(Method::Post, "/Library/Refresh", None))?;
            Ok(AdminAnswer::Queued)
        }
        AdminOp::Refresh { id, mode } => {
            // A normalized GUID: anything else is not a library the server listed.
            if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(PreferenceError::InvalidPreference);
            }
            accepted(send(Method::Post, &format!("/Items/{id}/Refresh?{}", mode.query()), None))?;
            Ok(AdminAnswer::Queued)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIB: &str = "0123456789abcdef0123456789abcdef";
    const SERVER: &str = "http://10.0.0.2:8096";
    /// A user id as the request holds it (normalized).
    const USER: &str = "cccc0000cccc0000cccc0000cccc0000";

    /// `op` against a server answering `status` (and `body` to the GET), with the requests it saw.
    fn against(op: AdminOp, status: i32, body: &str) -> (AdminReply, Vec<String>) {
        against_as(USER, op, status, body)
    }

    /// [`against`], the request captured for `user_id` at [`SERVER`].
    fn against_as(user_id: &str, op: AdminOp, status: i32, body: &str) -> (AdminReply, Vec<String>) {
        let (request, _) = PreferenceRequest::fixture_for_test(SERVER, user_id, Default::default());
        let mut seen = Vec::new();
        let mut send = |method: Method, path: &str, sent: Option<&[u8]>| -> Answer {
            assert!(sent.is_none(), "no command sends a body");
            seen.push(format!("{method:?} {path}"));
            Some((status, body.as_bytes().to_vec()))
        };
        (run_with(&request, op, &mut send), seen)
    }

    #[test]
    fn each_mode_asks_for_litefins_query() {
        let want = [
            (RefreshMode::ScanFiles, "MetadataRefreshMode=ValidationOnly&ImageRefreshMode=ValidationOnly&ReplaceAllMetadata=false&ReplaceAllImages=false&Recursive=true"),
            (RefreshMode::MissingMetadata, "MetadataRefreshMode=Default&ImageRefreshMode=Default&ReplaceAllMetadata=false&ReplaceAllImages=false&Recursive=true"),
            (RefreshMode::ReplaceAll, "MetadataRefreshMode=FullRefresh&ImageRefreshMode=FullRefresh&ReplaceAllMetadata=true&ReplaceAllImages=true&Recursive=true"),
        ];
        for (mode, query) in want {
            let (reply, seen) = against(AdminOp::Refresh { id: LIB.into(), mode }, 204, "");
            assert_eq!(reply, Ok(AdminAnswer::Queued), "{mode:?}");
            assert_eq!(seen, [format!("Post /Items/{LIB}/Refresh?{query}")], "{mode:?}");
        }
    }

    #[test]
    fn scan_all_is_one_post_and_a_refusal_says_so() {
        let _g = nj_base::testlock::serial();
        let (reply, seen) = against(AdminOp::ScanAll, 204, "");
        assert_eq!((reply, seen), (Ok(AdminAnswer::Queued), vec!["Post /Library/Refresh".to_string()]));
        for status in [401, 403] {
            assert_eq!(against(AdminOp::ScanAll, status, "").0, Err(PreferenceError::Refused), "{status}");
        }
        assert_eq!(against(AdminOp::ScanAll, 500, "").0, Err(PreferenceError::Unavailable));
    }

    #[test]
    fn a_refresh_of_something_that_is_not_a_library_id_sends_nothing() {
        for id in ["", "../Library", "0123"] {
            let (reply, seen) = against(AdminOp::Refresh { id: id.into(), mode: RefreshMode::ScanFiles }, 204, "");
            assert_eq!(reply, Err(PreferenceError::InvalidPreference), "{id:?}");
            assert!(seen.is_empty(), "{id:?}: {seen:?}");
        }
    }

    #[test]
    fn the_libraries_are_the_user_s_views_with_their_types() {
        let body = r#"{"Items":[{"Id":"0123456789ABCDEF0123456789ABCDEF","Name":"Movies","CollectionType":"movies"},
            {"Id":"fedcba9876543210fedcba9876543210","Name":"Mixed"}]}"#;
        let (reply, seen) = against(AdminOp::Libraries, 200, body);
        assert_eq!(seen, [format!("Get /UserViews?userId={USER}")]);
        let Ok(AdminAnswer::Libraries(list)) = reply else { panic!("{reply:?}") };
        assert_eq!(list.iter().map(|l| (l.id.as_str(), l.name.as_str(), l.kind.as_deref())).collect::<Vec<_>>(),
            [(LIB, "Movies", Some("movies")), ("fedcba9876543210fedcba9876543210", "Mixed", None)]);
        assert_eq!(against(AdminOp::Libraries, 200, "not json").0, Err(PreferenceError::InvalidResponse));
    }

    /// **A 401 or 403 demotes the user the request was sent for**, before the answer goes back: the
    /// seat says so though no page reads the answer, and whoever signed in at that server since
    /// keeps their own bit. Any other failure changes nothing.
    #[test]
    fn a_refusal_demotes_the_user_it_was_sent_for() {
        use super::super::seat::{administrator, AdministratorForTest};
        let _g = nj_base::testlock::serial();
        let (admin, other) = ("eeee0000eeee0000eeee0000eeee0000", "dddd0000dddd0000dddd0000dddd0000");
        for status in [401, 403] {
            let _admin = AdministratorForTest::new(SERVER, admin, true);
            assert_eq!(against_as(admin, AdminOp::ScanAll, status, "").0, Err(PreferenceError::Refused));
            assert!(!administrator(), "{status}: not an administrator any more");
        }
        let _other = AdministratorForTest::new(SERVER, other, true);
        let refresh = AdminOp::Refresh { id: LIB.into(), mode: RefreshMode::ReplaceAll };
        assert_eq!(against_as(admin, refresh.clone(), 403, "").0, Err(PreferenceError::Refused));
        assert!(administrator(), "the user signed in since was not the one refused");
        assert_eq!(against_as(other, refresh, 500, "").0, Err(PreferenceError::Unavailable));
        assert!(administrator(), "a failure is not a refusal");
    }

    /// Without the seat's word that the user administers the server, neither write is asked for.
    #[test]
    fn a_write_without_an_administrator_is_refused_before_any_request() {
        let _g = nj_base::testlock::serial();
        super::super::seat::reset_for_test();
        let (request, _) = PreferenceRequest::fixture_for_test("http://127.0.0.1:9", "u1", Default::default());
        assert_eq!(run(&request, AdminOp::ScanAll), Err(PreferenceError::Refused));
        assert_eq!(run(&request, AdminOp::Refresh { id: LIB.into(), mode: RefreshMode::ScanFiles }), Err(PreferenceError::Refused));
    }
}
