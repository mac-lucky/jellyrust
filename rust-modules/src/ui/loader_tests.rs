//! display-look slice: every loading indicator animates while it is drawn, reports to the frame
//! gate from its draw (so a waiting screen keeps presenting), stays inside the spinner's extent,
//! carries the accent, and goes quiet the moment nothing draws it; the default is the ring of
//! fading dots every build drew.
use super::*;
use crate::ui::draw_census::{capture_prims, declares, Prim};
use crate::ui::widgets::Spinner;
use crate::ui::View;

fn look_of(loader: Loader) -> theme::Look {
    theme::Look { loader, ..theme::Look::DEFAULT }
}

fn drawn(ms: u32) -> Vec<Prim> {
    capture_prims(|| Spinner::new(500.0, 300.0, Spinner::R_PAGE).phase(ms).draw(&crate::ui::Env::inert(), Painter::recording()))
}

// Every test that draws a Spinner holds the test lock: its draw reports to the process-wide
// frame gate (`nj_machine::idle::invalidate`), which other modules' assertions read.
#[test]
fn the_default_loader_is_the_ring_of_ten_fading_dots() {
    let _serial = nj_base::testlock::serial();
    assert_eq!(theme::look().loader, Loader::FadingDots);
    let prims = drawn(0);
    assert_eq!(prims.len(), 10, "ten dots, as every build drew");
    assert_ne!(drawn(0), drawn(Spinner::PERIOD_MS / 4), "it turns");
}

#[test]
fn every_loader_animates_inside_the_spinners_extent_in_the_accent() {
    let _serial = nj_base::testlock::serial();
    let extent = Spinner::R_PAGE + Spinner::dot_r(Spinner::R_PAGE);
    for loader in Loader::ALL.into_iter().filter(|l| *l != Loader::FadingDots) {
        let _look = theme::wear_look_for_test(look_of(loader));
        // a quarter, a half and an odd step into the period of every keyframe Litefin uses
        let frames: Vec<Vec<Prim>> = [0u32, 125, 250, 433, 900].into_iter().map(drawn).collect();
        assert!(frames.iter().all(|f| !f.is_empty()), "{loader:?} draws");
        assert!(frames.windows(2).any(|w| w[0] != w[1]), "{loader:?} moves between frames");
        assert!(frames.iter().any(|f| declares(f, theme::brand_fill())), "{loader:?} is drawn in the accent");
        for (i, f) in frames.iter().enumerate() {
            for p in f {
                let r = p.at;
                let slack = 1.5;
                assert!(r.x >= 500.0 - extent - slack && r.x + r.w <= 500.0 + extent + slack
                    && r.y >= 300.0 - extent - slack && r.y + r.h <= 300.0 + extent + slack,
                    "{loader:?} frame {i}: {r:?} leaves the spinner's {extent} px extent");
            }
        }
    }
}

/// Host half of `ui/CLAUDE.md`'s two tests for anything that animates: a page read-out that is
/// waiting reports damage on every frame its loader is drawn, and the same read-out settled (the
/// load landed as an answer, so no spinner) asks for nothing frame after frame.
#[test]
fn a_loader_reports_while_it_is_drawn_and_is_quiet_once_hidden() {
    use crate::ui::widgets::{StatusKind, StatusOverlay};
    let _serial = nj_base::testlock::serial();
    let read_out = |kind: StatusKind, ms: u32| {
        let overlay = StatusOverlay { phase: ms, ..StatusOverlay::new(Rect::FULL, c"Loading", kind) };
        let _ = capture_prims(|| overlay.draw(&crate::ui::Env::inert(), Painter::recording()));
    };
    for loader in Loader::ALL {
        let _look = theme::wear_look_for_test(look_of(loader));
        let _ = nj_machine::idle::take_local_damage();
        for ms in [0u32, 16, 33] {
            read_out(StatusKind::Working, ms);
            assert!(nj_machine::idle::take_local_damage() > 0, "{loader:?} at {ms} ms asks for the next frame");
        }
        for ms in [50u32, 66, 83] {
            read_out(StatusKind::Empty, ms);
            assert_eq!(nj_machine::idle::take_local_damage(), 0, "{loader:?}: the settled read-out at {ms} ms is quiet");
        }
    }
}

#[test]
fn css_ease_in_out_meets_its_ends_and_its_middle() {
    assert_eq!((ease_in_out(0.0), ease_in_out(1.0)), (0.0, 1.0));
    assert!((ease_in_out(0.5) - 0.5).abs() < 1e-3);
    assert!(ease_in_out(0.25) < 0.25 && ease_in_out(0.75) > 0.75, "slow in, slow out");
}

#[test]
fn the_wrap_is_a_whole_number_of_every_period() {
    for period in [Spinner::PERIOD_MS, 500, 1000, 1500, 1800, 2000] {
        assert_eq!(Spinner::WRAP_MS % period, 0, "{period} ms");
    }
}
