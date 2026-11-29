//! **The player's INPUT state, owned by [`crate::screens::player::PlayerScreen`]** (restructure
//! spec §9, phase 9): the held-key timer, the repeat gate, the scrub gesture, the HUD's focus
//! cursor and the HUD's own timer/dismissal state.
//!
//! Every type here was a `nj_run` loop local through phase 1b-i and an `App` field from 1b-ii
//! on; phase 9 moves them into the player's `Screen` instance unchanged, which is what §2.2 means
//! by "HUD/scrub/held/up_next/overlays belong to `PlayerScreen`". Two fields are NEW here and were
//! `player::TX` atomics before — [`HudState::until`] and [`Scrub::ns`] — because a decision read
//! from another thread is a PUBLISHED snapshot of state its owner holds, not state that lives in
//! the atomic (§2.3). [`crate::screens::player::PlayerScreen::publish`] writes both into `TX`
//! after every step, and is the only writer.
//!
//! The predicates are pure and take `now` rather than calling `SDL_GetTicks`, so the host suite
//! can grade them: `hud_visibility_tests` moved here under its own name from `app/playback.rs`
//! (§11's test-module homes). `repeat_gate_tests` came the same way and has since moved ON, to
//! `screens::registry` beside the `RepeatGate` it grades — the item context menu became a surface
//! in phase 10 and needs the same cadence, and a screen may not name a sibling family for a shared
//! word (§2.1).

use std::os::raw::c_int;

/// Is the transport HUD on screen? Its timer is live, OR playback is paused, OR the pipeline is
/// BUSY — unless the user explicitly dismissed it (UP from the top row), which holds until the
/// next key but cannot hide a stalled pipeline's read-out. Immediate dismissed seeks stay bare
/// through their first new picture; ordinary buffering still shows the read-out.
///
/// **The `loading()` term is load-bearing and there must be exactly ONE predicate.** The draw path
/// and the pointer path used to spell it out inline while the three KEY sites and the focus PARKER
/// did not, and the divergence was worst in the one state this app most needs a user to report:
/// stuck in `Buffering` with the 4.5 s linger expired, the transport is drawn, but every key site
/// believed it hidden — so the parker reset `hud.nav` to the scrubber on EVERY frame, UP was eaten
/// as a "reveal", and focus could not reach the control row at all. The `…` disc, and the
/// diagnostics read-out behind it, were unreachable in exactly the stall they explain.
///
/// It was briefly TWO functions, a timer-only `hud_shown` wrapped by this one. That is the same
/// trap with a friendlier name on it — seven call sites, no compiler help, and "shown" is the
/// obvious one to reach for. One predicate, no wrong choice.
#[inline]
pub(crate) fn hud_visible(ps: &crate::route::PlaybackSession, now: u32, until: u32, is_paused: bool, dismissed: bool) -> bool {
    ((now < until || is_paused) && !dismissed)
        || (crate::player::loading(ps) && !super::seek_jump::seek_stays_hidden(ps, dismissed))
}

// (`struct HeldKey` stood here — WHICH key the remote is holding, as one value: the sym the
// CLIENT-SIDE repeat timer was driving, the two instants that timer read, the hardware heartbeat
// that caught a dropped key-up, and the sym we watched go physically down. Deleted with the timer
// in restructure phase 10, whose last consumer was the item context menu; every discrete focus
// list in the app is an owned screen or a surface now and paces its own `Edge::Repeat` through
// `registry::RepeatGate` at `registry::PANEL_REPEAT_MS`.
//
// The one field that was never about that timer — `down_sym`, the PHANTOM-repeat discriminator
// (this television's key driver stamps `state & 0x100` on the first press after a system-keyboard
// session, because the panel ate the key-up; device-measured 2026-08-15) — survives as
// `app::App::down_sym`, a bare `u32`. `PlayerScreen::held` went with the struct: nothing had
// armed it since phase 9 moved the panels onto the dispatcher, so it wrote two constant zeros
// into the canonical state and was a field the shape pin paid for.)


/// Scrub-seek gesture state. This Magic Remote emits a HELD key as auto-repeat keydowns
/// (state 0x101, ~50ms apart) followed by ONE keyup on release; a TAP is a lone
/// keydown(0x001)+keyup(0x000). So: a fresh press does the fixed jump; the 0x101 repeats
/// engage the continuous scrub; the keyup is a reliable release. Taps commit on a short
/// debounce so quick taps accumulate.
pub(crate) struct Scrub {
    pub(crate) t: u32,          // last continuous-advance tick
    pub(crate) dir: i32,        // -1 back / +1 forward / 0 = no scrub in progress
    pub(crate) hold: bool,      // a 0x101 repeat arrived → continuous accelerating scrub engaged
    pub(crate) hold_since: u32, // when that hold engaged — the acceleration ramp is measured from here
    pub(crate) alive: u32,      // last held (0x101) event — for the lost-keyup safety commit
    pub(crate) commit_at: u32,  // tap released → commit at this tick (0 = none; a new press cancels)
    /// This gesture began on a HIDDEN HUD, so its press was spent raising the transport
    /// (`ScrubPress::Reveal`) rather than hopping. It is still a fully armed scrub — a user who
    /// keeps holding gets the ordinary continuous rewind, and `hold` engaging clears this — but if
    /// it turns out to have been a TAP, the release must throw the preview away instead of
    /// committing it: the preview sits on the seed, i.e. exactly where playback already is, and
    /// committing that is a full reopen+prime to no effect.
    pub(crate) reveal: bool,
    /// **The PREVIEW position, in ns; `-1` = not scrubbing.**
    ///
    /// This was `player::TX.scrub_ns` and is now the gesture's own field, published back into that
    /// atomic by `PlayerScreen::publish` (§2.3, and the module doc). It sits here rather than
    /// beside the HUD because it IS the gesture — `begin`/`disengage` and the per-frame continuous
    /// advance are the only things that move it, and the draw path reads the published copy.
    pub(crate) ns: i64,
    /// **A pointer is DRAGGING the bar right now** (restructure phase 12, PX-PLAYER).
    ///
    /// It was `app::input::Pointer::drag`, a field of the loop's pointer machine — which is what
    /// made pointer scrubbing disappear the moment `PlayerScreen` began answering
    /// `HitSource::Engine`: the flag's only producer was `app/run.rs`'s own click block, and that
    /// block became unreachable while its two readers (the motion arm's preview and the
    /// button-up's commit) stayed live and idle. The gesture is the screen's, so the flag is too.
    ///
    /// It is what distinguishes a drag from a HELD KEY on the same preview: the key gesture runs
    /// the accelerating ramp from `Tick`, and a drag must not — the pointer says where the preview
    /// is, once per motion event, and an advance underneath it would fight the hand.
    pub(crate) drag: bool,
    // ---- osd-features slice
    /// Confirm seeking with OK: the gesture ended and its preview ([`ns`](Self::ns)) waits for OK.
    /// Meaningful only while `ns` is live; the screen's `Tick` drops it with the preview.
    pub(crate) awaiting_ok: bool,
    /// The scrub session's ramp so far (how long its holds have run) and the direction of the
    /// last one, which a hold later in the same session carries on from
    /// ([`Self::carried_ramp_ms`]).
    pub(crate) ramp_ms: u32,
    pub(crate) ramp_dir: i32,
}
impl Scrub {
    /// No scrub in progress and no tap commit pending — where the loop starts.
    pub(crate) const IDLE: Scrub = Scrub {
        t: 0,
        dir: 0,
        hold: false,
        hold_since: 0,
        alive: 0,
        commit_at: 0,
        reveal: false,
        ns: -1,
        drag: false,
        awaiting_ok: false,
        ramp_ms: 0,
        ramp_dir: 0,
    };
    /// Start a WHOLE gesture in `now`/`fwd` — every field, not the four a press happens to care
    /// about.
    ///
    /// A gesture can also end without [`disengage`](Self::disengage) — a pointer drag's commit, or
    /// a fresh key press arriving on top of one — and `exit_player` never touches this at all, so
    /// `hold`/`hold_since` can outlive the gesture that set them and even the playback session.
    /// Arming only `dir`/`alive` on top of that leaves the per-frame advance reading a `hold_since`
    /// from minutes ago: its acceleration ramp is measured from there, so the first frame of a
    /// brand-new press runs at `SCRUB_MAX` and one tap slews the preview tens of seconds.
    pub(crate) fn begin(&mut self, now: u32, fwd: bool) {
        self.dir = if fwd { 1 } else { -1 };
        self.hold = false;
        self.hold_since = now;
        self.t = now;
        self.alive = now;
        self.commit_at = 0; // more input → cancel a pending tap commit
        self.reveal = false;
        self.drag = false; // a key gesture supersedes a pointer one
    }
    /// osd-features slice: Confirm seeking with OK ends a gesture keeping its preview for OK, and
    /// remembers how far its hold's ramp had run for the next hold of the same session.
    pub(crate) fn await_ok(&mut self, now: u32) {
        if self.hold {
            self.ramp_ms = now.wrapping_sub(self.hold_since);
            self.ramp_dir = self.dir;
        }
        self.disengage();
        self.awaiting_ok = true;
    }
    /// How far into the ramp a hold toward `dir` starts: where the session's last hold left it only
    /// when it reverses that hold inside a session waiting for OK with Reset seek speed on direction
    /// change off; every other hold starts at the base rate (today's restart, and Litefin's confirm
    /// mode, which restarts each hold in the same direction).
    pub(crate) fn carried_ramp_ms(&self, dir: i32, reset_on_reversal: bool) -> u32 {
        let reversed = self.ramp_dir != 0 && self.ramp_dir != dir;
        if self.awaiting_ok && self.ns >= 0 && reversed && !reset_on_reversal { self.ramp_ms } else { 0 }
    }
    /// End the gesture: no direction, no continuous hold, no drag and no reveal pending.
    /// `commit_at` is deliberately NOT cleared — most call sites leave a pending tap commit alone,
    /// and the one that IS that commit clears the field itself right after calling this.
    pub(crate) fn disengage(&mut self) {
        self.dir = 0;
        self.hold = false;
        self.reveal = false;
        self.drag = false;
    }
    /// **Where a target may legally land**: never before zero, and never inside the last three
    /// seconds, which is a seek past the point the pipeline can prime from. The one place the two
    /// bounds are written, shared by the key hop, the continuous ramp and the pointer drag — they
    /// were three copies of the same four lines in `app/run.rs` and `app/playback.rs`.
    ///
    /// A thin call-through to `appkit::player_hud::scrub_clamp_target` — the shared home for this
    /// formula and the tuning constants below, since `screens::detail::trailer`'s own hold-to-scrub
    /// (the trailer transport's LEFT/RIGHT) wants the exact same bound and `ci/check-deps.sh`'s
    /// `sibling` gate forbids that module from naming `crate::screens::player` to reach it here.
    /// Every call site in this file is unchanged.
    pub(crate) fn clamp_target(ns: i64, duration_ns: i64) -> i64 {
        crate::appkit::player_hud::scrub_clamp_target(ns, duration_ns)
    }
}
/// The player HUD's focus cursor: WHICH row owns focus, plus the item WITHIN the controls row.
/// One cursor, not two settings — the two are drawn together every frame (`draw_hud`), moved
/// together by UP/DOWN, and, the reason they are bundled here, must be RESET together when a new
/// playback session begins.
///
/// As loose `nj_run` locals they were never reset at all: `start_playback` sets the
/// route, the resume point and the HUD timer, but the focus cursor survived from the
/// PREVIOUS session — leave one movie with the Subtitles button focused (`focus == 1`),
/// start another, and the first OK opened the track menu instead of pausing. Bundling makes
/// "reset the HUD focus" one assignment that `start_playback` cannot half-do.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct HudNav {
    pub(crate) focus: i32, // 0 = seek bar, 1 = the controls row, `player_hud::FOCUS_BACK` the header's back arrow
    pub(crate) btn: i32,   // the controls row's item, `player_hud::BTN_*`
}
impl HudNav {
    /// Focus parked on the seek bar, the row on its first item — where a fresh session starts and
    /// where an auto-hidden HUD is re-parked.
    pub(crate) const HOME: HudNav = HudNav {
        focus: 0,
        btn: 0,
    };

    /// PURE: where the ring stands when a transport hidden for `hidden_ms` comes back (OSD Focus
    /// Restore): Play/Pause, the seek bar, or where it was. Only the OSD buttons (`discs`) park:
    /// a Skip or Up Next stand-in keeps the seek bar every build before the setting came back on.
    pub(crate) fn restored(self, mode: crate::catalog::session::OsdFocusRestore, discs: bool, hidden_ms: u32) -> HudNav {
        match (discs, mode.lands_on_play(hidden_ms)) {
            (false, _) | (true, Some(false)) => HudNav { focus: 0, ..self },
            (true, Some(true)) => HudNav { focus: 1, btn: crate::appkit::player_hud::BTN_PLAY },
            (true, None) => self,
        }
    }
}
/// Everything the player remembers ABOUT the transport HUD between frames: its auto-hide deadline,
/// where its focus cursor is parked, whether the user dismissed it, and the two control-row edges
/// the per-frame block near the bottom of the loop compares against this frame's slot.
///
/// The cursor keeps its own type ([`HudNav`]) rather than dissolving into fields here: the
/// helpers take it as `&mut HudNav`, and one of them (`start_playback`) is where the per-session
/// reset happens.
///
/// Named `HudState` and not `Hud` so it does not read as `focusprobe::Hud`, which is that
/// module's own snapshot of the cursor plus a computed `visible`, built beside this one at
/// the tail of the loop.
pub(crate) struct HudState {
    /// the focus cursor, reset per session by `start_playback`
    pub(crate) nav: HudNav,
    /// **The auto-hide deadline, as an absolute `SDL_GetTicks` instant** — `0` = expired.
    ///
    /// It was `player::TX.hud_until` and is now this screen's own field (§2.3): the HUD's timer is
    /// a UI decision, made on the main thread, that the draw path also reads — so the owner holds
    /// it and `PlayerScreen::publish` mirrors it into the atomic for that reader. `TX::reset` and
    /// `TX::reset_for_reload` used to clear it from underneath, which is the cross-owner write the
    /// spec's rule exists to remove; a teardown now DELIVERS the reset and the screen answers it.
    pub(crate) until: u32,
    /// UP-from-the-top explicitly dismisses the HUD even while paused; any other player
    /// input clears it. Without this, paused() would force the HUD permanently visible.
    pub(crate) dismissed: bool,
    /// Was the transport ON SCREEN when the key being handled arrived? Sampled by
    /// `begin_fresh_press` at the top of every fresh press, and the ONLY honest answer to that
    /// question by the time an arm runs.
    ///
    /// The arm cannot re-derive it, because the same function clears [`dismissed`] one line later —
    /// and `dismissed` OUTRANKS the timer inside [`hud_visible`]. So a user who hid the transport
    /// by hand (UP from the control row, which deliberately does not extend the timer) and pressed
    /// again inside the remaining linger produced `hud_visible == true` for a HUD that was not on
    /// screen: the press then drove geometry nobody could see — the very thing the two arms below
    /// refuse to do. The pointer path has always sampled BEFORE re-arming for this reason (see the
    /// click arm's `hud_vis`); this is the key path's version of that sample, taken once so the two
    /// arms that need it cannot answer the question differently.
    pub(crate) visible_at_press: bool,
    /// The last SEGMENT the control row offered. Sticky: it is never cleared back to None,
    /// so each segment raises the HUD exactly once per playback however often the row
    /// flickers.
    pub(crate) last_offer: Option<(crate::metadata::MarkerKind, i64)>,
    /// Did a stand-in own the control row last frame? The reset below is the EDGE of a
    /// stand-in vanishing under the focus ring — see `player_hud::standin_left_the_ring`,
    /// which is where that rule is written down and tested.
    pub(crate) was_standin: bool,
    /// Where OSD Focus Restore parked the ring on the last reveal (Play/Pause), `None` when that
    /// reveal left it where the viewer had walked. A ring still standing there is at rest for
    /// [`raise_for_offer`](Self::raise_for_offer): the HUD put it there, not the viewer.
    pub(crate) parked: Option<HudNav>,
}
impl HudState {
    /// Focus at rest, no timer, nothing dismissed, no segment seen yet, discs in the control row.
    pub(crate) const IDLE: HudState = HudState {
        nav: HudNav::HOME,
        until: 0,
        dismissed: false,
        visible_at_press: false,
        last_offer: None,
        was_standin: false,
        parked: None,
    };

    /// Is the transport on screen right now, by this HUD's own state?
    #[inline]
    pub(crate) fn visible(&self, ps: &crate::route::PlaybackSession, now: u32, is_paused: bool) -> bool {
        hud_visible(ps, now, self.until, is_paused, self.dismissed)
    }

    /// Raise the HUD to at least `now + ms`, never PULLING IN a deadline already further out.
    ///
    /// [`until`](Self::until) is an absolute instant, so an unconditional write SHORTENS whatever
    /// was there. The headless capture path pins the HUD for `HUD_HEADLESS_MS` (60 s), and the
    /// marker prompts fire mid-playback — writing unconditionally there cut that pin to the 4.5 s
    /// linger and the transport vanished out from under a live Skip button (seen on device, not in
    /// review). Comparison is plain `>`, matching [`hud_visible`]'s own non-wrapping `now < until`.
    #[inline]
    pub(crate) fn extend(&mut self, now: u32, ms: u32) {
        let want = now.saturating_add(ms).max(1);
        if want > self.until {
            self.until = want;
        }
    }

    /// A fresh key the app BINDS has arrived: record what the transport LOOKED like to the user,
    /// then clear the dismissal it may have been carrying.
    ///
    /// The two are one operation and the ORDER is the whole point — `dismissed` outranks the timer
    /// inside [`hud_visible`], so sampling after the clear reports a hand-hidden transport as being
    /// on screen (see [`visible_at_press`](Self::visible_at_press)). Written down as one function
    /// rather than two lines in its caller so that the order is a thing a test can hold still,
    /// instead of a convention a later edit can quietly transpose.
    ///
    /// That caller is `note_global_press`, NOT `begin_fresh_press` as it once was, and the
    /// difference is the point of the split: an unsupported key never gets here at all.
    pub(crate) fn note_fresh_press(&mut self, ps: &crate::route::PlaybackSession, now: u32, is_paused: bool) {
        self.visible_at_press = self.visible(ps, now, is_paused);
        // Any BOUND fresh key un-dismisses the HUD (UP-hide re-sets it). "Bound" and not "any" is
        // the whole of `note_global_press`, the ONLY caller: an unsupported press never reaches
        // here, so a colour button over a film no longer raises the transport.
        self.dismissed = false;
    }

    /// A FRESH segment offer takes the control row: put the HUD ON SCREEN and, from rest, park the
    /// ring on the row's primary so a bare OK acts on the offer in one press instead of
    /// raise-HUD → navigate → OK.
    ///
    /// **Clearing the dismissal is half of "on screen", and leaving it out was the bug.**
    /// [`extend`](Self::extend) moves only the TIMER, and `dismissed` outranks the timer outright
    /// inside [`hud_visible`] — so a user who UP-hid the transport mid-episode and then touched
    /// nothing carried that dismissal into the credits, and the Up Next tile was offered to a HUD
    /// that `draw_hud` was never called for. Being invisible it then lost its ring to the auto-hide
    /// re-park at the bottom of the same block, which the NEXT frame's steady-state cancel rule
    /// (`crate::appkit::up_next::countdown_may_run`) read as the user walking away — latching the
    /// countdown off for the whole segment. The tile appeared only if the HUD was raised by hand,
    /// with its auto-advance already dead: exactly as reported. A dismissal is a "not now" that any
    /// key the app BINDS clears (an unsupported one clears nothing — `note_global_press`); a
    /// segment beginning is that same kind of event, arriving from the player instead of the
    /// remote, and it must clear it too — which is also what makes an offer behave the same
    /// whether the HUD auto-hid or was hidden on purpose.
    ///
    /// Parking is only ever from REST: a user who walked to the Subtitles button keeps
    /// their spot (and for Up Next thereby declines the countdown — the same one rule, read as a
    /// steady state one block below). `primary` is the occupant's own
    /// ([`crate::appkit::player_hud::ControlSlot::primary_btn`]) — item 0 for a Skip pill, the
    /// RIGHT-hand one for Up Next, where parking on item 0 would disarm the timer on the frame
    /// after it armed. A HIDDEN transport is at rest too: OSD Focus Restore's Remember and Timeout
    /// leave its ring on the row for the next reveal, which is not a choice about this offer. So is
    /// a ring still on the Play/Pause a reveal parked it on ([`parked`](Self::parked)): under the
    /// default Always, every wake press lands there.
    pub(crate) fn raise_for_offer(&mut self, ps: &crate::route::PlaybackSession, now: u32, is_paused: bool, primary: c_int) {
        let at_rest = self.nav.focus == 0 || self.parked == Some(self.nav) || !self.visible(ps, now, is_paused);
        self.extend(now, HUD_LINGER_MS);
        self.dismissed = false;
        if at_rest {
            self.nav.focus = 1;
            self.nav.btn = primary;
        }
    }

    /// Forget [`parked`](Self::parked) once the ring stands anywhere else: a ring the viewer walks
    /// back onto Play/Pause is their choice, not the reveal's.
    pub(crate) fn forget_moved_park(&mut self) {
        if self.parked != Some(self.nav) {
            self.parked = None;
        }
    }
}
// scrub tuning: a press jumps scrub_step_ns(forward) (the Skip forward or back length); holding engages a continuous scrub at
// `player_hud::scrub_speed` (playback-seconds per real-second). Defined in `appkit::player_hud` and
// re-exported here — the trailer transport's own hold-to-scrub (`screens::detail::trailer`) wants
// the identical feel and cannot name this module directly (`ci/check-deps.sh`'s `sibling` gate).
// Long enough that a rapid tap burst coalesces into ONE seek (`TAP_COMMIT_MS`) — each
// separate commit is a full reopen+prime on the engine, and back-to-back in-flight seeks are what
// race the demux (the stale-audio silence incident); short enough that a single tap still feels
// immediate.
pub(crate) use crate::appkit::player_hud::{scrub_step_ns, SCRUB_LOST_MS, TAP_COMMIT_MS};
// HUD auto-hide: how long the HUD lingers after the input that raised it.
pub(crate) const HUD_LINGER_MS: u32 = crate::appkit::player_hud::LINGER_MS; // plain transport/nav input
pub(crate) const HUD_MENU_MS: u32 = 8000; // a modal menu is up (track/chapter nav) — longer read time
pub(crate) const HUD_HEADLESS_MS: u32 = 60_000; // autoplay/headless runs pin the HUD up for capture

/// What a LEFT/RIGHT press on the player route is spent on, given the transport's visibility and
/// where the HUD's ring is parked. Pure, which is what lets a host test grade the one decision
/// the whole LEFT/RIGHT ladder turns on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum ScrubPress {
    /// The transport was not on screen: the press raises it and moves nothing.
    Reveal,
    /// A scrub-seek hop/gesture on the bar.
    Jump,
    /// Walk the control row.
    Row,
    /// On the bar with nothing to seek through.
    Nothing,
}

/// The decision above, written once so the key arm and its test cannot disagree.
pub(crate) fn scrub_press(hud_vis: bool, focus: i32, seekable: bool) -> ScrubPress {
    if !hud_vis {
        return ScrubPress::Reveal;
    }
    match focus {
        1 => ScrubPress::Row,
        // osd-features slice: the header's back arrow has nothing beside it
        crate::appkit::player_hud::FOCUS_BACK => ScrubPress::Nothing,
        _ if seekable => ScrubPress::Jump,
        _ => ScrubPress::Nothing,
    }
}

// ---- osd-features slice
/// Where UP or DOWN takes the HUD's ring. Top to bottom the rows are the header's back arrow (Hide
/// Back Button off), then the controls row over the seek bar, or the seek bar over the controls
/// row under OSD Buttons Location Below (`below`, which the caller leaves off while a Skip or Up
/// Next stand-in holds the row: those are drawn over the seek row either way). `None` is UP past
/// the top, which hides the transport; DOWN past the bottom stays.
pub(crate) fn walk(focus: i32, up: bool, below: bool, back: bool) -> Option<i32> {
    use crate::appkit::player_hud::FOCUS_BACK;
    let rows: &[i32] = match (back, below) {
        (false, false) => &[1, 0],
        (false, true) => &[0, 1],
        (true, false) => &[FOCUS_BACK, 1, 0],
        (true, true) => &[FOCUS_BACK, 0, 1],
    };
    let at = rows.iter().position(|&r| r == focus).unwrap_or(rows.len() - 1);
    if up { at.checked_sub(1).map(|i| rows[i]) } else { Some(rows[(at + 1).min(rows.len() - 1)]) }
}

/// Combine Navigation Buttons (Litefin's `osdCombineSkipButtons`): how long after a press of
/// rewind or forward another one still counts toward it.
pub(crate) const PRESS_WINDOW_MS: u32 = 350;

/// One direction's counted presses: each press restarts the window, and the count is due once the
/// window closes with no further press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PressCount {
    n: u32,
    until: u32,
}
impl PressCount {
    pub(crate) fn press(self, now: u32) -> Self {
        Self { n: self.n + 1, until: now.wrapping_add(PRESS_WINDOW_MS) }
    }
    /// The presses counted, once the window has closed at `now`; `None` while it is open or
    /// nothing was pressed. The comparison wraps like the tap debounce's.
    pub(crate) fn due(self, now: u32) -> Option<u32> {
        (self.n > 0 && now.wrapping_sub(self.until) < 0x8000_0000).then_some(self.n)
    }
}

/// A key, as far as the failure read-out cares.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FailedKey {
    Ok,
    Back,
    Left,
    Right,
    Other,
}

/// What a key does while the player is showing its terminal failure read-out.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FailedKeyAction {
    /// Move the row's focus to this control.
    Focus(usize),
    /// Perform this control of the row (`player::failure_actions` order).
    Activate(usize),
    /// BACK leaves the failed playback (or closes whatever panel is over it).
    Return,
    /// Everything else is swallowed by the read-out.
    Ignore,
}

/// The failure read-out's key policy, pure so it can be graded without a player: LEFT/RIGHT walk
/// the row (no wrap), OK performs the focused control, BACK leaves. `n` is the row's length.
pub(crate) fn failed_key_action(key: FailedKey, sel: usize, n: usize) -> FailedKeyAction {
    let last = n.saturating_sub(1);
    let sel = sel.min(last);
    match key {
        FailedKey::Ok if n > 0 => FailedKeyAction::Activate(sel),
        FailedKey::Back => FailedKeyAction::Return,
        FailedKey::Left if sel > 0 => FailedKeyAction::Focus(sel - 1),
        FailedKey::Right if sel < last => FailedKeyAction::Focus(sel + 1),
        _ => FailedKeyAction::Ignore,
    }
}

#[cfg(test)]
mod failed_player_input_tests {
    use super::{failed_key_action, FailedKey, FailedKeyAction};

    #[test]
    fn a_terminal_failure_walks_its_row_performs_the_focused_control_and_backs_out() {
        assert_eq!(failed_key_action(FailedKey::Ok, 0, 3), FailedKeyAction::Activate(0));
        assert_eq!(failed_key_action(FailedKey::Ok, 2, 3), FailedKeyAction::Activate(2));
        assert_eq!(failed_key_action(FailedKey::Right, 0, 3), FailedKeyAction::Focus(1));
        assert_eq!(failed_key_action(FailedKey::Right, 2, 3), FailedKeyAction::Ignore, "no wrap");
        assert_eq!(failed_key_action(FailedKey::Left, 0, 3), FailedKeyAction::Ignore, "no wrap");
        assert_eq!(failed_key_action(FailedKey::Left, 2, 3), FailedKeyAction::Focus(1));
        // a stale selection past a row that shrank clamps to its last control
        assert_eq!(failed_key_action(FailedKey::Ok, 5, 2), FailedKeyAction::Activate(1));
        assert_eq!(failed_key_action(FailedKey::Back, 1, 3), FailedKeyAction::Return);
        assert_eq!(failed_key_action(FailedKey::Other, 1, 3), FailedKeyAction::Ignore);
    }
}

/// The transport's visibility predicate, and the one state transition that has to OUTRANK it —
/// a fresh control-row offer. Almost nothing else on the player's input path is host-testable — it
/// is the SDL event loop — but these two are, and between them they encode the bugs that cost the
/// diagnostics overlay its whole reason for existing and the Up Next tile its auto-advance.
///
/// Moved here from `app/playback.rs` with its name in phase 9 (§11). Its `with_state` helper still
/// holds `testlock::serial()`: `hud_visible`'s `loading()` term reads the crate-global playback
/// state, which is what these cases drive — the HUD's own timer is a screen field now and needs no
/// lock, but that global has not moved and will not until the `Player` machine lands.
#[cfg(test)]
mod hud_visibility_tests {
    use super::*;
    use crate::player::PlaybackState;

    /// Drive the derived playback state through the field the pump owns. Crate-global, so the whole
    /// body holds `testlock::serial()` — `state()` is read by other modules' tests too.
    fn with_state<T>(s: PlaybackState, f: impl FnOnce() -> T) -> T {
        let _g = nj_base::testlock::serial();
        let prev = crate::player::swap_state_for_test(s);
        let out = f();
        crate::player::restore_state_for_test(prev);
        out
    }

    #[test]
    fn dismissed_seeks_stay_bare_but_rebuffering_keeps_its_readout() {
        use std::sync::atomic::Ordering::Relaxed;
        with_state(PlaybackState::Buffering, || {
            let ps = crate::route::PlaybackSession::IDLE;
            struct Restore(i64, bool);
            impl Drop for Restore { fn drop(&mut self) {
                crate::player::SHARED.seek_display_ns.store(self.0, Relaxed);
                crate::player::SHARED.hls_rebuffering.store(self.1, Relaxed);
            } }
            let _restore = Restore(crate::player::SHARED.seek_display_ns.swap(-1, Relaxed),
                crate::player::SHARED.hls_rebuffering.swap(false, Relaxed));
            assert!(hud_visible(&ps, 10_000, 0, false, true));
            crate::player::SHARED.seek_display_ns.store(10_000_000_000, Relaxed);
            assert!(!hud_visible(&ps, 10_000, 0, true, true));
            crate::player::SHARED.hls_rebuffering.store(true, Relaxed);
            assert!(hud_visible(&ps, 10_000, 0, true, true));
        });
    }

    /// THE regression. Stuck in `Buffering` with the linger long expired and nothing paused, the
    /// timer predicate says hidden while the transport is in fact drawn — so every key site and the
    /// focus parker must use the STATE-aware one, or focus is reset to the scrubber every frame and
    /// the `…` disc cannot be reached in the one state worth reporting.
    #[test]
    fn a_stalled_pipeline_keeps_the_transport_reachable_after_the_linger_expires() {
        let ps = crate::route::PlaybackSession::IDLE;
        with_state(PlaybackState::Buffering, || {
            // the timer alone would say hidden — 9 s past the linger, nothing paused
            let (now, expired) = (10_000u32, 1_000u32);
            assert!(
                hud_visible(&ps, now, expired, false, false),
                "on screen, so keys must reach it"
            );
        });
    }

    /// While playing normally the two agree — an expired linger really does mean hidden, or the HUD
    /// would never auto-hide at all.
    #[test]
    fn a_healthy_playing_pipeline_still_auto_hides() {
        let ps = crate::route::PlaybackSession::IDLE;
        with_state(PlaybackState::Playing, || {
            assert!(!hud_visible(&ps, 10_000, 1_000, false, false));
            assert!(hud_visible(&ps, 500, 1_000, false, false), "inside the linger");
            assert!(hud_visible(&ps, 10_000, 1_000, true, false), "paused pins it up");
        });
    }

    /// **A LEFT/RIGHT press that finds the HUD hidden is spent RAISING it** — the rule the whole
    /// scrub ladder (`PlayerScreen::key_scrub_fresh`) is built around, stated once so the arm and
    /// its test cannot disagree.
    ///
    /// The pairing is the point: whatever the cursor is parked on, an invisible transport takes the
    /// press for itself, and the SAME cursor acts normally the moment the transport is on screen.
    /// Focus survives an auto-hide (`HudNav::HOME` is re-parked one block down in the loop), so
    /// "hidden but focus == 1" is an ordinary state, not a corner.
    #[test]
    fn a_hidden_hud_spends_the_press_on_itself() {
        for focus in [0, 1] {
            for seekable in [false, true] {
                assert_eq!(
                    scrub_press(false, focus, seekable),
                    ScrubPress::Reveal,
                    "hidden HUD, focus {focus}: the press raises it and moves nothing"
                );
            }
        }
        // …and visible, the same cursors act — this is what the reveal DEFERS to, one press later
        assert_eq!(scrub_press(true, 0, true), ScrubPress::Jump);
        assert_eq!(scrub_press(true, 1, true), ScrubPress::Row);
        // Duration belongs only to the seek bar. The row remains live without one.
        assert_eq!(scrub_press(true, 1, false), ScrubPress::Row);
        // the scrubber itself with nothing to move through is still not a Jump
        assert_eq!(scrub_press(true, 0, false), ScrubPress::Nothing);
    }

    /// Sample a hand dismissal before the fresh bound press clears it, or the press would drive
    /// hidden geometry while an otherwise-live linger timer is still counting down.
    #[test]
    fn a_hand_hidden_hud_still_takes_the_press_that_wakes_it() {
        let ps = crate::route::PlaybackSession::IDLE;
        with_state(PlaybackState::Playing, || {
            let mut hud = HudState { until: 20_000, dismissed: true, ..HudState::IDLE };
            hud.note_fresh_press(&ps, 10_000, false);
            assert!(!hud.visible_at_press, "the press found a hand-hidden HUD");
            assert!(!hud.dismissed, "the same bound press wakes it for the next decision");
        });
    }

    /// End every live gesture owner while preserving the independently pending tap debounce.
    #[test]
    fn disengaging_ends_every_part_of_the_gesture() {
        let mut scrub = Scrub { t: 11, dir: 1, hold: true, hold_since: 12, alive: 13,
            commit_at: 14, reveal: true, ns: 15, drag: true, ..Scrub::IDLE };
        scrub.disengage();
        assert_eq!((scrub.dir, scrub.hold, scrub.reveal, scrub.drag), (0, false, false, false));
        assert_eq!(scrub.commit_at, 14, "disengage must preserve the released tap's commit");
    }

    /// Dismissal outranks healthy playback, but never the stalled pipeline read-out.
    #[test]
    fn dismiss_wins_while_healthy_and_loses_while_stalled() {
        let ps = crate::route::PlaybackSession::IDLE;
        with_state(PlaybackState::Playing, || {
            assert!(!hud_visible(&ps, 10_000, 20_000, true, true));
        });
        with_state(PlaybackState::Buffering, || {
            assert!(hud_visible(&ps, 10_000, 1_000, false, true));
        });
    }

    /// The HUD's own deadline arithmetic: `extend` never pulls a longer pin in, which is the rule
    /// the headless 60 s capture pin and the mid-playback marker prompts both depend on.
    #[test]
    fn extending_the_hud_never_shortens_a_longer_pin() {
        let mut hud = HudState::IDLE;
        hud.extend(1_000, HUD_HEADLESS_MS);
        let pinned = hud.until;
        hud.extend(1_000, HUD_LINGER_MS);
        assert_eq!(hud.until, pinned, "the 4.5 s linger must not cut the 60 s pin");
        hud.extend(1_000 + HUD_HEADLESS_MS, HUD_LINGER_MS);
        assert!(hud.until > pinned, "…but a later deadline still extends it");
    }

    /// A fresh offer takes the control row FROM REST — and clearing the dismissal is half of "on
    /// screen", which is the half that was missing.
    #[test]
    fn a_fresh_offer_puts_the_transport_up_and_parks_the_ring_on_the_primary() {
        let ps = crate::route::PlaybackSession::IDLE;
        with_state(PlaybackState::Playing, || {
            let now = 10_000u32;
            let mut hud = HudState::IDLE;
            hud.dismissed = true; // UP-hidden mid-episode, exactly as reported
            hud.raise_for_offer(&ps, now, false, crate::appkit::up_next::PRIMARY_BTN);
            assert!(hud.visible(&ps, now, false), "an offer clears a hand dismissal");
            assert_eq!(
                hud.nav.focus, 1,
                "on the control row, so the auto-hide re-park leaves it"
            );
            assert!(
                crate::appkit::up_next::countdown_may_run(true, hud.nav.focus == 1, hud.nav.btn),
                "…and RESTING on the primary, which is what the next frame's cancel rule asks"
            );
        });
    }

    /// The resting-position clause, the other half of the same call: an offer never takes the ring
    /// off a control the user chose. It still puts the transport on screen — the segment is worth
    /// seeing either way — but for Up Next this is also how being busy elsewhere DECLINES the
    /// countdown, since the cancel rule reads the ring as a steady state rather than as an edge.
    #[test]
    fn an_offer_leaves_a_user_who_walked_off_the_scrubber_where_they_are() {
        let ps = crate::route::PlaybackSession::IDLE;
        with_state(PlaybackState::Playing, || {
            let now = 10_000u32;
            // parked on the Subtitles button, which is only reachable by walking the row
            let mut hud = HudState {
                nav: HudNav {
                    focus: 1,
                    btn: crate::appkit::player_hud::BTN_SUBTITLES,
                },
                until: now + HUD_LINGER_MS, // on screen: they walked there just now
                ..HudState::IDLE
            };
            hud.raise_for_offer(&ps, now, false, crate::appkit::up_next::PRIMARY_BTN);
            assert!(hud.visible(&ps, now, false), "the offer is still shown");
            assert_eq!((hud.nav.focus, hud.nav.btn), (1, crate::appkit::player_hud::BTN_SUBTITLES), "their spot is theirs");
            assert!(
                !crate::appkit::up_next::countdown_may_run(true, hud.nav.focus == 1, hud.nav.btn),
                "engaging the transport is not consent to be pulled into the next episode"
            );
        });
    }

    /// A HIDDEN transport's ring is at rest for an offer, wherever OSD Focus Restore (Remember,
    /// Timeout) left it: a ring left on Subtitles before the auto-hide would otherwise become Up
    /// Next's Watch Credits and cancel the countdown on the next frame.
    #[test]
    fn an_offer_to_a_hidden_transport_parks_a_remembered_ring_on_the_primary() {
        let ps = crate::route::PlaybackSession::IDLE;
        with_state(PlaybackState::Playing, || {
            let now = 10_000u32;
            let mut hud = HudState {
                nav: HudNav { focus: 1, btn: crate::appkit::player_hud::BTN_SUBTITLES },
                ..HudState::IDLE // deadline expired: auto-hidden
            };
            assert!(!hud.visible(&ps, now, false));
            hud.raise_for_offer(&ps, now, false, crate::appkit::up_next::PRIMARY_BTN);
            assert_eq!((hud.nav.focus, hud.nav.btn), (1, crate::appkit::up_next::PRIMARY_BTN));
            assert!(crate::appkit::up_next::countdown_may_run(true, hud.nav.focus == 1, hud.nav.btn));
        });
    }
}

// subtitles-osd slice
#[cfg(test)]
mod focus_restore_tests {
    use super::HudNav;
    use crate::appkit::player_hud::{BTN_PLAY, BTN_SUBTITLES};
    use crate::catalog::session::OsdFocusRestore as M;

    /// OSD Focus Restore: where the ring stands on a transport coming back, for each mode, short
    /// and long hidden, and with a stand-in in the control row.
    #[test]
    fn each_mode_restores_the_ring_where_litefin_does() {
        let left_on = HudNav { focus: 1, btn: BTN_SUBTITLES };
        let play = HudNav { focus: 1, btn: BTN_PLAY };
        let at = |nav: HudNav| (nav.focus, nav.btn);
        assert_eq!(at(left_on.restored(M::Always, true, 0)), at(play));
        assert_eq!(at(left_on.restored(M::Timeout, true, 9_999)), at(left_on), "under 10 s: where it was");
        assert_eq!(at(left_on.restored(M::Timeout, true, 10_000)), at(play));
        assert_eq!(at(left_on.restored(M::Remember, true, 60_000)), at(left_on));
        assert_eq!(left_on.restored(M::Seekbar, true, 0).focus, 0);
        for mode in M::LADDER {
            assert_eq!(left_on.restored(mode, false, 60_000).focus, 0, "{mode:?}: a stand-in keeps the seek bar");
        }
    }
}

// ---- osd-features slice
#[cfg(test)]
mod osd_features_input_tests {
    use super::*;
    use crate::appkit::player_hud::FOCUS_BACK;

    /// UP and DOWN walk the rows top to bottom as OSD Buttons Location and Hide Back Button stack
    /// them; UP past the top hides the transport, DOWN past the bottom stays. With neither
    /// setting it is today's walk: UP from the seek bar to the row, UP from the row hides.
    #[test]
    fn up_and_down_walk_the_rows_in_their_drawn_order() {
        assert_eq!((walk(0, true, false, false), walk(1, true, false, false)), (Some(1), None), "today");
        assert_eq!((walk(1, false, false, false), walk(0, false, false, false)), (Some(0), Some(0)));
        assert_eq!((walk(1, true, false, true), walk(FOCUS_BACK, true, false, true)), (Some(FOCUS_BACK), None), "the arrow over the row");
        assert_eq!(walk(FOCUS_BACK, false, false, true), Some(1));
        assert_eq!((walk(1, true, true, false), walk(0, true, true, false)), (Some(0), None), "below: the bar over the row");
        assert_eq!((walk(0, false, true, false), walk(1, false, true, false)), (Some(1), Some(1)));
        assert_eq!((walk(0, true, true, true), walk(FOCUS_BACK, false, true, true)), (Some(FOCUS_BACK), Some(0)));
        assert_eq!(scrub_press(true, FOCUS_BACK, true), ScrubPress::Nothing, "LEFT/RIGHT on the arrow seek nothing");
    }

    /// One press, two and three each come due once the window closes after the last of them; a
    /// press after a closed window starts a count of its own.
    #[test]
    fn presses_count_until_their_window_closes() {
        let one = PressCount::default().press(1_000);
        assert_eq!((one.due(1_000 + PRESS_WINDOW_MS - 1), one.due(1_000 + PRESS_WINDOW_MS)), (None, Some(1)));
        let three = one.press(1_200).press(1_500);
        assert_eq!((three.due(1_500 + PRESS_WINDOW_MS - 1), three.due(1_500 + PRESS_WINDOW_MS)), (None, Some(3)), "each press reopens it");
        assert_eq!(one.press(1_200).due(1_200 + PRESS_WINDOW_MS), Some(2));
        assert_eq!(PressCount::default().due(9_999), None, "nothing pressed, nothing due");
        let wrapped = PressCount::default().press(u32::MAX - 10);
        assert_eq!((wrapped.due(u32::MAX), wrapped.due(PRESS_WINDOW_MS)), (None, Some(1)), "the clock's wrap");
    }

    /// A reversal later in a session that waits for OK carries the session's ramp unless Reset
    /// seek speed on direction change is on; a hold the same way, and every hold outside such a
    /// session, starts at the base rate (today's).
    #[test]
    fn a_waiting_session_carries_its_ramp_into_a_reversal() {
        let mut s = Scrub::IDLE;
        s.begin(1_000, true);
        s.hold = true;
        s.hold_since = 1_000;
        s.ns = 5_000_000_000;
        s.await_ok(4_000);
        assert!(s.awaiting_ok && s.dir == 0 && !s.hold, "the gesture ended, its preview kept");
        assert_eq!((s.ramp_ms, s.ramp_dir), (3_000, 1));
        assert_eq!(s.carried_ramp_ms(-1, false), 3_000, "Reset seek speed off: the reversal keeps the speed");
        assert_eq!(s.carried_ramp_ms(-1, true), 0, "on: the base rate");
        assert_eq!((s.carried_ramp_ms(1, true), s.carried_ramp_ms(1, false)), (0, 0), "a hold the same way starts at the base rate");
        s.ns = -1;
        assert_eq!(s.carried_ramp_ms(-1, false), 0, "no preview, no session");
        assert_eq!(Scrub::IDLE.carried_ramp_ms(1, false), 0);
    }
}

// ---- player-extras slice: Playback Screen Lock

/// Litefin's unlock gesture (`PlayerPage._handleUnlockPress`): OK pressed five times, taps or one
/// held key's repeats, each within three seconds of the last.
pub(crate) const UNLOCK_PRESSES: u32 = 5;
pub(crate) const UNLOCK_GAP_MS: u32 = 3_000;
/// The lock indicator stays up this long after the lock and after every input it swallows
/// (Litefin's `_showLockIndicator`).
pub(crate) const LOCK_SHOWN_MS: u32 = 3_000;

/// An input, as far as the screen lock cares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LockEvent {
    /// OK went down, a fresh press or a held key's repeat.
    Ok,
    /// Any other key went down.
    Key,
    /// A key or a pointer button came up.
    Release,
    /// A pointer button went down: Litefin counts a press on its overlay as one of the gesture's.
    Click,
    /// The pointer moved, or a wheel turned.
    Move,
}

/// What the screen lock did with an input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LockInput {
    /// Not locked: the input goes on as ever.
    Open,
    /// Taken: nothing else sees it.
    Swallowed,
    /// The gesture is complete: the player is unlocked (this input is taken too).
    Unlocked,
}

/// **Playback Screen Lock's state** (Settings > Player OSD, Litefin's `enableScreenLock`). Locked,
/// every key but EXIT and every pointer event is taken (`app::run`), and only the unlock gesture
/// does anything; the indicator shows on the lock and on every input. The press that completes the
/// gesture is followed by its own repeats and its key-up, which are taken too (the pointer moving
/// meanwhile goes on), so it never reaches the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScreenLock {
    locked: bool,
    presses: u32,
    last_press: u32,
    shown_until: u32,
    releasing: bool,
}

impl ScreenLock {
    pub(crate) fn lock(&mut self, now: u32) {
        *self = Self { locked: true, shown_until: now.wrapping_add(LOCK_SHOWN_MS), ..Self::default() };
    }
    pub(crate) fn locked(self) -> bool {
        self.locked
    }
    /// One input at `now`.
    pub(crate) fn feed(&mut self, ev: LockEvent, now: u32) -> LockInput {
        if !self.locked {
            if !self.releasing {
                return LockInput::Open;
            }
            return match ev {
                LockEvent::Release => {
                    self.releasing = false;
                    LockInput::Swallowed
                }
                LockEvent::Ok | LockEvent::Click => LockInput::Swallowed,
                LockEvent::Key => {
                    self.releasing = false;
                    LockInput::Open
                }
                // the Magic Remote's pointer drifts while OK is held: the press is still down
                LockEvent::Move => LockInput::Open,
            };
        }
        match ev {
            LockEvent::Ok | LockEvent::Click => {
                if self.presses > 0 && now.wrapping_sub(self.last_press) > UNLOCK_GAP_MS {
                    self.presses = 0;
                }
                self.presses += 1;
                self.last_press = now;
                self.shown_until = now.wrapping_add(LOCK_SHOWN_MS);
                if self.presses >= UNLOCK_PRESSES {
                    *self = Self { releasing: true, ..Self::default() };
                    return LockInput::Unlocked;
                }
            }
            LockEvent::Key | LockEvent::Move => self.shown_until = now.wrapping_add(LOCK_SHOWN_MS),
            LockEvent::Release => {}
        }
        LockInput::Swallowed
    }
    /// Is the indicator up at `now`?
    pub(crate) fn shown(self, now: u32) -> bool {
        self.locked && (self.shown_until.wrapping_sub(now) as i32) > 0
    }
    /// How far the unlock gesture has come, 0 to 1 (the indicator's ring): presses whose window
    /// has closed count for nothing.
    pub(crate) fn progress(self, now: u32) -> f32 {
        if !self.locked || self.presses == 0 || now.wrapping_sub(self.last_press) > UNLOCK_GAP_MS {
            return 0.0;
        }
        self.presses as f32 / UNLOCK_PRESSES as f32
    }
}

#[cfg(test)]
mod screen_lock_tests {
    use super::*;

    /// Locked, every key and every pointer event is taken and only five OKs in a row unlock; a gap
    /// longer than three seconds starts the count again, and the unlocking OK's repeats and key-up
    /// are taken too, so the player never sees it.
    #[test]
    fn the_lock_takes_every_input_and_opens_only_to_its_gesture() {
        let mut l = ScreenLock::default();
        assert_eq!(l.feed(LockEvent::Ok, 0), LockInput::Open, "unlocked: everything goes on");
        l.lock(1_000);
        assert!(l.locked() && l.shown(1_000) && l.shown(3_999) && !l.shown(4_000), "the indicator for three seconds");
        for ev in [LockEvent::Key, LockEvent::Release, LockEvent::Move] {
            assert_eq!(l.feed(ev, 2_000), LockInput::Swallowed, "{ev:?}");
        }
        assert!(l.shown(4_999), "a swallowed input brings the indicator back");
        // four OKs, then a pause too long: the count starts again
        for t in [5_000, 5_400, 5_800, 6_200] {
            assert_eq!(l.feed(LockEvent::Ok, t), LockInput::Swallowed);
        }
        assert_eq!(l.progress(6_200), 0.8);
        assert_eq!(l.progress(9_201), 0.0, "the gesture's window closed");
        assert_eq!(l.feed(LockEvent::Ok, 9_201), LockInput::Swallowed);
        assert_eq!(l.progress(9_201), 0.2);
        // other keys in between do not count, and do not break the count
        assert_eq!(l.feed(LockEvent::Key, 9_300), LockInput::Swallowed);
        for t in [9_400, 9_500, 9_600] {
            assert_eq!(l.feed(LockEvent::Ok, t), LockInput::Swallowed);
        }
        assert_eq!(l.feed(LockEvent::Click, 9_700), LockInput::Unlocked, "a pointer press counts as one");
        assert!(!l.locked() && !l.shown(9_700));
        // the unlocking press's own repeats and release are taken, then the remote is the player's
        assert_eq!(l.feed(LockEvent::Ok, 9_750), LockInput::Swallowed);
        assert_eq!(l.feed(LockEvent::Release, 9_800), LockInput::Swallowed);
        assert_eq!(l.feed(LockEvent::Ok, 9_900), LockInput::Open);
        assert_eq!(l.feed(LockEvent::Release, 9_950), LockInput::Open);
    }

    /// Held OK unlocks too (Litefin counts a held key's repeats), and a key other than OK right
    /// after the unlock goes on to the player.
    #[test]
    fn a_held_ok_unlocks_and_the_next_key_is_the_players() {
        let mut l = ScreenLock::default();
        l.lock(0);
        let outcomes: Vec<_> = (0..5).map(|i| l.feed(LockEvent::Ok, 500 + i * 50)).collect();
        assert_eq!(outcomes.last(), Some(&LockInput::Unlocked));
        assert!(outcomes[..4].iter().all(|o| *o == LockInput::Swallowed));
        assert_eq!(l.feed(LockEvent::Key, 1_000), LockInput::Open);
    }

    /// The pointer drifting while the unlocking OK is still held (a Magic Remote's gyro) goes on
    /// to the player, and the held OK's later repeats and its key-up are still the lock's: it never
    /// becomes a fresh press of whatever has the focus.
    #[test]
    fn the_pointer_moving_under_a_held_unlock_leaves_the_press_the_locks() {
        let mut l = ScreenLock::default();
        l.lock(0);
        for i in 0..5 {
            l.feed(LockEvent::Ok, 500 + i * 50);
        }
        assert!(!l.locked());
        assert_eq!(l.feed(LockEvent::Move, 760), LockInput::Open, "the pointer is the player's");
        assert_eq!(l.feed(LockEvent::Ok, 800), LockInput::Swallowed, "the held OK's next repeat");
        assert_eq!(l.feed(LockEvent::Release, 850), LockInput::Swallowed, "its key-up");
        assert_eq!(l.feed(LockEvent::Ok, 900), LockInput::Open, "then a fresh OK is the player's");
    }
}
