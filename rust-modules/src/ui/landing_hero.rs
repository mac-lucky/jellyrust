//! Litefin's immersive hero (`docs/litefin-look.md` 4.1) as pure geometry: the backdrop box, the
//! two alpha masks that fade it into the black page, the Ken Burns zoom and the bottom-anchored
//! content block. Pure so the renderer (`screens::home`, `widgets::hero_backdrop`) and the
//! legibility table (`widgets_hero_text_tests`) read one definition.

use super::consts::{content_left, SCR_W};
use super::Rect;

/// The hero's height; Home's rows overlap its lower 450.
pub(crate) const HEIGHT: f32 = 972.0;
/// The backdrop box: anchored right, 65% of the width, the hero's full height.
pub(crate) const ART: Rect = Rect::new(0.35 * SCR_W, 0.0, 0.65 * SCR_W, HEIGHT);
/// Ken Burns: the active slide's box grows from 1 to this scale about its centre, linearly over
/// [`ZOOM_S`] seconds.
pub(crate) const ZOOM_MAX: f32 = 1.08;
pub(crate) const ZOOM_S: f32 = 12.0;

/// The content block's left edge (the content edge, the rail's 100 when it shows, plus 80 of
/// padding; `.hero-content`'s `margin-left` is the rail's width only while the rail shows) and the
/// line its bottom rests on (the slide's 470 of bottom padding).
#[inline]
pub(crate) fn text_x() -> f32 {
    content_left() + 80.0
}
pub(crate) const TEXT_BOTTOM: f32 = HEIGHT - 470.0;
/// The block, top to bottom: the logo box (a logo is contained in it, bottom-aligned), the meta
/// line's 20.8 px at line-height 1.5, the synopsis' 20 px lines at 1.5, each with its gap below.
pub(crate) const LOGO_W: f32 = 400.0;
pub(crate) const LOGO_H: f32 = 130.0;
pub(crate) const LOGO_GAP: f32 = 16.0;
pub(crate) const META_LH: f32 = 31.2;
pub(crate) const META_GAP: f32 = 16.0;
pub(crate) const SYN_LH: f32 = 30.0;
pub(crate) const SYN_LINES: usize = 3;
pub(crate) const SYN_GAP: f32 = 20.0;
/// The synopsis' width: 70% of the slide's 1440 inner width.
pub(crate) const SYN_W: f32 = 1008.0;

/// Where the logo box's top sits over a synopsis of `lines` lines: the block is bottom-anchored.
pub(crate) const fn logo_top(lines: usize) -> f32 {
    TEXT_BOTTOM - SYN_GAP - lines as f32 * SYN_LH - META_GAP - META_LH - LOGO_GAP - LOGO_H
}

/// The horizontal mask across the box, `(u, alpha)` from its left edge: the art is gone at the
/// left edge and whole from 92%.
pub(crate) const MASK_X: [(f32, f32); 9] = [
    (0.0, 0.0),
    (0.08, 0.02),
    (0.18, 0.10),
    (0.30, 0.26),
    (0.44, 0.48),
    (0.58, 0.70),
    (0.70, 0.86),
    (0.82, 0.96),
    (0.92, 1.0),
];
/// The vertical mask down the slide, `(v, alpha)`: whole to 35%, gone from 96%.
pub(crate) const MASK_Y: [(f32, f32); 7] = [
    (0.0, 1.0),
    (0.35, 1.0),
    (0.48, 0.96),
    (0.62, 0.75),
    (0.76, 0.38),
    (0.88, 0.08),
    (0.96, 0.0),
];

/// A mask's alpha at `t`, linear between its stops and clamped to its ends.
pub(crate) fn mask(stops: &[(f32, f32)], t: f32) -> f32 {
    let (first, last) = (stops[0], stops[stops.len() - 1]);
    if t <= first.0 {
        return first.1;
    }
    stops
        .windows(2)
        .find(|w| t <= w[1].0)
        .map(|w| w[0].1 + (w[1].1 - w[0].1) * (t - w[0].0) / (w[1].0 - w[0].0))
        .unwrap_or(last.1)
}

/// The backdrop box at Ken Burns scale `zoom`.
pub(crate) fn art_box(zoom: f32) -> Rect {
    ART.scaled(zoom)
}

/// The Ken Burns scale `t` seconds into a slide.
pub(crate) fn zoom_at(t: f32) -> f32 {
    1.0 + (ZOOM_MAX - 1.0) * (t / ZOOM_S).clamp(0.0, 1.0)
}

/// How much of the backdrop reaches the page at `(x, y)` (slide coordinates) when the box is at
/// `zoom`: the horizontal mask rides the box, the vertical one the slide. 0 outside the box.
pub(crate) fn art_alpha(x: f32, y: f32, zoom: f32) -> f32 {
    let b = art_box(zoom);
    if x < b.x || x > b.x + b.w {
        return 0.0;
    }
    mask(&MASK_X, (x - b.x) / b.w) * mask(&MASK_Y, y / HEIGHT)
}

// ---- home-layouts slice: Litefin's four hero styles and Compact Mode (`styles/hero-carousel.css`)
// as geometry. `Geom::of(Style::ImmersivePerformance, false)` is the hero above, constant for
// constant, and the renderer draws it through the same code as before.

/// Hero Style, as the hero draws it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Style {
    /// A framed card inset from the page, the rows under it.
    Banner,
    /// The full-width picture, the rows under it.
    SemiImmersive,
    /// The full-width picture under the rows' top.
    Immersive,
    /// The picture on the right 65%, under the rows' top.
    #[default]
    ImmersivePerformance,
}

/// One hero's geometry in screen pixels (Home's page at rest).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Geom {
    pub(crate) style: Style,
    pub(crate) compact: bool,
    /// The slide's canvas: the whole hero, or the banner's card inside its border.
    pub(crate) slide: Rect,
    /// The backdrop's box at zoom 1.
    pub(crate) art: Rect,
    /// `object-position`'s vertical share for a picture taller than its box (0 rides the top).
    pub(crate) crop_y: f32,
    /// The horizontal mask across the box (immersive-performance only).
    pub(crate) mask_x: Option<&'static [(f32, f32)]>,
    /// The vertical mask down the slide: over the picture and the vignette in the immersive
    /// styles, over the picture alone in the semi-immersive one.
    pub(crate) mask_y: Option<&'static [(f32, f32)]>,
    /// The vignette's own vertical mask (semi-immersive's `.hero-item::before`).
    pub(crate) vignette_y: Option<&'static [(f32, f32)]>,
    pub(crate) text_x: f32,
    /// The content block's foot: the slide's bottom less its padding.
    pub(crate) text_bottom: f32,
    pub(crate) logo_h: f32,
    pub(crate) logo_gap: f32,
    pub(crate) meta_gap: f32,
    pub(crate) syn_sz: std::os::raw::c_int,
    pub(crate) syn_lh: f32,
    pub(crate) syn_lines: usize,
    pub(crate) syn_gap: f32,
    pub(crate) syn_w: f32,
    /// The text title's rung where there is no logo.
    pub(crate) title_sz: std::os::raw::c_int,
    /// The pager's right edge and its dots' foot.
    pub(crate) dots_right: f32,
    pub(crate) dots_foot: f32,
    /// Where Home's rows begin (`.home-rows`' top, before its own padding).
    pub(crate) rows_top: f32,
}

/// The compact immersive slide's vertical mask (`.immersive.compact .hero-item`).
pub(crate) const MASK_Y_COMPACT: [(f32, f32); 7] =
    [(0.0, 1.0), (0.30, 1.0), (0.44, 0.95), (0.58, 0.70), (0.72, 0.32), (0.84, 0.06), (0.94, 0.0)];
/// The semi-immersive backdrop's fade into the page, and its compact one.
pub(crate) const MASK_Y_SEMI: [(f32, f32); 8] =
    [(0.0, 1.0), (0.25, 1.0), (0.40, 0.96), (0.54, 0.82), (0.68, 0.58), (0.80, 0.30), (0.92, 0.08), (1.0, 0.0)];
pub(crate) const MASK_Y_SEMI_COMPACT: [(f32, f32); 8] =
    [(0.0, 1.0), (0.20, 1.0), (0.35, 0.95), (0.50, 0.80), (0.65, 0.54), (0.78, 0.28), (0.90, 0.06), (1.0, 0.0)];
/// The semi-immersive vignette's own fall-off below the text, and its compact one.
pub(crate) const VIGNETTE_Y_SEMI: [(f32, f32); 6] = [(0.0, 1.0), (0.65, 1.0), (0.76, 0.92), (0.86, 0.45), (0.94, 0.08), (1.0, 0.0)];
pub(crate) const VIGNETTE_Y_SEMI_COMPACT: [(f32, f32); 6] =
    [(0.0, 1.0), (0.62, 1.0), (0.74, 0.90), (0.86, 0.45), (0.94, 0.08), (1.0, 0.0)];
/// The banner's bottom shade over its picture (`.banner .hero-item::after` over the slide's lower
/// 42%: black 0.9 at the foot, 0.5 a fifth up, none from 80% up), `(v down the slide, alpha)`.
pub(crate) const BANNER_SHADE: [(f32, f32); 4] = [(0.0, 0.0), (1.0 - 0.42 * 0.8, 0.0), (1.0 - 0.42 * 0.2, 0.5), (1.0, 0.9)];
/// The banner card: 90 from the top, 75 from the page's sides (beside the 100 rail when it shows),
/// a 4 px border.
pub(crate) const BANNER_TOP: f32 = 90.0;
#[inline]
pub(crate) fn banner_x() -> f32 {
    content_left() + 75.0
}
pub(crate) const BANNER_BORDER: f32 = 4.0;

impl Geom {
    /// Litefin's hero in `style`, compact or not.
    pub(crate) fn of(style: Style, compact: bool) -> Geom {
        use crate::ui::theme::size;
        let full = |h: f32| Rect::new(0.0, 0.0, SCR_W, h);
        // the immersive pair's content block: 470 of padding under it (570 compact)
        let (text_bottom, logo_h, gap, syn_sz, syn_lh, lines, syn_gap, title_sz, dots_foot, rows_top) = if compact {
            (HEIGHT - 570.0, 110.0, 12.0, size::lf::S18, 27.6, 2, 14.0, size::lf::S40, HEIGHT - 530.0, HEIGHT - 550.0)
        } else {
            (TEXT_BOTTOM, LOGO_H, LOGO_GAP, size::lf::S20, SYN_LH, SYN_LINES, SYN_GAP, size::lf::S51, HEIGHT - 430.0,
                HEIGHT - 450.0)
        };
        let immersive = Geom {
            style,
            compact,
            slide: full(HEIGHT),
            art: full(HEIGHT),
            crop_y: 0.15,
            mask_x: None,
            mask_y: Some(if compact { &MASK_Y_COMPACT } else { &MASK_Y }),
            vignette_y: None,
            text_x: text_x(),
            text_bottom,
            logo_h,
            logo_gap: gap,
            meta_gap: gap,
            syn_sz,
            syn_lh,
            syn_lines: lines,
            syn_gap,
            syn_w: SYN_W,
            title_sz,
            dots_right: SCR_W - 80.0,
            dots_foot,
            rows_top,
        };
        // the default block (`.hero-logo-container` 130 + 24, `.hero-meta-row` + 24, a 22.4 px
        // synopsis of 3 lines + 40, the 64 px title) in the 1440 the block's padding leaves
        let plain = Geom { logo_h: LOGO_H, logo_gap: 24.0, meta_gap: 24.0, syn_sz: size::lf::S22, syn_lh: 33.6, syn_lines: 3,
            syn_gap: 40.0, syn_w: 1440.0, title_sz: size::lf::S64, crop_y: 0.0, mask_y: None, ..immersive };
        match style {
            Style::ImmersivePerformance => Geom { art: ART, crop_y: if compact { 0.2 } else { 0.0 }, mask_x: Some(&MASK_X), ..immersive },
            Style::Immersive => immersive,
            Style::SemiImmersive => {
                let h = if compact { 540.0 } else { 756.0 };
                Geom {
                    slide: full(h),
                    art: full(h),
                    crop_y: if compact { 0.2 } else { 0.0 },
                    mask_y: Some(if compact { &MASK_Y_SEMI_COMPACT } else { &MASK_Y_SEMI }),
                    vignette_y: Some(if compact { &VIGNETTE_Y_SEMI_COMPACT } else { &VIGNETTE_Y_SEMI }),
                    text_bottom: h - if compact { 80.0 } else { 120.0 },
                    title_sz: if compact { size::DISPLAY } else { size::lf::S64 },
                    dots_foot: h - 40.0,
                    rows_top: h,
                    ..plain
                }
            }
            Style::Banner => {
                let h = if compact { 432.0 } else { 648.0 };
                let w = SCR_W - banner_x() - 75.0 - 2.0 * BANNER_BORDER;
                let slide = Rect::new(banner_x() + BANNER_BORDER, BANNER_TOP + BANNER_BORDER, w, h);
                let base = Geom {
                    slide,
                    art: slide,
                    text_x: slide.x + 80.0,
                    text_bottom: slide.y + h - if compact { 80.0 } else { 120.0 },
                    dots_right: slide.x + w - if compact { 30.0 } else { 40.0 },
                    dots_foot: slide.y + h - if compact { 20.0 } else { 30.0 },
                    rows_top: BANNER_TOP + h + 2.0 * BANNER_BORDER + if compact { 20.0 } else { 30.0 },
                    ..plain
                };
                if compact {
                    Geom { logo_h: 110.0, logo_gap: 12.0, syn_sz: size::lf::S18, syn_lh: 27.6, syn_lines: 2, syn_gap: 20.0,
                        title_sz: size::lf::S35, ..base }
                } else {
                    base
                }
            }
        }
    }

    /// The hero every build before Hero Style drew.
    pub(crate) fn is_default(&self) -> bool {
        self.style == Style::ImmersivePerformance && !self.compact
    }

    /// Where the logo box's top sits over a synopsis of `lines` lines ([`logo_top`]'s rule).
    pub(crate) fn logo_top(&self, lines: usize) -> f32 {
        self.text_bottom - self.syn_gap - lines as f32 * self.syn_lh - self.meta_gap - META_LH - self.logo_gap - self.logo_h
    }

    /// The backdrop's box at Ken Burns scale `zoom`; the banner's stays its card (its picture
    /// zooms inside it).
    pub(crate) fn art_box(&self, zoom: f32) -> Rect {
        if self.style == Style::Banner { self.art } else { self.art.scaled(zoom) }
    }

    /// Below this page offset nothing of the hero's picture reaches the page.
    pub(crate) fn art_end(&self) -> f32 {
        match self.mask_y {
            Some(stops) if self.style != Style::SemiImmersive => self.slide.y + stops[stops.len() - 1].0 * self.slide.h,
            _ => self.slide.y + self.slide.h + if self.style == Style::Banner { BANNER_BORDER } else { 0.0 },
        }
    }
}
// ---- end home-layouts slice

/// The width of the detail page's narrative column (`ui::route_screen`).
pub(crate) const COL_W: f32 = 660.0;
/// The field strength a bound preview raises the detail hero to, mirrored for `ui`.
///
/// The player publishes the same number as `player::preview::PREVIEW_FIELD` (its `View::field` once
/// a picture is up). `player` may not name `ui` and `ui` may not name `player`, so each owns a copy
/// and `screens::detail`'s `preview_plane_tests` pin them equal.
pub(crate) const PREVIEW_FIELD: f32 = 1.35;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_masks_hold_their_stops_and_clamp_at_both_ends() {
        for (t, a) in MASK_X.iter().chain(MASK_Y.iter()) {
            assert!((0.0..=1.0).contains(a), "{t}: {a}");
        }
        assert_eq!(mask(&MASK_X, -1.0), 0.0);
        assert_eq!(mask(&MASK_X, 0.30), 0.26);
        assert!((mask(&MASK_X, 0.37) - 0.37).abs() < 1e-6, "halfway between 0.26 and 0.48");
        assert_eq!(mask(&MASK_X, 0.95), 1.0);
        assert_eq!(mask(&MASK_Y, 0.2), 1.0);
        assert_eq!(mask(&MASK_Y, 0.96), 0.0);
        assert_eq!(mask(&MASK_Y, 2.0), 0.0);
    }

    #[test]
    fn the_box_zooms_about_its_centre_and_the_x_mask_rides_it() {
        assert_eq!(art_box(1.0), Rect::new(672.0, 0.0, 1248.0, 972.0));
        let z = art_box(ZOOM_MAX);
        assert!((z.x + z.w * 0.5 - (ART.x + ART.w * 0.5)).abs() < 1e-3);
        assert_eq!(zoom_at(0.0), 1.0);
        assert!((zoom_at(6.0) - 1.04).abs() < 1e-6);
        assert_eq!(zoom_at(60.0), ZOOM_MAX);
        // the text side of the box is page ground; the zoomed box reaches further left
        assert_eq!(art_alpha(600.0, 300.0, 1.0), 0.0);
        assert!(art_alpha(z.x + 200.0, 300.0, ZOOM_MAX) > 0.0);
        assert_eq!(art_alpha(1800.0, 950.0, 1.0), 0.0, "the slide's foot is page ground");
    }

    /// home-layouts slice: the default hero is the constants above, and every style's block rests
    /// on its own line above the rows it seats, its pager inside its slide.
    #[test]
    fn every_hero_style_lays_its_block_above_its_rows() {
        let d = Geom::of(Style::ImmersivePerformance, false);
        assert!(d.is_default() && Geom::of(Style::default(), false) == d);
        assert_eq!((d.slide.h, d.art, d.text_x, d.text_bottom, d.logo_h, d.rows_top), (HEIGHT, ART, text_x(), TEXT_BOTTOM, LOGO_H, HEIGHT - 450.0));
        assert_eq!(d.logo_top(SYN_LINES), logo_top(SYN_LINES));
        assert_eq!(d.art_end(), MASK_Y[MASK_Y.len() - 1].0 * HEIGHT);
        assert_eq!(d.art_box(1.0), art_box(1.0));
        let rows = |style, compact| Geom::of(style, compact).rows_top;
        assert_eq!([rows(Style::Banner, false), rows(Style::Banner, true)], [776.0, 550.0], "under the card and its margin");
        assert_eq!([rows(Style::SemiImmersive, false), rows(Style::SemiImmersive, true)], [756.0, 540.0], "under the picture");
        assert_eq!([rows(Style::Immersive, false), rows(Style::Immersive, true)], [522.0, 422.0], "450 and 550 over its foot");
        assert_eq!(rows(Style::ImmersivePerformance, true), 422.0);
        for style in [Style::Banner, Style::SemiImmersive, Style::Immersive, Style::ImmersivePerformance] {
            for compact in [false, true] {
                let g = Geom::of(style, compact);
                let block = g.logo_top(g.syn_lines);
                assert!(block > g.slide.y, "{style:?} {compact}: the block starts inside the slide ({block})");
                assert!(g.text_bottom <= g.rows_top, "{style:?} {compact}: and ends above the rows");
                assert_eq!(block + g.logo_h + g.logo_gap + META_LH + g.meta_gap + g.syn_lines as f32 * g.syn_lh + g.syn_gap, g.text_bottom);
                assert!(g.dots_right <= g.slide.x + g.slide.w && g.dots_foot <= g.slide.y + g.slide.h, "{style:?} {compact}: the pager");
                assert!(g.art_end() <= g.slide.y + g.slide.h + BANNER_BORDER);
            }
        }
        let banner = Geom::of(Style::Banner, false);
        assert_eq!((banner.slide.x, banner.slide.y, banner.slide.x + banner.slide.w), (179.0, 94.0, 1841.0), "75 in beside the rail, 90 down");
        assert_eq!(banner.art_box(1.08), banner.art, "the banner's card holds while its picture zooms");
    }

    #[test]
    fn the_block_rests_on_its_line() {
        // 1, 2 or 3 synopsis lines: the block grows upward from the same bottom
        assert_eq!(logo_top(3) + LOGO_H + LOGO_GAP + META_LH + META_GAP + 3.0 * SYN_LH + SYN_GAP, TEXT_BOTTOM);
        assert!(logo_top(1) > logo_top(3));
    }
}
