// home-layouts slice: Reduce Motion (Large Scrolls) on the details page, which steps its own spring
// (`ui::scroll_motion::snaps`).
use super::*;
use crate::ui::scroll_motion::{tests::wear, ScrollMotion, LARGE_SCROLL};

/// With the setting on, a scroll farther than 45% of the screen lands in one frame; a shorter one
/// glides; switched off, the far one glides as every build did.
#[test]
fn reduce_motion_jumps_the_pages_long_scroll_and_glides_a_short_one() {
    let sid = ServerId::UNSET;
    let guard = install(detail(sid, "show"));
    let tick = ScreenEvent::Tick(nj_machine::machine::Tick { ms: 1000, dt_us: 16_667 });
    let (far, near) = (LARGE_SCROLL * crate::ui::consts::SCR_H + 60.0, LARGE_SCROLL * crate::ui::consts::SCR_H - 60.0);
    let scrolled = |snap: bool, to: f32| {
        let _m = wear(ScrollMotion { snap_large: snap, ..Default::default() });
        let mut screen = bare(&guard, sid, "show");
        screen.sync_keys(test_store().view());
        screen.scroll_target = to;
        screen.scroll.jump(0.0);
        step(&mut screen, &tick, None);
        (screen.scroll.pos, screen.scroll_target)
    };
    let (at, to) = scrolled(true, far);
    assert_eq!(at, to, "the long scroll lands in one frame");
    assert!(to > LARGE_SCROLL * crate::ui::consts::SCR_H, "and it was long ({to})");
    let (at, to) = scrolled(true, near);
    assert!(at > 0.0 && at < to, "the short scroll glides ({at} of {to})");
    let (at, to) = scrolled(false, far);
    assert!(at > 0.0 && at < to, "off, the long scroll glides ({at} of {to})");
    clear();
}

/// Two quick hops that each fall short of the threshold glide: the second is measured from the
/// first's destination, still in flight, not from where the page lags behind it.
#[test]
fn reduce_motion_glides_two_quick_short_hops() {
    let sid = ServerId::UNSET;
    let guard = install(detail(sid, "show"));
    let tick = ScreenEvent::Tick(nj_machine::machine::Tick { ms: 1000, dt_us: 16_667 });
    let hop = LARGE_SCROLL * crate::ui::consts::SCR_H - 60.0;
    let _m = wear(ScrollMotion { snap_large: true, ..Default::default() });
    let mut screen = bare(&guard, sid, "show");
    screen.sync_keys(test_store().view());
    screen.scroll.jump(0.0);
    screen.scroll_target = hop;
    step(&mut screen, &tick, None);
    assert!(screen.scroll.pos > 0.0 && screen.scroll.pos < hop, "the first hop glides ({})", screen.scroll.pos);
    screen.scroll_target = 2.0 * hop;
    assert!(2.0 * hop - screen.scroll.pos > LARGE_SCROLL * crate::ui::consts::SCR_H, "premise: the page lags past the threshold");
    step(&mut screen, &tick, None);
    assert!(screen.scroll.pos < hop, "and so does the second ({} of {})", screen.scroll.pos, screen.scroll_target);
    clear();
}
