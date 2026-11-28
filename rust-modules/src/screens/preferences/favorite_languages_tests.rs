//! subtitle-features slice: Favorite Languages' page, its save, and the pickers it narrows.
use super::*;
use crate::ui::table::TableView;
use nj_machine::machine::Stamped;
use nj_machine::present::Present;
use nj_platform::i18n::{language_on_this_thread_for_test, Preference, SHIPPED};

fn culture(code: &str, name: &str) -> Culture {
    Culture { code: code.into(), name: name.into() }
}

fn cultures() -> Vec<Culture> {
    vec![culture("ger", "German"), culture("eng", "English"), culture("jpn", "Japanese"), culture("pol", "Polish")]
}

fn labels(cultures: &[Culture], favorites: &[String]) -> Vec<(String, Option<bool>)> {
    let mut form: FormTable<LangId, LangAct, SettingsPage> = FormTable::new(BAND);
    form.set(lang_form(cultures, favorites, false, false), None);
    form.table.sections.iter().flat_map(|s| s.rows.iter()).map(|r| (r.label.clone(), r.toggle)).collect()
}

/// One switch per culture, on for a favourite; a favourite the server no longer lists keeps a row;
/// a switch adds its language at the end or takes it out.
#[test]
fn the_page_switches_each_language() {
    let favorites = vec!["pol".to_string(), "kor".to_string()];
    assert_eq!(labels(&cultures(), &favorites), [("German".into(), Some(false)), ("English".into(), Some(false)),
        ("Japanese".into(), Some(false)), ("Polish".into(), Some(true)), ("kor".into(), Some(true))]);
    assert_eq!(toggled(&favorites, "eng"), ["pol", "kor", "eng"]);
    assert_eq!(toggled(&favorites, "pol"), ["kor"]);
}

/// The language pickers keep the server's order. While Favorite Languages is not empty they show
/// Litefin's favourites view: No preference, the favourites and the checked language, with the
/// Show all row (how many there are in all), which lists them all; with none picked, or every one
/// a favourite, all of them and no such row.
#[test]
fn favorite_languages_narrow_the_language_pickers() {
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("favorite-languages-pickers");
    let prefs = AudioPreferences { cultures: std::sync::Arc::new(cultures()), ..AudioPreferences::default() };
    let options = |field| field_options(field, Quality::Original, DirectPlayMode::Auto, Some(&prefs));
    let names = |options: &[(String, Value)]| options.iter().map(|(label, _)| label.clone()).collect::<Vec<_>>();
    let narrowed = super::super::picker::narrowed_for_test;
    let _language = language_on_this_thread_for_test(Preference::En);
    let none = Value::Language(String::new());
    let no_preference = nj_platform::i18n::msg::settings_audio_no_preference();
    let today = options(PickerKind::AudioLanguage);
    assert_eq!(names(&today)[1..], ["German", "English", "Japanese", "Polish"], "the server's order");
    assert_eq!(narrowed(today.clone(), &none, &[], false), (today.clone(), None), "no favourites: all, no Show all row");
    let favorites = ["pol".to_string(), "eng".to_string()];
    for field in [PickerKind::AudioLanguage, PickerKind::SubtitleLanguage, PickerKind::AudioFallback(0)] {
        let all = options(field);
        let (shown, row) = narrowed(all.clone(), &none, &favorites, false);
        assert_eq!(names(&shown), [no_preference, "English", "Polish"], "{field:?}");
        assert_eq!(row, Some((5, false)), "{field:?}");
        assert_eq!(narrowed(all.clone(), &none, &favorites, true), (all.clone(), Some((5, true))), "{field:?}: Show all");
        let (shown, _) = narrowed(all, &Value::Language("jpn".into()), &favorites, false);
        assert_eq!(names(&shown), [no_preference, "English", "Japanese", "Polish"], "{field:?}: the checked one stays");
    }
    let every: Vec<String> = cultures().into_iter().map(|c| c.code).collect();
    assert_eq!(narrowed(today.clone(), &none, &every, false).1, None, "nothing left out: no Show all row");
}

/// The Show all row of a narrowed language picker, either way round, fits in every shipped language.
#[test]
fn the_show_all_row_fits_in_every_language() {
    let _g = nj_base::testlock::serial();
    let mut out = Vec::new();
    let options = vec![(String::from("Polish"), Value::Language("pol".into()))];
    for language in SHIPPED {
        let _language = language_on_this_thread_for_test(language);
        for shown in [false, true] {
            out.extend(super::super::picker::show_all_fit_failures_for_test(options.clone(), &Value::Language(String::new()),
                (488, shown), &format!("{} show all={shown}", language.tag())));
        }
    }
    crate::ui::table::assert_no_fit_failures(&out);
}

fn effects(page: &mut FavoriteLanguagesPage, key: u32) -> Vec<Stamped<InnerHost>> {
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
    page.activate(key, &mut fx);
    out
}

/// A switch writes the whole list through `PreferenceCmd::FavoriteLanguages` (its durable write is
/// `app::preferences`' test) and shows its flip at once.
#[test]
fn a_switch_writes_the_list_and_shows_its_flip() {
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("favorite-languages-switch");
    let mut page = FavoriteLanguagesPage::new(EntryId(0));
    let prefs = AudioPreferences { cultures: std::sync::Arc::new(cultures()), ..AudioPreferences::default() };
    page.txn.snapshot = Some(PreferenceRequest::fixture_for_test("https://server.invalid", "user", prefs).1);
    page.rebuild();
    let codes = effects(&mut page, 3).into_iter().find_map(|e| match e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::FavoriteLanguages { codes, reply })) => Some((codes, reply)),
        _ => None,
    });
    let (codes, _reply) = codes.expect("a write");
    assert_eq!(codes, ["pol"]);
    assert_eq!(page.state.rows[3], ("pol".to_string(), true), "shown before the receipt");
    assert!(page.state.io.busy && effects(&mut page, 1).is_empty(), "one switch at a time");
}

/// The page's rows and header, and the Display row's read-out of every count, fit in every
/// shipped language.
#[test]
fn the_favorite_languages_page_and_row_fit_in_every_language() {
    let _g = nj_base::testlock::serial();
    let mut out = Vec::new();
    let w = RouteLayout::panel().sectioned_table().w;
    for language in SHIPPED {
        let _language = language_on_this_thread_for_test(language);
        let tag = language.tag();
        out.extend(fit_failures_for_test(&cultures(), &["pol".into()], &format!("{tag} favorite languages")));
        for line in [nj_platform::i18n::msg::settings_subtitle_features_favorite_languages_detail()] {
            if RouteLayout::panel_subtitle(line).with_measure(&nj_base::fontcov::advances::ShippedMeasure).truncates(RouteLayout::panel().narrative.w) {
                out.push(format!("{tag}: {line:?} is cut"));
            }
        }
        for n in [0usize, 1, 2, 5, 22, 120] {
            let prefs = crate::catalog::session::UiPrefs { favorite_languages: (0..n).map(|i| format!("l{i}")).collect(), ..Default::default() };
            let section = crate::ui::table::Section::new("").row(super::super::super::ui_pref_rows::row("favorite_languages").unwrap().table_row(&prefs));
            let mut table = TableView::new();
            super::super::super::family::style_page_table(&mut table);
            table.set_sections(vec![section], 0, false);
            out.extend(table.app_fit_failures(w, &format!("{tag} Favorite languages={n}")));
        }
    }
    crate::ui::table::assert_no_fit_failures(&out);
}
