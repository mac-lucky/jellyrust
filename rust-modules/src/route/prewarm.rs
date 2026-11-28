//! **Instant Playback (prewarm)**, Litefin's `enablePrewarm` (`docs/litefin-settings.md` 7): a
//! details page negotiates its Play's PlaybackInfo ahead of the press, and Play starts from that
//! answer while it still describes what Play itself would ask.
//!
//! The rules are Litefin's (`PrewarmManager`), in this client's terms:
//!
//! - One prewarm per details page, for what its Play button would start, and none while a
//!   playback (a trailer preview included) runs or resolves, while the TV has the app in the
//!   background, or for an item with nothing to play (`decision::prewarm`).
//! - The prewarm runs Play's own resolve (`plan::build_stream` with `ResolveEnv::prewarm`) up to
//!   the PlaybackInfo answer: no PlayQueue, and no bitrate test of its own (a remote Auto quality
//!   whose measurement is not fresh is not prewarmed).
//! - Play is handed whatever the slot holds at the press ([`take`]); the answer is used only when
//!   the ask Play builds is the one it was negotiated under ([`AskKey`]: the item, its version, the
//!   audio and subtitle tracks, the start, the quality ceiling and direct-play flags, the TV's
//!   capabilities and every local setting), and only within Litefin's 3 minutes ([`TTL`]).
//!   Otherwise Play negotiates as it always did. Each answer is used at most once.
//! - The page leaving, the app going to the background or a newer prewarm drops an unused
//!   answer ([`clear`]).
//!
//! An unused answer is released as JellyRust releases an encoder it negotiated and will not open:
//! `transcode_stop`, which sends `DELETE /Videos/ActiveEncodings` for a conversion and nothing
//! for a direct play. The server starts no job before the stream URL is opened, and the ask opens
//! no live stream (`AutoOpenLiveStream: false`), so this holds nothing open either way.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::catalog::ServerId;

/// How long a prewarmed answer may be used: Litefin's `_ttlMs`.
pub(crate) const TTL: Duration = Duration::from_secs(180);

/// Everything a negotiation was asked under. Play uses a prewarmed answer only when its own ask
/// is equal.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AskKey {
    pub sid: ServerId,
    pub rk: String,
    pub media_source_id: Option<String>,
    pub audio_index: Option<i64>,
    pub subtitle_index: Option<i64>,
    pub start_ticks: i64,
    pub ceiling: Option<crate::catalog::Ceiling>,
    pub direct_play: bool,
    pub video_copy: bool,
    pub forced: bool,
    pub caps: nj_platform::devcaps::Caps,
    /// The DeviceProfile's capability read-out (`Capabilities::summary`): the Dolby Vision and HDR
    /// answers a late probe may still change.
    pub profile: String,
    /// The local settings the DeviceProfile and the picks read (the force states among them).
    pub prefs: crate::catalog::session::UiPrefs,
}

impl AskKey {
    /// The ask `sid`'s `ask` makes under the current local settings.
    pub(crate) fn of(sid: ServerId, ask: &crate::catalog::PlaybackAsk<'_>) -> Self {
        Self {
            sid,
            rk: ask.rk.to_string(),
            media_source_id: ask.media_source_id.map(str::to_string),
            audio_index: ask.audio_index,
            subtitle_index: ask.subtitle_index,
            start_ticks: ask.start_ticks,
            ceiling: ask.ceiling,
            direct_play: ask.direct_play,
            video_copy: ask.video_copy,
            forced: ask.forced,
            caps: ask.caps.clone(),
            profile: crate::catalog::capabilities::Capabilities::for_attempt(ask.caps).summary(),
            prefs: crate::catalog::session::peek().ui_prefs.clone(),
        }
    }

    /// Why a negotiation asked under `self` does not answer `play`, the first difference found;
    /// `None` when it does.
    pub(crate) fn stale_for(&self, play: &AskKey) -> Option<&'static str> {
        Some(if (self.sid, &self.rk) != (play.sid, &play.rk) {
            "another item"
        } else if self.media_source_id != play.media_source_id {
            "another version"
        } else if self.audio_index != play.audio_index {
            "another audio track"
        } else if self.subtitle_index != play.subtitle_index {
            "another subtitle"
        } else if self.start_ticks != play.start_ticks {
            "another start"
        } else if (self.ceiling, self.direct_play, self.video_copy, self.forced)
            != (play.ceiling, play.direct_play, play.video_copy, play.forced)
        {
            "another quality or direct play setting"
        } else if self.caps != play.caps || self.profile != play.profile {
            "the TV's capabilities changed"
        } else if self.prefs != play.prefs {
            "a setting changed"
        } else {
            return None;
        })
    }
}

/// A negotiated answer waiting for Play.
#[derive(Debug)]
pub(crate) struct Prewarmed {
    pub key: AskKey,
    /// The app's session string the answer's PlaySessionId is filed under; Play adopts it.
    pub session: String,
    pub negotiated: crate::catalog::Negotiated,
    pub at: Instant,
}

impl Prewarmed {
    pub(crate) fn new(key: AskKey, session: String, negotiated: crate::catalog::Negotiated) -> Self {
        Self { key, session, negotiated, at: Instant::now() }
    }
}

enum Slot {
    Empty,
    /// A prewarm of this generation is negotiating for this item.
    Pending(u64, ServerId, String),
    Ready(Arc<Prewarmed>),
}

static SLOT: Mutex<(u64, Slot)> = Mutex::new((0, Slot::Empty));

fn slot() -> std::sync::MutexGuard<'static, (u64, Slot)> {
    SLOT.lock().unwrap_or_else(|e| e.into_inner())
}

/// Start a prewarm of `(sid, rk)`: its generation, for [`land`]. Whatever the slot held is dropped
/// (and released).
pub(crate) fn begin(sid: ServerId, rk: &str) -> u64 {
    let (gen, old) = {
        let mut s = slot();
        let gen = s.0 + 1;
        s.0 = gen;
        (gen, std::mem::replace(&mut s.1, Slot::Pending(gen, sid, rk.to_string())))
    };
    if let Slot::Ready(old) = old {
        release(old, "a newer prewarm");
    }
    gen
}

/// File prewarm `gen`'s answer for Play. Handed back when the slot has moved on since `begin` (a
/// Play took it, the page left, a newer prewarm began), for the worker to release.
pub(crate) fn land(gen: u64, p: Prewarmed) -> Option<Prewarmed> {
    let mut s = slot();
    if matches!(s.1, Slot::Pending(g, ..) if g == gen) {
        crate::player::log(&format!("prewarm: PlaybackInfo ready for {} ({}, play_session={})",
            p.key.rk, p.negotiated.method.as_str(), p.negotiated.play_session_id));
        s.1 = Slot::Ready(Arc::new(p));
        None
    } else {
        Some(p)
    }
}

/// A prewarm `gen` found nothing to file (refused, unreachable, skipped): the slot empties.
pub(crate) fn abandon(gen: u64) {
    let mut s = slot();
    if matches!(s.1, Slot::Pending(g, ..) if g == gen) {
        s.1 = Slot::Empty;
    }
}

/// What a Play press finds: the waiting answer and its age in ms, or nothing. The slot empties
/// either way, so a prewarm still negotiating is released when it lands, and an answer past
/// [`TTL`] is released here.
pub(crate) fn take() -> Option<(Arc<Prewarmed>, u64)> {
    let old = std::mem::replace(&mut slot().1, Slot::Empty);
    let Slot::Ready(p) = old else { return None };
    let age = p.at.elapsed();
    if age >= TTL {
        release(p, "it expired");
        return None;
    }
    Some((p, age.as_millis() as u64))
}

/// Drop an unused answer for `(sid, rk)`, the item a page prewarmed (the page left, the app went to
/// the background); a prewarm of it still negotiating is released when it lands. Another item's
/// answer stays.
pub(crate) fn clear(sid: ServerId, rk: &str) {
    let old = {
        let mut s = slot();
        let ours = match &s.1 {
            Slot::Ready(p) => p.key.sid == sid && p.key.rk == rk,
            Slot::Pending(_, psid, prk) => *psid == sid && prk == rk,
            Slot::Empty => false,
        };
        if !ours {
            return;
        }
        std::mem::replace(&mut s.1, Slot::Empty)
    };
    if let Slot::Ready(p) = old {
        release(p, "the page left");
    }
}

/// Is a prewarm waiting or negotiating?
#[cfg(test)]
pub(crate) fn occupied() -> bool {
    !matches!(slot().1, Slot::Empty)
}

/// Is an answer waiting for Play?
#[cfg(test)]
pub(crate) fn ready() -> bool {
    matches!(slot().1, Slot::Ready(_))
}

#[cfg(test)]
pub(crate) fn reset_for_test() {
    *slot() = (0, Slot::Empty);
}

/// Release an unused answer off the main thread ([`release_now`]).
pub(crate) fn release(p: Arc<Prewarmed>, why: &str) {
    crate::player::log(&format!("prewarm: dropped the PlaybackInfo for {} ({why})", p.key.rk));
    if p.negotiated.method == crate::catalog::PlayMethod::Transcode {
        let _ = nj_base::task::spawn_small("prewarm release", move || release_now(&p));
    }
}

/// Release an unused answer on this thread: end a conversion's encoder the server was asked for
/// (`transcode_stop`, nothing for a direct play).
pub(crate) fn release_now(p: &Prewarmed) {
    if let Some(client) = crate::catalog::client_for(p.key.sid) {
        let _ = client.transcode_stop(&p.session);
    }
}
