//! theme-modes slice: Settings > Display's Theme Mode, Lighter Background and Override Theme Color
//! - stored as Litefin stores them, listed in Litefin's order and only where the mode offers them,
//! fitting in every shipped language, and the page drawn on the worn mode's ground and inks.
use super::*;
#[allow(unused_imports)]
use super::test_support::*;
use crate::catalog::session::ui_prefs::ThemeMode;
use crate::catalog::session::UiPrefs;
use crate::ui::theme::{self, Mode};
use nj_platform::i18n::{language_on_this_thread_for_test, SHIPPED};
use crate::ui::draw_census::declares;

/// The three settings are Litefin's keys' values: the mode by its name, both switches off by
/// default and stored as nothing; a light mode is kept as stored and drawn as itself (theme-light
/// slice), and a name Litefin never wrote reads as Black.
#[test]
fn the_theme_mode_settings_are_stored_as_litefin_stores_them() {
    let mut p = UiPrefs::default();
    assert_eq!((p.theme_mode, p.lighter_background, p.signature_accent), (ThemeMode::Black, false, false));
    assert_eq!(serde_json::to_string(&p).unwrap(), "{}", "the defaults store nothing");
    let names: Vec<_> = ThemeMode::LADDER.iter().map(|m| serde_json::to_string(m).unwrap()).collect();
    assert_eq!(names, [r#""black""#, r#""ambient""#, r#""ember""#, r#""sunset""#, r#""nocturne""#, r#""abyss""#,
        r#""cyberpunk""#, r#""tinted""#, r#""tinted-light""#, r#""classic-dark""#, r#""frost""#, r#""paper""#,
        r#""classic-light""#]);
    (p.theme_mode, p.lighter_background, p.signature_accent) = (ThemeMode::ClassicDark, true, true);
    let json = serde_json::to_string(&p).unwrap();
    assert_eq!(serde_json::from_str::<UiPrefs>(&json).unwrap(), p, "{json}");
    for unknown in [r#"{"theme_mode":"aurora"}"#, r#"{"theme_mode":7}"#] {
        assert_eq!(serde_json::from_str::<UiPrefs>(unknown).unwrap().theme_mode, ThemeMode::Black, "{unknown}");
    }
    let row = super::super::ui_pref_rows::row("theme_mode").unwrap();
    for (light, mode) in ["tinted-light", "frost", "paper", "classic-light"].into_iter().zip(Mode::LIGHT) {
        let mut p = serde_json::from_str::<UiPrefs>(&format!(r#"{{"theme_mode":"{light}"}}"#)).unwrap();
        assert_eq!(super::super::ui_pref_rows::theme_mode(p.theme_mode), mode, "{light} is drawn as itself");
        let at = Mode::ALL.iter().position(|m| *m == mode).unwrap();
        assert_eq!(usize::from((row.get)(&p)), at, "{light}: the picker reads it at Litefin's place");
        p.time_format = crate::catalog::session::ui_prefs::TimeFormat::H12;
        let saved = serde_json::to_string(&p).unwrap();
        assert!(saved.contains(&format!(r#""theme_mode":"{light}""#)), "another setting's write keeps {light}: {saved}");
    }
    let modes: Vec<_> = ThemeMode::LADDER.into_iter().map(super::super::ui_pref_rows::theme_mode).collect();
    assert_eq!(modes, Mode::ALL, "the stored modes and the theme's share Litefin's order");
}

/// Display lists Theme Mode first, then Theme color, the one switch the mode offers, and Rounded
/// corners (Litefin's order); Black offers neither switch, Tinted and Dark Classic Lighter
/// Background, the five modes with a signature colour Override Theme Color.
#[test]
fn the_display_page_lists_each_switch_only_where_the_mode_offers_it() {
    let _serial = nj_base::testlock::serial();
    let _session = scratch_session("theme-modes-display");
    // display-misc slice: its rows are its own test's
    let keys = || super::super::ui_pref_rows::rows_in(UI_PREF_ROWS, SettingsCategory::Display).map(|(_, r)| r.key)
        .filter(|k| !super::super::ui_pref_rows::display_misc_key(k)).collect::<Vec<_>>();
    assert_eq!(keys(), ["favorite_languages", "theme_mode", "theme_color", "rounded_corners", "time_format", "wol_on_startup", "wol_on_timeout", "wol_on_discovery", "wol_extended_wait", "wol_mac"], "Black");
    for (i, mode) in ThemeMode::LADDER.into_iter().enumerate() {
        assert!(crate::catalog::session::ui_prefs::save(|p| p.theme_mode = mode));
        let theme = Mode::ALL[i];
        let switch = if theme.offers_lighter() { Some("lighter_background") }
            else if theme.signature().is_some() { Some("signature_accent") } else { None };
        let mut want = vec!["favorite_languages", "theme_mode", "theme_color"];
        want.extend(switch);
        want.extend(["rounded_corners", "time_format", "wol_on_startup", "wol_on_timeout", "wol_on_discovery", "wol_extended_wait", "wol_mac"]);
        assert_eq!(keys(), want, "{mode:?}");
    }
    let row = super::super::ui_pref_rows::row("theme_mode").unwrap();
    assert_eq!(row.choice().map(<[_]>::len), Some(Mode::ALL.len()), "one label per mode");
    assert_eq!(row.activation(), RowKind::Nav(SettingsPage::Picker(PickerKind::Ui("theme_mode"))));
}

/// Every Display row fits its column in every shipped language, in every mode and with every
/// switch listed.
#[test]
fn the_display_rows_fit_in_every_language_and_mode() {
    let _listed = super::super::ui_pref_rows::list_seerr_rows_for_test();
    let frame_w = crate::ui::route_screen::RouteLayout::panel().sectioned_table().w;
    let mut out = Vec::new();
    for language in SHIPPED {
        let _guard = language_on_this_thread_for_test(language);
        for (v, mode) in ThemeMode::LADDER.into_iter().enumerate() {
            for on in [false, true] {
                let prefs = UiPrefs { theme_mode: mode, lighter_background: on, signature_accent: on, ..Default::default() };
                let inputs = CategoryInputs {
                    signed_in: true, multi_user: true, library_count: 0, auto_sign_in: false, trailer_autoplay: true,
                    language: nj_platform::i18n::Preference::System, plaintext: Vec::new(), ui_rows: UI_PREF_ROWS,
                    ui: vec![prefs; UI_PREF_ROWS.len()], account: Vec::new(), account_retry: false, seerr: Default::default(),
                    mdblist: Default::default(),
                };
                let mut form = FormTable::<RowId, Action, SettingsPage>::new(super::super::registry::BAND);
                super::super::family::style_page_table(&mut form.table);
                form.set(category_form(SettingsCategory::Display, &inputs), None);
                out.extend(form.table.app_fit_failures(frame_w, &format!("{} theme_mode={v} switches={on}", language.tag())));
            }
        }
    }
    crate::ui::table::assert_no_fit_failures(&out);
}

/// **The Display page stands on the worn mode**: recorded under Ember, the page's ground, its
/// dividers and control films are Ember's and its rows Ember's inks; under Black, none of Ember's
/// colours appear.
#[test]
fn the_display_page_draws_on_the_worn_theme_modes_ground_and_inks() {
    let _serial = nj_base::testlock::serial();
    let _session = scratch_session("theme-modes-draw");
    let frame = || {
        let mut s = surface_at(SettingsPage::Category(SettingsCategory::Display));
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
    };
    let ember = theme::Ground::of(Mode::Ember, theme::DEFAULT_ACCENT, false);
    let (black, black_runs) = frame();
    assert!(declares(&black, theme::Ground::BLACK.page) && !declares(&black, ember.page));
    assert!(!black_runs.iter().any(|r| r.ink[..3] == ember.text[..3] || r.ink[..3] == ember.text2[..3]));
    let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, Mode::Ember, false, false);
    let (prims, runs) = frame();
    assert!(declares(&prims, ember.page), "the page's ground is Ember's");
    assert!(declares(&prims, ember.divider) && declares(&prims, ember.action), "its dividers and control films are Ember's");
    let title = nj_platform::i18n::msg::settings_theme_modes_mode();
    assert!(runs.iter().any(|r| r.text == title && r.ink[..3] == ember.text[..3]), "the Theme mode row in Ember's ink");
    assert!(runs.iter().any(|r| r.ink[..3] == ember.text2[..3]), "a secondary line in Ember's secondary ink");
    assert!(!runs.iter().any(|r| r.text == title && r.ink[..3] == [1.0; 3]), "no row left in Black's white");
}
