//! display-misc slice: **the Jellyfin server's fallback fonts** (`GET /FallbackFont/Fonts`, the
//! font files an administrator put in the server's fallback font folder), for Settings > Display >
//! Jellyfin fallback font file. The picked file is downloaded once, on a worker, into a persistent
//! directory beside the image cache's (`<app id>-server-fonts`), one folder per server, and read
//! back from there on later launches, reboots included; picking another drops the one before, and
//! Delete all local data removes them all ([`delete_beside`]). A
//! file whose cmap does not parse (a WOFF2, a truncated download, anything that is not a font), or
//! that the server does not have, is refused with the reason logged and never reaches the text
//! system. [`poll`] hands the main thread what to set.
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde::Deserialize;

use nj_base::fontcov::Coverage;

/// The largest font file fetched: a pan-CJK face is about 20 MB.
const MAX_BYTES: usize = 32 << 20;
/// How long a download may take: the largest file over a link of about 2 Mbit/s.
const DOWNLOAD_S: i32 = 120;
/// After a failed download, the next try waits this long.
const RETRY: Duration = Duration::from_secs(60);

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct FontFile {
    #[serde(default)]
    name: String,
}

/// The server's fallback font files by name, in its order; `None` when they could not be read.
/// A name that could not be a file name here ([`safe_name`]) is left out.
pub(crate) fn list(j: &super::Jf<'_>) -> Option<Vec<String>> {
    j.get("/FallbackFont/Fonts").map(names)
}

fn names(files: Vec<FontFile>) -> Vec<String> {
    files.into_iter().map(|f| f.name).filter(|n| safe_name(n)).collect()
}

/// A server's font name is a path segment here, so it must be one plain file name.
fn safe_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 200 && !name.starts_with('.')
        && !name.chars().any(|c| matches!(c, '/' | '\\' | '\0') || c.is_control())
}

/// `path`'s coverage, or why it is not a font this app can draw with.
fn coverage(path: &Path) -> Result<Coverage, String> {
    nj_base::fontcov::of_file(path).map_err(|e| e.to_string())
}

/// The file for `name` from the signed-in server, through its folder of the font cache
/// (blocking; a worker's).
fn fetch(name: &str) -> Result<(PathBuf, Coverage), Fail> {
    let client = crate::catalog::client_opt().ok_or(Fail::Later("no server"))?;
    let j = client.jf().ok_or(Fail::Later("not a Jellyfin server"))?;
    let root = cache_root().ok_or_else(|| Fail::Bad("no writable font directory".into()))?;
    fetch_into(&root.join(server_folder(client)), name, || download(&j, name))
}

/// The font cache: the first of the image cache's places, as `-server-fonts` beside each
/// (`/media/developer/<id>-server-fonts` on the TV), this app can write.
fn cache_root() -> Option<&'static Path> {
    static ROOT: OnceLock<Option<PathBuf>> = OnceLock::new();
    ROOT.get_or_init(|| nj_base::paths::image_cache_candidates().into_iter().find_map(|images| {
        let dir = fonts_beside(&images)?;
        let probe = dir.join(".probe");
        let writable = std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&probe, b"").is_ok();
        let _ = std::fs::remove_file(probe);
        writable.then_some(dir)
    })).as_deref()
}

/// The font cache's place beside the image cache's place `images` (`-imgcache` to
/// `-server-fonts`).
fn fonts_beside(images: &Path) -> Option<PathBuf> {
    Some(images.with_file_name(images.file_name()?.to_str()?.replace("imgcache", "server-fonts")))
}

/// Delete all local data (`app::input`, with every place the image cache may be): every server's
/// fonts beside each of `images`, used by this launch or not. What could not be removed, by path.
pub(crate) fn delete_beside(images: impl IntoIterator<Item = PathBuf>) -> Vec<String> {
    images.into_iter().filter_map(|images| fonts_beside(&images)).filter_map(|dir| match std::fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Some(format!("{}: {e}", dir.display())),
        _ => None,
    }).collect()
}

/// A server's own folder, so one server's file of a name is never served for another's: its
/// machine id (else its origin), hashed into a file name.
fn server_folder(c: &crate::catalog::Client) -> String {
    let id = if c.machine_id().is_empty() { format!("origin:{}", c.origin().base()) } else { format!("machine:{}", c.machine_id()) };
    nj_base::sha256::sha256(id.as_bytes())[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// `name`'s bytes from the server `j`.
fn download(j: &super::Jf<'_>, name: &str) -> Result<Vec<u8>, Fail> {
    let path = format!("/FallbackFont/Fonts/{}", crate::catalog::urlenc_str(name));
    match j.file_bytes(&path, MAX_BYTES, DOWNLOAD_S) {
        crate::catalog::ArtFetch::Bytes(b) => Ok(b),
        crate::catalog::ArtFetch::Status(404) => Err(Fail::Bad("not on the server".into())),
        crate::catalog::ArtFetch::Status(_) => Err(Fail::Later("refused")),
        crate::catalog::ArtFetch::NoResponse => Err(Fail::Later("no answer")),
    }
}

/// The file for `name` in `dir`: the kept copy when it reads as a font, else `download`'s bytes,
/// written beside their final name and moved there only once they read as one, so a bad file
/// is never kept, and then the only file kept there.
///
/// shortcut: a kept copy is trusted by its name, so a file the server replaces under the same name
/// is not fetched again; ask the list's size or date beside the name if that ever matters.
fn fetch_into(dir: &Path, name: &str, download: impl FnOnce() -> Result<Vec<u8>, Fail>) -> Result<(PathBuf, Coverage), Fail> {
    let path = dir.join(name);
    if let Ok(cov) = coverage(&path) {
        return Ok((path, cov));
    }
    let bytes = download()?;
    std::fs::create_dir_all(dir).map_err(|e| Fail::Bad(e.to_string()))?;
    let part = dir.join(format!(".{name}.part"));
    std::fs::write(&part, &bytes).map_err(|e| Fail::Bad(e.to_string()))?;
    match coverage(&part) {
        Ok(cov) => {
            std::fs::rename(&part, &path).map_err(|e| Fail::Bad(e.to_string()))?;
            for kept in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                if kept.path() != path {
                    let _ = std::fs::remove_file(kept.path());
                }
            }
            Ok((path, cov))
        }
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(Fail::Bad(e))
        }
    }
}

/// Why a font did not arrive: worth another try later, or a file this app will never draw with.
#[derive(Debug)]
enum Fail {
    Later(&'static str),
    Bad(String),
}

#[derive(Default)]
struct State {
    /// The name the text system draws with now (`""`: none).
    applied: String,
    /// A worker's answer for a name, waiting for [`poll`].
    done: Option<(String, Result<(PathBuf, Coverage), Fail>)>,
    /// A worker is fetching this name.
    fetching: Option<String>,
    /// A refused name, and a failed one's next try.
    refused: Option<String>,
    retry_at: Option<(String, Instant)>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

/// What the text system must change to draw with `picked`: `Some(None)` to drop the server font,
/// `Some(Some(font))` to draw with one, `None` when nothing changed (yet). Starts the fetch on a
/// worker when `picked` is neither drawn with nor arrived; main thread, every frame.
pub(crate) fn poll(picked: &str) -> Option<Option<(PathBuf, Coverage)>> {
    let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let state = guard.get_or_insert_with(State::default);
    if picked == state.applied {
        return None;
    }
    if picked.is_empty() || !safe_name(picked) {
        state.applied = picked.to_owned();
        return Some(None);
    }
    if let Some((name, answer)) = state.done.take() {
        if name == picked {
            return match answer {
                Ok(font) => {
                    state.applied = name;
                    Some(Some(font))
                }
                Err(Fail::Bad(reason)) => {
                    nj_base::eventlog::log(&format!("fallback font: refused {name}: {reason}"));
                    state.refused = Some(name.clone());
                    state.applied = name;
                    Some(None)
                }
                Err(Fail::Later(why)) => {
                    nj_base::eventlog::log(&format!("fallback font: {name} not fetched ({why}), retrying"));
                    state.retry_at = Some((name, Instant::now() + RETRY));
                    None
                }
            };
        }
    }
    if state.refused.as_deref() == Some(picked) {
        state.applied = picked.to_owned();
        return Some(None);
    }
    let waiting = state.retry_at.as_ref().is_some_and(|(n, at)| n == picked && Instant::now() < *at);
    if state.fetching.is_some() || waiting {
        return None;
    }
    state.fetching = Some(picked.to_owned());
    let name = picked.to_owned();
    let spawned = nj_base::task::spawn_small("fallback font", move || {
        let answer = fetch(&name);
        let mut guard = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let state = guard.get_or_insert_with(State::default);
        state.fetching = None;
        state.done = Some((name, answer));
        drop(guard);
        nj_machine::idle::invalidate();
    });
    if !spawned {
        state.fetching = None;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name is one file name: nothing that climbs out of the font directory or hides in it.
    #[test]
    fn a_server_font_name_is_one_plain_file_name() {
        for ok in ["NotoSansThai-Regular.ttf", "Ayuthaya.ttf", "Noto Sans CJK.otf", "\u{141}\u{f3}d\u{17a}.ttf"] {
            assert!(safe_name(ok), "{ok}");
        }
        for bad in ["", "../etc/passwd", "a/b.ttf", "a\\b.ttf", ".hidden.ttf", "..", "a\nb.ttf"] {
            assert!(!safe_name(bad), "{bad:?}");
        }
        let files: Vec<FontFile> = serde_json::from_str(r#"[{"Name":"Ayuthaya.ttf","Size":303740,
            "DateCreated":"2026-11-01T00:00:00Z"},{"Name":"../up.ttf"},{"Name":"NotoSansThai.otf"}]"#).unwrap();
        assert_eq!(names(files), ["Ayuthaya.ttf", "NotoSansThai.otf"], "the server's list, in its order, a bad name left out");
    }

    /// Downloaded once: the first ask writes the file, the next reads it back without the server;
    /// bytes that are not a font are refused with the reason and leave nothing behind, and a newly
    /// picked file is the only one kept.
    #[test]
    fn a_font_is_downloaded_once_and_a_bad_file_is_refused() {
        let dir = std::env::temp_dir().join(format!("nj-fallback-font-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let font = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../pkg/appfont-inter.ttf")).expect("the bundled Inter");
        let (path, cov) = fetch_into(&dir, "Inter.ttf", || Ok(font.clone())).expect("a font");
        assert_eq!(path, dir.join("Inter.ttf"));
        assert!(cov.contains(0x416), "Inter covers Cyrillic");
        let (again, _) = fetch_into(&dir, "Inter.ttf", || panic!("the kept copy is read, the server is not asked")).unwrap();
        assert_eq!(again, path);
        match fetch_into(&dir, "broken.ttf", || Ok(b"<html>not a font</html>".to_vec())) {
            Err(Fail::Bad(reason)) => assert!(!reason.is_empty()),
            Err(Fail::Later(why)) => panic!("refused, not put off ({why})"),
            Ok(_) => panic!("a non-font is refused"),
        }
        assert!(!dir.join("broken.ttf").exists() && !dir.join(".broken.ttf.part").exists(), "nothing of it is kept");
        assert!(matches!(fetch_into(&dir, "gone.ttf", || Err(Fail::Later("no answer"))), Err(Fail::Later(_))));
        assert!(dir.join("Inter.ttf").exists(), "a failed pick keeps the one before");
        let (other, _) = fetch_into(&dir, "Other.ttf", || Ok(font.clone())).expect("a font");
        assert!(other.exists() && !dir.join("Inter.ttf").exists(), "the one before goes once another arrives");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
