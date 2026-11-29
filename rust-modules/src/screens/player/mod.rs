//! **The player as an owned `Screen`** (restructure spec §9, phase 9).
//!
//! `PlayerScreen` is the instance the container mounts for the player route. It owns every piece
//! of state the route used to keep in two places at once — the HUD's timer, cursor and dismissal,
//! the scrub gesture, the held-key timer, the repeat gate, the control row's springs and resume
//! clock, the Up Next countdown and the image-subtitle texture set — and it draws the whole route:
//! subtitles, the transport, the read-out, and (through the page-owned `ModalStack`) its overlays.
//!
//! It answers `RenderStrategy::VideoPlane`, which is what tells the frame that what is behind this
//! page is a hardware plane GL cannot read: no `popover::host` snapshot, no `Glass` source pass, no
//! `RouteGround`, no capture. The CONSEQUENCES of that strategy — the present gate, the opaque
//! region and the capture skip — are the loop's three privileged calls (§3.3 steps 1, 9 and 10) and
//! are not made here.
//!
//! **What is here and what is not.** Phase 9 moves the STATE and the DRAW; the key ladder in
//! `app/run.rs` remains a CALLER of this screen for the bare transport, exactly as `ui::press`'s
//! typed facade left the ladders callers of `App.input.press` in phase 2 (§14, "Press during
//! coexistence"). The overlays are different: they are entries on this page's own
//! `ModalStack` and own their input outright, so their arms left the ladder with them.
//!
//! Two fields are PUBLISHED rather than owned by `player::TX` (§2.3): `hud.until` and `scrub.ns`.
//! [`PlayerScreen::publish`] mirrors both into the atomics the draw path and the engine read, and
//! is the only writer of either.

mod ass_subtitles;
pub(crate) mod input;
mod seek_jump;
pub(crate) mod overlay;
#[cfg(test)]
mod overlay_tests;
// osd-features slice
#[cfg(test)]
mod osd_features_tests;

use std::borrow::Cow;

use crate::screens::registry::{AppFx, AppLike, PlayerLike, PlayerReq};
use crate::ui::consts;
use crate::ui::frame::Budget;
use nj_machine::machine::{
    Canon, Cx, Edge, Effects, EntryId, Fx, FocusKey, GroupId, Handled, InputKind, InstanceId,
    LogicalState, Machine,
};
use crate::appkit::player_hud::{self, ControlSlot, SubtitleBitmaps, TransportRow};
use crate::ui::screen::{
    Activate, At, AxisMask, Dir, DrawFrame, EdgeRule, FocusSource, Focusable, GroupKind, GroupSpec,
    HitSource, Hover, Placed, RenderStrategy, Screen, ScreenEvent, Seat, Step, Stop,
};
use crate::appkit::up_next::Countdown;
use crate::ui::Rect;

use input::{HudState, Scrub};

/// The player's heartbeat word — byte-identical to `app::words::route_word(&AppArg::Player)`, and
/// what `tests/run.py` selects fps samples by (`tests/manifest.json`'s `route` field).
///
/// **This constant IS the heartbeat's `route=` now.** `bridge::frame` used to print
/// `route_word(app.route)` and `debug_assert_eq!` it against the top screen's `Screen::name`; phase
/// 12 (D1) deleted the route mirror, so there is one source and the assert has nothing left to
/// compare. Keeping the two tables equal is `app::words::heartbeat_word_tests`' job, and it derives
/// both rather than transcribing either — a word the app cannot print reads on the television as
/// "0 post-warmup samples", which is indistinguishable from a real regression.
pub(crate) const WORD: &str = "player";

/// The fields [`PlayerScreen::write`] canonicalises, for the recorder's shape pin (§5.4).
pub(crate) const SHAPE: &str =
    "PlayerScreen{hud:{focus:i32,btn:i32,until:u32,dismissed:bool,visible_at_press:bool,\
     offer:Option<(u32,i64)>,was_standin:bool,parked:Option<(i32,i32)>},scrub:{dir:i32,hold:bool,reveal:bool,drag:bool,\
     ns:i64,commit_at:u32},transport_tap:bool,seek_burst:Option<(i64,u32)>,queued_jump:Option<i64>,origin:Option<u32>,repair_alert:{open:bool,confirm:bool,scroll:u32}}";

/// **The page this playback was launched from**, as the container's own identity.
///
/// A pair rather than the `EntryId` alone: an entry can be EVICTED at `CAP` and remounted, so its
/// `InstanceId` is what says "the same body", while the `EntryId` is what survives that eviction
/// and is what a `PopTo` names (§6.1's three tiers). Recorded once at `Mount`, from whatever page
/// was on top when the player was pushed, and never rewritten — an overlay opening on this page's
/// own `ModalStack` changes the input owner and must not be mistaken for a new origin, which is
/// the whole reason this is captured at `Mount` and not read live.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Origin {
    pub(crate) entry: EntryId,
    pub(crate) instance: Option<InstanceId>,
}

/// The route's RENDER resources — recreated freely, never read as logical state (§6.1).
#[derive(Default)]
pub(crate) struct PlayerRender {
    /// The decoded image-subtitle display set and its cache key (`player_hud`'s `SET`/`KEY`/`SEL`).
    pub(crate) subs: SubtitleBitmaps,
    pub(crate) ass: ass_subtitles::AssSubtitles,
    preview: crate::appkit::scrub_preview::ScrubPreview,
    /// subtitle-features slice: the secondary subtitle, drawn beside the subtitle.
    pub(crate) secondary: ass_subtitles::SecondarySubtitles,
    /// subtitle-features slice: where the subtitle was drawn this frame (its libass regions, its
    /// image rects and its notices), which the secondary subtitle keeps clear of.
    avoid: Vec<Rect>,
}

impl PlayerRender {
    /// subtitle-features slice: draw the secondary subtitle clear of everything of the subtitle's
    /// drawn this frame, `notices` (its failure lines) included, and its own notice (`said`: a
    /// failed fetch or a renderer fault) in its own place, clear of the same. Both dodge the
    /// transport as the captions do when it sits in the bottom half (Litefin's hemisphere rule).
    /// Answers the band the notice took.
    fn draw_secondary(&mut self, lift: bool, prefs: &crate::catalog::session::UiPrefs, notices: [Option<Rect>; 2],
        said: Option<&str>) -> Option<Rect> {
        let bottom_half = prefs.secondary_subtitle_position.bottom_half();
        self.avoid.clear();
        self.avoid.extend(self.ass.drawn().iter().chain(self.subs.drawn()).copied().chain(notices.into_iter().flatten()));
        self.secondary.0.draw_clear_of(lift && bottom_half, &self.avoid, bottom_half);
        let avoid = &self.avoid;
        said.and_then(|text| crate::appkit::player_hud::draw_secondary_message(text, prefs, lift && bottom_half,
            |band| ass_subtitles::clear_of(&[band], avoid, bottom_half)))
    }
}

impl Default for SubtitleBitmaps {
    fn default() -> Self {
        Self::new()
    }
}

/// **What the surfaces over the player page do to the transport this frame** — one value
/// rather than overlapping per-frame flags, so an impossible pair (lifted AND hidden) cannot be
/// stated. Resolved by `app::bridge::player_hud_policy` from every surface that is not `Hidden`
/// (a closing panel is still on screen), and pushed once per frame through
/// [`PlayerScreen::set_hud_policy`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HudPolicy {
    /// No surface: the transport follows its own timer and dismissal.
    #[default]
    Normal,
    /// A surface is being read over the page (a player panel, or anything else presented over
    /// it): the transport stays drawn and subtitles lift clear of it, since that is exactly when
    /// the user is reading the bottom of the screen.
    Lifted,
    /// A surface sits where the transport would (the Timing capsule,
    /// `OverlayKind::hud_policy`): the transport, the caption lift and the pointer/D-pad stops
    /// under it are all withheld. Outranks `Lifted` when both kinds of surface are up.
    Hidden,
}

pub(crate) struct PlayerScreen {
    entry: EntryId,
    /// The transport HUD's timer, cursor, dismissal and control-row edges.
    pub(crate) hud: HudState,
    /// The scrub-seek gesture, including its preview position.
    pub(crate) scrub: Scrub,
    transport_tap: bool,
    seek_burst: player_hud::SeekBurst,
    /// Latest immediate jump waiting for the previous seek to finish; never a second demux seek.
    queued_jump: Option<i64>,
    // (`held: HeldKey` stood here — "the client-side hold-repeat for the bare transport's
    // directions". Nothing armed it after phase 9 put the panels' input on the dispatcher, so it
    // wrote two constant zeros into this screen's canonical state; the type is deleted with the
    // loop's timer in phase 10 and this field with it.
    //
    // `repeat: RepeatGate` is NOT here either, and spec §9's target shape lists it: the paced
    // 110 ms admission is the OVERLAY's — `PlayerOverlayScreen` is what has a list to walk under
    // a held key. The bare transport's own directions run the continuous scrub instead, which is
    // a ramp rather than a discrete move and was never gated.)
    /// The control row's focus springs, its label-width memo and the resume clock
    /// (`player_hud`'s `ROW_POP`/`MEMO`/`PLAY_AT`/`PAUSE_SEEN`).
    pub(crate) row: TransportRow,
    /// The Up Next auto-advance countdown (`up_next`'s `DEADLINE`/`CANCELLED`).
    pub(crate) up_next: Countdown,
    /// This frame's control-row occupant, sampled ONCE by the loop and pushed here (`slot()`'s own
    /// doc: `playpos_ns` is written by LG's media thread and `player::pump` runs between the input
    /// handlers and the draw, so re-deriving it per call site let a keypress dispatch to a control
    /// that the same frame then declined to draw).
    pub(crate) slot: ControlSlot,
    /// Who owns the "pipeline is working" signal this frame — resolved once, after `player::pump`,
    /// and handed to both the transport and the read-out so they can never both light.
    pub(crate) busy: crate::appkit::player_hud::Busy,
    /// Is the transport's MIDDLE drawn at all this frame? False while an Info card or Chapters
    /// strip has taken it — which panel is up is the container's answer, so the loop pushes it.
    pub(crate) transport: bool,
    /// What the surfaces over this page do to the transport this frame — see [`HudPolicy`].
    /// Pushed once per frame by `app/run.rs` through [`Self::set_hud_policy`].
    hud_policy: HudPolicy,
    /// Where this playback returns to — see [`Origin`].
    pub(crate) origin: Option<Origin>,
    render: PlayerRender,
    /// The page's one decision card: the sandbox repair's confirmation.
    repair_alert: crate::ui::decision_alert::DecisionAlert,
    repair_scroll: u32,
    /// Which control of the failure read-out's row holds focus — an index into
    /// `player_hud::FailureReadout::actions`, reset to the primary each time a failure takes the
    /// frame. The screen owns it the way `HudNav` owns the transport's highlight.
    failure_sel: usize,
    /// Did a failure own the frame at the last Tick — the edge that resets `failure_sel`.
    failure_up: bool,
    /// The elapsed time's prewarm memo — a render resource, not logical state (`prepare`).
    clock_warm: crate::appkit::player_hud::ClockWarm,
    /// playback-look slice: Confirm before exiting player's question, asked by BACK and STOP.
    /// shortcut: its open/answer state is not in `LogicalState::write` (that needs a `SHAPE` and a
    /// `SCREEN_SHAPES_PIN` bump), so a replay does not grade it; add it with the next bump.
    exit_prompt: crate::ui::decision_prompt::DecisionPrompt,
    // ---- osd-features slice. shortcut: like `exit_prompt`, these are not in `LogicalState::write`
    // (that needs a `SHAPE` and a `SCREEN_SHAPES_PIN` bump), so a replay does not grade them; add
    // them with the next bump.
    /// Hover Trickplay: the timeline position under a pointer resting on the seek bar, which the
    /// seek tooltip shows and nothing seeks to.
    hover_ns: Option<i64>,
    /// Combine Navigation Buttons: rewind's (0) and forward's (1) presses, counted until the window
    /// closes ([`input::PressCount`]).
    presses: [input::PressCount; 2],
    /// Pause playback while scrubbing: this scrub paused the film and owes it its Play.
    scrub_hold: bool,
    /// ...and the viewer pressed play or pause during this scrub, which makes the film's state
    /// theirs until the scrub ends: it is not paused again ([`Self::viewer_transport`]).
    scrub_yield: bool,
    /// player-extras slice: Playback Screen Lock. shortcut: like `exit_prompt`, not in
    /// `LogicalState::write` (that needs a `SHAPE` and a `SCREEN_SHAPES_PIN` bump), so a replay does
    /// not grade it; add it with the next bump.
    pub(crate) lock: input::ScreenLock,
}

impl PlayerScreen {
    /// controls-debug slice: a question is up (the exit question, the sandbox repair), which keeps
    /// every key; a colour button's action waits for it (`app::colour_keys`).
    pub(crate) fn asking(&self) -> bool {
        self.exit_prompt.visible() || self.repair_alert.visible()
    }

    pub(crate) fn new(entry: EntryId) -> Self {
        Self {
            entry,
            hud: HudState::IDLE,
            scrub: Scrub::IDLE,
            transport_tap: false,
            seek_burst: player_hud::SeekBurst::IDLE,
            queued_jump: None,
            row: TransportRow::new(),
            up_next: Countdown::default(),
            slot: ControlSlot::Discs(crate::appkit::player_hud::Controls::NONE),
            busy: crate::appkit::player_hud::Busy::None,
            transport: true,
            hud_policy: HudPolicy::Normal,
            origin: None,
            render: PlayerRender::default(),
            repair_alert: {
                let mut alert = crate::ui::decision_alert::DecisionAlert::new();
                alert.set_tone(crate::ui::decision_alert::Tone::Neutral);
                alert
            },
            repair_scroll: 0,
            failure_sel: 0,
            failure_up: false,
            clock_warm: Default::default(),
            exit_prompt: crate::ui::decision_prompt::DecisionPrompt::new(GROUP_EXIT, EXIT_CANCEL, EXIT_CONFIRM,
                nj_platform::i18n::msg::settings_cancel_c(), nj_platform::i18n::msg::settings_playback_look_exit_action_c()),
            hover_ns: None,
            presses: Default::default(),
            scrub_hold: false,
            scrub_yield: false,
            lock: input::ScreenLock::default(),
        }
    }

    /// player-extras slice: the OSD's lock control, pressed: the transport goes away and the
    /// remote is locked until the unlock gesture (`input::ScreenLock`).
    pub(crate) fn lock_screen(&mut self, now: u32) {
        self.lock.lock(now);
        self.hud.until = 0;
        self.hud.dismissed = true;
        self.publish();
    }

    /// player-extras slice: unlocked: the transport comes up for a moment, as Litefin shows it.
    pub(crate) fn unlocked(&mut self, now: u32) {
        self.hud.dismissed = false;
        self.hud.extend(now, input::HUD_LINGER_MS);
        self.publish();
    }

    /// **Mirror the two published fields into `player::TX`** (§2.3).
    ///
    /// `hud.until` and `scrub.ns` are this screen's decisions; the draw path
    /// (`player_hud::draw_hud` reads `TX.scrub_ns`) and the engine read them, so the owner writes
    /// a snapshot after every step rather than letting either reader reach into the screen. The
    /// loop calls this once per iteration, after the ladders and the dispatcher frame have both
    /// had their turn — one publication per frame, and nothing between them can observe a
    /// half-written pair.
    pub(crate) fn publish(&self) {
        use std::sync::atomic::Ordering::Relaxed;
        crate::player::TX.hud_until.store(self.hud.until, Relaxed);
        crate::player::TX.scrub_ns.store(self.scrub.ns, Relaxed);
    }

    /// **A teardown or an engine reload has retired the transport's mailboxes.**
    ///
    /// `Transport::reset`/`reset_for_reload` used to clear `hud_until`/`scrub_ns` themselves, which
    /// is a write to another owner's state (§2.3). They no longer touch either; `player::teardown`
    /// runs on the main thread and the loop delivers this instead, so the screen clears its own
    /// copy and the next [`publish`](Self::publish) republishes it.
    ///
    /// `for_reload` is the same distinction the transport draws: a reload is the SAME playback at a
    /// new position (a seek, a quality pick, an app-switch resume), so only the in-flight gesture
    /// is retired; a real stop ends the session, so the HUD's timer, its dismissal and the Up Next
    /// countdown go with it.
    pub(crate) fn transport_reset(&mut self, for_reload: bool) {
        self.render.preview.release();
        self.transport_tap = false;
        self.scrub.ns = -1;
        self.scrub.disengage();
        self.scrub.commit_at = 0;
        self.hover_ns = None;
        if !for_reload {
            self.close_exit_prompt();
            // a real stop: the film the scrub paused is gone, so no Play is owed
            self.scrub_hold = false;
            self.scrub_yield = false;
            self.presses = Default::default();
            self.seek_burst.reset();
            self.queued_jump = None;
            self.hud.until = 0;
            self.hud.dismissed = false;
            self.hud.last_offer = None;
            self.up_next.reset();
        }
        self.publish();
    }

    /// A new playback takes this page (the next episode, an intro, the film after its intros), or
    /// this one ended: an exit question asked about the last one is not put to the next.
    pub(crate) fn close_exit_prompt(&mut self) {
        self.exit_prompt.close();
    }

    /// Draw the image-subtitle display set — the render half this screen owns.
    pub(crate) fn draw_subtitle_bitmap(&mut self, hud_up: bool) {
        crate::appkit::player_hud::draw_subtitle_bitmap(&mut self.render.subs, hud_up);
    }

    /// The transport, with this instance's own springs, memo and countdown. Paint only: what a
    /// pointer can hit is registered by [`Self::record_stops`], from this screen's `Focusable`.
    pub(crate) fn draw_hud(
        &mut self,
        ps: &crate::route::PlaybackSession,
        now: u32,
        measure: &dyn nj_machine::machine::Measure,
        meta: crate::metadata::MetadataView<'_>,
    ) {
        crate::appkit::player_hud::draw_hud(
            ps,
            self.row.fade(),
            &self.row,
            &mut self.render.preview,
            &self.up_next,
            self.slot,
            self.busy,
            self.hud.nav.focus,
            self.hud.nav.btn,
            now,
            self.transport,
            self.hover_ns,
            measure,
            meta,
        );
    }

    /// **Every element this screen's `Focusable` declares and the frame DRAWS, registered as a
    /// pointer stop at the rect `place` gives it** — the rect D-pad focus uses, so "reachable by
    /// the D-pad" and "clickable with the pointer" are one statement (issue #162).
    ///
    /// Until #162 the stops were a by-product of painting: `player_hud::draw_hud` pushed each rect
    /// as it drew, in PAINT order, and the hit map resolves the LAST stop under the pointer. The
    /// scrubber's grab band (160 px tall) was pushed after the control row it overlaps, so a click
    /// on the middle of any disc resolved to the scrubber and seeked instead; and a stand-in
    /// (Skip / Up Next) got one floor-width region, so *Watch Credits* had no stop at all and a
    /// click on *Next Episode* activated item 0. Here the ORDER of [`Focusable::groups`] is the
    /// z-order — the scrubber's band first, underneath every control it overlaps — and every item
    /// of every group is registered, so neither can recur without the census test in this module
    /// failing.
    ///
    /// `hud_drawn` is the draw's own gate (the transport or a panel lifting it is on screen); the
    /// per-group half is [`Self::group_drawn`].
    fn record_stops<H: PlayerLike + crate::screens::registry::MetadataLike>(
        &self,
        f: &mut DrawFrame<'_, '_, H>,
        hud_drawn: bool,
    ) {
        if !f.records_stops() { return; }
        let mut groups = Vec::new();
        Focusable::<H>::groups(self, f.cx, &mut groups);
        for g in groups.iter().filter(|g| self.group_drawn(g.id, hud_drawn)) {
            // The repair alert's buttons are ordinary pressable controls (hover parks focus, the
            // press dips and commits on release); the transport's are `Direct` — see `draw`.
            let (hover, activate) = if g.id == GROUP_REPAIR {
                (Hover::Focus, Activate::Press)
            } else {
                (Hover::Ignore, Activate::Direct)
            };
            for i in 0..g.len as u32 {
                let elem = Self::elem_of(g.id, i);
                let Some(p) = Focusable::<H>::place(self, &elem, f.cx, At::Drawn) else { continue };
                f.stop(
                    crate::ui::Painter::root(),
                    Stop {
                        key: FocusKey { entry: self.entry, elem },
                        rect: p.rect,
                        rest_rect: p.rest_rect,
                        clip: p.clip,
                        hover,
                        activate,
                    },
                );
            }
        }
    }

    /// Is group `g` on screen this frame — the same gates `player_hud::draw_hud`/`draw_readout`
    /// paint behind. A failure owns the frame outright; the seek bar and control row are the
    /// transport's MIDDLE, which an open Chapters strip hides.
    fn group_drawn(&self, g: GroupId, hud_drawn: bool) -> bool {
        let failed = player_hud::readout_owns_frame(self.busy);
        match g {
            GROUP_REPAIR => self.repair_alert.is_open() && self.repair_alert.settled(),
            GROUP_FAILURE => !self.repair_alert.visible() && player_hud::failure_row_drawn(self.busy),
            GROUP_SCRUB | GROUP_ROW => hud_drawn && !failed && self.transport,
            // osd-features slice: the header's back arrow is drawn with the header
            GROUP_BACK => hud_drawn && !failed && crate::catalog::session::peek().ui_prefs.osd_show_back,
            _ => false,
        }
    }

    /// Element `i` of group `g` — the inverse of `group_of`.
    fn elem_of(g: GroupId, i: u32) -> u32 {
        match g {
            GROUP_SCRUB => player_hud::ELEM_SCRUB,
            GROUP_BACK => player_hud::ELEM_BACK,
            GROUP_ROW => player_hud::ELEM_ROW_BASE + i,
            GROUP_FAILURE => player_hud::ELEM_FAILURE_BASE + i,
            _ => REPAIR_CANCEL + i,
        }
    }

    /// **Everything this page draws from a CLOCK, folded into ONE value** (spec §8.3, §9).
    ///
    /// The loop compares it with the previous frame's and raises `nj_machine::idle::invalidate()` when it
    /// changes; `Player::note_clock` owns the comparison. This is what replaces the exemption the
    /// player route used to have from the present gate.
    ///
    /// **Why a fingerprint and not an `invalidate` per animator.** `note_spring` sees every spring
    /// in the app for free, because a spring KNOWS whether it is still travelling. None of the
    /// terms below does: each is a value read fresh from a clock (`playpos_ns`, written by LG's
    /// media thread), from a DEADLINE (the HUD's auto-hide, the two-second `Play` mark) or from
    /// pipeline state, and an animator that reported unconditionally from such a read would
    /// present every frame — the gate turned off by another name, which is exactly what the route
    /// exemption was. A frame is owed when the ANSWER CHANGES, and that is one comparison for the
    /// whole page instead of a dozen hand-placed calls with nothing keeping them in step.
    ///
    /// The terms, and the animator class each stands for (the inventory this replaces):
    /// * `playpos_ns` / `seek_display_ns` / `scrub_ns`, WHILE THE TRANSPORT IS UP — the seek bar,
    ///   the thumb, both times and the accelerating hold-to-scrub ramp: the MEDIA CLOCK class; with
    ///   them the wall clock's minute, which turns the OSD clock and "Ends at" over. Conditional because none of it is drawn with the HUD hidden, which is ~99% of a
    ///   playback; reporting it there would present every frame for a picture nobody draws.
    /// * The native subtitle frame serial and `active_bitmap_key` — text and image subtitles, a whole-screen
    ///   content change with no spring behind it, drawn on every frame of the route.
    /// * `hud_up` — the auto-hide DEADLINE. At `now == until` the entire transport disappears.
    /// * `paused` — the play/pause circle's glyph.
    /// * `slot` — the Skip Intro / Skip Credits / Up Next occupant, which changes when the
    ///   playhead crosses a marker boundary. (`up_next`'s countdown reports from its own draw and
    ///   is not repeated here.)
    /// * `busy` — the read-out appearing and vanishing, including the `Playing -> Error` edge with
    ///   the HUD auto-hidden, where nothing else in the frame moves at all.
    pub(crate) fn clock_fingerprint(&self, ps: &crate::route::PlaybackSession, now: u32) -> u64 {
        use std::sync::atomic::Ordering::Relaxed;
        let pos = crate::player::playpos_ns();
        let hud_up = self.hud_up(ps, now);
        let mut h: u64 = 0;
        let mut mix = |v: u64| {
            // FNV-1a's constants, one round per term: this is an equality fingerprint, not a
            // digest, and the cost is paid on every frame of the route.
            h = (h ^ v).wrapping_mul(0x0100_0000_01b3);
        };
        // The playhead's three readings move the SCRUB BAR and the two clocks, which exist only
        // while the transport is up. Folding them in unconditionally would report motion for a
        // picture nobody is drawing — playback spends ~99% of its time with the HUD auto-hidden,
        // where the frame is already 0 draw calls, and a report there is the gate turned off.
        if hud_up {
            mix(pos as u64);
            mix(crate::player::seek_display_ns() as u64);
            mix(crate::player::TX.scrub_ns.load(Relaxed) as u64);
            mix(self.hover_ns.map_or(u64::MAX, |ns| ns as u64)); // osd-features slice: Hover Trickplay
            // the OSD clock and "Ends at" each turn over on their own minute (paused, "Ends at"
            // moves a minute a minute, at its own second)
            let secs = crate::appkit::player_hud::local_seconds();
            mix(u64::from(secs.map_or(u32::MAX, |s| s / 60)));
            mix(u64::from(secs.and_then(|s| crate::appkit::player_hud::ends_at_minutes(s, pos,
                crate::player::duration_ns())).unwrap_or(u32::MAX)));
        }
        mix(u64::from(crate::player::TX.paused.load(Relaxed)));
        // …subtitles are NOT conditional: they are drawn on every frame of the route, HUD or no
        // HUD, which is exactly why a cue appearing had to become a report.
        mix(self.render.ass.fingerprint());
        mix(self.render.secondary.0.fingerprint()); // subtitle-features slice
        mix(crate::player::active_bitmap_key(pos).unwrap_or(0) as u64);
        mix(u64::from(hud_up));
        mix(match self.slot {
            ControlSlot::Discs(c) => 1 | (c.fingerprint() << 8),
            ControlSlot::Skip(_) => 2,
            ControlSlot::UpNext(..) => 3,
        });
        // player-extras slice: the lock indicator's deadline and ring, and the Ghost Mode badge
        mix(u64::from(self.lock.shown(now)) | (self.lock.progress(now) * 5.0) as u64 * 2);
        mix(u64::from(crate::route::is_ghost(ps)));
        mix(match crate::appkit::player_hud::busy(ps) {
            crate::appkit::player_hud::Busy::None => 1,
            crate::appkit::player_hud::Busy::Transport => 2,
            // the caption is a `&'static CStr`: its ADDRESS is a stable identity for the message
            crate::appkit::player_hud::Busy::Readout(k, c) => {
                4 ^ ((k as u64) << 32) ^ (c.as_ptr() as u64)
            }
        });
        h
    }

    /// Is the transport on screen right now? `false` whenever a surface HIDES it
    /// ([`HudPolicy::Hidden`], the Timing capsule) regardless of what the timer/dismissal say —
    /// gated HERE, not just at the draw call site, so [`Self::clock_fingerprint`] (which calls this
    /// too) sees the same answer the frame draws.
    pub(crate) fn hud_up(&self, ps: &crate::route::PlaybackSession, now: u32) -> bool {
        self.hud.visible(ps, now, crate::player::TX.paused.load(std::sync::atomic::Ordering::Relaxed))
            && self.hud_policy != HudPolicy::Hidden
            && !self.lock.locked() // player-extras slice: locked, there is no transport
    }

    /// **Push this frame's [`HudPolicy`]** (`app/run.rs`, from `bridge::player_hud_policy`) — and
    /// the ONE place a HUD-hiding surface's close becomes a dismissed transport. On the falling
    /// edge out of [`HudPolicy::Hidden`] (the capsule's surface has just left, whatever closed it:
    /// OK/BACK, a pointer miss through `OnMiss::Dismiss`, a playback teardown) `hud.dismissed` is
    /// set, so the transport does not reappear over the film just because the capsule stopped
    /// hiding it. It stays down until a bound key raises it, exactly like an UP-hide.
    pub(crate) fn set_hud_policy(&mut self, policy: HudPolicy) {
        if self.hud_policy == HudPolicy::Hidden && policy != HudPolicy::Hidden {
            self.hud.dismissed = true;
        }
        self.hud_policy = policy;
    }

    /// Does the caption block lift clear of the transport this frame? While the transport is up,
    /// or while a panel is being read over it.
    fn subs_lift(&self, ps: &crate::route::PlaybackSession, now: u32) -> bool {
        self.hud_up(ps, now) || self.hud_policy == HudPolicy::Lifted
    }

    /// [`Self::subs_lift`] as the captions take it: Subtitle OSD Dodging, switched off, keeps them
    /// where they are (osd-look slice).
    fn caption_lift(&self, ps: &crate::route::PlaybackSession, now: u32, prefs: &crate::catalog::session::UiPrefs) -> bool {
        self.subs_lift(ps, now) && !prefs.subtitle_osd_dodging_off
    }

    /// Is the transport actually DRAWN this frame? Whenever the captions lift for it, unless the
    /// repair alert has the screen.
    fn hud_drawn(&self, ps: &crate::route::PlaybackSession, now: u32) -> bool {
        self.subs_lift(ps, now) && !self.repair_alert.visible()
    }

    /// Does the seek tooltip still want its trickplay still: a scrub preview, or Hover Trickplay's
    /// pointer time (osd-features slice), on a seek row that is `drawn`. `Tick` releases it
    /// otherwise.
    fn preview_wanted(&self, drawn: bool) -> bool {
        (self.scrub.ns >= 0 || self.hover_ns.is_some()) && self.transport && drawn
    }
}

/// The focus groups [`PlayerScreen`] registers (restructure phase 12, D2): the seek bar, the
/// control row (the OSD buttons, or a Skip/Up Next stand-in's items), and — only while a failure
/// owns the frame — the read-out's row of actions. Element addresses within each are
/// [`player_hud::ELEM_SCRUB`]/[`player_hud::ELEM_ROW_BASE`]/[`player_hud::ELEM_FAILURE_BASE`].
/// (`GroupId(2)` was the bottom tabs row, which Litefin's OSD folds into the controls row.)
const GROUP_SCRUB: GroupId = GroupId(0);
const GROUP_ROW: GroupId = GroupId(1);
const GROUP_FAILURE: GroupId = GroupId(3);
const GROUP_REPAIR: GroupId = GroupId(4);
const REPAIR_CANCEL: u32 = 40_000;
const REPAIR_CONFIRM: u32 = REPAIR_CANCEL + 1;
// playback-look slice: the exit question's answers
const GROUP_EXIT: GroupId = GroupId(5);
const EXIT_CANCEL: u32 = 40_100;
const EXIT_CONFIRM: u32 = EXIT_CANCEL + 1;
// osd-features slice: the header's back arrow (Hide Back Button off)
const GROUP_BACK: GroupId = GroupId(6);


impl<H: PlayerLike + crate::screens::registry::MetadataLike> Machine<H> for PlayerScreen {
    type Ev = ScreenEvent<H>;
    /// **The transport's key/click ladder, as the receiving end of the phase-12 contract freeze.**
    ///
    /// `Tick`/`Unmount` are unchanged from before this phase; `Input` is this package's addition.
    /// An owned key is classified with [`consts::classify_input`] into the full [`consts::Key`] alphabet —
    /// never a type under `crate::app::`, which `ci/check-deps.sh`'s `layer` gate forbids `screens/`
    /// from naming — and dispatched to one of the private `key_*` helpers below, each a direct port
    /// of the `app/run.rs` arm it replaces (`key_ok`/`key_player_updown`/`key_scrub`'s Route::Player
    /// cases). A raw click's `hit` (filled by the dispatcher from this screen's own registered
    /// [`Stop`]s — see [`Screen::draw`]) is resolved the same way `PlayerOverlayScreen::step`
    /// resolves one. Anything privileged (pausing/resuming, seeking, presenting an overlay, leaving
    /// the player) is a `fx.push(Fx::App(AppFx::Player(PlayerReq::…)))` request, exactly as
    /// [`PlayerOverlayScreen::ask`] performs one — `PlayerReq::OpenOverlay`/`ArmControlRow`/`Exit`
    /// are the three variants this package added for it. `Exit`, the remote's own key, is the one
    /// this screen deliberately does NOT try to own (see the doc this replaced); it is not matched
    /// below and falls to `Handled::No`.
    ///
    /// **The scrub gesture has exactly ONE owner, and it is this screen** (restructure phase 12,
    /// PX-PLAYER). Phase 9 left the loop a CO-owner of `PlayerScreen::scrub`: `app/input.rs`'s
    /// `on_key_up`/`on_auto_repeat` wrote it on every key edge, and `app/run.rs` ran the continuous
    /// advance, the `SCRUB_LOST_MS` safety commit and the tap debounce on it once per frame. The
    /// three "documented simplifications" that stood in this doc were consequences of that split
    /// rather than choices, and all three are gone with the arms that forced them:
    /// 1. A plain LEFT/RIGHT hop commits on the `TAP_COMMIT_MS` DEBOUNCE again — armed by the
    ///    release, fired from this screen's own `Tick` — so a rapid burst is ONE seek and not one
    ///    per tap. (Each commit is a full reopen + prime on the engine, and back-to-back in-flight
    ///    seeks are what race the demux.) With the loop also arming that same field, the interim
    ///    behaviour was worse than either: one tap issued TWO seeks.
    /// 2. A committed scrub asks for [`PlayerReq::CommitSeek`], which holds a paused film paused,
    ///    rather than [`PlayerReq::SeekTo`], which resumes it. `App::repause_at` is still the
    ///    loop's — the screen states the INTENT and the loop performs it, which is what a request
    ///    is for.
    ///    (osd-features slice: a playing film the scrub paused itself, under Pause playback while
    ///    scrubbing, commits through `SeekTo` instead, whose resume is the Play the scrub owes.)
    /// 3. The lost-keyup safety commit is reproduced, on the same `Tick` as the ramp it guards.
    ///
    /// The POINTER half is here for the same reason. A click on the scrubber's registered stop
    /// seeds the preview under the pointer, an `InputKind::Drag` carries it (§7.5: a drag drives
    /// its control with no hover and no click), and the button coming up — which reaches a screen
    /// as `Ok`/`Edge::Up`, the only release the dispatcher's `InputKind` has — commits it. Before
    /// this the stop landed on `key_ok`'s final `else` and toggled play/pause, and the drag flag
    /// was a field of the loop's pointer machine whose producer had become unreachable.
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        if let Some(handled) = self.step_exit_prompt(ev, cx, fx) {
            return handled;
        }
        if self.repair_alert.visible() {
            match ev {
                ScreenEvent::FocusMoved { to, .. } => {
                    self.repair_alert.set_choice(if to.elem == REPAIR_CONFIRM { crate::ui::decision_alert::Choice::Destructive } else { crate::ui::decision_alert::Choice::Cancel });
                    return Handled::Yes;
                }
                ScreenEvent::PressCommit(_) => {
                    if let Some(key) = cx.focus.current {
                        if matches!(key.elem, REPAIR_CANCEL | REPAIR_CONFIRM) {
                            self.repair_answer(key.elem == REPAIR_CONFIRM, fx);
                        }
                    }
                    return Handled::Yes;
                }
                ScreenEvent::Activate(_) => return Handled::Yes,
                ScreenEvent::Input(input) => {
                    if !self.repair_alert.is_open() { return Handled::Yes; }
                    return match input.kind {
                        InputKind::Key { key, sym, wcode, edge, .. } => match consts::classify_input(key, sym, wcode) {
                            consts::Key::Back | consts::Key::Stop if edge == Edge::Down => {
                                self.repair_answer(false, fx); Handled::Yes
                            }
                            direction @ (consts::Key::Up | consts::Key::Down) if edge != Edge::Up => {
                                self.repair_scroll = self.repair_alert.scroll_by(cx.measure,
                                    if matches!(direction, consts::Key::Up) { -1 } else { 1 });
                                Handled::Yes
                            }
                            consts::Key::Left { .. } | consts::Key::Right { .. } | consts::Key::Ok | consts::Key::Exit => Handled::No,
                            _ => Handled::Yes,
                        },
                        InputKind::Pointer { .. } | InputKind::Click { .. } => Handled::No,
                        _ => Handled::Yes,
                    };
                }
                _ => {}
            }
        }
        match ev {
            ScreenEvent::Tick(tick) => {
                self.render.ass.update(H::session(cx), tick.ms);
                self.render.secondary.0.update(H::session(cx), tick.ms); // subtitle-features slice
                let failed = player_hud::readout_owns_frame(self.busy);
                if failed && !self.failure_up {
                    self.failure_sel = 0;
                }
                self.failure_up = failed;
                let stale = !H::session(cx).jail_load_blocked;
                if self.repair_alert.visible() && stale { self.repair_alert.close(); }
                self.repair_alert.update(tick.dt());
                self.exit_prompt.update(tick.dt());
                // The control row's springs and the resume clock are stepped once per FRAME and
                // never from `draw_hud` — this row is not drawn on every frame of the route, so a
                // spring advanced in the draw would run at a rate that depended on which overlay
                // was open (`TransportRow::step`'s own doc).
                if !self.slot.enabled(self.hud.nav.btn) { self.hud.nav.btn = self.slot.primary_btn(); }
                self.row
                    .step(self.slot, self.hud.nav.focus, self.hud.nav.btn, tick.dt());
                let shown = self.hud_drawn(H::session(cx), tick.ms);
                self.row.fade_step(shown, tick.dt());
                // …and the Up Next countdown, which arms on APPEARANCE and is dropped with the
                // segment. Stepped for the whole route, not per-overlay: the countdown must keep
                // running whichever panel is up (`up_next::tick`).
                self.up_next.tick(self.slot, tick.ms);
                // The scrub gesture's whole per-frame half — `app/run.rs`'s old
                // per-loop-iteration block, now on this screen's own Tick: the continuous
                // accelerating advance with its lost-keyup safety commit, then the tap debounce.
                // In that order, because the safety commit disengages the gesture and a debounce
                // armed by a real release must not then be answered twice.
                self.step_scrub_hold(tick.ms, fx);
                self.step_tap_commit(tick.ms, fx);
                self.step_queued_jump(H::session(cx), fx);
                self.step_osd_features(H::session(cx), tick.ms, fx);
                if !self.preview_wanted(self.hud_drawn(H::session(cx), tick.ms)) {
                    self.render.preview.release();
                }
                self.publish();
                Handled::Yes
            }
            ScreenEvent::Unmount => {
                // The GL names in the subtitle set are OWNED. A static could never be told that a
                // playback had ended; an instance is told exactly once.
                self.render.subs.release();
                self.render.ass.release();
                self.render.secondary.0.release(); // subtitle-features slice
                self.render.preview.release();
                Handled::Yes
            }
            ScreenEvent::Input(input) => {
                let ps = H::session(cx);
                let handled = match &input.kind {
                    InputKind::Key { key, sym, wcode, edge, .. } => {
                        // osd-features slice: a key means the pointer is not in use, so Hover
                        // Trickplay's tooltip goes with it
                        self.hover_ns = None;
                        self.handle_key(ps, consts::classify_input(*key, *sym, *wcode), *edge, input.at.ms, fx)
                    }
                    InputKind::Click { hit, x, .. } => {
                        self.handle_click(ps, *hit, *x, input.at.ms, fx)
                    }
                    // §7.5: a drag drives its CONTROL. Only the scrubber has one here, and only
                    // once a click has seated the gesture on it — a drag that began anywhere else
                    // must not capture the bar the moment it passes over it.
                    InputKind::Drag { x, .. } => self.handle_drag(*x, input.at.ms),
                    // Pointer MOTION over the bare transport raises it and clears a hand
                    // dismissal, which is how a Magic Remote user finds the HUD over full-screen
                    // video. `app/run.rs`'s own motion arm did this and then RETURNED, so the page
                    // never saw a pointer event at all.
                    // Enable Player Cursor, switched off (Settings > Player OSD): motion raises
                    // nothing; a click still acts.
                    InputKind::Pointer { .. } if crate::catalog::session::peek().ui_prefs.player_cursor_off => Handled::Yes,
                    InputKind::Pointer { x, y, .. } => {
                        self.drop_transport_tap();
                        self.seek_burst.reset();
                        self.hud.dismissed = false;
                        self.hud.extend(input.at.ms, input::HUD_LINGER_MS);
                        self.hover(*x, *y);
                        self.publish();
                        Handled::Yes
                    }
                    _ => Handled::No,
                };
                self.hud.forget_moved_park();
                handled
            }
            _ => Handled::No,
        }
    }
}

impl PlayerScreen {
    fn ask<H: AppLike>(fx: &mut Effects<'_, H>, req: PlayerReq) {
        fx.push(Fx::App(AppFx::Player(req)));
    }

    fn repair_focus<H: AppLike>(fx: &mut Effects<'_, H>, group: GroupId) {
        fx.push(Fx::Deliver(
            fx.from(),
            nj_machine::machine::Delivery::Screen(ScreenEvent::Enter(crate::ui::screen::Enter::Fresh {
                focus: crate::ui::screen::FocusTarget::ContainerGroup(group),
            })),
        ));
    }
    /// Perform control `idx` of the failure read-out's row — the ONE resolution a key and a click
    /// share, through the same table the row was drawn from (`player::failure_actions`), so a
    /// press can only ever do what the focused control says.
    fn failure_activate<H: AppLike>(&mut self, ps: &crate::route::PlaybackSession, idx: usize, fx: &mut Effects<'_, H>) {
        use crate::player::FailureAction as A;
        let readout = player_hud::FailureReadout::now(ps);
        let Some(action) = readout.actions().get(idx).copied() else { return };
        self.failure_sel = idx;
        match action {
            A::PlayAutomatically => Self::ask(fx, PlayerReq::PlayAutomatically),
            A::TryAgain => Self::ask(fx, PlayerReq::RetryPlayback),
            A::ChangeQuality => Self::ask(fx, PlayerReq::OpenOverlay(overlay::OverlayKind::More { quality: true })),
            A::Repair => {
                if ps.repair_status == nj_platform::tv::sandbox::State::Idle && !self.repair_alert.visible() {
                    self.repair_scroll = 0;
                    self.repair_alert.open_with_body(nj_platform::i18n::msg::widgets_repair_question_c(), nj_platform::i18n::msg::widgets_repair_body());
                    Self::repair_focus(fx, GROUP_REPAIR);
                }
            }
            A::Back => Self::ask(fx, PlayerReq::Exit),
        }
    }
    /// The exit question's share of `step`: `Some` while it is up (or answering), `None` to go on.
    /// A pointer is the engine's while it is up, as for the repair alert.
    fn step_exit_prompt<H: PlayerLike>(&mut self, ev: &ScreenEvent<H>, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>)
        -> Option<Handled> {
        if self.exit_prompt.visible()
            && matches!(ev, ScreenEvent::Input(i) if matches!(i.kind, InputKind::Pointer { .. } | InputKind::Click { .. } | InputKind::Drag { .. })) {
            return Some(Handled::No);
        }
        match self.exit_prompt.step(ev, cx) {
            crate::ui::decision_prompt::PromptStep::Pass => None,
            crate::ui::decision_prompt::PromptStep::Done(handled) => Some(handled),
            crate::ui::decision_prompt::PromptStep::Answer(exit) => {
                if exit {
                    Self::ask(fx, PlayerReq::Exit);
                } else {
                    Self::repair_focus(fx, GROUP_SCRUB);
                }
                Some(Handled::Yes)
            }
        }
    }
    fn repair_answer<H: AppLike>(&mut self, confirm: bool, fx: &mut Effects<'_, H>) {
        if !self.repair_alert.is_open() { return; }
        self.repair_alert.dismiss();
        if confirm { Self::ask(fx, PlayerReq::RepairSandbox); }
        Self::repair_focus(fx, GROUP_FAILURE);
    }
    fn repair_rect(&self, confirm: bool, measure: &dyn nj_machine::machine::Measure) -> Rect {
        let (cancel, repair) = self.repair_alert.frames(measure);
        if confirm { repair } else { cancel }
    }

    /// One registered click's element resolves to an action — the pointer twin of `handle_key`'s
    /// `Ok`/`Left`/`Right` arms.
    ///
    /// The scrubber's arm takes the click's own `x`, which is the whole difference from the phase-9
    /// version: a click on the bar is a SEEK TO THE POINTED POSITION and the opening of a possible
    /// drag, not the play/pause toggle it fell through to. Nothing is committed here — the commit
    /// is the button coming up ([`Self::handle_release`]), exactly as it was when `app/run.rs`
    /// owned this: a click with no motion is simply a drag of length zero, so one mechanism serves
    /// both and a click cannot commit a position the user never saw previewed.
    ///
    /// A click can only be resolved to an element the frame REGISTERED, and the transport's stops
    /// are registered only while it is drawn ([`Screen::draw`]) — which is the same protection the
    /// old ladder spelled out by sampling `hud_vis` before re-arming the HUD, after "a click in the
    /// invisible timed-out scrub band committed a blind seek".
    fn handle_click<H: AppLike>(
        &mut self,
        ps: &crate::route::PlaybackSession,
        hit: Option<u32>,
        x: f32,
        now: u32,
        fx: &mut Effects<'_, H>,
    ) -> Handled {
        use player_hud::{ELEM_FAILURE_BASE, ELEM_FAILURE_END, ELEM_ROW_BASE, ELEM_SCRUB};
        self.drop_transport_tap();
        self.seek_burst.reset();
        let failed = crate::appkit::player_hud::transport_hidden(ps);
        let Some(elem) = hit else {
            // **A click that lands on no control at all toggles play/pause** — the `else` arm of
            // the old pointer block, and the reason clicking the PICTURE works: over full-screen
            // video most of the frame is not a control. Not while a failure owns it, where the old
            // block returned before reaching any of this: there is nothing to toggle and the one
            // drawn target is the read-out's own escape above.
            if failed {
                return Handled::Yes;
            }
            self.hud.dismissed = false;
            self.hud.extend(now, input::HUD_LINGER_MS);
            self.publish();
            self.viewer_transport();
            Self::ask(fx, PlayerReq::Transport(None));
            return Handled::Yes;
        };
        // A click on a control is a fresh interaction with the transport, exactly as a key is: it
        // re-arms the linger. Without it a pointer that had rested still for most of the 4.5 s
        // could click a disc whose deferred press (~210 ms) then committed AFTER the auto-hide had
        // reset `hud.nav` to HOME — opening Subtitles for a click on Audio.
        self.hud.extend(now, input::HUD_LINGER_MS);
        self.publish();
        match elem {
            e if (ELEM_FAILURE_BASE..ELEM_FAILURE_END).contains(&e) => {
                // the same gate `group_drawn` registers the row behind: a row that is not drawn
                // is not clickable
                if player_hud::failure_row_drawn(self.busy) {
                    self.failure_activate(ps, (e - ELEM_FAILURE_BASE) as usize, fx);
                }
                Handled::Yes
            }
            // osd-features slice: the header's back arrow leaves as BACK does
            e if e == player_hud::ELEM_BACK => {
                self.leave(fx);
                Handled::Yes
            }
            e if e == ELEM_SCRUB => {
                let dur = crate::player::duration_ns();
                self.hover_ns = None;
                self.scrub.awaiting_ok = false; // a pointer's seek commits on its release
                if dur > 0 {
                    self.queued_jump = None;
                    self.hud.nav.focus = 0;
                    self.scrub.ns = self.pointed_ns(x, dur);
                    self.scrub.drag = true;
                    self.scrub.commit_at = 0; // the release commits; no debounce owns this one
                    self.hud.extend(now, input::HUD_LINGER_MS);
                    self.publish();
                }
                Handled::Yes
            }
            e if (ELEM_ROW_BASE..ELEM_FAILURE_BASE).contains(&e) => {
                // osd-features slice: the ring leaving the bar takes a preview that waits for OK
                // with it, as UP and DOWN onto the row do (`key_updown`)
                if self.scrub.awaiting_ok {
                    self.scrub.ns = -1;
                    self.scrub.awaiting_ok = false;
                }
                self.hud.nav.focus = 1;
                self.hud.nav.btn = (e - ELEM_ROW_BASE) as i32;
                self.row_activate(now, fx);
                Handled::Yes
            }
            _ => Handled::No,
        }
    }

    /// Where on the timeline a pointer at `x` is pointing, bounded by [`Scrub::clamp_target`].
    /// `scrub_frac_x` is x-only on purpose: an engaged drag tracks the pointer even when it
    /// wanders off the band vertically, which is why the drag arm below never re-tests the hit.
    fn pointed_ns(&self, x: f32, duration_ns: i64) -> i64 {
        let frac = player_hud::scrub_frac_x(x) as f64;
        Scrub::clamp_target((frac * duration_ns as f64) as i64, duration_ns)
    }

    /// **A pointer DRAG carries the preview.** Only while a click has seated the gesture on the
    /// bar (`Scrub::drag`): a drag that began on some other control, or on nothing, must not
    /// capture the scrubber the moment it passes over it. Nothing is committed — that is the
    /// release's job.
    fn handle_drag(&mut self, x: f32, now: u32) -> Handled {
        if !self.scrub.drag {
            return Handled::No;
        }
        let dur = crate::player::duration_ns();
        if dur > 0 {
            self.scrub.ns = self.pointed_ns(x, dur);
        }
        self.hud.dismissed = false;
        self.hud.extend(now, input::HUD_LINGER_MS);
        self.publish();
        Handled::Yes
    }

    /// **The pointer button coming up commits the drag it was previewing.**
    ///
    /// It arrives as `Ok`/`Edge::Up` because that is the only release `InputKind` has: the loop
    /// turns a `SDL_MOUSEBUTTONUP` into one (`bridge::release_input`, whose own doc carries the
    /// reasoning) and the dispatcher's press machine reads it the same way. A real OK key-up
    /// reaches here too and is inert, since nothing but a click on the bar ever sets `drag`.
    fn handle_release<H: AppLike>(&mut self, now: u32, fx: &mut Effects<'_, H>) {
        if !self.scrub.drag {
            return;
        }
        self.scrub.drag = false;
        if self.scrub.ns >= 0 {
            nj_base::eventlog::log(&format!("scrub: pointer commit ns={}", self.scrub.ns));
            // osd-features slice: `commit_scrub`, so a drag that paused the film plays it again
            // with its seek
            self.commit_scrub(fx);
        }
        self.scrub.disengage();
        self.hud.extend(now, input::HUD_LINGER_MS);
        self.publish();
    }

    /// Classify → dispatch, the one entry every `Input(Key)` event goes through.
    fn handle_key<H: AppLike>(
        &mut self,
        ps: &crate::route::PlaybackSession,
        key: consts::Key,
        edge: Edge,
        now: u32,
        fx: &mut Effects<'_, H>,
    ) -> Handled {
        use consts::Key;
        // **A terminal failure owns the whole frame, so almost nothing may be driven on it.**
        // `draw_hud` returns before painting anything under a `Failed` read-out, and a control
        // that is not drawn must not be activatable — two blind presses (DOWN, OK) once opened the
        // Info card over a read-out from a tab row nothing had painted. Port of `key_player_failed`,
        // whose loop arm this replaces; the panel-first half of its BACK is the container's now
        // (an open `…` popover is a surface and answers the key before this screen sees it).
        if crate::appkit::player_hud::transport_hidden(ps) && !matches!(key, Key::Exit) {
            // …every key but EXIT, which is the remote's own and ends the PROCESS. It is not a
            // control on this frame, so "nothing that is not drawn may be driven" does not reach
            // it, and swallowing it would make a failed playback the one screen in the app an
            // EXIT press cannot leave (LG checklist item 38). It falls to `Handled::No` below and
            // the loop's own arm takes it, exactly as it does everywhere else.
            if edge == Edge::Down {
                let key = match key {
                    Key::Ok => input::FailedKey::Ok,
                    Key::Back | Key::Stop => input::FailedKey::Back,
                    Key::Left { .. } => input::FailedKey::Left,
                    Key::Right { .. } => input::FailedKey::Right,
                    _ => input::FailedKey::Other,
                };
                let n = player_hud::FailureReadout::now(ps).actions().len();
                match input::failed_key_action(key, self.failure_sel, n) {
                    input::FailedKeyAction::Focus(i) => {
                        self.failure_sel = i;
                        nj_machine::idle::invalidate();
                    }
                    input::FailedKeyAction::Activate(i) => self.failure_activate(ps, i, fx),
                    input::FailedKeyAction::Return => Self::ask(fx, PlayerReq::Exit),
                    input::FailedKeyAction::Ignore => {}
                }
            }
            // Swallowed either way: that is what "the read-out owns the frame" means.
            return Handled::Yes;
        }
        if !matches!(key, Key::Left { .. } | Key::Right { .. }) && edge == Edge::Down {
            self.drop_transport_tap();
            self.seek_burst.reset();
        }
        if self.jump_key(ps, key, edge, now, fx) { return Handled::Yes; }
        match key {
            Key::Play | Key::Pause | Key::PlayPause => {
                if edge == Edge::Down {
                    self.viewer_transport();
                    let play = match key {
                        Key::Play => Some(true),
                        Key::Pause => Some(false),
                        _ => None,
                    };
                    Self::ask(fx, PlayerReq::Transport(play));
                }
                Handled::Yes
            }
            // The STOP key and a plain BACK (nothing else open — an overlay's own BACK is answered
            // by `PlayerOverlayScreen::key` before this screen ever sees the press, since the
            // overlay is a SURFACE and owns input while it is up) both perform the same ritual
            // `key_back`/the Stop arm did.
            // Confirm before exiting player (Settings > Playback) asks first: its own BACK cancels.
            // (a press while the question is still arriving is its own)
            // osd-features slice: BACK first cancels a preview that waits for OK
            Key::Back if edge == Edge::Down && self.scrub.awaiting_ok && self.scrub.ns >= 0 => {
                self.scrub.ns = -1;
                self.scrub.awaiting_ok = false;
                self.hud.extend(now, input::HUD_LINGER_MS);
                self.publish();
                Handled::Yes
            }
            Key::Stop | Key::Back => {
                if edge == Edge::Down {
                    self.leave(fx);
                }
                Handled::Yes
            }
            Key::Up | Key::Down => {
                if edge == Edge::Down {
                    self.key_updown(key, now);
                }
                Handled::Yes
            }
            Key::Left { .. } | Key::Right { .. } => {
                match edge {
                    Edge::Down => self.key_scrub_fresh(ps, key, now),
                    Edge::Repeat => self.key_scrub_repeat(now),
                    Edge::Up => self.key_scrub_release(now, fx),
                }
                Handled::Yes
            }
            Key::Ok => {
                match edge {
                    Edge::Down => self.key_ok(now, fx),
                    // …and the pointer button's own release, which the loop spells as this edge.
                    Edge::Up => self.handle_release(now, fx),
                    Edge::Repeat => {}
                }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }

    /// **OK, off a panel** — the focused control row item ([`Self::row_activate`]), or —
    /// everywhere else, exactly as the old ladder's `else` arm — a plain play/pause toggle. Port of
    /// `key_ok`'s `Route::Player` arm.
    ///
    /// On a hidden transport the ring is first restored (OSD Focus Restore) and the press acts on
    /// what it lands on, as Litefin's wake-up press does: Play/Pause or the seek bar toggle, any
    /// other control is pressed. OK Shows OSD Only spends that press on showing the transport.
    fn key_ok<H: AppLike>(&mut self, now: u32, fx: &mut Effects<'_, H>) {
        let hidden = !self.hud.visible_at_press;
        // osd-features slice: OK commits a preview that waits for it (Confirm seeking with OK)
        if !hidden && self.scrub.awaiting_ok && self.scrub.ns >= 0 && self.hud.nav.focus == 0 {
            nj_base::eventlog::log(&format!("scrub: OK commit {}s", self.scrub.ns / 1_000_000_000));
            self.commit_scrub(fx);
            self.scrub.awaiting_ok = false;
            self.hud.extend(now, input::HUD_LINGER_MS);
            self.publish();
            return;
        }
        if !hidden && self.hud.nav.focus == player_hud::FOCUS_BACK {
            self.leave(fx);
            return;
        }
        if hidden {
            self.restore_focus(now);
        }
        let ok_only = hidden && crate::catalog::session::peek().ui_prefs.ok_shows_osd_only;
        let on_control = self.hud.nav.focus == 1 && !(hidden && self.hud.nav.btn == player_hud::BTN_PLAY);
        match (ok_only, on_control) {
            (true, _) => {}
            (false, true) => self.row_activate(now, fx),
            (false, false) => {
                self.viewer_transport();
                Self::ask(fx, PlayerReq::Transport(None));
            }
        }
        self.hud.extend(now, input::HUD_LINGER_MS);
        self.publish();
    }

    /// The ring of a transport coming back from hidden (OSD Focus Restore). Hidden since its
    /// deadline: shortcut: a hand-hidden (UP) transport counts from its unexpired deadline, so
    /// Timeout waits up to one linger longer there; track the hide instant if that matters.
    fn restore_focus(&mut self, now: u32) {
        let mode = crate::catalog::session::peek().ui_prefs.osd_focus_restore;
        let (discs, hidden_ms) = (self.slot.is_discs(), now.saturating_sub(self.hud.until));
        self.hud.nav = self.hud.nav.restored(mode, discs, hidden_ms);
        self.hud.parked = (discs && mode.lands_on_play(hidden_ms) == Some(true)).then_some(self.hud.nav);
    }

    /// The loop's step on every frame the transport is not on screen: park the ring on the seek
    /// bar so the next reveal is clean, except under the OSD Focus Restore modes that bring it
    /// back where it was ([`Self::restore_focus`] reads the ring this leaves).
    pub(crate) fn park_hidden_ring(&mut self) {
        use crate::catalog::session::OsdFocusRestore;
        let mode = crate::catalog::session::peek().ui_prefs.osd_focus_restore;
        if !matches!(mode, OsdFocusRestore::Remember | OsdFocusRestore::Timeout) {
            self.hud.nav = input::HudNav::HOME;
        }
        self.hud.forget_moved_park();
    }

    /// **The controls row's item `hud.nav.btn`, pressed** — one resolution for OK and a click: the
    /// loop's deferred press (`PlayerReq::ArmControlRow`), so every control dips and springs back
    /// before `app::playback::activate_player_row` performs it. A dimmed control (a chapter button
    /// without chapters) neither dips nor acts.
    fn row_activate<H: AppLike>(&mut self, now: u32, fx: &mut Effects<'_, H>) {
        if self.slot.is_discs() && !self.slot.enabled(self.hud.nav.btn) {
            return;
        }
        // osd-features slice: combined, rewind and forward count their presses; the count is
        // performed once its window closes (`step_osd_features`), the press still dips now
        let btn = self.hud.nav.btn;
        if self.slot.combined() && (btn == player_hud::BTN_REWIND || btn == player_hud::BTN_FORWARD) {
            let d = usize::from(btn == player_hud::BTN_FORWARD);
            self.presses[d] = self.presses[d].press(now);
        }
        if self.slot.is_discs() && btn == player_hud::BTN_PLAY {
            self.viewer_transport(); // its toggle is the viewer's, like the PLAY/PAUSE keys
        }
        Self::ask(fx, PlayerReq::ArmControlRow);
    }

    /// Port of `key_player_updown`: walk the HUD's ring (seek bar ↔ the controls row above it), or
    /// reveal a hidden transport and move nothing. UP from the row hides the OSD; DOWN from the seek
    /// bar has nothing below it.
    fn key_updown(&mut self, key: consts::Key, now: u32) {
        let vis = self.hud.visible_at_press;
        let mut hide = false;
        if !vis {
            self.restore_focus(now);
        } else {
            // osd-features slice: the rows' order follows OSD Buttons Location and Hide Back Button;
            // a Skip or Up Next stand-in is drawn over the seek row under either location
            let prefs = crate::catalog::session::peek();
            let below = self.slot.is_discs()
                && prefs.ui_prefs.osd_buttons_location == crate::catalog::session::OsdButtonsLocation::Below;
            match input::walk(self.hud.nav.focus, matches!(key, consts::Key::Up), below, prefs.ui_prefs.osd_show_back) {
                None => {
                    hide = true;
                    self.hud.nav.focus = 0;
                }
                Some(1) if self.hud.nav.focus != 1 => {
                    self.hud.nav.focus = 1;
                    self.hud.nav.btn = self.slot.primary_btn();
                }
                Some(focus) => self.hud.nav.focus = focus,
            }
        }
        if self.hud.nav.focus != 0 || hide {
            self.scrub.ns = -1;
            self.scrub.disengage();
        }
        if hide {
            self.hud.dismissed = true;
        } else {
            self.hud.extend(now, input::HUD_LINGER_MS);
        }
    }

    /// A FRESH LEFT/RIGHT press: port of `key_scrub`'s `ScrubPress` dispatch. It commits NOTHING —
    /// the release does (`key_scrub_release`), on the debounce for a tap and at once for a hold.
    fn key_scrub_fresh(
        &mut self,
        ps: &crate::route::PlaybackSession,
        key: consts::Key,
        now: u32,
    ) {
        let fwd = matches!(key, consts::Key::Right { .. });
        let dur = crate::player::duration_ns();
        // A key gesture SUPERSEDES a pointer one, and throws its preview away rather than hopping
        // from it — `key_scrub`'s own first act, when the flag was `Pointer::drag`. The pointer's
        // release is never going to arrive as far as this gesture is concerned, so a preview left
        // standing would be committed later by a debounce that knows nothing about it.
        if self.scrub.drag {
            self.scrub.drag = false;
            self.scrub.ns = -1;
        }
        let act = input::scrub_press(self.hud.visible_at_press, self.hud.nav.focus, dur > 0);
        self.hud.extend(now, input::HUD_LINGER_MS);
        match act {
            input::ScrubPress::Reveal => {
                self.hud.nav.focus = 0;
                if dur > 0 {
                    self.scrub.begin(now, fwd);
                    self.scrub.reveal = true;
                    self.scrub.ns = self.jump_position(ps);
                }
            }
            input::ScrubPress::Row => {
                self.hud.nav.btn = self.slot.neighbour(self.hud.nav.btn, fwd);
            }
            input::ScrubPress::Jump => {
                // scrubber focus, FRESH press: the Skip interval hop, and NOTHING committed. A held
                // key's repeats engage the continuous ramp below and the release commits; a tap's
                // release arms the debounce so that a rapid burst coalesces into one seek. The
                // commit belonging to the press was this package's first regression.
                self.scrub.commit_at = 0; // more input → cancel a pending tap commit
                self.scrub.alive = now;
                self.scrub.reveal = false; // a visible press is a real gesture whatever raised the HUD
                if self.scrub.dir == 0 && self.scrub.ns < 0 {
                    self.scrub.ns = self.jump_position(ps);
                }
                self.queued_jump = None;
                if !self.scrub.hold {
                    let step = if fwd { input::scrub_step_ns(true) } else { -input::scrub_step_ns(false) };
                    self.scrub.ns = Scrub::clamp_target(self.scrub.ns.max(0) + step, dur);
                }
                self.scrub.dir = if fwd { 1 } else { -1 };
            }
            input::ScrubPress::Nothing => {}
        }
    }

    /// A hardware auto-repeat while the scrubber holds a direction: port of `on_auto_repeat`'s
    /// engage-only half — the continuous ramp's per-frame advance is `step_scrub_hold`, driven by
    /// `Tick` rather than by the repeat event itself (a held key's repeats and the frame rate are
    /// two different clocks).
    fn key_scrub_repeat(&mut self, now: u32) {
        if self.hud.nav.focus == 0 && self.scrub.dir != 0 {
            self.queued_jump = None;
            self.scrub.alive = now;
            self.scrub.commit_at = 0;
            if !self.scrub.hold {
                self.scrub.hold = true;
                // osd-features slice: a reversal inside a session that waits for OK may carry its ramp
                let reset = crate::catalog::session::peek().ui_prefs.reset_seek_speed;
                self.scrub.hold_since = now.wrapping_sub(self.scrub.carried_ramp_ms(self.scrub.dir, reset));
                self.scrub.t = now;
                // `reveal` is deliberately NOT cleared here. Engaging the hold is not the same
                // event as the preview MOVING: `t` is stamped now, so the advance's first pass
                // computes `sdt ≈ 0` and travels nothing, and at ~10 s/s it takes ~100 ms before
                // the preview has moved even a second. A firm tap that trips one hardware repeat
                // and releases inside that window would otherwise commit a seek to the spot
                // playback is already sitting on — a full reopen + prime and a visible stall, out
                // of a press the reveal rule promises moves nothing. `step_scrub_hold` clears it
                // once there is real travel.
                nj_base::eventlog::log("scrub: hold engaged (0x101 repeat)");
            }
        }
    }

    /// **The release**, port of `on_key_up`'s scrub half — the arm `app/input.rs` kept running on
    /// this very field after phase 9 had given the gesture to this screen.
    ///
    /// Three outcomes, and the ORDER of the first two is load-bearing. A reveal-only gesture
    /// throws the preview away: the press was spent raising the transport and the preview sits on
    /// the seed, so committing it is a full reopen + prime to the spot playback is already on.
    /// Tested BEFORE `hold`, because a hold that engaged but has not TRAVELLED yet is still that
    /// case — the ramp is what retires `reveal`, on real travel. A travelled hold commits now. A
    /// plain tap arms the debounce instead, so that a rapid burst of hops becomes one seek.
    fn key_scrub_release<H: AppLike>(&mut self, now: u32, fx: &mut Effects<'_, H>) {
        if self.scrub.dir == 0 {
            return;
        }
        if self.scrub.reveal {
            self.scrub.ns = -1;
            self.scrub.disengage();
        } else if crate::catalog::session::peek().ui_prefs.confirm_seek_ok {
            // osd-features slice: Confirm seeking with OK keeps the preview until OK
            self.scrub.await_ok(now);
        } else if self.scrub.hold {
            nj_base::eventlog::log(&format!(
                "scrub: keyup commit (held) {}s",
                self.scrub.ns / 1_000_000_000
            ));
            self.commit_scrub(fx);
            self.scrub.disengage();
        } else {
            // a tap → commit on a short debounce so quick taps accumulate first
            self.scrub.commit_at = now.wrapping_add(input::TAP_COMMIT_MS).max(1);
        }
    }

    /// Ask the loop to perform the scrub, and retire the preview that asked for it.
    ///
    /// [`PlayerReq::CommitSeek`] and not [`PlayerReq::SeekTo`]: the scrub bar is how a PAUSED film
    /// is moved, and the loop's arm for it holds that pause across the seek. Clearing `ns` here
    /// rather than in the loop is the §2.3 half of the same change — `app::playback::commit_seek`
    /// used to reach into this gesture and blank it, which is a write to another owner's state.
    ///
    /// osd-features slice: the one exception is a playing film this scrub paused itself (Pause
    /// playback while scrubbing), whose commit is [`PlayerReq::SeekTo`]: its resume is the Play
    /// the scrub owes the film.
    fn commit_scrub<H: AppLike>(&mut self, fx: &mut Effects<'_, H>) {
        if self.scrub.ns < 0 {
            return;
        }
        // osd-features slice: a film the scrub paused seeks and plays again once the seek lands
        // (`SeekTo`'s resume rides the seek), which is the Play the scrub owed it
        if std::mem::take(&mut self.scrub_hold) {
            Self::ask(fx, PlayerReq::SeekTo(self.scrub.ns));
        } else {
            Self::ask(fx, PlayerReq::CommitSeek(self.scrub.ns));
        }
        self.scrub.ns = -1;
    }

    /// **The tap DEBOUNCE**, fired from `Tick` — port of `app/run.rs`'s per-frame block.
    ///
    /// `commit_at` is an absolute instant and `0` means none; the wrapping comparison is the
    /// loop's own, so a `SDL_GetTicks` wrap cannot fire every frame for 24 days. A pending commit
    /// whose preview was thrown away in the meantime simply retires.
    fn step_tap_commit<H: AppLike>(&mut self, now: u32, fx: &mut Effects<'_, H>) {
        if self.scrub.commit_at == 0
            || now.wrapping_sub(self.scrub.commit_at) >= 0x8000_0000
        {
            return;
        }
        if self.scrub.ns >= 0 {
            nj_base::eventlog::log(&format!(
                "scrub: tap commit {}s",
                self.scrub.ns / 1_000_000_000
            ));
            self.commit_scrub(fx);
        }
        self.scrub.ns = -1;
        self.scrub.disengage();
        self.scrub.commit_at = 0;
    }

    /// The continuous accelerating scrub's per-frame advance while a KEY is held, and the
    /// lost-keyup safety commit that bounds it — port of `app/run.rs`'s per-loop-iteration block,
    /// formula for formula.
    ///
    /// Skipped while a pointer drag owns the preview: the hand says where it is, and an advance
    /// underneath it would fight the pointer. That `!dragging` term was the loop's too, read off
    /// `app::input::Pointer::drag`; the flag moved onto the gesture with the gesture.
    ///
    /// **The safety commit is not optional.** This remote emits a held key as auto-repeat keydowns
    /// followed by ONE keyup, and a dropped keyup leaves `hold` armed with the preview slewing at
    /// up to `SCRUB_MAX` for as long as the page is up. `alive` is stamped by every repeat, so
    /// `SCRUB_LOST_MS` without one is the release that never arrived.
    fn step_scrub_hold<H: AppLike>(&mut self, now: u32, fx: &mut Effects<'_, H>) {
        if self.scrub.dir == 0 || !self.scrub.hold || self.scrub.ns < 0 || self.scrub.drag {
            return;
        }
        let held = now.wrapping_sub(self.scrub.hold_since) as f32 / 1000.0;
        let accelerate = !crate::catalog::session::peek().ui_prefs.seek_acceleration_off;
        let speed = crate::appkit::player_hud::scrub_speed(held, accelerate);
        let mut sdt = now.wrapping_sub(self.scrub.t) as f32 / 1000.0;
        if sdt > 0.1 {
            sdt = 0.1;
        }
        let was = self.scrub.ns;
        let dur = crate::player::duration_ns();
        let s = Scrub::clamp_target(
            was + (self.scrub.dir as f64 * speed as f64 * sdt as f64 * 1e9) as i64,
            dur,
        );
        self.scrub.ns = s;
        // Real travel is what turns a reveal into a scrub — not the hold edge, which fires a beat
        // earlier with nothing moved yet. Once the preview has left the seed the release commits
        // like any other held gesture.
        if s != was {
            self.scrub.reveal = false;
        }
        self.hud.extend(now, input::HUD_LINGER_MS);
        self.scrub.t = now;
        if now.wrapping_sub(self.scrub.alive) > input::SCRUB_LOST_MS {
            if crate::catalog::session::peek().ui_prefs.confirm_seek_ok {
                // osd-features slice: the lost release ends the hold; the preview still waits for OK
                self.scrub.await_ok(now);
                return;
            }
            nj_base::eventlog::log(&format!("scrub: lost keyup commit {}s", s / 1_000_000_000));
            self.commit_scrub(fx);
            self.scrub.disengage();
        }
    }

    /// BACK, the STOP key and the header's back arrow: Confirm before exiting player (Settings >
    /// Playback) asks first, and its own BACK cancels. A press while the question is still
    /// arriving is its own.
    fn leave<H: AppLike>(&mut self, fx: &mut Effects<'_, H>) {
        if self.exit_prompt.is_open() {
            return;
        }
        if crate::catalog::session::peek().ui_prefs.confirm_exit_player {
            self.exit_prompt.open(nj_platform::i18n::msg::settings_playback_look_exit_question_c(),
                nj_platform::i18n::msg::settings_playback_look_exit_question_body());
            Self::repair_focus(fx, GROUP_EXIT);
        } else {
            Self::ask(fx, PlayerReq::Exit);
        }
    }

    /// osd-features slice: a play or pause the viewer asks for (the PLAY / PAUSE keys, OK's toggle,
    /// a click on the picture, the row's Play/Pause) outranks Pause playback while scrubbing: the
    /// scrub no longer owes the film its Play, and a scrub in hand does not pause it again.
    fn viewer_transport(&mut self) {
        self.scrub_hold = false;
        self.scrub_yield = self.scrub.ns >= 0;
    }

    /// osd-features slice: Hover Trickplay. A pointer resting on the seek bar's band, with no scrub
    /// in hand, shows the tooltip at the time under it; anywhere else it shows nothing.
    fn hover(&mut self, x: f32, y: f32) {
        let dur = crate::player::duration_ns();
        let on = crate::catalog::session::peek().ui_prefs.hover_trickplay && dur > 0 && self.scrub.ns < 0
            && player_hud::scrub_hit_rect().contains(x, y);
        self.hover_ns = on.then(|| self.pointed_ns(x, dur));
    }

    /// osd-features slice, once per frame: the header's ring when its arrow is gone, Combine
    /// Navigation Buttons' closed windows, the preview that waits for OK, Pause playback while
    /// scrubbing, and the hover tooltip.
    fn step_osd_features<H: AppLike>(&mut self, ps: &crate::route::PlaybackSession, now: u32, fx: &mut Effects<'_, H>) {
        let session = crate::catalog::session::peek();
        let prefs = &session.ui_prefs;
        if self.hud.nav.focus == player_hud::FOCUS_BACK && !prefs.osd_show_back {
            self.hud.nav.focus = 0;
        }
        for (d, forward) in [(0, false), (1, true)] {
            if let Some(n) = self.presses[d].due(now) {
                self.presses[d] = Default::default();
                Self::ask(fx, PlayerReq::RowAction(player_hud::combined_target(forward, n)));
            }
        }
        let drawn = self.hud_drawn(ps, now);
        // the preview waits for OK only while the transport shows it: the HUD hiding cancels it
        if self.scrub.awaiting_ok && (!drawn || self.scrub.ns < 0) {
            self.scrub.ns = -1;
            self.scrub.awaiting_ok = false;
        }
        if self.scrub.ns < 0 {
            self.scrub.ramp_ms = 0;
            self.scrub.ramp_dir = 0;
            self.scrub_yield = false;
        }
        // a scrub preview the viewer is moving pauses the film (never a reveal that moved nothing,
        // never a pause the viewer or a track change's claim hold already holds, and never again
        // once the viewer pressed play or pause during it)
        let live = self.scrub.ns >= 0 && !self.scrub.reveal && !self.transport_tap
            && (self.scrub.dir != 0 || self.scrub.drag || self.scrub.awaiting_ok || self.scrub.commit_at != 0);
        if live && !self.scrub_hold && !self.scrub_yield && !prefs.scrub_pause_off
            && !crate::player::TX.paused.load(std::sync::atomic::Ordering::Relaxed) && !crate::player::claim_hold::active() {
            self.scrub_hold = true;
            Self::ask(fx, PlayerReq::Transport(Some(false)));
        }
        // a scrub that ended without a seek (cancelled, or nothing to seek) gives its Play back
        if self.scrub_hold && self.scrub.ns < 0 {
            self.scrub_hold = false;
            Self::ask(fx, PlayerReq::Transport(Some(true)));
        }
        if !drawn || self.scrub.ns >= 0 {
            self.hover_ns = None;
        }
    }
}

/// **The registered regions, as real `Focusable` groups** (restructure phase 12, D2): the seek
/// bar, the control row and — only while it is drawn — the failure read-out's own escape. `neighbour` still declines the engine's own geometric stepping (`Step::Edge`
/// unconditionally): every direction this screen cares about is intercepted first by its own
/// `Machine::step` (`ui/dispatch.rs`'s `handled == Handled::No && engine` guard never sees one this
/// screen answers `Handled::Yes` for), so `HudNav` stays the single source of truth for WHICH of
/// these is highlighted — these groups exist so the engine's hit map and stop bookkeeping have real
/// geometry to test a click or a simulator mouse against, not so the engine drives the ring itself.
///
/// **The order `groups` pushes in is the pointer's z-order**, lowest first: `record_stops`
/// registers in it, and the hit map resolves the last stop under the pointer. The scrubber's tall
/// grab band therefore comes FIRST, under anything it overlaps (issue #162).
impl<H: PlayerLike + crate::screens::registry::MetadataLike> Focusable<H> for PlayerScreen {
    fn groups(&self, cx: &Cx<'_, H>, out: &mut Vec<GroupSpec>) {
        if self.exit_prompt.groups(out, cx.measure) {
            return;
        }
        if self.repair_alert.visible() {
            let len = match self.repair_alert.answers() { crate::ui::decision_alert::Answers::One => 1, _ => 2 };
            out.push(GroupSpec { id: GROUP_REPAIR, kind: GroupKind::Row { wrap: false }, seat: Seat::First,
                reachable: AxisMask::BOTH, edge: [EdgeRule::Stop; 4], extent: self.repair_rect(false, cx.measure).union(self.repair_rect(true, cx.measure)), len, elem: crate::ui::screen::ElemKind::Control });
            return;
        }
        // osd-features slice: the header's back arrow, under the scrubber's band in z-order
        if crate::catalog::session::peek().ui_prefs.osd_show_back {
            out.push(GroupSpec {
                id: GROUP_BACK,
                kind: GroupKind::Free,
                seat: Seat::First,
                reachable: AxisMask::BOTH,
                edge: [EdgeRule::Screen; 4],
                extent: player_hud::back_rect(),
                len: 1,
                elem: crate::ui::screen::ElemKind::Control,
            });
        }
        out.push(GroupSpec {
            id: GROUP_SCRUB,
            kind: GroupKind::Free,
            seat: Seat::First,
            reachable: AxisMask::BOTH,
            edge: [EdgeRule::Screen; 4],
            extent: player_hud::scrub_hit_rect(),
            len: 1,
            elem: crate::ui::screen::ElemKind::Control,
        });
        // Every item of whatever occupies the row — the Up Next PAIR included, which is two
        // controls the D-pad walks and so two stops (`ControlSlot::item_rect`).
        let row_len = self.slot.items().max(1) as usize;
        out.push(GroupSpec {
            id: GROUP_ROW,
            kind: GroupKind::Row { wrap: false },
            seat: Seat::First,
            reachable: AxisMask::BOTH,
            edge: [EdgeRule::Screen; 4],
            extent: self.slot.extent(cx.measure),
            len: row_len,
            elem: crate::ui::screen::ElemKind::Control,
        });
        if matches!(
            self.busy,
            crate::appkit::player_hud::Busy::Readout(crate::ui::widgets::StatusKind::Failed, _)
        ) {
            let frames = player_hud::FailureReadout::now(H::session(cx)).frames(cx.measure);
            let extent = frames.iter().flatten().copied().reduce(|a, b| a.union(b)).unwrap_or(Rect::FULL);
            out.push(GroupSpec {
                id: GROUP_FAILURE,
                kind: GroupKind::Row { wrap: false },
                seat: Seat::First,
                reachable: AxisMask::BOTH,
                edge: [EdgeRule::Screen; 4],
                extent,
                len: frames.iter().flatten().count(),
                elem: crate::ui::screen::ElemKind::Control,
            });
        }
    }
    fn group_of(&self, key: &u32, _cx: &Cx<'_, H>) -> Option<GroupId> {
        use player_hud::{ELEM_FAILURE_BASE, ELEM_FAILURE_END, ELEM_ROW_BASE, ELEM_SCRUB};
        if let Some(answer) = self.exit_prompt.group_of(*key) {
            return answer;
        }
        if self.repair_alert.visible() {
            return matches!(*key, REPAIR_CANCEL | REPAIR_CONFIRM).then_some(GROUP_REPAIR);
        }
        match *key {
            e if e == ELEM_SCRUB => Some(GROUP_SCRUB),
            e if e == player_hud::ELEM_BACK => Some(GROUP_BACK),
            e if (ELEM_ROW_BASE..ELEM_FAILURE_BASE).contains(&e) => Some(GROUP_ROW),
            e if (ELEM_FAILURE_BASE..ELEM_FAILURE_END).contains(&e) => Some(GROUP_FAILURE),
            _ => None,
        }
    }
    fn neighbour(&self, key: FocusKey<u32>, dir: Dir, _cx: &Cx<'_, H>) -> Step<u32> {
        if let Some(step) = self.exit_prompt.neighbour(key, dir) {
            return step;
        }
        if self.repair_alert.is_open() {
            let two = self.repair_alert.answers() == crate::ui::decision_alert::Answers::Two;
            let elem = match (key.elem, dir) {
                (REPAIR_CANCEL, Dir::Right) if two => REPAIR_CONFIRM,
                (REPAIR_CONFIRM, Dir::Left) => REPAIR_CANCEL,
                _ => return Step::Edge,
            };
            return Step::Move(FocusKey { entry: self.entry, elem });
        }
        Step::Edge
    }
    fn place(&self, key: &u32, cx: &Cx<'_, H>, _at: At) -> Option<Placed> {
        use player_hud::{ELEM_FAILURE_BASE, ELEM_FAILURE_END, ELEM_ROW_BASE, ELEM_SCRUB};
        if let Some(placed) = self.exit_prompt.place(*key, cx.measure) {
            return placed;
        }
        if self.repair_alert.visible() {
            if !matches!(*key, REPAIR_CANCEL | REPAIR_CONFIRM) { return None; }
            let rect = self.repair_rect(*key == REPAIR_CONFIRM, cx.measure);
            return Some(Placed { rect, rest_rect: rect, clip: Rect::FULL, index: None });
        }
        let rect = match *key {
            e if e == ELEM_SCRUB => player_hud::scrub_hit_rect(),
            e if e == player_hud::ELEM_BACK => player_hud::back_rect(),
            e if (ELEM_ROW_BASE..ELEM_FAILURE_BASE).contains(&e) => {
                if !self.slot.enabled((e - ELEM_ROW_BASE) as i32) { return None; }
                self.slot.item_rect((e - ELEM_ROW_BASE) as i32, cx.measure)?
            }
            e if (ELEM_FAILURE_BASE..ELEM_FAILURE_END).contains(&e) => {
                player_hud::FailureReadout::now(H::session(cx)).frames(cx.measure)[(e - ELEM_FAILURE_BASE) as usize]?
            }
            _ => return None,
        };
        Some(Placed { rect, rest_rect: rect, clip: Rect::FULL, index: None })
    }
    fn reconcile(&self, want: FocusKey<u32>, _cx: &Cx<'_, H>) -> FocusKey<u32> {
        if let Some(key) = self.exit_prompt.reconcile(want) {
            return key;
        }
        let base = player_hud::ELEM_ROW_BASE;
        if (base..player_hud::ELEM_FAILURE_BASE).contains(&want.elem) && !self.slot.enabled((want.elem - base) as i32) {
            FocusKey { entry: self.entry, elem: base + self.slot.primary_btn() as u32 }
        } else { want }
    }
    fn seat(&self, g: GroupId, _from: Placed, _cx: &Cx<'_, H>) -> FocusKey<u32> {
        if let Some(key) = self.exit_prompt.seat(g, self.entry) {
            return key;
        }
        let elem = match g {
            GROUP_SCRUB => player_hud::ELEM_SCRUB,
            GROUP_BACK => player_hud::ELEM_BACK,
            GROUP_ROW => player_hud::ELEM_ROW_BASE + self.slot.primary_btn() as u32,
            GROUP_FAILURE => player_hud::ELEM_FAILURE_BASE,
            GROUP_REPAIR => REPAIR_CANCEL,
            _ => player_hud::ELEM_SCRUB,
        };
        FocusKey { entry: self.entry, elem }
    }
}

impl LogicalState for PlayerScreen {
    fn write(&self, c: &mut Canon) {
        c.u32(self.hud.nav.focus as u32)
            .u32(self.hud.nav.btn as u32)
            .u32(self.hud.until)
            .bool(self.hud.dismissed)
            .bool(self.hud.visible_at_press)
            .bool(self.hud.was_standin);
        c.option(self.hud.last_offer.as_ref(), |c, (kind, at)| {
            c.u32(*kind as u32).u64(*at as u64);
        });
        c.option(self.hud.parked.as_ref(), |c, nav| {
            c.u32(nav.focus as u32).u32(nav.btn as u32);
        });
        c.u32(self.scrub.dir as u32)
            .bool(self.scrub.hold)
            .bool(self.scrub.reveal)
            .bool(self.scrub.drag)
            .u64(self.scrub.ns as u64)
            .u32(self.scrub.commit_at);
        c.bool(self.transport_tap);
        c.option(self.seek_burst.snapshot().as_ref(), |c, (target, at)| {
            c.u64(*target as u64).u32(*at);
        });
        c.option(self.queued_jump.as_ref(), |c, target| { c.u64(*target as u64); });
        c.option(self.origin.as_ref(), |c, o| {
            c.u32(o.entry.0);
        });
        c.bool(self.repair_alert.is_open()).bool(self.repair_alert.choice() == crate::ui::decision_alert::Choice::Destructive).u32(self.repair_scroll);
    }
    fn probe(&self, out: &mut String) {
        out.push_str(WORD);
    }
}

impl<H: PlayerLike + crate::screens::registry::MetadataLike> Screen<H> for PlayerScreen {
    fn name(&self) -> &'static str {
        WORD
    }
    fn state(&self) -> &dyn LogicalState {
        self
    }
    fn crumb(&self, _cx: &Cx<'_, H>) -> Option<Cow<'_, str>> {
        None
    }
    /// The seek row's elapsed time, queued for the presenting side to rasterise before the draw's
    /// back-buffer wait (`player_hud::ClockWarm`). Only while the seek row is drawn: the gate is
    /// `draw`'s own (the HUD up or fading out, and the transport's middle).
    fn prepare(&mut self, _b: &mut Budget, cx: &Cx<'_, H>) {
        let ps = H::session(cx);
        if self.transport && (self.hud_drawn(ps, cx.tick.ms) || self.row.fade() > 0.0) {
            self.clock_warm.queue_live(ps);
        }
    }
    /// The playing item's UltraBlur envelope: what every panel over this page dims through.
    fn underlay_corners(&self, cx: &Cx<'_, H>) -> Option<[[f32; 3]; 4]> {
        H::metadata(cx).playing().and_then(|p| p.blur)
    }
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        // The frame's publication of the playback session (spec §2.3) — see `AppViews::session`.
        let ps = H::session(f.cx);
        let now = f.cx.tick.ms;
        // Both subtitle paths lift clear of the transport for the same reason and by the same
        // test — an open track menu counts, since that is exactly when the user is reading the
        // bottom of the screen. `transport` is false while the Info card or Chapters strip owns
        // the middle, and the lift follows the panel rather than the transport there. The Timing
        // capsule is the exception: it HIDES the transport rather than sharing its read time, so
        // captions stay at their normal `SUB_BASE_Y` even while it is up (`Self::subs_lift`).
        let prefs = &crate::catalog::session::peek().ui_prefs;
        let subs_lift = self.caption_lift(ps, now, prefs);
        self.render.ass.draw(subs_lift);
        let fault = self.render.ass.error().and_then(|message| crate::appkit::player_hud::draw_subtitle_message(message, subs_lift));
        self.draw_subtitle_bitmap(subs_lift); // PGS/VobSub image subs
        let notice = crate::appkit::player_hud::draw_subtitles(subs_lift, !crate::route::client_renders_subtitle(ps));
        // subtitle-features slice: last, clear of all of the subtitle's, its own notice with it
        let said = crate::player::sidecar::secondary_failure().or_else(|| self.render.secondary.0.error().map(String::from));
        self.render.draw_secondary(subs_lift, prefs, [fault, notice], said.as_deref());
        // What a pointer can hit is registered AFTER the paint, by `record_stops`, from this
        // screen's own `Focusable` — the rects D-pad focus uses, in the z-order `groups` states.
        // `Hover::Ignore` on the transport's stops: the old pointer path never followed the mouse
        // into a HOVER-driven focus change on this route, and a DRAG is `§7.5`'s own case (no
        // hover, no click) which the hit map answers whatever this says.
        //
        // `Activate::Direct` on them, and it is not the same statement `ElemKind` makes
        // elsewhere: the transport's control row DOES dip, but its press is the LOOP's
        // (`PlayerReq::ArmControlRow` → `press.begin_ctl` → `activate_player_row` on the
        // spring-back), so letting the dispatcher's own press machine arm it instead would leave
        // that commit-frame dispatch with nothing to fire. Direct delivery, and the screen decides
        // what the element means — including the scrubber, whose meaning needs the click's `x`
        // and so cannot be carried by a bare `ScreenEvent::Activate` at all.
        // Drawn while it is up and through its fade-out (Litefin's 300 ms); only a HUD that is up
        // registers stops, so a fading one is never pressed.
        let hud_drawn = self.hud_drawn(ps, now);
        if hud_drawn || self.row.fade() > 0.0 {
            self.draw_hud(ps, now, f.measure, H::metadata(f.cx));
        }
        // The read-out is NOT transport chrome — it is drawn whether or not the HUD is up, so a
        // terminal `Error` (which is not `is_busy()`, so it does not pin the HUD) keeps its message
        // instead of vanishing with the 4.5 s linger. AFTER the transport, so it is never dimmed by
        // the scrim; BEFORE the overlay panels, which the container draws above this page.
        crate::appkit::player_hud::draw_readout(ps, self.busy, now, self.failure_sel, f.measure);
        // player-extras slice: the Ghost Mode badge for as long as such a playback lasts, and the
        // lock indicator while it is up, both over the video and above the transport
        if crate::route::is_ghost(ps) {
            crate::appkit::player_hud::draw_ghost_badge(crate::ui::Painter::root(), f.measure);
        }
        if self.lock.shown(now) {
            crate::appkit::player_hud::draw_lock_badge(crate::ui::Painter::root(), self.lock.progress(now), f.measure);
        }
        if self.repair_alert.visible() {
            self.repair_alert.draw_scrim();
            self.repair_alert.draw(nj_platform::i18n::msg::settings_cancel_c(), nj_platform::i18n::msg::widgets_repair_action_c(), f.measure);
        }
        // it registers its own answers' stops; `record_stops` skips its group
        self.exit_prompt.draw(f, self.entry);
        self.record_stops(f, hud_drawn);
    }
    fn render(&self) -> RenderStrategy {
        RenderStrategy::VideoPlane
    }
    /// The PGS/VobSub display set is the only render this screen owns (§8.3 rule (c)): the picture
    /// is the hardware video plane, the HUD is drawn immediate-mode, and its glyphs and icons come
    /// from the shared caches. `SubtitleBitmaps` uploads one texture per rect of the active cue and
    /// deletes them itself, so it is the one thing on this screen whose bytes belong to this
    /// instance rather than to a pool.
    fn render_report(&self) -> crate::ui::frame::RenderReport {
        let bitmap = self.render.subs.render_report();
        let ass = self.render.ass.render_report();
        let secondary = self.render.secondary.0.render_report(); // subtitle-features slice
        crate::ui::frame::RenderReport { textures: bitmap.textures + ass.textures + secondary.textures,
            bytes: bitmap.bytes + ass.bytes + secondary.bytes }
    }
    fn focus_source(&self) -> FocusSource {
        FocusSource::Engine
    }
    fn hit_source(&self) -> HitSource {
        HitSource::Engine
    }
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

/// **The player page's clock-driven animators, one test per CLASS** (spec §8.3, §9, phase 9).
///
/// Until phase 9 the loop's gate read `idle::should_present(now) || fr.player`, so nothing drawn
/// on this route ever had to report motion: the ROUTE presented unconditionally. The gate is keyed
/// on the video plane being BOUND now, which leaves two windows where the player page is on screen
/// and the plane is not under it — the pre-bind spinner and everything after an unbind — and in
/// those windows an unreported animator is a FROZEN one. `Xfade::tick` and `Spinner::draw` each
/// shipped exactly that way before they were taught to report.
///
/// Each test below drives ONE class through the whole path the loop uses — the fingerprint, the
/// machine's comparison, the live gate — with the plane UNBOUND, and asserts the frame presents.
///
/// **Observed RED, simulated in every case** (the fix changes the signatures the old code called,
/// so these cannot be compiled against 88841d3e): deleting that class's `mix(...)` term from
/// `PlayerScreen::clock_fingerprint` — which is precisely "this animator does not report" — makes
/// the fingerprint identical across the change and the assertion fails at "…must present".
#[cfg(test)]
mod clock_animator_tests {
    use super::*;
    use crate::player::machine::Player;
    use crate::route::PlaybackSession;

    /// One iteration of the loop's motion report, with the plane UNBOUND — the fingerprint and
    /// the machine's comparison, exactly as `app::run`'s prepare phase runs them. `true` = THIS
    /// path raised damage, i.e. this frame is owed a present.
    ///
    /// Graded on `idle::take_local_damage`, which counts what this THREAD reported, rather than on
    /// `should_present`, which reads the process-wide `DIRTY`/`DAMAGE_GEN` that every unlocked
    /// test repainting anything also moves — the flake `nj_machine::idle`'s own `LOCAL_DAMAGE` doc
    /// describes, and which cost this test two red runs in six before it was written this way.
    /// The gate's own half is asserted once, below, where it cannot be made false by another
    /// thread: a spurious `invalidate` elsewhere can only make `should_present` MORE true.
    fn reported(pl: &mut Player, screen: &PlayerScreen, ps: &PlaybackSession, now: u32) -> bool {
        let _ = nj_machine::idle::take_local_damage();
        if pl.note_clock(screen.clock_fingerprint(ps, now)) {
            nj_machine::idle::invalidate();
        }
        nj_machine::idle::take_local_damage() > 0
    }

    /// Run the page to a standstill, so that a report below can only be this test's own doing.
    fn settled(pl: &mut Player, screen: &PlayerScreen, ps: &PlaybackSession, now: u32) {
        nj_machine::idle::set_enabled(true);
        nj_machine::idle::frame_begin(1.0 / 60.0);
        for t in 0..4 {
            reported(pl, screen, ps, now + t);
        }
        assert!(
            !reported(pl, screen, ps, now + 4),
            "the fixture must start from a page that reports nothing, or what follows proves \
             nothing",
        );
    }

    /// The other half, asserted once per test: a report really does open the gate.
    fn presents(now: u32) -> bool {
        nj_machine::idle::should_present(now)
    }

    /// **The MEDIA CLOCK class** — the scrub bar, the playhead, both clocks, the hold-to-scrub
    /// ramp. Everything derived from `playpos_ns`, which LG's media thread writes and no spring
    /// can see.
    ///
    /// With the transport UP, which is the only state in which any of it is drawn: the fingerprint
    /// deliberately drops the playhead's readings while the HUD is hidden, since a report for a
    /// picture nobody draws is the gate turned off.
    #[test]
    fn a_moving_playhead_presents_a_frame_while_the_plane_is_unbound() {
        let _g = nj_base::testlock::serial();
        let ps = PlaybackSession::IDLE;
        let mut pl = Player::new();
        let mut screen = PlayerScreen::new(nj_machine::machine::EntryId(1));
        screen.hud.extend(1_000, 60_000);
        assert!(screen.hud_up(&ps, 1_005), "the fixture: the scrub bar is on screen");
        assert!(!pl.video_plane_bound, "the window this test is about");

        crate::player::SHARED.playpos_ns.store(0, std::sync::atomic::Ordering::Relaxed);
        settled(&mut pl, &screen, &ps, 1_000);
        crate::player::SHARED
            .playpos_ns
            .store(500_000_000, std::sync::atomic::Ordering::Relaxed);
        assert!(
            reported(&mut pl, &screen, &ps, 1_005),
            "the playhead moved half a second: the scrub bar and both clocks must report",
        );
        assert!(presents(1_005), "…and a report is a frame");
        crate::player::SHARED.playpos_ns.store(0, std::sync::atomic::Ordering::Relaxed);
    }

    /// **The DEADLINE class** — the HUD's auto-hide. At `now == until` the whole transport leaves
    /// the screen, from a countdown, with nothing else in the frame moving at all.
    #[test]
    fn the_huds_auto_hide_deadline_presents_the_frame_it_expires_on() {
        let _g = nj_base::testlock::serial();
        let ps = PlaybackSession::IDLE;
        let mut pl = Player::new();
        let mut screen = PlayerScreen::new(nj_machine::machine::EntryId(1));
        screen.hud.extend(2_000, 500); // on screen until 2_500

        assert!(screen.hud_up(&ps, 2_400), "the fixture: still up before the deadline");
        settled(&mut pl, &screen, &ps, 2_100);
        assert!(!screen.hud_up(&ps, 2_600), "…and gone after it");
        assert!(
            reported(&mut pl, &screen, &ps, 2_600),
            "the transport disappeared on this frame: it must report",
        );
        assert!(presents(2_600), "…and a report is a frame");
    }

    /// player-extras slice: **the lock indicator's DEADLINE and its ring.** Locked, the transport
    /// is away whatever its timer says; the indicator leaves the screen three seconds after the
    /// last input, and an unlock press moves its ring, each on the frame it happens; unlocking
    /// brings the transport back.
    #[test]
    fn the_lock_indicators_deadline_and_ring_present_their_frames() {
        use input::{LockEvent, LOCK_SHOWN_MS};
        let _g = nj_base::testlock::serial();
        let ps = PlaybackSession::IDLE;
        let mut pl = Player::new();
        let mut screen = PlayerScreen::new(nj_machine::machine::EntryId(1));
        screen.hud.extend(1_000, 60_000);
        screen.lock_screen(1_000);
        assert!(!screen.hud_up(&ps, 1_100), "locked: no transport");
        screen.hud.extend(1_100, 60_000);
        assert!(!screen.hud_up(&ps, 1_200), "... whatever raises it");
        settled(&mut pl, &screen, &ps, 1_200);
        assert!(screen.lock.shown(1_000 + LOCK_SHOWN_MS - 1) && !screen.lock.shown(1_000 + LOCK_SHOWN_MS));
        assert!(reported(&mut pl, &screen, &ps, 1_000 + LOCK_SHOWN_MS), "the indicator left on this frame: it must report");
        assert!(presents(1_000 + LOCK_SHOWN_MS), "... and a report is a frame");
        settled(&mut pl, &screen, &ps, 5_000);
        screen.lock.feed(LockEvent::Ok, 5_010);
        assert!(reported(&mut pl, &screen, &ps, 5_010), "an unlock press brings the indicator and moves its ring");
        for t in [5_020, 5_030, 5_040] {
            assert_eq!(screen.lock.feed(LockEvent::Ok, t), input::LockInput::Swallowed);
        }
        assert_eq!(screen.lock.feed(LockEvent::Ok, 5_050), input::LockInput::Unlocked, "the fifth OK");
        screen.unlocked(5_050);
        assert!(screen.hud_up(&ps, 5_060), "unlocked, the transport comes up for a moment");
    }

    /// **The READ-OUT class** — `busy`, i.e. the centred status surface appearing and vanishing.
    /// The `Playing -> Error` edge with the HUD auto-hidden is the one that matters: nothing else
    /// in that frame moves, and what the viewer would otherwise keep looking at is a black screen.
    #[test]
    fn a_read_out_appearing_presents_a_frame_while_the_plane_is_unbound() {
        let _g = nj_base::testlock::serial();
        let ps = PlaybackSession::IDLE;
        let mut pl = Player::new();
        let mut screen = PlayerScreen::new(nj_machine::machine::EntryId(1));
        screen.busy = crate::appkit::player_hud::Busy::None;

        settled(&mut pl, &screen, &ps, 9_000);
        // The fingerprint reads `player_hud::busy(ps)` for itself rather than this field, so the
        // state has to move where the read-out reads it — the pipeline state the pump publishes.
        crate::player::SHARED.pb_state.store(
            crate::player::PlaybackState::Error as u8,
            std::sync::atomic::Ordering::Relaxed,
        );
        assert!(
            reported(&mut pl, &screen, &ps, 9_005),
            "the failure read-out took the screen on this frame: it must report",
        );
        assert!(presents(9_005), "…and a report is a frame");
        crate::player::SHARED.pb_state.store(
            crate::player::PlaybackState::Idle as u8,
            std::sync::atomic::Ordering::Relaxed,
        );
    }
}

#[cfg(test)]
mod render_residency_tests {
    use super::*;
    use crate::ui::frame::RenderReport;
    use crate::appkit::player_hud::SubtitleBitmaps;

    /// **The player's own render is its image-subtitle display set, and only that** (§8.3 rule
    /// (c)). The picture is the hardware video plane, which is not ours at all; the HUD is drawn
    /// immediate-mode from the shared glyph and icon caches. A screen that owns a texture has to
    /// SAY so, or the frame's byte term is a sum over an empty inventory — which is what
    /// `Screen::render_bytes`'s single `{ 0 }` default and zero overrides made it until phase 11.
    #[test]
    fn the_player_reports_its_image_subtitle_set_and_nothing_else() {
        let mut s = PlayerScreen::new(EntryId(1));
        assert_eq!(
            Screen::<crate::screens::player::overlay_tests::TestHost>::render_report(&s),
            RenderReport::NONE,
            "no image cue up: this screen holds no render of its own",
        );
        s.render.subs = SubtitleBitmaps::stub(&[(720, 120)]);
        assert_eq!(
            Screen::<crate::screens::player::overlay_tests::TestHost>::render_report(&s),
            RenderReport::one(720, 120),
            "the cue on screen is one texture and its pixels",
        );
    }

    /// subtitle-features slice: the secondary subtitle keeps clear of an image subtitle's rects and
    /// of the subtitle's notices as well as of its libass regions; nothing drawn, nothing to clear.
    #[test]
    fn the_secondary_keeps_clear_of_image_subtitles_and_notices() {
        let low = low_secondary();
        let pgs = Rect::new(560.0, 900.0, 800.0, 90.0);
        let notice = Rect::new(0.0, 700.0, consts::SCR_W, 60.0);
        let mut render = PlayerRender { subs: SubtitleBitmaps::stub_drawn(&[pgs]), ..PlayerRender::default() };
        render.draw_secondary(false, &low, [Some(notice), None], None);
        assert_eq!(render.avoid, [pgs, notice]);
        let mut render = PlayerRender::default();
        render.draw_secondary(false, &low, [None, None], None);
        assert!(render.avoid.is_empty());
    }

    /// A secondary subtitle at the bottom (Secondary Subtitle Position 0).
    fn low_secondary() -> crate::catalog::session::UiPrefs {
        crate::catalog::session::UiPrefs {
            secondary_subtitle_position: crate::catalog::session::ui_prefs::SecondarySubtitlePosition(0),
            ..crate::catalog::session::UiPrefs::default()
        }
    }

    /// subtitle-features slice: the secondary subtitle's own notice (a failed fetch, a renderer
    /// fault) is said in its place, never over the subtitle: at the bottom it moves above the
    /// subtitle's image rects and notice, as its cues do, and above the transport while that is up;
    /// at Litefin's 80 it sits up top, clear of a subtitle at the bottom without moving.
    #[test]
    fn the_secondary_notice_never_overprints_the_subtitle() {
        let _g = nj_base::testlock::serial();
        let said = Some("Subtitle could not be loaded");
        let overlaps = |a: Rect, b: Rect| a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
        let pgs = Rect::new(560.0, 960.0, 800.0, 90.0);
        let notice = crate::appkit::player_hud::draw_subtitle_message("Subtitle could not be loaded", false).unwrap();
        let mut render = PlayerRender { subs: SubtitleBitmaps::stub_drawn(&[pgs]), ..PlayerRender::default() };
        let band = render.draw_secondary(false, &low_secondary(), [Some(notice), None], said).expect("said");
        assert!(!overlaps(band, pgs) && !overlaps(band, notice), "{band:?} clear of {pgs:?} and {notice:?}");
        assert!(band.y + band.h <= pgs.y.min(notice.y), "above the subtitle in the bottom half: {band:?}");
        let up = render.draw_secondary(true, &low_secondary(), [None, None], said).expect("said");
        assert!(up.y + up.h <= crate::appkit::player_hud::sub_ceil_y() + 4.0, "above the transport: {up:?}");
        let top = render.draw_secondary(false, &crate::catalog::session::UiPrefs::default(), [Some(notice), None], said)
            .expect("said");
        assert!(top.y + top.h <= consts::SCR_H * 0.2 + 4.0 && !overlaps(top, notice), "its own place up top: {top:?}");
        assert_eq!(render.draw_secondary(false, &low_secondary(), [None, None], None), None, "nothing to say");
    }
}

/// **The transport ladder, ported onto `PlayerScreen::step`** (restructure phase 12, D2 Part C).
///
/// Each case here was watched RED first against `88841d3e` (the contract-freeze commit, whose
/// `Input` arm was a stub returning `Handled::No` unconditionally) before this package's `step`
/// body was written — the same shape `overlay_tests.rs`'s own suite already uses for this screen's
/// sibling, and the reason both suites share `overlay_tests::TestHost`/`cx` rather than each
/// inventing a fixture.
///
/// **Every case holds `testlock::serial()` since phase 12 (PX-PLAYER), and none did before.**
/// `handle_key`'s first test is now `player_hud::transport_hidden`, which reads the crate-global
/// playback state — so a case in another module driving that state to `Error` turns every key
/// here into the failure read-out's policy. It was not hypothetical: the failure-escape case in
/// `scrub_ownership_tests` below does exactly that, and two cases here failed on the first run
/// after it was written, in the shape `docs/agent-reference.md` describes — plausible wrong data
/// rather than a clean failure (`ok_elsewhere_toggles_play_pause` asked for the quality ladder).
/// A screen that reads a crate global from its input path owes the lock to every test that drives
/// that path.
#[cfg(test)]
mod step_ladder_tests {
    use super::*;
    use crate::screens::player::overlay_tests::TestHost;
    use crate::screens::registry::AppFx;
    use crate::ui::consts::{
        SDLK_DOWN, SDLK_RETURN, SDLK_UP, WCODE_BACK, WCODE_PAUSE, WCODE_PLAY, WCODE_PLAYPAUSE,
        WCODE_STOP,
    };
    use crate::ui::fixture::FixtureMeasure;
    use nj_machine::machine::{
        Cx, Edge, Effects, EntryId, Fx, Handled, InputEvent, InputKind, InputOwner, MachineId,
        Source, Tick,
    };

    const ENTRY: EntryId = EntryId(9);
    const INST: InstanceId = InstanceId(3);

    fn cx() -> Cx<'static, TestHost> {
        Cx {
            views: (),
            tick: Tick::default(),
            measure: &FixtureMeasure,
            focus: Default::default(),
            press: Default::default(),
            owner: InputOwner::Entry(ENTRY),
        }
    }

    /// One key press through `PlayerScreen::step`, returning `(handled, the PlayerReqs it asked
    /// for)` — the same shape `overlay_tests.rs::press` returns for the sibling surface.
    fn press(page: &mut PlayerScreen, sym: u32, wcode: u32, edge: Edge) -> (Handled, Vec<PlayerReq>) {
        let mut out = Vec::new();
        let mut present = nj_machine::present::Present::new();
        let ev = ScreenEvent::<TestHost>::Input(InputEvent {
            kind: InputKind::Key {
                key: nj_machine::machine::Key::Other,
                sym,
                wcode,
                edge,
                at_edge: false,
            },
            at: Tick { ms: 1_000, dt_us: 0 },
            source: Source::Sdl,
        });
        let handled = page.step(
            &ev,
            &cx(),
            &mut Effects::new(&mut out, MachineId::Instance(INST), &mut present),
        );
        let reqs = out
            .into_iter()
            .filter_map(|e| match e.fx {
                Fx::App(AppFx::Player(req)) => Some(req),
                _ => None,
            })
            .collect();
        (handled, reqs)
    }

    fn click(page: &mut PlayerScreen, elem: u32) -> (Handled, Vec<PlayerReq>) {
        let mut out = Vec::new();
        let mut present = nj_machine::present::Present::new();
        let ev = ScreenEvent::<TestHost>::Input(InputEvent {
            kind: InputKind::Click { x: 0.0, y: 0.0, hit: Some(elem) },
            at: Tick { ms: 1_000, dt_us: 0 },
            source: Source::Sdl,
        });
        let handled = page.step(
            &ev,
            &cx(),
            &mut Effects::new(&mut out, MachineId::Instance(INST), &mut present),
        );
        let reqs = out
            .into_iter()
            .filter_map(|e| match e.fx {
                Fx::App(AppFx::Player(req)) => Some(req),
                _ => None,
            })
            .collect();
        (handled, reqs)
    }

    fn fresh(page: &mut PlayerScreen) {
        page.hud.visible_at_press = true;
    }

    /// The census's other half: a control the frame does NOT draw registers no stop, so a click
    /// there reaches the picture (play/pause) rather than a blind action. A hidden HUD registers
    /// nothing, and neither does the OSD with the Chapters strip over its middle
    /// (`transport == false`), which leaves only the header and the gradients.
    #[test]
    fn a_control_the_frame_does_not_draw_registers_no_stop() {
        use crate::ui::screen::DrawFrame;
        let _g = nj_base::testlock::serial();
        for (transport, hud_drawn, want) in [
            (true, false, Vec::<u32>::new()),
            (false, false, vec![]),
            (false, true, vec![]),
        ] {
            let mut page = PlayerScreen::new(ENTRY);
            page.transport = transport;
            let cx = cx();
            let mut f = DrawFrame::new(&cx, crate::ui::Painter::root());
            page.record_stops(&mut f, hud_drawn);
            let got: Vec<u32> = f.into_stops().iter().map(|s| s.key.elem).collect();
            assert_eq!(got, want, "transport={transport} hud_drawn={hud_drawn}");
        }
    }

    /// **`HudPolicy::Hidden` withholds everything a lift would draw** (plan
    /// `subtitle-menu-capsule` §4): no caption lift, no transport and no scrub/row/tab stop, even
    /// with the transport otherwise up. The policy is pushed BY HAND here — no frame loop runs in
    /// a host test, so `app/run.rs`'s per-frame `bridge::player_hud_policy` push never happens —
    /// the same pattern [`a_control_the_frame_does_not_draw_registers_no_stop`] uses for
    /// `hud_drawn`. `Lifted`, by contrast, draws and lifts.
    #[test]
    fn the_hidden_policy_withholds_the_transport_and_the_lift() {
        use crate::ui::screen::DrawFrame;
        let _g = nj_base::testlock::serial();
        let mut page = PlayerScreen::new(ENTRY);
        page.transport = true;
        let cx = cx();
        let ps = TestHost::session(&cx);
        page.set_hud_policy(HudPolicy::Lifted);
        assert!(page.subs_lift(ps, 1_000) && page.hud_drawn(ps, 1_000), "a panel read over the page lifts");
        // osd-look slice: Subtitle OSD Dodging, on by default, lifts the captions with it; off, they stay
        let dodging_off = crate::catalog::session::UiPrefs { subtitle_osd_dodging_off: true, ..Default::default() };
        assert!(page.caption_lift(ps, 1_000, &Default::default()) && !page.caption_lift(ps, 1_000, &dodging_off));
        page.set_hud_policy(HudPolicy::Hidden);
        assert!(!page.subs_lift(ps, 1_000), "captions must stay at SUB_BASE_Y under the capsule");
        assert!(!page.hud_drawn(ps, 1_000));
        let mut f = DrawFrame::new(&cx, crate::ui::Painter::root());
        page.record_stops(&mut f, page.hud_drawn(ps, 1_000));
        let got: Vec<u32> = f.into_stops().iter().map(|s| s.key.elem).collect();
        assert_eq!(got, Vec::<u32>::new(), "no scrub/row/tab stop registers under the capsule");
    }

    /// **A prepared player frame queues the seek row's elapsed time, and only while it is drawn.**
    /// A new string once a second; left to the draw it was rasterised AFTER the frame's back-buffer
    /// wait (`clear:12.4 … textx2:1.1` on the TV), which took those frames past 20 ms under an open
    /// Audio/Subtitles menu (`HudPolicy::Lifted`).
    #[test]
    fn prepare_queues_the_elapsed_time_only_while_the_seek_row_is_drawn() {
        let _g = nj_base::testlock::serial();
        nj_gfx::text::reset_prewarm_for_test();
        let mut budget = Budget::new();
        let cx = cx();
        let mut page = PlayerScreen::new(ENTRY);
        page.transport = true;
        page.set_hud_policy(HudPolicy::Hidden);
        Screen::<TestHost>::prepare(&mut page, &mut budget, &cx);
        assert!(!nj_gfx::text::prewarm_pending(), "nothing is drawn under the capsule: nothing to warm");
        page.set_hud_policy(HudPolicy::Lifted);
        page.transport = false;
        Screen::<TestHost>::prepare(&mut page, &mut budget, &cx);
        assert!(!nj_gfx::text::prewarm_pending(), "an Info card owns the middle: no seek row, no times");
        page.transport = true;
        Screen::<TestHost>::prepare(&mut page, &mut budget, &cx);
        assert!(nj_gfx::text::prewarm_pending(), "the elapsed time was left for the draw to rasterise");
        nj_gfx::text::reset_prewarm_for_test();
    }

    /// **However the capsule's surface closes, the transport stays down after it** (finding: a
    /// pointer miss closed it through `OnMiss::Dismiss` without the key ladder's old HideHud
    /// request). `set_hud_policy`'s falling edge is the one place that turns the close into a
    /// dismissed HUD; a later bound key raises it again as usual.
    #[test]
    fn the_capsule_leaving_leaves_the_transport_dismissed_however_it_closed() {
        let _g = nj_base::testlock::serial();
        let paused = crate::player::TX.paused.swap(true, std::sync::atomic::Ordering::Relaxed);
        let cx = cx();
        let ps = TestHost::session(&cx);
        let mut page = PlayerScreen::new(ENTRY);
        page.transport = true;
        assert!(page.hud_drawn(ps, 1_000), "paused: the transport is up before the capsule");
        page.set_hud_policy(HudPolicy::Hidden);
        assert!(!page.hud_drawn(ps, 1_000), "hidden under the capsule");
        page.set_hud_policy(HudPolicy::Normal); // the surface is gone — no key reached the overlay's ladder
        assert!(!page.hud_drawn(ps, 1_000), "and stays down once the capsule has left");
        page.hud.note_fresh_press(ps, 1_100, true);
        assert!(page.hud_drawn(ps, 1_100), "a bound key raises it again");
        crate::player::TX.paused.store(paused, std::sync::atomic::Ordering::Relaxed);
    }

    /// **A fresh LEFT on the capsule while paused keeps the transport hidden.** The capsule's own
    /// first press goes through `note_global_press` → `note_fresh_press`, which clears
    /// `hud.dismissed`; paused, that alone would put the transport back over the capsule. The
    /// per-frame `HudPolicy::Hidden` gate is what keeps it down, and this is the layer that draws it.
    #[test]
    fn a_fresh_press_on_the_capsule_while_paused_keeps_the_transport_hidden() {
        let _g = nj_base::testlock::serial();
        let paused = crate::player::TX.paused.swap(true, std::sync::atomic::Ordering::Relaxed);
        let cx = cx();
        let ps = TestHost::session(&cx);
        let mut page = PlayerScreen::new(ENTRY);
        page.transport = true;
        page.set_hud_policy(HudPolicy::Hidden);
        page.hud.dismissed = true;
        page.hud.note_fresh_press(ps, 1_000, true); // the LEFT that steps the capsule
        assert!(!page.hud.dismissed, "the press did un-dismiss the HUD");
        assert!(!page.hud_up(ps, 1_000), "yet the transport stays hidden under the capsule");
        assert!(!page.hud_drawn(ps, 1_000));
        assert!(!page.subs_lift(ps, 1_000), "and the captions do not lift for it");
        crate::player::TX.paused.store(paused, std::sync::atomic::Ordering::Relaxed);
    }

    /// **Issue #162's census: every control the D-pad can activate is clickable with the Magic
    /// Remote pointer, all over its drawn rect, and the click acts.**
    ///
    /// The element lists below are written out per state rather than read back from `groups`, so
    /// a control the D-pad reaches but the registration forgets is a failure here, not a shorter
    /// list. Each is clicked on a grid (`ui::hit::pointer_gaps`) against the map the real
    /// `record_stops` filled — which is what caught the scrubber's grab band registered ABOVE the
    /// control row (every disc's middle seeked) and the stand-ins' single floor-width region
    /// (*Watch Credits* unclickable, *Next Episode* activating item 0). The scrubber itself is
    /// judged at a point no control covers, since controls sit on top of its band by design.
    #[test]
    fn every_control_the_dpad_reaches_is_clickable_with_the_pointer_and_acts() {
        use crate::metadata::{Marker, MarkerKind};
        use crate::screens::registry::PlayerLike;
        use crate::ui::hit::{pointer_gaps, HitMap, PointerKind};
        use nj_machine::machine::FocusKey;
        use crate::appkit::player_hud::{Busy, ControlSlot, ELEM_FAILURE_BASE, ELEM_FAILURE_END, ELEM_ROW_BASE, ELEM_SCRUB};
        use crate::ui::screen::{At, DrawFrame};
        let _g = nj_base::testlock::serial();
        struct Duration(i64);
        impl Drop for Duration {
            fn drop(&mut self) { crate::player::SHARED.duration_ns.store(self.0, std::sync::atomic::Ordering::Relaxed); }
        }
        let _dur = Duration(crate::player::SHARED.duration_ns.swap(600_000_000_000, std::sync::atomic::Ordering::Relaxed));
        let marker = |kind| Marker { kind, start_ms: 1_000, end_ms: 2_000, final_seg: kind == MarkerKind::Credits };
        let skip = player_hud::slot_for(Some(marker(MarkerKind::Intro)), false, crate::route::NextEpisodeMode::Countdown);
        let up_next = player_hud::slot_for(Some(marker(MarkerKind::Credits)), true, crate::route::NextEpisodeMode::Countdown);
        assert!(matches!(skip, ControlSlot::Skip(_)) && matches!(up_next, ControlSlot::UpNext(..)));
        let failed = Busy::Readout(crate::ui::widgets::StatusKind::Failed, c"Playback failed");
        let row = |n: u32| (0..n).map(|i| ELEM_ROW_BASE + i).collect::<Vec<_>>();
        // a film with no chapters and no neighbours: Subtitles, Audio, Settings, rewind, play/pause
        // and forward act; the chapter and item buttons are drawn dimmed and the Chapters one not at all
        let osd = [player_hud::BTN_SUBTITLES, player_hud::BTN_AUDIO, player_hud::BTN_MORE, player_hud::BTN_REWIND,
            player_hud::BTN_PLAY, player_hud::BTN_FORWARD].map(|i| ELEM_ROW_BASE + i as u32).to_vec();
        let failure_n = player_hud::FailureReadout::now(TestHost::session(&cx())).actions().len() as u32;
        assert!(failure_n >= 1, "Back is always offered");
        let cases: [(&str, ControlSlot, Busy, Vec<u32>); 4] = [
            ("osd", ControlSlot::Discs(crate::appkit::player_hud::Controls::NONE), Busy::None, osd),
            ("skip", skip, Busy::None, row(1)),
            ("up next", up_next, Busy::None, row(2)),
            ("failed", ControlSlot::Discs(crate::appkit::player_hud::Controls::NONE), failed, (0..failure_n).map(|i| ELEM_FAILURE_BASE + i).collect()),
        ];
        for (name, slot, busy, controls) in cases {
            let mut page = PlayerScreen::new(ENTRY);
            page.slot = slot;
            page.busy = busy;
            page.transport = true;
            let cx = cx();
            let mut f = DrawFrame::new(&cx, crate::ui::Painter::root());
            page.record_stops(&mut f, true);
            let mut map = HitMap::new();
            map.fill(f.into_stops());
            map.swap();
            let placed: Vec<_> = controls
                .iter()
                .map(|&elem| {
                    let p = Focusable::<TestHost>::place(&page, &elem, &cx, At::Drawn)
                        .unwrap_or_else(|| panic!("{name}: {elem} is a control the D-pad reaches"));
                    (FocusKey { entry: ENTRY, elem }, p.rect)
                })
                .collect();
            let gaps = pointer_gaps(&mut map, ENTRY, &placed);
            assert!(gaps.is_empty(), "{name}: controls the pointer cannot click:\n{}", gaps.join("\n"));
            if !player_hud::failure_row_drawn(busy) {
                let band = player_hud::scrub_hit_rect();
                let hit = map.resolve(Some(ENTRY), PointerKind::Click, band.cx(), band.cy(), None);
                assert_eq!(hit.activate.map(|(k, _)| k.elem), Some(ELEM_SCRUB), "{name}: the scrubber");
            }
            // …and a click on each one ACTS, never falling through to the picture's play/pause.
            for &elem in &controls {
                let (handled, reqs) = click(&mut page, elem);
                assert_eq!(handled, Handled::Yes, "{name}: {elem}");
                // *Repair* opens the read-out's own card rather than asking the app
                if (ELEM_FAILURE_BASE..ELEM_FAILURE_END).contains(&elem) && page.repair_alert.is_open() {
                    assert!(reqs.is_empty(), "{name}: {elem} -> {reqs:?}");
                    page.repair_alert.close();
                    continue;
                }
                assert!(!reqs.is_empty(), "{name}: a click on {elem} asked for nothing");
                assert!(page.hud.until >= 1_000 + input::HUD_LINGER_MS, "{name}: a click re-arms the linger");
                if (ELEM_ROW_BASE..ELEM_FAILURE_BASE).contains(&elem) {
                    let btn = (elem - ELEM_ROW_BASE) as i32;
                    assert_eq!(page.hud.nav.btn, btn, "{name}: the CLICKED item arms");
                    assert_eq!(reqs, vec![PlayerReq::ArmControlRow], "{name}: {elem} -> {reqs:?}");
                } else {
                    assert!(!reqs.iter().any(|r| matches!(r, PlayerReq::Transport(_))), "{name}: {elem} -> {reqs:?}");
                }
            }
        }
    }

    /// PAUSE/PLAY/PLAYPAUSE all reach the shared `Transport` request unchanged — the port of
    /// `key_pause`/`key_play`'s Route::Player arms.
    #[test]
    fn transport_keys_ask_for_the_shared_toggle() {
        let _g = nj_base::testlock::serial();
        for (wcode, want) in [
            (WCODE_PAUSE, Some(false)),
            (WCODE_PLAY, Some(true)),
            (WCODE_PLAYPAUSE, None),
        ] {
            let mut page = PlayerScreen::new(ENTRY);
            let (handled, reqs) = press(&mut page, 0, wcode, Edge::Down);
            assert_eq!(handled, Handled::Yes);
            assert_eq!(reqs, vec![PlayerReq::Transport(want)], "wcode {wcode}");
        }
    }

    /// STOP and a plain BACK both ask to leave the player — port of the Stop arm and `key_back`'s
    /// Route::Player arm (`exit_player`, unreachable from a host test directly since it pulls in
    /// the Starfish/ACB seam — this is the request it is now reached through).
    #[test]
    fn stop_and_back_both_ask_to_exit() {
        let _g = nj_base::testlock::serial();
        for wcode in [WCODE_STOP, WCODE_BACK] {
            let mut page = PlayerScreen::new(ENTRY);
            let (handled, reqs) = press(&mut page, 0, wcode, Edge::Down);
            assert_eq!(handled, Handled::Yes);
            assert_eq!(reqs, vec![PlayerReq::Exit], "wcode {wcode}");
        }
    }

    /// Port of `key_player_updown`: from the seek bar, UP walks to the controls row above it and
    /// DOWN has nothing below; from the row, DOWN returns and UP hides.
    #[test]
    fn updown_walks_the_osds_two_rows() {
        let _g = nj_base::testlock::serial();
        let mut page = PlayerScreen::new(ENTRY);
        fresh(&mut page);
        assert_eq!(page.hud.nav.focus, 0);
        press(&mut page, SDLK_UP, 0, Edge::Down);
        assert_eq!(page.hud.nav.focus, 1, "scrubber -> control row");
        press(&mut page, SDLK_UP, 0, Edge::Down);
        assert_eq!(page.hud.nav.focus, 0, "control row has nothing above: hides+reparks");
        press(&mut page, SDLK_DOWN, 0, Edge::Down);
        assert_eq!(page.hud.nav.focus, 0, "the seek bar has nothing below: stays");
        press(&mut page, SDLK_UP, 0, Edge::Down);
        press(&mut page, SDLK_DOWN, 0, Edge::Down);
        assert_eq!(page.hud.nav.focus, 0, "control row -> seek bar");
    }

    /// OK on the control row is the DEFERRED press (`ArmControlRow`), not an immediate action —
    /// port of `key_ok`'s `focus == 1` arm.
    #[test]
    fn ok_on_the_control_row_arms_the_deferred_press() {
        let _g = nj_base::testlock::serial();
        let mut page = PlayerScreen::new(ENTRY);
        fresh(&mut page);
        page.hud.nav.focus = 1;
        let (handled, reqs) = press(&mut page, SDLK_RETURN, 0, Edge::Down);
        assert_eq!(handled, Handled::Yes);
        assert_eq!(reqs, vec![PlayerReq::ArmControlRow]);
    }

    /// OK on every OSD control, Litefin's transport and chapter buttons included, is the same
    /// deferred press, so each one dips before it acts; a chapter control with no chapters is
    /// dimmed and asks for nothing.
    #[test]
    fn ok_on_every_osd_control_arms_the_deferred_press() {
        let _g = nj_base::testlock::serial();
        let ok = |slot, btn| {
            let mut page = PlayerScreen::new(ENTRY);
            fresh(&mut page);
            page.slot = slot;
            page.hud.nav.focus = 1;
            page.hud.nav.btn = btn;
            press(&mut page, SDLK_RETURN, 0, Edge::Down).1
        };
        let film = ControlSlot::Discs(player_hud::Controls::NONE);
        let chaptered = ControlSlot::Discs(player_hud::Controls::for_item(false, false, false, false, true));
        for btn in [player_hud::BTN_PLAY, player_hud::BTN_REWIND, player_hud::BTN_FORWARD] {
            assert_eq!(ok(film, btn), vec![PlayerReq::ArmControlRow], "button {btn}");
        }
        for btn in [player_hud::BTN_PREV_CHAPTER, player_hud::BTN_NEXT_CHAPTER, player_hud::BTN_CHAPTERS] {
            assert_eq!(ok(chaptered, btn), vec![PlayerReq::ArmControlRow], "button {btn}");
        }
        assert_eq!(ok(film, player_hud::BTN_NEXT_CHAPTER), vec![], "no chapters: the button is dimmed");
    }

    /// `PlayerReq::FocusTabs` and the headless pin seat the ring on the Chapters button; an item
    /// without chapters has none, so the next Tick lands it on the row's primary, play/pause.
    #[test]
    fn a_ring_seated_on_chapters_without_chapters_lands_on_play() {
        let _g = nj_base::testlock::serial();
        let mut page = PlayerScreen::new(ENTRY);
        fresh(&mut page);
        page.hud.nav = input::HudNav { focus: 1, btn: player_hud::BTN_CHAPTERS };
        page.slot = ControlSlot::Discs(player_hud::Controls::for_item(false, false, false, false, true));
        let tick = |page: &mut PlayerScreen, ms| {
            let mut present = nj_machine::present::Present::new();
            page.step(
                &ScreenEvent::<TestHost>::Tick(Tick { ms, dt_us: 16_000 }),
                &cx(),
                &mut Effects::new(&mut Vec::new(), MachineId::Instance(INST), &mut present),
            );
        };
        tick(&mut page, 1_016);
        assert_eq!(page.hud.nav.btn, player_hud::BTN_CHAPTERS, "an item with chapters keeps the seat");
        page.slot = ControlSlot::Discs(player_hud::Controls::NONE);
        tick(&mut page, 1_032);
        assert_eq!((page.hud.nav.focus, page.hud.nav.btn), (1, player_hud::BTN_PLAY));
    }

    /// OK anywhere else (the scrubber, or a hidden transport) is a plain play/pause toggle —
    /// port of `key_ok`'s final `else` arm.
    #[test]
    fn ok_elsewhere_toggles_play_pause() {
        let _g = nj_base::testlock::serial();
        let mut page = PlayerScreen::new(ENTRY);
        fresh(&mut page);
        page.hud.nav.focus = 0;
        let (_, reqs) = press(&mut page, SDLK_RETURN, 0, Edge::Down);
        assert_eq!(reqs, vec![PlayerReq::Transport(None)]);
    }

    /// A click on a registered control-row stop seats the ring on that button and asks the same
    /// deferred press OK would — the pointer twin of `ok_on_the_control_row_arms_the_deferred_press`.
    #[test]
    fn a_click_on_a_disc_seats_the_ring_and_arms_the_press() {
        let _g = nj_base::testlock::serial();
        let mut page = PlayerScreen::new(ENTRY);
        let (handled, reqs) = click(&mut page, player_hud::ELEM_ROW_BASE + 1);
        assert_eq!(handled, Handled::Yes);
        assert_eq!(page.hud.nav.focus, 1);
        assert_eq!(page.hud.nav.btn, 1);
        assert_eq!(reqs, vec![PlayerReq::ArmControlRow]);
    }

    /// The scrubber's registered `Stop` is the exact band `scrub_hit` tests, so a click resolved
    /// by the dispatcher's hit map lands on the same geometry the old bare pointer path did.
    #[test]
    fn the_scrubber_group_places_at_the_hit_testers_own_band() {
        let _g = nj_base::testlock::serial();
        let page = PlayerScreen::new(ENTRY);
        let placed = Focusable::<TestHost>::place(
            &page,
            &player_hud::ELEM_SCRUB,
            &cx(),
            At::Drawn,
        )
        .expect("the scrubber always places");
        let want = player_hud::scrub_hit_rect();
        assert_eq!((placed.rect.x, placed.rect.y, placed.rect.w, placed.rect.h), (want.x, want.y, want.w, want.h));
    }

    /// Every group this screen declares resolves back through `group_of` to the group it came
    /// from — the property `Focusable`'s two queries must agree on for the engine's own
    /// bookkeeping to be internally consistent.
    #[test]
    fn every_declared_group_round_trips_through_group_of() {
        let _g = nj_base::testlock::serial();
        let page = PlayerScreen::new(ENTRY);
        let mut groups = Vec::new();
        Focusable::<TestHost>::groups(&page, &cx(), &mut groups);
        assert!(groups.len() >= 2, "seek bar and control row at least");
        for g in &groups {
            let seated = Focusable::<TestHost>::seat(
                &page,
                g.id,
                Placed { rect: Rect::FULL, rest_rect: Rect::FULL, clip: Rect::FULL, index: None },
                &cx(),
            );
            assert_eq!(
                Focusable::<TestHost>::group_of(&page, &seated.elem, &cx()),
                Some(g.id),
                "group {:?}'s own seat must resolve back to it",
                g.id
            );
        }
    }

    // ---- subtitles-osd slice: OSD Focus Restore, OK Shows OSD Only, Enable Player Cursor

    fn osd_prefs(edit: impl FnOnce(&mut crate::catalog::session::UiPrefs)) {
        assert!(crate::catalog::session::ui_prefs::save(edit));
    }

    /// A hidden transport (no `fresh`) left with the ring on Subtitles: UP brings it back on
    /// Play/Pause by default, on the seek bar under Always return to Seekbar.
    #[test]
    fn a_hidden_transport_comes_back_where_osd_focus_restore_says() {
        use crate::catalog::session::OsdFocusRestore;
        let _g = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("osd-focus-restore");
        let revealed = |mode| {
            osd_prefs(|p| p.osd_focus_restore = mode);
            let mut page = PlayerScreen::new(ENTRY);
            page.hud.nav = input::HudNav { focus: 1, btn: player_hud::BTN_SUBTITLES };
            page.park_hidden_ring(); // what the loop does on every frame the transport is hidden
            press(&mut page, SDLK_UP, 0, Edge::Down);
            (page.hud.nav.focus, page.hud.nav.btn)
        };
        assert_eq!(revealed(OsdFocusRestore::Always), (1, player_hud::BTN_PLAY));
        assert_eq!(revealed(OsdFocusRestore::Remember), (1, player_hud::BTN_SUBTITLES));
        assert_eq!(revealed(OsdFocusRestore::Timeout), (1, player_hud::BTN_SUBTITLES), "hidden under 10 s: where it was");
        assert_eq!(revealed(OsdFocusRestore::Seekbar).0, 0);
    }

    /// Default Always: a wake press parks the ring on Play/Pause, and an Up Next offer inside the
    /// linger that follows still takes it to Next Episode, so the countdown runs as it did when the
    /// wake press left the seek bar. A ring the viewer walked on from there keeps its spot.
    #[test]
    fn an_offer_after_a_wake_press_takes_the_parked_ring_to_its_primary() {
        let _g = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("osd-focus-offer");
        let ps = crate::route::PlaybackSession::IDLE;
        let primary = crate::appkit::up_next::PRIMARY_BTN;
        let offered = |wake: u32, walk: bool| {
            let mut page = PlayerScreen::new(ENTRY);
            page.park_hidden_ring();
            press(&mut page, wake, 0, Edge::Down);
            assert_eq!((page.hud.nav.focus, page.hud.nav.btn), (1, player_hud::BTN_PLAY), "woken on Play/Pause");
            if walk {
                fresh(&mut page);
                press(&mut page, crate::ui::consts::SDLK_RIGHT, 0, Edge::Down);
                assert_ne!(page.hud.nav.btn, player_hud::BTN_PLAY, "walked along the row");
            }
            assert!(page.hud.visible(&ps, 2_000, false), "the offer lands inside the wake's linger");
            page.hud.raise_for_offer(&ps, 2_000, false, primary);
            (page.hud.nav.focus, page.hud.nav.btn)
        };
        for wake in [SDLK_RETURN, SDLK_UP] {
            let nav = offered(wake, false);
            assert_eq!(nav, (1, primary), "{wake}: the parked ring goes to Next Episode");
            assert!(crate::appkit::up_next::countdown_may_run(true, nav.0 == 1, nav.1), "{wake}: the countdown runs");
        }
        assert_ne!(offered(SDLK_RETURN, true), (1, primary), "a walked ring is the viewer's");
        // Walked off Play/Pause and back again: the viewer's spot now, not the wake's park.
        let mut page = PlayerScreen::new(ENTRY);
        page.park_hidden_ring();
        press(&mut page, SDLK_RETURN, 0, Edge::Down);
        for key in [crate::ui::consts::SDLK_RIGHT, crate::ui::consts::SDLK_LEFT] {
            fresh(&mut page);
            press(&mut page, key, 0, Edge::Down);
        }
        assert_eq!((page.hud.nav.focus, page.hud.nav.btn), (1, player_hud::BTN_PLAY), "walked back to Play/Pause");
        page.hud.raise_for_offer(&ps, 2_000, false, primary);
        assert_eq!(page.hud.nav.btn, player_hud::BTN_PLAY, "a ring walked back keeps its spot");
        // A wake parks the ring; the transport hiding again (Always: back to the seek bar) forgets it.
        let mut page = PlayerScreen::new(ENTRY);
        page.park_hidden_ring();
        press(&mut page, SDLK_RETURN, 0, Edge::Down);
        assert!(page.hud.parked.is_some(), "the wake parked the ring");
        page.park_hidden_ring();
        assert!(page.hud.parked.is_none(), "hiding forgets the park");
    }

    /// OK on a hidden transport acts on the restored ring: Play/Pause toggles as every build did,
    /// a remembered button is pressed; OK Shows OSD Only shows the transport and does nothing else.
    #[test]
    fn ok_on_a_hidden_transport_presses_the_restored_ring_unless_ok_only_shows_it() {
        use crate::catalog::session::OsdFocusRestore;
        let _g = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("osd-ok-only");
        let ok = || {
            let mut page = PlayerScreen::new(ENTRY);
            page.hud.nav = input::HudNav { focus: 1, btn: player_hud::BTN_SUBTITLES };
            page.park_hidden_ring();
            let reqs = press(&mut page, SDLK_RETURN, 0, Edge::Down).1;
            (reqs, page.hud.until > 1_000)
        };
        assert_eq!(ok(), (vec![PlayerReq::Transport(None)], true), "Always: Play/Pause");
        osd_prefs(|p| p.osd_focus_restore = OsdFocusRestore::Remember);
        assert_eq!(ok(), (vec![PlayerReq::ArmControlRow], true), "Remember: the Subtitles button");
        osd_prefs(|p| p.ok_shows_osd_only = true);
        assert_eq!(ok(), (vec![], true), "shown, nothing pressed");
        let mut page = PlayerScreen::new(ENTRY);
        fresh(&mut page);
        assert_eq!(press(&mut page, SDLK_RETURN, 0, Edge::Down).1, vec![PlayerReq::Transport(None)],
            "a visible transport's OK acts as before");
    }

    /// Enable Player Cursor, off: pointer motion no longer raises the transport.
    #[test]
    fn player_cursor_off_ignores_pointer_motion() {
        let _g = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("osd-cursor");
        let moved = || {
            let mut page = PlayerScreen::new(ENTRY);
            page.hud.dismissed = true;
            let mut out = Vec::new();
            let mut present = nj_machine::present::Present::new();
            let ev = ScreenEvent::<TestHost>::Input(InputEvent {
                kind: InputKind::Pointer { x: 900.0, y: 500.0, hit: None },
                at: Tick { ms: 1_000, dt_us: 0 },
                source: Source::Sdl,
            });
            page.step(&ev, &cx(), &mut Effects::new(&mut out, MachineId::Instance(INST), &mut present));
            (page.hud.until > 1_000, page.hud.dismissed)
        };
        assert_eq!(moved(), (true, false), "on: motion raises the transport");
        osd_prefs(|p| p.player_cursor_off = true);
        assert_eq!(moved(), (false, true), "off: nothing moves");
    }
}

/// **The scrub gesture has exactly ONE owner** (restructure phase 12, PX-PLAYER).
///
/// Phase 12's first swarm made `PlayerScreen` answer `FocusSource::Engine`/`HitSource::Engine`
/// without deleting the loop's own player input path, so two implementations drove one piece of
/// state — `PlayerScreen::scrub` — at the same time. Each case below is one of the three
/// regressions that produced, watched RED against `2790f47a` before the retirement commit:
///
/// 1. [`one_right_tap_issues_exactly_one_seek`] — the step's `Jump` arm committed on the PRESS
///    while `app/input.rs`'s key-up arm armed `Scrub::commit_at` on the same gesture and
///    `app/run.rs`'s per-frame block committed it a second time.
/// 2. [`a_scrub_seek_taken_while_paused_holds_the_pause`] — the screen asked for
///    [`PlayerReq::SeekTo`], whose loop arm resumes a paused film; a scrub commit must not.
/// 3. [`a_click_on_the_scrubber_seeks_and_a_drag_previews_before_it`] — the scrubber's registered
///    stop landed on the play/pause arm, and the drag preview had lost its producer entirely.
///
/// **Where the loop is part of the defect it is simulated, minimally and by name.** Case 1's
/// second commit came from `app/run.rs`:1413-1426, which no host test can call; what is graded
/// here instead is the contract that removes it — the screen is the only thing that commits a tap,
/// and it commits it on the DEBOUNCE, not on the press. A second committer on that field can then
/// only be a second seek, which is the symptom.
#[cfg(test)]
mod scrub_ownership_tests {
    use super::*;
    use crate::screens::player::overlay_tests::TestHost;
    use crate::screens::registry::AppFx;
    use crate::ui::consts::{SDLK_RETURN, SDLK_RIGHT, WCODE_BACK, WCODE_EXIT};
    use crate::ui::fixture::FixtureMeasure;
    use nj_machine::machine::{
        Cx, Edge, Effects, EntryId, Fx, Handled, InputEvent, InputKind, InputOwner, MachineId,
        Source, Tick,
    };

    const ENTRY: EntryId = EntryId(9);
    const INST: InstanceId = InstanceId(3);
    /// 100 s, so the 3 s tail cap (`duration - 3s`) is far from every position these cases name.
    const DUR: i64 = 100_000_000_000;
    /// What one press hops at the default Skip interval — a literal, so the default stays pinned
    /// at the 10 s every build before the preference made.
    const DEFAULT_HOP: i64 = 10_000_000_000;

    fn cx() -> Cx<'static, TestHost> {
        Cx {
            views: (),
            tick: Tick::default(),
            measure: &FixtureMeasure,
            focus: Default::default(),
            press: Default::default(),
            owner: InputOwner::Entry(ENTRY),
        }
    }

    /// The playback globals these cases read, restored on the way out. Held together with
    /// `testlock::serial()` by every caller: `duration_ns`/`playpos_ns`/`paused` are crate-wide.
    struct Fixture(i64, i64, bool, u8, bool);
    impl Fixture {
        fn new(paused: bool) -> Self {
            use std::sync::atomic::Ordering::Relaxed;
            let was = Fixture(
                crate::player::SHARED.duration_ns.load(Relaxed),
                crate::player::SHARED.playpos_ns.load(Relaxed),
                crate::player::TX.paused.load(Relaxed),
                crate::player::swap_state_for_test(crate::player::PlaybackState::Playing),
                crate::player::SHARED.seeking.swap(false, Relaxed),
            );
            crate::player::SHARED.duration_ns.store(DUR, Relaxed);
            crate::player::SHARED.playpos_ns.store(0, Relaxed);
            crate::player::TX.paused.store(paused, Relaxed);
            was
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            use std::sync::atomic::Ordering::Relaxed;
            crate::player::SHARED.duration_ns.store(self.0, Relaxed);
            crate::player::SHARED.playpos_ns.store(self.1, Relaxed);
            crate::player::TX.paused.store(self.2, Relaxed);
            crate::player::restore_state_for_test(self.3);
            crate::player::SHARED.seeking.store(self.4, Relaxed);
        }
    }

    /// A page with the transport ON SCREEN and the ring on the scrubber — the state every gesture
    /// below begins from.
    fn page_on_the_bar() -> PlayerScreen {
        let mut page = PlayerScreen::new(ENTRY);
        page.hud.visible_at_press = true;
        page.hud.nav.focus = 0;
        page
    }

    fn run(page: &mut PlayerScreen, ev: ScreenEvent<TestHost>) -> (Handled, Vec<PlayerReq>) {
        let mut out = Vec::new();
        let mut present = nj_machine::present::Present::new();
        let handled = page.step(
            &ev,
            &cx(),
            &mut Effects::new(&mut out, MachineId::Instance(INST), &mut present),
        );
        let reqs = out
            .into_iter()
            .filter_map(|e| match e.fx {
                Fx::App(AppFx::Player(req)) => Some(req),
                _ => None,
            })
            .collect();
        (handled, reqs)
    }

    fn key(page: &mut PlayerScreen, sym: u32, edge: Edge, ms: u32) -> (Handled, Vec<PlayerReq>) {
        key_w(page, sym, 0, edge, ms)
    }

    /// …and the same with a `wcode`, which is the only field BACK, STOP and EXIT arrive in.
    fn key_w(
        page: &mut PlayerScreen,
        sym: u32,
        wcode: u32,
        edge: Edge,
        ms: u32,
    ) -> (Handled, Vec<PlayerReq>) {
        run(
            page,
            ScreenEvent::Input(InputEvent {
                kind: InputKind::Key {
                    key: nj_machine::machine::Key::Other,
                    sym,
                    wcode,
                    edge,
                    at_edge: false,
                },
                at: Tick { ms, dt_us: 0 },
                source: Source::Sdl,
            }),
        )
    }

    fn pointer(
        page: &mut PlayerScreen,
        kind: InputKind<u32>,
        ms: u32,
    ) -> (Handled, Vec<PlayerReq>) {
        run(
            page,
            ScreenEvent::Input(InputEvent { kind, at: Tick { ms, dt_us: 0 }, source: Source::Sdl }),
        )
    }

    fn tick(page: &mut PlayerScreen, ms: u32) -> (Handled, Vec<PlayerReq>) {
        run(page, ScreenEvent::Tick(Tick { ms, dt_us: 16_000 }))
    }

    /// Every request that MOVES THE PLAYHEAD, whichever variant carries it — so a case counts
    /// seeks rather than asserting on one spelling of them.
    fn seeks(reqs: Vec<PlayerReq>) -> Vec<PlayerReq> {
        reqs.into_iter()
            .filter(|r| matches!(r, PlayerReq::SeekTo(_) | PlayerReq::CommitSeek(_)))
            .collect()
    }

    /// A point on the scrubber's registered band, `frac` of the way along it.
    fn on_the_bar(frac: f32) -> (f32, f32) {
        let t = player_hud::seek_track();
        (t.x + t.w * frac, t.cy())
    }

    #[test]
    fn transport_taps_commit_once_on_release_and_accumulate_requested_targets() {
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(true);
        let _i = player_hud::SkipIntervalGuard::set(crate::catalog::session::SkipInterval::Seconds10);
        let mut page = PlayerScreen::new(ENTRY);
        for (sym, at, want) in [
            (consts::WCODE_FASTFORWARD, 1_000, 10_000_000_000),
            (consts::WCODE_FASTFORWARD, 1_300, 20_000_000_000),
            (consts::WCODE_REWIND, 1_600, 10_000_000_000),
        ] {
            assert!(seeks(key(&mut page, sym, Edge::Down, at).1).is_empty());
            assert_eq!(seeks(key(&mut page, sym, Edge::Up, at + 40).1),
                vec![PlayerReq::CommitSeek(want)]);
            assert!(page.hud.dismissed, "transport taps keep the picture unobstructed");
            assert!(seeks(tick(&mut page, at + 41).1).is_empty());
        }
        assert!(crate::player::TX.paused.load(std::sync::atomic::Ordering::Relaxed), "taps use the pause-preserving seek request");
    }

    #[test]
    fn rapid_transport_taps_wait_for_the_prior_seek_and_keep_the_latest_target() {
        use crate::player::{self, PlaybackState};
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(true);
        let _i = player_hud::SkipIntervalGuard::set(crate::catalog::session::SkipInterval::Seconds10);
        struct Restore(u8);
        impl Drop for Restore { fn drop(&mut self) { player::restore_state_for_test(self.0); } }
        let _state = Restore(player::swap_state_for_test(PlaybackState::Playing));
        let mut page = PlayerScreen::new(ENTRY);
        key(&mut page, consts::WCODE_FASTFORWARD, Edge::Down, 1_000);
        assert_eq!(seeks(key(&mut page, consts::WCODE_FASTFORWARD, Edge::Up, 1_001).1),
            vec![PlayerReq::CommitSeek(DEFAULT_HOP)]);
        player::swap_state_for_test(PlaybackState::Seeking);
        for at in [1_017, 1_033, 5_000] {
            key(&mut page, consts::WCODE_FASTFORWARD, Edge::Down, at);
            assert!(seeks(key(&mut page, consts::WCODE_FASTFORWARD, Edge::Up, at + 1).1).is_empty(),
                "a newer target must not race the demuxer's in-flight seek");
        }
        assert!(seeks(tick(&mut page, 5_010).1).is_empty());
        player::swap_state_for_test(PlaybackState::Buffering);
        assert!(seeks(tick(&mut page, 5_020).1).is_empty());
        player::swap_state_for_test(PlaybackState::Playing);
        assert!(player::TX.begin_paused_seek());
        assert!(seeks(tick(&mut page, 5_025).1).is_empty(), "wait for the paused frame to be restored too");
        player::TX.finish_seek_preroll();
        assert_eq!(seeks(tick(&mut page, 5_030).1), vec![PlayerReq::CommitSeek(4 * DEFAULT_HOP)],
            "only the latest target is submitted, including a tap after the burst timer expired");
        assert!(seeks(tick(&mut page, 5_040).1).is_empty());
        assert!(player::TX.paused.load(std::sync::atomic::Ordering::Relaxed));
    }

    #[test]
    fn queued_jump_survives_same_item_reload_and_is_consumed_by_background_or_stop() {
        use crate::player::{self, PlaybackState};
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(true);
        let _i = player_hud::SkipIntervalGuard::set(crate::catalog::session::SkipInterval::Seconds10);
        let mut page = PlayerScreen::new(ENTRY);
        player::swap_state_for_test(PlaybackState::Seeking);
        key(&mut page, consts::WCODE_FASTFORWARD, Edge::Down, 1_000);
        assert!(seeks(key(&mut page, consts::WCODE_FASTFORWARD, Edge::Up, 1_001).1).is_empty());
        page.transport_reset(true);
        player::swap_state_for_test(PlaybackState::Idle);
        assert!(seeks(tick(&mut page, 1_010).1).is_empty(), "reload's brief Idle must retain the target");
        assert_eq!(page.take_queued_jump(), Some(DEFAULT_HOP), "background saves the latest requested position");
        player::swap_state_for_test(PlaybackState::Playing);
        assert!(seeks(tick(&mut page, 1_020).1).is_empty(), "resume uses the saved offset without a duplicate seek");
        player::swap_state_for_test(PlaybackState::Seeking);
        key(&mut page, consts::WCODE_FASTFORWARD, Edge::Down, 1_100);
        key(&mut page, consts::WCODE_FASTFORWARD, Edge::Up, 1_101);
        page.transport_reset(false);
        assert_eq!(page.take_queued_jump(), None, "another item cannot inherit the target");
        key(&mut page, consts::WCODE_FASTFORWARD, Edge::Down, 1_200);
        key(&mut page, consts::WCODE_FASTFORWARD, Edge::Up, 1_201);
        player::swap_state_for_test(PlaybackState::Error);
        tick(&mut page, 1_210);
        assert_eq!(page.take_queued_jump(), None, "a failed pipeline must not dispatch deferred seeks");
    }

    #[test]
    fn a_new_scrub_supersedes_the_queued_jump_and_starts_from_its_requested_position() {
        use crate::player::{self, PlaybackState};
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(false);
        let _i = player_hud::SkipIntervalGuard::set(crate::catalog::session::SkipInterval::Seconds10);
        for held in [true, false] {
            let mut page = page_on_the_bar();
            player::swap_state_for_test(PlaybackState::Seeking);
            key(&mut page, consts::WCODE_FASTFORWARD, Edge::Down, 1_000);
            key(&mut page, consts::WCODE_FASTFORWARD, Edge::Up, 1_001);
            if held {
                key(&mut page, consts::WCODE_REWIND, Edge::Down, 1_100);
                assert_eq!(page.scrub.ns, DEFAULT_HOP);
                key(&mut page, consts::WCODE_REWIND, Edge::Repeat, 1_150);
            } else {
                page.hud.visible_at_press = true;
                key(&mut page, SDLK_RIGHT, Edge::Down, 1_100);
                assert_eq!(page.scrub.ns, 2 * DEFAULT_HOP);
            }
            assert_eq!(page.take_queued_jump(), None, "the newer preview owns the next seek");
            player::swap_state_for_test(PlaybackState::Playing);
            assert!(seeks(tick(&mut page, 1_160).1).is_empty());
        }
    }

    #[test]
    fn transport_hold_has_no_initial_jump_and_commits_the_travelled_preview() {
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(false);
        let mut page = PlayerScreen::new(ENTRY);
        assert!(seeks(key(&mut page, consts::WCODE_FASTFORWARD, Edge::Down, 1_000).1).is_empty());
        assert_eq!(page.scrub.ns, 0);
        key(&mut page, consts::WCODE_FASTFORWARD, Edge::Repeat, 1_500);
        tick(&mut page, 1_600);
        let target = page.scrub.ns;
        assert!(target > 0);
        assert!(!page.hud.dismissed);
        // osd-features slice: Pause playback while scrubbing (on by default) paused the playing
        // film, so the commit is the seek that plays it again once it lands
        assert_eq!(seeks(key(&mut page, consts::WCODE_FASTFORWARD, Edge::Up, 1_610).1),
            vec![PlayerReq::SeekTo(target)]);
    }

    #[test]
    fn instant_dpad_is_opt_in_and_never_arms_a_repeat_or_release_seek() {
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(true);
        let _i = player_hud::SkipIntervalGuard::set(crate::catalog::session::SkipInterval::Seconds10);
        struct Restore(crate::route::InstantDpadSeeking);
        impl Drop for Restore { fn drop(&mut self) { crate::route::restore_instant_dpad_seeking(self.0); } }
        let _restore = Restore(crate::route::instant_dpad_seeking());
        crate::route::restore_instant_dpad_seeking(crate::route::InstantDpadSeeking::On);
        let mut page = PlayerScreen::new(ENTRY);
        assert_eq!(seeks(key(&mut page, SDLK_RIGHT, Edge::Down, 1_000).1), vec![PlayerReq::CommitSeek(DEFAULT_HOP)]);
        assert!(seeks(key(&mut page, SDLK_RIGHT, Edge::Repeat, 1_050).1).is_empty());
        assert!(seeks(key(&mut page, SDLK_RIGHT, Edge::Up, 1_080).1).is_empty());
        assert_eq!(page.scrub.ns, -1);
        page.transport_reset(true);
        assert_eq!(seeks(key(&mut page, SDLK_RIGHT, Edge::Down, 1_300).1), vec![PlayerReq::CommitSeek(2 * DEFAULT_HOP)]);
        page.transport_reset(false);
        assert_eq!(seeks(key(&mut page, SDLK_RIGHT, Edge::Down, 1_400).1), vec![PlayerReq::CommitSeek(DEFAULT_HOP)]);
        crate::route::restore_instant_dpad_seeking(crate::route::InstantDpadSeeking::Off);
        page.transport_reset(false);
        assert!(seeks(key(&mut page, SDLK_RIGHT, Edge::Down, 2_000).1).is_empty());
        assert!(page.scrub.reveal);
    }

    #[test]
    fn episode_controls_have_matching_focus_and_hit_eligibility() {
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(false);
        let mut page = page_on_the_bar();
        for (previous, next, restart) in [(false, true, false), (true, false, false), (false, true, true)] {
            let controls = player_hud::Controls::for_item(true, previous, next, restart, false);
            page.slot = ControlSlot::Discs(controls);
            page.hud.nav.focus = 0;
            key(&mut page, consts::SDLK_UP, Edge::Down, 1_000);
            assert_eq!(page.hud.nav.btn, player_hud::BTN_PLAY, "UP lands on play/pause");
            for i in 0..page.slot.items() {
                let hit = <PlayerScreen as Focusable<TestHost>>::place(&page,
                    &(player_hud::ELEM_ROW_BASE + i as u32), &cx(), At::Drawn);
                assert_eq!(hit.is_some(), page.slot.enabled(i));
            }
            page.hud.nav.btn = player_hud::BTN_SUBTITLES;
            key(&mut page, consts::SDLK_LEFT, Edge::Down, 1_100);
            assert_eq!(page.hud.nav.btn, if next { player_hud::BTN_NEXT } else { player_hud::BTN_FORWARD },
                "LEFT from Subtitles crosses into the transport group, past what cannot act");
        }
    }

    /// **(a) ONE tap, ONE seek — and the seek arrives on the DEBOUNCE, not on the press.**
    ///
    /// `Scrub::commit_at`'s whole reason for existing is that a rapid burst of hops must coalesce
    /// into a single seek: each commit is a full reopen + prime on the engine, and back-to-back
    /// in-flight seeks are what race the demux. A press that commits immediately spends that,
    /// and — with the loop's own key-up arm still arming the debounce on the same field — issued
    /// a second seek 450 ms later for the same tap.
    #[test]
    fn one_right_tap_issues_exactly_one_seek() {
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(false);
        let mut page = page_on_the_bar();

        let (handled, reqs) = key(&mut page, SDLK_RIGHT, Edge::Down, 1_000);
        assert_eq!(handled, Handled::Yes);
        assert!(
            seeks(reqs).is_empty(),
            "the press moves the PREVIEW and commits nothing — the debounce is what coalesces \
             a burst, and a press that seeks at once has already spent it",
        );
        assert_eq!(page.scrub.ns, DEFAULT_HOP, "…and the preview hopped 10 s");

        let (_, reqs) = key(&mut page, SDLK_RIGHT, Edge::Up, 1_020);
        assert!(seeks(reqs).is_empty(), "the release ARMS the debounce; it does not commit");

        let (_, reqs) = tick(&mut page, 1_020 + input::TAP_COMMIT_MS + 1);
        assert_eq!(
            seeks(reqs).len(),
            1,
            "the debounce expiring is the ONE commit this tap earns",
        );

        let (_, reqs) = tick(&mut page, 1_020 + input::TAP_COMMIT_MS + 500);
        assert!(seeks(reqs).is_empty(), "…and it is not repeated on every frame after it");
    }

    /// **A press hops the chosen Skip interval, in both directions, and clamps like any scrub.**
    /// From 50 s of a 100 s film: a 60 s hop forward lands on the 3 s tail cap and one back on 0.
    #[test]
    fn a_press_hops_the_chosen_skip_interval_in_both_directions_and_clamps() {
        use crate::catalog::session::SkipInterval;
        use crate::ui::consts::SDLK_LEFT;
        use std::sync::atomic::Ordering::Relaxed;
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(false);
        const S: i64 = 1_000_000_000;
        crate::player::SHARED.playpos_ns.store(50 * S, Relaxed);
        for (interval, fwd, back) in [
            (SkipInterval::Seconds5, 55 * S, 45 * S),
            (SkipInterval::Seconds10, 60 * S, 40 * S),
            (SkipInterval::Seconds15, 65 * S, 35 * S),
            (SkipInterval::Seconds30, 80 * S, 20 * S),
            (SkipInterval::Seconds60, DUR - 3 * S, 0),
        ] {
            let _i = player_hud::SkipIntervalGuard::set(interval);
            for (sym, want) in [(SDLK_RIGHT, fwd), (SDLK_LEFT, back)] {
                let mut page = page_on_the_bar();
                let (handled, reqs) = key(&mut page, sym, Edge::Down, 1_000);
                assert_eq!(handled, Handled::Yes);
                assert!(seeks(reqs).is_empty(), "{interval:?}: the press commits nothing");
                assert_eq!(page.scrub.ns, want, "{interval:?} sym {sym}");
                assert_eq!(
                    want,
                    player_hud::scrub_clamp_target(50 * S + if sym == SDLK_RIGHT { 1 } else { -1 } * interval.ns(), DUR),
                    "{interval:?}: the expectation is the shared clamp of ±interval",
                );
            }
        }
    }

    /// **(b) A scrub taken while PAUSED leaves the film paused.**
    ///
    /// [`PlayerReq::SeekTo`] is the Chapters strip's request — seek and RESUME — and it is the
    /// wrong one for a scrub: the loop's arm for it calls `resume_if_paused`, so paused scrubbing
    /// started the film. The scrub commit's own request is [`PlayerReq::CommitSeek`], whose arm is
    /// `app::playback::commit_seek` — a seek-preroll override that decodes the landed frame
    /// without publishing a viewer Resume (`repause_at`, `resume_pend`, `TX::begin_paused_seek`,
    /// all three of them the loop's to hold).
    #[test]
    fn a_scrub_seek_taken_while_paused_holds_the_pause() {
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(true);
        let mut page = page_on_the_bar();

        key(&mut page, SDLK_RIGHT, Edge::Down, 1_000);
        let target = page.scrub.ns;
        key(&mut page, SDLK_RIGHT, Edge::Up, 1_020);
        let (_, reqs) = tick(&mut page, 1_020 + input::TAP_COMMIT_MS + 1);
        assert_eq!(
            seeks(reqs),
            vec![PlayerReq::CommitSeek(target)],
            "a scrub commit must be the request that HOLDS the pause, not the one that resumes",
        );
    }

    /// **A HELD direction runs the ramp and commits on the release** — and, when the release never
    /// arrives, on the `SCRUB_LOST_MS` net.
    ///
    /// This remote emits a held key as auto-repeat keydowns followed by ONE keyup, so a dropped
    /// keyup leaves `hold` armed with the preview slewing at up to `SCRUB_MAX` for as long as the
    /// page is up. The net was `app/run.rs`'s and phase 9 did not reproduce it; it is the screen's
    /// `Tick` now, beside the ramp it guards.
    #[test]
    fn a_held_direction_commits_on_release_and_on_the_lost_keyup_net() {
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(false);

        // …the release that does arrive.
        let mut page = page_on_the_bar();
        key(&mut page, SDLK_RIGHT, Edge::Down, 1_000);
        key(&mut page, SDLK_RIGHT, Edge::Repeat, 1_050);
        assert!(page.scrub.hold, "a hardware repeat engages the continuous scrub");
        tick(&mut page, 1_400); // the ramp travels
        let travelled = page.scrub.ns;
        assert!(travelled > DEFAULT_HOP, "the ramp advanced past the press's own hop");
        let (_, reqs) = key(&mut page, SDLK_RIGHT, Edge::Up, 1_420);
        // osd-features slice: `SeekTo`, the playing film being paused by the scrub (Pause playback
        // while scrubbing, on by default)
        assert_eq!(
            seeks(reqs),
            vec![PlayerReq::SeekTo(travelled)],
            "a travelled hold commits AT ONCE on release — no debounce, it is not a tap",
        );

        // …and the release that never does.
        let mut page = page_on_the_bar();
        key(&mut page, SDLK_RIGHT, Edge::Down, 1_000);
        key(&mut page, SDLK_RIGHT, Edge::Repeat, 1_050);
        let (_, reqs) = tick(&mut page, 1_050 + input::SCRUB_LOST_MS / 2);
        assert!(seeks(reqs).is_empty(), "inside the net's window the ramp just runs");
        let (_, reqs) = tick(&mut page, 1_050 + input::SCRUB_LOST_MS + 1);
        assert_eq!(seeks(reqs).len(), 1, "the repeats stopped without a keyup: commit and let go");
        assert_eq!(page.scrub.dir, 0, "…and the gesture is over, not slewing forever");
    }

    /// **Accelerate seek speed** (player-settings slice): on, a hold ramps toward `SCRUB_MAX`; off,
    /// the same hold travels at `SCRUB_BASE` throughout.
    #[test]
    fn a_hold_ramps_only_with_seek_acceleration_on() {
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(false);
        let _session = crate::catalog::session::TempSession::new("seek-acceleration");
        let travel = |accelerate: bool| {
            assert!(crate::catalog::session::ui_prefs::save(|p| p.seek_acceleration_off = !accelerate));
            let mut page = page_on_the_bar();
            key(&mut page, SDLK_RIGHT, Edge::Down, 1_000);
            key(&mut page, SDLK_RIGHT, Edge::Repeat, 1_050);
            let start = page.scrub.ns;
            for t in (1_100..=1_350).step_by(50) {
                key(&mut page, SDLK_RIGHT, Edge::Repeat, t);
                tick(&mut page, t);
            }
            page.scrub.ns - start
        };
        let (on, off) = (travel(true), travel(false));
        assert!((off - 3_000_000_000).abs() < 1_000_000, "300 ms at the base rate of 10 s per second: {off}");
        assert!(on > off + 1_000_000_000, "the ramp travels further: {on} vs {off}");
        assert_eq!(player_hud::scrub_speed(2.0, false), player_hud::SCRUB_BASE);
        assert_eq!(player_hud::scrub_speed(2.0, true), player_hud::SCRUB_BASE + player_hud::SCRUB_ACCEL * 2.0);
        assert_eq!(player_hud::scrub_speed(60.0, true), player_hud::SCRUB_MAX);
    }

    /// A key gesture SUPERSEDES a pointer one and throws its preview away rather than hopping from
    /// it — `key_scrub`'s own first act back when the flag was `app::input::Pointer::drag`. The
    /// pointer's release will never reach this gesture, so a preview left standing would be
    /// committed later by a debounce that knows nothing about where it came from.
    #[test]
    fn a_direction_press_during_a_drag_discards_the_drags_preview() {
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(false);
        let mut page = page_on_the_bar();

        let (mx, my) = on_the_bar(0.75);
        pointer(
            &mut page,
            InputKind::Click { x: mx, y: my, hit: Some(player_hud::ELEM_SCRUB) },
            1_000,
        );
        assert!(page.scrub.drag && page.scrub.ns > DUR / 2, "the fixture: a drag is under way");

        let (_, reqs) = key(&mut page, SDLK_RIGHT, Edge::Down, 1_100);
        assert!(seeks(reqs).is_empty());
        assert!(!page.scrub.drag, "the pointer no longer owns the gesture");
        assert_eq!(
            page.scrub.ns, DEFAULT_HOP,
            "…and the hop is seeded from the PLAYHEAD, not from the abandoned drag preview",
        );
    }

    /// **A click that lands on NO control toggles play/pause** — the `else` arm of the old pointer
    /// block, and the reason clicking the picture works at all: over full-screen video most of the
    /// frame is not a control. It is the one part of that block that was never about geometry, and
    /// the easiest to lose in a port that dispatches on a resolved element.
    #[test]
    fn a_click_on_the_picture_toggles_play_pause_but_not_over_a_failure() {
        use std::sync::atomic::Ordering::Relaxed;
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(false);
        let mut page = page_on_the_bar();

        let (handled, reqs) = pointer(
            &mut page,
            InputKind::Click { x: 960.0, y: 400.0, hit: None },
            1_000,
        );
        assert_eq!(handled, Handled::Yes);
        assert_eq!(reqs, vec![PlayerReq::Transport(None)]);

        // …and not while a failure owns the frame: there is nothing to toggle, and the read-out's
        // one drawn target is its own escape.
        let was = crate::player::SHARED.pb_state.load(Relaxed);
        crate::player::SHARED
            .pb_state
            .store(crate::player::PlaybackState::Error as u8, Relaxed);
        let mut page = page_on_the_bar();
        let (handled, reqs) = pointer(
            &mut page,
            InputKind::Click { x: 960.0, y: 400.0, hit: None },
            1_000,
        );
        assert_eq!(handled, Handled::Yes, "swallowed, as the old block's early return did");
        assert!(reqs.is_empty());
        crate::player::SHARED.pb_state.store(was, Relaxed);
    }

    /// **The failure read-out's own two escapes, as the page's first test rather than a ladder
    /// arm's height.**
    ///
    /// `key_player_failed` expressed this as PRECEDENCE — its guard sat above every other player
    /// arm in `app/run.rs`'s chain and `return`ed — and by the time phase 12 found it, it had
    /// grown a `!matches!(app.route, Route::Player)` term beside a `Route::Player` test, so it
    /// could never run at all: OK on a failed playback reached `key_ok`'s final `else` and asked
    /// the pipeline to toggle a film that was not playing. `PlayerScreen::handle_key` asks
    /// `transport_hidden` FIRST, which is the same precedence expressed as one condition.
    #[test]
    fn a_failed_playback_answers_only_its_two_drawn_escapes() {
        use std::sync::atomic::Ordering::Relaxed;
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(false);
        let was = crate::player::SHARED.pb_state.load(Relaxed);
        crate::player::SHARED
            .pb_state
            .store(crate::player::PlaybackState::Error as u8, Relaxed);

        // With no Plex request behind it nothing can be retried, so the row is only the way out
        // (`player::failure_actions`; the support facts are the footer, never a control); OK
        // performs the FOCUSED control — the first, Back.
        let mut page = page_on_the_bar();
        let (handled, reqs) = key(&mut page, SDLK_RETURN, Edge::Down, 1_000);
        assert_eq!(handled, Handled::Yes);
        assert_eq!(reqs, vec![PlayerReq::Exit], "no quality ladder, no retry, no Details card");
        assert!(!page.repair_alert.is_open());

        let mut page = page_on_the_bar();
        let (handled, reqs) = key_w(&mut page, 0, WCODE_BACK, Edge::Down, 1_000);
        assert_eq!(handled, Handled::Yes);
        assert_eq!(reqs, vec![PlayerReq::Exit], "…and BACK is the way out of it");

        let mut page = page_on_the_bar();
        let (handled, reqs) = key_w(&mut page, SDLK_RIGHT, 0, Edge::Down, 1_000);
        assert_eq!(handled, Handled::Yes, "RIGHT walks the read-out's row and is not acted on");
        assert!(reqs.is_empty());
        assert_eq!(page.scrub.ns, -1, "…and nothing that is not drawn was driven");

        // …but EXIT is the remote's own and ends the PROCESS, so it is not this screen's to
        // swallow: a failed playback would otherwise be the one screen an EXIT press cannot
        // leave (LG checklist item 38).
        let mut page = page_on_the_bar();
        let (handled, reqs) = key_w(&mut page, 0, WCODE_EXIT, Edge::Down, 1_000);
        assert_eq!(handled, Handled::No, "EXIT falls through to the loop's own arm");
        assert!(reqs.is_empty());

        crate::player::SHARED.pb_state.store(was, Relaxed);
    }

    /// **The failure table never offers more controls than the read-out's row has slots.** The
    /// table (`player::failure_actions`) is the player's and the row (`STATUS_ROW_MAX` slots, the
    /// `ELEM_FAILURE_BASE..ELEM_FAILURE_END` elements) is the UI's, so the one test that holds the
    /// two to each other lives where both can be named. Over every kind x every context, like the
    /// table's own property test.
    #[test]
    fn the_failure_table_never_outgrows_the_read_outs_row() {
        for (kind, cx, row) in crate::player::every_failure_row() {
            assert!(
                row.len() <= crate::ui::widgets::STATUS_ROW_MAX,
                "{kind:?} {cx:?}: {row:?}"
            );
        }
    }

    /// **(c) The scrubber's stop is a SEEK target, and a drag previews across it.**
    ///
    /// The pointer half of the same gesture. A click on the bar puts the preview under the
    /// pointer; a drag carries it (`§7.5`: a drag drives its control with no hover and no click);
    /// the button coming up — which reaches a screen as `Ok`/`Edge::Up`, the one release the
    /// dispatcher's `InputKind` has — commits it. Before this, the registered stop fell through to
    /// `key_ok`'s final `else` and TOGGLED PLAY/PAUSE, and `app.ptr.drag` had no producer left at
    /// all, so pointer scrubbing was gone.
    #[test]
    fn session_eight_click_coordinates_need_a_presented_hud_not_a_pointer_gate_override() {
        use crate::ui::hit::{HitMap, PointerKind};
        use crate::ui::screen::DrawFrame;
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(false);
        let was = crate::player::swap_state_for_test(crate::player::PlaybackState::Playing);
        let band = player_hud::scrub_hit_rect();
        for y in [band.y + 4.0, band.y + band.h - 4.0] {
            let mut page = page_on_the_bar();
            page.hud.dismissed = true;
            let mut map = HitMap::new();
            let cx = cx();
            let mut f = DrawFrame::new(&cx, crate::ui::Painter::root());
            page.record_stops(&mut f, false);
            map.fill(f.into_stops());
            map.swap();
            map.note_dpad();

            // All four ck events enter before another frame can paint. Motion reveals the HUD
            // state, but click still resolves against the LAST presented frame's empty hit map.
            pointer(&mut page, InputKind::Pointer { x: 1400.0, y, hit: None }, 1_000);
            assert!(!page.hud.dismissed && page.hud_up(TestHost::session(&cx), 1_000));
            let hit = map.resolve(Some(ENTRY), PointerKind::Click, 1400.0, y, None);
            assert!(hit.hit.is_none());
            let (_, reqs) = pointer(&mut page, InputKind::Click { x: 1400.0, y, hit: None }, 1_000);
            assert_eq!(reqs, vec![PlayerReq::Transport(None)], "a hidden scrubber is the picture's click");
            assert!(!page.scrub.drag);

            // A separate pm token lets a frame present the HUD before pd/ck. Register precisely
            // the stops the production draw uses, then keep D-pad hover suppression armed at the
            // SAME point: even with zero pointer travel, a click on a drawn control must work.
            let mut f = DrawFrame::new(&cx, crate::ui::Painter::root());
            page.record_stops(&mut f, true);
            map.fill(f.into_stops());
            map.swap();
            map.note_dpad();
            let hit = map.resolve(Some(ENTRY), PointerKind::Click, 1400.0, y, None);
            assert!(map.dpad_mode, "the hover gate remains armed");
            assert_eq!(hit.hit.map(|key| key.elem), Some(player_hud::ELEM_SCRUB));
            let (_, reqs) = pointer(&mut page,
                InputKind::Click { x: 1400.0, y, hit: hit.hit.map(|key| key.elem) }, 1_040);
            assert!(reqs.is_empty());
            assert!(page.scrub.drag);
            let previewed = page.scrub.ns;
            assert_eq!(seeks(key(&mut page, SDLK_RETURN, Edge::Up, 1_080).1),
                vec![PlayerReq::CommitSeek(previewed)]);
        }
        crate::player::restore_state_for_test(was);
    }

    #[test]
    fn a_click_on_the_scrubber_seeks_and_a_drag_previews_before_it() {
        let _g = nj_base::testlock::serial();
        let _f = Fixture::new(false);
        let mut page = page_on_the_bar();
        let tol = DUR / 1_000; // 100 ms: the band's own f32 arithmetic, not a behaviour

        let (mx, my) = on_the_bar(0.5);
        let (handled, reqs) = pointer(
            &mut page,
            InputKind::Click { x: mx, y: my, hit: Some(player_hud::ELEM_SCRUB) },
            1_000,
        );
        assert_eq!(handled, Handled::Yes);
        assert!(
            reqs.is_empty(),
            "a click on the bar is a SEEK, never the transport toggle",
        );
        assert!(
            (page.scrub.ns - DUR / 2).abs() < tol,
            "the preview lands where the pointer did (got {})",
            page.scrub.ns,
        );

        let (dx, dy) = on_the_bar(0.25);
        let (_, reqs) = pointer(
            &mut page,
            InputKind::Drag { x: dx, y: dy, hit: Some(player_hud::ELEM_SCRUB) },
            1_040,
        );
        assert!(reqs.is_empty(), "a drag PREVIEWS: it commits on release, not per motion");
        assert!(
            (page.scrub.ns - DUR / 4).abs() < tol,
            "…and the preview follows it (got {})",
            page.scrub.ns,
        );

        let previewed = page.scrub.ns;
        let (_, reqs) = key(&mut page, SDLK_RETURN, Edge::Up, 1_080);
        assert_eq!(
            seeks(reqs),
            vec![PlayerReq::CommitSeek(previewed)],
            "the button coming up commits exactly what the drag was showing",
        );
    }
}
#[cfg(test)]
mod repair_confirmation_tests {
    use super::*;
    use nj_machine::machine::{Host, InputEvent, InputOwner, MachineId, PressId, Source, Tick};
    struct TestHost;
    impl Host for TestHost {
        type Arg = crate::ui::fixture::FixtureArg;
        type Fx = AppFx;
        type Msg = crate::screens::registry::AppMsg;
        type Elem = u32;
        type Views<'a> = &'a crate::route::PlaybackSession;
        type Init = crate::ui::fixture::FixtureArg;
        type Memory = crate::screens::registry::PageMemory;
    }
    impl PlayerLike for TestHost {
        fn session<'a>(cx: &Cx<'a, Self>) -> &'a crate::route::PlaybackSession { cx.views }
    }
    thread_local! {
        static TEST_METADATA: std::cell::UnsafeCell<crate::stores::metadata::MetadataStore> =
            std::cell::UnsafeCell::new(crate::stores::metadata::MetadataStore::default());
    }
    fn test_store() -> &'static mut crate::stores::metadata::MetadataStore {
        TEST_METADATA.with(|cell| unsafe { &mut *cell.get() })
    }
    impl crate::screens::registry::MetadataLike for TestHost {
        fn metadata<'a>(_cx: &Cx<'a, Self>) -> crate::metadata::MetadataView<'a> {
            test_store().view()
        }
    }
    fn context(ps: &crate::route::PlaybackSession, elem: Option<u32>) -> Cx<'_, TestHost> {
        let mut cx = Cx { views: ps, tick: Tick::default(), measure: &crate::ui::fixture::FixtureMeasure,
            focus: Default::default(), press: Default::default(), owner: InputOwner::Entry(EntryId(1)) };
        cx.focus.current = elem.map(|elem| FocusKey { entry: EntryId(1), elem });
        cx
    }
    fn deliver(page: &mut PlayerScreen, ps: &crate::route::PlaybackSession, elem: Option<u32>, ev: ScreenEvent<TestHost>) -> Vec<PlayerReq> {
        let mut out = Vec::new();
        let mut present = nj_machine::present::Present::new();
        page.step(&ev, &context(ps, elem), &mut Effects::new(&mut out, MachineId::Instance(InstanceId(1)), &mut present));
        for effect in &out {
            if let Fx::Deliver(MachineId::Instance(id), _) = &effect.fx {
                assert_eq!(*id, InstanceId(1), "focus requests must address this screen instance");
            }
        }
        out.into_iter().filter_map(|e| match e.fx { Fx::App(AppFx::Player(req)) => Some(req), _ => None }).collect()
    }
    fn key_event(sym: u32, wcode: u32) -> ScreenEvent<TestHost> {
        ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: nj_machine::machine::Key::Other, sym, wcode, edge: Edge::Down, at_edge: false }, at: Tick::default(), source: Source::Sdl })
    }
    fn blocked() -> crate::route::PlaybackSession {
        let mut ps = crate::route::PlaybackSession::IDLE;
        ps.jail_load_blocked = true;
        ps
    }
    #[test]
    #[cfg(feature = "devtriggers")]
    fn jail_fixture_keeps_repair_open_through_the_screen_tick() {
        let _g = nj_base::testlock::serial();
        struct Trigger(std::path::PathBuf, Option<Vec<u8>>);
        impl Drop for Trigger {
            fn drop(&mut self) {
                if let Some(bytes) = &self.1 { std::fs::write(&self.0, bytes).unwrap(); }
                else { std::fs::remove_file(&self.0).unwrap(); }
            }
        }
        let path = nj_base::paths::in_runtime_dir("nativejelly-failtest");
        let previous = match std::fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => panic!("cannot read the prior fixture: {e}"),
        };
        let _trigger = Trigger(path.clone(), previous);
        std::fs::write(&path, "jail").unwrap();
        let mut ps = crate::route::PlaybackSession::IDLE;
        crate::route::reset_player_control_for_test(&ps);
        let hardware_verdict = nj_platform::tv::sandbox::blocks_native_video();
        crate::player::failure_fixture(&mut ps);
        let mut page = PlayerScreen::new(EntryId(1));
        assert!(deliver(&mut page, &ps, None, key_event(consts::SDLK_RETURN, 0)).is_empty());
        assert!(page.repair_alert.is_open(), "fixture must offer the real confirmation");
        assert!(deliver(&mut page, &ps, Some(REPAIR_CANCEL), ScreenEvent::Tick(Tick { ms: 16, dt_us: 16_000 })).is_empty());
        assert!(page.repair_alert.is_open(), "Tick must not retire the jail fixture confirmation");
        assert!(ps.jail_load_blocked);
        assert_eq!(nj_platform::tv::sandbox::blocks_native_video(), hardware_verdict, "the fixture must not alter the cached hardware verdict");
        ps.jail_load_blocked = false;
        deliver(&mut page, &ps, None, ScreenEvent::Tick(Tick { ms: 32, dt_us: 16_000 }));
        assert!(!page.repair_alert.is_open(), "retiring the session still closes its confirmation");
        std::fs::write(&path, "tv").unwrap();
        crate::player::failure_fixture(&mut ps);
        assert!(!ps.jail_load_blocked, "other failure fixtures must not claim a jail refusal");
    }

    /// playback-look slice: Confirm before exiting player. BACK and STOP ask instead of leaving,
    /// the question asks once (BACK on it cancels and leaves nothing behind), its Exit answer
    /// leaves, and switched off (the default) BACK leaves at once.
    #[test]
    fn confirm_before_exiting_asks_once_and_back_on_the_question_cancels() {
        let _g = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("confirm-exit");
        let ps = crate::route::PlaybackSession::IDLE;
        assert_eq!(deliver(&mut PlayerScreen::new(EntryId(1)), &ps, None, key_event(0, consts::WCODE_BACK)), vec![PlayerReq::Exit],
            "off by default: BACK leaves");
        assert!(crate::catalog::session::ui_prefs::save(|p| p.confirm_exit_player = true));
        let mut page = PlayerScreen::new(EntryId(1));
        assert!(deliver(&mut page, &ps, None, key_event(0, consts::WCODE_BACK)).is_empty(), "BACK asks rather than leaving");
        assert!(page.exit_prompt.is_open());
        assert!(deliver(&mut page, &ps, None, key_event(0, consts::WCODE_BACK)).is_empty(), "a second press asks nothing more");
        for ms in [16, 32] {
            deliver(&mut page, &ps, Some(EXIT_CANCEL), ScreenEvent::Tick(Tick { ms, dt_us: 16_000 }));
        }
        let cx = context(&ps, Some(EXIT_CANCEL));
        let from = Placed { rect: Rect::FULL, rest_rect: Rect::FULL, clip: Rect::FULL, index: None };
        assert_eq!(Focusable::<TestHost>::seat(&page, GROUP_EXIT, from, &cx).elem, EXIT_CANCEL, "Cancel is the default");
        let mut groups = Vec::new();
        Focusable::<TestHost>::groups(&page, &cx, &mut groups);
        assert_eq!(groups.iter().map(|g| g.id).collect::<Vec<_>>(), [GROUP_EXIT], "the answers are the page's only stops");
        // the input machine's own BACK, the key the question reads
        let back = ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: nj_machine::machine::Key::Back, sym: 0,
            wcode: consts::WCODE_BACK, edge: Edge::Down, at_edge: false }, at: Tick::default(), source: Source::Sdl });
        assert!(deliver(&mut page, &ps, Some(EXIT_CANCEL), back).is_empty());
        assert!(!page.exit_prompt.is_open(), "BACK on the question cancels it");
        let mut page = PlayerScreen::new(EntryId(1));
        assert!(deliver(&mut page, &ps, None, key_event(0, consts::WCODE_STOP)).is_empty(), "STOP asks too");
        assert_eq!(deliver(&mut page, &ps, Some(EXIT_CONFIRM), ScreenEvent::PressCommit(PressId(1))), vec![PlayerReq::Exit]);
        assert!(deliver(&mut page, &ps, Some(EXIT_CONFIRM), ScreenEvent::PressCommit(PressId(1))).is_empty(), "answered once");
    }

    #[test]
    fn repair_requires_second_explicit_answer_and_cancel_is_the_default() {
        let _g = nj_base::testlock::serial();
        let ps = blocked();
        crate::route::reset_player_control_for_test(&ps);
        let mut page = PlayerScreen::new(EntryId(1));
        assert!(deliver(&mut page, &ps, None, key_event(consts::SDLK_RETURN, 0)).is_empty());
        assert!(page.repair_alert.is_open());
        assert_eq!(page.repair_alert.choice(), crate::ui::decision_alert::Choice::Cancel);
        let cx = context(&ps, Some(REPAIR_CANCEL));
        let from = Placed { rect: Rect::FULL, rest_rect: Rect::FULL, clip: Rect::FULL, index: None };
        assert_eq!(Focusable::<TestHost>::seat(&page, GROUP_REPAIR, from, &cx).elem, REPAIR_CANCEL);
        assert!(matches!(Focusable::<TestHost>::neighbour(&page, FocusKey { entry: EntryId(1), elem: REPAIR_CANCEL }, Dir::Right, &cx), Step::Move(FocusKey { elem: REPAIR_CONFIRM, .. })));
        let req = deliver(&mut page, &ps, Some(REPAIR_CONFIRM), ScreenEvent::PressCommit(PressId(1)));
        assert_eq!(req, vec![PlayerReq::RepairSandbox]);
        assert!(deliver(&mut page, &ps, Some(REPAIR_CONFIRM), ScreenEvent::PressCommit(PressId(1))).is_empty());
        page.repair_alert.close();
    }
    #[test]
    fn back_then_stale_commit_and_underlying_click_cannot_repair_or_reopen() {
        let _g = nj_base::testlock::serial();
        let ps = blocked();
        crate::route::reset_player_control_for_test(&ps);
        let mut page = PlayerScreen::new(EntryId(1));
        deliver(&mut page, &ps, None, key_event(consts::SDLK_RETURN, 0));
        assert!(deliver(&mut page, &ps, Some(REPAIR_CONFIRM), key_event(0, consts::WCODE_BACK)).is_empty());
        assert!(!page.repair_alert.is_open());
        assert!(deliver(&mut page, &ps, Some(REPAIR_CONFIRM), ScreenEvent::PressCommit(PressId(1))).is_empty());
        assert!(deliver(&mut page, &ps, None, ScreenEvent::Activate(player_hud::ELEM_FAILURE_BASE)).is_empty());
        assert!(!page.repair_alert.is_open());
        page.repair_alert.close();
    }
    /// Moved up from `player::machine`'s tests: it builds a replacement `PlayerScreen`, and
    /// `player` may not name `screens`. The attempt is the `Player` machine's, not the screen's.
    #[test]
    fn repair_survives_screen_and_session_recreation_and_rejects_stale_completions() {
        use nj_platform::tv::sandbox::{Failure, State};
        let mut player = crate::player::machine::Player::new();
        let token = player.repair.begin(true).unwrap();
        assert!(!player.repair.complete(token + 1, Ok(())));
        player.session = crate::route::PlaybackSession::IDLE;
        let _replacement = PlayerScreen::new(EntryId(9));
        assert_eq!(player.repair.state(), State::Running);
        assert_eq!(player.repair.begin(true), None);
        assert!(player.repair.complete(token, Err(Failure::Timeout)));
        assert!(!player.repair.complete(token, Ok(())));
        assert_eq!(player.repair.state(), State::Failed(Failure::Timeout));
        assert_eq!(player.repair.begin(true), None);
    }
    #[test]
    fn accepted_attempt_hides_forward_action_after_screen_recreation() {
        let _g = nj_base::testlock::serial();
        for state in [nj_platform::tv::sandbox::State::Running, nj_platform::tv::sandbox::State::Repaired, nj_platform::tv::sandbox::State::Failed(nj_platform::tv::sandbox::Failure::Timeout)] {
            let mut ps = blocked(); ps.repair_status = state;
            crate::route::reset_player_control_for_test(&ps);
            let row = crate::appkit::player_hud::FailureReadout::now(&ps).actions().to_vec();
            assert!(!row.contains(&crate::player::FailureAction::Repair), "{state:?}: {row:?}");
            let mut page = PlayerScreen::new(EntryId(1));
            // OK performs the row's first control, which is no longer the repair question: with
            // Repair gone the row is only Back
            assert_eq!(deliver(&mut page, &ps, None, key_event(consts::SDLK_RETURN, 0)), vec![PlayerReq::Exit]);
            assert!(!page.repair_alert.is_open());
        }
    }
}
