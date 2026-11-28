//! `HeroLogo` — the ONE way a clearLogo is sized, placed, and fallen back from.
//!
//! Three screens draw an item's clearLogo with a text title behind it: the home hero, the detail
//! hero, and the detail page's pinned compact title. They used to pass their own literal bounds to
//! `the old poster store's `logo_tex`` (660×96 / 680×120 / ∞×54), which made the same mark three sizes in one app —
//! and, because every one of those boxes is far wider than it is tall, made all three a pure HEIGHT
//! clamp. Under a height clamp the drawn area is linear in aspect, so a 5:1 wordmark covered five
//! times the ink of a 1:1 emblem and square logos read as an afterthought.
//!
//! The rule is now CONSTANT AREA, bounded (see [`theme::logo`]): solve `h` from `w·h = AREA`, clamp
//! `h` into the rung's floor/ceiling, then contain into the caller's column. A square grows tall, a
//! wordmark grows wide, both carry the same weight.
//!
//! **Layout ≠ paint** (`label.rs`'s rule, applied to art): the band a caller reserves in its flow is
//! [`band_h`] — a CONSTANT, the rung's floor — never the drawn height. A taller logo spills UPWARD
//! out of the band as pure paint. That is what keeps a bottom-anchored hero column from lurching the
//! moment a texture lands, and what keeps two items with different logo aspects level through a hero
//! flip. A rung whose floor is its ceiling never spills: Home's Litefin logo box (`screens::home`'s
//! `HERO_LOGO`, 400x130) is a plain contain, bottom-aligned in its band.
//!
//! There is deliberately no fade-in behind the text→logo swap: `ui::tex::logo_src` answers `None`
//! both while the fetch is pending AND when the item simply has no clearLogo, so a cross-fade would
//! need the store to distinguish `P_FAILED`/absent from `P_WANT`/`P_LOADING` first. The swap is a
//! cut, but nothing around it MOVES, which is the part that used to read as a glitch.
use crate::ui::label::{HAlign, Label, VAlign};
use nj_machine::machine::Measure;
use crate::ui::{theme, Painter, Rect};
use std::os::raw::c_int;

/// Which presence rung a logo is drawn at. Both HEROES share one rung — the "mutual logic for logo
/// size for all hero" directive — and the pinned compact title is the only other one. A new site
/// picks a rung; it does not invent bounds.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum LogoRung {
    /// The full-bleed hero title band — home's sliding column and the detail page's title block.
    Hero,
    /// The detail page's pinned compact title, the strip the hero scrolls up into.
    Compact,
    /// A continuous point between two named rungs, at `t` (0 = the first, 1 = the second) — never
    /// authored as a constant, always the live output of [`LogoRung::lerp`] driven by a spring or
    /// other per-frame progress value (the detail hero's trailer-preview logo, shrinking from
    /// `Hero` to `Compact` while a trailer plays in the background). `PartialEq` compares floats
    /// here, so treat two `Custom` values as equal only by coincidence — match on `Hero`/`Compact`
    /// as before, never on this variant's fields.
    Custom {
        area: f32,
        h_min: f32,
        h_max: f32,
        fallback_sz: c_int,
    },
}

impl LogoRung {
    /// `(target area px², height floor, height ceiling, the text fallback's size rung)`.
    /// One match so the four numbers of a rung can never be read from four different places.
    fn bounds(self) -> (f32, f32, f32, c_int) {
        match self {
            LogoRung::Hero => (
                theme::logo::HERO_AREA,
                theme::logo::HERO_H_MIN,
                theme::logo::HERO_H_MAX,
                theme::size::HERO,
            ),
            LogoRung::Compact => (
                theme::logo::COMPACT_AREA,
                theme::logo::COMPACT_H_MIN,
                theme::logo::COMPACT_H_MAX,
                theme::size::TITLE,
            ),
            LogoRung::Custom { area, h_min, h_max, fallback_sz } => (area, h_min, h_max, fallback_sz),
        }
    }

    /// A continuous point between rungs `a` and `b` at `t` (clamped to `[0, 1]`) — every one of
    /// the area/floor/ceiling/fallback-size numbers interpolated independently, so [`fit`]'s
    /// constant-area solve produces a continuously changing size across a live transform instead
    /// of snapping between two fixed rungs partway through it. `t = 0.0`/`1.0` reproduce `a`/`b`'s
    /// own `bounds()` exactly (pinned by a host test), so this is safe to call every frame of a
    /// spring/ease that starts or ends at either endpoint.
    pub fn lerp(a: LogoRung, b: LogoRung, t: f32) -> LogoRung {
        let (a_area, a_min, a_max, a_sz) = a.bounds();
        let (b_area, b_min, b_max, b_sz) = b.bounds();
        let t = t.clamp(0.0, 1.0);
        let lerp = |x: f32, y: f32| x + (y - x) * t;
        LogoRung::Custom {
            area: lerp(a_area, b_area),
            h_min: lerp(a_min, b_min),
            h_max: lerp(a_max, b_max),
            fallback_sz: lerp(a_sz as f32, b_sz as f32).round() as c_int,
        }
    }
}

/// The LAYOUT height of a logo's title band — the rung's floor, constant, independent of the source
/// (which is why it takes no source argument). A caller's flow reserves exactly this; a taller logo
/// overflows upward as paint. See the module docs for why that split is the whole point.
pub fn band_h(rung: LogoRung) -> f32 {
    rung.bounds().1
}

/// The DRAWN size of a `src_w`×`src_h` logo at `rung` inside a `col_w`-wide column.
/// Pure — no GL, no font, no globals; this is the host-testable core of the sizing rule.
///
/// The three clamps apply in a fixed ORDER and it is load-bearing: constant area first (that is the
/// rule), then the rung's floor/ceiling (a very wide mark must not thin to a pinstripe, a square must
/// not swallow the hero), then the caller's column LAST — the column is the one bound allowed to
/// break the floor, because drawing past the column is never acceptable and drawing short is.
pub fn fit(rung: LogoRung, src_w: f32, src_h: f32, col_w: f32) -> (f32, f32) {
    let (area, h_min, h_max, _) = rung.bounds();
    // A degenerate source has no aspect to solve for. `ui::tex::logo_src` already rejects one, but
    // `fit` is public and a 0.0/0.0 would propagate a NaN into a `Rect` — which blanks the band
    // silently rather than crashing, i.e. is invisible until someone looks at a television.
    if !(src_w > 0.0) || !(src_h > 0.0) {
        return (h_min.min(col_w.max(0.0)), h_min);
    }
    let a = src_w / src_h;
    let mut h = (area / a).sqrt().clamp(h_min, h_max);
    let mut w = a * h;
    if col_w > 0.0 && w > col_w {
        h *= col_w / w;
        w = col_w;
    }
    (w, h)
}

/// The largest `w`×`h` of a `src_w`×`src_h` source inside a `box_w`×`box_h` box at its own aspect —
/// CSS `object-fit: contain`. A degenerate source or box draws nothing.
pub fn contain(src_w: f32, src_h: f32, box_w: f32, box_h: f32) -> (f32, f32) {
    if !(src_w > 0.0) || !(src_h > 0.0) || box_w <= 0.0 || box_h <= 0.0 {
        return (0.0, 0.0);
    }
    let s = (box_w / src_w).min(box_h / src_h);
    (src_w * s, src_h * s)
}

/// Bottom-anchor a `w`×`h` logo in `band`: its BOTTOM EDGE lands on the band's bottom edge — the
/// same line the text fallback puts its BASELINE on, because a logo's bottom edge and a baseline are
/// the same optical line. Overflow is upward and is paint, never layout.
pub fn place(band: Rect, w: f32, h: f32, align: HAlign) -> Rect {
    let x = match align {
        HAlign::Left => band.x,
        HAlign::Center => band.x + (band.w - w) * 0.5,
        HAlign::Right => band.x + band.w - w,
    };
    Rect::new(x, band.y + band.h - h, w, h)
}

/// The title band itself: the item's clearLogo if it has resolved, else its title as text. Owning
/// both halves here is what makes the swap consistent across the three sites — and is why the two
/// fallbacks that used to paint an unbounded run now elide like home's always did.
pub struct HeroLogo<'a> {
    rk: &'a str,
    /// The raw id of the server `rk` is a key on. A clearLogo is fetched through the image
    /// transcoder of the server that holds the item, and `rk` names an item on that machine alone —
    /// resolving it against whichever server is current drew no logo at all for a borrowed hero,
    /// which is how this was reported ("detail page does not show logo image").
    sid: u16,
    title: &'a str,
    rung: LogoRung,
    align: HAlign,
    /// Litefin's detail logo (`docs/litefin-look.md` 5): `object-fit: contain` inside the band,
    /// centred on it vertically, and no text fallback, because the page sets the title beside it.
    contained: bool,
    /// The title as text even when a logo exists (Home's Use Text Titles).
    text_only: bool,
}

impl<'a> HeroLogo<'a> {
    /// `rk` is the ratingKey whose clearLogo to draw — for an episode hero that is the SHOW's
    /// (episodes have no clearLogo asset; keying to the episode 404s straight into a text fallback
    /// of the wrong title). `title` is the run drawn when there is no logo.
    pub fn new(sid: u16, rk: &'a str, title: &'a str, rung: LogoRung) -> Self {
        Self {
            rk,
            sid,
            title,
            rung,
            align: HAlign::Left,
            contained: false,
            text_only: false,
        }
    }
    /// Draw the title as text whether or not the item has a logo.
    pub fn text_only(mut self, on: bool) -> Self {
        self.text_only = on;
        self
    }
    /// Draw the logo `contain`ed in the band (aligned by [`HeroLogo::align`], centred vertically)
    /// and nothing at all when the item has none — see [`HeroLogo::contained`]'s field.
    pub fn contained(mut self) -> Self {
        self.contained = true;
        self
    }
    /// Horizontal placement inside the band — the logo art and the text fallback share it, so the
    /// two cannot land on different edges.
    pub fn align(mut self, h: HAlign) -> Self {
        self.align = h;
        self
    }

    /// Draw into `band` — `band.w` is the column the logo is contained to, `band.y + band.h` the
    /// anchor line, and `band.h` should be [`band_h`] of the same rung. The logo is drawn as it is
    /// ([`theme::TINT_WHITE`]: a mode's warm or cool text ink would recolour the artwork), the
    /// fallback text in [`theme::text_primary()`].
    /// Draws only through `p`, so the caller's cascade alpha fades logo and fallback identically.
    pub fn draw(&self, p: Painter, band: Rect, measure: &dyn Measure) {
        if self.contained {
            if let Some((tex, sw, sh)) = crate::ui::tex::logo_src(self.sid, self.rk) {
                let (w, h) = contain(sw, sh, band.w, band.h);
                let r = place(band, w, h, self.align);
                p.tex(tex, Rect::new(r.x, band.y + (band.h - h) * 0.5, w, h), 0.0, theme::TINT_WHITE);
            }
            return;
        }
        // Resolve the fallback before consulting the asynchronous texture cache. A recording and
        // its replay need the same measurement census even when the logo happened to be resident
        // in only one run; texture residency is paint state, not logical replay state.
        let (_, _, _, sz) = self.rung.bounds();
        let line = nj_gfx::text::elide_by(self.title, band.w, false, |t| {
            measure.width_str(t, sz, true)
        });
        // The hero draws the item the shelf under it has focused, and that shelf is the server
        // being browsed — so its clearLogo is asked of the current server. An item that came from
        // somewhere else (a merged Continue Watching row) names its own, once items carry one.
        // text only asks for no logo at all
        if let Some((tex, sw, sh)) = (!self.text_only).then(|| crate::ui::tex::logo_src(self.sid, self.rk)).flatten() {
            let (w, h) = fit(self.rung, sw, sh, band.w);
            // NOT pixel-snapped: a logo is SCALED content, and the crispness contract snaps
            // 1:1-texel content only (see the note above `theme.rs`'s size ladder).
            let r = place(band, w, h, self.align);
            draw_logo_shadow(p, tex, r);
            p.tex(tex, r, 0.0, theme::TINT_WHITE);
            return;
        }
        // `cs` must outlive the draw — `Label` holds a non-owning pointer (ui/CLAUDE.md's first gotcha)
        let Ok(cs) = std::ffi::CString::new(line) else {
            return;
        };
        Label::new(cs.as_ptr(), sz, theme::text_primary())
            .bold()
            .h(self.align)
            .v(VAlign::Baseline)
            .draw(p, band);
    }
}

/// theme-light slice: Frost's and Paper's `.hero-logo` `drop-shadow(0 2px 10px ...)` under Home's
/// clearLogo (`theme::hero_logo_shadow`): a near-white logo would vanish on their pale wash.
const LOGO_SHADOW_DY: f32 = 2.0;
/// The softening copies' offsets around the shadow's centre (a quarter of the 10 px blur, as
/// Sidebar Icon Shadows spreads its 6 px one), each at half the ink's alpha.
const LOGO_SHADOW_TAPS: [(f32, f32); 4] = [(-2.5, 0.0), (2.5, 0.0), (0.0, -2.5), (0.0, 2.5)];

/// The logo's drop shadow at `r`, where the ground gives one: copies of the logo texture tinted
/// in the shadow ink, dropped and spread. Nothing on every other ground.
fn draw_logo_shadow(p: Painter, tex: u32, r: Rect) {
    let Some(ink) = theme::hero_logo_shadow() else { return };
    // shortcut: the tint multiplies the texel's colour, so a coloured logo's shadow is darker than
    // its alpha alone would cast; the painter has no alpha-only texture draw to do better
    let shadow = theme::with_a(ink, ink[3] / LOGO_SHADOW_TAPS.len() as f32 * 2.0);
    for (dx, dy) in LOGO_SHADOW_TAPS {
        p.tex(tex, Rect::new(r.x + dx, r.y + LOGO_SHADOW_DY + dy, r.w, r.h), 0.0, shadow);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use LogoRung::{Compact, Hero};

    // `fit`/`place`/`band_h` are pure f32 arithmetic over their arguments — no GL, no SDL_ttf, no
    // crate globals — so unlike the catalog-backed Home tests these are ordinary parallel ones, needing
    // neither `testlock::serial()` nor a module mutex. Everything downstream (`HeroLogo::draw` →
    // `ui::tex::logo_src` + `text::elide`) is deliberately NOT tested here: it reaches GL and the
    // font, and `text_cap_band`'s host fallback would measure the fallback rather than the device
    // font, which is worse than no test.
    // The one exception, `a_text_only_title_asks_for_no_logo`, drives `HeroLogo::draw` through a
    // recording painter only for which path it takes, never for what the text measures.

    /// `contain` keeps the aspect and touches the binding side of the box: a wordmark the width, a
    /// square emblem the height (5: the 280x100 detail logo box).
    #[test]
    fn contain_fits_the_binding_side_at_the_sources_aspect() {
        assert_eq!(contain(1500.0, 300.0, 280.0, 100.0), (280.0, 56.0));
        assert_eq!(contain(400.0, 400.0, 280.0, 100.0), (100.0, 100.0));
        assert_eq!(contain(0.0, 300.0, 280.0, 100.0), (0.0, 0.0));
    }

    /// The whole low-risk claim in one assertion: the commonest logo shape does not move. If someone
    /// retunes [`theme::logo::HERO_AREA`] without meaning to shift wordmarks, this fires.
    #[test]
    fn a_wide_wordmark_is_the_anchor_and_does_not_move() {
        let (w, h) = fit(Hero, 1500.0, 300.0, 900.0); // detail's column
        assert!(
            (w - 600.0).abs() < 1e-3 && (h - 120.0).abs() < 1e-3,
            "detail hero wordmark: {w}×{h}"
        );
        let (w, h) = fit(Hero, 1500.0, 300.0, 660.0); // home's, narrower — and still not binding
        assert!(
            (w - 600.0).abs() < 1e-3 && (h - 120.0).abs() < 1e-3,
            "home hero wordmark: {w}×{h}"
        );
        let (w, h) = fit(Compact, 1500.0, 300.0, 1740.0);
        assert!(
            (w - 270.0).abs() < 1e-3 && (h - 54.0).abs() < 1e-3,
            "compact wordmark: {w}×{h}"
        );
    }

    /// The nit itself, pinned: a square emblem and a wordmark are the same amount of brand.
    #[test]
    fn a_square_logo_carries_the_same_ink_as_a_wordmark() {
        let (w1, h1) = fit(Hero, 800.0, 800.0, 900.0);
        let (w5, h5) = fit(Hero, 1500.0, 300.0, 900.0);
        assert!(
            h1 > h5,
            "a square must grow TALL to earn its area ({h1} vs {h5})"
        );
        let (a1, a5) = (w1 * h1, w5 * h5);
        assert!(
            (a1 - a5).abs() / a5 < 0.02,
            "the two carry different ink: {a1} vs {a5} px²"
        );
        // …and the regression guard against the height clamp coming back: the detail hero used to
        // draw a 1:1 emblem at 120×120.
        assert!(
            a1 > 3.0 * 120.0 * 120.0,
            "a square is back to a height-clamped size ({a1} px²)"
        );
    }

    /// The ORDER of the three clamps — the one part of `fit` that is easy to get wrong, and whose
    /// failure (a logo wider than its column) is a painted-over layout, not a panic.
    #[test]
    fn the_floor_holds_until_the_column_binds() {
        // 6:1: the area rule wants h=109.5, the floor raises it to 120 and the column has room
        let (w, h) = fit(Hero, 600.0, 100.0, 900.0);
        assert!(
            (w - 720.0).abs() < 1e-3 && (h - 120.0).abs() < 1e-3,
            "{w}×{h}"
        );
        // the same source in home's narrower column: the column is allowed to break the floor
        let (w, h) = fit(Hero, 600.0, 100.0, 660.0);
        assert!(
            (w - 660.0).abs() < 1e-3 && (h - 110.0).abs() < 1e-3,
            "{w}×{h}"
        );
    }

    /// The property sweep: whatever the source, the fit stays inside its bounds and never distorts
    /// the mark — which no visual review would reliably catch on an unfamiliar logo.
    #[test]
    fn nothing_overflows_its_column_or_its_ceiling_and_aspect_is_preserved() {
        for rung in [Hero, Compact] {
            let (_, _, h_max, _) = rung.bounds();
            for a in [
                0.5f32, 0.75, 1.0, 1.5, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0,
            ] {
                for col_w in [660.0f32, 900.0, 1740.0] {
                    let (w, h) = fit(rung, a * 300.0, 300.0, col_w);
                    assert!(
                        w <= col_w + 1e-3,
                        "{rung:?} a={a} overflowed its {col_w} column at {w}"
                    );
                    assert!(
                        h <= h_max + 1e-3,
                        "{rung:?} a={a} broke its {h_max} ceiling at {h}"
                    );
                    assert!(
                        h > 0.0 && h.is_finite() && w.is_finite(),
                        "{rung:?} a={a} → {w}×{h}"
                    );
                    assert!(
                        (w / h - a).abs() < 1e-3,
                        "{rung:?} a={a} was distorted to {}",
                        w / h
                    );
                }
            }
        }
    }

    /// The two rungs are one derivation, so they cannot silently desync into per-site tuning again.
    #[test]
    fn the_compact_rung_is_the_hero_rung_scaled() {
        let k = theme::logo::COMPACT_H_MIN / theme::logo::HERO_H_MIN;
        assert!(
            (theme::logo::COMPACT_AREA / theme::logo::HERO_AREA - k * k).abs() < 1e-3,
            "the compact area is no longer the hero area scaled by (54/120)²"
        );
        let hero_h = fit(Hero, 1500.0, 300.0, 900.0).1;
        let compact_h = fit(Compact, 1500.0, 300.0, 1740.0).1;
        assert!(
            (compact_h / hero_h - k).abs() < 1e-3,
            "a 5:1 mark must land on the floor at BOTH rungs"
        );
    }

    /// `fit` is public and a NaN would propagate into a `Rect` and blank the band without crashing —
    /// invisible on device, so it is pinned here instead.
    #[test]
    fn a_degenerate_source_is_a_size_not_a_panic() {
        for (sw, sh, col) in [
            (0.0f32, 0.0f32, 900.0f32),
            (10.0, 0.0, 900.0),
            (-5.0, 20.0, 900.0),
            (1500.0, 300.0, 0.0),
        ] {
            let (w, h) = fit(Hero, sw, sh, col);
            assert!(
                w.is_finite() && h.is_finite(),
                "{sw}×{sh} in {col} → {w}×{h}"
            );
            assert!(
                w >= 0.0 && h >= 0.0,
                "{sw}×{sh} in {col} → negative {w}×{h}"
            );
            assert!(
                h <= theme::logo::HERO_H_MAX + 1e-3,
                "{sw}×{sh} in {col} broke the ceiling at {h}"
            );
        }
    }

    /// The layout ≠ paint contract, which is the whole reason a landing texture does not reflow the
    /// hero: the band's BOTTOM is the anchor and a taller logo grows out of its top.
    #[test]
    fn a_taller_logo_spills_upward_only() {
        let band = Rect::new(90.0, 408.0, 660.0, band_h(Hero)); // home's worst-case stack
        let floor = place(band, 600.0, 120.0, HAlign::Left);
        let tall = place(band, 268.0, 268.0, HAlign::Left);
        assert_eq!(
            floor.y + floor.h,
            band.y + band.h,
            "the floor-height logo left the anchor line"
        );
        assert_eq!(
            tall.y + tall.h,
            band.y + band.h,
            "the tall logo left the anchor line"
        );
        assert_eq!(
            tall.y, 260.0,
            "the overflow must go UP out of the band, not down"
        );
        assert_eq!(
            floor.x, tall.x,
            "…and the left edge does not move with the height"
        );
    }

    /// The compact title is centred on the panel — identical to the `SCR_W * 0.5` anchor the old
    /// hand-placed draw used, now derived from the band instead.
    #[test]
    fn place_centers_the_compact_title_on_the_panel() {
        let band = Rect::new(90.0, 22.0, 1740.0, band_h(Compact));
        assert_eq!(place(band, 144.0, 72.0, HAlign::Center).cx(), 960.0);
        assert_eq!(place(band, 270.0, 54.0, HAlign::Center).cx(), 960.0);
    }

    /// Trivial, but it documents at test level that the band deliberately ignores the source — the
    /// signature already enforces it, and this is the assertion that fires if someone "helpfully"
    /// makes the band track the drawn height again.
    #[test]
    fn band_h_is_the_floor_not_the_drawn_height() {
        assert_eq!(band_h(Hero), theme::logo::HERO_H_MIN);
        assert_eq!(band_h(Compact), theme::logo::COMPACT_H_MIN);
        assert!(
            band_h(Hero) < fit(Hero, 800.0, 800.0, 900.0).1,
            "a square draws taller than its band"
        );
    }

    /// `LogoRung::lerp`'s two endpoints must reproduce the named rungs' own `bounds()` exactly —
    /// this is what makes it safe to call every frame of a transform that starts or ends AT a
    /// named rung (the detail hero's trailer-preview logo does both), not just safe mid-travel.
    #[test]
    fn lerp_at_its_endpoints_is_bit_identical_to_the_named_rungs() {
        for (src_w, src_h, col_w) in [
            (1500.0f32, 300.0f32, 900.0f32),
            (800.0, 800.0, 660.0),
            (600.0, 100.0, 1740.0),
        ] {
            let hero = fit(Hero, src_w, src_h, col_w);
            let at_0 = fit(LogoRung::lerp(Hero, Compact, 0.0), src_w, src_h, col_w);
            assert_eq!(at_0, hero, "t=0 must match LogoRung::Hero exactly");
            let compact = fit(Compact, src_w, src_h, col_w);
            let at_1 = fit(LogoRung::lerp(Hero, Compact, 1.0), src_w, src_h, col_w);
            assert_eq!(at_1, compact, "t=1 must match LogoRung::Compact exactly");
        }
    }

    /// Mid-travel: no NaN, no overflow past the wider of the two endpoints' ceilings, and the size
    /// moves monotonically as `t` sweeps 0..1 (the property a snap-at-0.5 implementation would
    /// break: this asserts a continuous shrink, not a jump).
    #[test]
    fn lerp_is_monotonic_and_bounded_across_the_whole_sweep() {
        let (src_w, src_h, col_w) = (1500.0f32, 300.0f32, 900.0f32);
        let mut prev_h = fit(LogoRung::lerp(Hero, Compact, 0.0), src_w, src_h, col_w).1;
        for i in 1..=10 {
            let t = i as f32 / 10.0;
            let (w, h) = fit(LogoRung::lerp(Hero, Compact, t), src_w, src_h, col_w);
            assert!(w.is_finite() && h.is_finite(), "t={t} produced {w}x{h}");
            assert!(h <= theme::logo::HERO_H_MAX + 1e-3, "t={t} broke the wider ceiling at {h}");
            assert!(h <= prev_h + 1e-3, "t={t} grew from {prev_h} to {h}, not monotonic shrinking");
            prev_h = h;
        }
        assert!(
            (prev_h - theme::logo::COMPACT_H_MAX.min(prev_h + 1e-3)).abs() < 5.0
                || prev_h <= theme::logo::COMPACT_H_MAX + 1e-3,
            "t=1 must land at/under the Compact ceiling, got {prev_h}"
        );
    }

    /// `lerp` clamps `t` outside `[0, 1]` rather than extrapolating past either endpoint — a
    /// spring can overshoot its target for a frame (this app's springs are critically damped and
    /// should not, but a caller passing a raw un-clamped progress value is an easy mistake).
    #[test]
    fn lerp_clamps_t_outside_zero_one() {
        let (src_w, src_h, col_w) = (1500.0f32, 300.0f32, 900.0f32);
        let below = fit(LogoRung::lerp(Hero, Compact, -0.5), src_w, src_h, col_w);
        let at_0 = fit(LogoRung::lerp(Hero, Compact, 0.0), src_w, src_h, col_w);
        assert_eq!(below, at_0, "t<0 must clamp to t=0");
        let above = fit(LogoRung::lerp(Hero, Compact, 1.5), src_w, src_h, col_w);
        let at_1 = fit(LogoRung::lerp(Hero, Compact, 1.0), src_w, src_h, col_w);
        assert_eq!(above, at_1, "t>1 must clamp to t=1");
    }

    /// Use Text Titles (home-details slice): a text-only title never asks the source for the
    /// clearLogo and draws the title as text; the default asks for the logo first.
    #[test]
    fn a_text_only_title_asks_for_no_logo() {
        use std::cell::Cell;
        use nj_machine::machine::PosterKey;
        thread_local! { static ASKED: Cell<u32> = const { Cell::new(0) }; }
        struct Count;
        impl crate::ui::tex::Source for Count {
            fn probe(&self, _: u16, _: &str, _: i32, _: i32, _: bool) -> Option<PosterKey> { None }
            fn warm(&self, _: u16, _: &str, _: i32, _: i32, _: bool) -> crate::ui::tex::Warm { crate::ui::tex::Warm::Known }
            fn logo(&self, _: u16, _: &str) -> Option<PosterKey> {
                ASKED.with(|a| a.set(a.get() + 1));
                None
            }
            fn logo_warm(&self, _: u16, _: &str) -> crate::ui::tex::Warm { crate::ui::tex::Warm::Known }
            fn unresident(&self, _: PosterKey, _: bool) {}
            fn idle(&self) -> bool { true }
        }
        static SOURCE: Count = Count;
        crate::ui::tex::install(&SOURCE);
        let measure = crate::ui::fixture::FixtureMeasure;
        let band = Rect::new(0.0, 0.0, 400.0, 130.0);
        let draw = |text: bool| crate::ui::draw_census::capture_runs(|| {
            HeroLogo::new(1, "42", "A Title", Hero).text_only(text).draw(Painter::recording(), band, &measure)
        });
        let runs = draw(true);
        assert_eq!(ASKED.with(Cell::get), 0, "no logo asked for");
        assert!(runs.iter().any(|r| r.text == "A Title"), "{runs:?}");
        draw(false);
        assert_eq!(ASKED.with(Cell::get), 1, "the default asks for the logo");
    }

    /// A clear logo is artwork: both draws pass it unchanged, never through a mode's warm or cool
    /// text ink (Litefin draws hero logos untinted). Read from the source, so the contained draw
    /// is covered too; the one other textured draw is the drop shadow's copies, in its own ink
    /// ([`a_light_canvas_drops_a_shadow_under_the_hero_logo`] reads the recorded tints).
    #[test]
    fn a_clear_logo_is_drawn_untinted() {
        let draws: Vec<&str> = include_str!("hero_logo.rs").lines().filter(|l| l.trim_start().starts_with("p.tex(")).collect();
        let (shadow, logo): (Vec<&str>, Vec<&str>) = draws.iter().partition(|l| l.trim_end().ends_with(", shadow);"));
        assert_eq!((logo.len(), shadow.len()), (2, 1), "{draws:?}");
        assert!(logo.iter().all(|l| l.trim_end().ends_with("theme::TINT_WHITE);")), "{draws:?}");
    }

    /// theme-light slice: **Frost's and Paper's hero logo casts `.hero-logo`'s drop shadow.** Under
    /// Home's clearLogo they draw copies of the logo's texture in their ink (`rgba(27,44,56,.4)`,
    /// `rgba(51,42,31,.4)`), dropped 2 px and spread around that point, then the logo itself last,
    /// at its own place and untinted; Black, a dark mode, Light Tinted and Light Classic, whose
    /// stylesheets give it none, draw the logo alone.
    #[test]
    fn a_light_canvas_drops_a_shadow_under_the_hero_logo() {
        use crate::ui::draw_census::capture_prims;
        use crate::ui::theme::Mode;
        use nj_machine::machine::PosterKey;
        struct One;
        impl crate::ui::tex::Source for One {
            fn probe(&self, _: u16, _: &str, _: i32, _: i32, _: bool) -> Option<PosterKey> { None }
            fn warm(&self, _: u16, _: &str, _: i32, _: i32, _: bool) -> crate::ui::tex::Warm { crate::ui::tex::Warm::Known }
            fn logo(&self, _: u16, _: &str) -> Option<PosterKey> { Some(PosterKey(0)) }
            fn logo_warm(&self, _: u16, _: &str) -> crate::ui::tex::Warm { crate::ui::tex::Warm::Known }
            fn unresident(&self, _: PosterKey, _: bool) {}
            fn idle(&self) -> bool { true }
        }
        struct Up;
        impl crate::ui::tex::Uploader for Up {
            fn upload(&mut self, d: &crate::ui::tex::Decoded) -> crate::ui::tex::Tex { crate::ui::tex::Tex { id: 7, w: d.w, h: d.h } }
            fn warm(&mut self, _: crate::ui::tex::Tex) {}
            fn free(&mut self, _: crate::ui::tex::Tex) {}
        }
        static SOURCE: One = One;
        crate::ui::tex::install(&SOURCE);
        crate::ui::tex::reset_for_test(1 << 20);
        // a 5:1 wordmark, resident as texture 7
        let rgba = vec![0xff; 50 * 10 * 4].into_boxed_slice();
        crate::ui::tex::accept(crate::ui::tex::PosterReady { key: PosterKey(0), result: Ok(crate::ui::tex::Decoded { w: 50, h: 10, rgba }) });
        let mut budget = crate::ui::frame::Budget::new();
        budget.begin_frame(0);
        let mut present = nj_machine::present::Present::new();
        let mut handle = nj_machine::machine::PresentHandle::of(&mut present);
        crate::ui::tex::prepare(&mut budget, &mut Up, &mut handle, || 0);
        let measure = crate::ui::fixture::FixtureMeasure;
        let band = Rect::new(180.0, 300.0, 400.0, band_h(Hero));
        let tint = |v: &[u64]| -> [f32; 4] { std::array::from_fn(|i| f32::from_bits(v[v.len() - 4 + i] as u32)) };
        let draws = |mode| {
            let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, mode, false, false);
            let prims = capture_prims(|| HeroLogo::new(1, "42", "A Title", Hero).draw(Painter::recording(), band, &measure));
            prims.into_iter().filter(|p| p.tag == 12).map(|p| (p.at, tint(&p.values))).collect::<Vec<_>>()
        };
        let (w, h) = fit(Hero, 50.0, 10.0, band.w);
        let logo = place(band, w, h, HAlign::Left);
        for (mode, ink) in [(Mode::Frost, [27u8, 44, 56]), (Mode::Paper, [51, 42, 31])] {
            let d = draws(mode);
            assert_eq!(d.len(), 1 + LOGO_SHADOW_TAPS.len(), "{mode:?}: the shadow's copies and the logo: {d:?}");
            assert_eq!(d.last().copied(), Some((logo, theme::TINT_WHITE)), "{mode:?}: the logo last, untinted");
            let want = ink.map(|c| f32::from(c) / 255.0);
            let taps = LOGO_SHADOW_TAPS.len() as f32;
            let mut centre = (0.0, 0.0);
            for (r, t) in &d[..LOGO_SHADOW_TAPS.len()] {
                assert!(t[..3].iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-6) && t[3] > 0.0 && t[3] <= 0.4, "{mode:?}: {t:?}");
                assert_eq!((r.w, r.h), (logo.w, logo.h), "{mode:?}: a copy of the logo");
                centre = (centre.0 + r.x / taps, centre.1 + r.y / taps);
            }
            assert!((centre.0 - logo.x).abs() < 1e-3 && (centre.1 - logo.y - 2.0).abs() < 1e-3, "{mode:?}: dropped 2 px: {centre:?}");
        }
        for mode in [Mode::Black, Mode::Ember, Mode::TintedLight, Mode::ClassicLight] {
            assert_eq!(draws(mode), [(logo, theme::TINT_WHITE)], "{mode:?}: the logo alone");
        }
    }
}
