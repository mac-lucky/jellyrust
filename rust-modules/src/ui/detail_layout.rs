//! Shared detail hero geometry: Litefin's `posterLeft` split (`docs/litefin-look.md` 5), also read
//! by the safe-area audit, and its three other details layouts ([`Layout`], details-features
//! slice): `posterRight` mirrors the poster and the column, the two cinematic backdrop layouts draw
//! no poster and set the column over the backdrop from 16vh, centred or left aligned.
//!
//! The split is padded 60 at the sides and 5% of the page width (91) at the top, so the poster's
//! left edge is x=160 (the 100px rail plus 60). The info column runs from the poster's right edge
//! plus 40 to the right padding, which stops at the overscan keep-out ([`MARGIN_X`]) rather than at
//! Litefin's 60: 36px narrower than the web client, and every logo, title and control stays inside
//! [`crate::ui::consts::SAFE`].
use super::consts::{content_left, MARGIN_X, SCR_W};
use super::theme;
use super::widgets::{LfPlate, PillTone, ACTION_D};
use super::Rect;
#[cfg(test)]
use super::consts::{MARGIN_Y, SCR_H};

/// The split's side padding and its left edge, x=160 beside the rail (5 Split). content-edge
/// slice: the split, the column and the title's measure follow this frame's content edge, so they
/// are functions; the column's right edge stays at the keep-out.
pub(crate) const SPLIT_PAD: f32 = 60.0;
#[inline]
pub(crate) fn split_x() -> f32 {
    content_left() + SPLIT_PAD
}
/// The split's top padding: 5% of the page width right of the rail (5 Split, "91"; 96 with the
/// rail hidden, the page then the screen's width).
#[inline]
pub(crate) fn split_top() -> f32 {
    0.05 * (SCR_W - content_left())
}
/// Air under the split before the first section (5 Split, 40 below).
pub(crate) const SPLIT_BOTTOM: f32 = 40.0;
/// The poster's width and its gap to the info column (5 Poster).
pub(crate) const POSTER_W: f32 = 420.0;
pub(crate) const POSTER_GAP: f32 = 40.0;
/// The info column's left and right edges.
#[inline]
pub(crate) fn info_x() -> f32 {
    split_x() + POSTER_W + POSTER_GAP
}
pub(crate) const INFO_R: f32 = SCR_W - MARGIN_X;
#[inline]
pub(crate) fn info_w() -> f32 {
    INFO_R - info_x()
}
/// The clear logo's box at the column's top-right corner, `contain`ed (5 Info column).
pub(crate) const LOGO_W: f32 = 280.0;
pub(crate) const LOGO_H: f32 = 100.0;
/// The title's measure: 60% of the column (5, `.details-title` max-width).
#[inline]
pub(crate) fn title_w() -> f32 {
    info_w() * 0.6
}
/// Line boxes: the title's 1.1, the overview's 1.5 (5, 2.2).
pub(crate) const TITLE_LEAD: f32 = theme::size::lf::S56 as f32 * 1.1;
pub(crate) const TITLE_LINES: usize = 2;
pub(crate) const OVERVIEW_LEAD: f32 = theme::size::lf::S24 as f32 * 1.5;
/// Below the title (12), the episode line, the meta row (16) and the actions row (44).
const TITLE_GAP: f32 = 12.0;
pub(crate) const EPISODE_H: f32 = theme::size::lf::S29 as f32 * 1.5;
/// The original title's line box, under the title when it differs (5 Info column, 28/500).
pub(crate) const ORIGINAL_H: f32 = theme::size::lf::S28 as f32 * 1.5;
pub(crate) const META_H: f32 = theme::size::lf::S22 as f32 * 1.5;
const META_GAP: f32 = 16.0;
const ACTIONS_GAP: f32 = 44.0;
/// The focused control's name floats 18 below the row; the band under the row that keeps it, with
/// the air Litefin leaves between that name and the tagline (about 50 from the row in the
/// reference shot), so the floating name never touches the text under it.
pub(crate) const ACTION_LABEL_DY: f32 = 18.0;
const ACTION_LABEL_AIR: f32 = 16.0;
const ACTION_LABEL_BAND: f32 = ACTION_LABEL_DY + theme::size::lf::S18 as f32 * 1.5 + ACTION_LABEL_AIR;
/// sidebar-features slice: a row with no name under it keeps 24 less of that band, Litefin's
/// `.tooltips-disabled .details-actions` margin being 20 where the named row's is 44.
const UNNAMED_LIFT: f32 = 44.0 - 20.0;
/// Tagline (12 below it) and the Show more pill 12 under the overview.
pub(crate) const TAGLINE_H: f32 = theme::size::lf::S22 as f32 * 1.5;
const TAGLINE_GAP: f32 = 12.0;
const MORE_GAP: f32 = 12.0;

/// Where a scrolled-to section comes to rest: 40 below the top (2.4 Vertical scroll focus offset),
/// held at the overscan keep-out.
pub(crate) const TOP_MARGIN: f32 = if 40.0 > super::consts::MARGIN_Y { 40.0 } else { super::consts::MARGIN_Y };

/// The top of the hero logo's spot while a trailer plays in the background (its left is the
/// column's, [`info_x`]), independent of scroll. Sits inside the safe-area margins.
#[inline]
pub(crate) fn preview_logo_y() -> f32 {
    split_top()
}
/// Keeps a wide wordmark from reaching toward the center of the screen once it has shrunk.
pub(crate) const PREVIEW_LOGO_MAX_W: f32 = 480.0;

/// The clear logo's band at `t` of its travel from the column's top-right box (0) to the preview's
/// top-left spot (1), whose band is `compact_h` tall.
#[cfg(test)]
pub(crate) fn logo_band(t: f32, compact_h: f32) -> Rect {
    logo_band_from(Rect::new(INFO_R - LOGO_W, split_top(), LOGO_W, LOGO_H), info_x(), t, compact_h)
}

/// The clear logo's band at `t` of its travel from its box at rest, `start` (0, the chain's
/// [`HeroChain::logo`]), to the preview's top-left spot at the column's left edge `to_x` (1).
pub(crate) fn logo_band_from(start: Rect, to_x: f32, t: f32, compact_h: f32) -> Rect {
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    Rect::new(lerp(start.x, to_x), lerp(start.y, preview_logo_y()), lerp(start.w, PREVIEW_LOGO_MAX_W), lerp(start.h, compact_h))
}

/// `band` narrowed to a logo `w` wide, at the logo's place at `t` of the travel: aligned in its box
/// at rest by `align` (1 right, the top-right box's; 0 left; 0.5 centred), left-aligned in the
/// preview spot, and the band's slack spent in step with `t` between them, so a logo narrower than
/// the band glides rather than flipping edges halfway.
pub(crate) fn logo_slide(band: Rect, w: f32, t: f32, align: f32) -> Rect {
    let w = w.min(band.w);
    Rect::new(band.x + (band.w - w) * align * (1.0 - t.clamp(0.0, 1.0)), band.y, w, band.h)
}

// ---- details-features slice: Litefin's four details layouts and the logo set as the title
/// Litefin's details layouts (`pref:detailsLayout`, `styles/details.css` `.layout-*`), as the hero
/// lays them out.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Layout {
    /// The poster on the left, the column beside it: the page every build drew.
    #[default]
    PosterLeft,
    /// `flex-direction: row-reverse`: the column on the left, the poster 40 to its right, its right
    /// edge on the column's old one.
    PosterRight,
    /// No poster; the column centred over the backdrop from 16vh (`.layout-backdrop-minimal`).
    BackdropMinimal,
    /// No poster; the column left aligned over the backdrop from 16vh (`.layout-backdrop-left`).
    BackdropLeft,
}

/// The backdrop layouts' top padding: 16vh.
const BACKDROP_TOP: f32 = 0.16 * super::consts::SCR_H;
/// ...and the air under their split: `margin-bottom: 20px`.
const BACKDROP_BOTTOM: f32 = 20.0;
/// The actions row's `margin-top: 12px` in the backdrop layouts.
const BACKDROP_ACTIONS_GAP: f32 = 12.0;
/// The overview's `margin-top: 24px` in the backdrop layouts; the left aligned one also cuts the
/// actions row's 44 below to 24 (its tooltip band stays whole here, so the overview keeps the 4 that
/// leaves).
const BACKDROP_OVERVIEW_GAP: f32 = 24.0;
const BACKDROP_LEFT_OVERVIEW_GAP: f32 = BACKDROP_OVERVIEW_GAP - (44.0 - 24.0);
/// The logo set as the title (`.details-title-logo`): at most 360 x 140 in the poster layouts and
/// 540 x 220 in the backdrop ones (`_loadLogoAsync`'s `maxW`, inside the CSS's 600), 24 above the
/// rows under it. The band is the whole box, the logo `contain`ed at its bottom (`align-items:
/// flex-end`), where Litefin sizes the box to the logo once it loads: a landing here moves nothing.
pub(crate) const LOGO_TITLE: (f32, f32) = (360.0, 140.0);
pub(crate) const BACKDROP_LOGO_TITLE: (f32, f32) = (540.0, 220.0);
const LOGO_TITLE_GAP: f32 = 24.0;
/// The backdrop layouts' text title: 4rem, at most 90% of the column (`.layout-backdrop-* .details-title`).
pub(crate) const BACKDROP_TITLE_SZ: std::os::raw::c_int = theme::size::lf::S64;
pub(crate) const BACKDROP_TITLE_LEAD: f32 = BACKDROP_TITLE_SZ as f32 * 1.1;

impl Layout {
    /// A cinematic backdrop layout: no poster, the logo as the title.
    pub(crate) fn cinematic(self) -> bool {
        matches!(self, Self::BackdropMinimal | Self::BackdropLeft)
    }
    /// The column's blocks centred on it (`align-items: center`).
    pub(crate) fn centred(self) -> bool {
        self == Self::BackdropMinimal
    }
    /// The split's top edge.
    pub(crate) fn top(self) -> f32 {
        if self.cinematic() { BACKDROP_TOP } else { split_top() }
    }
    /// The info column's left and right edges.
    pub(crate) fn column(self) -> (f32, f32) {
        match self {
            Self::PosterLeft => (info_x(), INFO_R),
            Self::PosterRight => (split_x(), split_x() + info_w()),
            Self::BackdropMinimal | Self::BackdropLeft => (split_x(), INFO_R),
        }
    }
    /// The poster's frame for a `poster_h`-tall poster, none in the backdrop layouts.
    pub(crate) fn poster(self, poster_h: f32) -> Option<Rect> {
        match self {
            Self::PosterLeft => Some(Rect::new(split_x(), split_top(), POSTER_W, poster_h)),
            Self::PosterRight => Some(Rect::new(INFO_R - POSTER_W, split_top(), POSTER_W, poster_h)),
            Self::BackdropMinimal | Self::BackdropLeft => None,
        }
    }
    /// The text title's measure: 60% of the column beside a logo, all of it in Text Only (where
    /// Litefin's title spans the column without the logo), 90% in the backdrop layouts.
    pub(crate) fn title_w(self, text_only: bool) -> f32 {
        let (l, r) = self.column();
        if self.cinematic() { (r - l) * 0.9 } else if text_only { r - l } else { title_w() }
    }
}
// ---- end details-features slice

/// The poster's height for an item whose art is portrait or landscape (episodes). Litefin's third
/// shape, square, is for music and Live TV, which this app has no detail page for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum PosterShape {
    Portrait,
    Landscape,
}

impl PosterShape {
    pub(crate) fn h(self) -> f32 {
        match self {
            PosterShape::Portrait => 630.0,
            PosterShape::Landscape => 236.0,
        }
    }
}

/// What the info column holds, as measured heights and presence bits — the caller measures, this
/// stacks, so the chain stays pure.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct HeroInput {
    /// The title's measured block height (at most [`TITLE_LINES`] of [`TITLE_LEAD`]).
    pub(crate) title_h: f32,
    /// The original title's line, drawn when it differs from the title.
    pub(crate) original: bool,
    pub(crate) episode: bool,
    pub(crate) meta: bool,
    pub(crate) pills: bool,
    pub(crate) tagline: bool,
    /// The overview's measured block height, 0 without one.
    pub(crate) overview_h: f32,
    /// Whether the Show more pill is drawn.
    pub(crate) more: bool,
    /// mdblist slice: the height held for MDBList's ratings under the tech pills, 0 for none.
    pub(crate) ratings_h: f32,
    pub(crate) poster_h: f32,
    /// sidebar-features slice: Show Button Names Tooltip is Hidden, so no name hangs under the
    /// action row.
    pub(crate) unnamed: bool,
    /// details-features slice: the layout, and the clear logo set in the title's place rather than
    /// the text title (Title and Icon Style's logo only, on an item with a logo).
    pub(crate) layout: Layout,
    pub(crate) logo_title: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct HeroChain {
    pub(crate) title_y: f32,
    pub(crate) original_y: f32,
    pub(crate) episode_y: f32,
    pub(crate) meta_y: f32,
    pub(crate) pills_y: f32,
    /// mdblist slice: the ratings block's top and the height held for it (0 for none).
    pub(crate) ratings_y: f32,
    pub(crate) ratings_h: f32,
    pub(crate) btn_y: f32,
    pub(crate) tagline_y: f32,
    pub(crate) overview_y: f32,
    pub(crate) more_y: f32,
    /// The split's bottom edge plus its 40: where the first section starts.
    pub(crate) content_top: f32,
    /// Whether the Show more pill is drawn (and is a stop).
    pub(crate) more: bool,
    // ---- details-features slice
    pub(crate) layout: Layout,
    /// The info column's edges ([`Layout::column`]).
    pub(crate) info_x: f32,
    pub(crate) info_r: f32,
    /// The clear logo's box at rest: the column's top-right box beside the text title, or the
    /// title's own place when the logo is set as the title.
    pub(crate) logo: Rect,
    /// Where the logo sits in that box: 1 right, 0 left, 0.5 centred ([`logo_slide`]).
    pub(crate) logo_align: f32,
    /// The logo stands in the title's place.
    pub(crate) logo_title: bool,
}

impl HeroChain {
    /// The line the meta row's runs and plates centre on.
    pub(crate) fn meta_cy(&self) -> f32 {
        self.meta_y + META_H * 0.5
    }
    /// The line the tech pills centre on.
    pub(crate) fn pills_cy(&self) -> f32 {
        self.pills_y + LfPlate::Tech(PillTone::Plain).h() * 0.5
    }
    /// details-features slice: where a `w`-wide run of the column starts: its left edge, or
    /// centred on the column in the centred layout.
    pub(crate) fn run_x(&self, w: f32) -> f32 {
        if self.layout.centred() { (self.info_x + self.info_r - w) * 0.5 } else { self.info_x }
    }
}

/// The info column, top to bottom, each block a measured height plus Litefin's own margin, and the
/// split's bottom under whichever is taller, the poster or the column.
pub(crate) fn split_chain(i: HeroInput) -> HeroChain {
    let g = i.layout;
    let title_y = g.top();
    let logo_box = if g.cinematic() { BACKDROP_LOGO_TITLE } else { LOGO_TITLE };
    let mut top = if i.logo_title { title_y + logo_box.1 + LOGO_TITLE_GAP } else { title_y + i.title_h + TITLE_GAP };
    let original_y = top;
    if i.original {
        top += ORIGINAL_H;
    }
    let episode_y = top;
    if i.episode {
        top += EPISODE_H;
    }
    let meta_y = top;
    if i.meta {
        top += META_H + META_GAP;
    }
    let pills_y = top;
    if i.pills {
        top += LfPlate::Tech(PillTone::Plain).h();
    } else if i.meta {
        top -= META_GAP; // the actions row's 44 is the only air under the meta row
    }
    // mdblist slice: MDBList's ratings under the tech pills (Litefin inserts its row after its
    // tech row), the meta row's gap above them
    let ratings_y = if i.ratings_h > 0.0 { top + META_GAP } else { top };
    if i.ratings_h > 0.0 {
        top = ratings_y + i.ratings_h;
    }
    let btn_y = if g.cinematic() { top + ACTIONS_GAP + BACKDROP_ACTIONS_GAP } else { top + ACTIONS_GAP };
    top = btn_y + ACTION_D + ACTION_LABEL_BAND - if i.unnamed { UNNAMED_LIFT } else { 0.0 };
    match g {
        Layout::BackdropMinimal => top += BACKDROP_OVERVIEW_GAP,
        Layout::BackdropLeft => top += BACKDROP_LEFT_OVERVIEW_GAP,
        Layout::PosterLeft | Layout::PosterRight => {}
    }
    let tagline_y = top;
    if i.tagline {
        top += TAGLINE_H + TAGLINE_GAP;
    }
    let overview_y = top;
    top += i.overview_h;
    let more_y = top + MORE_GAP;
    if i.more {
        top = more_y + LfPlate::Chip { focused: false }.h();
    }
    let content_top = if g.cinematic() { top + BACKDROP_BOTTOM } else { (split_top() + i.poster_h).max(top) + SPLIT_BOTTOM };
    let (info_x, info_r) = g.column();
    let (logo, logo_align) = match (i.logo_title, g) {
        (false, _) => (Rect::new(info_r - LOGO_W, title_y, LOGO_W, LOGO_H), 1.0),
        (true, Layout::BackdropMinimal) => (Rect::new((info_x + info_r - logo_box.0) * 0.5, title_y, logo_box.0, logo_box.1), 0.5),
        (true, _) => (Rect::new(info_x, title_y, logo_box.0, logo_box.1), 0.0),
    };
    HeroChain { title_y, original_y, episode_y, meta_y, pills_y, ratings_y, ratings_h: i.ratings_h, btn_y, tagline_y, overview_y, more_y,
        content_top, more: i.more, layout: g, info_x, info_r, logo, logo_align, logo_title: i.logo_title }
}

#[cfg(test)]
pub(crate) fn overscan_rects(out: &mut Vec<(&'static str, Rect)>) {
    out.push(("detail poster", Rect::new(split_x(), split_top(), POSTER_W, PosterShape::Portrait.h())));
    out.push(("detail info column", Rect::new(info_x(), split_top(), info_w(), 600.0)));
    out.push(("detail clear logo", Rect::new(INFO_R - LOGO_W, split_top(), LOGO_W, LOGO_H)));
    out.push(("detail below-hero flow, at rest", Rect::new(split_x(), TOP_MARGIN, INFO_R - split_x(), 100.0)));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> HeroInput {
        HeroInput {
            title_h: TITLE_LEAD,
            original: false,
            episode: false,
            meta: true,
            pills: true,
            tagline: true,
            overview_h: 3.0 * OVERVIEW_LEAD,
            more: true,
            ratings_h: 0.0,
            poster_h: PosterShape::Portrait.h(),
            unnamed: false,
            layout: Layout::PosterLeft,
            logo_title: false,
        }
    }

    /// sidebar-features slice: with no name under the action row the text under it rises 24, and
    /// nothing above it moves.
    #[test]
    fn an_unnamed_action_row_lifts_the_text_under_it_by_litefins_24() {
        let named = split_chain(full());
        let unnamed = split_chain(HeroInput { unnamed: true, ..full() });
        assert_eq!(unnamed.btn_y, named.btn_y);
        assert_eq!(named.tagline_y - unnamed.tagline_y, 24.0);
        assert_eq!(named.overview_y - unnamed.overview_y, 24.0);
    }

    // ---- details-features slice

    /// Each layout stacks the same blocks: posterRight mirrors the poster and the column (both
    /// inside the safe area, 40 apart), the backdrop layouts start at 16vh over the whole width,
    /// add Litefin's 12 above the actions and its 24 before the overview, and end 20 under the
    /// column with no poster to wait for; Poster Left is the page every build drew.
    #[test]
    fn each_layout_places_its_column_and_poster_where_litefin_does() {
        let left = split_chain(full());
        assert_eq!((left.info_x, left.info_r, left.logo), (info_x(), INFO_R, Rect::new(INFO_R - LOGO_W, split_top(), LOGO_W, LOGO_H)));
        assert_eq!(Layout::PosterLeft.poster(630.0), Some(Rect::new(split_x(), split_top(), POSTER_W, 630.0)));
        let right = split_chain(HeroInput { layout: Layout::PosterRight, ..full() });
        let poster = Layout::PosterRight.poster(630.0).unwrap();
        assert_eq!((right.info_x, right.info_r - right.info_x), (split_x(), info_w()));
        assert_eq!(poster.x - right.info_r, POSTER_GAP, "the poster 40 right of the column");
        assert_eq!(poster.x + poster.w, INFO_R, "its right edge on the safe area");
        assert_eq!(right.logo.x + right.logo.w, right.info_r, "the logo box at the column's top right");
        assert_eq!((right.btn_y, right.content_top), (left.btn_y, left.content_top), "the same stack");
        for g in [Layout::BackdropMinimal, Layout::BackdropLeft] {
            let c = split_chain(HeroInput { layout: g, logo_title: true, ..full() });
            assert!(g.poster(630.0).is_none());
            assert_eq!(c.title_y, 0.16 * SCR_H);
            assert_eq!((c.info_x, c.info_r), (split_x(), INFO_R));
            assert_eq!(c.meta_y, c.title_y + BACKDROP_LOGO_TITLE.1 + LOGO_TITLE_GAP, "the logo band, then 24");
            assert_eq!(c.btn_y, c.pills_y + LfPlate::Tech(PillTone::Plain).h() + ACTIONS_GAP + BACKDROP_ACTIONS_GAP);
            let bare = split_chain(HeroInput { layout: g, logo_title: true, overview_h: 0.0, more: false, tagline: false, ..full() });
            assert_eq!(bare.content_top, bare.overview_y + BACKDROP_BOTTOM, "no poster to wait for");
            assert!(c.info_r <= SCR_W - MARGIN_X && c.title_y >= MARGIN_Y);
        }
        let minimal = split_chain(HeroInput { layout: Layout::BackdropMinimal, logo_title: true, ..full() });
        assert_eq!(minimal.logo.cx(), (split_x() + INFO_R) * 0.5, "the logo centred on the column");
        assert_eq!(minimal.run_x(100.0) + 50.0, minimal.logo.cx(), "and every run");
        let backdrop_left = split_chain(HeroInput { layout: Layout::BackdropLeft, logo_title: true, ..full() });
        assert_eq!((backdrop_left.logo.x, backdrop_left.logo_align, backdrop_left.run_x(100.0)), (split_x(), 0.0, split_x()));
        assert_eq!(minimal.overview_y - backdrop_left.overview_y, 20.0, "Litefin's 44 under the centred actions, 24 under the left ones");
    }

    /// The logo set as the title stands in the title's place, 360 x 140 at the column's left, and
    /// moves the rows under it by its band and 24 in place of the title and its 12; the text title's
    /// measure is 60% of the column beside the logo, all of it in Text Only, 90% over a backdrop.
    #[test]
    fn the_logo_as_title_takes_the_titles_place() {
        let text = split_chain(full());
        let logo = split_chain(HeroInput { logo_title: true, ..full() });
        assert_eq!(logo.logo, Rect::new(info_x(), split_top(), LOGO_TITLE.0, LOGO_TITLE.1));
        assert_eq!(logo.logo_align, 0.0);
        assert_eq!(logo.meta_y - text.meta_y, (LOGO_TITLE.1 + LOGO_TITLE_GAP) - (TITLE_LEAD + TITLE_GAP));
        assert_eq!(Layout::PosterLeft.title_w(false), title_w());
        assert_eq!(Layout::PosterLeft.title_w(true), info_w());
        assert_eq!(Layout::BackdropLeft.title_w(false), (INFO_R - split_x()) * 0.9);
    }

    /// mdblist slice: MDBList's ratings sit a meta gap under the tech pills (or the meta row) and
    /// push the actions down by exactly their height and that gap; without them nothing moves.
    #[test]
    fn the_ratings_row_sits_under_the_pills_and_costs_nothing_when_absent() {
        let c = split_chain(full());
        let r = split_chain(HeroInput { ratings_h: 40.0, ..full() });
        assert_eq!((c.ratings_h, r.ratings_h), (0.0, 40.0));
        assert_eq!(r.pills_y, c.pills_y);
        assert_eq!(r.ratings_y, c.pills_y + LfPlate::Tech(PillTone::Plain).h() + META_GAP);
        assert_eq!(r.btn_y - c.btn_y, META_GAP + 40.0);
        assert_eq!(r.ratings_y + 40.0 + ACTIONS_GAP, r.btn_y);
        let no_pills = split_chain(HeroInput { pills: false, ratings_h: 40.0, ..full() });
        assert_eq!(no_pills.ratings_y, no_pills.meta_y + META_H + META_GAP, "under the meta row when there are no pills");
    }

    /// The split is Litefin's: poster at (160, 91), the column 40 to its right, and the column's
    /// right edge on the safe area rather than past it.
    #[test]
    fn the_split_sits_where_litefin_puts_it_inside_the_safe_area() {
        assert_eq!(split_x(), 160.0);
        assert_eq!(split_top().round(), 91.0);
        assert_eq!(info_x(), 620.0);
        assert!(INFO_R <= SCR_W - MARGIN_X);
        assert!(split_top() >= MARGIN_Y);
        assert!(TOP_MARGIN >= MARGIN_Y);
    }

    /// Every block sits below the one before it, and an absent block costs nothing.
    #[test]
    fn the_column_stacks_downward_and_an_absent_block_takes_no_room() {
        let c = split_chain(full());
        let ys = [c.title_y, c.meta_y, c.pills_y, c.btn_y, c.tagline_y, c.overview_y, c.more_y];
        assert!(ys.windows(2).all(|w| w[0] < w[1]), "{ys:?}");
        let bare = split_chain(HeroInput { tagline: false, ..full() });
        assert_eq!(bare.tagline_y, c.tagline_y);
        assert!(bare.overview_y < c.overview_y);
        let no_pills = split_chain(HeroInput { pills: false, ..full() });
        assert!(no_pills.btn_y < c.btn_y);
        let episode = split_chain(HeroInput { episode: true, ..full() });
        assert_eq!(episode.meta_y - c.meta_y, EPISODE_H);
        let original = split_chain(HeroInput { original: true, episode: true, ..full() });
        assert_eq!(original.original_y, c.title_y + TITLE_LEAD + TITLE_GAP, "right under the title");
        assert_eq!(original.episode_y - episode.episode_y, ORIGINAL_H);
        assert_eq!(original.meta_y - episode.meta_y, ORIGINAL_H);
    }

    /// The actions row is 44 below the pills, and the first section waits for the taller of the
    /// poster and the column, plus the split's 40.
    #[test]
    fn the_actions_row_and_the_flow_hang_off_the_measured_blocks() {
        let c = split_chain(full());
        assert_eq!(c.btn_y, c.pills_y + LfPlate::Tech(PillTone::Plain).h() + ACTIONS_GAP);
        let short = split_chain(HeroInput { overview_h: 0.0, more: false, tagline: false, ..full() });
        assert_eq!(short.content_top, split_top() + PosterShape::Portrait.h() + SPLIT_BOTTOM);
        let tall = split_chain(HeroInput {
            overview_h: 6.0 * OVERVIEW_LEAD,
            poster_h: PosterShape::Landscape.h(),
            ..full()
        });
        let more_h = LfPlate::Chip { focused: false }.h();
        assert_eq!(tall.content_top, tall.more_y + more_h + SPLIT_BOTTOM);
    }

    /// R3.6: the logo GLIDES between its top-right box and the preview's top-left spot. A logo
    /// narrower than the band is right-aligned at the start and left-aligned at the end, and no
    /// frame of the travel jumps it sideways (it used to flip alignment at the halfway point).
    #[test]
    fn the_clear_logo_glides_from_its_box_to_the_preview_spot_without_a_jump() {
        let compact = 54.0;
        // A square logo, contained: as wide as its band is tall.
        let at = |t: f32| { let band = logo_band(t, compact); logo_slide(band, band.h, t, 1.0) };
        assert_eq!(at(0.0).x + at(0.0).w, INFO_R, "right-aligned in the top-right box");
        assert_eq!(at(1.0).x, info_x(), "left-aligned in the preview spot");
        let steps = 100;
        let worst = (0..steps).map(|i| (at((i + 1) as f32 / steps as f32).x - at(i as f32 / steps as f32).x).abs())
            .fold(0.0, f32::max);
        let travel = (at(0.0).x - at(1.0).x).abs();
        assert!(worst <= 2.0 * travel / steps as f32, "a {worst}px step in a {travel}px glide");
    }

    #[test]
    fn overscan_rects_cover_the_split() {
        let mut got = Vec::new();
        overscan_rects(&mut got);
        assert_eq!(got.len(), 4);
        assert!(got.iter().all(|(_, r)| r.y + r.h < SCR_H));
    }
}
