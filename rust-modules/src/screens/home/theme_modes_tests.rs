//! theme-modes slice: Home stands on the Theme Mode's ground. Recorded under Ember, its hero
//! feathers into Ember's page colour and its titles are Ember's ink; under Black, as every build
//! drew, none of those colours appear. Home's hero draws no control, and a card's resting plate is
//! not recorded (`widgets::card`), so the surface Home records is its read-out's pill: a Home with
//! no rows rests *Try again* on the idle face keyed off the worn page.
use super::*;
use crate::ui::theme::{self, Mode};
use crate::ui::draw_census::declares;

/// What one Home frame declares and inks, over three seeded rows under a hero whose art has landed.
pub(super) fn home_frame() -> (Vec<crate::ui::draw_census::Prim>, Vec<crate::ui::draw_census::TextRun>) {
    home_frame_at(0)
}

/// [`home_frame`] at Text Vignette Contrast `vignette` (theme-light slice).
pub(super) fn home_frame_at(vignette: u16) -> (Vec<crate::ui::draw_census::Prim>, Vec<crate::ui::draw_census::TextRun>) {
    home_frame_of(vignette, None)
}

/// [`home_frame_at`] with every seeded row edited by `edit` first and BlurHash Color Fill on,
/// which fills only when the edit gives the rows colours (theme-light slice).
pub(super) fn home_frame_of(
    vignette: u16,
    edit: Option<&dyn Fn(&mut crate::catalog_fetch::PmsMovie)>,
) -> (Vec<crate::ui::draw_census::Prim>, Vec<crate::ui::draw_census::TextRun>) {
    crate::ui::tex::install(&HeroArtSpy);
    crate::ui::tex::reset_for_test(64 << 20);
    HERO_ART.with(|a| *a.borrow_mut() = HeroArtState::default());
    let mut state = crate::catalog_fetch::PmsState::default();
    let adapter = std::sync::Arc::new(crate::catalog_fetch::PmsAdapter::default());
    crate::catalog_fetch::seed_for_test(&mut state, &adapter, 3, crate::catalog_fetch::HubState::Ready);
    if let Some(edit) = edit {
        crate::catalog_fetch::edit_seeded_for_test(&mut state, edit);
    }
    let snapshot = crate::catalog_fetch::hubs_snapshot(&state);
    let view = snapshot.view();
    deliver_hero_art(&view.hero(0).expect("a hero").item.art);
    let mut s = screen(view);
    for frame in 1..=90 {
        let _ = step(&mut s, view, None, &hero_tick(frame * 16));
    }
    s.prefs.hero_vignette = crate::catalog::session::ui_prefs::HeroVignette(vignette);
    s.prefs.hero_blurhash_fill = edit.is_some();
    let context = cx(view, None);
    let mut runs = Vec::new();
    let prims = crate::ui::draw_census::capture_prims(|| {
        runs = crate::ui::draw_census::capture_runs(|| {
            let mut f = DrawFrame::new(&context, Painter::recording());
            nj_gfx::gfx::without_frame_clear(|| Screen::<TestHost>::draw(&mut s, &mut f));
        });
    });
    (prims, runs)
}

/// What a Home with no rows declares: the failed read-out over the page, *Try again* at rest.
fn failed_home_frame() -> Vec<crate::ui::draw_census::Prim> {
    let mut state = crate::catalog_fetch::PmsState::default();
    let adapter = std::sync::Arc::new(crate::catalog_fetch::PmsAdapter::default());
    crate::catalog_fetch::seed_for_test(&mut state, &adapter, 0, crate::catalog_fetch::HubState::Failed);
    let snapshot = crate::catalog_fetch::hubs_snapshot(&state);
    let view = snapshot.view();
    let mut s = screen(view);
    let _ = step(&mut s, view, None, &ScreenEvent::Tick(Tick::default()));
    let context = cx(view, None);
    crate::ui::draw_census::capture_prims(|| {
        let mut f = DrawFrame::new(&context, Painter::recording());
        nj_gfx::gfx::without_frame_clear(|| Screen::<TestHost>::draw(&mut s, &mut f));
    })
}

#[test]
fn home_draws_on_the_worn_theme_modes_ground() {
    let _serial = nj_base::testlock::serial();
    let ember = theme::Ground::of(Mode::Ember, theme::DEFAULT_ACCENT, false);
    let (black_prims, black_runs) = home_frame();
    assert!(declares(&black_prims, theme::surface_app()), "Black: the hero feathers into the black page");
    assert!(!declares(&black_prims, ember.page) && !black_runs.iter().any(|r| r.ink[..3] == ember.text[..3]),
        "Black draws nothing of Ember's");
    let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, Mode::Ember, false, false);
    let (prims, runs) = home_frame();
    assert!(declares(&prims, ember.page), "the hero feathers into Ember's page");
    assert!(!declares(&prims, theme::Ground::BLACK.page), "nothing feathers into Black's");
    assert!(runs.iter().any(|r| r.ink[..3] == ember.text[..3]), "the row titles are Ember's ink");
    assert!(!runs.iter().any(|r| r.ink[..3] == [1.0; 3]), "no title is left in Black's white");
}

/// **Home's read-out pill rests on the worn mode's face**: Black's idle face under Black, Ember's
/// under Ember, and nothing of Black's left on Ember's page.
#[test]
fn homes_read_out_rests_on_the_worn_modes_control_face() {
    let _serial = nj_base::testlock::serial();
    let idle = || crate::ui::widgets::ControlPalette::default().idle_for_test();
    let black = idle();
    assert!(declares(&failed_home_frame(), black), "Black: the pill rests on Black's face");
    let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, Mode::Ember, false, false);
    let ember = idle();
    assert_ne!(ember[..3], black[..3], "Ember keys the idle face off its own page");
    let prims = failed_home_frame();
    assert!(declares(&prims, ember), "the pill rests on Ember's face");
    assert!(!declares(&prims, black), "and on nothing of Black's");
}
