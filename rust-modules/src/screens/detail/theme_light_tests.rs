//! theme-light slice: a details page under Litefin's light Theme Modes. Recorded under Frost and
//! under Paper, the backdrop's gradient is the mode's light page, the title and the overview are
//! its dark inks, and every line of text holds 3:1 against the page; a series page's episode rows
//! stand on the mode's card under those inks.
use super::*;
use crate::ui::theme::{self, Mode};
use crate::ui::draw_census::{declares, contrast};

#[test]
fn a_details_page_reads_dark_on_frost_and_paper() {
    let sid = ServerId::UNSET;
    let film = Detail {
        sid,
        rk: "film".into(),
        kind: "movie".into(),
        title: "Tears of Steel".into(),
        year: 2012,
        summary: "In a future Amsterdam overrun by machines, a band of scientists restage one moment.".into(),
        dur_ms: 734_000,
        ..Default::default()
    };
    let guard = install(film);
    let measure = crate::ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    for mode in [Mode::Frost, Mode::Paper] {
        let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, mode, false, false);
        let g = theme::Ground::of(mode, theme::DEFAULT_ACCENT, false);
        let mut screen = bare(&guard, sid, "film");
        let mut runs = Vec::new();
        let prims = crate::ui::draw_census::capture_prims(|| {
            runs = crate::ui::draw_census::capture_runs(|| {
                let mut f = DrawFrame::new(&context, crate::ui::Painter::recording());
                nj_gfx::gfx::without_frame_clear(|| Screen::<TestHost>::draw(&mut screen, &mut f));
            });
        });
        assert!(declares(&prims, g.page), "{mode:?}: the backdrop's gradient is the light page");
        assert!(!declares(&prims, theme::Ground::BLACK.page), "{mode:?}: nothing of Black's page");
        assert!(runs.iter().any(|r| r.text.contains("Tears of Steel") && r.ink[..3] == g.text[..3]), "{mode:?}: the title in the mode's ink");
        assert!(runs.iter().any(|r| r.text.contains("Amsterdam")), "{mode:?}: the overview is drawn");
        assert!(!runs.iter().any(|r| r.ink[..3] == [1.0; 3]), "{mode:?}: no text left in white");
        for r in &runs {
            let c = contrast(r.ink, g.page);
            assert!(c >= 3.0, "{mode:?}: {:?} inked {:?} reads {c:.2}:1 on the page", r.text, r.ink);
        }
    }
    clear();
}

/// **A series page's episode rows read on a light canvas.** Recorded under Frost, Paper and Light
/// Classic, a row stands on the mode's card instead of Litefin's accent-dark panel, and the
/// episode's index, title, meta and overview drawn on it hold 4.5:1 there (the overview at its
/// own .8, 3:1).
#[test]
fn a_series_pages_episode_rows_read_on_a_light_canvas() {
    let sid = ServerId::UNSET;
    let mut show = detail(sid, "show");
    for e in &mut show.episodes {
        e.summary = "Two hosts, one night, and a house that keeps rearranging its rooms.".into();
    }
    let guard = install(show);
    let measure = crate::ui::fixture::FixtureMeasure;
    let context = cx(&measure, None);
    for mode in [Mode::Frost, Mode::Paper, Mode::ClassicLight] {
        let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, mode, false, false);
        let g = theme::Ground::of(mode, theme::DEFAULT_ACCENT, false);
        let mut screen = bare(&guard, sid, "show");
        let mut runs = Vec::new();
        let prims = crate::ui::draw_census::capture_prims(|| {
            runs = crate::ui::draw_census::capture_runs(|| {
                let mut f = DrawFrame::new(&context, crate::ui::Painter::recording());
                nj_gfx::gfx::without_frame_clear(|| Screen::<TestHost>::draw(&mut screen, &mut f));
            });
        });
        let row = theme::details_lf::episode_row(0.0);
        assert!(declares(&prims, row), "{mode:?}: the rows stand on the mode's card");
        assert!(!declares(&prims, theme::brand_panel()), "{mode:?}: nothing on the accent-dark panel");
        let ground = theme::mix(g.page, row, row[3]);
        let drawn: Vec<_> = runs.iter().filter(|r| r.text.starts_with("Episode ") || r.text.contains("rearranging")).collect();
        assert!(drawn.iter().any(|r| r.text == "Episode 1") && drawn.iter().any(|r| r.text.contains("rearranging")),
            "{mode:?}: the episode rows are drawn");
        for r in drawn {
            let floor = if r.text.contains("rearranging") { 3.0 } else { 4.5 };
            let c = contrast(r.ink, ground);
            assert!(c >= floor, "{mode:?}: {:?} inked {:?} reads {c:.2}:1 on its row", r.text, r.ink);
        }
    }
    clear();
}

/// details-features slice: **Next Up and More From This Season read on every ground.** Under Black,
/// Frost, Paper and Light Classic, a series page's Next Up heading and its card's words (in the grid
/// layout and in the list) and an episode page's More from Season heading are drawn in the mode's
/// role inks, each holding 3:1 on the page, none left in a dark mode's white on a light canvas.
#[test]
fn the_season_rows_read_on_every_ground() {
    let sid = ServerId::UNSET;
    let mut show = detail(sid, "show");
    show.on_deck = Some(crate::metadata::Episode { rk: "e2".into(), index: 2, season: 1, title: "Across the hall".into(), ..Default::default() });
    let draw = |screen: &mut DetailScreen| {
        let measure = crate::ui::fixture::FixtureMeasure;
        let context = cx(&measure, None);
        crate::ui::draw_census::capture_runs(|| {
            let mut f = DrawFrame::new(&context, crate::ui::Painter::recording());
            nj_gfx::gfx::without_frame_clear(|| Screen::<TestHost>::draw(screen, &mut f));
        })
    };
    let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    for mode in [Mode::Black, Mode::Frost, Mode::Paper, Mode::ClassicLight] {
        let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, mode, false, false);
        let g = theme::Ground::of(mode, theme::DEFAULT_ACCENT, false);
        let check = |runs: &[crate::ui::draw_census::TextRun], want: &[&str]| {
            for w in want {
                let r = runs.iter().find(|r| r.text.contains(w)).unwrap_or_else(|| panic!("{mode:?}: {w:?} drawn"));
                let c = contrast(r.ink, g.page);
                assert!(c >= 3.0, "{mode:?}: {:?} inked {:?} reads {c:.2}:1 on the page", r.text, r.ink);
            }
        };
        {
            let guard = install(show.clone());
            for grid in [false, true] {
                let mut screen = bare(&guard, sid, "show");
                if grid {
                    screen.prefs.episode_layout = crate::catalog::session::ui_prefs::EpisodeLayout::Grid;
                }
                let runs = draw(&mut screen);
                check(&runs, &["Next Up", "Across the hall"]);
            }
            clear();
        }
        let page = Detail { sid, rk: "e1".into(), kind: "episode".into(), season: 1, index: 1, title: "Episode 1".into(),
            season_episodes: vec![episode("e1", 1), episode("e2", 2)], ..Default::default() };
        let guard = install(page);
        let mut screen = bare(&guard, sid, "e1");
        check(&draw(&mut screen), &["More from Season 1"]);
        clear();
    }
}
