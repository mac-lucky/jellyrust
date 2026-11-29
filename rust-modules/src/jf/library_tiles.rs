//! library-modes slice: Litefin's **Library Thumbnails** (`HomePage.js`
//! `_enrichLibrariesWithDynamicThumbs`): a My Media tile wears a random backdrop of its library's
//! titles in place of the library's own image. Static keeps the one it picked per library and
//! profile (server, user and library, as the candidates are held), stored with the settings
//! (`UiPrefs::library_thumb_picks`, Litefin's `libThumb:<id>`; written on the
//! storage worker, behind the Home build) until Regenerate Thumbnails forgets them; Dynamic picks
//! again each time Home loads its rows. Off (the default) asks nothing and the tiles keep the
//! server's image.
//!
//! The candidates are read once per library and profile and kept for the process: one `/Items`
//! read, as that user, of up to [`POOL`] of its films or series that have a backdrop, at random
//! (Litefin's `SortBy=Random`), the libraries that need one read side by side. A profile never
//! draws from another's read: a managed profile's library lists less than an adult's. A failed
//! read is not kept, so the next Home load asks again. Only reads, never a write to the server.
//! Litefin is MPL-2.0: this follows its query and its rule, not its code.
use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::{Mutex, OnceLock};

use super::api::{Jf, Q};
use super::models::{BaseItemDto, QueryResult};
use super::{convert, ids, images};
use crate::catalog::session::ui_prefs::LibraryThumbs;
use crate::catalog::session::UiPrefs;

/// Titles read per library: a random sample wider than Litefin's ten, as dynamic draws again from
/// it on every Home load of the process.
pub(crate) const POOL: i64 = 24;

/// What the tiles wear, as Home's fetch carries it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tiles {
    pub(crate) mode: LibraryThumbs,
    /// Regenerate Thumbnails' count, which a static pick is drawn by.
    pub(crate) seed: u32,
}

impl Tiles {
    pub(crate) fn of(p: &UiPrefs) -> Self {
        Self { mode: p.library_thumbs, seed: p.library_thumb_seed }
    }
}

/// Each library's candidates, by server, user and library, read once.
fn pools() -> &'static Mutex<HashMap<String, Vec<String>>> {
    static P: OnceLock<Mutex<HashMap<String, Vec<String>>>> = OnceLock::new();
    P.get_or_init(Default::default)
}

/// Each library's last dynamic pick, so the next one differs.
fn last_picks() -> &'static Mutex<HashMap<String, usize>> {
    static L: OnceLock<Mutex<HashMap<String, usize>>> = OnceLock::new();
    L.get_or_init(Default::default)
}

/// This process's draw for dynamic picks: a fresh one each start, so a restart does not replay.
fn process_salt() -> u64 {
    static S: OnceLock<u64> = OnceLock::new();
    *S.get_or_init(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64))
}

fn mix(parts: impl Hash) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    parts.hash(&mut h);
    h.finish()
}

/// The candidate a library wears: drawn by the seed for a static tile that has none kept yet (the
/// same seed, the same candidate), by a fresh draw for a dynamic one, never the one it wore last
/// while there is another. `None` without candidates, or with the tiles off.
pub(crate) fn pick(pool: &[String], library: &str, t: Tiles, last: Option<usize>, draw: u64) -> Option<usize> {
    if pool.is_empty() { return None; }
    let n = pool.len() as u64;
    match t.mode {
        LibraryThumbs::Off => None,
        LibraryThumbs::Static => Some((mix((library, t.seed)) % n) as usize),
        LibraryThumbs::Dynamic => {
            let at = (mix((library, draw)) % n) as usize;
            Some(if Some(at) == last && n > 1 { (at + 1) % n as usize } else { at })
        }
    }
}

impl Jf<'_> {
    /// Library `view`'s key for this server and user: what its candidates and its kept static pick
    /// are held under, so one profile never draws from or wears another's. `None` with nobody
    /// signed in.
    fn library_key(&self, view: &BaseItemDto) -> Option<String> {
        Some(format!("{}|{}|{}", self.origin().base(), self.user_id()?, ids::normalize(&view.id)))
    }

    /// Library `view`'s candidates: its films or series (what it lists) that have a backdrop, at
    /// random, each as the backdrop's art path. One read per library and user per process.
    fn library_art(&self, view: &BaseItemDto) -> Vec<String> {
        let guid = ids::normalize(&view.id);
        let (Some(uid), Some(key)) = (self.user_id(), self.library_key(view)) else { return Vec::new() };
        if let Some(pool) = pools().lock().ok().and_then(|p| p.get(&key).cloned()) {
            return pool;
        }
        let types = convert::view_item_types(view).unwrap_or("Movie,Series");
        let read: Option<QueryResult<BaseItemDto>> = self.get(&Q::new("/Items").s("userId", &uid).s("ParentId", &guid)
            .b("Recursive", true).s("IncludeItemTypes", types).s("ImageTypes", "Backdrop").s("SortBy", "Random")
            .i("Limit", POOL).s("ImageTypeLimit", "1").s("EnableImageTypes", "Backdrop")
            .b("EnableUserData", false).build());
        // a failed read is not remembered: the next Home load asks again
        let Some(read) = read else { return Vec::new() };
        let pool: Vec<String> = read.items.iter().map(images::backdrop).filter(|p| !p.is_empty()).collect();
        if let Ok(mut p) = pools().lock() { p.insert(key, pool.clone()); }
        pool
    }

    /// The art each of `views` (My Media's libraries) wears under `t`, by the library's rating
    /// key; nothing with the tiles off. A static pick made here is kept with the settings.
    pub(crate) fn library_tiles(&self, views: &[BaseItemDto], t: Tiles) -> Vec<(String, String)> {
        if t.mode == LibraryThumbs::Off { return Vec::new(); }
        let kept = if t.mode == LibraryThumbs::Static {
            crate::catalog::session::peek().ui_prefs.library_thumb_picks.clone()
        } else { Default::default() };
        let libraries: Vec<&BaseItemDto> = views.iter().filter(|v| convert::section(v).is_some()).collect();
        // a pick kept under a library's id alone (before picks were the profile's) is not this
        // profile's: it reads as none, and a fresh one is drawn
        let own = |view: &BaseItemDto| self.library_key(view).and_then(|key| kept.get(&key).cloned());
        let pools: Vec<Vec<String>> = std::thread::scope(|s| {
            let asks: Vec<_> = libraries.iter().map(|&view| own(view).is_none()
                .then(|| nj_base::task::beside(s, "home-library-art", move || self.library_art(view)))).collect();
            asks.into_iter().map(|ask| ask.map(|ask| ask.finish()).unwrap_or_default()).collect()
        });
        let draw = mix((process_salt(), std::time::SystemTime::now()));
        let mut fresh = Vec::new();
        let tiles = libraries.iter().zip(pools).filter_map(|(view, pool)| {
            let rk = ids::rating_key(&view.id);
            if let Some(art) = own(view) { return Some((rk, art)); }
            let mut last = last_picks().lock().ok()?;
            let at = pick(&pool, &rk, t, last.get(&rk).copied(), draw)?;
            last.insert(rk.clone(), at);
            if let (LibraryThumbs::Static, Some(key)) = (t.mode, self.library_key(view)) { fresh.push((key, pool[at].clone())); }
            Some((rk, pool[at].clone()))
        }).collect();
        if !fresh.is_empty() {
            // kept only while the settings still ask for these picks (no Regenerate since); written
            // on the storage worker, so Home's rows never wait on the flash
            let _ = nj_base::storage_worker::submit_retained(move || {
                crate::catalog::session::ui_prefs::save(|p| if p.library_thumbs == LibraryThumbs::Static
                    && p.library_thumb_seed == t.seed { p.library_thumb_picks.extend(fresh); })
            });
        }
        tiles
    }
}

/// A process restart, as far as the candidates go: every library's read is forgotten.
#[cfg(test)]
pub(crate) fn forget_pools_for_test() {
    if let Ok(mut p) = pools().lock() { p.clear(); }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pool(n: usize) -> Vec<String> {
        (0..n).map(|i| format!("/library/metadata/{i}/art/a")).collect()
    }

    /// A static tile is the same candidate visit after visit for one count, and Regenerate's next
    /// count picks again; across libraries the picks differ.
    #[test]
    fn a_static_pick_holds_until_regenerated() {
        let p = pool(24);
        let t = Tiles { mode: LibraryThumbs::Static, seed: 0 };
        let first = pick(&p, "17", t, None, 1).unwrap();
        for draw in 2..20 {
            assert_eq!(pick(&p, "17", t, Some(first), draw), Some(first), "visit {draw} keeps it");
        }
        let moved = (1..12).map(|seed| pick(&p, "17", Tiles { seed, ..t }, Some(first), 0).unwrap()).filter(|&at| at != first).count();
        assert!(moved >= 9, "Regenerate picks again: {moved} of 11 counts moved it");
        let libraries: std::collections::HashSet<_> = (0..12).map(|l| pick(&p, &l.to_string(), t, None, 0).unwrap()).collect();
        assert!(libraries.len() > 1, "libraries draw their own");
    }

    /// A dynamic tile picks again on every load and never repeats the one it just wore.
    #[test]
    fn a_dynamic_pick_changes_every_load() {
        let p = pool(24);
        let t = Tiles { mode: LibraryThumbs::Dynamic, seed: 0 };
        let mut last = None;
        let mut seen = std::collections::HashSet::new();
        for draw in 0..30u64 {
            let at = pick(&p, "17", t, last, draw).unwrap();
            assert_ne!(Some(at), last, "load {draw} shows another backdrop");
            seen.insert(at);
            last = Some(at);
        }
        assert!(seen.len() > 5, "{seen:?}");
        assert_eq!(pick(&pool(1), "17", t, Some(0), 3), Some(0), "one candidate is all there is");
    }

    /// Off picks nothing, and nothing is picked from no candidates.
    #[test]
    fn off_and_an_empty_library_pick_nothing() {
        assert_eq!(pick(&pool(5), "17", Tiles::default(), None, 0), None);
        assert_eq!(pick(&[], "17", Tiles { mode: LibraryThumbs::Static, seed: 0 }, None, 0), None);
        assert_eq!(Tiles::of(&UiPrefs::default()), Tiles::default(), "the default is off");
    }
}
