//! **The event log** — `/tmp/nativejelly-events.log` on the television, the app's one support channel.
//!
//! [`log`] is the ONE sink every module writes through; [`redact_tokens`] and [`scrub`] are the
//! guards every line passes on the way, and [`ring`] is the lab's tap. It lives in the base layer
//! (docs/module-layers.md) and names nothing outside itself but `paths`, so any module may log
//! without naming the application, and the log closes no module cycle. It
//! used to be `log` in `lib.rs`, and reaching the lab ring through `lab` from there put every
//! caller above the whole app in the module graph.

/// The redaction pass every line takes before the file write ([`scrub::scrub_local`]), and the
/// stricter one a Cloud Lab upload takes ([`scrub::scrub`]). **Ungated**: its assertions must run in
/// the default `make check`. See the module's doc for why there are two exits and why only the
/// remote one may drop a line.
pub mod scrub;
/// The bounded in-memory record ring, tapped by [`log`] one call below the redaction. Behind the
/// lab feature: a build without it has nothing to put in a ring.
#[cfg(feature = "lab-diagnostics")]
pub mod ring;

/// Strip any PMS/plex.tv token from a line bound for the event log.
///
/// **This is a backstop, not the policy.** The policy is that no call site formats a URL into a log
/// line at all — but that policy was violated for months by one `-> {url}` in `route::retranscode`,
/// reached by an ordinary audio-track switch, and the app's whole support channel is "send us
/// `/tmp/nativejelly-events.log`". So the class is closed HERE, where every line passes, rather than
/// at the call sites, where the next one is one `format!` away from re-opening it.
///
/// Matches the parameter name rather than the value: the token is a short unstructured alphanumeric
/// with no distinguishing shape, so it cannot be recognised on its own — but it only ever reaches a
/// string as `X-Plex-Token=…`, appended by the single choke point in `plex::client`. The value runs
/// to the next `&` or whitespace, i.e. the end of that query parameter.
///
/// Cheap by construction: the `find` is a no-op scan for the overwhelming majority of lines, and
/// the log is written a few times a second at most, never per frame.
///
/// Jellyfin's one query credential, `ApiKey=` (appended last by `jf::url::with_api_key`, the same
/// shape), is covered the same way, and so is the Seerr key's header line (`X-Api-Key: `), which
/// no call site logs, and MDBList's query key (`apikey=`, appended last by `mdblist::client`).
pub fn redact_tokens(m: &str) -> std::borrow::Cow<'_, str> {
    const KEYS: [&str; 4] = ["X-Plex-Token=", "ApiKey=", "X-Api-Key: ", "apikey="];
    let mut out = if KEYS.iter().any(|k| m.contains(k)) {
        let mut out = m.to_string();
        for key in KEYS {
            out = redact_param(&out, key);
        }
        std::borrow::Cow::Owned(out)
    } else {
        std::borrow::Cow::Borrowed(m)
    };
    // connection-features slice: the values registered by `set_secret_values`, by value
    if ANY_SECRET_VALUE.load(std::sync::atomic::Ordering::Acquire) {
        let values = SECRET_VALUES.read().unwrap_or_else(|e| e.into_inner());
        for v in values.iter() {
            if out.contains(v.as_str()) {
                out = std::borrow::Cow::Owned(out.replace(v.as_str(), "<redacted>"));
            }
        }
    }
    out
}

// ---- connection-features slice: values redacted wherever they appear
/// The shortest value [`set_secret_values`] keeps: a shorter one ("1", "on") is no secret, and
/// replacing it everywhere would leave the log unreadable.
pub const SECRET_VALUE_MIN_LEN: usize = 6;
static SECRET_VALUES: std::sync::RwLock<Vec<String>> = std::sync::RwLock::new(Vec::new());
static ANY_SECRET_VALUE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Replace the values no log line may carry, whatever names them: the reverse proxy header values
/// a person configured for a server (`nj_net::net::proxy_headers`), whose header names are theirs
/// to choose, so the name-keyed pass in [`redact_tokens`] cannot know them. Values shorter than
/// [`SECRET_VALUE_MIN_LEN`] are dropped. Its one writer replaces the whole list.
pub fn set_secret_values(values: Vec<String>) {
    let mut values: Vec<String> = values.into_iter().filter(|v| v.len() >= SECRET_VALUE_MIN_LEN).collect();
    // the longest first, so a value that contains another is replaced whole
    values.sort_by_key(|v| std::cmp::Reverse(v.len()));
    values.dedup();
    let any = !values.is_empty();
    *SECRET_VALUES.write().unwrap_or_else(|e| e.into_inner()) = values;
    ANY_SECRET_VALUE.store(any, std::sync::atomic::Ordering::Release);
}
// ---- end connection-features slice

fn redact_param(m: &str, key: &str) -> String {
    let mut out = String::with_capacity(m.len());
    let mut rest = m;
    while let Some(at) = rest.find(key) {
        out.push_str(&rest[..at + key.len()]);
        out.push_str("<redacted>");
        let after = &rest[at + key.len()..];
        // the value ends at the next query separator or any whitespace — whichever comes first
        let end = after
            .find(|c: char| c == '&' || c.is_whitespace())
            .unwrap_or(after.len());
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// The event log's path. One definition, because three things open this file: `log` below,
/// the simulator binary (which truncates it at startup), and `src/main.c` on the television — and
/// the last of those cannot see this module, which is what [`crate::paths::ENV_STEERABLE`] guarantees.
pub fn events_log() -> std::path::PathBuf {
    crate::paths::in_runtime_dir(crate::paths::runtime_file::EVENTS)
}

fn open_private_log_append(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK)
        .open(path)?;
    let meta = file.metadata()?;
    if !meta.file_type().is_file() || meta.uid() != unsafe { libc::geteuid() } {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "unsafe log sink",
        ));
    }
    if meta.permissions().mode() & 0o777 != 0o600 {
        file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(file)
}

/// Append one complete record with one [`std::io::Write::write`] call. The event log has several
/// independently opened `O_APPEND` descriptors; formatting the line and newline separately lets
/// another thread append between them, gluing two otherwise valid records together.
fn write_log_line(writer: &mut impl std::io::Write, line: &str) -> std::io::Result<()> {
    let mut record = Vec::with_capacity(line.len() + 1);
    record.extend_from_slice(line.as_bytes());
    record.push(b'\n');
    match writer.write(&record)? {
        written if written == record.len() => Ok(()),
        _ => Err(std::io::Error::new(
            std::io::ErrorKind::WriteZero,
            "partial event-log record",
        )),
    }
}

/// Append one line to the on-device event log (`/tmp/nativejelly-events.log`) — the primary debugging
/// surface (`make run` fetches it). The ONE shared sink; modules bring it in as `use crate::eventlog::log;`.
///
/// Every line goes through [`redact_tokens`] first — see its doc for why the guard lives here.
pub fn log(m: &str) {
    // Through the instance root, not a literal: several host simulators run at once, and one
    // shared event log would interleave their lines into something no run can be graded from.
    // On the television the root is `/tmp`, so this is byte-for-byte the path it always was —
    // `make run`, `tests/run.py` and every skill recipe still read the same file.
    let p = events_log();
    // controls-debug slice: Settings > Debug > Enable Debug Logs, switched off, writes nothing new
    // (not the file, the lab ring or the overlay's tail) and leaves the file as it is
    if !ENABLED.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    // The FULL local pass, not just the token backstop: identities, hostnames and bare
    // addresses are rewritten before anything reaches the disk. `scrub_local` never DROPS a line —
    // see its doc for why the network exit may and this one may not.
    let line = crate::eventlog::scrub::scrub_local(m);
    // The lab ring taps the log HERE, one call below the redaction, so it is by construction a
    // strict subset of the file every other tool reads and inherits the credential backstop above.
    // Compiled out without the `lab-diagnostics` feature — see `lab`.
    #[cfg(feature = "lab-diagnostics")]
    crate::eventlog::ring::record(&line);
    remember(&line);
    if let Ok(mut f) = open_private_log_append(&p) {
        let _ = write_log_line(&mut f, &line);
    }
}

// ---- controls-debug slice: the switch, and the latest lines the debug overlay shows
static ENABLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
/// How many of the latest lines [`tail`] keeps: more than the tallest overlay shows.
pub const TAIL_LINES: usize = 64;
static TAIL: std::sync::Mutex<std::collections::VecDeque<String>> = std::sync::Mutex::new(std::collections::VecDeque::new());
/// Bumped once per remembered line, so a reader knows when its copy is stale without the lock.
static TAIL_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Enable Debug Logs: off, [`log`] writes nothing and remembers nothing; what the file holds stays.
/// The C writers (`src/main.c`, `src/starfish.c`, `src/crashtrace.c`) are not gated, and
/// `src/main.c` truncates the file at every launch.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Keep `line` (already redacted) among the latest [`TAIL_LINES`].
fn remember(line: &str) {
    let mut tail = TAIL.lock().unwrap_or_else(|e| e.into_inner());
    if tail.len() == TAIL_LINES {
        tail.pop_front();
    }
    tail.push_back(line.to_owned());
    TAIL_SEQ.fetch_add(1, std::sync::atomic::Ordering::Release);
}

/// How many lines have been remembered so far: a copy taken at another count is stale.
pub fn tail_seq() -> u64 {
    TAIL_SEQ.load(std::sync::atomic::Ordering::Acquire)
}

/// The latest redacted lines, oldest first, with the [`tail_seq`] they stand at. Never waits: a
/// writer holding the list answers `None`, and the frame keeps the copy it has.
pub fn try_tail() -> Option<(u64, Vec<String>)> {
    let tail = TAIL.try_lock().ok()?;
    Some((tail_seq(), tail.iter().cloned().collect()))
}
// ---- end controls-debug slice

/// The log's credential backstop. These run on the pure function, so they need no filesystem.
#[cfg(test)]
mod redact_tests {
    use super::redact_tokens;

    /// The exact line that shipped: a transcode URL with the token appended last.
    #[test]
    fn a_token_at_the_end_of_a_url_does_not_survive() {
        let line = "retranscode rk=42 -> http://10.0.0.2:32400/video/:/transcode/universal/start.mkv?protocol=http&X-Plex-Token=aBcD1234xyzQ";
        let out = redact_tokens(line);
        assert!(!out.contains("aBcD1234xyzQ"), "token survived: {out}");
        assert!(out.contains("X-Plex-Token=<redacted>"));
        assert!(
            out.contains("start.mkv"),
            "the diagnostic half must survive"
        );
    }

    /// A token in the MIDDLE keeps the parameters after it — the redaction ends at `&`, so a line
    /// is not silently truncated from the token onward (which would hide the very fields that make
    /// the line worth logging).
    #[test]
    fn a_token_mid_url_ends_at_the_ampersand() {
        let out = redact_tokens("GET /x?X-Plex-Token=SECRET&audio=3&sub=1 ok");
        assert!(!out.contains("SECRET"));
        assert!(out.contains("audio=3") && out.contains("sub=1") && out.ends_with(" ok"));
    }

    /// Jellyfin's query credential, mid-URL and last, is caught by the same backstop.
    #[test]
    fn a_jellyfin_api_key_does_not_survive() {
        let out = redact_tokens(
            "play -> http://10.0.0.2:8096/videos/x/stream.mkv?MediaSourceId=a&ApiKey=JFSECRET&EnableAudio=1",
        );
        assert!(!out.contains("JFSECRET"), "{out}");
        assert!(out.contains("ApiKey=<redacted>") && out.contains("EnableAudio=1"), "{out}");
        assert!(!redact_tokens("GET /Users/Me?ApiKey=LAST").contains("LAST"));
    }

    /// The Seerr key's header line, were one ever logged.
    #[test]
    fn a_seerr_key_header_does_not_survive() {
        let out = redact_tokens("seerr: headers Accept: application/json X-Api-Key: SEERRSECRET X-Api-User: 7");
        assert!(!out.contains("SEERRSECRET"), "{out}");
        assert!(out.contains("X-Api-Key: <redacted>") && out.contains("X-Api-User: 7"), "{out}");
    }

    /// mdblist slice: MDBList's key rides the query as `apikey=`; a URL carrying it, were one ever
    /// logged, keeps its path and loses the key, through the backstop and the full local pass.
    #[test]
    fn an_mdblist_key_in_a_url_does_not_survive() {
        let url = "GET https://api.mdblist.com/imdb/movie/tt0073195/?apikey=MDBSECRET";
        for out in [redact_tokens(url).into_owned(), super::scrub::scrub_local_with(url, &[])] {
            assert!(!out.contains("MDBSECRET"), "{out}");
            assert!(out.contains("/imdb/movie/tt0073195/") && out.contains("apikey=<redacted>"), "{out}");
        }
        assert!(!redact_tokens("/user?apikey=MDBSECRET&x=1").contains("MDBSECRET"));
    }

    /// More than one occurrence on one line (two URLs logged together).
    #[test]
    fn every_occurrence_is_scrubbed_not_just_the_first() {
        let out = redact_tokens("a=?X-Plex-Token=AAA b=?X-Plex-Token=BBB");
        assert!(!out.contains("AAA") && !out.contains("BBB"), "{out}");
        assert_eq!(out.matches("<redacted>").count(), 2);
    }

    /// A token at the very end of the string (no trailing separator) must not panic or be missed.
    #[test]
    fn a_token_at_end_of_line_is_scrubbed() {
        let out = redact_tokens("tail X-Plex-Token=ZZZ");
        assert_eq!(out, "tail X-Plex-Token=<redacted>");
    }

    /// The common case is untouched and allocation-free.
    #[test]
    fn an_ordinary_line_is_borrowed_unchanged() {
        let line = "feed v#12 reply=Ok";
        assert!(matches!(redact_tokens(line), std::borrow::Cow::Borrowed(_)));
        assert_eq!(redact_tokens(line), line);
    }

    /// Multi-byte content must not panic the slicing (the app logs remote tokens and item titles).
    #[test]
    fn multibyte_text_around_a_token_does_not_panic() {
        let out = redact_tokens("séance ☃ ?X-Plex-Token=Q1 — après");
        assert!(!out.contains("Q1"));
        assert!(out.contains("séance") && out.contains("après"));
    }

    /// connection-features slice: a registered value is redacted wherever it appears, through the
    /// backstop and the full local pass; a short one is not registered; clearing the list ends it.
    #[test]
    fn a_registered_secret_value_does_not_survive() {
        let _g = crate::testlock::serial();
        super::set_secret_values(vec!["proxy-secret-value".into(), "abc".into()]);
        let line = "net: header CF-Access-Client-Secret: proxy-secret-value sent, abc kept";
        for out in [redact_tokens(line).into_owned(), super::scrub::scrub_local_with(line, &[])] {
            assert!(!out.contains("proxy-secret-value"), "{out}");
            assert!(out.contains("CF-Access-Client-Secret: <redacted>") && out.contains("abc kept"), "{out}");
        }
        super::set_secret_values(Vec::new());
        assert_eq!(redact_tokens(line), line);
    }
}

// controls-debug slice
#[cfg(test)]
mod switch_tests {
    /// The tail as it stands, waiting for a writer rather than answering `None` as the frame's
    /// [`super::try_tail`] does.
    fn tail() -> Vec<String> {
        super::TAIL.lock().unwrap_or_else(|e| e.into_inner()).iter().cloned().collect()
    }

    /// Logging back on however the test ends, so a failure here does not silence every later one.
    struct OnAgain;
    impl Drop for OnAgain {
        fn drop(&mut self) {
            super::set_enabled(true);
        }
    }

    /// Switched off, a line reaches neither the file nor the overlay's tail, and what the file
    /// held stays; switched back on, lines are written again.
    #[test]
    fn debug_logs_off_writes_nothing_new_and_keeps_the_file() {
        let _g = crate::testlock::serial();
        let path = super::events_log();
        let marker = "switch-tests-marker";
        super::log(&format!("{marker}: before"));
        let before = std::fs::read(&path).unwrap_or_default();
        let on_again = OnAgain;
        super::set_enabled(false);
        super::log(&format!("{marker}: while off"));
        let after = std::fs::read(&path).unwrap_or_default();
        let tail_off = tail();
        drop(on_again);
        // other tests may log meanwhile; what matters is this line and the bytes already there
        assert!(after.starts_with(&before), "nothing that was there is removed");
        assert!(!String::from_utf8_lossy(&after).contains(&format!("{marker}: while off")), "the line was not written");
        assert!(!tail_off.iter().any(|l| l.contains("while off")), "the overlay saw nothing either");
        super::log(&format!("{marker}: on again X-Plex-Token=SECRET"));
        let line = tail().into_iter().rev().find(|l| l.contains(marker)).expect("remembered again");
        assert!(line.contains("on again") && !line.contains("SECRET"), "the tail holds the redacted line: {line}");
    }
}

#[cfg(test)]
mod private_log_tests {
    use super::{open_private_log_append, write_log_line};
    use std::io::Write;
    use std::os::unix::fs::{symlink, PermissionsExt};

    #[test]
    fn a_symlink_cannot_redirect_the_rust_log_sink() {
        let _g = crate::testlock::serial();
        let dir = std::env::temp_dir().join(format!("plx-rust-log-{}", std::process::id()));
        let _ = std::fs::create_dir(&dir);
        let victim = dir.join("victim");
        let sink = dir.join("sink");
        let _ = std::fs::remove_file(&sink);
        std::fs::write(&victim, b"unchanged").unwrap();
        symlink(&victim, &sink).unwrap();
        assert!(open_private_log_append(&sink).is_err());
        assert_eq!(std::fs::read(&victim).unwrap(), b"unchanged");
        let _ = std::fs::remove_file(&sink);

        std::fs::write(&sink, b"").unwrap();
        std::fs::set_permissions(&sink, std::fs::Permissions::from_mode(0o644)).unwrap();
        let mut file = open_private_log_append(&sink).unwrap();
        file.write_all(b"safe").unwrap();
        assert_eq!(
            std::fs::metadata(&sink).unwrap().permissions().mode() & 0o777,
            0o600
        );

        let _ = std::fs::remove_file(sink);
        let _ = std::fs::remove_file(victim);
        let _ = std::fs::remove_dir(dir);
    }

    #[test]
    fn each_log_line_is_one_newline_terminated_write() {
        #[derive(Default)]
        struct Sink {
            calls: usize,
            bytes: Vec<u8>,
        }
        impl std::io::Write for Sink {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.calls += 1;
                self.bytes.extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }

        let mut sink = Sink::default();
        write_log_line(&mut sink, "install: id=com.macluckylab.jellyrust.debug").unwrap();
        assert_eq!(sink.calls, 1);
        assert_eq!(sink.bytes, b"install: id=com.macluckylab.jellyrust.debug\n");
    }
}
