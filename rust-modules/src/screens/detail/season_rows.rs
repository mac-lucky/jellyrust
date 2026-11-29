//! details-features slice: Litefin's two episode rows of a details page (`DetailsPage.js`
//! `_loadNextUp`, `_loadMoreFromSeason`).
//!
//! A series page's **Next Up**, between its metadata and its seasons: the episode the server says
//! is next (`/Shows/NextUp`, which the page already reads for its hero, `Detail::on_deck`), as one
//! card in the Episode Layout's own form (a list row without its round button, or under the grid a
//! one-card shelf of the More row's stills, Litefin's landscape `_renderVirtualRow`), unless Hide
//! Next Up. An episode page's **More From This Season**, under its metadata: the
//! season's other episodes as a shelf of stills (`Detail::season_episodes`, read with the page),
//! the open one too under Include Current Episode, the row then opening with it in the middle. OK
//! on either opens that episode's page, as Litefin's rows do; neither plays.

use std::ffi::CString;

use crate::metadata::{Detail, Episode};
use crate::ui::card_row::{self, CardRow, RowStyle, TileLabel};
use crate::ui::widgets::Art;
use crate::ui::{Painter, Rect};
use nj_machine::machine::GroupId;

pub(crate) const NEXT_UP_ELEM: u32 = 1856;
pub(crate) const MORE_ELEM_RANGE_START: u32 = 1857;
/// Litefin's row lists at most 100 episodes.
pub(crate) const MORE_ELEM_RANGE_END: u32 = 1957;
pub(crate) const NEXT_UP_GROUP: GroupId = GroupId(10);
pub(crate) const MORE_GROUP: GroupId = GroupId(11);
const MAX_MORE: usize = (MORE_ELEM_RANGE_END - MORE_ELEM_RANGE_START) as usize;
/// Heading cap top to card top: the shared shelf pitch, as on the other rows.
pub(crate) const LABEL_H: f32 = super::extras::LABEL_H;
pub(crate) fn style() -> RowStyle {
    super::section::stills()
}

/// The Next Up episode a series page lists, none under Hide Next Up.
pub(crate) fn next_up(d: &Detail, hide: bool) -> Option<&Episode> {
    d.on_deck.as_ref().filter(|_| d.is_show && !hide)
}

/// Next Up's height: its heading, then its card: a list row, or under the grid a still as the More
/// shelf measures its own.
pub(crate) fn next_up_h(grid: bool) -> f32 {
    if grid { more_h(0.0) } else { LABEL_H + super::episodes::ROW_H }
}

/// Next Up's card at rest, its section top at `top`.
pub(crate) fn next_up_rect(top: f32, grid: bool) -> Rect {
    if grid { Rect::new(style().margin_x, top + LABEL_H, style().w, style().h) } else { super::episodes::lone_rect(top + LABEL_H) }
}

/// The More From This Season row's episodes: the season's in its order, the open one only when
/// `include`.
pub(crate) fn more(d: &Detail, include: bool) -> impl Iterator<Item = &Episode> {
    d.season_episodes.iter().filter(move |e| include || e.rk != d.rk).take(MAX_MORE)
}

pub(crate) fn more_len(d: &Detail, include: bool) -> usize {
    more(d, include).count()
}

pub(crate) fn more_at(d: &Detail, include: bool, i: usize) -> Option<&Episode> {
    more(d, include).nth(i)
}

pub(crate) fn more_elem(index: usize) -> Option<u32> {
    (index < MAX_MORE).then_some(MORE_ELEM_RANGE_START + index as u32)
}

pub(crate) fn more_locate(key: u32) -> Option<usize> {
    (MORE_ELEM_RANGE_START..MORE_ELEM_RANGE_END).contains(&key).then(|| (key - MORE_ELEM_RANGE_START) as usize)
}

/// followups slice: the row's first scroll. Under Include Current Episode the open episode sits in
/// the middle of the screen, held to the row's ends, as Litefin's `VirtualCardRow` centres the
/// `currentIndex` `_loadMoreFromSeason` hands it; otherwise the row starts at its first card.
pub(crate) fn seat_more(row: &mut CardRow, d: &Detail, include: bool) {
    let Some(i) = more(d, include).position(|e| e.rk == d.rk).filter(|_| include) else { return };
    let centred = style().margin_x + i as f32 * (style().w + style().gap) + style().w * 0.5 - crate::ui::consts::SCR_W * 0.5;
    row.restore_scroll(centred, more_len(d, include), &style());
}

/// The row's height, as the other shelves of stills measure theirs.
pub(crate) fn more_h(band: f32) -> f32 {
    LABEL_H + style().h + card_row::under_band(band)
}

/// Card `index` of the row, drawn (`at_drawn`) or at its spring target.
pub(crate) fn more_rect(row: &CardRow, index: usize, top: f32, at_drawn: bool) -> Rect {
    let base = card_row::tile_rect(index, style().margin_x, style().w + style().gap, row.scroll_x(), top + LABEL_H, (style().w, style().h));
    base.scaled(if at_drawn { row.scale(index) } else { style().focus_scale() })
}

/// The row's heading: Litefin's `More from Season N` (`MoreFromValue`), the Specials' own words.
fn more_heading(d: &Detail) -> CString {
    let words = if d.season > 0 {
        nj_platform::i18n::msg::details_features_more_from_season(d.season)
    } else {
        nj_platform::i18n::msg::details_features_more_from_specials().to_owned()
    };
    CString::new(words).unwrap_or_default()
}

fn still<'a>(d: &'a Detail, ep: &'a Episode) -> Art<'a> {
    Art::Still(Some(super::episodes::tile_facts(d, ep)))
}

pub(crate) fn draw_more(p: Painter, d: &Detail, include: bool, row: &CardRow, top: f32, focused: Option<usize>,
    measure: &dyn nj_machine::machine::Measure) {
    let eps: Vec<&Episode> = more(d, include).collect();
    if eps.is_empty() {
        return;
    }
    let heading = more_heading(d);
    super::section::heading(p, &heading, top - row.lift());
    card_row::strip(
        p,
        row,
        eps.len(),
        focused.map_or(-1, |i| i as i32),
        top + LABEL_H,
        (style().w, style().h),
        style().w + style().gap,
        &style(),
        crate::ui::consts::SCR_W,
        |i| still(d, eps[i]),
        |i| super::episodes::tile_facts(d, eps[i]).resume.map(|r| r.frac),
        |_| TileLabel::default(),
        |_, _, _, _| {},
        measure,
    );
}

pub(crate) fn draw_more_focused(p: Painter, d: &Detail, include: bool, row: &CardRow, index: usize, top: f32, press: f32,
    measure: &dyn nj_machine::machine::Measure) {
    let Some(ep) = more_at(d, include, index) else { return };
    let base = card_row::tile_rect(index, style().margin_x, style().w + style().gap, row.scroll_x(), top + LABEL_H, (style().w, style().h));
    let scale = row.scale(index) * press;
    let facts = super::episodes::tile_facts(d, ep);
    let resume = facts.resume.map(|r| r.frac);
    card_row::draw_focused(p, Art::Still(Some(facts)), base.scaled(scale), scale, &style(), resume,
        &TileLabel::default().settling(row.settle_lag(more_len(d, include), index, &style())), measure);
}

/// Next Up: its heading (risen over a popped still, as a shelf's) and its card.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_next_up(p: Painter, d: &Detail, ep: &Episode, row: &CardRow, top: f32, grid: bool, focused: bool,
    measure: &dyn nj_machine::machine::Measure, bar: bool) {
    super::section::heading(p, nj_platform::i18n::msg::details_features_next_up_c(), top - if grid { row.lift() } else { 0.0 });
    draw_next_up_card(p, d, ep, row, top, grid, focused, 1.0, measure, bar);
}

/// ...its card alone, as the focused layer draws it over the page.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_next_up_card(p: Painter, d: &Detail, ep: &Episode, row: &CardRow, top: f32, grid: bool, focused: bool,
    press: f32, measure: &dyn nj_machine::machine::Measure, bar: bool) {
    let scale = row.scale(0) * press;
    if grid {
        let facts = super::episodes::tile_facts(d, ep);
        let resume = facts.resume.map(|r| r.frac);
        card_row::draw_cell(p, Art::Still(Some(facts)), next_up_rect(top, true).scaled(scale), scale, &style(), resume,
            &TileLabel::default(), focused, measure);
    } else {
        super::episodes::draw_lone(p, d, ep, top + LABEL_H, focused, scale, measure, bar);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ep(rk: &str) -> Episode {
        Episode { rk: rk.into(), season: 1, title: format!("Episode {rk}"), ..Default::default() }
    }

    /// Next Up is a series page's, from the server's next episode, and Hide Next Up takes it off;
    /// More From This Season lists the season without the open episode unless Include Current
    /// Episode puts it back, in the season's order, and its keys stay inside their range.
    #[test]
    fn the_rows_list_what_litefin_lists() {
        let show = Detail { is_show: true, kind: "show".into(), on_deck: Some(ep("e3")), ..Default::default() };
        assert_eq!(next_up(&show, false).map(|e| e.rk.as_str()), Some("e3"));
        assert!(next_up(&show, true).is_none(), "Hide Next Up");
        assert!(next_up(&Detail { is_show: true, ..Default::default() }, false).is_none(), "nothing next, no row");
        let film = Detail { kind: "movie".into(), on_deck: Some(ep("e3")), ..Default::default() };
        assert!(next_up(&film, false).is_none(), "a series page's alone");
        let page = Detail { kind: "episode".into(), rk: "e2".into(), season: 1,
            season_episodes: vec![ep("e1"), ep("e2"), ep("e3")], ..Default::default() };
        let rks = |include| more(&page, include).map(|e| e.rk.clone()).collect::<Vec<_>>();
        assert_eq!(rks(false), ["e1", "e3"], "the open episode is left out");
        assert_eq!(rks(true), ["e1", "e2", "e3"], "Include Current Episode");
        assert_eq!((more_len(&page, false), more_at(&page, false, 1).map(|e| e.rk.as_str())), (2, Some("e3")));
        assert!(more(&Detail { kind: "episode".into(), ..Default::default() }, true).next().is_none());
        for i in 0..MAX_MORE {
            assert_eq!(more_locate(more_elem(i).unwrap()), Some(i));
        }
        assert!(more_elem(MAX_MORE).is_none());
        assert_ne!(more_locate(NEXT_UP_ELEM), Some(0), "Next Up's key is its own");
    }

    /// The headings name the season, as Litefin's `More from Season N`, and fit a row in every
    /// shipped language.
    #[test]
    fn the_headings_name_the_season_and_fit_in_every_language() {
        use nj_machine::machine::Measure;
        for language in nj_platform::i18n::SHIPPED {
            let _guard = nj_platform::i18n::language_on_this_thread_for_test(language);
            let measure = nj_base::fontcov::advances::ShippedMeasure;
            let row_w = crate::ui::detail_layout::INFO_R - super::super::section::row_x();
            for heading in [more_heading(&Detail { season: 12, ..Default::default() }), more_heading(&Detail::default()),
                nj_platform::i18n::msg::details_features_next_up_c().to_owned()] {
                let w = measure.width(&heading, super::super::section::HEADING_SZ, true);
                assert!(w < row_w, "{}: {heading:?} is {w:.0}px", language.tag());
            }
        }
        let _en = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        assert_eq!(more_heading(&Detail { season: 2, ..Default::default() }).to_str().unwrap(), "More from Season 2");
    }
}
