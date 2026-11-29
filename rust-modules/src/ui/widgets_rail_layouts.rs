//! sidebar-features slice: **Litefin's four other rails, Sidebar Mode and the rail's extra
//! controls** (`docs/litefin-look.md` 3; `styles/sidebar.css`, `styles/modern/sidebar.css`
//! sections 4, 10, 11 and 13, `components/Sidebar.js`). Modern Collapsed, the rail every build
//! drew, stays [`RailRender::draw`]'s own path; everything here is reached only when the Sidebar
//! settings leave it (`RailRead::plain`).
//!
//! - **Classic** and **Modern** open: focus on the rail slides the 350px sidebar out over the page
//!   (it overlays, the page does not move), the icons standing still and each name beside its
//!   icon; Classic marks focus with an accent bar across the row and lists the libraries under a
//!   My Media header, Modern morphs each item's 56px capsule into a row capsule and opens its
//!   Libraries item inline. Always Collapsed keeps them shut and unnamed, and Classic's focus is
//!   then a 56 accent square under the focused mark (and a logo control).
//! - **Floating Buttons** puts every icon on its own action plate; **Floating Island** puts the
//!   nav icons in one capsule, the logo and account on round plates. Both name the focused control
//!   in Modern Collapsed's pill and list the libraries in its popover.
//! - **Always Hidden** (or Hidden in Details on a detail page) rests the rail off screen and slides
//!   it in while focus is on it, on Expanded Sidebar Color's ground.
//! - The logo may be a control standing for Settings or Home, and Sidebar Back Button adds a back
//!   control under it.
//!
//! Geometry is [`RailColumn`], which the application's focus targets (`app::chrome`) and this draw
//! both read, so the two cannot disagree.

use super::*;
use crate::ui::icons::Icon;
use theme::sidebar as sb;

/// The sidebar's opening and a hidden rail's reveal: Litefin's 250 ms `cubic-bezier(0.2,0,0,1)`,
/// a deceleration with no overshoot, as a critically damped spring that is 95% there at 250 ms
/// (`omega = 4.74 / 0.25`).
const K_RAIL_SLIDE: f32 = 360.0;
/// The classic focus bar's slide, 200 ms, and its fade, 150 ms (`.sidebar-focus-indicator`).
const K_RAIL_BAR: f32 = 560.0;
const K_RAIL_FADE: f32 = 1000.0;
/// An open item's name: 22.4px (1.4rem), weight 500, the current page's 600.
pub(crate) const RAIL_WIDE_TEXT: c_int = theme::size::lf::S22;
/// The modern accordion's library names, 20px (1.25rem).
pub(crate) const RAIL_SUB_TEXT: c_int = theme::size::lf::S20;
/// The classic My Media header's caps, 12px in Litefin: the smallest rung.
const RAIL_HEADER_TEXT: c_int = theme::size::lf::S16;
/// The brand name beside an open rail's logo, 28.8px bold (1.8rem).
const RAIL_BRAND_TEXT: c_int = theme::size::lf::S29;
/// The back control's open label, 21.6px (1.35rem) weight 600.
const RAIL_BACK_TEXT: c_int = theme::size::lf::S22;

/// Sidebar Layout: which of Litefin's rails is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum RailLayout {
    Classic,
    Modern,
    #[default]
    ModernCollapsed,
    FloatingButtons,
    FloatingIsland,
}

impl RailLayout {
    /// The sidebar opens while focus is on it (`Sidebar.js:_expand`, which keeps the other three
    /// shut).
    pub(crate) fn opens(self) -> bool {
        matches!(self, Self::Classic | Self::Modern)
    }
}

/// Sidebar Logo Color: the app tile in its own colours, or the one-colour mark
/// (`Icon::BrandMark`, the tile's silhouette) in the accent, white or black.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum RailLogoInk {
    #[default]
    Tile,
    Accent,
    White,
    Black,
}

impl RailLook {
    /// This rail opens on focus: a layout that opens, outside Always Collapsed.
    pub(crate) fn opens(self) -> bool {
        self.layout.opens() && !self.fixed
    }

    /// The ground behind `plate` (Collapsed or Expanded Sidebar Color's).
    fn fill_of(self, plate: RailPlate) -> Option<[f32; 4]> {
        RailLook { plate, ..self }.plate_fill()
    }

    /// A floating layout's current-page icon: white, or the accent when Sidebar Selected Color
    /// says so (Litefin's floating rules restate only those two).
    fn floating_selected(self) -> [f32; 4] {
        if self.selected == RailInk::Accent { sb::icon_accent() } else { sb::icon_active() }
    }
}

/// Where the remote is in the column, for the scroll of a column taller than its band.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum RailSpot {
    Item(usize),
    /// A row of the modern Libraries item open inline.
    Row(usize),
}

/// What the column carries besides its items.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct RailParts {
    /// The back control stands under the logo.
    pub(crate) back: bool,
    /// The classic My Media header stands before item `n`.
    pub(crate) header: Option<usize>,
    /// The modern Libraries item `opener` has `rows` library rows open under it.
    pub(crate) inline: Option<(usize, usize)>,
    pub(crate) focus: Option<RailSpot>,
}

/// The extra controls and texts the application captured for the rail this frame.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct RailExtra<'a> {
    /// The logo is a control standing for an item: its name for the pill.
    pub(crate) logo: Option<(&'a CStr, f32)>,
    /// The logo stands for the current page.
    pub(crate) logo_active: bool,
    /// The back control is up: its name for the pill, and as an open rail writes it.
    pub(crate) back: Option<(&'a CStr, f32)>,
    /// The classic My Media header, before item `n`, its caps.
    pub(crate) header: Option<(usize, &'a CStr)>,
    /// The modern Libraries rows open inline under their item rather than in the popover.
    pub(crate) inline: bool,
    /// The brand name an open rail writes beside the logo.
    pub(crate) brand: Option<&'a CStr>,
    pub(crate) focus: Option<RailSpot>,
}

impl RailRead<'_> {
    /// The rail every build drew: Modern Collapsed, on screen, the colour logo and no extra control,
    /// the items fitting their band. [`RailRender::draw`] keeps its own path for it.
    pub(crate) fn plain(&self) -> bool {
        let l = self.look;
        let e = self.extra;
        l.layout == RailLayout::ModernCollapsed && !l.hidden && !l.logo_hidden && l.logo == RailLogoInk::Tile
            && e.logo.is_none() && e.back.is_none() && e.header.is_none() && !e.inline
            && !RailColumn::new(l, self.items.len(), RailParts::default()).overflows()
    }

    /// The column's geometry inputs this frame.
    pub(crate) fn parts(&self) -> RailParts {
        RailParts {
            back: self.extra.back.is_some(),
            header: self.extra.header.map(|(n, _)| n),
            inline: (self.extra.inline && !self.rows.is_empty()).then_some((self.opener, self.rows.len())),
            focus: self.extra.focus,
        }
    }
}

/// **The rail's column**: the logo header, the back control, the band its items stand in (Sidebar
/// Items Alignment's block, Floating Island's 64 pitch inside its capsule, the classic header and
/// the modern rows open inline counted in) and the scroll of a column taller than its band, which
/// keeps the focused item at the band's centre. Modern Collapsed with nothing extra is
/// [`rail_item_rect_in`] number for number.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RailColumn {
    look: RailLook,
    n: usize,
    parts: RailParts,
    top: f32,
}

impl RailColumn {
    pub(crate) fn new(look: RailLook, n: usize, parts: RailParts) -> Self {
        let mut col = Self { look, n, parts, top: 0.0 };
        col.top = col.block_top();
        col
    }

    fn island(&self) -> bool {
        self.look.layout == RailLayout::FloatingIsland
    }

    /// The logo header and the gap under it (none while the logo is hidden; the island's header is
    /// 72 tall with no margin).
    fn head(&self) -> f32 {
        if self.look.logo_hidden { 0.0 } else if self.island() { sb::ISLAND_HEADER_H } else { sb::HEADER_H + sb::HEADER_GAP }
    }

    fn pitch(&self) -> f32 {
        if self.island() { sb::ISLAND_PITCH } else { sb::ITEM_H }
    }

    fn pad(&self) -> f32 {
        if self.island() { sb::ISLAND_PAD_Y } else { 0.0 }
    }

    /// The band the block stands in: under the header (and the back control), above the footer.
    pub(crate) fn band(&self) -> (f32, f32) {
        (sb::PAD_Y + self.head() + if self.parts.back { sb::BACK_H } else { 0.0 }, RAIL_AVATAR.y - sb::PAD_Y)
    }

    fn block_h(&self) -> f32 {
        let header = if self.parts.header.is_some() { sb::HEADER_LIST_H } else { 0.0 };
        let rows = self.parts.inline.map_or(0.0, |(_, r)| sb::SUB_ROW_H * r as f32);
        self.pad() * 2.0 + self.pitch() * self.n as f32 + header + rows
    }

    /// The column is taller than its band.
    pub(crate) fn overflows(&self) -> bool {
        let (top, bottom) = self.band();
        bottom - top - self.block_h() < 0.0
    }

    /// Item `i`'s slot below the block's top.
    fn offset(&self, i: usize) -> f32 {
        let mut y = self.pad() + self.pitch() * i as f32;
        if self.parts.header.is_some_and(|h| h <= i) {
            y += sb::HEADER_LIST_H;
        }
        if let Some((opener, rows)) = self.parts.inline {
            if opener < i {
                y += sb::SUB_ROW_H * rows as f32;
            }
        }
        y
    }

    fn block_top(&self) -> f32 {
        let (top, bottom) = self.band();
        let room = bottom - top - self.block_h();
        if room >= 0.0 {
            return top + match self.look.align {
                RailAlign::Top => 0.0,
                RailAlign::Center => room * 0.5,
                RailAlign::Bottom => room,
            };
        }
        // Litefin aligns only a column that fits; one that does not starts at the band's top and
        // scrolls with focus
        let at = match self.parts.focus {
            Some(RailSpot::Item(i)) => self.offset(i) + self.pitch() * 0.5,
            Some(RailSpot::Row(j)) => self.parts.inline.map_or(0.0, |(o, _)| self.offset(o) + self.pitch() + sb::SUB_ROW_H * (j as f32 + 0.5)),
            None => 0.0,
        };
        top - (at - (bottom - top) * 0.5).clamp(0.0, -room)
    }

    /// Nav item `i`: a 100x72 box (Floating Island's 100x60, 2 inside its 64 pitch).
    pub(crate) fn item(&self, i: usize) -> Rect {
        let y = self.top + self.offset(i);
        if self.island() {
            Rect::new(0.0, y + (sb::ISLAND_PITCH - sb::ISLAND_ITEM_H) * 0.5, sb::RAIL_W, sb::ISLAND_ITEM_H)
        } else {
            Rect::new(0.0, y, sb::RAIL_W, sb::ITEM_H)
        }
    }

    /// Row `j` of the modern Libraries item open inline, inside the 350 sidebar's 20 padding.
    pub(crate) fn row(&self, j: usize) -> Rect {
        let opener = self.parts.inline.map_or(0, |(o, _)| o);
        let y = self.top + self.offset(opener) + self.pitch() + sb::SUB_ROW_H * j as f32;
        Rect::new(sb::SUB_ROW_PAD_X, y, sb::EXPANDED_W - 2.0 * sb::SUB_ROW_PAD_X, sb::SUB_ROW_H)
    }

    /// The classic My Media header's box.
    pub(crate) fn header(&self) -> Option<Rect> {
        self.parts.header.map(|h| Rect::new(0.0, self.top + self.pad() + self.pitch() * h as f32, sb::EXPANDED_W, sb::HEADER_LIST_H))
    }

    /// Floating Island's capsule round the items, held at the band while the column scrolls.
    pub(crate) fn island_pill(&self) -> Rect {
        let (top, bottom) = self.band();
        let (y, h) = if self.overflows() { (top, bottom - top) } else { (self.top, self.block_h()) };
        Rect::new(sb::ISLAND_X, y, sb::ISLAND_W, h)
    }

    /// The logo header, the logo control's slot.
    pub(crate) fn logo_slot(&self) -> Rect {
        Rect::new(0.0, sb::PAD_Y, sb::RAIL_W, if self.island() { sb::ISLAND_HEADER_H } else { sb::HEADER_H })
    }

    /// The logo picture, 40x40 centred in its header ([`RAIL_LOGO`] outside the island).
    pub(crate) fn logo(&self) -> Rect {
        centred(self.logo_slot(), sb::LOGO)
    }

    /// The back control's 100x52 row under the logo header.
    pub(crate) fn back_slot(&self) -> Rect {
        Rect::new(0.0, sb::PAD_Y + self.head(), sb::RAIL_W, sb::BACK_H)
    }

    /// The item stands wholly inside the band (an overflowing column draws only those).
    pub(crate) fn shows(&self, r: Rect) -> bool {
        let (top, bottom) = self.band();
        r.y >= top - 0.5 && r.y + r.h <= bottom + 0.5
    }
}

/// How far the sidebar has opened and slid in this frame, and its ground.
#[derive(Clone, Copy, Debug)]
struct Frame {
    /// The whole rail's shift (a hidden rail sliding in).
    dx: f32,
    /// The sidebar-local content's shift against the standing icons: the name, the capsule and the
    /// bar ride the sliding sidebar, -250 shut to 0 open.
    sx: f32,
    /// How far it has opened.
    e: f32,
    /// The names' opacity: they fade in as it opens and go at once as it shuts.
    text_a: f32,
    panel: Rect,
    plate: Option<[f32; 4]>,
}

impl RailRender {
    /// sidebar-features slice: where the sidebar is heading. `opening`: a rail that opens has focus
    /// on it; `revealing`: a hidden rail has focus on it, or the rail is not hidden.
    pub(crate) fn set_shape(&mut self, opening: bool, revealing: bool) {
        self.opening = opening;
        self.revealing = revealing;
    }

    /// The classic rail's focus bar: the top of the row focus is on while the sidebar is open,
    /// `None` while it is not.
    pub(crate) fn set_bar(&mut self, top: Option<f32>) {
        self.bar_target = top;
    }

    /// How far the sidebar has opened and a hidden rail has come in.
    #[cfg(test)]
    pub(crate) fn expand_amount(&self) -> f32 {
        self.expand.pos
    }

    #[cfg(test)]
    pub(crate) fn reveal_amount(&self) -> f32 {
        self.reveal.pos
    }

    /// The logo control's focus amount.
    #[cfg(test)]
    pub(crate) fn logo_focus(&self) -> f32 {
        self.logo_focus.pos
    }

    /// Step the opening, the reveal and the classic bar toward their targets.
    pub(super) fn step_shape(&mut self, dt: f32) {
        let instant = self.instant;
        let slide = |s: &mut Spring, target: f32, k: f32| if instant { s.jump(target) } else { s.step(target, k, dt) };
        slide(&mut self.expand, if self.opening { 1.0 } else { 0.0 }, K_RAIL_SLIDE);
        slide(&mut self.reveal, if self.revealing { 1.0 } else { 0.0 }, K_RAIL_SLIDE);
        match self.bar_target {
            Some(y) => {
                // the bar appears where it is needed and slides only while it shows
                if self.bar_a.pos < 0.01 { self.bar_y.jump(y) } else { slide(&mut self.bar_y, y, K_RAIL_BAR) }
                slide(&mut self.bar_a, 1.0, K_RAIL_FADE);
            }
            None => slide(&mut self.bar_a, 0.0, K_RAIL_FADE),
        }
    }

    fn frame(&self, look: RailLook) -> Frame {
        let e = if look.opens() { self.expand.pos.clamp(0.0, 1.0) } else { 0.0 };
        let text_a = if self.opening { e } else { 0.0 };
        let travel = sb::EXPANDED_W - sb::RAIL_W;
        let h = crate::ui::consts::SCR_H;
        if look.layout.opens() && look.hidden {
            // hidden: the whole sidebar slides in from off screen, open, on the expanded ground
            Frame { dx: -sb::EXPANDED_W * (1.0 - e), sx: 0.0, e, text_a, panel: Rect::new(0.0, 0.0, sb::EXPANDED_W, h),
                plate: look.fill_of(look.expanded_plate) }
        } else if look.layout.opens() {
            let plate = if self.opening { look.expanded_plate } else { look.plate };
            Frame { dx: 0.0, sx: -travel * (1.0 - e), e, text_a, panel: Rect::new(0.0, 0.0, sb::RAIL_W + travel * e, h),
                plate: look.fill_of(plate) }
        } else {
            let r = if look.hidden { self.reveal.pos.clamp(0.0, 1.0) } else { 1.0 };
            let plate = if look.hidden { look.expanded_plate } else { look.plate };
            Frame { dx: -sb::RAIL_W * (1.0 - r), sx: 0.0, e: 0.0, text_a: 0.0, panel: Rect::new(0.0, 0.0, sb::RAIL_W, h),
                plate: look.fill_of(plate) }
        }
    }

    /// Every rail but the plain one.
    pub(super) fn draw_shaped(&self, p: Painter, read: RailRead<'_>) {
        let look = read.look;
        let fr = self.frame(look);
        if fr.dx <= -sb::EXPANDED_W + 0.5 || (fr.dx <= -sb::RAIL_W + 0.5 && !look.layout.opens()) {
            return; // a hidden rail at rest is all off screen
        }
        let p = if fr.dx != 0.0 { p.translate(fr.dx, 0.0) } else { p };
        let col = RailColumn::new(look, read.items.len(), read.parts());
        if let Some(fill) = fr.plate {
            p.rrect(fr.panel, 0.0, 0.0, fill);
        }
        if look.layout == RailLayout::FloatingIsland {
            let pill = col.island_pill();
            p.rect_rimmed_w(pill, pill.w * 0.5, theme::action_fill(), theme::action_fill(), theme::action_border(), 0.0, sb::PLATE_RIM_W);
        }
        if look.layout == RailLayout::Classic && self.bar_a.pos > 0.004 && look.opens() {
            let bar = Rect::new(fr.sx, self.bar_y.pos, sb::EXPANDED_W, sb::ITEM_H);
            p.alpha(rail_amount(self.bar_a.pos)).rrect(bar, 0.0, 0.0, sb::squircle_focus());
        }
        if !look.logo_hidden {
            self.draw_logo(p, &col, read, fr);
        }
        if let Some((label, w)) = read.extra.back {
            draw_back(p, col.back_slot(), label, w, self.back_focus.pos, look, fr);
        }
        if let (Some(r), Some((_, caps))) = (col.header(), read.extra.header) {
            if fr.text_a > 0.004 {
                let ink = theme::with_a(theme::text_tertiary(), theme::text_tertiary()[3] * sb::HEADER_LIST_A);
                let cy = r.y + sb::HEADER_LIST_PAD_TOP + (r.h - sb::HEADER_LIST_PAD_TOP) * 0.5;
                let ty = nj_gfx::text::text_vcenter_y(RAIL_HEADER_TEXT, 1, cy);
                p.alpha(fr.text_a).text(caps.as_ptr(), r.x + fr.sx + sb::HEADER_LIST_PAD_X, ty, RAIL_HEADER_TEXT, ink, 0, 1);
            }
        }
        let open = !read.rows.is_empty();
        for (i, item) in read.items.iter().enumerate() {
            let r = col.item(i);
            if !col.shows(r) {
                continue;
            }
            let active = read.active == Some(i) || (open && i == read.opener);
            draw_control(p, r, (item.icon, item.icon_on), Names { pill: (&item.label, item.label_w), wide: &item.wide, wide_sz: RAIL_WIDE_TEXT },
                active, self.slot_focus(i), look, fr);
        }
        if open && read.extra.inline {
            for (j, row) in read.rows.iter().enumerate() {
                let f = self.rows.get(j).map_or(0.0, |s| s.pos);
                draw_sub_row(p, col.row(j), row, read.row_active == Some(j), f, fr);
            }
        }
        let n = read.items.len();
        self.draw_avatar_shaped(p, read.avatar, self.slot_focus(n), look, fr);
        if open && !read.extra.inline {
            self.draw_popover(p, read, col.item(read.opener));
        }
    }

    fn draw_logo(&self, p: Painter, col: &RailColumn, read: RailRead<'_>, fr: Frame) {
        let look = read.look;
        let slot = col.logo_slot();
        let f = if read.extra.logo.is_some() { self.logo_focus.pos } else { 0.0 };
        let fc = rail_amount(f);
        let logo = col.logo();
        let ink = match look.logo {
            RailLogoInk::Tile => None,
            RailLogoInk::Accent => Some(sb::logo_accent()),
            RailLogoInk::White => Some(sb::LOGO_WHITE),
            RailLogoInk::Black => Some(sb::LOGO_BLACK),
        };
        // a mark is inked like the icons when the logo is a control under focus; the tile keeps
        // its own colours
        let focus_ink = if look.layout == RailLayout::FloatingIsland { sb::icon_accent() } else { sb::icon_focus() };
        let paint = |p: Painter, r: Rect| match ink {
            Some(ink) => {
                let ink = lerp4(ink, focus_ink, fc);
                if look.shadows { draw_rail_icon_shadow(p, Icon::BrandMark, r); }
                crate::ui::icons::draw(p, Icon::BrandMark, r, ink);
            }
            None => {
                let tex = self.logo_tex();
                if tex == 0 { return; }
                if look.shadows { p.shadow(r, theme::radius::base(), RAIL_SHADOW_BLUR, RAIL_SHADOW_DY, sb::ICON_SHADOW); }
                p.tex(tex, r, theme::radius::base(), theme::TINT_WHITE);
            }
        };
        let active = read.extra.logo_active;
        let scale = match look.layout {
            RailLayout::FloatingIsland => 1.0 + (sb::ISLAND_FOCUS_SCALE - 1.0) * f,
            RailLayout::Classic => 1.0,
            RailLayout::Modern => 1.0 + (sb::FOCUS_SCALE - 1.0) * f * (1.0 - fr.e),
            _ => 1.0 + (sb::FOCUS_SCALE - 1.0) * f,
        };
        match look.layout {
            RailLayout::FloatingIsland => draw_round_plate(p, slot, f),
            // every floating button has its plate, the logo's whether or not it is a control
            RailLayout::FloatingButtons => draw_floating_plate(p, slot, active, f),
            RailLayout::ModernCollapsed if read.extra.logo.is_some() => draw_squircle(p, slot, false, f),
            RailLayout::Modern if read.extra.logo.is_some() => draw_capsule(p, slot, active, f, fr),
            RailLayout::Classic if !look.opens() => draw_classic_square(p, slot, f),
            _ => {}
        }
        paint(p, logo.scaled(scale));
        if let Some(brand) = read.extra.brand.filter(|_| fr.text_a > 0.004) {
            let ink = if look.layout == RailLayout::Classic && fc > 0.5 { sb::icon_focus() } else { theme::text_primary() };
            let ty = nj_gfx::text::text_vcenter_y(RAIL_BRAND_TEXT, 1, slot.cy());
            p.alpha(fr.text_a).text(brand.as_ptr(), sb::EXPANDED_TEXT_X + sb::BRAND_GAP + fr.sx, ty, RAIL_BRAND_TEXT, ink, 0, 1);
        }
        if let Some((label, w)) = read.extra.logo.filter(|_| !look.layout.opens() && fc > 0.004) {
            draw_rail_label(p, slot, label, w, f);
        }
    }

    /// The account at the foot, in the layout's dress: its picture on the layout's plate, or the
    /// account mark as an item.
    /// The account where this rail stands it this frame, in its layout's dress: the account
    /// menu's lift over its dim (`redraw_rail_avatar`).
    pub(crate) fn lift_avatar(&self, p: Painter, data: AvatarRead<'_>, f: f32, look: RailLook) {
        let fr = self.frame(look);
        let p = if fr.dx != 0.0 { p.translate(fr.dx, 0.0) } else { p };
        self.draw_avatar_shaped(p, data, f, look, fr);
    }

    fn draw_avatar_shaped(&self, p: Painter, data: AvatarRead<'_>, f: f32, look: RailLook, fr: Frame) {
        let names = Names { pill: (data.name, data.name_w), wide: data.wide, wide_sz: RAIL_WIDE_TEXT };
        let (t, tw, th) = if data.thumb.is_empty() { (0, 0.0, 0.0) } else { resolve_tex_wh_on(data.src, data.thumb, 128, 128, 0) };
        // the island's account stands on its round plate, picture or mark
        if look.layout == RailLayout::FloatingIsland {
            draw_round_plate(p, RAIL_AVATAR, f);
        }
        if t == 0 {
            return draw_control(p, RAIL_AVATAR, (Icon::Account, Icon::AccountFill), names, false, f, look, fr);
        }
        match look.layout {
            RailLayout::FloatingButtons => draw_floating_plate(p, RAIL_AVATAR, false, f),
            RailLayout::Modern => draw_capsule(p, RAIL_AVATAR, false, f, fr),
            _ => {}
        }
        let s = if look.layout == RailLayout::FloatingIsland { 1.0 + (sb::ISLAND_FOCUS_SCALE - 1.0) * f } else { 1.0 };
        let r = centred(RAIL_AVATAR, sb::AVATAR).scaled(s);
        let d = r.w;
        if look.shadows {
            p.shadow(r, d * 0.5, RAIL_SHADOW_BLUR, RAIL_SHADOW_DY, sb::ICON_SHADOW);
        }
        p.rrect(r, d * 0.5, d * 0.5, sb::avatar_fill());
        p.tex_uv(t, r.cover_uv(tw, th, crate::ui::Crop::Centre), r, d * 0.5, theme::TINT_WHITE);
        let a = rail_amount(f);
        if a > 0.004 {
            let w = sb::AVATAR_RING_W;
            let ring = Rect::new(r.x - w, r.y - w, d + 2.0 * w, d + 2.0 * w);
            p.alpha(a).rring(ring, ring.w * 0.5, w, theme::focus_border());
        }
        draw_names(p, RAIL_AVATAR, names, false, f, look, fr);
    }
}

/// A control's two names: the pill's (Modern Collapsed and the floating layouts) and an open
/// sidebar's.
#[derive(Clone, Copy)]
struct Names<'a> {
    pill: (&'a CStr, f32),
    wide: &'a CStr,
    wide_sz: c_int,
}

/// One column control in the layout's dress: its plate or capsule, its mark (outline and filled)
/// and its name.
#[allow(clippy::too_many_arguments)]
fn draw_control(p: Painter, slot: Rect, (icon, icon_on): (Icon, Icon), names: Names<'_>, active: bool, f: f32, look: RailLook, fr: Frame) {
    let fc = rail_amount(f);
    let filled = if active || fc > 0.5 { icon_on } else { icon };
    match look.layout {
        RailLayout::ModernCollapsed => draw_rail_mark(p, slot, icon, icon_on, active, f, look),
        RailLayout::FloatingButtons => {
            draw_floating_plate(p, slot, active, f);
            let rest = if active { look.floating_selected() } else { theme::control_idle_ink() };
            draw_mark(p, filled, centred(slot, sb::ICON).scaled(1.0 + (sb::FOCUS_SCALE - 1.0) * f), lerp4(rest, sb::icon_focus(), fc), look);
        }
        RailLayout::FloatingIsland => {
            let rest = if active { look.floating_selected() } else { theme::control_idle_ink() };
            let s = 1.0 + (sb::ISLAND_FOCUS_SCALE - 1.0) * f;
            draw_mark(p, filled, centred(slot, sb::ICON).scaled(s), lerp4(rest, sb::icon_accent(), fc), look);
        }
        RailLayout::Modern => {
            draw_capsule(p, slot, active, f, fr);
            let rest = if active { look.selected_ink() } else { look.idle_ink() };
            let s = 1.0 + (sb::FOCUS_SCALE - 1.0) * f * (1.0 - fr.e);
            draw_mark(p, filled, centred(slot, sb::ICON).scaled(s), lerp4(rest, sb::icon_focus(), fc), look);
        }
        RailLayout::Classic => {
            // focus is the bar under the row (open) or the square under the mark (Always Collapsed)
            if !look.opens() {
                draw_classic_square(p, slot, f);
            }
            let rest = if active { look.selected_ink() } else { look.idle_ink() };
            draw_mark(p, filled, centred(slot, sb::ICON), lerp4(rest, sb::icon_focus(), fc), look);
        }
    }
    draw_names(p, slot, names, active, f, look, fr);
}

/// The control's name: the pill beside a focused control in the collapsed family, the name beside
/// the icon on an open sidebar.
fn draw_names(p: Painter, slot: Rect, names: Names<'_>, active: bool, f: f32, look: RailLook, fr: Frame) {
    let fc = rail_amount(f);
    if !look.layout.opens() {
        if fc > 0.004 {
            draw_rail_label(p, slot, names.pill.0, names.pill.1, f);
        }
        return;
    }
    if fr.text_a <= 0.004 || names.wide.is_empty() {
        return;
    }
    let rest = if active { look.selected_ink() } else { look.idle_ink() };
    let ink = lerp4(rest, sb::icon_focus(), fc);
    let bold = (active && look.layout == RailLayout::Modern) as c_int;
    let ty = nj_gfx::text::text_vcenter_y(names.wide_sz, bold, slot.cy());
    p.alpha(fr.text_a).text(names.wide.as_ptr(), sb::EXPANDED_TEXT_X + fr.sx, ty, names.wide_sz, ink, 0, bold);
}

/// A mark, with Sidebar Icon Shadows' soft copies under it when they are on.
fn draw_mark(p: Painter, icon: Icon, r: Rect, ink: [f32; 4], look: RailLook) {
    if look.shadows {
        draw_rail_icon_shadow(p, icon, r);
    }
    crate::ui::icons::draw(p, icon, r, ink);
}

/// Classic Always Collapsed's focus square (`body.sidebar-mode-collapsed .sidebar-focus-indicator`):
/// 56 square at radius 14 in the accent, centred under the focused mark, fading with the focus.
/// The mark on it takes the accent's ink.
fn draw_classic_square(p: Painter, slot: Rect, f: f32) {
    let a = rail_amount(f);
    if a > 0.004 {
        let r = sb::CLASSIC_SQUARE_RAD;
        p.alpha(a).rrect(centred(slot, sb::SQUIRCLE), r, r, sb::squircle_focus());
    }
}

/// Modern Collapsed's squircle alone (the logo control's): accent under focus, popped 1.08.
fn draw_squircle(p: Painter, slot: Rect, active: bool, f: f32) {
    let fc = rail_amount(f);
    let clear = |c: [f32; 4]| [c[0], c[1], c[2], 0.0];
    let (rest_fill, rest_rim) = if active { (sb::squircle_active(), sb::squircle_active_rim()) }
        else { (clear(sb::squircle_focus()), clear(sb::SQUIRCLE_FOCUS_RIM)) };
    let fill = lerp4(rest_fill, sb::squircle_focus(), fc);
    if fill[3] > 0.004 {
        let s = 1.0 + (sb::FOCUS_SCALE - 1.0) * f;
        let sq = centred(slot, sb::SQUIRCLE).scaled(s);
        p.rect_rimmed_w(sq, sb::SQUIRCLE_RAD * s, fill, fill, lerp4(rest_rim, sb::SQUIRCLE_FOCUS_RIM, fc), 0.0, 1.0);
    }
}

/// Floating Buttons' plate: an action button's (white .10 inside a 2px .20 edge), the current
/// page's .18 inside .35, the focused one the accent inside white .35, popped 1.08.
fn draw_floating_plate(p: Painter, slot: Rect, active: bool, f: f32) {
    let fc = rail_amount(f);
    let (rest, rest_rim) = if active { (sb::plate_active(), sb::plate_active_rim()) } else { (theme::action_fill(), theme::action_border()) };
    let fill = lerp4(rest, sb::squircle_focus(), fc);
    let rim = lerp4(rest_rim, sb::PLATE_FOCUS_RIM, fc);
    let s = 1.0 + (sb::FOCUS_SCALE - 1.0) * f;
    let sq = centred(slot, sb::SQUIRCLE).scaled(s);
    p.rect_rimmed_w(sq, sb::SQUIRCLE_RAD * s, fill, fill, rim, 0.0, sb::PLATE_RIM_W);
}

/// Floating Island's round plate under the logo and the account: an action button's, its edge
/// turning the accent and the plate growing 1.06 under focus.
fn draw_round_plate(p: Painter, slot: Rect, f: f32) {
    let fc = rail_amount(f);
    let s = 1.0 + (sb::ISLAND_PLATE_SCALE - 1.0) * f;
    let sq = centred(slot, sb::SQUIRCLE).scaled(s);
    let rim = lerp4(theme::action_border(), sb::squircle_focus(), fc);
    p.rect_rimmed_w(sq, sq.w * 0.5, theme::action_fill(), theme::action_fill(), rim, 0.0, sb::PLATE_RIM_W);
}

/// Modern's capsule: the 56 square at x 22..78 shut, the row capsule at x 12..338 open, radius 10;
/// the current page's white .14 inside .08, the focused one the accent inside white .25, popped
/// 1.08 shut and 1.02 open.
fn draw_capsule(p: Painter, slot: Rect, active: bool, f: f32, fr: Frame) {
    let fc = rail_amount(f);
    let clear = |c: [f32; 4]| [c[0], c[1], c[2], 0.0];
    let (rest_fill, rest_rim) = if active { (sb::squircle_active(), sb::squircle_active_rim()) }
        else { (clear(sb::squircle_focus()), clear(sb::SQUIRCLE_FOCUS_RIM)) };
    let fill = lerp4(rest_fill, sb::squircle_focus(), fc);
    if fill[3] <= 0.004 {
        return;
    }
    let e = fr.e;
    // sidebar-local 272..328 shut, 12..338 open, riding the sidebar's slide
    let (left, right) = (272.0 - 260.0 * e + fr.sx, 328.0 + 10.0 * e + fr.sx);
    let inset = 8.0 - 2.0 * e;
    let r = Rect::new(left, slot.y + inset, right - left, slot.h - 2.0 * inset);
    let pop = 1.0 + ((sb::FOCUS_SCALE - 1.0) + (sb::CAPSULE_OPEN_SCALE - sb::FOCUS_SCALE) * e) * f;
    let r = r.scaled(pop);
    p.rect_rimmed_w(r, sb::CAPSULE_RAD * pop, fill, fill, lerp4(rest_rim, sb::SQUIRCLE_FOCUS_RIM, fc), 0.0, 1.0);
}

/// A row of the modern Libraries item open inline: the row capsule, the library's mark in its 80
/// column and its name at 20px, white .70 (the library on screen white and bold, the focused row
/// the accent's ink).
fn draw_sub_row(p: Painter, r: Rect, row: &RailEntry, active: bool, f: f32, fr: Frame) {
    let fc = rail_amount(f);
    let r = Rect::new(r.x + fr.sx, r.y, r.w, r.h);
    let clear = |c: [f32; 4]| [c[0], c[1], c[2], 0.0];
    let (rest_fill, rest_rim) = if active { (sb::squircle_active(), sb::squircle_active_rim()) }
        else { (clear(sb::squircle_focus()), clear(sb::SQUIRCLE_FOCUS_RIM)) };
    let fill = lerp4(rest_fill, sb::squircle_focus(), fc);
    let p = p.alpha(fr.text_a);
    if fill[3] > 0.004 {
        let cap = Rect::new(r.x + 12.0, r.y + 6.0, r.w - 24.0, r.h - 12.0).scaled(1.0 + (sb::CAPSULE_OPEN_SCALE - 1.0) * f);
        p.rect_rimmed_w(cap, sb::CAPSULE_RAD, fill, fill, lerp4(rest_rim, sb::SQUIRCLE_FOCUS_RIM, fc), 0.0, 1.0);
    }
    let rest = if active { sb::icon_active() } else { sb::sub_row_ink() };
    let ink = lerp4(rest, sb::icon_focus(), fc);
    let icon_x = r.x + sb::SUB_ROW_ICON_LEAD + (sb::SUB_ROW_ICON_W - sb::ICON) * 0.5;
    let icon = Rect::new(icon_x, r.cy() - sb::ICON * 0.5, sb::ICON, sb::ICON);
    crate::ui::icons::draw(p, if active || fc > 0.5 { row.icon_on } else { row.icon }, icon, ink);
    let bold = active as c_int;
    let ty = nj_gfx::text::text_vcenter_y(RAIL_SUB_TEXT, bold, r.cy());
    p.text(row.wide.as_ptr(), r.x + sb::SUB_ROW_ICON_LEAD + sb::SUB_ROW_ICON_W, ty, RAIL_SUB_TEXT, ink, 0, bold);
}

/// The back control under the logo: a 36 circle with the back glyph, popped 1.08 with a soft
/// shadow and accent glow under focus; its name in the pill (the collapsed family) or beside it
/// on an open sidebar.
fn draw_back(p: Painter, slot: Rect, label: &CStr, label_w: f32, f: f32, look: RailLook, fr: Frame) {
    let fc = rail_amount(f);
    let s = 1.0 + (sb::FOCUS_SCALE - 1.0) * f;
    let disc = centred(slot, sb::BACK_D).scaled(s);
    if fc > 0.004 {
        let q = p.alpha(fc);
        q.shadow(disc, disc.w * 0.5, 18.0, 6.0, sb::BACK_SHADOW);
        q.shadow(disc, disc.w * 0.5, 16.0, 0.0, sb::back_glow());
    }
    let fill = lerp4(sb::back_fill(false), sb::back_fill(true), fc);
    let rim = lerp4(sb::back_rim(false), sb::back_rim(true), fc);
    p.rect_rimmed_w(disc, disc.w * 0.5, fill, fill, rim, 0.0, 1.0);
    let glyph = centred(slot, sb::BACK_GLYPH).scaled(s);
    draw_mark(p, Icon::ChevronLeft, glyph, lerp4(sb::back_glyph(false), sb::back_glyph(true), fc), look);
    if !look.layout.opens() {
        if fc > 0.004 {
            draw_rail_label(p, slot, label, label_w, f);
        }
    } else if fr.text_a > 0.004 {
        let ink = lerp4(sb::back_glyph(false), sb::back_glyph(true), fc);
        let ty = nj_gfx::text::text_vcenter_y(RAIL_BACK_TEXT, 1, slot.cy());
        p.alpha(fr.text_a).text(label.as_ptr(), sb::EXPANDED_TEXT_X + 2.0 + fr.sx, ty, RAIL_BACK_TEXT, ink, 0, 1);
    }
}

#[cfg(test)]
#[path = "widgets_rail_layouts_tests.rs"]
mod tests;
