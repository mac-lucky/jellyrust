//! display-look slice: **Litefin's twelve loading indicators** (Settings > Display > Loading
//! indicator style, `docs/litefin-settings.md` 1), drawn by the shared `widgets::Spinner` for every
//! style but its own ring of fading dots. Each is Litefin's `styles/base.css` `.loading-spinner`
//! under `html[data-loader-style=...]`, measured in its 48px box (`R` = 24 from the centre) and
//! scaled so its farthest reach is the spinner's own extent, so a layout that measured the spinner
//! holds;
//! the animations are its keyframes (`rotation`, `rotationBack`, `animloader-gpu`,
//! `eclipse-sweep-anim`, `push-pulse-anim`, `bblFadInOut`, `pulsing-grid-anim`) at their periods,
//! delays and easing, sampled at the caller's clock. The accent parts are the Theme color
//! ([`theme::brand_fill`]); Litefin's white parts are the spinner's ink (white, a light canvas's
//! ink, or the caller's tint) at Litefin's alphas. Litefin's Fading Trio sits off-centre in its
//! box (a margin left from the 48px box); here it is centred on the spinner.
//!
//! Drawn from discs, rings, arcs as chains of discs (a translucent arc in the ink it composites to
//! over the page, so the overlaps do not bead), and flat 1px rows for the filled shapes (a
//! crescent, a pie sector, a turned square), whose edges step at the pixel; nothing allocates.
use crate::ui::theme::{self, Loader};
use crate::ui::{Painter, Rect};
// the replayable trig (`ci/check-deps.sh` libm): no libm call draws a loader
use nj_machine::motion::sin_cos;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Litefin's box radius in its own pixels.
const R: f32 = 24.0;

/// Draw `loader` centred on `(cx, cy)` with outer radius `extent` at `ms` on the caller's clock;
/// `ink` stands in for Litefin's white. Not [`Loader::FadingDots`], which `Spinner` draws itself.
pub(crate) fn draw(p: Painter, loader: Loader, cx: f32, cy: f32, extent: f32, ms: u32, ink: [f32; 4]) {
    let accent = theme::brand_fill();
    let white = |a: f32| theme::with_a(ink, ink[3] * a);
    // design px about the centre to screen px
    let k = extent / design_radius(loader);
    let at = |x: f32, y: f32| (cx + x * k, cy + y * k);
    let turn = |period: u32| TAU * (ms % period) as f32 / period as f32;
    match loader {
        Loader::FadingDots => {}
        Loader::Dots => {
            let a = turn(1000);
            let u = (ms % 1000) as f32 / 1000.0;
            // `animloader-gpu`: 0.5 to 1 and back, ease-in-out each way
            let s = if u < 0.5 { 0.5 + 0.5 * ease_in_out(u * 2.0) } else { 1.0 - 0.5 * ease_in_out(u * 2.0 - 1.0) };
            let r = 12.0 * s * k;
            let (bx, by) = rotated(12.0, 12.0, a);
            let (wx, wy) = rotated(-12.0, -12.0, a);
            disc(p, at(bx, by), r, accent);
            disc(p, at(wx, wy), r, white(1.0));
        }
        Loader::Ring => {
            ring(p, cx, cy, R * k, 3.0 * k, white(0.1));
            arc(p, cx, cy, (R - 1.5) * k, 3.0 * k, -0.75 * PI + turn(1000), FRAC_PI_2, accent);
        }
        Loader::DualRing => {
            ring(p, cx, cy, R * k, 3.0 * k, white(0.25));
            arc(p, cx, cy, 26.5 * k, 3.0 * k, 0.25 * PI + turn(1000), FRAC_PI_2, accent);
        }
        Loader::Orbit => {
            ring(p, cx, cy, R * k, 3.0 * k, white(0.25));
            let (x, y) = rotated(-21.0, -5.0, turn(1000));
            disc(p, at(x, y), 8.0 * k, accent);
        }
        Loader::Satellite => {
            ring(p, cx, cy, R * k, 2.0 * k, accent);
            let (x, y) = rotated(-12.0, -12.0, turn(1000));
            let (x, y) = at(x, y);
            ring(p, x, y, 6.0 * k, 2.0 * k, white(0.85));
        }
        Loader::TripleRing => {
            let a = turn(1000);
            arc(p, cx, cy, 22.5 * k, 3.0 * k, -0.75 * PI + a, PI, white(0.85));
            arc(p, cx, cy, 14.5 * k, 3.0 * k, -0.75 * PI + a + turn(1500), PI, white(0.85));
            arc(p, cx, cy, 18.5 * k, 3.0 * k, 0.25 * PI + a - turn(500), PI, accent);
        }
        Loader::DottedRing => {
            let a = turn(2000);
            // solid top and right, dotted bottom and left
            arc(p, cx, cy, 22.5 * k, 3.0 * k, -0.75 * PI + a, PI, white(0.85));
            dotted(p, cx, cy, 22.5 * k, 3.0 * k, 0.25 * PI + a, PI, white(0.85));
            // inside, counter-turning: solid but for its bottom quarter
            let b = a - turn(1000);
            arc(p, cx, cy, 10.5 * k, 3.0 * k, 0.75 * PI + b, 1.5 * PI, accent);
            dotted(p, cx, cy, 10.5 * k, 3.0 * k, 0.25 * PI + b, FRAC_PI_2, accent);
        }
        Loader::EclipseSweep => {
            // `box-shadow: <dx> 0 accent inset` from -72 to 48: the circle less itself shifted dx
            let dx = -72.0 + 120.0 * (ms % 1000) as f32 / 1000.0;
            crescent(p, cx, cy, R * k, dx * k, accent);
        }
        Loader::SonarRing => {
            let a = turn(2000);
            disc(p, (cx, cy), R * k, accent);
            ring(p, cx, cy, R * k, 2.0 * k, white(0.85));
            sector(p, cx, cy, R * k, -0.25 * PI + a, FRAC_PI_2, white(0.95));
            sector(p, cx, cy, R * k, 0.75 * PI + a, FRAC_PI_2, white(0.95));
        }
        Loader::PushPulse => {
            // 10 to 48px over 1s and back, the white one the other way round
            let u = (ms % 2000) as f32 / 1000.0;
            let grow = if u < 1.0 { u } else { 2.0 - u };
            let (d1, d2) = (10.0 + 38.0 * grow, 10.0 + 38.0 * (1.0 - grow));
            disc(p, at(R - d1 * 0.5, -R + d1 * 0.5), d1 * 0.5 * k, accent);
            disc(p, at(-R + d2 * 0.5, R - d2 * 0.5), d2 * 0.5 * k, white(0.85));
        }
        Loader::HorizontalDots => {
            // three 2.5em dots (em 7px) 3.5em apart, each swelling from nothing at 40% of 1.8s,
            // the left one 0.32s and the middle one 0.16s ahead
            for (x, lead) in [(-24.5f32, 320u32), (0.0, 160), (24.5, 0)] {
                let u = ((ms + lead) % 1800) as f32 / 1800.0;
                let spread = if u < 0.4 {
                    -9.1 + 9.1 * ease_in_out(u / 0.4)
                } else if u < 0.8 {
                    -9.1 * ease_in_out((u - 0.4) / 0.4)
                } else {
                    -9.1
                };
                let r = (8.75 + spread).max(0.0);
                disc(p, at(x, 0.0), r * k, accent);
            }
        }
        Loader::PulsingGrid => {
            // a 48px box of four 12px squares closing to 24px and opening again over a turn
            let u = (ms % 1000) as f32 / 1000.0;
            let half = (if u < 0.5 { 48.0 - 48.0 * u } else { 24.0 + 48.0 * (u - 0.5) }) * 0.5;
            let a = TAU * u;
            let off = half - 6.0;
            for (sx, sy, accented) in [(-1.0f32, -1.0f32, false), (-1.0, 1.0, true), (1.0, -1.0, true), (1.0, 1.0, false)] {
                let (x, y) = rotated(sx * off, sy * off, a);
                let (x, y) = at(x, y);
                square(p, x, y, 6.0 * k, a, if accented { accent } else { white(0.9) });
            }
        }
    }
}

/// How far `loader` reaches from its centre at any frame, in Litefin's pixels: the 48px box, but
/// what turns or hangs past it (the Pulsing Dots' corner dots, the Orbital Bead, the Dual Ring's
/// 56px arc, the Morphing Grid's corners at 45 degrees) and the Fading Trio's three dots across
/// 66.5px, so no frame leaves the spinner's extent.
fn design_radius(loader: Loader) -> f32 {
    match loader {
        Loader::Dots => 12.0 * std::f32::consts::SQRT_2 + 12.0,
        Loader::Orbit => (21.0f32 * 21.0 + 5.0 * 5.0).sqrt() + 8.0,
        Loader::DualRing => 28.0,
        Loader::HorizontalDots => 33.25,
        Loader::PulsingGrid => R * std::f32::consts::SQRT_2,
        _ => R,
    }
}

/// CSS `ease-in-out`, `cubic-bezier(0.42, 0, 0.58, 1)`, at progress `x` in 0..1.
pub(crate) fn ease_in_out(x: f32) -> f32 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    let bez = |t: f32, a: f32, b: f32| 3.0 * (1.0 - t) * (1.0 - t) * t * a + 3.0 * (1.0 - t) * t * t * b + t * t * t;
    // the curve's x is monotone in t: bisect for it, then read y
    let (mut lo, mut hi) = (0.0f32, 1.0f32);
    for _ in 0..16 {
        let mid = (lo + hi) * 0.5;
        if bez(mid, 0.42, 0.58) < x { lo = mid } else { hi = mid }
    }
    bez((lo + hi) * 0.5, 0.0, 1.0)
}

fn rotated(x: f32, y: f32, a: f32) -> (f32, f32) {
    let (s, c) = sin_cos(a);
    (x * c - y * s, x * s + y * c)
}

fn disc(p: Painter, (x, y): (f32, f32), r: f32, c: [f32; 4]) {
    if r > 0.05 {
        p.rect(Rect::new(x - r, y - r, 2.0 * r, 2.0 * r), r, c, c, 0.0);
    }
}

/// A full ring of outer radius `r` and stroke `w`. `Painter::rring` composites a translucent ink at
/// about its alpha squared, so it is handed the square root.
pub(crate) fn ring(p: Painter, cx: f32, cy: f32, r: f32, w: f32, c: [f32; 4]) {
    p.rring(Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r), r, w, theme::with_a(c, c[3].sqrt()));
}

/// A stroke's ink made opaque over the page: overlapping translucent discs would stack into beads,
/// so a translucent ink is drawn as what it composites to over [`theme::surface_app`].
fn solid(c: [f32; 4]) -> [f32; 4] {
    if c[3] >= 1.0 { c } else { theme::with_a(theme::mix(theme::surface_app(), c, c[3]), 1.0) }
}

/// An arc of stroke `w` on radius `r_mid` (the stroke's middle), from angle `from` (0 is right,
/// clockwise on screen) for `span`, as discs `w` wide close enough to read as one stroke.
pub(crate) fn arc(p: Painter, cx: f32, cy: f32, r_mid: f32, w: f32, from: f32, span: f32, c: [f32; 4]) {
    let c = solid(c);
    let n = ((r_mid * span) / (w * 0.6)).ceil().max(1.0) as u32;
    for i in 0..=n {
        let (s, co) = sin_cos(from + span * i as f32 / n as f32);
        disc(p, (cx + r_mid * co, cy + r_mid * s), w * 0.5, c);
    }
}

/// A CSS `dotted` border along an arc: round dots `w` across, one every `2w`.
fn dotted(p: Painter, cx: f32, cy: f32, r_mid: f32, w: f32, from: f32, span: f32, c: [f32; 4]) {
    let n = ((r_mid * span) / (2.0 * w)).floor().max(1.0) as u32;
    for i in 0..n {
        let (s, co) = sin_cos(from + span * (i as f32 + 0.5) / n as f32);
        disc(p, (cx + r_mid * co, cy + r_mid * s), w * 0.5, c);
    }
}

/// One flat 1px row from `x0` to `x1`.
fn run(p: Painter, x0: f32, x1: f32, y: f32, c: [f32; 4]) {
    if x1 - x0 > 0.01 {
        p.rect(Rect::new(x0, y, x1 - x0, 1.0), 0.0, c, c, 0.0);
    }
}

/// The 1px rows covering `cy - r ..= cy + r`, each with the half-height `dy` of its middle from
/// `cy` (`None` past the disc) and its half-width in the disc.
fn rows(cy: f32, r: f32, mut each: impl FnMut(f32, f32, f32)) {
    let top = (cy - r).floor();
    let n = (2.0 * r).ceil() as i32 + 1;
    for i in 0..n {
        let y = top + i as f32;
        let dy = y + 0.5 - cy;
        if dy.abs() < r {
            each(y, dy, (r * r - dy * dy).sqrt());
        }
    }
}

/// Litefin's inset-shadow crescent: the disc of radius `r` less the same disc moved `dx` across.
fn crescent(p: Painter, cx: f32, cy: f32, r: f32, dx: f32, c: [f32; 4]) {
    rows(cy, r, |y, _, half| {
        let (lo, hi) = (cx - half, cx + half);
        let (mlo, mhi) = (lo + dx, hi + dx);
        // what is left of [lo, hi] once [mlo, mhi] is taken out
        run(p, lo, hi.min(mlo), y, c);
        run(p, lo.max(mhi), hi, y, c);
    });
}

/// A pie sector of radius `r` from angle `from` for `span` (at most half a turn).
fn sector(p: Painter, cx: f32, cy: f32, r: f32, from: f32, span: f32, c: [f32; 4]) {
    let (ua, ub) = (sin_cos(from), sin_cos(from + span));
    rows(cy, r, |y, dy, half| {
        // inside the wedge: past the `from` ray (cross(ua, P) >= 0) and before the far one
        let (mut lo, mut hi) = (cx - half, cx + half);
        for (k, m) in [(-ua.0, -ua.1 * dy), (ub.0, dy * ub.1)] {
            // k * x >= m, x measured from cx
            if k.abs() < 1e-6 {
                if m > 0.0 {
                    return;
                }
            } else if k > 0.0 {
                lo = lo.max(cx + m / k);
            } else {
                hi = hi.min(cx + m / k);
            }
        }
        run(p, lo, hi, y, c);
    });
}

/// A square of half-side `h` centred on `(x, y)`, turned by `a`.
fn square(p: Painter, x: f32, y: f32, h: f32, a: f32, c: [f32; 4]) {
    let (s, co) = sin_cos(a);
    let reach = h * (s.abs() + co.abs());
    rows(y, reach, |row, dy, _| {
        // the four edges, each `|u . n| <= h` for the square's two axes n = (co, s) and (-s, co)
        let (mut lo, mut hi) = (x - reach, x + reach);
        for (nx, ny) in [(co, s), (-s, co)] {
            // -h <= nx * px + ny * dy <= h, px measured from x
            if nx.abs() < 1e-6 {
                if (ny * dy).abs() > h {
                    return;
                }
                continue;
            }
            let (a0, a1) = ((-h - ny * dy) / nx, (h - ny * dy) / nx);
            lo = lo.max(x + a0.min(a1));
            hi = hi.min(x + a0.max(a1));
        }
        run(p, lo, hi, row, c);
    });
}

#[cfg(test)]
#[path = "loader_tests.rs"]
mod tests;
