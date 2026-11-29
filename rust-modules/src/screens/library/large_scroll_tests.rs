// home-layouts slice: Reduce Motion (Large Scrolls) on the Library grid. Delivered as the
// dispatcher orders it (`grid_motion_tests`): the key's `FocusMoved`, then the frame's `Tick`.
use super::*;
use crate::ui::scroll_motion::{tests::wear, ScrollMotion, LARGE_SCROLL};

/// With the setting on, focusing a grid row farther than 45% of the screen below lands the page
/// there in one frame; a nearer row still glides.
#[test]
fn reduce_motion_jumps_the_grids_long_scroll_and_glides_a_short_one() {
    let _guard = nj_base::testlock::serial();
    let _m = wear(ScrollMotion { snap_large: true, ..Default::default() });
    let fixture = Fixture::new();
    let seat = |row: usize| {
        let mut page = fixture.screen();
        page.initial = false;
        let mut engine = FocusEngine::new();
        let key = page.key(page.pair.detail.elem_at(row * COLS).unwrap());
        engine.set(OWNER, key, Some(page.pair.groups_config().detail), By::Dir);
        deliver(&mut page, &mut engine, &fixture, ScreenEvent::FocusMoved { from: None, to: key, by: By::Dir });
        (page, engine)
    };
    let far = (1..6).rev().find(|&row| { let (page, _) = seat(row); page.scroll_target > LARGE_SCROLL * SCR_H })
        .expect("a grid row a long scroll away");
    let (mut page, mut engine) = seat(far);
    let to = page.scroll_target;
    assert_eq!(page.scroll.pos, 0.0);
    deliver(&mut page, &mut engine, &fixture, ScreenEvent::Tick(Tick { ms: 1000, dt_us: 16_667 }));
    assert_eq!(page.scroll.pos, to, "the long scroll lands in one frame");
    // a grid row is more than the threshold tall: the short scroll is part of one
    let (mut page, mut engine) = seat(far);
    let to = LARGE_SCROLL * SCR_H - 60.0;
    page.scroll.jump(0.0);
    page.scroll_target = to;
    deliver(&mut page, &mut engine, &fixture, ScreenEvent::Tick(Tick { ms: 1000, dt_us: 16_667 }));
    assert_eq!(page.scroll_target, to);
    assert!(page.scroll.pos > 0.0 && page.scroll.pos < to, "the short scroll glides ({} of {to})", page.scroll.pos);
}

/// Two quick hops that each fall short of the threshold glide: the second is measured from the
/// first's destination, still in flight, not from where the page lags behind it.
#[test]
fn reduce_motion_glides_two_quick_short_hops() {
    let _guard = nj_base::testlock::serial();
    let _m = wear(ScrollMotion { snap_large: true, ..Default::default() });
    let fixture = Fixture::new();
    let mut page = fixture.screen();
    page.initial = false;
    let mut engine = FocusEngine::new();
    let hop = LARGE_SCROLL * SCR_H - 60.0;
    page.scroll.jump(0.0);
    page.scroll_target = hop;
    deliver(&mut page, &mut engine, &fixture, ScreenEvent::Tick(Tick { ms: 1000, dt_us: 16_667 }));
    assert!(page.scroll.pos > 0.0 && page.scroll.pos < hop, "the first hop glides ({})", page.scroll.pos);
    page.scroll_target = 2.0 * hop;
    assert!(2.0 * hop - page.scroll.pos > LARGE_SCROLL * SCR_H, "premise: the page lags past the threshold");
    deliver(&mut page, &mut engine, &fixture, ScreenEvent::Tick(Tick { ms: 1016, dt_us: 16_667 }));
    assert_eq!(page.scroll_target, 2.0 * hop);
    assert!(page.scroll.pos < hop, "and so does the second ({} of {})", page.scroll.pos, 2.0 * hop);
}
