//! sidebar-features slice: the rail's logo and back controls, Sidebar Mode and the opening
//! layouts on a real tree, through production's own frame.

use super::*;
#[allow(unused_imports)]
use super::test_support::*;
use super::test_support::frame;
use crate::app::chrome::{item_key, Dest, BACK_KEY, LOGO_KEY};
use crate::catalog::session::ui_prefs;

fn column(d: &Dispatcher<AppHost>) -> Vec<u32> {
    d.nav.tabs.strip.iter().filter(|m| m.group == crate::ui::containers::tabs::STRIP).map(|m| m.elem).collect()
}

/// **The logo as Settings or Home**: it leads the column as a control, the item it stands for
/// leaves the rail unless Keep Dedicated Sidebar Button holds it, and OK on it does what that item
/// does; Visible keeps today's column.
#[test]
fn the_logo_stands_for_settings_or_home_and_hides_that_item() {
    use crate::catalog::session::ui_prefs::LogoSettings;
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("rail-logo-button");
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    let mut t = 0;
    let mut step = |d: &mut Dispatcher<AppHost>, rig: &mut Bridge, key: Option<Key>| {
        let inputs = key.map(|key| script_key(key, tick(t))).unwrap_or_default();
        frame(d, rig, AppArg::Home, tick(t), inputs);
        super::chrome_requests(d, rig);
        t += 1;
    };
    for _ in 0..4 { step(&mut d, &mut rig, None); }
    let today = column(&d);
    assert!(!today.contains(&LOGO_KEY) && today.contains(&item_key(Dest::Settings)), "Visible: the logo is a picture");
    for (logo, dest) in [(LogoSettings::Settings, Dest::Settings), (LogoSettings::Home, Dest::Home)] {
        for keep in [false, true] {
            assert!(ui_prefs::save(|p| { p.logo_settings = logo; p.keep_sidebar_button = keep; }));
            step(&mut d, &mut rig, None);
            let col = column(&d);
            assert_eq!(col.first(), Some(&LOGO_KEY), "{logo:?}: the logo leads the column");
            assert_eq!(col.contains(&item_key(dest)), keep, "{logo:?} keep={keep}: the dedicated item");
            assert_eq!(rig.chrome.control(LOGO_KEY), Some(super::super::chrome::Control::Item(dest)));
        }
    }
    // OK on the logo as Settings opens Settings, from the rail entered on Home
    assert!(ui_prefs::save(|p| { p.logo_settings = LogoSettings::Settings; p.keep_sidebar_button = false; }));
    step(&mut d, &mut rig, None);
    let home = d.nav.top_page().unwrap().id;
    step(&mut d, &mut rig, Some(Key::Left));
    assert_eq!(d.focus(), Some(FocusKey { entry: home, elem: item_key(Dest::Home) }), "entered on the current page's item");
    step(&mut d, &mut rig, Some(Key::Up));
    assert_eq!(d.focus(), Some(FocusKey { entry: home, elem: LOGO_KEY }), "UP from the first item is the logo");
    step(&mut d, &mut rig, Some(Key::Ok));
    for _ in 0..30 { step(&mut d, &mut rig, None); }
    assert!(surface_up(&d, is_settings), "the logo opened Settings");
    let settings = crate::ui::dispatch::rail_entry(&d.nav).unwrap();
    assert_eq!(d.nav.tabs.strip_active, Some(LOGO_KEY), "and is the current item beside it, its item being gone");
    assert!(d.nav.is_surface(settings));
    // the dev `rail=logo` trigger puts the remote on it
    let mut d2 = Dispatcher::<AppHost>::new();
    let mut rig2 = Bridge::for_test(|| 0);
    for i in 0..12 { frame(&mut d2, &mut rig2, AppArg::Home, tick(i), vec![]); }
    assert!(super::dev_rail(&mut d2, &mut rig2, "logo"), "rail=logo");
    frame(&mut d2, &mut rig2, AppArg::Home, tick(12), vec![]);
    assert_eq!(d2.focus().map(|k| k.elem), Some(LOGO_KEY));
    assert!(rig2.rail_state.focus.logo, "the rail draws it focused");
    assert!(ui_prefs::save(|p| p.logo_settings = LogoSettings::Hidden));
    step(&mut d, &mut rig, None);
    assert!(!column(&d).contains(&LOGO_KEY), "Hidden: no logo control");
}

/// **Sidebar Back Button**: All Platforms puts a back control under the logo whenever there is
/// somewhere to go back to, and it does what BACK does; Desktop & Web Only (the default) and
/// Disabled put none on a television.
#[test]
fn the_back_control_does_what_back_does_and_only_all_platforms_has_one() {
    use crate::catalog::session::ui_prefs::SidebarBackButton;
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("rail-back-button");
    for pref in SidebarBackButton::LADDER {
        assert!(ui_prefs::save(|p| p.sidebar_back_button = pref));
        let mut d = Dispatcher::<AppHost>::new();
        let mut rig = Bridge::for_test(|| 0);
        for i in 0..4 { frame(&mut d, &mut rig, AppArg::Home, tick(i), vec![]); }
        assert!(!column(&d).contains(&BACK_KEY), "{pref:?}: nothing to go back to on Home");
        for i in 4..40 { frame(&mut d, &mut rig, detail_arg("105"), tick(i), vec![]); }
        assert!(d.nav.tabs.stack.depth() > 1, "a detail page over Home");
        assert_eq!(column(&d).contains(&BACK_KEY), pref == SidebarBackButton::All, "{pref:?}");
        if pref != SidebarBackButton::All { continue; }
        assert_eq!(column(&d).first(), Some(&BACK_KEY), "under the picture logo, first in the column");
        let page = d.nav.top_page().unwrap().id;
        d.set_focus_in(Some(FocusKey { entry: page, elem: BACK_KEY }), Some(crate::ui::containers::tabs::STRIP));
        frame(&mut d, &mut rig, detail_arg("105"), tick(40), script_key(Key::Ok, tick(40)));
        super::chrome_requests(&mut d, &mut rig);
        for i in 41..44 { super::frame(&mut d, &mut rig, tick(i), vec![]); }
        // the page's own BACK answers it, as it answers the remote's; the loop performs its request
        let backs: Vec<_> = rig.take_content_reqs().into_iter().filter(|(_, r, _)| matches!(r, ContentReq::Back)).collect();
        assert_eq!(backs.len(), 1, "one BACK, the detail page's");
        let (_, _, ret) = backs.into_iter().next().unwrap();
        super::nav_pop_with_return(&mut d, ret);
        for i in 44..90 { super::frame(&mut d, &mut rig, tick(i), vec![]); }
        assert!(d.top_arg() == Some(&AppArg::Home), "the back control went back to Home");
        assert!(!column(&d).contains(&BACK_KEY), "and is gone there");
    }
}

/// **Sidebar Mode**: Always Hidden rests the rail off screen until focus moves into it, Hidden in
/// Details only on a detail page, Always Collapsed keeps an opening layout shut, and the default
/// is today's rail, on screen.
#[test]
fn sidebar_mode_hides_the_rail_until_focus_enters_it() {
    use crate::catalog::session::ui_prefs::{SidebarLayout, SidebarMode};
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("rail-sidebar-mode");
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    let mut t = 0;
    let mut step = |d: &mut Dispatcher<AppHost>, rig: &mut Bridge, route: AppArg, key: Option<Key>| {
        let inputs = key.map(|key| script_key(key, tick(t))).unwrap_or_default();
        frame(d, rig, route, tick(t), inputs);
        t += 1;
    };
    for _ in 0..12 { step(&mut d, &mut rig, AppArg::Home, None); }
    assert!(!rig.rail_state.opening && !rig.rail_state.tucked && !rig.chrome.rail(None, false, None).look.hidden, "today's rail");
    assert!(ui_prefs::save(|p| p.sidebar_mode = SidebarMode::Hidden));
    step(&mut d, &mut rig, AppArg::Home, None);
    assert!(rig.chrome.rail(None, false, None).look.hidden, "Always Hidden");
    // beside Settings, whose category list holds focus and takes it back on RIGHT
    open_settings(&mut d);
    for _ in 0..30 { step(&mut d, &mut rig, AppArg::Home, None); }
    let row = d.focus().expect("the category list holds focus");
    assert!(rig.rail_state.tucked, "off screen while focus is on the page");
    step(&mut d, &mut rig, AppArg::Home, Some(Key::Left));
    step(&mut d, &mut rig, AppArg::Home, None);
    assert!(!rig.rail_state.tucked && d.focus() != Some(row), "LEFT into it brings it in");
    step(&mut d, &mut rig, AppArg::Home, Some(Key::Right));
    step(&mut d, &mut rig, AppArg::Home, None);
    assert_eq!(d.focus(), Some(row));
    assert!(rig.rail_state.tucked, "and it goes when focus leaves");
    assert!(ui_prefs::save(|p| p.sidebar_mode = SidebarMode::Mixed));
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    for i in 0..4 { frame(&mut d, &mut rig, AppArg::Home, tick(i), vec![]); }
    assert!(!rig.chrome.rail(None, false, None).look.hidden, "Hidden in Details: shown on Home");
    for i in 4..44 { frame(&mut d, &mut rig, detail_arg("105"), tick(i), vec![]); }
    assert!(rig.chrome.rail(None, false, None).look.hidden && rig.rail_state.tucked, "and hidden on a detail page");
    // an opening layout opens while focus is on it, unless Always Collapsed
    for (mode, opens) in [(SidebarMode::Shown, true), (SidebarMode::Collapsed, false)] {
        assert!(ui_prefs::save(|p| { p.sidebar_mode = mode; p.sidebar_layout = SidebarLayout::Modern; }));
        let mut d = Dispatcher::<AppHost>::new();
        let mut rig = Bridge::for_test(|| 0);
        for i in 0..12 { frame(&mut d, &mut rig, AppArg::Home, tick(i), vec![]); }
        frame(&mut d, &mut rig, AppArg::Home, tick(12), script_key(Key::Left, tick(12)));
        frame(&mut d, &mut rig, AppArg::Home, tick(13), vec![]);
        assert_eq!(rig.rail_state.opening, opens, "{mode:?}");
    }
}

/// The surface `entry` is, if it is up.
fn surface_of(d: &Dispatcher<AppHost>, entry: EntryId) -> Option<&dyn crate::ui::screen::Screen<AppHost>> {
    d.nav.modals.surfaces.iter().find(|s| s.entry.id == entry).and_then(|s| s.entry.inst.as_ref()).map(|i| &*i.screen)
}

/// **The back control beside Settings does what BACK does there**: on a page pushed inside
/// Settings it walks back to the category list, and only at the list does it leave Settings.
#[test]
fn the_back_control_walks_settings_inner_pages_as_back_does() {
    use crate::catalog::session::ui_prefs::SidebarBackButton;
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("rail-back-settings");
    assert!(ui_prefs::save(|p| p.sidebar_back_button = SidebarBackButton::All));
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    let mut t = 0;
    let mut step = |d: &mut Dispatcher<AppHost>, rig: &mut Bridge, key: Option<Key>| {
        let inputs = key.map(|key| script_key(key, tick(t))).unwrap_or_default();
        frame(d, rig, AppArg::Home, tick(t), inputs);
        super::chrome_requests(d, rig);
        t += 1;
    };
    for _ in 0..4 { step(&mut d, &mut rig, None); }
    open_settings(&mut d);
    for _ in 0..30 { step(&mut d, &mut rig, None); }
    let settings = crate::ui::dispatch::rail_entry(&d.nav).unwrap();
    assert!(column(&d).contains(&BACK_KEY), "Settings is somewhere to go back from");
    step(&mut d, &mut rig, Some(Key::Ok));
    for _ in 0..30 { step(&mut d, &mut rig, None); }
    assert!(!surface_of(&d, settings).unwrap().strip_reachable(), "a category page pushed inside Settings");
    // the pointer's click on the back circle (strip stops activate directly)
    rig.chrome_reqs.push((settings, BACK_KEY, d.return_state()));
    for _ in 0..30 { step(&mut d, &mut rig, None); }
    assert!(surface_of(&d, settings).is_some_and(|s| s.strip_reachable()), "back on the category list, Settings still up");
    rig.chrome_reqs.push((settings, BACK_KEY, d.return_state()));
    for _ in 0..40 { step(&mut d, &mut rig, None); }
    assert!(!surface_up(&d, is_settings), "and from the list it leaves Settings");
    assert!(d.top_arg() == Some(&AppArg::Home), "for the page under it");
}

/// **The logo takes the rail's entry for the item it stands for**: Initial Sidebar Focus naming
/// that item, or the current page being it while Initial Sidebar Focus names an item Sidebar Order
/// hides, enter the rail on the logo; the focus probe counts it past the rows.
#[test]
fn the_logo_takes_the_entry_for_the_item_it_stands_for() {
    use crate::catalog::session::ui_prefs::{LogoSettings, SidebarFocus};
    use crate::catalog::session::RailItem;
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("rail-logo-entry");
    assert!(ui_prefs::save(|p| { p.logo_settings = LogoSettings::Settings; p.keep_sidebar_button = false;
        p.sidebar_focus = SidebarFocus::Settings; }));
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    for i in 0..4 { frame(&mut d, &mut rig, AppArg::Home, tick(i), vec![]); }
    assert_eq!(d.nav.tabs.strip_active, Some(LOGO_KEY), "Initial Sidebar Focus Settings, on Home: the logo");
    frame(&mut d, &mut rig, AppArg::Home, tick(4), script_key(Key::Left, tick(4)));
    let home = d.nav.top_page().unwrap().id;
    assert_eq!(d.focus(), Some(FocusKey { entry: home, elem: LOGO_KEY }), "LEFT enters on it");
    assert!(matches!(super::rail_probe(&rig.chrome, d.focus()), super::RailProbe::Item(i) if i == rig.chrome.slots() + rig.chrome.rows()),
        "the probe counts the logo on the rail");
    assert!(ui_prefs::save(|p| { p.sidebar_focus = SidebarFocus::Search; p.sidebar_order.choose(RailItem::Search, 6); }));
    open_settings(&mut d);
    for i in 5..40 { frame(&mut d, &mut rig, AppArg::Home, tick(i), vec![]); }
    assert!(surface_up(&d, is_settings));
    assert_eq!(d.nav.tabs.strip_active, Some(LOGO_KEY), "Search is hidden: the current page's control, the logo beside Settings");
}

/// **An open sidebar is the pointer's across its width**: beside Settings, focus on the Classic
/// rail opens it, each control's pointer box spans the 350 sidebar while its focus target stays
/// the 100 slot, and the rail covers the page's stops under it (`dispatch::cover_page_stops`)
/// until it shuts. Today's rail covers nothing.
#[test]
fn an_open_sidebar_is_the_pointers_across_its_width() {
    use crate::catalog::session::ui_prefs::SidebarLayout;
    use crate::ui::theme::sidebar::{EXPANDED_W, RAIL_W};
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("rail-open-pointer");
    let mut t = 0;
    let mut step = |d: &mut Dispatcher<AppHost>, rig: &mut Bridge, key: Option<Key>| {
        let inputs = key.map(|key| script_key(key, tick(t))).unwrap_or_default();
        frame(d, rig, AppArg::Home, tick(t), inputs);
        t += 1;
    };
    let today = |d: &Dispatcher<AppHost>| d.nav.tabs.strip_cover == 0.0 && d.nav.tabs.strip.iter().all(|m| m.drawn == m.target);
    for (layout, opens) in [(SidebarLayout::ModernCollapsed, false), (SidebarLayout::Classic, true)] {
        assert!(ui_prefs::save(|p| p.sidebar_layout = layout));
        let mut d = Dispatcher::<AppHost>::new();
        let mut rig = Bridge::for_test(|| 0);
        for _ in 0..4 { step(&mut d, &mut rig, None); }
        open_settings(&mut d);
        for _ in 0..30 { step(&mut d, &mut rig, None); }
        assert!(today(&d), "{layout:?} shut: today's boxes, nothing covered");
        step(&mut d, &mut rig, Some(Key::Left));
        for _ in 0..4 { step(&mut d, &mut rig, None); }
        assert_eq!(rig.rail_state.opening, opens, "{layout:?}");
        if !opens {
            assert!(today(&d), "the rail that never opens covers nothing");
            continue;
        }
        assert_eq!(d.nav.tabs.strip_cover, EXPANDED_W, "the open sidebar covers the category rows under it");
        for m in d.nav.tabs.strip.iter().filter(|m| m.group == crate::ui::containers::tabs::STRIP) {
            assert_eq!((m.drawn.x + m.drawn.w, m.target.w), (EXPANDED_W, RAIL_W), "{:x}: the name is the control's", m.elem);
            assert_eq!((m.drawn.y, m.drawn.h), (m.target.y, m.target.h));
        }
        step(&mut d, &mut rig, Some(Key::Right));
        for _ in 0..4 { step(&mut d, &mut rig, None); }
        assert!(today(&d), "shut again, the rows are the pointer's");
    }
}

/// **Hidden in Details is Litefin's `/details` route**: a collection page hides the rail as a
/// detail page does, and Settings opened over a detail page wears its rail on screen.
#[test]
fn hidden_in_details_covers_collections_and_not_settings_over_a_detail() {
    use crate::catalog::session::ui_prefs::SidebarMode;
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("rail-hidden-details");
    assert!(ui_prefs::save(|p| p.sidebar_mode = SidebarMode::Mixed));
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    for i in 0..4 { frame(&mut d, &mut rig, AppArg::Home, tick(i), vec![]); }
    let collection = AppArg::Content(ContentArg::Collection(crate::catalog::collections::CollectionRef::by_rk(
        crate::catalog::ServerId::UNSET, "500", 1, "Saga")));
    for i in 4..44 { frame(&mut d, &mut rig, collection.clone(), tick(i), vec![]); }
    assert!(matches!(d.top_arg(), Some(AppArg::Content(ContentArg::Collection(_)))));
    assert!(rig.chrome.rail(None, false, None).look.hidden, "a collection page is a details page");
    let mut d = Dispatcher::<AppHost>::new();
    for i in 0..40 { frame(&mut d, &mut rig, detail_arg("105"), tick(50 + i), vec![]); }
    assert!(rig.chrome.rail(None, false, None).look.hidden, "a detail page");
    open_settings(&mut d);
    for i in 0..30 { frame(&mut d, &mut rig, detail_arg("105"), tick(90 + i), vec![]); }
    assert!(surface_up(&d, is_settings));
    assert!(!rig.chrome.rail(None, false, None).look.hidden && !rig.rail_state.tucked, "beside Settings the rail is Settings'");
}

/// **A frame on a page without a rail leaves the default rail at rest**: such a frame (the player,
/// a sign-in page) resets the rail's state, and the run loop may step the rail of the page that
/// comes back before the next capture; at the defaults that reset asks for no motion.
#[test]
fn a_reset_rail_state_leaves_the_default_rail_at_rest() {
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("rail-reset-rests");
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    for i in 0..12 { frame(&mut d, &mut rig, AppArg::Home, tick(i), vec![]); }
    for _ in 0..60 { rig.update_chrome(&d, 1.0 / 60.0); }
    // what `capture_chrome` leaves on a frame whose page wears no rail
    rig.rail_state = RailState::default();
    let ((), moving) = nj_machine::idle::scoped_motion(|| rig.update_chrome(&d, 1.0 / 60.0));
    assert!(!moving, "the default rail never moves on its own");
    assert_eq!(rig.rail.reveal_amount(), 1.0);
}
