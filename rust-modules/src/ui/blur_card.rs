//! library-modes slice: a loading card's **BlurHash placeholder** (Litefin's Disable BlurHash in
//! Library, off): the picture's BlurHash decoded to a [`SIDE`] x [`SIDE`] texture and stretched over
//! the card until its poster lands, then the poster fading in over it in [`FADE_MS`]
//! (`.blurhash-canvas`, `transition: opacity 250ms ease-out`, a 20 x 20 canvas).
//!
//! A render resource, like `ui::tex`: the textures and the fade clocks live in a frame-thread
//! [`Cache`], never in logical state. The decode is the caller's function (the library names no
//! application decoder; the Library passes `jf::blurhash::pixels`) and runs on a worker: [`want`]
//! only queues a hash, [`prepare`] hands a batch to one worker at a time, takes its pixels back
//! through a channel and uploads at most [`UPLOADS_PER_FRAME`] of them. **The bound is the
//! budget**: at most [`CAP`] textures of [`SIDE`] x [`SIDE`] RGBA8 texels each, [`CAP_BYTES`] in all, the
//! least recently drawn evicted first and never one drawn this frame or the last; a hash wanted
//! while every resident one is that fresh waits (its card keeps the plain fill) until one ages.
//!
//! The fade reports from its ADVANCE ([`prepare`]) and never from a read ([`poster_alpha`]): a
//! running fade asks the gate for its next frame, and a card at rest asks nothing, the
//! `ui/xfade.rs` rule. A poster the card never waited on (a cache hit) draws at once, unfaded.
use std::cell::RefCell;
use std::hash::{Hash, Hasher};
use std::sync::mpsc::{self, Receiver, Sender};

/// Litefin's canvas side.
pub(crate) const SIDE: u32 = 20;
/// The most placeholder textures resident at once: several screenfuls of the densest view (twelve
/// small posters a row).
pub(crate) const CAP: usize = 128;
/// [`CAP`] textures of [`SIDE`] x [`SIDE`] RGBA8 texels: 200 KiB, the whole budget.
pub(crate) const CAP_BYTES: usize = CAP * (SIDE * SIDE * 4) as usize;
/// The poster's fade in over its placeholder.
pub(crate) const FADE_MS: u32 = 250;
/// Hashes one worker decodes at a time.
const BATCH: usize = 32;
/// Textures uploaded in one frame (each is 1.6 KiB).
pub(crate) const UPLOADS_PER_FRAME: usize = 16;

/// The application's decoder: a hash as `w` x `h` RGBA8, or `None` when it is malformed.
pub(crate) type Decode = fn(&str, u32, u32) -> Option<Vec<u8>>;

struct Entry {
    key: u64,
    /// The texture, 0 until its pixels are uploaded.
    tex: u32,
    /// Pixels back from the worker, waiting for an upload slot.
    pixels: Option<Vec<u8>>,
    /// The frame serial it was last drawn on.
    used: u32,
    /// The card drew this placeholder while its poster was still loading.
    shown: bool,
    /// When the poster landed over a shown placeholder (the frame clock, ms).
    landed: Option<u32>,
}

pub(crate) struct Cache {
    entries: Vec<Entry>,
    queued: Vec<(u64, String)>,
    in_flight: bool,
    tx: Sender<Vec<(u64, Option<Vec<u8>>)>>,
    rx: Receiver<Vec<(u64, Option<Vec<u8>>)>>,
    frame: u32,
    upload: fn(&[u8]) -> u32,
    delete: fn(u32),
    /// Decode on the calling thread (tests only: a host test has no frame loop to wake).
    inline: bool,
}

fn key_of(hash: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    hash.hash(&mut h);
    h.finish()
}

fn gl_upload(px: &[u8]) -> u32 {
    nj_gfx::gfx::upload_rgba(0, SIDE as i32, SIDE as i32, px.as_ptr())
}

impl Cache {
    pub(crate) fn new(upload: fn(&[u8]) -> u32, delete: fn(u32)) -> Self {
        let (tx, rx) = mpsc::channel();
        Self { entries: Vec::new(), queued: Vec::new(), in_flight: false, tx, rx, frame: 0, upload, delete, inline: false }
    }

    #[cfg(test)]
    pub(crate) fn inline(upload: fn(&[u8]) -> u32, delete: fn(u32)) -> Self {
        Self { inline: true, ..Self::new(upload, delete) }
    }

    fn at(&mut self, hash: &str) -> Option<&mut Entry> {
        let key = key_of(hash);
        self.entries.iter_mut().find(|e| e.key == key)
    }

    /// Ask for `hash`'s placeholder: queued for the next worker batch unless it is known, or
    /// refused while [`CAP`] entries are all too fresh to evict (the caller asks again next frame).
    pub(crate) fn want(&mut self, hash: &str) {
        if hash.is_empty() || self.at(hash).is_some() { return; }
        self.evict(CAP - 1);
        if self.entries.len() >= CAP { return; }
        let key = key_of(hash);
        self.entries.push(Entry { key, tex: 0, pixels: None, used: self.frame, shown: false, landed: None });
        self.queued.push((key, hash.to_owned()));
    }

    /// One frame's work, before the draw: take a worker's pixels back, upload a few, start the
    /// next batch, and ask for the next frame while a poster is fading in.
    pub(crate) fn prepare(&mut self, decode: Decode, now: u32) {
        self.frame = self.frame.wrapping_add(1);
        while let Ok(batch) = self.rx.try_recv() {
            self.in_flight = false;
            for (key, px) in batch {
                match (self.entries.iter_mut().find(|e| e.key == key), px) {
                    (Some(e), Some(px)) => e.pixels = Some(px),
                    // a malformed hash stays known (never decoded again) with no texture
                    _ => {}
                }
            }
        }
        let mut uploads = 0;
        for e in self.entries.iter_mut().filter(|e| e.tex == 0 && e.pixels.is_some()) {
            if uploads == UPLOADS_PER_FRAME { break; }
            let px = e.pixels.take().unwrap_or_default();
            e.tex = (self.upload)(&px);
            uploads += 1;
        }
        if uploads > 0 { nj_machine::idle::invalidate(); }
        if !self.in_flight && !self.queued.is_empty() {
            let batch: Vec<_> = self.queued.drain(..self.queued.len().min(BATCH)).collect();
            if self.inline {
                let _ = self.tx.send(batch.into_iter().map(|(k, h)| (k, decode(&h, SIDE, SIDE))).collect());
            } else {
                let keys: Vec<u64> = batch.iter().map(|(k, _)| *k).collect();
                let tx = self.tx.clone();
                self.in_flight = nj_base::task::spawn("blurhash", move || {
                    let _ = tx.send(batch.into_iter().map(|(k, h)| (k, decode(&h, SIDE, SIDE))).collect());
                    nj_machine::present::wake_from_worker();
                }).is_some();
                // a refused worker took its batch with it: forget those hashes, so the cards still
                // on screen want them again
                if !self.in_flight { self.entries.retain(|e| !keys.contains(&e.key)); }
            }
        }
        if self.entries.iter().any(|e| e.landed.is_some_and(|t| now.wrapping_sub(t) < FADE_MS)) {
            nj_machine::idle::invalidate();
        }
    }

    /// Drop the least recently drawn entries over `limit`, never one drawn this frame or the last.
    fn evict(&mut self, limit: usize) {
        while self.entries.len() > limit {
            let frame = self.frame;
            let Some(at) = self.entries.iter().enumerate()
                .filter(|(_, e)| frame.wrapping_sub(e.used) > 1)
                .min_by_key(|(_, e)| e.used).map(|(at, _)| at) else { return };
            let gone = self.entries.swap_remove(at);
            self.queued.retain(|(k, _)| *k != gone.key);
            if gone.tex != 0 { (self.delete)(gone.tex); }
        }
    }

    /// `hash`'s texture, 0 while it is not resident; a resident one counts as drawn this frame.
    pub(crate) fn texture(&mut self, hash: &str) -> u32 {
        let frame = self.frame;
        self.at(hash).map_or(0, |e| { e.used = frame; e.tex })
    }

    /// The poster's opacity over `hash`'s placeholder at `now`: 0 while it loads (and the
    /// placeholder is drawn), rising to 1 over [`FADE_MS`] from the frame it landed, 1 at once
    /// for a poster that never waited on its placeholder.
    pub(crate) fn poster_alpha(&mut self, hash: &str, poster_ready: bool, now: u32) -> f32 {
        let Some(e) = self.at(hash) else { return 1.0 };
        if !poster_ready {
            e.shown |= e.tex != 0;
            // a poster gone again (evicted from the texture cache) fades in again when it is back
            e.landed = None;
            return 0.0;
        }
        if !e.shown { return 1.0; }
        let landed = *e.landed.get_or_insert_with(|| {
            // the landing is an event: the first frame of the fade must follow it
            nj_machine::idle::invalidate();
            now
        });
        let t = (now.wrapping_sub(landed) as f32 / FADE_MS as f32).clamp(0.0, 1.0);
        1.0 - (1.0 - t) * (1.0 - t)
    }

    pub(crate) fn resident(&self) -> (usize, usize) {
        let n = self.entries.iter().filter(|e| e.tex != 0).count();
        (n, n * (SIDE * SIDE * 4) as usize)
    }
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::new(gl_upload, nj_gfx::gfx::delete_tex));
}

/// [`Cache::want`] on this thread's cache.
pub(crate) fn want(hash: &str) {
    CACHE.with(|c| c.borrow_mut().want(hash));
}

/// [`Cache::prepare`] on this thread's cache, at the frame clock.
pub(crate) fn prepare(decode: Decode) {
    let now = crate::ui::card_motion::frame_ms();
    CACHE.with(|c| c.borrow_mut().prepare(decode, now));
}

/// [`Cache::texture`] on this thread's cache.
pub(crate) fn texture(hash: &str) -> u32 {
    if hash.is_empty() { return 0; }
    CACHE.with(|c| c.borrow_mut().texture(hash))
}

/// [`Cache::poster_alpha`] on this thread's cache, at the frame clock.
pub(crate) fn poster_alpha(hash: &str, poster_ready: bool) -> f32 {
    if hash.is_empty() { return 1.0; }
    let now = crate::ui::card_motion::frame_ms();
    CACHE.with(|c| c.borrow_mut().poster_alpha(hash, poster_ready, now))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        static NEXT: Cell<u32> = const { Cell::new(0) };
        static DELETED: Cell<usize> = const { Cell::new(0) };
    }
    fn upload(px: &[u8]) -> u32 {
        assert_eq!(px.len(), (SIDE * SIDE * 4) as usize, "a placeholder is SIDE x SIDE RGBA8");
        NEXT.with(|n| { n.set(n.get() + 1); n.get() })
    }
    fn delete(_: u32) { DELETED.with(|d| d.set(d.get() + 1)); }
    fn decode(hash: &str, w: u32, h: u32) -> Option<Vec<u8>> {
        (hash != "bad").then(|| vec![0x80; (w * h * 4) as usize])
    }
    fn asked_to_repaint() -> bool {
        nj_machine::idle::frame_begin(1.0 / 60.0);
        nj_machine::idle::note_present(0);
        nj_machine::idle::should_present(0)
    }

    /// A wanted hash is decoded through the caller's decoder and uploaded once; a malformed one
    /// stays known without a texture and is never decoded again.
    #[test]
    fn a_wanted_hash_becomes_one_texture() {
        let mut c = Cache::inline(upload, delete);
        c.want("LEHV6nWB2yk8pyo0adR*.7kCMdnj");
        c.want("LEHV6nWB2yk8pyo0adR*.7kCMdnj");
        c.want("bad");
        assert_eq!(c.texture("LEHV6nWB2yk8pyo0adR*.7kCMdnj"), 0, "nothing before a frame's prepare");
        c.prepare(decode, 0);
        c.prepare(decode, 16);
        assert_ne!(c.texture("LEHV6nWB2yk8pyo0adR*.7kCMdnj"), 0);
        assert_eq!(c.texture("bad"), 0);
        assert_eq!(c.resident().0, 1);
        assert_eq!(c.texture(""), 0);
    }

    /// The texture budget: however many hashes a long scroll asks for, at most CAP textures of
    /// SIDE x SIDE texels stay resident, the oldest drawn going first and never one drawn this frame.
    #[test]
    fn residency_never_passes_the_cap() {
        let mut c = Cache::inline(upload, delete);
        for frame in 0..40u32 {
            for i in 0..12 {
                let h = format!("hash-{frame}-{i}");
                c.want(&h);
                c.texture(&h);
            }
            c.prepare(decode, frame * 16);
            let (n, bytes) = c.resident();
            assert!(n <= CAP && bytes <= CAP_BYTES, "frame {frame}: {n} textures, {bytes} bytes");
            assert!(c.entries.len() <= CAP);
        }
        assert!(DELETED.with(Cell::get) > 0, "the oldest were evicted");
        assert_eq!(CAP_BYTES, 128 * 1600, "200 KiB in all");
        let drawn = "hash-39-11";
        assert!(c.entries.iter().any(|e| e.key == key_of(drawn)), "the last drawn survives");
    }

    /// The cap holds when a jump draws a whole new screenful in the frame after another (twelve
    /// small posters a row, a letter jump): the hashes that do not fit wait, without placeholder,
    /// until the old window ages out, and then get theirs.
    #[test]
    fn two_fresh_windows_in_a_row_stay_under_the_cap() {
        let mut c = Cache::inline(upload, delete);
        let window = |frame: u32| (0..80).map(move |i| format!("w{frame}-{i}"));
        for frame in 0..2u32 {
            for h in window(frame) {
                c.want(&h);
                c.texture(&h);
            }
            c.prepare(decode, frame * 16);
            assert!(c.entries.len() <= CAP && c.resident().1 <= CAP_BYTES, "frame {frame}: {} entries", c.entries.len());
        }
        let waiting = window(1).filter(|h| c.at(h).is_none()).count();
        assert!(waiting > 0, "the second window did not all fit beside the first");
        for frame in 2..5u32 {
            for h in window(1) {
                c.want(&h);
                c.texture(&h);
            }
            c.prepare(decode, frame * 16);
            assert!(c.entries.len() <= CAP);
        }
        assert!(window(1).all(|h| c.at(&h).is_some()), "once the old window aged, the new one has every placeholder");
    }

    /// A poster that leaves the texture cache and comes back over its placeholder fades in again
    /// rather than cutting in.
    #[test]
    fn a_poster_that_lands_again_fades_again() {
        let _g = nj_base::testlock::serial();
        let mut c = Cache::inline(upload, delete);
        c.want("h");
        c.prepare(decode, 0);
        c.prepare(decode, 16);
        c.poster_alpha("h", false, 32);
        c.poster_alpha("h", true, 48);
        assert_eq!(c.poster_alpha("h", true, 48 + FADE_MS), 1.0, "the first fade ran");
        assert_eq!(c.poster_alpha("h", false, 1000), 0.0, "evicted: the placeholder again");
        assert_eq!(c.poster_alpha("h", true, 1016), 0.0, "back: the fade starts over");
        assert!(c.poster_alpha("h", true, 1016 + FADE_MS / 2) < 1.0);
        assert_eq!(c.poster_alpha("h", true, 1016 + FADE_MS), 1.0);
    }

    /// Uploads are spread over frames: no frame uploads more than its share.
    #[test]
    fn uploads_are_bounded_per_frame() {
        let mut c = Cache::inline(upload, delete);
        for i in 0..40 { c.want(&format!("h{i}")); }
        c.prepare(decode, 0); // the batch decodes
        c.prepare(decode, 16);
        assert_eq!(c.resident().0, UPLOADS_PER_FRAME);
        c.prepare(decode, 32);
        assert_eq!(c.resident().0, 2 * UPLOADS_PER_FRAME);
    }

    /// The crossfade ANIMATES: a poster landing over a shown placeholder fades in over FADE_MS,
    /// and every frame of the fade asks the gate for the next.
    #[test]
    fn a_landing_poster_fades_in_and_asks_for_each_frame() {
        let _g = nj_base::testlock::serial();
        let mut c = Cache::inline(upload, delete);
        c.want("h");
        c.prepare(decode, 0);
        c.prepare(decode, 16);
        assert_eq!(c.poster_alpha("h", false, 32), 0.0, "loading: the placeholder shows");
        asked_to_repaint();
        assert_eq!(c.poster_alpha("h", true, 48), 0.0, "the landing frame starts at the placeholder");
        assert!(asked_to_repaint(), "the landing asks for the fade's first frame");
        let mut last = 0.0;
        for f in 1..=16u32 {
            let now = 48 + f * 16;
            c.prepare(decode, now);
            let a = c.poster_alpha("h", true, now);
            assert!(a >= last, "frame {f}: the fade only rises");
            last = a;
            if now - 48 < FADE_MS { assert!(asked_to_repaint(), "frame {f} of the fade must repaint"); }
        }
        assert_eq!(last, 1.0, "the poster ends opaque");
    }

    /// ...and RESTS: a finished fade, a poster that never waited and a cache of resident
    /// placeholders ask nothing of the gate.
    #[test]
    fn a_rested_card_asks_nothing() {
        let _g = nj_base::testlock::serial();
        let mut c = Cache::inline(upload, delete);
        c.want("h");
        c.want("hit");
        c.prepare(decode, 0);
        c.prepare(decode, 16);
        c.poster_alpha("h", false, 32);
        c.poster_alpha("h", true, 48);
        c.prepare(decode, 48 + FADE_MS);
        asked_to_repaint();
        for f in 0..8u32 {
            let now = 48 + FADE_MS + 16 * (f + 1);
            c.prepare(decode, now);
            assert_eq!(c.poster_alpha("h", true, now), 1.0);
            assert_eq!(c.poster_alpha("hit", true, now), 1.0, "a cache hit draws at once");
        }
        assert!(!asked_to_repaint(), "nothing fades, nothing asks");
    }
}
