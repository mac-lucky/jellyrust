//! theme-light slice: Home under Litefin's light Theme Modes. Recorded under Frost and under Paper,
//! the hero feathers into the mode's light page behind its pale wash, its copy and the row titles
//! are the mode's dark inks, and every line of text holds 3:1 against the page; under Light
//! Classic the hero's copy is its ink on its own pale wash at every Text Vignette Contrast level,
//! and reads across its whole width over what the hero draws behind it.
use super::theme_modes_tests::{home_frame, home_frame_at, home_frame_of};
use crate::ui::theme::{self, Mode};
use crate::ui::draw_census::{declares, contrast, ground_at, TextRun};

#[test]
fn home_reads_dark_on_frost_and_paper() {
    let _serial = nj_base::testlock::serial();
    for mode in [Mode::Frost, Mode::Paper] {
        let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, mode, false, false);
        let g = theme::Ground::of(mode, theme::DEFAULT_ACCENT, false);
        let (prims, runs) = home_frame();
        assert!(declares(&prims, g.page), "{mode:?}: the hero feathers into the light page");
        assert!(declares(&prims, g.wash.expect("a wash")[0]), "{mode:?}: the hero's pale wash");
        assert!(!declares(&prims, theme::Ground::BLACK.page), "{mode:?}: nothing feathers into Black's");
        assert!(runs.iter().any(|r| r.ink[..3] == g.text[..3]), "{mode:?}: the titles are the mode's ink");
        assert!(!runs.iter().any(|r| r.ink[..3] == [1.0; 3]), "{mode:?}: no text left in white");
        for r in &runs {
            let c = contrast(r.ink, g.page);
            assert!(c >= 3.0, "{mode:?}: {:?} inked {:?} reads {c:.2}:1 on the page", r.text, r.ink);
        }
    }
}

fn in_hero(r: &TextRun) -> bool {
    r.at.y < crate::ui::landing_hero::TEXT_BOTTOM
}

/// **Light Classic inks its hero copy as it does at Transparent, at every level**: its stylesheet
/// restates no hero vignette, so at every Text Vignette Contrast level the hero stands on its own
/// pale wash and every run of its copy is the one Transparent draws, in the mode's ink; no run is
/// left in white, and the row titles are the mode's ink.
#[test]
fn light_classic_inks_its_hero_copy_as_litefin_stands_it() {
    let _serial = nj_base::testlock::serial();
    let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, Mode::ClassicLight, false, false);
    let g = theme::Ground::of(Mode::ClassicLight, theme::DEFAULT_ACCENT, false);
    let (_, bare) = home_frame();
    let copy: Vec<_> = bare.iter().filter(|r| in_hero(r)).collect();
    assert!(copy.iter().any(|r| r.ink[..3] == g.text[..3]), "Transparent: the copy in the mode's ink");
    for level in [0, 10, 70, 90] {
        let (prims, runs) = home_frame_at(level);
        assert!(declares(&prims, g.wash.expect("a wash")[0]), "{level}: the hero's pale wash");
        assert!(!runs.iter().any(|r| r.ink[..3] == [1.0; 3]), "{level}: no text left in white");
        for b in &copy {
            let r = runs.iter().find(|r| r.text == b.text && r.at == b.at).unwrap_or_else(|| panic!("{:?} is drawn", b.text));
            assert_eq!(r.ink, b.ink, "{level}: {:?} keeps Transparent's ink", b.text);
        }
        assert!(runs.iter().any(|r| !in_hero(r) && r.ink[..3] == g.text[..3]), "{level}: the row titles are the mode's ink");
    }
}

/// **Light Classic's hero copy and first row heading read across their whole width** at every
/// Text Vignette Contrast level, with and without a mid-tone BlurHash fill: the slide's title, its
/// synopsis lines and the first row's heading hold 4.5:1 at every 8 px along each run over what
/// the hero's own gradients composite to behind it (the art's pixels are unknown to a host draw,
/// so they are not counted). A black vignette under white copy falls to about 1.3:1 where it fades
/// out across a light page.
#[test]
fn light_classics_hero_copy_reads_across_its_width() {
    let _serial = nj_base::testlock::serial();
    let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, Mode::ClassicLight, false, false);
    let page = theme::surface_app();
    let (title, summary) = ("A Slide Title", "A synopsis long enough to run across the hero's whole reading width and wrap onto a second line, and on into a third.");
    for fill in [None, Some([0.45, 0.5, 0.55])] {
        let edit = move |m: &mut crate::catalog_fetch::PmsMovie| {
            (m.title, m.summary) = (title.into(), summary.into());
            if let Some(c) = fill {
                (m.blur, m.has_blur) = ([c; 4], true);
            }
        };
        for level in [0, 10, 30, 50, 70, 90] {
            let (prims, runs) = home_frame_of(level, Some(&edit));
            let at = format!("level {level} fill {}", fill.is_some());
            let heading = runs.iter().filter(|r| !in_hero(r)).min_by(|a, b| a.at.y.total_cmp(&b.at.y)).expect("a row heading");
            let graded: Vec<_> = runs.iter().filter(|r| in_hero(r) && !r.text.trim().is_empty()).chain([heading]).collect();
            assert!(graded.iter().any(|r| r.text == title), "{at}: the title is drawn: {graded:?}");
            assert!(graded.iter().filter(|r| summary.contains(r.text.trim())).count() >= 2, "{at}: the synopsis wraps: {graded:?}");
            for r in graded {
                let y = r.at.y + r.size as f32 * 0.5;
                let mut x = r.at.x;
                while x < r.at.x + r.at.w {
                    let c = contrast(r.ink, ground_at(&prims, page, x, y));
                    assert!(c >= 4.5, "{at}: {:?} inked {:?} reads {c:.2}:1 at ({x}, {y})", r.text, r.ink);
                    x += 8.0;
                }
            }
        }
    }
}
