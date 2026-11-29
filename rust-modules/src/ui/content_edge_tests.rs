//! content-edge slice: the published content edge and the shared geometry laid from it. At the
//! rail's edge every value is the one its constant held; at the hidden edge every page starts at
//! Litefin's `#page-container { left: 0 }` with its own padding and widens to the same right edge.
use super::*;
use crate::ui::card_row::RowStyle;
use crate::ui::detail_layout as lay;
use crate::ui::route_screen::RouteLayout;
use crate::ui::{landing_hero, poster_grid, Rect};

/// Beside the shown rail every derived value is the constant it replaced, bit for bit.
#[test]
fn the_shown_edge_is_every_build_s_geometry() {
    let _edge = wear_edge_for_test(false);
    assert_eq!(content_left(), 100.0);
    assert_eq!((card_left(), RowStyle::home().margin_x, RowStyle::episode().margin_x), (178.0, 178.0, 178.0));
    assert_eq!(poster_grid::left(), 156.0, "the library's first box at 150, its picture 6 in");
    let grid = poster_grid::style();
    assert_eq!((grid.w, grid.h, grid.margin_x), (poster_grid::CARD_W, poster_grid::CARD_H, poster_grid::left()));
    assert_eq!((lay::split_x(), lay::info_x()), (160.0, 620.0));
    assert_eq!(lay::split_top(), 0.05 * (SCR_W - 100.0), "5% of the page beside the rail");
    assert_eq!((landing_hero::text_x(), landing_hero::banner_x()), (180.0, 175.0));
    assert_eq!(RouteLayout::panel().menu.x, 100.0);
}

/// With the rail hidden the pages start at the screen's edge plus their own padding and keep their
/// right edges, so each widens by the rail's 100: the rows, the Library grid (whose cards widen,
/// seven still across), the details split and column, the hero copy and the Settings panel.
#[test]
fn the_hidden_edge_widens_every_page_into_the_rail_s_column() {
    let shown = {
        let _edge = wear_edge_for_test(false);
        (poster_grid::style_for(7), lay::info_w(), RouteLayout::panel())
    };
    let _edge = wear_edge_for_test(true);
    assert_eq!(content_left(), 0.0);
    assert_eq!((card_left(), RowStyle::home().margin_x, RowStyle::episode().margin_x), (78.0, 78.0, 78.0));
    let grid = poster_grid::style_for(7);
    assert_eq!((poster_grid::left(), grid.margin_x), (56.0, 56.0));
    let last = poster_grid::left() + 6.0 * (grid.w + grid.gap) + grid.w;
    let last_shown = 156.0 + 6.0 * (shown.0.w + shown.0.gap) + shown.0.w;
    assert!((last - last_shown).abs() < 0.01, "the seventh picture ends where it did ({last} {last_shown})");
    assert!(grid.w > shown.0.w && grid.h > shown.0.h, "every card widens into the column");
    assert_eq!(poster_grid::cell(0, 400.0, 0.0, &[]), {
        let _s = wear_edge_for_test(false);
        poster_grid::cell(0, 400.0, 0.0, &[])
    }, "the Collection page's cells keep the overscan frame");
    assert_eq!((lay::split_x(), lay::info_x(), lay::INFO_R), (60.0, 520.0, SCR_W - MARGIN_X));
    assert_eq!(lay::info_w(), shown.1 + 100.0);
    assert_eq!(lay::split_top(), 0.05 * SCR_W, "5% of the screen's width");
    assert_eq!(lay::Layout::PosterLeft.poster(630.0), Some(Rect::new(60.0, lay::split_top(), lay::POSTER_W, 630.0)));
    assert_eq!(lay::Layout::PosterLeft.column(), (520.0, lay::INFO_R));
    assert_eq!(lay::Layout::PosterRight.column(), (60.0, 60.0 + lay::info_w()));
    assert_eq!(lay::Layout::BackdropLeft.column(), (60.0, lay::INFO_R));
    assert_eq!(lay::Layout::BackdropMinimal.top(), {
        let _s = wear_edge_for_test(false);
        lay::Layout::BackdropMinimal.top()
    }, "the backdrop layouts stand 16vh down at every edge");
    assert_eq!((landing_hero::text_x(), landing_hero::banner_x()), (80.0, 75.0));
    let panel = RouteLayout::panel();
    assert_eq!(panel.menu.x, 0.0, "the category list from the screen's edge");
    assert_eq!(panel.content.x, shown.2.content.x - 100.0);
    assert_eq!(panel.content.x + panel.content.w, shown.2.content.x + shown.2.content.w, "the panel widens to its right edge");
}

/// The edge moves once per change, a publication of the same edge is a compare, the pages' edge
/// and Settings' move apart, and the test guard hands the thread both back.
#[test]
fn publishing_moves_the_edge_once() {
    let _edge = wear_edge_for_test(false);
    assert!(publish_content_left(true));
    assert!(!publish_content_left(true));
    assert_eq!((content_left(), panel_left()), (CONTENT_LEFT_HIDDEN, CONTENT_LEFT_SHOWN), "Settings keeps its own");
    assert_eq!(RouteLayout::panel().menu.x, CONTENT_LEFT_SHOWN);
    assert!(publish_panel_left(true));
    assert!(!publish_panel_left(true));
    assert!(publish_content_left(false));
    assert_eq!((content_left(), panel_left()), (CONTENT_LEFT_SHOWN, CONTENT_LEFT_HIDDEN), "and the page its own");
    assert!(publish_panel_left(false));
    {
        let _hidden = wear_edge_for_test(true);
        assert_eq!((content_left(), panel_left()), (CONTENT_LEFT_HIDDEN, CONTENT_LEFT_HIDDEN));
    }
    assert_eq!((content_left(), panel_left()), (CONTENT_LEFT_SHOWN, CONTENT_LEFT_SHOWN));
}
