//! **Theme color's picker: Litefin's swatch grid** (`ThemeColorModal`, measured in
//! `styles/settings.css`), the page `SettingsPage::Picker(PickerKind::Ui("theme_color"))` mounts in
//! place of the shared list (`screens::settings` `mount_page`). The fifty swatches stand ten a row
//! in the content panel ([`theme::swatches`] holds the measurements), the one under focus popped
//! under a white rim and glow and named in a pill on the title line over the grid's right edge, as
//! Litefin's modal header names it; the current one wears a white rim and dot.
//!
//! OK on a swatch writes it through the row's `PreferenceCmd::Ui` and pops on the durable receipt,
//! exactly as the shared list does (OK on the current one pops without a write); the app wears
//! the new accent from the next frame (`theme::publish_themed`). Litefin's modal also has a Cancel
//! button: here BACK is that, and the crumb says where it goes, as on every Settings page; LEFT
//! off the first column is BACK too (the family's crumb rule, `ui::table_screen`).
//!
//! Focus moves at once, without Litefin's 0.2 s pop: nothing here animates.
//!
//! It records as the picker it stands in for (`picker::SHAPE`, the same field), so it adds no
//! state shape.
use std::ffi::CString;

use super::*;
use super::super::ui_pref_rows::{theme_swatch, SWATCH_NAMES, THEME_COLOR};
use crate::ui::label::Label;
use crate::ui::route_screen::panel;
use crate::ui::screen::{Activate, At, AxisMask, Dir, EdgeRule, ElemKind, Focusable, GroupKind, GroupSpec, Hover, Placed, Seat,
    Step, Stop};
use crate::ui::theme::{self, swatches as sw, SWATCHES};

/// The field this page picks.
const FIELD: PickerKind = PickerKind::Ui(THEME_COLOR);
/// The preview pill's text: Litefin's 0.95rem, weight 500.
const PREVIEW_SZ: std::os::raw::c_int = theme::size::lf::S16;
/// The pill's line box: that text at Litefin's 1.5, inside its padding and 1px edge.
const PREVIEW_H: f32 = 24.0 + 2.0 * sw::PREVIEW_PAD_Y + 2.0;
/// The grid's one focus group.
const GRID: GroupId = GroupId(0);

struct SwatchState {
    /// The swatch under focus and the current one, as positions in [`SWATCHES`].
    selected: u32,
    checked: u32,
    io: Io,
}

impl LogicalState for SwatchState {
    fn write(&self, c: &mut Canon) {
        // the shared picker's record (`picker::SHAPE`): no quality, Direct Play or question here
        c.u8(FIELD.code()).u32(self.selected).bool(self.io.busy).str(&self.io.status).u8(0).u8(0).u32(self.checked)
            .bool(false).bool(false).u32(0).bool(false).str(THEME_COLOR);
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("swatches sel={} checked={} busy={}", self.selected, self.checked, self.io.busy));
    }
}

pub(crate) struct SwatchPage {
    entry: EntryId,
    state: SwatchState,
    txn: Txn,
}

impl SwatchPage {
    pub(crate) fn new(entry: EntryId) -> Self {
        let checked = theme_swatch(&crate::catalog::session::peek().ui_prefs) as u32;
        Self { entry, state: SwatchState { selected: checked, checked, io: Io { busy: false, status: String::new() } },
            txn: Txn::new(true, false) }
    }

    fn layout() -> RouteLayout {
        RouteLayout::panel()
    }

    /// Swatch `i`'s box at rest: centred in its column of Litefin's grid, the grid's left edge on
    /// the content panel's.
    pub(super) fn cell(i: usize) -> Rect {
        let c = Self::layout().content;
        let (row, col) = (i / sw::COLS, i % sw::COLS);
        let cx = c.x + (sw::PITCH_X - 16.0) * 0.5 + col as f32 * sw::PITCH_X;
        let cy = c.y + sw::TOP + sw::D * 0.5 + row as f32 * sw::PITCH_Y;
        Rect::new(cx - sw::D * 0.5, cy - sw::D * 0.5, sw::D, sw::D)
    }

    /// The preview pill naming swatch `i` on the title line, its right edge on the grid's (Litefin
    /// right-aligns it in its modal's header, over the grid), and its name.
    pub(super) fn preview(i: usize, measure: &dyn nj_machine::machine::Measure) -> (Rect, &'static str, f32) {
        let name = SWATCH_NAMES.get(i).map_or("", |n| n());
        let text_w = measure.width_str(name, PREVIEW_SZ, false);
        let w = 2.0 * sw::PREVIEW_PAD_X + sw::PREVIEW_DOT + sw::PREVIEW_DOT_GAP + text_w + 2.0;
        let n = Self::layout().narrative;
        let title_y = n.y + panel::CRUMB_H + panel::CRUMB_GAP;
        let right = (Self::layout().content.x + sw::GRID_W).min(n.x + n.w);
        (Rect::new(right - w, title_y + (panel::TITLE_H - PREVIEW_H) * 0.5, w, PREVIEW_H), name, text_w)
    }

    fn key(&self, i: usize) -> FocusKey<u32> {
        FocusKey { entry: self.entry, elem: i as u32 }
    }

    fn pop(&self, fx: &mut Effects<'_, InnerHost>) {
        fx.push(Fx::Nav(nj_machine::machine::NavOp::Pop));
        fx.invalidate(nj_machine::present::Provenance::Input);
    }

    fn pick(&mut self, i: u32, fx: &mut Effects<'_, InnerHost>) {
        if self.state.io.busy || i as usize >= SWATCHES.len() {
            return;
        }
        if i == self.state.checked {
            self.pop(fx);
            return;
        }
        let value = u8::try_from(i).unwrap_or(0);
        self.txn.save_local(&mut self.state.io, Value::Ui(THEME_COLOR, value), fx);
        fx.invalidate(nj_machine::present::Provenance::Input);
    }

    fn paint(&self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        let p = f.painter;
        let copy = if self.state.io.status.is_empty() { FIELD.copy() } else { self.state.io.status.as_str() };
        Header::new(Self::layout(), Some(FIELD.crumb()), FIELD.title(), copy).paint(p, f.measure);
        let selected = self.state.selected as usize;
        let (pill, name, text_w) = Self::preview(selected, f.measure);
        p.rrect(pill, sw::PREVIEW_RAD, sw::PREVIEW_RAD, sw::preview_fill());
        p.rring(pill, sw::PREVIEW_RAD, 1.0, sw::preview_rim());
        let dot = Rect::new(pill.x + 1.0 + sw::PREVIEW_PAD_X, pill.cy() - sw::PREVIEW_DOT * 0.5, sw::PREVIEW_DOT, sw::PREVIEW_DOT);
        p.rrect(dot, dot.w * 0.5, dot.w * 0.5, theme::swatch(SWATCHES[selected.min(SWATCHES.len() - 1)]));
        p.rring(dot, dot.w * 0.5, 2.0, sw::preview_dot_rim());
        let text = CString::new(name).unwrap_or_default();
        Label::new(text.as_ptr(), PREVIEW_SZ, theme::text_primary())
            .draw(p, Rect::new(dot.x + dot.w + sw::PREVIEW_DOT_GAP, pill.y, text_w, pill.h));
        let focused = f.cx.focus.current.filter(|k| k.entry == self.entry).map(|k| k.elem as usize);
        for (i, &code) in SWATCHES.iter().enumerate() {
            let rest = Self::cell(i);
            let (hot, current) = (focused == Some(i), i as u32 == self.state.checked);
            let s = if hot { sw::FOCUS_SCALE } else { 1.0 };
            let r = rest.scaled(s);
            let rad = r.w * 0.5;
            if hot {
                p.shadow_outside(r, rad, sw::GLOW_BLUR, 0.0, sw::glow());
            }
            // Litefin's `.active` rule follows `:focus`, so the current swatch keeps its white rim
            let rim = if current { sw::rim_current() } else if hot { sw::rim_focus() } else { sw::rim() };
            p.rring(r, rad, sw::RIM_W * s, rim);
            let fill = r.inset((sw::RIM_W + sw::INSET) * s);
            p.rrect(fill, fill.w * 0.5, fill.w * 0.5, theme::swatch(code));
            if current {
                let mark = Rect::new(r.cx() - sw::MARK_D * 0.5, r.cy() - sw::MARK_D * 0.5, sw::MARK_D, sw::MARK_D);
                p.shadow_outside(mark, sw::MARK_D * 0.5, sw::MARK_SHADOW_BLUR, 0.0, sw::MARK_SHADOW);
                p.rrect(mark, sw::MARK_D * 0.5, sw::MARK_D * 0.5, sw::MARK);
            }
            f.stop(p, Stop { key: self.key(i), rect: r, rest_rect: rest, clip: Rect::FULL, hover: Hover::Focus,
                activate: Activate::Press });
        }
    }
}

impl Machine<InnerHost> for SwatchPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, _cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match ev {
            ScreenEvent::Tick(_) => {
                match self.txn.poll(&mut self.state.io, fx) {
                    Landed::Saved => self.pop(fx),
                    Landed::Changed => fx.invalidate(nj_machine::present::Provenance::Landing(MachineId::Session)),
                    Landed::Nothing => {}
                }
                Handled::Yes
            }
            ScreenEvent::FocusMoved { to, .. } => {
                if (to.elem as usize) < SWATCHES.len() {
                    self.state.selected = to.elem;
                }
                Handled::Yes
            }
            ScreenEvent::Activate(key) => {
                self.pick(*key, fx);
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

impl Focusable<InnerHost> for SwatchPage {
    fn groups(&self, _cx: &Cx<'_, InnerHost>, out: &mut Vec<GroupSpec>) {
        let (first, last) = (Self::cell(0), Self::cell(SWATCHES.len() - 1));
        out.push(GroupSpec { id: GRID, kind: GroupKind::Grid { cols: sw::COLS, holes: &[] }, seat: Seat::Remembered,
            reachable: AxisMask::BOTH,
            // [up, down, left, right]: LEFT off the first column is BACK, as on every Settings page
            edge: [EdgeRule::Stop, EdgeRule::Stop, EdgeRule::Nav(nj_machine::machine::NavOpKind::Back), EdgeRule::Stop],
            extent: Rect::new(first.x, first.y, last.x + last.w - first.x, last.y + last.h - first.y),
            len: SWATCHES.len(), elem: ElemKind::Bare });
    }
    fn group_of(&self, key: &u32, _cx: &Cx<'_, InnerHost>) -> Option<GroupId> {
        ((*key as usize) < SWATCHES.len()).then_some(GRID)
    }
    fn neighbour(&self, key: FocusKey<u32>, dir: Dir, _cx: &Cx<'_, InnerHost>) -> Step<u32> {
        crate::ui::poster_grid::neighbour(key.elem as usize, SWATCHES.len(), sw::COLS, dir)
            .map_or(Step::Edge, |i| Step::Move(self.key(i)))
    }
    fn place(&self, key: &u32, _cx: &Cx<'_, InnerHost>, _at: At) -> Option<Placed> {
        let i = *key as usize;
        (i < SWATCHES.len()).then(|| {
            let rest = Self::cell(i);
            Placed { rect: rest.scaled(sw::FOCUS_SCALE), rest_rect: rest, clip: Rect::FULL, index: Some(*key) }
        })
    }
    fn reconcile(&self, want: FocusKey<u32>, _cx: &Cx<'_, InnerHost>) -> FocusKey<u32> {
        self.key((want.elem as usize).min(SWATCHES.len() - 1))
    }
    fn seat(&self, _g: GroupId, _from: Placed, _cx: &Cx<'_, InnerHost>) -> FocusKey<u32> {
        // Litefin focuses the current swatch when the picker opens
        self.key(self.state.checked as usize)
    }
}

impl Screen<InnerHost> for SwatchPage {
    fn name(&self) -> &'static str { word::PICKER }
    fn state(&self) -> &dyn LogicalState { &self.state }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> {
        Some(Cow::Borrowed(FIELD.crumb()))
    }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        self.paint(f);
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
}

#[cfg(test)]
#[path = "swatches_tests.rs"]
mod tests;
