//! library-modes slice: **the Library's list view row** (Litefin's `.library-grid.view-list`, a
//! `110` tall plate across the content box): the title's poster flush at the left, its name in the
//! 24 bold title rung after it, and its facts at the right in the order Litefin's `card-meta`
//! lists them (the parental rating pill, the community score in the accent, the year, the runtime).
//! Focused, the plate brightens from white .04 to .15 and pops with the shared card pop (Disable
//! Card Scaling holds it); no ring, as Litefin strips the picture's. The poster is the shared
//! [`widgets::card`](crate::ui::widgets::card), so its art request, its BlurHash placeholder and its
//! watched mark are every card's.
//!
//! Plain values in, as every widget here: the screen fills [`ListFacts`] from its row.
use std::ffi::CString;

use crate::ui::label::{HAlign, Label};
use crate::ui::theme::{self, library_lf};
use crate::ui::tile::LabelAlign;
use crate::ui::widgets::Art;
use crate::ui::{Painter, Rect};
use nj_machine::machine::Measure;

/// The row's height and the air under it (`.view-list .media-card` height 110, margin-bottom 22).
pub(crate) const ROW_H: f32 = 110.0;
pub(crate) const ROW_GAP: f32 = 22.0;
/// The poster at the row's left, 75 x 110 (`.view-list .card-image`).
pub(crate) const POSTER_W: f32 = 75.0;
/// The text column's padding: 25 after the poster, 70 before the right edge (`.card-info`).
const INFO_PAD_X: f32 = 25.0;
const INFO_PAD_RIGHT: f32 = 70.0;
/// The title's air before the facts and the facts' own spacing (`margin-right 40`, `margin-left 18`).
const TITLE_GAP: f32 = 40.0;
const META_GAP: f32 = 18.0;
/// The rating pill's padding and corner (`padding 1px 5px`, `border-radius 4px`).
const PILL_PAD_X: f32 = 5.0;
const PILL_RAD: f32 = 4.0;
const PILL_RIM: f32 = 1.0;
/// The score's star, at the facts' line.
const STAR: f32 = 16.0;
const STAR_GAP: f32 = 4.0;
/// Litefin's 24px bold title and 16px facts; its 12px pill is under the ladder's floor, so the facts' rung.
const TITLE_SIZE: i32 = theme::size::lf::S24;
const META_SIZE: i32 = theme::size::lf::S16;

/// What the row says of its title.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ListFacts<'a> {
    pub title: &'a str,
    /// The parental rating, empty for none.
    pub rating: &'a str,
    /// The community score, already formatted, empty for none.
    pub score: &'a str,
    pub year: i32,
    /// The runtime, already formatted, empty for none.
    pub runtime: &'a str,
    /// Card Label Alignment, inside the title's own column.
    pub align: LabelAlign,
}

/// One fact as laid: its text, and whether it is the pill or the score.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fact { Rating, Score, Plain }

/// The facts in Litefin's order, each with its laid width at the facts' rung.
pub(crate) fn facts<'a>(f: &ListFacts<'a>, year: &'a str, m: &dyn Measure) -> Vec<(Fact, &'a str, f32)> {
    let mut out = Vec::new();
    if !f.rating.is_empty() { out.push((Fact::Rating, f.rating, m.width_str(f.rating, META_SIZE, false) + 2.0 * PILL_PAD_X)); }
    if !f.score.is_empty() { out.push((Fact::Score, f.score, STAR + STAR_GAP + m.width_str(f.score, META_SIZE, true))); }
    if !year.is_empty() { out.push((Fact::Plain, year, m.width_str(year, META_SIZE, false))); }
    if !f.runtime.is_empty() { out.push((Fact::Plain, f.runtime, m.width_str(f.runtime, META_SIZE, false))); }
    out
}

/// The facts' total width, their gaps included.
pub(crate) fn facts_w(laid: &[(Fact, &str, f32)]) -> f32 {
    laid.iter().map(|(_, _, w)| w).sum::<f32>() + META_GAP * laid.len().saturating_sub(1) as f32
}

/// The title's column in a row drawn at `r` popped by `s`: after the poster, up to the facts.
pub(crate) fn title_column(r: Rect, s: f32, facts_w: f32) -> Rect {
    let x = r.x + (POSTER_W + INFO_PAD_X) * s;
    let right = r.x + r.w - INFO_PAD_RIGHT * s - if facts_w > 0.0 { facts_w + TITLE_GAP * s } else { 0.0 };
    Rect::new(x, r.y, (right - x).max(0.0), r.h)
}

/// Draw the row at `r` (already popped by `s` about its centre); `poster` is the title's poster art.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(p: Painter, r: Rect, s: f32, poster: Art, f: &ListFacts, focused: bool, m: &dyn Measure) {
    let rad = theme::radius::base() * s;
    let fill = if focused { library_lf::list_row_focus() } else { library_lf::list_row() };
    p.rect(r, rad, fill, fill, 0.0);
    crate::ui::widgets::card(p, Rect::new(r.x, r.y, POSTER_W * s, r.h), poster, rad, false, 1.0, 0.0);
    let year = if f.year > 0 { f.year.to_string() } else { String::new() };
    let laid = facts(f, &year, m);
    let total = facts_w(&laid);
    let column = title_column(r, s, total);
    let title = nj_gfx::text::elide_by(f.title, column.w, false, |t| m.width_str(t, TITLE_SIZE, true));
    let title = CString::new(title).unwrap_or_default();
    let h = match f.align { LabelAlign::Start => HAlign::Left, LabelAlign::Center => HAlign::Center, LabelAlign::End => HAlign::Right };
    Label::new(title.as_ptr(), TITLE_SIZE, theme::text_primary()).bold().h(h).draw(p, column);
    let mut x = r.x + r.w - INFO_PAD_RIGHT * s - total;
    for (kind, text, w) in laid {
        let c = CString::new(text).unwrap_or_default();
        match kind {
            Fact::Rating => {
                let pill = Rect::new(x, r.cy() - 13.0, w, 26.0);
                p.rring(pill, PILL_RAD, PILL_RIM, library_lf::list_rating_rim());
                Label::new(c.as_ptr(), META_SIZE, library_lf::list_meta()).h(HAlign::Center).draw(p, pill);
            }
            Fact::Score => {
                crate::ui::icons::draw(p, crate::ui::icons::Icon::Star, Rect::new(x, r.cy() - STAR * 0.5, STAR, STAR),
                    library_lf::list_score());
                Label::new(c.as_ptr(), META_SIZE, library_lf::list_score()).bold()
                    .draw(p, Rect::new(x + STAR + STAR_GAP, r.y, w - STAR - STAR_GAP, r.h));
            }
            Fact::Plain => {
                Label::new(c.as_ptr(), META_SIZE, library_lf::list_meta()).draw(p, Rect::new(x, r.y, w, r.h));
            }
        }
        x += w + META_GAP;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::fixture::FixtureMeasure;

    /// The facts stand in Litefin's order at the row's right, the title's column takes what they
    /// leave, and a row with none gives the title the whole text column.
    #[test]
    fn the_facts_follow_litefins_order_and_leave_the_title_the_rest() {
        let f = ListFacts { title: "Sintel", rating: "PG-13", score: "7.1", year: 2010, runtime: "14m", align: LabelAlign::Start };
        let laid = facts(&f, "2010", &FixtureMeasure);
        assert_eq!(laid.iter().map(|(k, t, _)| (*k, *t)).collect::<Vec<_>>(),
            [(Fact::Rating, "PG-13"), (Fact::Score, "7.1"), (Fact::Plain, "2010"), (Fact::Plain, "14m")]);
        let row = Rect::new(156.0, 400.0, 1600.0, ROW_H);
        let col = title_column(row, 1.0, facts_w(&laid));
        assert_eq!(col.x, row.x + POSTER_W + INFO_PAD_X);
        assert!(col.x + col.w + TITLE_GAP + facts_w(&laid) + INFO_PAD_RIGHT <= row.x + row.w + 0.01);
        let bare = title_column(row, 1.0, 0.0);
        assert_eq!(bare.x + bare.w, row.x + row.w - INFO_PAD_RIGHT);
        assert!(facts(&ListFacts { title: "x", ..Default::default() }, "", &FixtureMeasure).is_empty());
    }

    /// The list row's own words (the runtime, the score and the year the app writes beside the
    /// server's rating) fit their place at the right in every shipped language, at their widest,
    /// and leave the title, which may elide (it is the server's), most of the row.
    #[test]
    fn the_facts_fit_beside_the_title_in_every_language() {
        use nj_base::fontcov::advances::ShippedMeasure;
        for language in nj_platform::i18n::SHIPPED {
            let _guard = nj_platform::i18n::language_on_this_thread_for_test(language);
            let runtime = crate::ui::fmt::dur_short((10 * 60 + 59) * 60_000);
            let score = crate::ui::fmt::decimal(10.0, 1);
            let f = ListFacts { title: "x", rating: "NC-17", score: &score, year: 2026, runtime: &runtime, align: LabelAlign::Start };
            let laid = facts(&f, "2026", &ShippedMeasure);
            assert_eq!(laid.len(), 4);
            let row = Rect::new(156.0, 0.0, 1608.0 - 46.0, ROW_H);
            let col = title_column(row, 1.0, facts_w(&laid));
            assert!(col.w > row.w * 0.6, "{}: the title keeps {} of {}", language.tag(), col.w, row.w);
        }
    }
}
