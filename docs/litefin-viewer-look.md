# Look values the viewer's settings change

Read before using or adding a colour, corner, button style, icon, text size or page left edge. Upstream's
`ui/CLAUDE.md` names constants (`theme::TEXT_PRIMARY`, `TEXT_SECONDARY`, `CARD_RING_RAD`,
`CONTROL_IDLE_FILL`); here they are the lower-case functions below. Settings > Display decides them, the
app publishes them once a frame into thread-locals (`app::bridge` `capture_chrome`), and the defaults draw
bit for bit what the constants did.

**Call them at draw or layout time.** A `const`, a `static` or a field filled at mount freezes the old
value; a cache must key on the value it used. A table that needs one early holds the `fn` pointer
(`table.rs` `Metrics`).

## Accent, corners, ground (`theme.rs`, `theme_modes.rs`)

- Accent: `theme::brand_fill()` and every role derived from it (also in the `sidebar`, `osd`, `home_lf`,
  `browse_lf`, `cards_lf` and `settings_lf` modules).
- Corners: `theme::radius::base()`/`lg()` and `card_ring_rad()`; panels and stills take their own rungs
  (`radius::menu()`, `sheet()`, `alert()`, `thumb()`), so Rounded corners off squares them too.
- Ground (Theme Mode, Lighter Background, Override Theme Color): every page, surface and ink role a mode
  changes, such as `surface_app()`, `surface_panel()`, `card_bg()`, `text_primary()`, `hairline()` and
  `control_idle_fill()`.
- The light canvases (Frost, Paper, Light Classic: `Ground::flipped`) put dark ink on a light page, so
  white chrome that sits ON THE PAGE is a function: `theme::ramp(dark_a, light_a)` for the white ramp,
  `control_idle_ink()` for a label on the mode's own plate, `overlay_dim(a)` for a dim. A `with_a(WHITE, a)`
  role is right only on artwork.
- Fine print: `TEXT_TERTIARY` (a constant) on artwork and video, `text_tertiary()` on the page, panels and
  washes. `CONTROL_IDLE_INK` is for the video film and the dark modes' keyed face.
- The player draws inside `theme::over_video`, which keeps its dark chrome. Home's hero copy takes the ink
  of the light canvas's pale wash (`theme::hero_wash`).

## Buttons, borders, icons, loaders (`theme_look.rs`; its `//!` has the tables)

- A control Litefin fills from `--jf-btn-primary-*` reads `theme::primary_button()`.
- An idle border that Hide unfocused borders covers goes through `theme::rest_border`.
- Choose an outline or filled mark with `icons::face`; `icons::draw` and `widgets::Spinner` read the icon
  style and the loader themselves.
- Text inputs and episode cards keep their own focus roles in every style.

## Text scale (80% to 140%)

- Pass the rung, never scale it yourself: `nj_gfx::text::scaled` applies the scale behind every draw and
  measure.
- Key a memo of a measured width on `nj_gfx::text::scaled(sz)`, or drop it when `scale_pct()` changes.
- A length set for a rung (a leading, a line box, a note row) grows with `theme::grown`. A fixed-height
  card shows fewer lines instead of spilling.
- The subtitle caption and `app::diagnostics` draw and measure inside `nj_gfx::text::unscaled()`.
- `size::DIAGNOSTIC` also serves the debug overlay (`app::debug_overlay`), and still never product chrome.

## Content edge (Sidebar Mode)

A hidden sidebar moves a page's left edge from the rail's 100 to 0. It is published once a frame, and again
when a navigation commits (`Rig::nav_committed`), before the new top page is laid out.

- Lay a page out from `consts::content_left()` and what derives from it: `card_left()`,
  `RowStyle::home()`/`episode()`, `poster_grid::left()`/`style_for`, `detail_layout::split_x()`/`info_x()`/
  `split_top()`, `landing_hero::text_x()`.
- Settings wears the rail and has its own edge, `consts::panel_left()`: one shared edge moved the page under
  it 100 px on every open and close. A closing Settings keeps its edge until it has faded out.
- A page that keeps its layout remembers the edge it used, lays out once when the edge moves and keeps focus
  on the same item (`CardRow::settle_at_edge`). A geometry cache keys on the edge too (`LayoutStamp`, the
  season strip's `Metrics`).
- A grid in a fixed frame (the Collection page's `poster_grid::cell`) draws with `poster_grid::cell_style`,
  not `style()`: the style's width places and sizes the label.
- The edge follows the mode, not the reveal: a hidden rail sliding in overlays the page, and its column
  covers the page's pointer stops meanwhile.

## Tests

Wear a value instead of changing a global; dropping it puts the old one back: `theme::wear_for_test`
(palette), `wear_mode_for_test`, `wear_look_for_test`, `consts::wear_edge_for_test`. The defaults are pinned
by `accent_tests`, `modes_tests`, `light_tests`, `look_tests` and `consts::content_edge_tests`.
