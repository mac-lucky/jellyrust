//! theme-light slice: Settings under Litefin's light Theme Modes - the Display page recorded under
//! Frost and under Paper stands on the mode's light page with every line of text inked dark enough
//! to read on it, the picker lists the light modes at Litefin's places, and the category column
//! takes `--sidebar-bg` where the mode sets it.
use super::*;
#[allow(unused_imports)]
use super::test_support::*;
use crate::ui::theme::{self, Mode};
use crate::ui::draw_census::{declares, contrast};

/// `page`'s recorded primitives and text runs under the worn palette, at rest.
fn page_frame(page: SettingsPage) -> (Vec<crate::ui::draw_census::Prim>, Vec<crate::ui::draw_census::TextRun>) {
    let mut s = surface_at(page);
    settle(&mut s);
    let c = cx(None);
    let mut runs = Vec::new();
    let prims = crate::ui::draw_census::capture_prims(|| {
        runs = crate::ui::draw_census::capture_runs(|| {
            let mut f = DrawFrame::new(&c, Painter::recording());
            crate::ui::record_walk(|| <RouteSurface as Screen<InnerHost>>::draw(&mut s, &mut f));
        });
    });
    (prims, runs)
}

/// The Display page's recorded primitives and text runs under the worn palette.
fn display_frame() -> (Vec<crate::ui::draw_census::Prim>, Vec<crate::ui::draw_census::TextRun>) {
    page_frame(SettingsPage::Category(SettingsCategory::Display))
}

/// **Frost and Paper ink the Display page dark on their light page**: the page, the dividers and
/// the control films are the mode's, the Theme mode row is in its primary ink and reads its own
/// name, and every line of text drawn on the page holds 3:1 against it (no run is left in a dark
/// mode's white or cream).
#[test]
fn the_display_page_reads_dark_on_frost_and_paper() {
    let _serial = nj_base::testlock::serial();
    let _session = scratch_session("theme-light-display");
    for (mode, name) in [(Mode::Frost, "Frost"), (Mode::Paper, "Paper")] {
        assert!(crate::catalog::session::ui_prefs::save(|p| p.theme_mode = stored(mode)));
        let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, mode, false, false);
        let g = theme::Ground::of(mode, theme::DEFAULT_ACCENT, false);
        let (prims, runs) = display_frame();
        assert!(declares(&prims, g.page), "{mode:?}: the page is the mode's");
        assert!(declares(&prims, g.divider), "{mode:?}: its dividers");
        // the Display page's switches sit below its first screen; Performance leads with one
        let (switches, _) = page_frame(SettingsPage::Category(SettingsCategory::Performance));
        assert!(declares(&switches, g.action), "{mode:?}: its control films");
        assert!(!declares(&prims, theme::Ground::BLACK.page), "{mode:?}: nothing of Black's page");
        let title = nj_platform::i18n::msg::settings_theme_modes_mode();
        assert!(runs.iter().any(|r| r.text == title && r.ink[..3] == g.text[..3]), "{mode:?}: the Theme mode row in its ink");
        assert!(runs.iter().any(|r| r.text == name), "{mode:?}: the row reads the mode's name");
        assert!(!runs.is_empty());
        for r in &runs {
            let c = contrast(r.ink, g.page);
            assert!(c >= 3.0, "{mode:?}: {:?} inked {:?} reads {c:.2}:1 on the page", r.text, r.ink);
        }
    }
}

/// **The category column stands on `--sidebar-bg`**: Light Classic's alternate shade `#f5f5f5`
/// beside its `#fdfdfd` page, Frost's page itself (Litefin maps its sidebar transparent), and
/// Black's `#000000`.
#[test]
fn the_category_column_takes_the_sidebar_shade() {
    let _serial = nj_base::testlock::serial();
    let _session = scratch_session("theme-light-column");
    let column = |mode: Mode| {
        let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, mode, false, false);
        let layout = crate::ui::route_screen::RouteLayout::panel();
        let prims = crate::ui::draw_census::capture_prims(|| layout.draw_menu_ground(Painter::recording()));
        let g = theme::Ground::of(mode, theme::DEFAULT_ACCENT, false);
        (declares(&prims, g.page_alt), declares(&prims, g.page))
    };
    assert_eq!(column(Mode::ClassicLight).0, true, "Light Classic: the alternate shade");
    assert_eq!(column(Mode::TintedLight).0, true, "Light Tinted: the alternate shade");
    assert_eq!(column(Mode::Frost), (false, true), "Frost: the page");
    assert_eq!(column(Mode::Black).1, true, "Black: #000000");
}

/// The stored mode for a theme mode, by Litefin's shared order.
fn stored(mode: Mode) -> crate::catalog::session::ui_prefs::ThemeMode {
    crate::catalog::session::ui_prefs::ThemeMode::LADDER[Mode::ALL.iter().position(|m| *m == mode).unwrap()]
}
