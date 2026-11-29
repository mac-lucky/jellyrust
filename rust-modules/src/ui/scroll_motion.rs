//! **Litefin's scroll settings as scroll motion** (performance-fixed slice,
//! `docs/litefin-settings.md` 9): Vertical and Horizontal Scroll Animation, Scroll Smoothing and
//! Scroll Physics Engine, applied where JellyRust scrolls with a spring: Home's rows and the Library
//! grid ([`Axis::Vertical`]), and every shelf (`card_row`, [`Axis::Horizontal`]). The application
//! publishes the viewer's choice once a frame ([`publish`]); each of those scrolls steps through
//! [`step`]. At the defaults that is `Spring::step` at the caller's own stiffness, bit for bit.
//!
//! - **Animation**: Litefin's `current`, `native` and `gpu` are three ways a browser animates one
//!   scroll; this app has one, so the only other value is Instant, which jumps.
//! - **Pace** (Scroll Smoothing): the caller's stiffness is the Smooth rung. Fast and Slower scale
//!   its duration budget by Litefin's TV durations (vertical 180 / 240 / 340 ms, horizontal
//!   110 / 160 / 220 ms); Instant jumps on both axes. The budget of the Smooth rung is Litefin's
//!   spring relation `omega = 5 / budget` solved for the caller's `omega = sqrt(k)`.
//! - **Curve** (Scroll Physics Engine), each within that budget and each keeping its whole state in
//!   the spring's `pos` and `vel`, so no screen's recorded motion gains a field:
//!   Spring, the critically damped spring; Easing, a quadratic ease-out that lands exactly at the
//!   budget (the hop is recovered from the distance left and the velocity, and a longer retarget
//!   starts a fresh curve from where the scroll is); Chase, an exponential follow (tau = budget /
//!   3.2); Rail, a constant speed (twice the hop over the budget) that slows over the hop's last
//!   35%; Fling, a velocity that ramps toward the follow speed (45 ms) and is braked so it stops on
//!   the target. Litefin's constants (`SpringPhysics.js`), copied as measurements.
//!
//! - **Reach** (Reduce Motion (Large Scrolls), home-layouts slice): a scroll whose target is more
//!   than [`LARGE_SCROLL`] of the screen away along its axis jumps there, whatever the curve; a
//!   shorter one moves as above (Litefin's `LARGE_SCROLL_SNAP_FRACTION`, which Litefin applies to
//!   its page scrolls; here every scroll this module steps and the detail page's, [`snaps`]). The
//!   distance is measured from the destination still in flight ([`in_flight`]), as Litefin's
//!   `activeTarget`, so quick hops that each fall short of it glide however far the scroll lags.
//!
//! The non-spring curves report to the present gate through `idle::note_spring` while they move
//! and land bit-exact through `Spring::jump` (one discrete damage), so a scroll at rest is quiet.
//! Their arithmetic is IEEE plus `nj_machine::motion::exp`, the replayable `exp`.
use std::cell::Cell;

use super::Spring;

/// Which scroll a step moves: the axis picks the Animation row and the pace's durations.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Axis {
    Vertical,
    Horizontal,
}

/// Scroll Smoothing (Duration).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Pace {
    Instant,
    Fast,
    #[default]
    Smooth,
    Slower,
}

/// Scroll Physics Engine.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Curve {
    Easing,
    #[default]
    Spring,
    Chase,
    Rail,
    Fling,
}

/// The viewer's scroll settings. The default is every build before the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ScrollMotion {
    pub(crate) vertical_instant: bool,
    pub(crate) horizontal_instant: bool,
    pub(crate) pace: Pace,
    pub(crate) curve: Curve,
    /// home-layouts slice: Reduce Motion (Large Scrolls).
    pub(crate) snap_large: bool,
}

thread_local! {
    static MOTION: Cell<ScrollMotion> = Cell::new(ScrollMotion::default());
}

/// Wear `m` for every scroll this thread steps after it; `true` when it changed.
pub(crate) fn publish(m: ScrollMotion) -> bool {
    MOTION.with(|c| c.replace(m)) != m
}

/// The settings this thread's scrolls step with.
pub(crate) fn current() -> ScrollMotion {
    MOTION.with(Cell::get)
}

/// Step `s` toward `target` on `axis` with the published settings; `k` is the caller's stiffness.
/// `heading` is the target the caller last stepped `s` toward, and becomes `target`: Reduce Motion
/// (Large Scrolls) measures the scroll from it ([`in_flight`]).
pub(crate) fn step(axis: Axis, s: &mut Spring, heading: &mut f32, target: f32, k: f32, dt: f32) {
    let m = current();
    let from = in_flight(s, std::mem::replace(heading, target));
    if m.reaches_past(axis, from, target) {
        s.jump(target);
    } else {
        m.step(axis, s, target, k, dt);
    }
}

/// home-layouts slice: where Reduce Motion (Large Scrolls) measures a scroll of `s` from:
/// `heading`, the target it was last stepped toward, while it still moves (Litefin's destination
/// in flight, `activeTarget`), else where it is (a scroll at rest, or one a jump put somewhere).
pub(crate) fn in_flight(s: &Spring, heading: f32) -> f32 {
    if s.vel != 0.0 { heading } else { s.pos }
}

/// home-layouts slice: Reduce Motion (Large Scrolls) jumps a scroll farther than this share of the
/// screen along its axis (Litefin's `LARGE_SCROLL_SNAP_FRACTION`, of the viewport's height).
pub(crate) const LARGE_SCROLL: f32 = 0.45;

/// Whether the published settings jump a scroll on `axis` from `from` to `target` rather than move
/// it: Reduce Motion (Large Scrolls) on and the distance past [`LARGE_SCROLL`] of the screen. For a
/// scroll that steps its own spring (the detail page, from [`in_flight`]; Home's dive, from where
/// it is, as Litefin's hero path measures).
pub(crate) fn snaps(axis: Axis, from: f32, target: f32) -> bool {
    current().reaches_past(axis, from, target)
}

/// Litefin's spring relation: `omega = SPRING_FACTOR / budget`.
const SPRING_FACTOR: f32 = 5.0;
/// Chase and Fling: `tau = budget / TAU_FACTOR`.
const TAU_FACTOR: f32 = 3.2;
/// Rail slows over this share of the hop.
const RAIL_ZONE: f32 = 0.35;
/// Fling: how fast its velocity follows the speed it wants, in seconds.
const FLING_RAMP: f32 = 0.045;
/// Fling's braking, px/s^2 (Litefin's 0.04 px/ms^2): the speed is held to what stops in the
/// distance left.
const FLING_BRAKE: f32 = 40_000.0;
/// No curve moves faster than this, px/s (Litefin's 7 px/ms).
const SPEED_CEILING: f32 = 7_000.0;
/// A curve this close to its target, and this slow, lands on it (Litefin's 0.5 px settle).
const LAND_PX: f32 = 0.5;

impl Pace {
    /// This rung's duration over the Smooth rung's on `axis`.
    fn ratio(self, axis: Axis) -> f32 {
        let (fast, smooth, slower) = match axis {
            Axis::Vertical => (180.0, 240.0, 340.0),
            Axis::Horizontal => (110.0, 160.0, 220.0),
        };
        match self {
            Self::Instant => 0.0,
            Self::Fast => fast / smooth,
            Self::Smooth => 1.0,
            Self::Slower => slower / smooth,
        }
    }
}

impl ScrollMotion {
    fn instant(self, axis: Axis) -> bool {
        self.pace == Pace::Instant
            || match axis {
                Axis::Vertical => self.vertical_instant,
                Axis::Horizontal => self.horizontal_instant,
            }
    }

    /// home-layouts slice: Reduce Motion (Large Scrolls) is on and `from` is more than
    /// [`LARGE_SCROLL`] of the screen from `target` along `axis`.
    fn reaches_past(self, axis: Axis, from: f32, target: f32) -> bool {
        let screen = match axis {
            Axis::Vertical => super::consts::SCR_H,
            Axis::Horizontal => super::consts::SCR_W,
        };
        self.snap_large && (target - from).abs() > LARGE_SCROLL * screen
    }

    /// Step `s` toward `target` on `axis`; `k` is the caller's own stiffness, the Smooth rung.
    pub(crate) fn step(self, axis: Axis, s: &mut Spring, target: f32, k: f32, dt: f32) {
        if self.instant(axis) {
            s.jump(target);
            return;
        }
        let ratio = self.pace.ratio(axis);
        if self.curve == Curve::Spring {
            // the Smooth rung is the caller's spring itself, so the default is today's motion
            let k = if self.pace == Pace::Smooth { k } else { k / (ratio * ratio) };
            s.step(target, k, dt);
            return;
        }
        if dt <= 0.0 {
            return;
        }
        let budget = SPRING_FACTOR / k.sqrt() * ratio;
        let (x, v) = (s.pos, s.vel);
        let d = target - x;
        let (r, dir) = (d.abs(), if d < 0.0 { -1.0 } else { 1.0 });
        let along = (v * dir).max(0.0);
        let (nx, nv) = match self.curve {
            Curve::Easing => ease(x, along, r, dir, budget, dt),
            Curve::Chase => {
                let nx = x + d * (1.0 - nj_machine::motion::exp(-dt * TAU_FACTOR / budget));
                (nx, (nx - x) / dt)
            }
            Curve::Rail => {
                let speed = along.max(2.0 * r / budget).min(SPEED_CEILING);
                // the zone is RAIL_ZONE of a hop of `speed * budget / 2`
                let zone = RAIL_ZONE * budget / 2.0;
                let speed = if r > zone * speed { speed } else { r / zone };
                if speed * dt >= r { (target, 0.0) } else { (x + dir * speed * dt, dir * speed) }
            }
            Curve::Fling => {
                let want = (r * TAU_FACTOR / budget).min((2.0 * FLING_BRAKE * r).sqrt()).min(SPEED_CEILING);
                let nv = (v + (dir * want - v) * (1.0 - nj_machine::motion::exp(-dt / FLING_RAMP)))
                    .clamp(-SPEED_CEILING, SPEED_CEILING);
                if nv * dt * dir >= r { (target, 0.0) } else { (x + nv * dt, nv) }
            }
            Curve::Spring => unreachable!("stepped above"),
        };
        if (target - nx).abs() <= LAND_PX && (nv * dt).abs() <= LAND_PX {
            s.jump(target);
        } else {
            s.pos = nx;
            s.vel = nv;
            nj_machine::idle::note_spring(nx, target, nv);
        }
    }
}

/// The quadratic ease-out's next step: `r = hop * w^2` and `v = 2 * hop * w / budget`, `w` the
/// share of the budget left, so the hop is `v^2 budget^2 / 4r`; a scroll that is not moving toward
/// the target, or whose target moved further than its curve reaches, starts a fresh hop of `r`.
fn ease(x: f32, along: f32, r: f32, dir: f32, budget: f32, dt: f32) -> (f32, f32) {
    let target = x + dir * r;
    if r == 0.0 {
        return (target, 0.0);
    }
    let half = along * budget / 2.0;
    let hop = half * half / r;
    let hop = if hop.is_finite() { hop.max(r) } else { r };
    let left = (r / hop).sqrt() - dt / budget;
    if left <= 0.0 {
        return (target, 0.0);
    }
    (target - dir * hop * left * left, dir * 2.0 * hop * left / budget)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::ui::consts::K_SCROLL;

    const DT: f32 = 1.0 / 60.0;

    /// While held, this thread's scrolls step with the motion it was made with; the default comes
    /// back when it drops.
    pub(crate) struct Wearing;
    pub(crate) fn wear(m: ScrollMotion) -> Wearing {
        publish(m);
        Wearing
    }
    impl Drop for Wearing {
        fn drop(&mut self) {
            publish(ScrollMotion::default());
        }
    }

    /// Does `m` jump the scroll on `axis`?
    pub(crate) fn jumps(m: ScrollMotion, axis: Axis) -> bool {
        m.instant(axis)
    }

    /// Every non-default value, one at a time (the curves also at the Slower pace).
    pub(crate) fn variants() -> Vec<(&'static str, ScrollMotion)> {
        let d = ScrollMotion::default();
        let mut out = vec![("vertical instant", ScrollMotion { vertical_instant: true, ..d }),
            ("horizontal instant", ScrollMotion { horizontal_instant: true, ..d })];
        for (name, pace) in [("instant", Pace::Instant), ("fast", Pace::Fast), ("slower", Pace::Slower)] {
            out.push((name, ScrollMotion { pace, ..d }));
        }
        for (name, curve) in [("easing", Curve::Easing), ("chase", Curve::Chase), ("rail", Curve::Rail), ("fling", Curve::Fling)] {
            out.push((name, ScrollMotion { curve, ..d }));
            out.push((name, ScrollMotion { curve, pace: Pace::Slower, ..d }));
        }
        out
    }

    /// Frames until `m` brings a spring from 0 to `to` and leaves it exactly there, at most `cap`.
    fn frames_to_land(m: ScrollMotion, axis: Axis, to: f32, cap: usize) -> Option<usize> {
        let mut s = Spring::at(0.0);
        (1..=cap).find(|_| {
            m.step(axis, &mut s, to, K_SCROLL, DT);
            s.pos == to && s.vel == 0.0
        })
    }

    /// The default is the caller's spring, bit for bit, on both axes.
    #[test]
    fn the_default_is_the_spring_every_scroll_stepped_before() {
        for axis in [Axis::Vertical, Axis::Horizontal] {
            let (mut a, mut b) = (Spring::at(0.0), Spring::at(0.0));
            for i in 0..90 {
                let target = if i < 30 { 480.0 } else { 960.0 };
                ScrollMotion::default().step(axis, &mut a, target, K_SCROLL, DT);
                b.step(target, K_SCROLL, DT);
                assert_eq!((a.pos.to_bits(), a.vel.to_bits()), (b.pos.to_bits(), b.vel.to_bits()), "{axis:?} frame {i}");
            }
        }
    }

    /// Instant lands in one frame, raising one discrete damage and nothing once it is there; an
    /// Animation row's Instant holds only its own axis.
    #[test]
    fn instant_lands_in_one_frame_and_then_is_quiet() {
        let _g = nj_base::testlock::serial();
        nj_machine::idle::reset_for_test();
        let d = ScrollMotion::default();
        for (m, axis) in [(ScrollMotion { pace: Pace::Instant, ..d }, Axis::Vertical), (ScrollMotion { pace: Pace::Instant, ..d }, Axis::Horizontal),
            (ScrollMotion { vertical_instant: true, ..d }, Axis::Vertical), (ScrollMotion { horizontal_instant: true, ..d }, Axis::Horizontal)] {
            let mut s = Spring::at(0.0);
            nj_machine::idle::take_local_damage();
            let (_, moved) = nj_machine::idle::scoped_motion(|| m.step(axis, &mut s, 480.0, K_SCROLL, DT));
            assert_eq!((s.pos, s.vel, moved), (480.0, 0.0, false), "{m:?} {axis:?}");
            assert_eq!(nj_machine::idle::take_local_damage(), 1, "the jump is one repaint");
            m.step(axis, &mut s, 480.0, K_SCROLL, DT);
            assert_eq!(nj_machine::idle::take_local_damage(), 0, "and a scroll at rest asks for none");
        }
        assert_eq!(frames_to_land(ScrollMotion { vertical_instant: true, ..d }, Axis::Horizontal, 480.0, 1), None,
            "the vertical row does not reach the shelves");
    }

    /// **The animator obligation** (`ui/CLAUDE.md`): every curve at every pace reports while it moves,
    /// reaches its target exactly, and is quiet at rest; none overshoots.
    #[test]
    fn every_curve_reaches_its_target_reports_while_moving_and_rests_quiet() {
        let _g = nj_base::testlock::serial();
        nj_machine::idle::reset_for_test();
        for curve in [Curve::Easing, Curve::Spring, Curve::Chase, Curve::Rail, Curve::Fling] {
            for pace in [Pace::Fast, Pace::Smooth, Pace::Slower] {
                for axis in [Axis::Vertical, Axis::Horizontal] {
                    let m = ScrollMotion { curve, pace, ..Default::default() };
                    let mut s = Spring::at(0.0);
                    let (_, moved) = nj_machine::idle::scoped_motion(|| m.step(axis, &mut s, 600.0, K_SCROLL, DT));
                    assert!(moved && s.pos > 0.0, "{m:?} {axis:?}: the first frame moves and says so");
                    let mut frames = 1;
                    while s.pos != 600.0 && frames < 600 {
                        m.step(axis, &mut s, 600.0, K_SCROLL, DT);
                        assert!(s.pos <= 600.0, "{m:?} {axis:?}: no overshoot ({})", s.pos);
                        frames += 1;
                    }
                    if curve == Curve::Spring {
                        // the spring settles under the gate's threshold rather than landing
                        for _ in 0..600 { m.step(axis, &mut s, 600.0, K_SCROLL, DT); }
                        assert!((s.pos - 600.0).abs() < 0.25, "{m:?} {axis:?}");
                    } else {
                        assert_eq!((s.pos, s.vel), (600.0, 0.0), "{m:?} {axis:?}: lands exactly");
                    }
                    nj_machine::idle::take_local_damage();
                    let (_, still) = nj_machine::idle::scoped_motion(|| m.step(axis, &mut s, 600.0, K_SCROLL, DT));
                    assert!(!still, "{m:?} {axis:?}: quiet at rest");
                    assert_eq!(nj_machine::idle::take_local_damage(), 0, "{m:?} {axis:?}: no repaint at rest");
                }
            }
        }
    }

    /// The pace orders every curve: Fast lands before Smooth, Smooth before Slower; Easing lands at
    /// its budget, within a frame.
    #[test]
    fn the_pace_orders_the_landing_and_easing_keeps_its_budget() {
        let _g = nj_base::testlock::serial();
        for curve in [Curve::Easing, Curve::Chase, Curve::Rail, Curve::Fling] {
            let land = |pace| frames_to_land(ScrollMotion { curve, pace, ..Default::default() }, Axis::Vertical, 600.0, 600).unwrap();
            let (fast, smooth, slower) = (land(Pace::Fast), land(Pace::Smooth), land(Pace::Slower));
            assert!(fast <= smooth && smooth < slower, "{curve:?}: {fast} {smooth} {slower}");
        }
        let budget = SPRING_FACTOR / K_SCROLL.sqrt();
        let easing = frames_to_land(ScrollMotion { curve: Curve::Easing, ..Default::default() }, Axis::Vertical, 600.0, 600).unwrap();
        assert!((easing as f32 - budget / DT).abs() <= 1.0, "{easing} frames for a {budget} s budget");
    }

    /// A held key: the target walks on every few frames. Every curve follows it, the new ones never
    /// pass it, and each lands on the last one.
    #[test]
    fn a_moving_target_is_followed_and_landed_on() {
        let _g = nj_base::testlock::serial();
        for curve in [Curve::Easing, Curve::Spring, Curve::Chase, Curve::Rail, Curve::Fling] {
            let m = ScrollMotion { curve, ..Default::default() };
            let mut s = Spring::at(0.0);
            for f in 0..120 {
                let target = 480.0 * (1 + (f / 8).min(9)) as f32;
                m.step(Axis::Vertical, &mut s, target, K_SCROLL, DT);
                assert!(curve == Curve::Spring || s.pos <= target + 1e-3, "{curve:?} frame {f}: {} past {target}", s.pos);
            }
            for _ in 0..600 { m.step(Axis::Vertical, &mut s, 4800.0, K_SCROLL, DT); }
            assert!((s.pos - 4800.0).abs() < 0.25, "{curve:?}: {}", s.pos);
        }
    }

    /// Publishing says when the settings changed, and the scrolls then step with them.
    #[test]
    fn publishing_reports_a_change() {
        let m = ScrollMotion { curve: Curve::Rail, ..Default::default() };
        assert!(publish(m));
        assert!(!publish(m));
        assert_eq!(current(), m);
        assert!(publish(ScrollMotion::default()));
        assert!(variants().iter().all(|(_, v)| *v != ScrollMotion::default()));
    }

    /// home-layouts slice: with Reduce Motion (Large Scrolls) a scroll past Litefin's 45% of the
    /// screen along its axis lands in one frame, with one repaint and nothing after; a shorter one
    /// glides on whatever curve is worn; switched off, the far scroll glides as every build did.
    #[test]
    fn reduce_motion_jumps_a_large_scroll_and_glides_a_short_one() {
        use crate::ui::consts::{SCR_H, SCR_W};
        let _g = nj_base::testlock::serial();
        nj_machine::idle::reset_for_test();
        for curve in [Curve::Spring, Curve::Easing] {
            let _m = wear(ScrollMotion { snap_large: true, curve, ..Default::default() });
            for (axis, screen) in [(Axis::Vertical, SCR_H), (Axis::Horizontal, SCR_W)] {
                let (far, near) = (LARGE_SCROLL * screen + 1.0, LARGE_SCROLL * screen - 1.0);
                let (mut s, mut heading) = (Spring::at(0.0), 0.0);
                nj_machine::idle::take_local_damage();
                step(axis, &mut s, &mut heading, far, K_SCROLL, DT);
                assert_eq!((s.pos, s.vel, heading), (far, 0.0, far), "{curve:?} {axis:?}: the far scroll jumps");
                assert_eq!(nj_machine::idle::take_local_damage(), 1, "the jump is one repaint");
                step(axis, &mut s, &mut heading, far, K_SCROLL, DT);
                assert_eq!(nj_machine::idle::take_local_damage(), 0, "and a scroll at rest asks for none");
                let (mut s, mut heading) = (Spring::at(0.0), 0.0);
                let (_, moved) = nj_machine::idle::scoped_motion(|| step(axis, &mut s, &mut heading, near, K_SCROLL, DT));
                assert!(moved && s.pos > 0.0 && s.pos < near, "{curve:?} {axis:?}: the short scroll glides ({})", s.pos);
                for _ in 0..600 { step(axis, &mut s, &mut heading, near, K_SCROLL, DT); }
                assert!((s.pos - near).abs() < 0.25, "{curve:?} {axis:?}: and arrives ({})", s.pos);
                let mut s = Spring::at(0.0);
                ScrollMotion { curve, ..Default::default() }.step(axis, &mut s, far, K_SCROLL, DT);
                assert!(s.pos < far, "{curve:?} {axis:?}: off, the far scroll glides");
            }
        }
        let _m = wear(ScrollMotion { snap_large: true, ..Default::default() });
        assert!(snaps(Axis::Vertical, 0.0, SCR_H) && !snaps(Axis::Vertical, 0.0, 100.0), "the detail page's door");
        drop(_m);
        assert!(!snaps(Axis::Vertical, 0.0, SCR_H), "off by default");
    }

    /// home-layouts slice: a retarget mid-glide is measured from the destination in flight, as
    /// Litefin's `activeTarget`: two quick hops each short of the threshold glide, however far the
    /// scroll has fallen behind the second; a hop that is itself long still jumps, and a scroll a
    /// jump put somewhere is measured from there.
    #[test]
    fn a_retarget_is_measured_from_the_destination_in_flight() {
        use crate::ui::consts::SCR_H;
        let _g = nj_base::testlock::serial();
        let _m = wear(ScrollMotion { snap_large: true, ..Default::default() });
        let hop = LARGE_SCROLL * SCR_H - 40.0;
        let (mut s, mut heading) = (Spring::at(0.0), 0.0);
        step(Axis::Vertical, &mut s, &mut heading, hop, K_SCROLL, DT);
        assert!(s.pos < hop, "the first hop glides ({})", s.pos);
        step(Axis::Vertical, &mut s, &mut heading, 2.0 * hop, K_SCROLL, DT);
        assert!(2.0 * hop - s.pos > LARGE_SCROLL * SCR_H, "premise: the scroll lags past the threshold ({})", s.pos);
        assert!(s.pos < hop && s.vel != 0.0, "and the second still glides from where it is ({})", s.pos);
        step(Axis::Vertical, &mut s, &mut heading, 2.0 * hop + LARGE_SCROLL * SCR_H + 1.0, K_SCROLL, DT);
        assert_eq!(s.pos, heading, "a long hop from the destination in flight jumps");
        let mut moved = Spring::at(0.0);
        moved.jump(3.0 * hop);
        let mut stale = 0.0;
        step(Axis::Vertical, &mut moved, &mut stale, 3.0 * hop + 40.0, K_SCROLL, DT);
        assert!(moved.pos < 3.0 * hop + 40.0, "a jumped scroll is measured from where it is ({})", moved.pos);
    }
}
