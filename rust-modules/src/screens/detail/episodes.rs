//! The season's episode list for [`super::DetailScreen`]: Litefin's season page in its default
//! `list` layout (`docs/litefin-look.md` 5, `styles/season.css`), or its `grid` (Episode Layout,
//! details-features slice: [`grid_rect`]).
//!
//! Each episode is one 250-tall row on an accent-dark card: the still on the left, the index,
//! title, meta and four lines of overview beside it, and a round button at the right. A row owns
//! two element identities: the card plays (and may be held for its item menu), the round button
//! opens the episode's own detail page. Encoding the stop in the key keeps both targets distinct
//! through restoration and reconciliation.

use std::ffi::CString;

use crate::metadata::{Detail, Episode};
use nj_machine::machine::GroupId;
use crate::ui::text_lift::TextLift;
use crate::ui::text_view::TextView;
use crate::ui::widgets::{self, PosterMark};
use crate::ui::{theme, Env, Painter, Rect, View};

pub(crate) const EPISODES_ELEM_RANGE_START: u32 = 128;
pub(crate) const EPISODES_ELEM_RANGE_END: u32 = 640;
pub(crate) const EPISODES_GROUP: GroupId = GroupId(2);

pub(crate) const MAX_ITEMS: usize =
    ((EPISODES_ELEM_RANGE_END - EPISODES_ELEM_RANGE_START) / 2) as usize;
/// The list: 20 above the first row, rows 250 tall and 24 apart, 80 below the last (5).
pub(crate) const LIST_TOP: f32 = 20.0;
pub(crate) const ROW_H: f32 = 250.0;
pub(crate) const ROW_GAP: f32 = 24.0;
pub(crate) const PITCH: f32 = ROW_H + ROW_GAP;
pub(crate) const LIST_BOTTOM: f32 = 80.0;
fn list_x() -> f32 {
    super::section::row_x()
}
fn list_w() -> f32 {
    crate::ui::detail_layout::INFO_R - list_x()
}
/// The still: 390 wide, the row's full height, on the card's left.
const THUMB_W: f32 = 390.0;
/// The text block's padding (18 x 24) and its runs: index 24/700, title 22.4/600 on one line,
/// meta 19.2 secondary, overview 20.8 secondary at .8 for four lines.
const PAD_X: f32 = 24.0;
const PAD_Y: f32 = 18.0;
const INDEX_SZ: i32 = theme::size::lf::S24;
const TITLE_SZ: i32 = theme::size::lf::S22;
const META_SZ: i32 = theme::size::lf::S19;
const OVERVIEW_SZ: i32 = theme::size::lf::S21;
const OVERVIEW_LEAD: f32 = OVERVIEW_SZ as f32 * 1.5;
const OVERVIEW_LINES: usize = 4;
const OVERVIEW_A: f32 = 0.8;
const LINE_GAP: f32 = 6.0;
/// The round button at the row's right: 64px, centred on the row.
const BTN_D: f32 = 64.0;
/// The card's corner and the focus treatment: scale 1.02 and a 3px accent ring (5).
fn card_radius() -> f32 {
    theme::radius::base()
}
pub(crate) const FOCUS_SCALE: f32 = 1.02;
/// The focused card's pop this frame: [`FOCUS_SCALE`], or none under Disable Card Scaling.
pub(crate) fn focus_scale() -> f32 {
    crate::ui::card_row::card_pop(FOCUS_SCALE)
}
/// The round button's focus pop.
const BTN_FOCUS_SCALE: f32 = 1.1;
pub(crate) const STALE_ALPHA: f32 = 0.35;
const TEXT_X: f32 = THUMB_W + PAD_X;
fn text_w() -> f32 {
    list_w() - TEXT_X - PAD_X - BTN_D - PAD_X
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Row {
    /// The row's card: plays the episode.
    #[default]
    Still,
    /// The round button: opens the episode's detail page.
    Text,
}

pub(crate) fn elem(index: usize, row: Row) -> Option<u32> {
    (index < MAX_ITEMS)
        .then_some(EPISODES_ELEM_RANGE_START + index as u32 * 2 + u32::from(row == Row::Text))
}

pub(crate) fn locate(key: u32) -> Option<(usize, Row)> {
    if !(EPISODES_ELEM_RANGE_START..EPISODES_ELEM_RANGE_END).contains(&key) {
        return None;
    }
    let raw = key - EPISODES_ELEM_RANGE_START;
    Some((
        (raw / 2) as usize,
        if raw & 1 == 0 { Row::Still } else { Row::Text },
    ))
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Action {
    None,
    Play(usize),
    OpenDetail(crate::catalog::ServerId, String),
}

pub(crate) fn action(d: &Detail, key: u32, loading: bool) -> Action {
    if loading {
        return Action::None;
    }
    let Some((i, row)) = locate(key) else {
        return Action::None;
    };
    let Some(ep) = d.episodes.get(i) else {
        return Action::None;
    };
    match row {
        // A missing episode has nothing to play: its card answers nothing.
        Row::Still if ep.missing => Action::None,
        Row::Still => Action::Play(i),
        Row::Text => Action::OpenDetail(d.sid, ep.rk.clone()),
    }
}

/// details-features slice: what OK on grid card `key` does: open its episode's page, missing
/// episode or not (Litefin's grid navigates; it plays nothing).
pub(crate) fn grid_action(d: &Detail, key: u32, loading: bool) -> Action {
    match locate(key).filter(|_| !loading).and_then(|(i, _)| d.episodes.get(i)) {
        Some(ep) => Action::OpenDetail(d.sid, ep.rk.clone()),
        None => Action::None,
    }
}

/// Row `i`'s top below the section top `top`.
pub(crate) fn row_top(i: usize, top: f32) -> f32 {
    top + LIST_TOP + i as f32 * PITCH
}

/// Row `i`'s card at rest.
pub(crate) fn still_rect(i: usize, top: f32) -> Rect {
    Rect::new(list_x(), row_top(i, top), list_w(), ROW_H)
}

/// Row `i`'s round button at rest.
pub(crate) fn button_rect(i: usize, top: f32) -> Rect {
    let card = still_rect(i, top);
    Rect::new(card.x + card.w - PAD_X - BTN_D, card.y + (ROW_H - BTN_D) * 0.5, BTN_D, BTN_D)
}

/// The row nearest screen line `y` for a list whose section top is `top` — the seat focus takes
/// when it enters the list from above or below.
pub(crate) fn row_near_y(y: f32, top: f32, n: usize) -> usize {
    let i = ((y - top - LIST_TOP) / PITCH).floor().max(0.0) as usize;
    i.min(n.saturating_sub(1))
}

pub(crate) fn block_h(d: &Detail) -> f32 {
    let n = d.episodes.len().min(MAX_ITEMS);
    if n == 0 { 0.0 } else { LIST_TOP + n as f32 * PITCH - ROW_GAP }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glyph {
    Play,
    Watched,
    None,
}

struct State {
    glyph: Glyph,
    label: String,
    progress: Option<f32>,
}

fn state(ep: &Episode) -> State {
    let in_progress = ep.dur_ms > 0 && ep.resume_ms > 0 && ep.resume_ms < ep.dur_ms;
    if in_progress {
        return State {
            glyph: Glyph::None,
            label: crate::ui::fmt::time_left(ep.dur_ms - ep.resume_ms),
            progress: Some((ep.resume_ms as f32 / ep.dur_ms as f32).clamp(0.0, 1.0)),
        };
    }
    State {
        glyph: if ep.watched { Glyph::Watched } else { Glyph::Play },
        label: super::hero::runtime(ep.dur_ms).unwrap_or_default(),
        progress: None,
    }
}

pub(crate) fn watch_state(ep: &Episode) -> PosterMark {
    let st = state(ep);
    if st.progress.is_some() {
        PosterMark::InProgress
    } else if st.glyph == Glyph::Watched {
        PosterMark::Watched
    } else {
        PosterMark::None
    }
}

/// The meta line: the runtime (or time left), the air date and the content rating, led by the
/// Missing mark for an episode the library lacks (Unaired when it has not aired yet).
fn meta_line(ep: &Episode) -> String {
    let date = crate::ui::fmt::pretty_date(&ep.aired, 0);
    let missing = if ep.unaired { nj_platform::i18n::msg::details_episode_unaired() }
        else if ep.missing { nj_platform::i18n::msg::details_episode_missing() } else { "" }.to_string();
    [missing, state(ep).label, date, ep.rating.clone()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("   ")
}

/// Draw the rows whose cards are on screen. `scale(i)` is row `i`'s card pop, `lift(i)` its
/// button's focus progress; `bar` is false under Hide Progress Bar.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    p: Painter,
    d: &Detail,
    top: f32,
    focused: Option<(usize, Row)>,
    scale: impl Fn(usize) -> f32,
    lift: impl Fn(usize) -> TextLift,
    measure: &dyn nj_machine::machine::Measure,
    meta: crate::metadata::MetadataView<'_>,
    bar: bool,
) {
    let stale = if meta.season_loading() { STALE_ALPHA } else { 1.0 };
    let p = p.alpha(stale);
    for (i, ep) in d.episodes.iter().take(MAX_ITEMS).enumerate() {
        let y = row_top(i, top);
        if y > crate::ui::consts::SCR_H || y + ROW_H < 0.0 {
            continue;
        }
        draw_row(p, d, i, ep, top, focused, scale(i), &lift(i), measure, bar, true);
    }
}

/// The focused row, drawn again over its neighbours so its pop reads on top of them.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_focused(
    p: Painter,
    d: &Detail,
    index: usize,
    row: Row,
    top: f32,
    scale: f32,
    lift: &TextLift,
    measure: &dyn nj_machine::machine::Measure,
    meta: crate::metadata::MetadataView<'_>,
    bar: bool,
) {
    let Some(episode) = d.episodes.get(index) else { return };
    let stale = if meta.season_loading() { STALE_ALPHA } else { 1.0 };
    draw_row(p.alpha(stale), d, index, episode, top, Some((index, row)), scale, lift, measure, bar, true);
}

/// details-features slice: a lone list row with no round button whose top edge is at `top`: Next
/// Up's card in the list Episode Layout.
pub(crate) fn lone_rect(top: f32) -> Rect {
    still_rect(0, top - LIST_TOP)
}

/// ...and the row itself, popped by `scale`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_lone(p: Painter, d: &Detail, ep: &Episode, top: f32, focused: bool, scale: f32,
    measure: &dyn nj_machine::machine::Measure, bar: bool) {
    draw_row(p, d, 0, ep, top - LIST_TOP, focused.then_some((0, Row::Still)), scale, &TextLift::default(), measure, bar, false);
}

#[allow(clippy::too_many_arguments)]
fn draw_row(
    p: Painter,
    d: &Detail,
    i: usize,
    ep: &Episode,
    top: f32,
    focused: Option<(usize, Row)>,
    scale: f32,
    lift: &TextLift,
    measure: &dyn nj_machine::machine::Measure,
    bar: bool,
    button: bool,
) {
    let card_focused = focused == Some((i, Row::Still));
    // Without the pop (Disable Card Scaling) the focused plate still brightens, as Litefin's does.
    let pop = if focus_scale() > 1.0 { ((scale - 1.0) / (FOCUS_SCALE - 1.0)).clamp(0.0, 1.0) } else { f32::from(card_focused) };
    let card = still_rect(i, top).scaled(scale);
    p.rrect(card, card_radius(), card_radius(), theme::details_lf::episode_row(pop));
    let s = card.w / list_w();
    let thumb = Rect::new(card.x, card.y, THUMB_W * s, card.h);
    p.rrect(thumb, card_radius(), card_radius(), theme::card_placeholder());
    let (tex, tw, th) = if ep.thumb.is_empty() {
        (0, 0.0, 0.0)
    } else {
        // display-misc slice: a detail page's episode stills follow Details Image Quality
        crate::ui::tex::on_surface(crate::ui::tex::Surface::Details, || widgets::resolve_tex_wh_on(d.sid.raw(), &ep.thumb, 640, 360, 0))
    };
    if tex != 0 {
        p.tex_uv(tex, thumb.cover_uv(tw, th, crate::ui::Crop::Centre), thumb, card_radius(), theme::TINT_WHITE);
    }
    let st = state(ep);
    if let Some(frac) = st.progress.filter(|_| bar) {
        widgets::progress_bar(p, thumb, card_radius(), 6.0, frac);
    }
    let ring = if card_focused { 1.0 } else { pop };
    if ring > 0.0 {
        p.rring(card, card_radius(), theme::FOCUS_RING_W, theme::with_a(theme::focus_ring(), ring));
    }

    let x = card.x + TEXT_X * s;
    let mut y = card.y + PAD_Y;
    // One line each, elided to the block: index, title, meta. Each run is centred in its 1.5 line.
    let run = |text: &str, y: f32, sz: i32, ink: [f32; 4], bold: bool| -> f32 {
        let line = nj_gfx::text::elide_by(text, text_w(), false, |t| measure.width_str(t, sz, bold));
        let line_h = run_h(sz);
        if let Ok(c) = CString::new(line) {
            let ty = nj_gfx::text::text_vcenter_y(sz, i32::from(bold), y + line_h * 0.5);
            p.text(c.as_ptr(), x, ty, sz, ink, 0, i32::from(bold));
        }
        line_h
    };
    y += run(&ep.index.to_string(), y, INDEX_SZ, theme::text_primary(), true);
    y += run(&ep.title, y, TITLE_SZ, theme::text_primary(), true);
    let meta = meta_line(ep);
    let meta_y = y;
    if !meta.is_empty() {
        y += run(&meta, y, META_SZ, theme::text_secondary(), false);
    }
    if st.glyph == Glyph::Watched {
        let g = META_SZ as f32;
        let gap = if meta.is_empty() { 0.0 } else { 12.0 };
        let gx = x + measure.width_str(&meta, META_SZ, false) + gap;
        let gy = meta_y + (run_h(META_SZ) - g) * 0.5;
        crate::ui::icons::draw(p, crate::ui::icons::Icon::Check, Rect::new(gx, gy, g, g), theme::brand_active_ink());
    }
    if !ep.summary.is_empty() {
        TextView::new(&ep.summary, OVERVIEW_SZ, theme::with_a(theme::text_secondary(), OVERVIEW_A))
            .with_measure(measure)
            .leading(OVERVIEW_LEAD)
            .max_lines(overview_lines(y + LINE_GAP - card.y))
            .draw(p, Rect::new(x, y + LINE_GAP, text_w(), 0.0));
    }

    if !button {
        return;
    }
    let btn_focused = focused == Some((i, Row::Text));
    let btn = button_rect(i, top).scaled(1.0 + (BTN_FOCUS_SCALE - 1.0) * lift.factor());
    widgets::Button::new(c"".as_ptr(), theme::size::lf::S20, btn)
        .icon(crate::ui::icons::Icon::Info)
        .style(widgets::ControlStyle::Action { active: false })
        .focused(btn_focused)
        .draw(&Env::inert(), p);
    if btn_focused {
        p.rring(btn, btn.h * 0.5, theme::FOCUS_BORDER_W, theme::focus_border());
    }
}

/// One of the index, title and meta runs' line box: 1.5 lines of `sz`, grown with the Text scale
/// as the type is (display-look slice).
fn run_h(sz: i32) -> f32 {
    theme::grown(sz as f32 * 1.5, sz)
}

/// How many overview lines stand in the fixed-height card under a block starting `top` px below
/// the card's top: the design's four at 100%, fewer where a larger Text scale grows the runs and
/// the leading past the card (display-look slice).
fn overview_lines(top: f32) -> usize {
    let lead = theme::grown(OVERVIEW_LEAD, OVERVIEW_SZ);
    (((ROW_H - top) / lead).floor().max(1.0) as usize).min(OVERVIEW_LINES)
}

// ---- details-features slice: Litefin's Episode Layout grid (`.person-grid.landscape-grid` on
// its season page): three stills a row across the list's width, each card box 26 narrower than a
// third (12 either side and its border), its picture 225 tall over the card's label, 24 between
// rows and 16 above the first. The grid's cards are catalog cards: OK opens the episode's page, as
// Litefin's grid does, and the still wears no play mark (a card that navigates).

/// The grid's columns.
pub(crate) const GRID_COLS: usize = 3;
const GRID_TOP: f32 = 16.0;
fn grid_box() -> f32 {
    list_w() / GRID_COLS as f32 - 26.0
}
fn grid_pitch_x() -> f32 {
    grid_box() + 24.0
}
const GRID_ROW_GAP: f32 = 24.0;
/// The grid card's picture height, the same at every content edge (the grid widens, its rows
/// keep their pitch).
const GRID_H: f32 = 225.0;
/// The grid's card style: a picture 225 tall in its card box, the shared pop and motion.
pub(crate) fn grid() -> crate::ui::card_row::RowStyle {
    crate::ui::card_row::RowStyle {
        w: crate::ui::consts::card_image(grid_box(), 0.0).0,
        h: GRID_H,
        gap: grid_pitch_x() - crate::ui::consts::card_image(grid_box(), 0.0).0,
        margin_x: list_x() + 12.0 + crate::ui::consts::CARD_INSET,
        ..super::section::stills()
    }
}
const GRID_PITCH_Y: f32 = GRID_H + crate::ui::card_row::LABEL_BAND_COLLAPSED + GRID_ROW_GAP;

/// Episode `i`'s grid card at rest, its section top at `top`.
pub(crate) fn grid_rect(i: usize, top: f32) -> Rect {
    let (col, row) = (i % GRID_COLS, i / GRID_COLS);
    Rect::new(grid().margin_x + col as f32 * grid_pitch_x(), top + GRID_TOP + row as f32 * GRID_PITCH_Y, grid().w, grid().h)
}

/// The grid's height for `n` episodes: its rows, the last one's label band and no gap under it.
pub(crate) fn grid_h(n: usize) -> f32 {
    if n == 0 { 0.0 } else { GRID_TOP + n.div_ceil(GRID_COLS) as f32 * GRID_PITCH_Y - GRID_ROW_GAP }
}

/// The grid card nearest screen point (`x`, `y`) of a grid of `n` whose section top is `top`:
/// the seat focus takes when it enters the grid.
pub(crate) fn grid_near(x: f32, y: f32, top: f32, n: usize) -> usize {
    let row = ((y - top - GRID_TOP) / GRID_PITCH_Y).floor().max(0.0) as usize;
    let col = ((x - grid().margin_x) / grid_pitch_x()).floor().clamp(0.0, (GRID_COLS - 1) as f32) as usize;
    (row.min(n.saturating_sub(1) / GRID_COLS) * GRID_COLS + col).min(n.saturating_sub(1))
}

/// An episode as the plain card facts `ui` draws a still from (`ui::tile::TileFacts`), dressed by
/// the viewer's card settings: its code, its name under its show, its resume bar or watched mark.
pub(crate) fn tile_facts<'a>(d: &'a Detail, ep: &'a Episode) -> crate::ui::tile::TileFacts<'a> {
    let st = state(ep);
    crate::ui::tile::TileFacts {
        owner: std::ptr::from_ref(ep) as usize,
        src: d.sid.raw(),
        kind: crate::ui::tile::TileKind::Episode,
        title: &ep.title,
        show_title: if d.kind == "episode" { &d.show_title } else { &d.title },
        still: &ep.thumb,
        thumb: &ep.thumb,
        season_index: ep.season as i32,
        ep_index: ep.index as i32,
        resume: st.progress.map(|frac| crate::ui::tile::Resume { frac, left_ms: ep.dur_ms - ep.resume_ms }),
        watched: st.glyph == Glyph::Watched,
        unwatched: !ep.watched && ep.resume_ms == 0,
        look: crate::screens::registry::tile_facts::look(),
        ..Default::default()
    }
}

/// Episode `i`'s grid card, popped by `scale`.
pub(crate) fn draw_grid_cell(p: Painter, d: &Detail, ep: &Episode, rest: Rect, scale: f32, focused: bool,
    measure: &dyn nj_machine::machine::Measure) {
    let facts = tile_facts(d, ep);
    let resume = facts.resume.map(|r| r.frac);
    crate::ui::card_row::draw_cell(p, widgets::Art::Still(Some(facts)), rest.scaled(scale), scale, &grid(), resume,
        &crate::ui::card_row::TileLabel::default(), focused, measure);
}

/// The grid's cards on screen, the focused one last, over its neighbours.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_grid(
    p: Painter,
    d: &Detail,
    top: f32,
    focused: Option<usize>,
    scale: impl Fn(usize) -> f32,
    measure: &dyn nj_machine::machine::Measure,
    meta: crate::metadata::MetadataView<'_>,
) {
    let stale = if meta.season_loading() { STALE_ALPHA } else { 1.0 };
    let p = p.alpha(stale);
    for (i, ep) in d.episodes.iter().take(MAX_ITEMS).enumerate() {
        let r = grid_rect(i, top);
        if focused == Some(i) || r.y > crate::ui::consts::SCR_H || r.y + GRID_PITCH_Y < 0.0 {
            continue;
        }
        draw_grid_cell(p, d, ep, r, scale(i), false, measure);
    }
    if let Some(i) = focused {
        if let Some(ep) = d.episodes.get(i) {
            draw_grid_cell(p, d, ep, grid_rect(i, top), scale(i), true, measure);
        }
    }
}
// ---- end details-features slice

#[cfg(test)]
mod tests {
    use super::*;

    /// display-look slice: at 80%, 100% and 140% Text scale an episode row's index, title, meta
    /// and overview stand one under the other inside the fixed card; at 100% the overview keeps
    /// the design's four lines, and a larger scale drops overview lines rather than spill into the
    /// next row.
    #[test]
    fn an_episode_rows_text_stays_inside_its_card_at_every_text_scale() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let ep = Episode { rk: "e1".into(), index: 3, title: "The house that keeps rearranging its rooms".into(),
            aired: "2024-03-14".into(), rating: "TV-14".into(), summary: "Two hosts, one night, and a house. ".repeat(12),
            ..Default::default() };
        let d = Detail::default();
        let card = still_rect(0, 0.0);
        for pct in [80, 100, 140] {
            let _look = theme::wear_look_for_test(theme::Look { text_scale: pct, ..theme::Look::DEFAULT });
            let mut runs = crate::ui::draw_census::capture_runs(|| {
                draw_row(Painter::recording(), &d, 0, &ep, 0.0, None, 1.0, &TextLift::default(),
                    &crate::ui::fixture::FixtureMeasure, false, true);
            });
            runs.retain(|r| !r.text.is_empty());
            runs.sort_by(|a, b| a.at.y.total_cmp(&b.at.y));
            let boxed = |r: &crate::ui::draw_census::TextRun| (r.at.y, r.at.y + nj_gfx::text::text_height(r.size, i32::from(r.bold)));
            let overview = runs.iter().filter(|r| r.size == OVERVIEW_SZ).count();
            assert!(overview >= 1, "{pct}%: the overview is drawn");
            if pct == 100 {
                assert_eq!(overview, OVERVIEW_LINES, "100%: the design's four lines");
            }
            for r in &runs {
                let (top, bottom) = boxed(r);
                assert!(top >= card.y && bottom <= card.y + card.h, "{pct}%: {:?} at {top}..{bottom} leaves the card", r.text);
            }
            for w in runs.windows(2) {
                assert!(boxed(&w[0]).1 <= boxed(&w[1]).0, "{pct}%: {:?} runs into {:?}", w[0].text, w[1].text);
            }
        }
    }

    #[test]
    fn card_and_button_have_distinct_stable_keys() {
        for i in 0..MAX_ITEMS {
            let still = elem(i, Row::Still).unwrap();
            let text = elem(i, Row::Text).unwrap();
            assert_ne!(still, text);
            assert_eq!(locate(still), Some((i, Row::Still)));
            assert_eq!(locate(text), Some((i, Row::Text)));
        }
    }

    /// An episode the library lacks says so first on its meta line (Unaired when it has not aired
    /// yet, as jellyfin-web marks it), and its card plays nothing; its round button still opens its
    /// page.
    #[test]
    fn a_missing_episode_is_marked_and_not_playable() {
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let ep = Episode { missing: true, rk: "e1".into(), aired: "2024-03-14".into(), ..Default::default() };
        assert!(meta_line(&ep).starts_with("Missing"), "{}", meta_line(&ep));
        assert!(!meta_line(&Episode { missing: false, ..ep.clone() }).contains("Missing"));
        let unaired = Episode { unaired: true, ..ep.clone() };
        assert!(meta_line(&unaired).starts_with("Unaired") && !meta_line(&unaired).contains("Missing"), "{}", meta_line(&unaired));
        let d = Detail { episodes: vec![ep, Episode { rk: "e2".into(), ..Default::default() }], ..Default::default() };
        assert_eq!(action(&d, elem(0, Row::Still).unwrap(), false), Action::None);
        assert_eq!(action(&d, elem(1, Row::Still).unwrap(), false), Action::Play(1));
        assert_eq!(action(&d, elem(0, Row::Text).unwrap(), false), Action::OpenDetail(d.sid, "e1".into()));
    }

    /// Hide Progress Bar (look-settings slice) takes the bar off a started episode's still as it
    /// does off a card.
    #[test]
    fn hide_progress_bar_takes_the_bar_off_the_episode_list() {
        let _serial = nj_base::testlock::serial();
        let store = crate::stores::metadata::MetadataStore::default();
        let d = Detail { episodes: vec![Episode { rk: "e1".into(), dur_ms: 100, resume_ms: 40, ..Default::default() }],
            ..Default::default() };
        let measure = &crate::ui::fixture::FixtureMeasure;
        let cmds = |bar| crate::ui::draw_census::capture(|| draw(Painter::recording(), &d, 200.0, None, |_| 1.0,
            |_| TextLift::default(), measure, store.view(), bar)).len();
        assert!(cmds(false) < cmds(true), "the bar's draws are gone: {} against {}", cmds(false), cmds(true));
    }

    #[test]
    fn in_progress_wins_over_watched() {
        let ep = Episode { watched: true, resume_ms: 30, dur_ms: 100, ..Default::default() };
        assert_eq!(watch_state(&ep), PosterMark::InProgress);
    }

    #[test]
    fn a_resume_at_the_end_is_not_in_progress() {
        let ep = Episode { watched: true, resume_ms: 100, dur_ms: 100, ..Default::default() };
        assert_eq!(watch_state(&ep), PosterMark::Watched);
    }

    #[test]
    fn an_episode_resolves_its_three_states_into_one_mark() {
        for (ep, expected) in [
            (Episode { dur_ms: 100, ..Default::default() }, PosterMark::None),
            (Episode { dur_ms: 100, resume_ms: 25, ..Default::default() }, PosterMark::InProgress),
            (Episode { dur_ms: 100, watched: true, ..Default::default() }, PosterMark::Watched),
        ] {
            assert_eq!(watch_state(&ep), expected);
        }
        assert_eq!(state(&Episode { dur_ms: 100, resume_ms: 25, ..Default::default() }).progress, Some(0.25));
    }

    /// Rows stack 24 apart at 250 tall, the button sits inside its card at the right, and the
    /// nearest-row seat answers the row under a line and clamps at both ends.
    #[test]
    fn the_list_stacks_its_rows_and_seats_on_the_row_under_a_line() {
        let top = 1000.0;
        for i in 0..6 {
            let card = still_rect(i, top);
            assert_eq!(card.y, top + LIST_TOP + i as f32 * (ROW_H + ROW_GAP));
            let btn = button_rect(i, top);
            assert!(btn.x > card.x + TEXT_X && btn.x + btn.w < card.x + card.w);
            assert!(btn.y > card.y && btn.y + btn.h < card.y + card.h);
            assert_eq!(row_near_y(card.y + 10.0, top, 6), i);
        }
        assert_eq!(row_near_y(0.0, top, 6), 0);
        assert_eq!(row_near_y(1e6, top, 6), 5);
        let d = Detail { episodes: vec![Episode::default(); 3], ..Default::default() };
        assert_eq!(block_h(&d), LIST_TOP + 3.0 * ROW_H + 2.0 * ROW_GAP);
        assert_eq!(block_h(&Detail::default()), 0.0);
    }

    /// The text block keeps clear of the still and of the button.
    #[test]
    fn the_text_block_sits_between_the_still_and_the_button() {
        assert!(TEXT_X > THUMB_W);
        assert!(TEXT_X + text_w() < list_w() - PAD_X - BTN_D);
        assert!(text_w() > 600.0);
    }
}
