//! controls-debug slice: Scroll navigation's wheel and Show profiles when returning to the app, on a
//! real tree.

use super::*;
use super::test_support::{frame, tick};

fn keys(events: &[InputEvent<u32>]) -> Vec<(Key, Edge)> {
    events.iter().filter_map(|e| match e.kind { InputKind::Key { key, edge, .. } => Some((key, edge)), _ => None }).collect()
}

fn wheels(events: &[InputEvent<u32>]) -> Vec<f32> {
    events.iter().filter_map(|e| match e.kind { InputKind::Wheel { dy } => Some(dy), _ => None }).collect()
}

/// On (the default, and every build before the row): a notch is one focus step, down for a
/// notch toward the viewer. Off: Home, a page that scrolls itself, gets the notch as a wheel of
/// one row and no focus step; Settings, which scrolls by focus alone, still steps.
#[test]
fn scroll_navigation_steps_focus_on_and_glides_the_page_off() {
    let _g = nj_base::testlock::serial();
    assert!(!crate::catalog::session::UiPrefs::default().wheel_navigation_off, "on by default");
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    for t in 0..4 { frame(&mut d, &mut rig, AppArg::Home, tick(t), vec![]); }
    assert!(page_glides(&d), "premise: Home scrolls itself");
    let now = tick(5);
    assert_eq!(keys(&wheel_tick(&d, -1, now, true)), [(Key::Down, Edge::Down), (Key::Down, Edge::Up)], "one notch, one step");
    assert_eq!(keys(&wheel_tick(&d, 1, now, true)), [(Key::Up, Edge::Down), (Key::Up, Edge::Up)]);
    assert!(wheels(&wheel_tick(&d, -1, now, true)).is_empty(), "no page glide while it steps");
    let off = wheel_tick(&d, -1, now, false);
    assert_eq!(wheels(&off), [-1.0], "off: the page scrolls a row itself");
    assert!(keys(&off).is_empty(), "and focus stays where it is");
    // an accelerated or trackpad tick reports several at once: still one notch, one row
    assert_eq!(wheels(&wheel_tick(&d, -4, now, false)), [-1.0]);
    assert_eq!(wheels(&wheel_tick(&d, 6, now, false)), [1.0]);
    open_settings(&mut d);
    for t in 6..30 { frame(&mut d, &mut rig, AppArg::Home, tick(t), vec![]); }
    assert!(!page_glides(&d), "premise: Settings is up");
    for navigation in [true, false] {
        assert_eq!(keys(&wheel_tick(&d, -1, now, navigation)).len(), 2, "Settings steps either way ({navigation})");
    }
}

/// On, with several users kept, the foreground brings Who's watching over the page that was up;
/// off, or with one user, or on the sign-in pages, nothing moves.
#[test]
fn show_profiles_on_resume_opens_the_picker_only_when_on() {
    let _g = nj_base::testlock::serial();
    assert!(!crate::catalog::session::UiPrefs::default().profiles_on_resume, "off by default: the app resumes where it was");
    let mut d = Dispatcher::<AppHost>::new();
    let mut rig = Bridge::for_test(|| 0);
    for t in 0..4 { frame(&mut d, &mut rig, AppArg::Home, tick(t), vec![]); }
    assert!(!profiles_on_resume(&d, false, 3), "off");
    assert!(!profiles_on_resume(&d, true, 1), "one user has nobody to switch to");
    assert!(profiles_on_resume(&d, true, 2));
    nav_root(&mut d, AppArg::Profiles);
    for t in 4..40 { super::frame(&mut d, &mut rig, tick(t), vec![]); }
    assert!(matches!(d.top_arg(), Some(AppArg::Profiles)), "the picker is up");
    assert!(!profiles_on_resume(&d, true, 2), "and is not asked for twice");
    for page in [AppArg::Login, AppArg::Onboard] {
        let mut d = Dispatcher::<AppHost>::new();
        let mut rig = Bridge::for_test(|| 0);
        for t in 0..4 { frame(&mut d, &mut rig, page.clone(), tick(t), vec![]); }
        assert!(!profiles_on_resume(&d, true, 2), "never over {}", crate::app::words::route_word(&page));
    }
}

/// followups slice: Search takes the wheel as a scroll of its own whatever Scroll navigation says
/// (`run.rs`'s wheel arm hands it a `Wheel` before `wheel_tick`), so the row's description names it
/// in each translated language.
#[test]
fn the_scroll_navigation_row_names_search_as_the_page_that_always_scrolls() {
    use nj_platform::i18n::{language_on_this_thread_for_test, msg, Preference};
    for language in [Preference::En, Preference::Pl] {
        let _guard = language_on_this_thread_for_test(language);
        let detail = msg::settings_controls_debug_wheel_detail();
        assert!(detail.contains(msg::sidebar_search()), "{}: {detail:?}", language.tag());
    }
}
