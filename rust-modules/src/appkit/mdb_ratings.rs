//! **MDBList's ratings as Litefin draws them** (`plugins/installed/mdblist-ratings`): each rating a
//! mark and its number, in the detail page's ratings row (`.mdblist-ratings-row`) and in the Home
//! hero's meta line (`.hero-mdb-item`). Shared here because both `screens::detail` and
//! `screens::home` draw them.
//!
//! Litefin's marks are the providers' logos, served by its server plugin. This app ships none of
//! them: a mark is the source's name on the meta row's rating plate, and Rotten Tomatoes' critics
//! and audience wear the app's own tomato and crowd glyphs, fresh at 60 and up and muted below, as
//! Litefin swaps its fresh and rotten icons.
use crate::mdblist::{Mark, Score};
use crate::ui::icons::Icon;
use crate::ui::widgets::{LfPlate, MarkLayer};
use crate::ui::{theme, Painter, Rect};
use nj_machine::machine::Measure;
use nj_platform::i18n::msg;
use std::ffi::CString;
use std::os::raw::c_int;

/// What stands before a rating's number.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Badge {
    /// One of the app's own glyphs, layered.
    Glyph(&'static [MarkLayer]),
    /// The source's name.
    Name(String),
}

// The meta row's critic and audience layers (`screens/detail` `rating_mark`): the same marks
// for the same sources.
static FRESH: &[MarkLayer] = &[(Icon::Tomato, theme::RATING_FRESH), (Icon::TomatoCalyx, theme::RATING_LEAF)];
static ROTTEN: &[MarkLayer] = &[(Icon::TomatoHollow, theme::RATING_MUTED), (Icon::TomatoCalyx, theme::RATING_MUTED)];
static CROWD_UP: &[MarkLayer] = &[(Icon::Crowd, theme::RATING_AUDIENCE)];
static CROWD_DOWN: &[MarkLayer] = &[(Icon::Crowd, theme::RATING_MUTED)];

/// The mark for `mark`'s source. Rotten below 60 (and above 0) is Litefin's rule.
pub(crate) fn badge(mark: &Mark) -> Badge {
    let on_100 = mark.score.on_100();
    let fresh = !(on_100 > 0 && on_100 < 60);
    let name = match mark.source.as_str() {
        "tomatoes" => return Badge::Glyph(if fresh { FRESH } else { ROTTEN }),
        "popcorn" => return Badge::Glyph(if fresh { CROWD_UP } else { CROWD_DOWN }),
        "imdb" => msg::mdblist_mark_imdb(),
        "tmdb" => msg::mdblist_mark_tmdb(),
        "metacritic" | "metacriticms" => msg::mdblist_mark_metacritic(),
        "metacriticuser" => msg::mdblist_mark_metacriticuser(),
        "trakt" => msg::mdblist_mark_trakt(),
        "letterboxd" => msg::mdblist_mark_letterboxd(),
        "rogerebert" => msg::mdblist_mark_rogerebert(),
        "myanimelist" => msg::mdblist_mark_myanimelist(),
        "mdblist" => msg::mdblist_mark_mdblist(),
        // a source this build has no name for: MDBList's own word for it, capitalised as Litefin does
        other => {
            let mut chars = other.chars();
            return Badge::Name(chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default());
        }
    };
    Badge::Name(name.to_owned())
}

/// The number in the UI language: `85%`, Metacritic's bare `87`, a 10-point score's `8.1`.
pub(crate) fn value(score: Score) -> String {
    let lang = nj_platform::i18n::current();
    match score {
        Score::Percent(n) => crate::ui::fmt::percent(n),
        Score::Hundred(n) => lang.number(n),
        Score::Tenths(n) => lang.decimal(n, 1),
    }
}

/// The detail row: a rating every 20 and a wrapped line 20 under the last (Litefin's `gap: 20px`
/// with `flex-wrap: wrap`), its number 8 after its mark (`.provider-icon` margin), the number
/// 19/500 (`1.2rem`).
const ROW_GAP: f32 = 20.0;
const ROW_MARK_GAP: f32 = 8.0;
const ROW_SZ: c_int = theme::size::lf::S19;
/// A glyph mark's box: Litefin's tomato icons are 28 high.
const ROW_GLYPH: f32 = 28.0;

/// The hero's pills (`.hero-mdb-item`): white .2 behind each, padding 2x8, radius 6, 16 apart, the
/// mark 18 high and 6 before the number, which is 18/700 (`1.1rem`).
const PILL_PAD: (f32, f32) = (8.0, 2.0);
const PILL_RAD: f32 = 6.0;
const PILL_GAP: f32 = 16.0;
const PILL_MARK_GAP: f32 = 6.0;
const PILL_SZ: c_int = theme::size::lf::S18;

/// The most lines the detail row wraps to: Litefin wraps freely, this page holds room for the
/// row before the answer lands (`screens::detail`), so it holds a bounded number.
pub(crate) const MAX_LINES: usize = 2;

/// One line's height: its mark plates are the tallest thing in it.
pub(crate) fn line_h() -> f32 {
    LfPlate::Rating.h()
}

/// The height `lines` lines of the row take, 0 for none.
pub(crate) fn block_h(lines: usize) -> f32 {
    match lines {
        0 => 0.0,
        n => n as f32 * line_h() + (n - 1) as f32 * ROW_GAP,
    }
}

/// Each drawn rating's line, left edge and mark width in the detail row from `x`: a rating that
/// would cross `right` starts the next line, and past [`MAX_LINES`] it and every one after it are
/// left out, as the meta row drops its runs.
fn row_layout(marks: &[Mark], x: f32, right: f32, measure: &dyn Measure) -> Vec<(usize, f32, f32, Badge, String)> {
    let mut out = Vec::new();
    let (mut line, mut at) = (0, x);
    for mark in marks {
        let (badge, text) = (badge(mark), value(mark.score));
        let mark_w = match &badge {
            Badge::Glyph(_) => ROW_GLYPH,
            Badge::Name(name) => LfPlate::Rating.w(name, measure),
        };
        let w = mark_w + ROW_MARK_GAP + measure.width_str(&text, ROW_SZ, false);
        if at + w > right {
            if at == x || line + 1 >= MAX_LINES || x + w > right {
                break;
            }
            (line, at) = (line + 1, x);
        }
        out.push((line, at, mark_w, badge, text));
        at += w + ROW_GAP;
    }
    out
}

/// How many lines `marks` take in a row `width` wide.
pub(crate) fn lines(marks: &[Mark], width: f32, measure: &dyn Measure) -> usize {
    row_layout(marks, 0.0, width, measure).last().map_or(0, |(line, ..)| line + 1)
}

/// details-features slice: the width `marks` fill when they stand on one line of a row `width`
/// wide; `None` when they wrap or there are none.
pub(crate) fn one_line_w(marks: &[Mark], width: f32, measure: &dyn Measure) -> Option<f32> {
    let laid = row_layout(marks, 0.0, width, measure);
    let (line, at, mark_w, _, text) = laid.last()?;
    (*line == 0).then(|| at + mark_w + ROW_MARK_GAP + measure.width_str(text, ROW_SZ, false))
}

/// Draw the detail page's ratings from `x`, their first line's top at `top`. Returns how many it
/// drew.
pub(crate) fn draw_row(p: Painter, marks: &[Mark], x: f32, top: f32, right: f32, measure: &dyn Measure) -> usize {
    let laid = row_layout(marks, x, right, measure);
    for (line, at, mark_w, badge, text) in &laid {
        let cy = top + *line as f32 * (line_h() + ROW_GAP) + line_h() * 0.5;
        let ty = nj_gfx::text::text_vcenter_y(ROW_SZ, 0, cy);
        match badge {
            Badge::Glyph(layers) => {
                let r = Rect::new(*at, cy - ROW_GLYPH * 0.5, ROW_GLYPH, ROW_GLYPH);
                for &(icon, ink) in layers.iter() {
                    crate::ui::icons::draw(p, icon, r, ink);
                }
            }
            Badge::Name(name) => {
                LfPlate::Rating.draw(p, *at, cy, name, measure);
            }
        }
        if let Ok(c) = CString::new(text.as_str()) {
            p.text(c.as_ptr(), at + mark_w + ROW_MARK_GAP, ty, ROW_SZ, theme::text_primary(), 0, 0);
        }
    }
    laid.len()
}

/// Each hero pill's left edge, its width and its mark's width, from `x`, none crossing `right`.
fn pill_layout(marks: &[Mark], x: f32, right: f32, measure: &dyn Measure) -> Vec<(f32, f32, f32, Badge, String)> {
    let mut out = Vec::new();
    let mut at = x;
    for mark in marks {
        let (badge, text) = (badge(mark), value(mark.score));
        let mark_w = match &badge {
            Badge::Glyph(_) => PILL_SZ as f32,
            Badge::Name(name) => measure.width_str(name, PILL_SZ, true),
        };
        let w = PILL_PAD.0 * 2.0 + mark_w + PILL_MARK_GAP + measure.width_str(&text, PILL_SZ, true);
        if at + w > right {
            break;
        }
        out.push((at, w, mark_w, badge, text));
        at += w + PILL_GAP;
    }
    out
}

/// Draw the hero's rating pills from `x` in the line box `top..top + line_h`, none crossing
/// `right`. Returns the width they took, 0 for none.
pub(crate) fn draw_pills(p: Painter, marks: &[Mark], x: f32, top: f32, line_h: f32, right: f32, measure: &dyn Measure) -> f32 {
    let laid = pill_layout(marks, x, right, measure);
    let h = PILL_SZ as f32 * 1.5 + PILL_PAD.1 * 2.0;
    let cy = top + line_h * 0.5;
    let ty = nj_gfx::text::text_vcenter_y(PILL_SZ, 1, cy);
    for (at, w, mark_w, badge, text) in &laid {
        p.rrect(Rect::new(*at, cy - h * 0.5, *w, h), PILL_RAD, PILL_RAD, theme::home_lf::badge_fill());
        let mx = at + PILL_PAD.0;
        match badge {
            Badge::Glyph(layers) => {
                let r = Rect::new(mx, cy - PILL_SZ as f32 * 0.5, PILL_SZ as f32, PILL_SZ as f32);
                for &(icon, ink) in layers.iter() {
                    crate::ui::icons::draw(p, icon, r, ink);
                }
            }
            Badge::Name(name) => {
                if let Ok(c) = CString::new(name.as_str()) {
                    p.text(c.as_ptr(), mx, ty, PILL_SZ, theme::text_secondary(), 0, 1);
                }
            }
        }
        if let Ok(c) = CString::new(text.as_str()) {
            p.text(c.as_ptr(), mx + mark_w + PILL_MARK_GAP, ty, PILL_SZ, theme::text_primary(), 0, 1);
        }
    }
    laid.last().map_or(0.0, |(at, w, ..)| at + w - x)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::fixture::FixtureMeasure;
    use nj_platform::i18n::{language_on_this_thread_for_test, Preference};

    fn mark(source: &str, score: Score) -> Mark {
        Mark { source: source.into(), score }
    }

    /// Each source's number in its own shape and the UI language's numerals: a percentage, a bare
    /// Metacritic number, a 10-point score to one decimal (a comma in Polish).
    #[test]
    fn each_shape_reads_in_the_ui_language() {
        let _en = language_on_this_thread_for_test(Preference::En);
        assert_eq!(value(Score::Percent(85)), "85%");
        assert_eq!(value(Score::Hundred(87)), "87");
        assert_eq!(value(Score::Tenths(81)), "8.1");
        assert_eq!(value(Score::Tenths(70)), "7.0", "one decimal always, as Litefin's toFixed(1)");
        drop(_en);
        let _pl = language_on_this_thread_for_test(Preference::Pl);
        assert_eq!(value(Score::Tenths(81)), "8,1");
    }

    /// The tomato and the crowd are the app's own glyphs, fresh from 60 and muted below; every other
    /// source is named, an unknown one by its own word.
    #[test]
    fn marks_are_our_glyphs_or_names_never_logos() {
        let _en = language_on_this_thread_for_test(Preference::En);
        assert_eq!(badge(&mark("tomatoes", Score::Percent(97))), Badge::Glyph(FRESH));
        assert_eq!(badge(&mark("tomatoes", Score::Percent(59))), Badge::Glyph(ROTTEN));
        assert_eq!(badge(&mark("tomatoes", Score::Percent(60))), Badge::Glyph(FRESH));
        assert_eq!(badge(&mark("popcorn", Score::Percent(40))), Badge::Glyph(CROWD_DOWN));
        assert_eq!(badge(&mark("popcorn", Score::Percent(0))), Badge::Glyph(CROWD_UP), "0 is no score, so not rotten");
        assert_eq!(badge(&mark("imdb", Score::Tenths(81))), Badge::Name("IMDb".into()));
        assert_eq!(badge(&mark("metacriticuser", Score::Tenths(81))), Badge::Name("Metacritic users".into()));
        assert_eq!(badge(&mark("kinopoisk", Score::Tenths(75))), Badge::Name("Kinopoisk".into()));
    }

    /// The detail row lays its ratings 20 apart, each number 8 after its mark; one that would cross
    /// the column's edge starts the second line, and past it everything is left out.
    #[test]
    fn the_row_wraps_once_and_drops_what_does_not_fit() {
        let _en = language_on_this_thread_for_test(Preference::En);
        let m = FixtureMeasure;
        let marks = [mark("imdb", Score::Tenths(81)), mark("tomatoes", Score::Percent(97)), mark("mdblist", Score::Percent(86))];
        let all = row_layout(&marks, 100.0, f32::INFINITY, &m);
        assert_eq!(all.iter().map(|r| r.0).collect::<Vec<_>>(), [0, 0, 0]);
        let first_w = all[0].2 + ROW_MARK_GAP + m.width_str("8.1", ROW_SZ, false);
        assert_eq!(all[1].1, 100.0 + first_w + ROW_GAP);
        assert_eq!(all[1].2, ROW_GLYPH);
        let wrapped = row_layout(&marks, 100.0, all[2].1 + 1.0, &m);
        assert_eq!(wrapped.iter().map(|r| (r.0, r.1)).collect::<Vec<_>>(), [(0, 100.0), (0, all[1].1), (1, 100.0)],
            "the third starts the second line");
        assert_eq!(lines(&marks, all[2].1 + 1.0 - 100.0, &m), 2);
        let narrow = all[1].1 - 1.0;
        assert_eq!(row_layout(&marks, 100.0, narrow, &m).len(), 2, "one a line, and no third line");
        assert!(row_layout(&marks, 100.0, 101.0, &m).is_empty());
        assert_eq!(lines(&[], 500.0, &m), 0);
        assert_eq!(block_h(0), 0.0);
        assert_eq!(block_h(2), 2.0 * line_h() + ROW_GAP);
        assert!(line_h() > ROW_GLYPH, "the plates set a line's height");
    }

    /// The hero's pills stop at the line's edge, and the width drawn is what the next run starts at.
    #[test]
    fn the_hero_pills_stop_at_the_edge() {
        let _en = language_on_this_thread_for_test(Preference::En);
        let m = FixtureMeasure;
        let marks = [mark("imdb", Score::Tenths(81)), mark("popcorn", Score::Percent(90))];
        let all = pill_layout(&marks, 0.0, f32::INFINITY, &m);
        assert_eq!(all.len(), 2);
        assert_eq!(all[1].0, all[0].1 + PILL_GAP);
        assert_eq!(pill_layout(&marks, 0.0, all[0].1 + 1.0, &m).len(), 1);
    }

    /// details-features slice: a row on one line measures from its first mark to its last number,
    /// which is what the centred details layout centres; a wrapped or empty row has no such width.
    #[test]
    fn one_line_measures_to_its_last_number() {
        let _en = language_on_this_thread_for_test(Preference::En);
        let m = FixtureMeasure;
        let marks = [mark("imdb", Score::Tenths(81)), mark("tomatoes", Score::Percent(97))];
        let all = row_layout(&marks, 0.0, f32::INFINITY, &m);
        let end = all[1].1 + ROW_GLYPH + ROW_MARK_GAP + m.width_str("97%", ROW_SZ, false);
        assert_eq!(one_line_w(&marks, 2000.0, &m), Some(end));
        assert_eq!(one_line_w(&marks, all[1].1 + 1.0, &m), None, "wrapped");
        assert_eq!(one_line_w(&[], 2000.0, &m), None);
    }
}
