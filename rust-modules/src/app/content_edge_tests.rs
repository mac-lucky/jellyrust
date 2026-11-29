//! content-edge slice: the content edge the app publishes once a frame from the rail's state,
//! through production's own frame: the rail's edge while it shows (Always shown, Always collapsed),
//! the screen's while Sidebar Mode hides it (Always hidden everywhere, Hidden in details on a
//! detail page and not beside Settings), and the same edge while a hidden rail slides in over the
//! page, which it overlays.

use super::*;
#[allow(unused_imports)]
use super::test_support::*;
use super::test_support::frame;
use crate::catalog::session::ui_prefs::{self, SidebarMode};
use crate::ui::consts::{content_left, panel_left, CONTENT_LEFT_HIDDEN, CONTENT_LEFT_SHOWN};

#[test]
fn the_content_edge_follows_sidebar_mode_and_the_rail_s_page() {
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("content-edge-modes");
    let _edge = crate::ui::consts::wear_edge_for_test(false);
    let (shown, hidden) = (CONTENT_LEFT_SHOWN, CONTENT_LEFT_HIDDEN);
    for (mode, home, detail) in [(SidebarMode::Shown, shown, shown), (SidebarMode::Collapsed, shown, shown),
        (SidebarMode::Hidden, hidden, hidden), (SidebarMode::Mixed, shown, hidden)] {
        assert!(ui_prefs::save(|p| p.sidebar_mode = mode));
        let mut d = Dispatcher::<AppHost>::new();
        let mut rig = Bridge::for_test(|| 0);
        for i in 0..4 { frame(&mut d, &mut rig, AppArg::Home, tick(i), vec![]); }
        assert_eq!(content_left(), home, "{mode:?} on Home");
        for i in 4..44 { frame(&mut d, &mut rig, detail_arg("105"), tick(i), vec![]); }
        assert_eq!(content_left(), detail, "{mode:?} on a detail page");
        for i in 44..84 { frame(&mut d, &mut rig, AppArg::Home, tick(i), vec![]); }
        assert_eq!(content_left(), home, "{mode:?} back on Home");
    }
    // Hidden in details: the rail beside Settings opened over a detail page is Settings', shown
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    for i in 0..40 { frame(&mut d, &mut rig, detail_arg("105"), tick(i), vec![]); }
    assert_eq!(content_left(), hidden);
    open_settings(&mut d);
    for i in 40..80 { frame(&mut d, &mut rig, detail_arg("105"), tick(i), vec![]); }
    assert!(surface_up(&d, is_settings), "Settings is up over the detail page");
    assert_eq!(panel_left(), shown, "beside Settings the rail is Settings', and shown");
    assert_eq!(content_left(), hidden, "and the detail page under it keeps its own");
}

/// **The page does not move while the hidden rail comes in**: LEFT into an Always hidden rail
/// slides it in over the page, the edge staying the screen's, and leaving it keeps it there; a
/// mode switch moves the edge once.
#[test]
fn a_revealed_rail_overlays_the_page_and_a_mode_switch_moves_the_edge_once() {
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("content-edge-reveal");
    let _edge = crate::ui::consts::wear_edge_for_test(false);
    assert!(ui_prefs::save(|p| p.sidebar_mode = SidebarMode::Hidden));
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    let mut t = 0;
    let mut step = |d: &mut Dispatcher<AppHost>, rig: &mut Bridge, key: Option<Key>| {
        let inputs = key.map(|key| script_key(key, tick(t))).unwrap_or_default();
        frame(d, rig, AppArg::Home, tick(t), inputs);
        t += 1;
    };
    for _ in 0..12 { step(&mut d, &mut rig, None); }
    assert_eq!(content_left(), CONTENT_LEFT_HIDDEN);
    step(&mut d, &mut rig, Some(Key::Left));
    for _ in 0..30 {
        step(&mut d, &mut rig, None);
        assert_eq!(content_left(), CONTENT_LEFT_HIDDEN, "the rail slides in over the page");
    }
    assert!(!rig.rail_state.tucked, "the rail is in");
    step(&mut d, &mut rig, Some(Key::Right));
    step(&mut d, &mut rig, None);
    assert_eq!(content_left(), CONTENT_LEFT_HIDDEN);
    assert!(ui_prefs::save(|p| p.sidebar_mode = SidebarMode::Shown));
    step(&mut d, &mut rig, None);
    assert_eq!(content_left(), CONTENT_LEFT_SHOWN, "the switch moves the edge");
    assert!(!crate::ui::consts::publish_content_left(false), "and the next frame's publication is a compare");
}

/// **The page a navigation brings up is laid at its own edge on the frame it commits**: under
/// Hidden in details the dip into a detail page captures the new page on its commit frame and the
/// back to Home captures Home on its own, so after every frame the published edge is the top
/// page's, never the one it left (a frame later would fade the image in 100 off and then jump).
#[test]
fn a_navigation_publishes_the_new_top_s_edge_on_its_commit_frame() {
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("content-edge-commit");
    let _edge = crate::ui::consts::wear_edge_for_test(false);
    assert!(ui_prefs::save(|p| p.sidebar_mode = SidebarMode::Mixed));
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    let want = |d: &Dispatcher<AppHost>| match d.top_arg() {
        Some(AppArg::Content(ContentArg::Detail { .. })) => CONTENT_LEFT_HIDDEN,
        _ => CONTENT_LEFT_SHOWN,
    };
    let mut commits = 0;
    let mut t = 0;
    for route in [AppArg::Home, detail_arg("105"), AppArg::Home] {
        for _ in 0..40 {
            let before = d.top_arg().cloned();
            frame(&mut d, &mut rig, route.clone(), tick(t), vec![]);
            t += 1;
            commits += usize::from(d.top_arg().cloned() != before);
            assert_eq!(content_left(), want(&d), "frame {t}: the edge is the top page's");
        }
    }
    assert!(matches!(d.top_arg(), Some(AppArg::Home)));
    assert_eq!(commits, 3, "Home, the detail page and Home again each committed once");
}

/// **A revealed hidden rail covers the page under it**: with the rail hidden the page reaches
/// under its column, so while focus is on the rail its 100 is the rail's to the pointer
/// (`dispatch::cover_page_stops`), and once focus leaves it the page's again.
#[test]
fn a_revealed_hidden_rail_covers_the_page_s_pointer_stops_under_it() {
    use crate::catalog::session::ui_prefs::SidebarLayout;
    use crate::ui::theme::sidebar::RAIL_W;
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("content-edge-cover");
    let _edge = crate::ui::consts::wear_edge_for_test(false);
    for layout in [SidebarLayout::ModernCollapsed, SidebarLayout::FloatingButtons, SidebarLayout::FloatingIsland] {
        assert!(ui_prefs::save(|p| { p.sidebar_mode = SidebarMode::Hidden; p.sidebar_layout = layout; }));
        let mut d = Dispatcher::<AppHost>::new();
        let mut rig = Bridge::for_test(|| 0);
        let mut t = 0;
        let mut step = |d: &mut Dispatcher<AppHost>, rig: &mut Bridge, key: Option<Key>| {
            let inputs = key.map(|key| script_key(key, tick(t))).unwrap_or_default();
            frame(d, rig, AppArg::Home, tick(t), inputs);
            t += 1;
        };
        for _ in 0..4 { step(&mut d, &mut rig, None); }
        open_settings(&mut d); // a page with rows to take focus back from the rail
        for _ in 0..30 { step(&mut d, &mut rig, None); }
        assert!(rig.rail_state.tucked, "{layout:?}: the rail is away");
        assert_eq!(d.nav.tabs.strip_cover, 0.0, "{layout:?}: tucked away, it covers nothing");
        step(&mut d, &mut rig, Some(Key::Left));
        for _ in 0..4 { step(&mut d, &mut rig, None); }
        assert!(!rig.rail_state.tucked, "{layout:?}: the rail is in");
        assert_eq!(d.nav.tabs.strip_cover, RAIL_W, "{layout:?}: the revealed rail covers its column");
        step(&mut d, &mut rig, Some(Key::Right));
        for _ in 0..4 { step(&mut d, &mut rig, None); }
        assert!(rig.rail_state.tucked, "{layout:?}: focus is back on the page");
        assert_eq!(d.nav.tabs.strip_cover, 0.0, "{layout:?}: tucked again, the page's");
    }
    assert!(ui_prefs::save(|p| p.sidebar_mode = SidebarMode::Shown));
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    for i in 0..12 { frame(&mut d, &mut rig, AppArg::Home, tick(i), vec![]); }
    frame(&mut d, &mut rig, AppArg::Home, tick(12), script_key(Key::Left, tick(12)));
    for i in 13..17 { frame(&mut d, &mut rig, AppArg::Home, tick(i), vec![]); }
    assert_eq!(d.nav.tabs.strip_cover, 0.0, "the shown collapsed rail covers nothing, as today");
}

/// **Settings and the page under it each keep their own edge**: under Hidden in details Settings
/// opened over a detail page lays out beside its own shown rail from its open's commit frame to
/// the last frame of its fade-out, while the detail page under it (drawn live on that commit
/// frame, then captured as Settings' host) stays at its own hidden edge on every frame, its split
/// at 60. All of a frame's publications come before its draw, so the edges after each frame are
/// the ones it was drawn at.
#[test]
fn settings_over_a_detail_page_leaves_the_page_at_its_own_edge() {
    use crate::ui::{detail_layout, route_screen::RouteLayout};
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("content-edge-close");
    let _edge = crate::ui::consts::wear_edge_for_test(false);
    assert!(ui_prefs::save(|p| p.sidebar_mode = SidebarMode::Mixed));
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    for i in 0..40 { frame(&mut d, &mut rig, detail_arg("105"), tick(i), vec![]); }
    assert_eq!(detail_layout::split_x(), 60.0, "the detail page at the hidden edge");
    open_settings(&mut d);
    let settings = |d: &Dispatcher<AppHost>| d.nav.modals.surfaces.iter()
        .find(|s| s.phase != Phase::Hidden && is_settings(&s.entry.arg)).map(|s| s.phase);
    let (mut open, mut faded) = (0, 0);
    for i in 40..160 {
        let back = if i == 80 { script_key(Key::Back, tick(i)) } else { vec![] };
        frame(&mut d, &mut rig, detail_arg("105"), tick(i), back);
        assert_eq!((content_left(), detail_layout::split_x()), (CONTENT_LEFT_HIDDEN, 60.0),
            "frame {i}: the detail page under Settings stays where it stood");
        if let Some(phase) = settings(&d) {
            assert_eq!((panel_left(), RouteLayout::panel().menu.x), (CONTENT_LEFT_SHOWN, 100.0),
                "frame {i}: Settings beside its own rail ({phase:?})");
            if phase == Phase::Closing { faded += 1 } else { open += 1 }
        }
    }
    assert!(open > 1 && faded > 1, "Settings opened and faded out over several frames ({open}, {faded})");
    assert!(d.nav.modals.surfaces.is_empty(), "and it has gone");
}
