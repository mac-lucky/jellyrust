//! **Litefin's Discover page** (`pages/DiscoverPage.js`, `pages/discover/DiscoverRowSet.js`): the
//! household's Seerr lists as classic poster rows, in Litefin's built-in order and titles -
//! Trending, Popular movies, Upcoming movies, Popular series, Upcoming series - reached from the
//! rail's Discover item while Seerr is connected (`seerr::live::connected`).
//!
//! Geometry is Litefin's Home rows (`docs/litefin-look.md` 4.2) on its Discover page
//! (`styles/discover.css`): the page's 20 of padding and the rows' own 20 put the first row's line
//! box at y=40, the heading 32/600 at x=160 with its cap 13 into that box, the cards on the classic
//! track (`card_row::RowStyle::home()`, centred like Home's rows) and the shared shelf pitch
//! ([`ROW_PITCH`]) to the next row; the focused row rests 40 below the top. Each card wears Seerr's
//! MOVIE / SERIES pill and its status disc (`widgets::seerr_marks`). Focus walks a row with
//! LEFT/RIGHT, steps rows with UP/DOWN, and LEFT off a row's first card enters the rail.
//!
//! Every row reads page 1 of its list on a worker (`AppFx::SeerrCall`) when the page mounts, and
//! its next page once focus comes within [`AHEAD`] cards of its end. A page lands at the row's end:
//! the cards on screen keep their elements and places, and a focused row keeps the scroll clamp it
//! had ([`Row::scroll_n`]) until the remote moves, so a landing moves nothing anybody is looking at.
//! A row whose list is empty, or failed, is left out, and a row that answers before the rows above
//! it waits for them, so a landing only adds rows below what is drawn. Until the first row lands the
//! page shows the loading read-out, and with nothing at all, the empty or failed one, the rail
//! taking focus.
//!
//! OK opens a title Seerr has in the library (available or partly, with its Jellyfin id) on its
//! Jellyfin detail page, anything else on the Seerr detail page (`screens::seerr_title`). Back
//! from it reads that title again, so a request filed there shows on its card
//! (`seerr_card::Recheck`). Nothing here writes Jellyfin watch state.
use std::borrow::Cow;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::screens::registry::{seerr_card, AppFx, ContentLike, ContentReq, SeerrCall, SeerrReply};
use crate::seerr::client::DiscoverList;
use crate::seerr::models::Card;
use crate::ui::card_row::{self, CardRow, RowStyle, TileLabel};
use crate::ui::consts::{content_left, CARD_DY, GLOW_PAD, K_SCROLL, ROW_PITCH, SCR_H, SCR_W, TITLE_DY};
use crate::ui::frame::Budget;
use crate::ui::screen::{At, AxisMask, Dir, DrawFrame, EdgeRule, ElemKind, Enter, FocusTarget,
    Focusable, GroupKind, GroupSpec, Link, Placed, RenderStrategy, Screen, ScreenEvent, Seat, Step};
use crate::ui::widgets::{StatusKind, StatusOverlay};
use crate::ui::{theme, Env, Rect, Spring, View};
use nj_machine::machine::{Canon, Cx, Delivery, Edge, Effects, EntryId, FocusKey, Fx, GroupId,
    Handled, InputKind, InstanceId, Key, LogicalState, Machine, MachineId, Tick};
use nj_machine::present::Provenance;

pub(crate) const SHAPE: &str = "DiscoverScreen{entry:u32,instance:u32,scroll:Spring,scroll_target:f32,rows:[{list:u32,page:u32,pages:u32,pending:bool,failed:bool,scroll_n:u32,cards:[{kind:str,tmdb:i64}],motion:CardRow}],opened:opt<(u32,u32)>,recheck:bool}";

/// The first row's line box: `.page-content`'s 20 and `.discover-rows`' 20.
const TOP: f32 = 40.0;
const BOTTOM_PAD: f32 = 20.0;
/// Where the focused row's top rests (`ui/ScrollController.js`).
const SNAP_Y: f32 = 40.0;
/// The 32px title's cap top inside its 48px line box (Poppins' half-leading and ascender).
const HEADING_CAP: f32 = 13.0;
fn heading_x() -> f32 {
    content_left() + 60.0
}
/// Row top to its pictures.
const PICTURE_DY: f32 = HEADING_CAP + TITLE_DY + CARD_DY;
/// Litefin's rows rest the focused card's centre in the middle of the page beside the rail (the
/// whole screen's with the rail hidden).
fn style() -> RowStyle {
    RowStyle { centre_x: Some((content_left() + SCR_W) * 0.5), ..RowStyle::home() }
}
/// A row asks for its next page once focus is this many cards from its end.
pub(crate) const AHEAD: usize = 8;
/// The most pages a row reads (Seerr's lists run to hundreds).
const MAX_PAGES: u32 = 20;
/// Row `r`'s card `c` is element `(r + 1) << 16 | c`: cards only ever land at a row's end, so a
/// card keeps its element for the page's life.
const ROW_SHIFT: u32 = 16;

fn group(row: usize) -> GroupId {
    GroupId(0x4449_5300 + row as u32)
}

fn elem(row: usize, col: usize) -> u32 {
    ((row as u32 + 1) << ROW_SHIFT) | col as u32
}

fn title(list: DiscoverList) -> &'static std::ffi::CStr {
    use nj_platform::i18n::msg;
    match list {
        DiscoverList::Trending => msg::discover_trending_c(),
        DiscoverList::PopularMovies => msg::discover_popular_movies_c(),
        DiscoverList::UpcomingMovies => msg::discover_upcoming_movies_c(),
        DiscoverList::PopularSeries => msg::discover_popular_series_c(),
        DiscoverList::UpcomingSeries => msg::discover_upcoming_series_c(),
    }
}

struct Row {
    list: DiscoverList,
    cards: Vec<Card>,
    motion: CardRow,
    /// The last page landed (0 before the first) and the list's page count.
    page: u32,
    pages: u32,
    pending: Option<Receiver<SeerrReply>>,
    failed: bool,
    /// The card count the row's scroll is clamped against: the cards it had when the remote last
    /// moved in it, so a page landing under a focused row does not slide it.
    scroll_n: usize,
}

impl Row {
    fn more(&self) -> bool {
        self.pending.is_none() && !self.failed && self.page < self.pages.min(MAX_PAGES)
    }
}

pub(crate) struct DiscoverScreen {
    entry: EntryId,
    instance: InstanceId,
    rows: Vec<Row>,
    scroll: Spring,
    scroll_target: f32,
    /// The first card landed seated focus (or the rail took it).
    seated: bool,
    /// The card OK last opened, and its title read again once that page closed.
    opened: Option<(usize, usize)>,
    recheck: Option<seerr_card::Recheck<(usize, usize)>>,
    /// content-edge slice: the content edge the rows were last laid at; a new one rests each
    /// where its style now puts it, once. Not logical state: derived from the published edge.
    edge: f32,
}

impl DiscoverScreen {
    pub(crate) fn new(entry: EntryId, instance: InstanceId) -> Self {
        let rows = DiscoverList::ROWS.iter().map(|&list| Row { list, cards: Vec::new(), motion: CardRow::new(), page: 0,
            pages: 1, pending: None, failed: false, scroll_n: 0 }).collect();
        Self { entry, instance, rows, scroll: Spring::at(0.0), scroll_target: 0.0, seated: false, opened: None, recheck: None,
            edge: crate::ui::consts::content_left() }
    }

    fn key(&self, elem: u32) -> FocusKey<u32> {
        FocusKey { entry: self.entry, elem }
    }

    /// Ask for row `r`'s next page.
    fn request<H: ContentLike>(&mut self, r: usize, fx: &mut Effects<'_, H>) {
        let row = &mut self.rows[r];
        if !row.more() { return; }
        let (reply, rx) = mpsc::channel();
        row.pending = Some(rx);
        fx.push(Fx::App(AppFx::SeerrCall { call: SeerrCall::Discover { list: row.list, page: row.page + 1 }, reply }));
    }

    /// The rows on screen: those with cards, in Litefin's order, down to the first row whose first
    /// page is still on its way. A row that answers early waits for those above it, so a landing
    /// only ever adds rows below the ones already drawn.
    fn shown(&self) -> impl Iterator<Item = usize> + '_ {
        let settled = self.rows.iter().position(|r| r.page == 0 && r.pending.is_some()).unwrap_or(self.rows.len());
        self.rows.iter().enumerate().take(settled).filter(|(_, r)| !r.cards.is_empty()).map(|(i, _)| i)
    }

    /// Row `r`'s place among the shown rows.
    fn slot(&self, r: usize) -> usize {
        self.shown().take_while(|&i| i < r).count()
    }

    fn row_top(&self, r: usize) -> f32 {
        TOP + self.slot(r) as f32 * ROW_PITCH
    }

    fn max_scroll(&self) -> f32 {
        (TOP + self.shown().count() as f32 * ROW_PITCH + BOTTOM_PAD - SCR_H).max(0.0)
    }

    fn index(&self, elem: u32) -> Option<(usize, usize)> {
        let r = (elem >> ROW_SHIFT).checked_sub(1)? as usize;
        let c = (elem & ((1 << ROW_SHIFT) - 1)) as usize;
        (elem < crate::ui::dispatch::STRIP_BASE && self.rows.get(r).is_some_and(|row| c < row.cards.len())).then_some((r, c))
    }

    /// Every row is in, and none has anything to show.
    fn settled_empty(&self) -> bool {
        self.rows.iter().all(|r| r.pending.is_none() && r.cards.is_empty())
    }

    /// The first card of shown row `n`, and its group: the dev `discover=<row>` trigger's seat.
    pub(crate) fn first_card(&self, n: usize) -> Option<(u32, GroupId)> {
        let r = self.shown().nth(n)?;
        Some((elem(r, 0), group(r)))
    }

    /// Take each worker's answer that is in. A page lands at its row's end; the first card to
    /// land seats focus (wherever the engine parked it meanwhile), and with every row in and none
    /// to show, the rail takes it.
    fn drain<H: ContentLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        if let Some(((r, c), title)) = self.recheck.as_ref().and_then(seerr_card::Recheck::take) {
            self.recheck = None;
            if let (Some(t), Some(card)) = (title, self.rows.get_mut(r).and_then(|row| row.cards.get_mut(c))) {
                seerr_card::follow(card, &t);
            }
            fx.invalidate(Provenance::Landing(MachineId::Instance(self.instance)));
        }
        let mut landed = false;
        for row in &mut self.rows {
            let Some(rx) = &row.pending else { continue };
            let reply = match rx.try_recv() {
                Ok(reply) => Some(reply),
                Err(TryRecvError::Empty) => continue,
                Err(TryRecvError::Disconnected) => None,
            };
            row.pending = None;
            landed = true;
            match reply {
                Some(SeerrReply::Page(Ok((page, pages, cards)))) => {
                    row.page = page.max(row.page + 1);
                    row.pages = pages.max(1);
                    let fresh: Vec<Card> = cards.into_iter()
                        .filter(|c| !row.cards.iter().any(|k| k.kind == c.kind && k.tmdb_id == c.tmdb_id)).collect();
                    row.cards.extend(fresh);
                    if row.motion.focus() < 0 { row.scroll_n = row.cards.len(); }
                }
                // A failed page keeps the cards a row has; a row with none leaves the page.
                _ => row.failed = true,
            }
        }
        if !landed { return; }
        fx.invalidate(Provenance::Landing(MachineId::Instance(self.instance)));
        self.scroll_target = self.scroll_target.min(self.max_scroll());
        if self.seated { return; }
        let focus = cx.focus.current.filter(|k| k.entry == self.entry);
        let target = match self.shown().next() {
            Some(r) => FocusTarget::ContainerGroup(group(r)),
            None if self.settled_empty() => FocusTarget::ContainerGroup(crate::ui::containers::tabs::STRIP),
            None => return,
        };
        self.seated = true;
        // A reader already on a card, or gone to the rail while the page was empty, stays.
        if focus.is_some_and(|k| self.index(k.elem).is_some()) { return; }
        fx.push(Fx::Deliver(MachineId::Instance(self.instance), Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: target }))));
    }

    fn tile_rect(&self, r: usize, col: usize, at: At) -> Rect {
        let scroll = if at == At::Drawn { self.scroll.pos } else { self.scroll_target };
        card_row::tile_rect(col, style().margin_x, style().w + style().gap, self.rows[r].motion.scroll_x(),
            self.row_top(r) + PICTURE_DY - scroll, (style().w, style().h))
    }

    fn reveal(&mut self, elem: u32) {
        if let Some((r, _)) = self.index(elem) {
            self.scroll_target = (self.row_top(r) - SNAP_Y).clamp(0.0, self.max_scroll());
        }
    }

    fn open<H: ContentLike>(&mut self, elem: u32, fx: &mut Effects<'_, H>) -> Handled {
        let Some((r, c)) = self.index(elem) else { return Handled::No };
        self.opened = Some((r, c));
        fx.push(Fx::App(AppFx::Content(ContentReq::Push(seerr_card::open(&self.rows[r].cards[c])))));
        Handled::Yes
    }

    fn tick<H: ContentLike>(&mut self, t: Tick, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        self.drain(cx, fx);
        let focus = cx.focus.current.filter(|k| k.entry == self.entry).and_then(|k| self.index(k.elem));
        if let Some((r, c)) = focus {
            self.scroll_target = (self.row_top(r) - SNAP_Y).clamp(0.0, self.max_scroll());
            if c + AHEAD >= self.rows[r].cards.len() { self.request(r, fx); }
        }
        let edge = crate::ui::consts::content_left(); // content-edge slice
        let edge_moved = std::mem::replace(&mut self.edge, edge) != edge;
        for (r, row) in self.rows.iter_mut().enumerate() {
            let focused = focus.filter(|(fr, _)| *fr == r).map(|(_, c)| c);
            if edge_moved {
                row.motion.settle_at_edge(row.scroll_n.max(focused.map_or(0, |c| c + 1)), &style());
            }
            if focused.is_none() {
                row.scroll_n = row.cards.len();
                if row.motion.at_exact_rest() { continue; }
            }
            row.motion.update(row.scroll_n.max(focused.map_or(0, |c| c + 1)), focused, &style(), t.dt());
        }
        let mut present = fx.present();
        nj_machine::motion::spring(&mut self.scroll.pos, &mut self.scroll.vel, self.scroll_target, K_SCROLL, t, &mut present);
    }

    fn draw_tile<H: ContentLike>(&self, r: usize, col: usize, focused: bool, f: &mut DrawFrame<'_, '_, H>, p: crate::ui::Painter) {
        let row = &self.rows[r];
        let rest = self.tile_rect(r, col, At::Drawn);
        let press = if focused && f.press.scale > 0.0 { f.press.scale } else { 1.0 };
        let scale = row.motion.scale(col) * press;
        let rect = rest.scaled(scale);
        if !crate::ui::on_axis(rect.x, rect.w, SCR_W, GLOW_PAD) { return; }
        let card = &row.cards[col];
        let mut label = TileLabel::titled(&card.title, &card.year);
        if focused {
            label = label.revealed(row.motion.band_reveal()).settling(row.motion.settle_lag(row.scroll_n.max(col + 1), col, &style()));
        }
        seerr_card::draw(p, card, rect, scale, &style(), focused, label, f.measure);
        if f.records_stops() {
            use crate::ui::screen::{Activate, Hover, Stop};
            f.stop(p, Stop { key: self.key(elem(r, col)), rect, rest_rect: rest,
                clip: Rect::FULL, hover: Hover::Focus, activate: Activate::Press });
        }
    }

    /// The read-out while there is nothing to draw: loading, then empty or failed.
    fn overlay(&self, tick: u32) -> Option<StatusOverlay<'static>> {
        use nj_platform::i18n::msg;
        if self.shown().next().is_some() { return None; }
        Some(if !self.settled_empty() {
            StatusOverlay::new(Rect::FULL, msg::discover_loading_c(), StatusKind::Working).phase(tick)
        } else if self.rows.iter().any(|r| r.failed) {
            StatusOverlay::new(Rect::FULL, msg::discover_failed_c(), StatusKind::Failed).page(crate::ui::icons::Icon::ServerBadgeMinus)
                .reason(msg::discover_failed_reason_c())
        } else {
            StatusOverlay::new(Rect::FULL, msg::discover_empty_c(), StatusKind::Empty)
        })
    }
}

impl<H: ContentLike> Machine<H> for DiscoverScreen {
    type Ev = ScreenEvent<H>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        match ev {
            ScreenEvent::Mount => (0..self.rows.len()).for_each(|r| self.request(r, fx)),
            ScreenEvent::Uncover => {
                if let Some((r, c)) = self.opened.take() {
                    self.recheck = Some(seerr_card::Recheck::ask((r, c), &self.rows[r].cards[c], fx));
                }
            }
            ScreenEvent::Tick(t) => self.tick(*t, cx, fx),
            ScreenEvent::FocusMoved { to, .. } => {
                self.reveal(to.elem);
                if let Some((r, _)) = self.index(to.elem) { self.rows[r].scroll_n = self.rows[r].cards.len(); }
                fx.invalidate(Provenance::Input);
            }
            ScreenEvent::Activate(elem) => return self.open(*elem, fx),
            ScreenEvent::PressCommit(_) | ScreenEvent::PressHold(_) => {
                let Some(key) = cx.focus.current.filter(|k| k.entry == self.entry) else { return Handled::No };
                return self.open(key.elem, fx);
            }
            ScreenEvent::Input(input) => match input.kind {
                InputKind::Key { key: Key::Back, edge: Edge::Down, .. } => {
                    fx.push(Fx::App(AppFx::Content(ContentReq::Back)));
                }
                _ => return Handled::No,
            },
            _ => return Handled::No,
        }
        Handled::Yes
    }
}

impl<H: ContentLike> Focusable<H> for DiscoverScreen {
    fn groups(&self, _cx: &Cx<'_, H>, out: &mut Vec<GroupSpec>) {
        for r in self.shown() {
            out.push(GroupSpec { id: group(r), kind: GroupKind::Row { wrap: false }, seat: Seat::Projected,
                reachable: AxisMask::BOTH, edge: [EdgeRule::Stop; 4], extent: self.tile_rect(r, 0, At::SpringTarget),
                len: self.rows[r].cards.len(), elem: ElemKind::Control });
        }
    }
    fn group_of(&self, elem: &u32, _: &Cx<'_, H>) -> Option<GroupId> {
        self.index(*elem).map(|(r, _)| group(r))
    }
    fn neighbour(&self, from: FocusKey<u32>, dir: Dir, _: &Cx<'_, H>) -> Step<u32> {
        let Some((r, c)) = self.index(from.elem) else { return Step::Edge };
        let next = match dir {
            Dir::Left => c.checked_sub(1),
            Dir::Right => Some(c + 1).filter(|c| *c < self.rows[r].cards.len()),
            _ => None,
        };
        next.map_or(Step::Edge, |c| Step::Move(self.key(elem(r, c))))
    }
    fn place(&self, elem: &u32, _: &Cx<'_, H>, at: At) -> Option<Placed> {
        let (r, c) = self.index(*elem)?;
        let rest = self.tile_rect(r, c, at);
        let rect = if at == At::Drawn { rest.scaled(self.rows[r].motion.scale(c)) } else { rest };
        Some(Placed { rect, rest_rect: rest, clip: Rect::FULL, index: Some(c as u32) })
    }
    fn reconcile(&self, want: FocusKey<u32>, _: &Cx<'_, H>) -> FocusKey<u32> {
        if want.entry == self.entry && self.index(want.elem).is_some() { return want; }
        self.shown().next().map_or(want, |r| self.key(elem(r, 0)))
    }
    fn seat(&self, g: GroupId, from: Placed, cx: &Cx<'_, H>) -> FocusKey<u32> {
        let Some(r) = self.shown().find(|&r| group(r) == g) else { return self.reconcile(self.key(0), cx) };
        let row = &self.rows[r];
        let col = card_row::column_near_x(from.rect.cx(), style().margin_x, style().w + style().gap, style().w,
            row.motion.scroll_x(), row.cards.len(), from.index.unwrap_or(0) as usize);
        self.key(elem(r, col))
    }
}

impl<H: ContentLike> Screen<H> for DiscoverScreen {
    fn name(&self) -> &'static str { crate::screens::registry::word::DISCOVER }
    fn state(&self) -> &dyn LogicalState { self }
    fn crumb(&self, _: &Cx<'_, H>) -> Option<Cow<'_, str>> { None }
    fn prepare(&mut self, _: &mut Budget, _: &Cx<'_, H>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        theme::clear_to_page();
        let p = f.painter.alpha(f.page_alpha);
        if let Some(overlay) = self.overlay(f.cx.tick.ms) {
            overlay.draw(&Env::inert(), p);
        }
        let focus = f.cx.focus.current.filter(|k| k.entry == self.entry).and_then(|k| self.index(k.elem));
        let shown: Vec<usize> = self.shown().collect();
        for r in shown {
            let top = self.row_top(r) - self.scroll.pos;
            if !crate::ui::on_axis(top, ROW_PITCH, SCR_H, 0.0) { continue; }
            let heading = title(self.rows[r].list).to_str().unwrap_or("");
            card_row::draw_heading(p, heading, "", heading_x(), top + HEADING_CAP - self.rows[r].motion.lift(), f32::INFINITY, f.measure);
            let focused = focus.filter(|(fr, _)| *fr == r).map(|(_, c)| c);
            for col in (0..self.rows[r].cards.len()).filter(|c| Some(*c) != focused) {
                self.draw_tile(r, col, false, f, p);
            }
            if let Some(col) = focused { self.draw_tile(r, col, true, f, p); }
        }
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn links(&self, out: &mut Vec<Link>) {
        let shown: Vec<usize> = self.shown().collect();
        for pair in shown.windows(2) {
            out.push(Link { from: group(pair[0]), dir: Dir::Down, to: group(pair[1]) });
            out.push(Link { from: group(pair[1]), dir: Dir::Up, to: group(pair[0]) });
        }
    }
    fn as_any(&self) -> Option<&dyn std::any::Any> { Some(self) }
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> { Some(self) }
}

impl LogicalState for DiscoverScreen {
    fn write(&self, c: &mut Canon) {
        c.u32(self.entry.0).u32(self.instance.0);
        c.f32(self.scroll.pos).f32(self.scroll.vel).f32(self.scroll_target);
        c.seq(self.rows.len());
        for row in &self.rows {
            c.u32(row.list as u32).u32(row.page).u32(row.pages).bool(row.pending.is_some()).bool(row.failed).u32(row.scroll_n as u32);
            c.seq(row.cards.len());
            for card in &row.cards { c.str(card.kind.wire()).u64(card.tmdb_id as u64); }
            row.motion.write_motion(c);
        }
        c.option(self.opened, |c, (r, col)| { c.u32(r as u32).u32(col as u32); });
        c.bool(self.recheck.is_some());
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("discover entry={} rows={}", self.entry.0, self.shown().count()));
    }
}

#[cfg(test)]
#[path = "discover_tests.rs"]
mod tests;
