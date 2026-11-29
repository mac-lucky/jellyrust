//! Application-owned data for the shared rail (`docs/litefin-look.md` 3, Litefin's modern-collapsed
//! sidebar, and the other layouts Settings > Sidebar picks, `ui/widgets_rail_layouts.rs`). Capture
//! before stepping a frame; paint consumes borrowed entries and never opens the session file or
//! polls the Browse vocabulary.
//!
//! Every rail control is keyed `STRIP_BASE + stable id`: a nav item by its fixed id, the account
//! avatar, the logo control and the back control by their own, and a library (a row of the
//! Libraries popover or of the modern rail's inline list, or a column item of its own with Show
//! Collapsed Library Icons and on the open classic rail) by an id interned for its section the
//! first time the directory publishes it and never handed to another, so a library leaving the
//! server renumbers nothing.

use crate::screens::registry::LibrarySectionIdentity;
use crate::stores::browse::{DirectoryView, SecKind};
use crate::ui::containers::tabs::StripMember;
use crate::ui::dispatch::STRIP_BASE;
use crate::ui::icons::Icon;
use crate::ui::widgets::{self, AvatarRead, ChromeRead, RailEntry, RailFocus, RailRead};
use nj_machine::machine::{FocusKey, Measure};

/// Where a rail nav item goes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Dest {
    Home,
    /// Seerr's Discover page, on the rail only while Seerr is connected for the viewer.
    Discover,
    Favorites,
    Search,
    Random,
    Libraries,
    Settings,
}

/// What a published rail key is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Control {
    Item(Dest),
    Account,
    Library(LibrarySectionIdentity),
    /// sidebar-features slice: the back control, which does what BACK does.
    Back,
}

struct Item {
    dest: Dest,
    id: u32,
    icon: Icon,
    icon_on: Icon,
    label: fn() -> &'static str,
}

/// The nav items, top to bottom: Litefin's `MODERN_STATIC_ITEMS` as the household sees them
/// (`docs/litefin-look.md` 3), until Sidebar Order moves them ([`rail_order`]); Discover rides
/// under Home, Litefin's place, while Seerr is connected ([`ChromeSnapshot::discover`]). A new
/// destination is one entry here, with a fresh id, its arm in `bridge::rail_activate` and, when
/// Sidebar Order places it, its `ui_prefs::RailItem`.
const ITEMS: [Item; 7] = [
    Item { dest: Dest::Home, id: 0, icon: Icon::Home, icon_on: Icon::HomeFill, label: nj_platform::i18n::msg::sidebar_home },
    Item { dest: Dest::Discover, id: 7, icon: Icon::Discover, icon_on: Icon::DiscoverFill, label: nj_platform::i18n::msg::sidebar_discover },
    Item { dest: Dest::Favorites, id: 5, icon: Icon::Favorites, icon_on: Icon::FavoritesFill, label: nj_platform::i18n::msg::sidebar_favorites },
    Item { dest: Dest::Search, id: 3, icon: Icon::SearchLine, icon_on: Icon::SearchFill, label: nj_platform::i18n::msg::sidebar_search },
    Item { dest: Dest::Random, id: 6, icon: Icon::Random, icon_on: Icon::RandomFill, label: nj_platform::i18n::msg::sidebar_random },
    Item { dest: Dest::Libraries, id: 1, icon: Icon::Libraries, icon_on: Icon::LibrariesFill, label: nj_platform::i18n::msg::sidebar_libraries },
    Item { dest: Dest::Settings, id: 2, icon: Icon::Settings, icon_on: Icon::SettingsFill, label: nj_platform::i18n::msg::sidebar_settings },
];
const ACCOUNT_ID: u32 = 4;
/// sidebar-features slice: the logo while it is a control, and the back control.
const LOGO_ID: u32 = 8;
const BACK_ID: u32 = 9;
/// Library rows take ids from here up, interned per section.
const LIBRARY_ID_BASE: u32 = 0x100;

/// The rail key of a nav item.
pub(crate) const fn item_key(dest: Dest) -> u32 {
    let mut i = 0;
    while i < ITEMS.len() {
        if ITEMS[i].dest as u8 == dest as u8 {
            return STRIP_BASE + ITEMS[i].id;
        }
        i += 1;
    }
    STRIP_BASE
}

/// The avatar's rail key.
pub(crate) const ACCOUNT_KEY: u32 = STRIP_BASE + ACCOUNT_ID;
/// sidebar-features slice: the logo control's and the back control's rail keys.
pub(crate) const LOGO_KEY: u32 = STRIP_BASE + LOGO_ID;
pub(crate) const BACK_KEY: u32 = STRIP_BASE + BACK_ID;

/// The destination a Sidebar setting names.
fn dest_of(item: crate::catalog::session::RailItem) -> Dest {
    use crate::catalog::session::RailItem as R;
    match item {
        R::Home => Dest::Home,
        R::Favorites => Dest::Favorites,
        R::Search => Dest::Search,
        R::Random => Dest::Random,
        R::Libraries => Dest::Libraries,
        R::Settings => Dest::Settings,
    }
}

/// The items Sidebar Order lists, top first (Libraries still only while there is a library),
/// without the one the logo stands for unless Keep Dedicated Sidebar Button holds it.
pub(crate) fn rail_order(prefs: &crate::catalog::session::UiPrefs) -> Vec<Dest> {
    let stood_for = logo_dest(prefs).filter(|_| !prefs.keep_sidebar_button);
    prefs.sidebar_order.shown().map(dest_of).filter(|dest| Some(*dest) != stood_for).collect()
}

/// sidebar-features slice: the item Litefin Logo makes the logo a control for, if it does.
pub(crate) fn logo_dest(prefs: &crate::catalog::session::UiPrefs) -> Option<Dest> {
    use crate::catalog::session::ui_prefs::LogoSettings;
    match prefs.logo_settings {
        LogoSettings::Settings => Some(Dest::Settings),
        LogoSettings::Home => Some(Dest::Home),
        LogoSettings::Visible | LogoSettings::Hidden => None,
    }
}

/// The item Initial Sidebar Focus enters the rail on; `None` for the current page's own.
pub(crate) fn entry_dest(prefs: &crate::catalog::session::UiPrefs) -> Option<Dest> {
    prefs.sidebar_focus.item().map(dest_of)
}

/// browse-look slice: the Sidebar settings' look of the rail (`docs/litefin-settings.md` 5).
pub(crate) fn rail_look(prefs: &crate::catalog::session::UiPrefs) -> widgets::RailLook {
    use crate::catalog::session::ui_prefs::{SidebarAlign, SidebarCollapsed as C, SidebarSelected as S, SidebarUnselected as U};
    use widgets::{RailAlign, RailIdleInk, RailInk, RailPlate};
    widgets::RailLook {
        align: match prefs.sidebar_align { SidebarAlign::Top => RailAlign::Top, SidebarAlign::Center => RailAlign::Center, SidebarAlign::Bottom => RailAlign::Bottom },
        selected: match prefs.sidebar_selected { S::White => RailInk::White, S::Accent => RailInk::Accent, S::Grey => RailInk::Grey, S::Black => RailInk::Black },
        idle: match prefs.sidebar_unselected { U::Grey => RailIdleInk::Grey, U::White => RailIdleInk::White, U::Black => RailIdleInk::Black, U::Accent => RailIdleInk::Accent },
        plate: match prefs.sidebar_collapsed {
            C::Theme => RailPlate::Theme, C::Black => RailPlate::Black, C::Semi => RailPlate::Semi, C::TintedSemi => RailPlate::TintedSemi,
            C::Transparent => RailPlate::Transparent,
        },
        shadows: prefs.sidebar_icon_shadows,
        ..sidebar_look(prefs)
    }
}

/// sidebar-features slice: the rail Sidebar Layout, Sidebar Mode, Expanded Sidebar Color, Litefin
/// Logo, Sidebar Logo Color and Hide Sidebar Library Header draw. `hidden` is the page's (Sidebar
/// Mode Hidden, or Hidden in Details on a detail page), which the bridge sets.
fn sidebar_look(prefs: &crate::catalog::session::UiPrefs) -> widgets::RailLook {
    use crate::catalog::session::ui_prefs::{LogoSettings, SidebarExpanded as E, SidebarLayout as L, SidebarLogoColor as C, SidebarMode};
    use widgets::{RailLayout, RailLogoInk, RailPlate};
    widgets::RailLook {
        layout: match prefs.sidebar_layout {
            L::Classic => RailLayout::Classic, L::Modern => RailLayout::Modern, L::ModernCollapsed => RailLayout::ModernCollapsed,
            L::FloatingButtons => RailLayout::FloatingButtons, L::FloatingIsland => RailLayout::FloatingIsland,
        },
        expanded_plate: match prefs.sidebar_expanded {
            E::Theme => RailPlate::Theme, E::Black => RailPlate::Black, E::Semi => RailPlate::Semi, E::TintedSemi => RailPlate::TintedSemi,
            E::Transparent => RailPlate::Transparent,
        },
        logo: match prefs.sidebar_logo_color { C::IconColors => RailLogoInk::Tile, C::FollowTheme => RailLogoInk::Accent, C::White => RailLogoInk::White,
            C::Black => RailLogoInk::Black },
        logo_hidden: prefs.logo_settings == LogoSettings::Hidden,
        fixed: prefs.sidebar_mode == SidebarMode::Collapsed,
        header_hidden: prefs.hide_sidebar_library_header,
        ..widgets::RailLook::default()
    }
}

/// A rail label measured and elided to `max` at the rung the rail draws it on.
fn rail_text(label: &str, max: f32, bold: bool, measure: &dyn Measure) -> (std::ffi::CString, f32) {
    text_at(label, widgets::RAIL_TEXT, max, bold, measure)
}

/// `label` elided to `max` at `size`, and its width.
fn text_at(label: &str, size: std::os::raw::c_int, max: f32, bold: bool, measure: &dyn Measure) -> (std::ffi::CString, f32) {
    let text = std::ffi::CString::new(nj_gfx::text::elide_by(label, max, false, |t| measure.width_str(t, size, bold)))
        .unwrap_or_default();
    let w = measure.width(&text, size, bold);
    (text, w)
}

/// sidebar-features slice: a name as an open sidebar writes it beside the icon (measured bold, as
/// the current page's is drawn).
fn wide_text(label: &str, measure: &dyn Measure) -> std::ffi::CString {
    text_at(label, widgets::RAIL_WIDE_TEXT, crate::ui::theme::sidebar::EXPANDED_TEXT_MAX, true, measure).0
}

/// A nav or library entry: the pill's name and the open sidebar's.
fn entry(icon: Icon, icon_on: Icon, label: &str, max: f32, bold: bool, wide: std::ffi::CString, measure: &dyn Measure) -> RailEntry {
    let (label, label_w) = rail_text(label, max, bold, measure);
    RailEntry { icon, icon_on, label, label_w, wide }
}

/// One library row of the popover.
struct Library {
    identity: LibrarySectionIdentity,
    key: u32,
    title: String,
    kind: SecKind,
}

impl Library {
    fn marks(&self) -> (Icon, Icon) {
        match self.kind {
            SecKind::Movie => (Icon::LibraryMovies, Icon::LibraryMoviesFill),
            SecKind::Show => (Icon::LibraryTv, Icon::LibraryTvFill),
        }
    }
}

/// sidebar-features slice: how the column carries the libraries this frame.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
struct Shape {
    layout: widgets::RailLayout,
    /// Show Collapsed Library Icons, or the classic rail's open list: each library is a column item
    /// standing where Libraries stands.
    column_libraries: bool,
    /// The classic My Media header stands over them.
    header: bool,
}

/// sidebar-features slice: the controls the column carries besides its items.
#[derive(Default)]
struct Extras {
    /// The logo is a control standing for this item, its name for the pill.
    logo: Option<(Dest, std::ffi::CString, f32)>,
    /// The back control and its name.
    back: Option<(std::ffi::CString, f32)>,
    /// The classic My Media header's caps, before item `n`.
    header: Option<(usize, std::ffi::CString)>,
    brand: std::ffi::CString,
    /// Where the remote is in the column (an overflowing column scrolls to it).
    spot: Option<widgets::RailSpot>,
    /// The sidebar is open: each control's name beside it is the control's to hover and click.
    open: bool,
}

#[derive(Default)]
pub(crate) struct ChromeSnapshot {
    /// Sidebar Order's items, top first; empty is [`ITEMS`]' order.
    order: Vec<Dest>,
    /// Seerr is connected for the viewer (`seerr::live::connected`, set by the bridge before each
    /// refresh): the Discover item is on the rail.
    pub(crate) discover: bool,
    /// What [`Self::discover`] was when the items were last built.
    discover_shown: bool,
    /// The column's destinations and keys, parallel to `items`: a nav item's destination, or `None`
    /// for a library standing in the column (sidebar-features slice).
    dests: Vec<(Option<Dest>, u32)>,
    items: Vec<RailEntry>,
    libraries: Vec<Library>,
    rows: Vec<RailEntry>,
    /// Every section a library row was ever minted for, with its id. Never shrinks.
    interned: Vec<(LibrarySectionIdentity, u32)>,
    profile_generation: Option<u32>,
    session_watch: crate::catalog::session::VisibleSessionWatch,
    thumb: String,
    name: std::ffi::CString,
    name_w: f32,
    name_wide: std::ffi::CString,
    clock: std::ffi::CString,
    /// The minute and the format [`Self::clock`] was last written for.
    clock_minute: Option<(i64, crate::catalog::session::TimeFormat)>,
    /// The Sidebar settings' look ([`rail_look`]), set by the bridge each frame.
    look: widgets::RailLook,
    /// display-look slice: the Text scale the labels were measured at (0 before the first).
    text_scale: u8,
    /// sidebar-features slice: the column's shape wanted and the one the items were built for.
    shape: Shape,
    shape_shown: Shape,
    extras: Extras,
}

impl ChromeSnapshot {
    pub(crate) fn refresh(&mut self, measure: &dyn Measure, directory: DirectoryView<'_>) {
        self.refresh_with_profile(measure, directory, None);
    }

    /// Take the Sidebar settings' look: where the items stand and how they are inked.
    pub(crate) fn set_look(&mut self, look: widgets::RailLook) {
        self.look = look;
    }

    /// Take Sidebar Order's items ([`rail_order`]); a change rebuilds the column at the next refresh.
    pub(crate) fn set_order(&mut self, order: Vec<Dest>) {
        if order != self.order {
            self.order = order;
            self.items.clear();
        }
    }

    /// sidebar-features slice: the column's controls this frame. `logo`: the item the logo stands
    /// for; `back`: the back control is up; `open`: the sidebar is open (a classic rail lists the
    /// libraries then); `column_libraries`: Show Collapsed Library Icons.
    pub(crate) fn set_controls(&mut self, logo: Option<Dest>, back: bool, open: bool, column_libraries: bool, measure: &dyn Measure) {
        let classic = self.look.layout == widgets::RailLayout::Classic;
        self.extras.open = open;
        let column_libraries = column_libraries || (classic && open);
        self.shape = Shape { layout: self.look.layout, column_libraries, header: classic && open && !self.look.header_hidden };
        if self.extras.logo.as_ref().map(|(dest, ..)| *dest) != logo {
            self.extras.logo = logo.map(|dest| {
                let label = ITEMS.iter().find(|item| item.dest == dest).map_or("", |item| (item.label)());
                let (text, w) = rail_text(label, widgets::RAIL_LABEL_TEXT_MAX, true, measure);
                (dest, text, w)
            });
        }
        if back != self.extras.back.is_some() {
            self.extras.back = back.then(|| rail_text(nj_platform::i18n::msg::settings_back(), widgets::RAIL_LABEL_TEXT_MAX, true, measure));
        }
        if self.extras.brand.is_empty() {
            self.extras.brand = std::ffi::CString::new(crate::catalog::identity::PRODUCT).unwrap_or_default();
        }
    }

    /// sidebar-features slice: where the remote is, for the scroll of a column taller than its band.
    pub(crate) fn track(&mut self, focus: Option<FocusKey<u32>>) {
        let elem = focus.map(|focus| focus.elem);
        self.extras.spot = elem.and_then(|elem| self.dests.iter().position(|(_, key)| *key == elem).map(widgets::RailSpot::Item)
            .or_else(|| self.inline().then(|| self.libraries.iter().position(|lib| lib.key == elem).map(widgets::RailSpot::Row)).flatten()));
    }

    /// The modern rail opens its Libraries item inline rather than in a popover.
    pub(crate) fn inline(&self) -> bool {
        self.look.layout == widgets::RailLayout::Modern && !self.shape.column_libraries
    }

    pub(crate) fn refresh_with_profile(&mut self, measure: &dyn Measure, directory: DirectoryView<'_>,
        captured: Option<(&crate::catalog::session::CurrentProfile, &crate::catalog::session::Session)>) {
        // display-look slice: a new Text scale measures every label again
        let scale = nj_gfx::text::scale_pct();
        if scale != self.text_scale {
            self.text_scale = scale;
            self.items.clear();
            self.profile_generation = None;
        }
        self.refresh_libraries(measure, directory);
        let generation = captured.map_or_else(crate::catalog::session::current_gen, |(profile, _)| profile.generation);
        let session_changed = captured.is_none() && self.session_watch.changed();
        if self.profile_generation != Some(generation) || session_changed {
            let current = captured.map_or_else(crate::catalog::session::current, |(profile, _)| profile.user.clone());
            let account = if let Some((_, saved)) = captured { saved.account(current.as_ref()) }
                else { crate::catalog::session::peek().account(current.as_ref()) };
            self.thumb = current.map(|user| user.thumb).unwrap_or_default();
            let label = crate::screens::account_menu::chip_label(&account);
            (self.name, self.name_w) = rail_text(&label, widgets::RAIL_LABEL_TEXT_MAX, true, measure);
            self.name_wide = wide_text(&label, measure);
            self.profile_generation = Some(generation);
        }
    }

    /// Rebuild the library rows (and the items, which show Libraries only while there is one)
    /// when the directory's sections change.
    fn refresh_libraries(&mut self, measure: &dyn Measure, directory: DirectoryView<'_>) {
        let sections: Vec<_> = directory.sections().iter()
            .filter_map(|s| Some((LibrarySectionIdentity { sid: s.sid?, key: s.key }, s.kind, s.row.title.as_str())))
            .collect();
        let same = sections.len() == self.libraries.len() && !self.items.is_empty() && self.discover == self.discover_shown
            && self.shape == self.shape_shown
            && sections.iter().zip(&self.libraries).all(|((id, kind, title), lib)|
                *id == lib.identity && *kind == lib.kind && *title == lib.title);
        if same { return; }
        self.libraries = sections.into_iter().map(|(identity, kind, title)| {
            let key = self.intern(&identity);
            Library { identity, key, title: title.to_owned(), kind }
        }).collect();
        // the popover's rows, which the modern rail also opens inline under Libraries
        let sub_max = crate::ui::theme::sidebar::EXPANDED_W - 2.0 * (crate::ui::theme::sidebar::SUB_ROW_PAD_X + crate::ui::theme::sidebar::SUB_ROW_ICON_LEAD)
            - crate::ui::theme::sidebar::SUB_ROW_ICON_W;
        self.rows = self.libraries.iter().map(|lib| {
            let (icon, icon_on) = lib.marks();
            let wide = text_at(&lib.title, widgets::RAIL_SUB_TEXT, sub_max, true, measure).0;
            entry(icon, icon_on, &lib.title, widgets::RAIL_ROW_TEXT_MAX, false, wide, measure)
        }).collect();
        self.discover_shown = self.discover;
        self.shape_shown = self.shape;
        let mut ordered: Vec<&Item> = if self.order.is_empty() { ITEMS.iter().filter(|item| item.dest != Dest::Discover).collect() }
            else { self.order.iter().filter_map(|dest| ITEMS.iter().find(|item| item.dest == *dest)).collect() };
        // Discover is not one of Sidebar Order's items: it sits under Home while Seerr is connected
        if self.discover {
            let at = ordered.iter().position(|item| item.dest == Dest::Home).map_or(0, |home| home + 1);
            ordered.insert(at, ITEMS.iter().find(|item| item.dest == Dest::Discover).expect("Discover is one of the items"));
        }
        let visible = ordered.into_iter().filter(|item| item.dest != Dest::Libraries || !self.libraries.is_empty());
        self.dests.clear();
        self.items.clear();
        self.extras.header = None;
        let classic = self.shape.layout == widgets::RailLayout::Classic;
        for item in visible {
            if item.dest == Dest::Libraries && self.shape.column_libraries {
                // sidebar-features slice: each library in Libraries' place, its own item
                if self.shape.header {
                    let caps = nj_platform::i18n::msg::home_my_media().to_uppercase();
                    self.extras.header = Some((self.items.len(), std::ffi::CString::new(caps).unwrap_or_default()));
                }
                for lib in &self.libraries {
                    let (icon, icon_on) = lib.marks();
                    self.dests.push((None, lib.key));
                    self.items.push(entry(icon, icon_on, &lib.title, widgets::RAIL_LABEL_TEXT_MAX, true, wide_text(&lib.title, measure), measure));
                }
                continue;
            }
            if item.dest == Dest::Libraries && classic {
                continue; // the classic rail has no Libraries item: its list shows while it is open
            }
            let label = (item.label)();
            self.dests.push((Some(item.dest), STRIP_BASE + item.id));
            self.items.push(entry(item.icon, item.icon_on, label, widgets::RAIL_LABEL_TEXT_MAX, true, wide_text(label, measure), measure));
        }
    }

    fn intern(&mut self, identity: &LibrarySectionIdentity) -> u32 {
        if let Some((_, id)) = self.interned.iter().find(|(known, _)| known == identity) {
            return STRIP_BASE + *id;
        }
        let id = LIBRARY_ID_BASE + self.interned.len() as u32;
        self.interned.push((identity.clone(), id));
        STRIP_BASE + id
    }

    /// What a rail key is, while it is published.
    pub(crate) fn control(&self, elem: u32) -> Option<Control> {
        if elem == ACCOUNT_KEY { return Some(Control::Account); }
        // sidebar-features slice: the logo acts as the item it stands for
        if elem == LOGO_KEY { return self.extras.logo.as_ref().map(|(dest, ..)| Control::Item(*dest)); }
        if elem == BACK_KEY { return self.extras.back.is_some().then_some(Control::Back); }
        self.dests.iter().find_map(|(dest, key)| (*key == elem).then_some(*dest).flatten()).map(Control::Item)
            .or_else(|| self.libraries.iter().find(|lib| lib.key == elem).map(|lib| Control::Library(lib.identity.clone())))
    }

    /// The key of the popover row for `section`.
    pub(crate) fn library_key(&self, section: &LibrarySectionIdentity) -> Option<u32> {
        self.libraries.iter().find(|lib| lib.identity == *section).map(|lib| lib.key)
    }

    /// The `n`th library in the server's view order (the dev `library=<n>` trigger).
    pub(crate) fn library_at(&self, n: usize) -> Option<LibrarySectionIdentity> {
        self.libraries.get(n).map(|lib| lib.identity.clone())
    }

    /// The column slot of a destination, if it is on the rail.
    pub(crate) fn slot_of(&self, dest: Dest) -> Option<usize> {
        self.dests.iter().position(|(d, _)| *d == Some(dest))
    }

    /// sidebar-features slice: the column slot of a library standing in the column.
    pub(crate) fn slot_of_library(&self, section: &LibrarySectionIdentity) -> Option<usize> {
        let key = self.library_key(section)?;
        self.dests.iter().position(|(d, k)| d.is_none() && *k == key)
    }

    /// The key at column slot `slot` (the avatar's past the items).
    pub(crate) fn key_of_slot(&self, slot: usize) -> Option<u32> {
        if slot == self.items.len() { return Some(ACCOUNT_KEY); }
        self.dests.get(slot).map(|(_, key)| *key)
    }

    /// The item the logo stands for, while it is a control.
    pub(crate) fn logo_stands_for(&self) -> Option<Dest> {
        self.extras.logo.as_ref().map(|(dest, ..)| *dest)
    }

    /// Where the remote is on the rail, from the engine's focus.
    pub(crate) fn focus(&self, focus: Option<FocusKey<u32>>) -> RailFocus {
        let Some(elem) = focus.map(|focus| focus.elem) else { return RailFocus::default() };
        let slot = if elem == ACCOUNT_KEY { Some(self.items.len()) } else { self.dests.iter().position(|(_, key)| *key == elem) };
        RailFocus {
            slot,
            row: slot.is_none().then(|| self.libraries.iter().position(|lib| lib.key == elem)).flatten(),
            logo: elem == LOGO_KEY && self.extras.logo.is_some(),
            back: elem == BACK_KEY && self.extras.back.is_some(),
        }
    }

    /// Slots in the column, the avatar included.
    pub(crate) fn slots(&self) -> usize {
        self.items.len() + 1
    }

    pub(crate) fn rows(&self) -> usize {
        self.rows.len()
    }

    /// The column's geometry with the popover (or the modern rows) `open`.
    pub(crate) fn column(&self, open: bool) -> widgets::RailColumn {
        let inline = (open && self.inline()).then(|| self.slot_of(Dest::Libraries).map(|o| (o, self.libraries.len()))).flatten();
        widgets::RailColumn::new(self.look, self.items.len(), widgets::RailParts {
            back: self.extras.back.is_some(),
            header: self.extras.header.as_ref().map(|(n, _)| *n),
            inline,
            focus: self.extras.spot,
        })
    }

    /// Publish the rail's members: the logo and back controls, the column (the modern rows open
    /// inline under Libraries), the avatar, then (while `open`) the popover's rows.
    /// While the sidebar is open each control's pointer box spans the sidebar, its name included;
    /// its focus target stays the 100 wide slot.
    pub(crate) fn members(&self, open: bool, out: &mut Vec<StripMember<u32>>) {
        out.clear();
        let col = self.column(open);
        let member = |key: u32, r: crate::ui::Rect| {
            let drawn = if self.extras.open { crate::ui::Rect { w: crate::ui::theme::sidebar::EXPANDED_W - r.x, ..r } } else { r };
            StripMember { drawn, ..StripMember::new(key, r) }
        };
        if self.extras.logo.is_some() {
            out.push(member(LOGO_KEY, col.logo_slot()));
        }
        if self.extras.back.is_some() {
            out.push(member(BACK_KEY, col.back_slot()));
        }
        let opener = self.slot_of(Dest::Libraries);
        let inline = open && self.inline();
        for (i, (_, key)) in self.dests.iter().enumerate() {
            let r = col.item(i);
            // an item scrolled out of an overflowing column's band is not drawn: nothing to point at
            let clip = if col.shows(r) { crate::ui::Rect::FULL } else { crate::ui::Rect::default() };
            out.push(StripMember { clip, ..member(*key, r) });
            if inline && opener == Some(i) {
                out.extend(self.libraries.iter().enumerate().map(|(j, lib)| StripMember::new(lib.key, col.row(j))));
            }
        }
        out.push(member(ACCOUNT_KEY, widgets::RAIL_AVATAR));
        let Some(opener) = opener.filter(|_| open && !inline) else { return };
        let popover = widgets::rail_popover_rect(col.item(opener), self.libraries.len());
        out.extend(self.libraries.iter().enumerate()
            .map(|(j, lib)| StripMember::new(lib.key, widgets::rail_row_rect(popover, j)).in_popover()));
    }

    fn avatar(&self) -> AvatarRead<'_> {
        // The avatar is drawn against the BROWSED server, which is read where the chrome is
        // published: the library does not ask which server is current.
        AvatarRead { src: crate::catalog::current_server().raw(), thumb: &self.thumb,
            name: &self.name, name_w: self.name_w, wide: &self.name_wide }
    }

    /// The rail as paint reads it. `active` is the current page's slot; `open` whether the
    /// popover is up; `library` the section on screen.
    pub(crate) fn rail(&self, active: Option<usize>, open: bool, library: Option<&LibrarySectionIdentity>) -> RailRead<'_> {
        let x = &self.extras;
        RailRead {
            items: &self.items,
            active,
            avatar: self.avatar(),
            rows: if open { &self.rows } else { &[] },
            row_active: library.and_then(|section| self.libraries.iter().position(|lib| lib.identity == *section)),
            opener: self.slot_of(Dest::Libraries).unwrap_or(0),
            look: self.look,
            extra: widgets::RailExtra {
                logo: x.logo.as_ref().map(|(_, text, w)| (text.as_c_str(), *w)),
                logo_active: false,
                back: x.back.as_ref().map(|(text, w)| (text.as_c_str(), *w)),
                header: x.header.as_ref().map(|(n, caps)| (*n, caps.as_c_str())),
                inline: self.inline(),
                brand: (!x.brand.is_empty()).then_some(x.brand.as_c_str()),
                focus: x.spot,
            },
        }
    }

    pub(crate) fn read(&self, avatar_focus: f32) -> ChromeRead<'_> {
        ChromeRead { avatar: self.avatar(), avatar_focus, look: self.look, rail: None }
    }

    /// Advance the clock to `unix_s` in `format`, reading the local time only when the minute or
    /// the format turns. Empty while the format hides the clock. Answers whether the text changed,
    /// so the caller can ask for the one present it needs.
    pub(crate) fn tick_clock(&mut self, unix_s: i64, format: crate::catalog::session::TimeFormat,
        local_minute: impl FnOnce(i64) -> Option<u32>) -> bool {
        let minute = unix_s.div_euclid(60);
        if self.clock_minute == Some((minute, format)) { return false; }
        self.clock_minute = Some((minute, format));
        let text = local_minute(unix_s).and_then(|m| format.clock(m)).unwrap_or_default();
        let text = std::ffi::CString::new(text).unwrap_or_default();
        let changed = text != self.clock;
        self.clock = text;
        changed
    }

    pub(crate) fn clock(&self) -> &std::ffi::CStr {
        &self.clock
    }

    #[cfg(test)]
    pub(crate) fn seed_for_test(&mut self, name: &str, measure: &dyn Measure) {
        self.profile_generation = Some(1);
        self.thumb.clear();
        (self.name, self.name_w) = rail_text(name, widgets::RAIL_LABEL_TEXT_MAX, true, measure);
        self.name_wide = wide_text(name, measure);
    }
}

/// Unix seconds, from the C library.
pub(crate) fn unix_now() -> i64 {
    // SAFETY: `time` with a null pointer only returns the value.
    unsafe { libc::time(std::ptr::null_mut()) as i64 }
}

/// The local minute of the day at `unix_s` (the television's own time zone).
pub(crate) fn local_minute(unix_s: i64) -> Option<u32> {
    let t = unix_s as libc::time_t;
    // SAFETY: `localtime_r` writes only through the two pointers passed, both locals here.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let ok = !unsafe { libc::localtime_r(&t, &mut tm) }.is_null();
    ok.then(|| (tm.tm_hour * 60 + tm.tm_min) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stores::browse::{DirectorySnapshot, SectionView, SrcRow};
    use nj_machine::machine::EntryId;

    fn directory(sections: &[(u16, i64, SecKind, &str)]) -> DirectorySnapshot {
        DirectorySnapshot::fixture(7, 0, sections.iter().enumerate().map(|(i, &(sid, key, kind, title))| SectionView {
            sid: Some(crate::catalog::ServerId::from_raw(sid)),
            key,
            kind,
            row: SrcRow { section: i, title: title.into(), pinned: true, ..Default::default() },
        }).collect())
    }

    fn snapshot(directory: &DirectorySnapshot) -> ChromeSnapshot {
        let mut snapshot = ChromeSnapshot {
            profile_generation: Some(crate::catalog::session::current_gen()), ..Default::default()
        };
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        snapshot
    }

    fn section(sid: u16, key: i64) -> LibrarySectionIdentity {
        LibrarySectionIdentity { sid: crate::catalog::ServerId::from_raw(sid), key }
    }

    #[test]
    fn session_refresh_rebuilds_the_avatar_without_a_profile_switch() {
        let _serial = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("chrome-session-refresh");
        let mut snapshot = ChromeSnapshot::default();
        let directory = directory(&[]);
        crate::catalog::session::install_transient_for_test(true);
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        assert_eq!(snapshot.name.to_str().unwrap(), "Sign in");
        crate::catalog::session::save(&crate::catalog::session::Session {
            client_id: "synthetic-client".into(), account_token: "synthetic-token".into(),
            home_users: vec![crate::catalog::session::HomeUserRef {
                title: "Synthetic owner".into(), admin: true, ..Default::default()
            }], ..Default::default()
        });
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        assert_eq!(snapshot.name.to_str().unwrap(), "Synthetic owner");
    }

    /// The column in Litefin's order, keyed by identity: Home, Favorites, Search, Random,
    /// Libraries, Settings, then the avatar, each mapping back to what it does; six items start
    /// the block at y=328 (`docs/litefin-look.md` 3).
    #[test]
    fn the_rail_publishes_its_items_by_identity_in_litefins_order() {
        let directory = directory(&[(0, 1, SecKind::Movie, "Filmy"), (0, 2, SecKind::Show, "Seriale")]);
        let snapshot = snapshot(&directory);
        let mut members = Vec::new();
        snapshot.members(false, &mut members);
        let keys: Vec<_> = members.iter().map(|m| m.elem).collect();
        let order = [Dest::Home, Dest::Favorites, Dest::Search, Dest::Random, Dest::Libraries, Dest::Settings];
        assert_eq!(keys, order.iter().map(|d| item_key(*d)).chain([ACCOUNT_KEY]).collect::<Vec<_>>());
        for (key, want) in order.iter().map(|d| (item_key(*d), Control::Item(*d))).chain([(ACCOUNT_KEY, Control::Account)]) {
            assert_eq!(snapshot.control(key), Some(want));
        }
        assert_eq!(members[0].target.y, 328.0, "six items centred between y=120 and y=968");
        assert!(members.iter().all(|m| m.group == crate::ui::containers::tabs::STRIP));
        assert_eq!(members.last().unwrap().target, widgets::RAIL_AVATAR);
        assert_eq!(snapshot.focus(Some(FocusKey { entry: EntryId(1), elem: ACCOUNT_KEY })).slot, Some(6));
        assert_eq!(snapshot.focus(Some(FocusKey { entry: EntryId(1), elem: 3 })), RailFocus::default());
    }

    /// The popover lists every library in view order, and a library's key is its own: a library
    /// that leaves takes its key with it and every other row keeps the key it had.
    #[test]
    fn library_rows_keep_their_keys_when_a_library_leaves() {
        let mut snapshot = snapshot(&directory(&[(0, 1, SecKind::Movie, "Filmy"), (0, 2, SecKind::Show, "Seriale"),
            (1, 7, SecKind::Movie, "Dokumenty")]));
        let before: Vec<_> = (0..3).map(|n| snapshot.library_key(&snapshot.library_at(n).unwrap()).unwrap()).collect();
        let mut members = Vec::new();
        snapshot.members(true, &mut members);
        let rows: Vec<_> = members.iter().filter(|m| m.group == crate::ui::containers::tabs::POPOVER).map(|m| m.elem).collect();
        assert_eq!(rows, before, "the popover lists the libraries in view order");
        assert_eq!(snapshot.control(before[1]), Some(Control::Library(section(0, 2))));
        let shrunk = directory(&[(0, 1, SecKind::Movie, "Filmy"), (1, 7, SecKind::Movie, "Dokumenty")]);
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, shrunk.view());
        assert_eq!(snapshot.library_key(&section(0, 1)), Some(before[0]));
        assert_eq!(snapshot.library_key(&section(1, 7)), Some(before[2]), "no renumbering");
        assert_eq!(snapshot.control(before[1]), None, "a removed library's key names nothing");
        assert_eq!(snapshot.library_at(1), Some(section(1, 7)));
        let back = directory(&[(0, 1, SecKind::Movie, "Filmy"), (0, 2, SecKind::Show, "Seriale"), (1, 7, SecKind::Movie, "Dokumenty")]);
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, back.view());
        assert_eq!(snapshot.library_key(&section(0, 2)), Some(before[1]), "a returning library gets its own key back");
    }

    /// Discover is on the rail, under Home, only while Seerr is connected; the other items keep
    /// their keys either way and the block re-centres.
    #[test]
    fn discover_is_on_the_rail_under_home_only_while_seerr_is_connected() {
        let directory = directory(&[(0, 1, SecKind::Movie, "Filmy")]);
        let mut snapshot = snapshot(&directory);
        let keys = |s: &ChromeSnapshot| { let mut m = Vec::new(); s.members(false, &mut m); m.iter().map(|m| m.elem).collect::<Vec<_>>() };
        let without = keys(&snapshot);
        assert_eq!(snapshot.slot_of(Dest::Discover), None, "not connected: the rail is as before");
        assert_eq!(without.len(), 7);
        snapshot.discover = true;
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        let with = keys(&snapshot);
        assert_eq!(with[1], item_key(Dest::Discover), "Litefin's place: under Home");
        assert_eq!(snapshot.control(item_key(Dest::Discover)), Some(Control::Item(Dest::Discover)));
        assert_eq!([&with[..1], &with[2..]].concat(), without, "nothing else renumbers");
        let mut members = Vec::new();
        snapshot.members(false, &mut members);
        assert_eq!(members[0].target, widgets::rail_item_rect(0, 7), "seven items re-centre the block");
        snapshot.discover = false;
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        assert_eq!(keys(&snapshot), without, "and it leaves again");
        assert_eq!(snapshot.control(item_key(Dest::Discover)), None);
    }

    /// Libraries leaves the rail while the server has none to list, and the block re-centres.
    #[test]
    fn libraries_is_on_the_rail_only_while_there_is_a_library() {
        let snapshot = snapshot(&directory(&[]));
        assert_eq!(snapshot.slot_of(Dest::Libraries), None);
        assert_eq!(snapshot.slots(), 6);
        let mut members = Vec::new();
        snapshot.members(true, &mut members);
        assert!(members.iter().all(|m| m.group == crate::ui::containers::tabs::STRIP), "no popover without a library");
        assert_eq!(members[0].target, widgets::rail_item_rect(0, 5));
    }

    /// Sidebar Order (look-settings slice): the column lists its items in that order and leaves the
    /// hidden ones out, re-centred on what it keeps, each key still its destination's; the default
    /// order is the one every build drew.
    #[test]
    fn sidebar_order_moves_and_hides_rail_items() {
        use crate::catalog::session::{RailItem, UiPrefs};
        let directory = directory(&[(0, 1, SecKind::Movie, "Filmy")]);
        let mut snapshot = snapshot(&directory);
        let default = [Dest::Home, Dest::Favorites, Dest::Search, Dest::Random, Dest::Libraries, Dest::Settings];
        assert_eq!(rail_order(&UiPrefs::default()), default);
        let mut prefs = UiPrefs::default();
        prefs.sidebar_order.choose(RailItem::Settings, 0);
        prefs.sidebar_order.choose(RailItem::Random, 6);
        prefs.sidebar_order.choose(RailItem::Favorites, 6);
        snapshot.set_order(rail_order(&prefs));
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        let mut members = Vec::new();
        snapshot.members(false, &mut members);
        let order = [Dest::Settings, Dest::Search, Dest::Libraries, Dest::Home];
        assert_eq!(members.iter().map(|m| m.elem).collect::<Vec<_>>(),
            order.iter().map(|d| item_key(*d)).chain([ACCOUNT_KEY]).collect::<Vec<_>>());
        for (i, m) in members.iter().take(4).enumerate() {
            assert_eq!(m.target, widgets::rail_item_rect(i, 4), "four items re-centre in the band");
        }
        assert_eq!(snapshot.control(item_key(Dest::Settings)), Some(Control::Item(Dest::Settings)));
        assert_eq!(snapshot.control(item_key(Dest::Random)), None, "a hidden item is not on the rail");
        assert_eq!(snapshot.slot_of(Dest::Libraries), Some(2), "the popover hangs from Libraries where it now stands");
        // Discover is not one of Sidebar Order's items: connected, it sits under Home wherever Home is
        snapshot.discover = true;
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        snapshot.members(false, &mut members);
        let order = [Dest::Settings, Dest::Search, Dest::Libraries, Dest::Home, Dest::Discover];
        assert_eq!(members.iter().map(|m| m.elem).collect::<Vec<_>>(),
            order.iter().map(|d| item_key(*d)).chain([ACCOUNT_KEY]).collect::<Vec<_>>());
        snapshot.discover = false;
        snapshot.set_order(rail_order(&UiPrefs::default()));
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        snapshot.members(false, &mut members);
        assert_eq!(members.iter().map(|m| m.elem).collect::<Vec<_>>(),
            default.iter().map(|d| item_key(*d)).chain([ACCOUNT_KEY]).collect::<Vec<_>>(), "back to Litefin's order");
    }

    /// Initial Sidebar Focus names its destination; the current page's item is the default.
    #[test]
    fn initial_sidebar_focus_names_a_destination() {
        use crate::catalog::session::{SidebarFocus, UiPrefs};
        assert_eq!(entry_dest(&UiPrefs::default()), None);
        let named = |f| entry_dest(&UiPrefs { sidebar_focus: f, ..Default::default() });
        assert_eq!(SidebarFocus::LADDER.map(named), [None, Some(Dest::Home), Some(Dest::Favorites), Some(Dest::Search),
            Some(Dest::Random), Some(Dest::Settings)]);
    }

    /// browse-look slice: each Sidebar setting picks its own look of the rail, the defaults are
    /// today's, and the focus targets follow Sidebar Items Alignment to where the draw puts the
    /// items (`rail_item_rect_in`, which `RailRender::draw` lays them on).
    #[test]
    fn the_sidebar_settings_reach_the_drawn_and_focused_rail() {
        use crate::catalog::session::ui_prefs::{SidebarAlign, SidebarCollapsed, SidebarSelected, SidebarUnselected};
        use crate::catalog::session::UiPrefs;
        use widgets::{RailAlign, RailIdleInk, RailInk, RailLook, RailPlate};
        assert_eq!(rail_look(&UiPrefs::default()), RailLook::default());
        let d = RailLook::default();
        let look = |p: UiPrefs| rail_look(&p);
        assert_eq!(SidebarAlign::LADDER.map(|sidebar_align| look(UiPrefs { sidebar_align, ..Default::default() })),
            [RailAlign::Top, RailAlign::Center, RailAlign::Bottom].map(|align| RailLook { align, ..d }));
        assert_eq!(SidebarSelected::LADDER.map(|sidebar_selected| look(UiPrefs { sidebar_selected, ..Default::default() })),
            [RailInk::White, RailInk::Accent, RailInk::Grey, RailInk::Black].map(|selected| RailLook { selected, ..d }));
        assert_eq!(SidebarUnselected::LADDER.map(|sidebar_unselected| look(UiPrefs { sidebar_unselected, ..Default::default() })),
            [RailIdleInk::Grey, RailIdleInk::White, RailIdleInk::Black, RailIdleInk::Accent].map(|idle| RailLook { idle, ..d }));
        assert_eq!(SidebarCollapsed::LADDER.map(|sidebar_collapsed| look(UiPrefs { sidebar_collapsed, ..Default::default() })),
            [RailPlate::Theme, RailPlate::Black, RailPlate::Semi, RailPlate::TintedSemi, RailPlate::Transparent]
                .map(|plate| RailLook { plate, ..d }));
        assert_eq!(look(UiPrefs { sidebar_icon_shadows: true, ..Default::default() }), RailLook { shadows: true, ..d });
        // the snapshot hands the look to the draw and lays the focus targets by its alignment
        let directory = directory(&[(0, 1, SecKind::Movie, "Filmy")]);
        let mut snapshot = snapshot(&directory);
        let mut members = Vec::new();
        for align in [RailAlign::Top, RailAlign::Center, RailAlign::Bottom] {
            let look = RailLook { align, selected: RailInk::Accent, ..d };
            snapshot.set_look(look);
            assert_eq!(snapshot.rail(Some(0), false, None).look, look);
            assert_eq!(snapshot.read(0.0).look, look, "the lifted avatar wears it too");
            snapshot.members(true, &mut members);
            let n = snapshot.slots() - 1;
            for (i, m) in members.iter().take(n).enumerate() {
                assert_eq!(m.target, widgets::rail_item_rect_in(i, n, align), "{align:?} item {i}");
            }
            let opener = snapshot.slot_of(Dest::Libraries).unwrap();
            let popover = widgets::rail_popover_rect(widgets::rail_item_rect_in(opener, n, align), 1);
            let row = members.iter().find(|m| m.group == crate::ui::containers::tabs::POPOVER).unwrap();
            assert_eq!(row.target, widgets::rail_row_rect(popover, 0), "{align:?}: the popover hangs from where Libraries is drawn");
        }
    }

    #[test]
    fn the_clock_reads_the_local_time_once_a_minute() {
        use crate::catalog::session::TimeFormat::H24;
        let mut snapshot = ChromeSnapshot::default();
        let mut reads = 0;
        assert!(snapshot.tick_clock(600, H24, |_| { reads += 1; Some(9 * 60 + 5) }));
        assert_eq!(snapshot.clock().to_str().unwrap(), "09:05");
        assert!(!snapshot.tick_clock(659, H24, |_| { reads += 1; Some(9 * 60 + 5) }), "the same minute is silent");
        assert!(snapshot.tick_clock(660, H24, |_| { reads += 1; Some(9 * 60 + 6) }));
        assert_eq!(snapshot.clock().to_str().unwrap(), "09:06");
        assert_eq!(reads, 2, "the local time is read only when the minute turns");
        assert!(snapshot.tick_clock(86_400, H24, |_| Some(0)));
        assert_eq!(snapshot.clock().to_str().unwrap(), "00:00", "24 h, zero padded");
    }

    /// The time format turns the rail clock at once, within the same minute: 12-hour reads
    /// `1:06 PM`, and Hide leaves no text to draw.
    #[test]
    fn the_rail_clock_follows_the_time_format() {
        use crate::catalog::session::TimeFormat;
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let mut snapshot = ChromeSnapshot::default();
        let at = |_| Some(13 * 60 + 6);
        assert!(snapshot.tick_clock(600, TimeFormat::H24, at));
        assert_eq!(snapshot.clock().to_str().unwrap(), "13:06");
        assert!(snapshot.tick_clock(600, TimeFormat::H12, at), "a format change is a change in the same minute");
        assert_eq!(snapshot.clock().to_str().unwrap(), "1:06 PM");
        assert!(snapshot.tick_clock(600, TimeFormat::None, at));
        assert_eq!(snapshot.clock().to_bytes(), b"", "hidden: nothing to draw");
        assert!(!snapshot.tick_clock(610, TimeFormat::None, at), "and it stays quiet");
    }

    /// display-misc slice: the rail clock reads the Time Source's instant (`UiPrefs::clock_unix`):
    /// the TV's own clock, the server's 90 minutes ahead, then in UTC+05:30 in place of the TV's
    /// UTC+01:00; the OSD clock moves by the server's lead too (`player_hud::local_seconds`).
    #[test]
    fn the_rail_and_osd_clocks_follow_the_time_source() {
        use crate::catalog::session::ui_prefs::{TimeSource, TimezoneOffset};
        use crate::catalog::session::{TimeFormat, UiPrefs};
        let _serial = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("time-source-clocks");
        let zone = 3600;
        let tv = |u: i64| Some(((u + zone).rem_euclid(86_400) / 60) as u32);
        let mut prefs = UiPrefs::default();
        let mut rail = ChromeSnapshot::default();
        let mut show = |prefs: &UiPrefs| {
            rail.tick_clock(prefs.clock_unix(9 * 3600, Some(5400), zone), TimeFormat::H24, tv);
            rail.clock().to_str().unwrap().to_owned()
        };
        assert_eq!(show(&prefs), "10:00", "the TV's clock, whatever the server says");
        prefs.time_source = TimeSource::Server;
        assert_eq!(show(&prefs), "11:30", "the server's, in the TV's zone");
        prefs.timezone_offset = TimezoneOffset(Some(330));
        assert_eq!(show(&prefs), "16:00", "the server's, in the picked zone");
        // the OSD clock: the server source with a measured lead of an hour
        crate::jf::server_time::set_for_test(Some(3_600_000));
        let own = crate::appkit::player_hud::local_seconds().expect("a local time");
        assert!(crate::catalog::session::ui_prefs::save(|p| p.time_source = TimeSource::Server));
        let server = crate::appkit::player_hud::local_seconds().expect("a local time");
        crate::jf::server_time::set_for_test(None);
        let lead = (i64::from(server) - i64::from(own)).rem_euclid(86_400);
        assert!((3599..=3601).contains(&lead), "an hour ahead: {lead}");
    }

    #[test]
    fn the_wall_clock_answers_a_minute_of_the_day() {
        assert!(unix_now() > 1_700_000_000, "the C library's clock is the real one");
        assert!(local_minute(unix_now()).is_some_and(|minute| minute < 24 * 60));
    }

    #[test]
    fn chrome_production_reads_only_its_retained_directory() {
        let src = include_str!("chrome.rs");
        let production = src.split("#[cfg(test)]").next().unwrap();
        assert!(!production.contains("crate::browse::"),
            "Chrome must read only its retained Browse directory");
    }

    // ---- sidebar-features slice

    fn keys(snapshot: &ChromeSnapshot, open: bool) -> Vec<(u32, nj_machine::machine::GroupId)> {
        let mut members = Vec::new();
        snapshot.members(open, &mut members);
        members.iter().map(|m| (m.elem, m.group)).collect()
    }

    /// The defaults are today's rail: no logo or back control, the Libraries item and its popover,
    /// whatever the snapshot is told about controls it does not carry.
    #[test]
    fn the_sidebar_features_defaults_are_todays_rail() {
        use crate::catalog::session::UiPrefs;
        let directory = directory(&[(0, 1, SecKind::Movie, "Filmy"), (0, 2, SecKind::Show, "Seriale")]);
        let mut snapshot = snapshot(&directory);
        let before = keys(&snapshot, true);
        let prefs = UiPrefs::default();
        snapshot.set_look(rail_look(&prefs));
        snapshot.set_controls(logo_dest(&prefs), false, false, prefs.collapsed_library_icons, &crate::ui::fixture::FixtureMeasure);
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        assert_eq!(keys(&snapshot, true), before);
        assert_eq!(rail_look(&prefs), widgets::RailLook::default());
        assert!(!snapshot.inline());
        assert_eq!(snapshot.control(LOGO_KEY), None);
        assert_eq!(snapshot.control(BACK_KEY), None);
        // the open sidebar is never asked of the default layout, but even told so it stays itself
        snapshot.set_controls(None, false, true, false, &crate::ui::fixture::FixtureMeasure);
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        assert_eq!(keys(&snapshot, true), before);
    }

    /// **Show Collapsed Library Icons**: each library is its own column item in Libraries' place,
    /// keyed by its own interned key and opening its library, in place of the popover; off is
    /// today's popover.
    #[test]
    fn collapsed_library_icons_put_each_library_on_the_rail() {
        use crate::ui::containers::tabs::{POPOVER, STRIP};
        let directory = directory(&[(0, 1, SecKind::Movie, "Filmy"), (0, 2, SecKind::Show, "Seriale")]);
        let mut snapshot = snapshot(&directory);
        let libs = [snapshot.library_key(&section(0, 1)).unwrap(), snapshot.library_key(&section(0, 2)).unwrap()];
        snapshot.set_controls(None, false, false, true, &crate::ui::fixture::FixtureMeasure);
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        let col: Vec<u32> = keys(&snapshot, true).into_iter().map(|(k, g)| { assert_eq!(g, STRIP, "no popover"); k }).collect();
        let order = [item_key(Dest::Home), item_key(Dest::Favorites), item_key(Dest::Search), item_key(Dest::Random), libs[0], libs[1],
            item_key(Dest::Settings), ACCOUNT_KEY];
        assert_eq!(col, order, "the libraries stand where Libraries stood, UP and DOWN walking through them");
        assert_eq!(snapshot.slot_of(Dest::Libraries), None);
        assert_eq!(snapshot.control(libs[1]), Some(Control::Library(section(0, 2))));
        assert_eq!(snapshot.slot_of_library(&section(0, 2)), Some(5));
        assert_eq!(snapshot.focus(Some(FocusKey { entry: EntryId(1), elem: libs[0] })).slot, Some(4));
        let mut members = Vec::new();
        snapshot.members(false, &mut members);
        assert_eq!(members[4].target, widgets::rail_item_rect(4, 7), "seven items re-centre the block");
        assert_eq!(snapshot.rail(None, false, None).items[4].icon, Icon::LibraryMovies, "its own icon");
        // off again: the Libraries item and its popover
        snapshot.set_controls(None, false, false, false, &crate::ui::fixture::FixtureMeasure);
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        assert!(keys(&snapshot, true).iter().any(|(_, g)| *g == POPOVER));
        assert!(snapshot.slot_of(Dest::Libraries).is_some());
    }

    /// **The classic rail lists the libraries while it is open**, under its My Media header unless
    /// Hide Sidebar Library Header leaves it out; shut, it carries no Libraries item and no list
    /// (unless the library icons are on).
    #[test]
    fn the_classic_rail_lists_its_libraries_under_my_media_while_open() {
        use crate::catalog::session::ui_prefs::SidebarLayout;
        use crate::catalog::session::UiPrefs;
        let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let directory = directory(&[(0, 1, SecKind::Movie, "Filmy"), (0, 2, SecKind::Show, "Seriale")]);
        let mut snapshot = snapshot(&directory);
        let libs = [snapshot.library_key(&section(0, 1)).unwrap(), snapshot.library_key(&section(0, 2)).unwrap()];
        for hide in [false, true] {
            let prefs = UiPrefs { sidebar_layout: SidebarLayout::Classic, hide_sidebar_library_header: hide, ..Default::default() };
            snapshot.set_look(rail_look(&prefs));
            snapshot.set_controls(None, false, false, false, &crate::ui::fixture::FixtureMeasure);
            snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
            let shut: Vec<u32> = keys(&snapshot, false).into_iter().map(|(k, _)| k).collect();
            assert_eq!(shut, [item_key(Dest::Home), item_key(Dest::Favorites), item_key(Dest::Search), item_key(Dest::Random),
                item_key(Dest::Settings), ACCOUNT_KEY], "shut: no Libraries item, no list");
            snapshot.set_controls(None, false, true, false, &crate::ui::fixture::FixtureMeasure);
            snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
            let open: Vec<u32> = keys(&snapshot, false).into_iter().map(|(k, _)| k).collect();
            assert_eq!(open, [item_key(Dest::Home), item_key(Dest::Favorites), item_key(Dest::Search), item_key(Dest::Random),
                libs[0], libs[1], item_key(Dest::Settings), ACCOUNT_KEY], "open: the list in Libraries' place");
            let read = snapshot.rail(None, false, None);
            assert_eq!(read.extra.header.map(|(n, caps)| (n, caps.to_str().unwrap().to_owned())),
                (!hide).then(|| (4, "MY MEDIA".to_owned())), "hide={hide}");
            let col = snapshot.column(false);
            let mut members = Vec::new();
            snapshot.members(false, &mut members);
            assert_eq!(members[4].target, col.item(4));
            if !hide {
                assert_eq!(col.item(4).y - col.item(3).y, 72.0 + crate::ui::theme::sidebar::HEADER_LIST_H, "the header over them");
            }
        }
    }

    /// **The modern rail opens Libraries inline**: its rows are column members under it, walked by
    /// UP and DOWN, the items after them moved down; shut, the column is the Libraries item alone.
    #[test]
    fn the_modern_rail_opens_its_libraries_inline() {
        use crate::catalog::session::ui_prefs::SidebarLayout;
        use crate::catalog::session::UiPrefs;
        use crate::ui::containers::tabs::STRIP;
        let directory = directory(&[(0, 1, SecKind::Movie, "Filmy"), (0, 2, SecKind::Show, "Seriale")]);
        let mut snapshot = snapshot(&directory);
        let libs = [snapshot.library_key(&section(0, 1)).unwrap(), snapshot.library_key(&section(0, 2)).unwrap()];
        snapshot.set_look(rail_look(&UiPrefs { sidebar_layout: SidebarLayout::Modern, ..Default::default() }));
        snapshot.set_controls(None, false, true, false, &crate::ui::fixture::FixtureMeasure);
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        assert!(snapshot.inline());
        let open = keys(&snapshot, true);
        assert!(open.iter().all(|(_, g)| *g == STRIP), "inline, not a popover");
        let open: Vec<u32> = open.into_iter().map(|(k, _)| k).collect();
        assert_eq!(open, [item_key(Dest::Home), item_key(Dest::Favorites), item_key(Dest::Search), item_key(Dest::Random),
            item_key(Dest::Libraries), libs[0], libs[1], item_key(Dest::Settings), ACCOUNT_KEY]);
        let mut members = Vec::new();
        snapshot.members(true, &mut members);
        let col = snapshot.column(true);
        assert_eq!((members[5].target, members[6].target), (col.row(0), col.row(1)));
        assert_eq!(members[7].target.y, members[4].target.y + 72.0 + 2.0 * crate::ui::theme::sidebar::SUB_ROW_H);
        assert_eq!(snapshot.focus(Some(FocusKey { entry: EntryId(1), elem: libs[1] })).row, Some(1));
        assert_eq!(keys(&snapshot, false).len(), 7, "shut: the Libraries item alone");
    }

    /// **The logo and back controls lead the column**, keyed apart from every item, the logo acting
    /// as the item it stands for, the back control as BACK; the items stand under them.
    #[test]
    fn the_logo_and_back_controls_lead_the_column() {
        let directory = directory(&[(0, 1, SecKind::Movie, "Filmy")]);
        let mut snapshot = snapshot(&directory);
        snapshot.set_controls(Some(Dest::Settings), true, false, false, &crate::ui::fixture::FixtureMeasure);
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        let mut members = Vec::new();
        snapshot.members(false, &mut members);
        assert_eq!((members[0].elem, members[1].elem), (LOGO_KEY, BACK_KEY));
        let col = snapshot.column(false);
        assert_eq!((members[0].target, members[1].target), (col.logo_slot(), col.back_slot()));
        assert_eq!(members[2].target, col.item(0), "the items under the back control");
        assert!(members[2].target.y > widgets::rail_item_rect(0, 6).y);
        assert_eq!(snapshot.control(LOGO_KEY), Some(Control::Item(Dest::Settings)));
        assert_eq!(snapshot.control(BACK_KEY), Some(Control::Back));
        let f = snapshot.focus(Some(FocusKey { entry: EntryId(1), elem: LOGO_KEY }));
        assert!(f.logo && !f.back && f.slot.is_none());
        assert_eq!(snapshot.key_of_slot(0), Some(item_key(Dest::Home)), "slot 0 is still the first item");
        assert_eq!(snapshot.key_of_slot(snapshot.slots() - 1), Some(ACCOUNT_KEY));
        let read = snapshot.rail(None, false, None);
        assert_eq!(read.extra.logo.map(|(t, _)| t.to_bytes().is_empty()), Some(false), "the logo's pill names Settings");
        assert!(read.extra.back.is_some());
        snapshot.set_controls(None, false, false, false, &crate::ui::fixture::FixtureMeasure);
        snapshot.members(false, &mut members);
        assert!(members.iter().all(|m| m.elem != LOGO_KEY && m.elem != BACK_KEY), "and both go");
        assert_eq!(snapshot.control(LOGO_KEY), None);
    }

    /// The rail look Sidebar Layout, Sidebar Mode, Expanded Sidebar Color, Litefin Logo, Sidebar
    /// Logo Color and Hide Sidebar Library Header pick, and the logo's item gone from Sidebar Order.
    #[test]
    fn the_sidebar_features_rows_pick_their_rail() {
        use crate::catalog::session::ui_prefs::{LogoSettings, SidebarExpanded, SidebarLayout, SidebarLogoColor, SidebarMode};
        use crate::catalog::session::UiPrefs;
        use widgets::{RailLayout, RailLogoInk, RailPlate};
        let l = |p: UiPrefs| rail_look(&p);
        assert_eq!(SidebarLayout::LADDER.map(|sidebar_layout| l(UiPrefs { sidebar_layout, ..Default::default() }).layout),
            [RailLayout::Classic, RailLayout::Modern, RailLayout::ModernCollapsed, RailLayout::FloatingButtons, RailLayout::FloatingIsland]);
        assert_eq!(SidebarExpanded::LADDER.map(|sidebar_expanded| l(UiPrefs { sidebar_expanded, ..Default::default() }).expanded_plate),
            [RailPlate::Theme, RailPlate::Black, RailPlate::Semi, RailPlate::TintedSemi, RailPlate::Transparent]);
        assert_eq!(SidebarLogoColor::LADDER.map(|sidebar_logo_color| l(UiPrefs { sidebar_logo_color, ..Default::default() }).logo),
            [RailLogoInk::Tile, RailLogoInk::Accent, RailLogoInk::White, RailLogoInk::Black]);
        assert_eq!(SidebarMode::LADDER.map(|sidebar_mode| l(UiPrefs { sidebar_mode, ..Default::default() }).fixed),
            [false, true, false, false]);
        assert!(l(UiPrefs { logo_settings: LogoSettings::Hidden, ..Default::default() }).logo_hidden);
        assert!(l(UiPrefs { hide_sidebar_library_header: true, ..Default::default() }).header_hidden);
        let order = |logo_settings, keep_sidebar_button| rail_order(&UiPrefs { logo_settings, keep_sidebar_button, ..Default::default() });
        assert!(!order(LogoSettings::Settings, false).contains(&Dest::Settings));
        assert!(order(LogoSettings::Settings, true).contains(&Dest::Settings));
        assert!(!order(LogoSettings::Home, false).contains(&Dest::Home));
        assert_eq!(order(LogoSettings::Hidden, false), order(LogoSettings::Visible, false), "a picture or nothing hides no item");
        assert_eq!(LogoSettings::LADDER.map(|logo_settings| logo_dest(&UiPrefs { logo_settings, ..Default::default() })),
            [None, Some(Dest::Settings), Some(Dest::Home), None]);
    }

    /// **An overflowing column points only at what it draws**: with the library icons on and more
    /// items than the band holds, focus near the foot scrolls the column, and the items scrolled
    /// out of the band (over the logo and back controls) take no pointer, so the logo is the one
    /// stop under the pointer there; the drawn items keep theirs.
    #[test]
    fn an_overflowing_columns_undrawn_items_take_no_pointer() {
        let sections: Vec<_> = (1..=10).map(|key| (0, key, SecKind::Movie, "Filmy")).collect();
        let directory = directory(&sections);
        let mut snapshot = snapshot(&directory);
        snapshot.set_controls(Some(Dest::Settings), true, false, true, &crate::ui::fixture::FixtureMeasure);
        snapshot.refresh(&crate::ui::fixture::FixtureMeasure, directory.view());
        let last = snapshot.library_key(&section(0, 10)).unwrap();
        snapshot.track(Some(FocusKey { entry: EntryId(1), elem: last }));
        let col = snapshot.column(false);
        assert!(col.overflows());
        let mut members = Vec::new();
        snapshot.members(false, &mut members);
        let visible = |m: &StripMember<u32>| { let v = m.drawn.intersect(m.clip); (v.w > 0.0 && v.h > 0.0).then_some(v) };
        let items: Vec<_> = members.iter().filter(|m| ![LOGO_KEY, BACK_KEY, ACCOUNT_KEY].contains(&m.elem)).collect();
        assert!(items.iter().any(|m| !col.shows(m.target)), "some item is scrolled out of the band");
        for &m in &items {
            assert_eq!(visible(m).is_some(), col.shows(m.target), "{:?}", m.target);
        }
        for control in [LOGO_KEY, BACK_KEY] {
            let at = members.iter().find(|m| m.elem == control).unwrap().target;
            let under: Vec<u32> = members.iter().filter(|&m| visible(m).is_some_and(|v| v.contains(at.cx(), at.cy()))).map(|m| m.elem).collect();
            assert_eq!(under, [control], "nothing undrawn over the control");
        }
    }

    #[test]
    fn shared_widgets_read_no_live_application_vocabulary() {
        let src = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/ui/widgets.rs"),
        ).expect("read widgets.rs");
        let live = src.lines().filter(|line| !line.trim_start().starts_with("//"))
            .collect::<Vec<_>>().join("\n");
        for forbidden in ["crate::browse::", "crate::catalog::session::", "crate::screens::"] {
            assert!(!live.contains(forbidden),
                "shared widgets must consume captured app projections, found {forbidden}");
        }
    }
}
