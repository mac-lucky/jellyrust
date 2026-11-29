//! library-modes slice: Litefin's library view modes through the shared grid machinery: each
//! view's geometry, its D-pad walk, its page window and scroll, its pointer hit columns, and the
//! alphabet bar or column beside it in every view.
use super::layout::{Layout, LibraryView, card_left, CARD_RIGHT, COLUMN_X, CONTENT_TOP};
use crate::ui::consts::{MARGIN_Y, SCR_H};
use crate::ui::screen::Dir;

/// Every view at every column count its Items per row offers.
fn views() -> Vec<(LibraryView, usize)> {
    use crate::catalog::session::UiPrefs;
    LibraryView::LADDER.iter().flat_map(|&v| {
        let ladder = UiPrefs::library_column_ladder(v);
        let cols: Vec<usize> = if ladder.is_empty() { vec![1] } else { ladder.iter().map(|&c| usize::from(c)).collect() };
        cols.into_iter().map(move |c| (v, c))
    }).collect()
}

fn grid(view: LibraryView, cols: usize, rows: usize, alpha_right: bool) -> Layout {
    Layout::new(&[], rows, true).with_view(view, cols).with_alpha_right(alpha_right)
}

/// Each view lays Litefin's cards: its column count across the same content box at the shared
/// gap, the last card ending where the band does, portrait posters 2:3, thumbs 16:9, banners a
/// 155 box, the list one full-width row 110 tall; and the poster view is today's grid.
#[test]
fn each_view_lays_its_cards_across_the_content_box() {
    for (view, cols) in views() {
        for alpha_right in [false, true] {
            let lay = grid(view, cols, 40, alpha_right);
            let want = if view == LibraryView::List { 1 } else { cols };
            assert_eq!(lay.cols(), want, "{view:?} {cols}");
            assert_eq!(lay.cell_x(0), card_left());
            assert!((lay.grid_right() - lay.card_right()).abs() < 0.01, "{view:?} {cols}: the last card ends at the band");
            if want > 1 {
                let pitch = lay.cell_x(1) - lay.cell_x(0);
                assert!((pitch - lay.card_w() - crate::ui::poster_grid::GAP).abs() < 0.01, "{view:?} {cols}: the shared gap");
            }
            let aspect = lay.card_h() / lay.card_w();
            match view {
                // the shared card's 2:3 picture (`consts::card_image`): 1.5 of the box inside its border
                LibraryView::Poster | LibraryView::SmallPoster => assert!(
                    (lay.card_h() - 1.5 * (lay.card_w() + 2.0 * crate::ui::theme::FOCUS_RING_W)).abs() < 0.01, "{view:?} {cols}: {aspect}"),
                LibraryView::Thumb => assert!((aspect - 0.5625).abs() < 0.02, "{view:?} {cols}: {aspect}"),
                LibraryView::Banner => assert_eq!(lay.card_h() + 2.0 * crate::ui::consts::CARD_INSET, 155.0),
                LibraryView::List => assert_eq!(lay.card_h(), crate::ui::list_card::ROW_H),
            }
            assert!(lay.grid_pitch() > lay.card_h(), "{view:?}: rows never touch");
            assert_eq!(lay.labelled(), !matches!(view, LibraryView::Banner | LibraryView::List));
        }
    }
    let today = Layout::new(&[], 40, true);
    assert_eq!(grid(LibraryView::Poster, 7, 40, false), today, "the poster view at seven is today's grid");
    assert_eq!((grid(LibraryView::Poster, 7, 40, false).card_w(), grid(LibraryView::Poster, 7, 40, false).card_h()),
        (today.card_w(), today.card_h()));
    let mut widths: Vec<f32> = [8, 9, 10, 12].iter().map(|&c| grid(LibraryView::SmallPoster, c, 9, false).card_w()).collect();
    widths.insert(0, grid(LibraryView::Poster, 7, 9, false).card_w());
    assert!(widths.windows(2).all(|w| w[0] > w[1]), "small posters are smaller than seven posters: {widths:?}");
}

/// An Episodes listing draws the thumb view at its Items per row (four by default, as every
/// build drew it), whatever the default view.
#[test]
fn an_episodes_listing_is_the_thumb_view() {
    let four = Layout::new(&[], 40, true).with_episodes(true);
    assert_eq!((four.view(), four.cols()), (LibraryView::Thumb, 4));
    assert_eq!(four.with_view(LibraryView::Thumb, 4), four, "today's episode grid is the thumb view at four");
    assert_eq!(four.with_view(LibraryView::Thumb, 6).cols(), 6);
}

/// The D-pad walks each view's own columns: Right to the next card in a row, Down a whole row,
/// never off the grid; the list walks up and down only.
#[test]
fn the_focus_walk_follows_each_views_columns() {
    use crate::ui::poster_grid::neighbour;
    for (view, cols) in views() {
        let lay = grid(view, cols, 10, false);
        let (cols, len) = (lay.cols(), 10 * lay.cols());
        assert_eq!(neighbour(0, len, cols, Dir::Down), Some(cols).filter(|&i| i < len), "{view:?}");
        assert_eq!(neighbour(0, len, cols, Dir::Right), (cols > 1).then_some(1), "{view:?}");
        assert_eq!(neighbour(cols - 1, len, cols, Dir::Right), None, "{view:?}: the row ends");
        assert_eq!(neighbour(0, len, cols, Dir::Up), None);
        assert_eq!(neighbour(len - 1, len, cols, Dir::Down), None, "{view:?}: the grid ends");
        if view == LibraryView::List {
            assert_eq!((neighbour(3, len, cols, Dir::Left), neighbour(3, len, cols, Dir::Right)), (None, None));
            assert_eq!(neighbour(3, len, cols, Dir::Down), Some(4));
        }
    }
}

/// Paging and scroll: every focused row of every view is revealed whole inside the frame, the
/// page window holds it and stays bounded, and the last row reaches the panel.
#[test]
fn each_view_reveals_its_focused_row_and_pages_a_bounded_window() {
    for (view, cols) in views() {
        let rows = 400;
        for focused in [0usize, 1, 7, rows - 1] {
            let lay = grid(view, cols, rows, false).with_grid_focus(Some(focused));
            let scroll = lay.row_reveal(focused);
            assert!(scroll <= lay.max_scroll() + 0.01, "{view:?} {cols} row {focused}");
            let y = lay.row_y(focused, scroll);
            assert!(y >= CONTENT_TOP - 0.01 || focused == 0, "{view:?} {cols} row {focused}: under the top at {y}");
            assert!(y + lay.card_h() + lay.under_h() <= SCR_H - MARGIN_Y + 0.01, "{view:?} {cols} row {focused}: above the bottom");
            let (lo, hi) = lay.visible_rows(scroll);
            assert!((lo..hi).contains(&focused), "{view:?} {cols}: {lo}..{hi} holds row {focused}");
            assert!(hi - lo <= lay.rows_per_screen() + 3, "{view:?} {cols}: a bounded window {lo}..{hi}");
        }
        let lay = grid(view, cols, rows, false);
        let bottom = CONTENT_TOP + lay.doc_h() - lay.row_reveal(rows - 1);
        assert!(bottom <= SCR_H + 0.01, "{view:?} {cols}: the last row is on the panel ({bottom})");
    }
}

/// Pointer hits: each card's drawn cell is where its column and row say, cells never overlap, and
/// a point at a card's centre is in that card's cell alone, in every view.
#[test]
fn each_views_hit_columns_are_its_drawn_cells() {
    for (view, cols) in views() {
        let lay = grid(view, cols, 6, false);
        let cell = |i: usize| crate::ui::Rect::new(lay.cell_x(i % lay.cols()), lay.row_y(i / lay.cols(), 0.0), lay.card_w(), lay.card_h());
        let len = 6 * lay.cols();
        for i in 0..len {
            let c = cell(i);
            let hits: Vec<usize> = (0..len).filter(|&j| cell(j).contains(c.cx(), c.cy())).collect();
            assert_eq!(hits, [i], "{view:?} {cols}: card {i}'s centre");
        }
    }
}

/// The alphabet in every view: the bar above the grid with the grid under it, or the right-hand
/// column with every view's last card ending short of it; and a letter's first title, wherever it
/// falls, is revealed on screen by its row.
#[test]
fn the_alphabet_stands_beside_every_view() {
    for (view, cols) in views() {
        let top = grid(view, cols, 40, false);
        assert!(top.alpha_y(0.0) + super::layout::ALPHA_H < top.row_y(0, 0.0), "{view:?}: the bar above the grid");
        assert!(top.grid_right() <= CARD_RIGHT + 0.01);
        let right = grid(view, cols, 40, true);
        assert!(right.grid_right() < COLUMN_X, "{view:?} {cols}: the grid ends before the column");
        assert!(right.row_y(0, 0.0) < top.row_y(0, 0.0), "{view:?}: the head loses the bar's band");
        for lay in [top, right] {
            for first in [0usize, 37, 150, 239] {
                let row = first / lay.cols();
                if row >= lay.rows { continue; }
                let at = lay.with_grid_focus(Some(row));
                let y = at.row_y(row, at.row_reveal(row));
                assert!(y + at.card_h() <= SCR_H && y + at.card_h() > 0.0, "{view:?}: the letter's title {first} is on screen");
            }
        }
    }
}

/// A landscape card much wider than the shared still box asks the transcoder for its own picture
/// (three thumbs a row, every banner), so no texture is stretched onto the panel; the Episodes
/// grid's four a row and the narrower views keep the box every build asked for, and the box is
/// what the card's art request (the draw's and the lookahead's one seam) asks.
#[test]
fn a_wide_landscape_card_asks_for_its_own_size() {
    use crate::ui::widgets::card_art_request;
    let item = crate::catalog_fetch::PmsMovie { thumb: "/poster".into(), art: "/art".into(), ..Default::default() };
    for (view, cols) in views() {
        for alpha_right in [false, true] {
            let lay = grid(view, cols, 40, alpha_right);
            let wide = matches!(view, LibraryView::Thumb | LibraryView::Banner) && lay.card_w() > 1.25 * crate::ui::card_row::RowStyle::episode().w;
            assert_eq!(lay.still_box().is_some(), wide, "{view:?} {cols}");
            let asked = card_art_request(&super::parts::view_art(&lay, &item, false), lay.card_w()).map(|(_, _, w, h)| (w, h)).unwrap();
            if let Some(own) = lay.still_box() {
                assert!(own.0 as f32 >= lay.card_w() && own.1 as f32 >= lay.card_h(), "{view:?} {cols}: {own:?}");
                assert_eq!(asked, own, "{view:?} {cols}");
            }
        }
    }
    for cols in [3, 2] { assert!(grid(LibraryView::Banner, cols, 40, false).still_box().is_some(), "banners at {cols}"); }
    assert!(grid(LibraryView::Thumb, 3, 40, false).still_box().is_some());
    let episodes = Layout::new(&[], 40, true).with_episodes(true);
    assert_eq!(episodes.still_box(), None, "today's Episodes grid asks today's box");
    let still = crate::catalog_fetch::PmsMovie { kind: 3, still: "/still".into(), ..Default::default() };
    assert_eq!(card_art_request(&super::parts::view_art(&episodes, &still, false), episodes.card_w()).map(|(_, _, w, h)| (w, h)),
        Some((388, 222)));
}
