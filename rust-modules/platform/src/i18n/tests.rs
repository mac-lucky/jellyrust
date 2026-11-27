use super::*;
#[test]
fn the_webos_release_line_reads_unknown_rather_than_inventing_a_release() {
    let known = crate::tv::device::Info { release: "4.10.2".into(), major: 4, ..Default::default() };
    assert_eq!(webos_release_line(&known), "webOS 4.10.2");
    assert_eq!(webos_release_line(&crate::tv::device::Info::default()), msg::browse_diagnostics_unknown_os());
}
#[test]
fn locale_resolution_separates_language_from_formatting() {
    let regional = LocaleContext::resolve(Preference::System, Some("en-GB"), None, None, None);
    assert_eq!(regional.format_locale(), "en-GB");
    assert_eq!(regional.date(2026, 9, 27).as_deref(), Some("27/09/2026"));
    assert_eq!(regional.day_month(9, 27).as_deref(), Some("27/09"));
    assert_eq!(regional.day_month(2, 29).as_deref(), Some("29/02"));
    assert_eq!(regional.day_month(13, 1), None);
    let cx = LocaleContext::resolve(
        Preference::Be,
        Some("es-ES"),
        Some("de-DE"),
        Some("24"),
        None,
    );
    assert_eq!(cx.format_locale(), "de-DE");
    assert_eq!(cx.language(), Language::Be);
    assert_eq!(cx.preference(), Preference::Be);
    assert_eq!(cx.number(12345), "12.345");
    assert_eq!(cx.decimal(45, 1), "4,5");
    assert_eq!(cx.clock(), Clock::H24);
    assert_eq!(cx.date(2026, 9, 27).as_deref(), Some("27.09.2026"));
    assert_eq!(cx.day_month(9, 27).as_deref(), Some("27.09."));
    assert_eq!(
        LocaleContext::resolve(Preference::System, Some("es_MX"), None, None, None).language(),
        Language::Es
    );
    assert_eq!(
        LocaleContext::resolve(Preference::System, None, None, None, Some("be_BY.UTF-8"))
            .language(),
        Language::Be
    );
    assert_eq!(
        LocaleContext::resolve(Preference::System, None, None, None, Some("ru_RU.UTF-8"))
            .language(),
        Language::Ru
    );
    for tag in ["fr-FR", "be-Latn", "ru-Latn", "pl-Cyrl", "garbage\r\nheader", "C"] {
        assert_eq!(
            LocaleContext::resolve(Preference::System, Some(tag), None, None, None).language(),
            Language::En
        );
    }
}
#[test]
fn plural_rules_follow_the_message_language() {
    let be = LocaleContext::resolve(Preference::Be, None, Some("en-US"), None, None);
    for n in [1, 21, 101] {
        assert_eq!(be.plural(n), PluralCategory::One);
    }
    for n in [2, 3, 4, 22, 103] {
        assert_eq!(be.plural(n), PluralCategory::Few);
    }
    for n in [0, 5, 11, 12, 14, 20, 111] {
        assert_eq!(be.plural(n), PluralCategory::Many);
    }
    let mut fraction = Decimal::from(15);
    fraction.multiply_pow10(-1);
    assert_eq!(be.plural.category_for(&fraction), PluralCategory::Other);
    let es = LocaleContext::resolve(Preference::Es, None, None, None, None);
    assert_eq!(es.plural(1), PluralCategory::One);
    assert_eq!(es.plural(2), PluralCategory::Other);
    assert_eq!(es.plural(1_000_000), PluralCategory::Many);
    // Russian shares Belarusian's East-Slavic cardinal rules.
    let ru = LocaleContext::resolve(Preference::Ru, None, Some("en-US"), None, None);
    for n in [1, 21, 101] {
        assert_eq!(ru.plural(n), PluralCategory::One);
    }
    for n in [2, 3, 4, 22, 103] {
        assert_eq!(ru.plural(n), PluralCategory::Few);
    }
    for n in [0, 5, 11, 12, 14, 20, 111] {
        assert_eq!(ru.plural(n), PluralCategory::Many);
    }
}

#[test]
fn belarusian_library_count_messages_render_the_reviewed_forms() {
    let locale = LocaleContext::resolve(Preference::Be, None, Some("en-GB"), None, None);
    for (count, expected) in [
        (1, "1 фільм"),
        (2, "2 фільмы"),
        (5, "5 фільмаў"),
        (11, "11 фільмаў"),
        (21, "21 фільм"),
    ] {
        assert_eq!(msg::browse_person_films_in(&locale, count), expected);
    }
}
#[test]
fn a_polish_television_selects_polish_with_polish_formatting() {
    let tv = LocaleContext::resolve(Preference::System, Some("pl-PL"), None, None, None);
    assert_eq!(tv.language(), Language::Pl);
    assert_eq!(tv.format_locale(), "pl-PL");
    assert_eq!(tv.date(2026, 9, 27).as_deref(), Some("27.09.2026"));
    assert_eq!(tv.decimal(45, 1), "4,5");
    assert_eq!(
        LocaleContext::resolve(Preference::System, None, None, None, Some("pl_PL.UTF-8")).language(),
        Language::Pl
    );
    let chosen = LocaleContext::resolve(Preference::Pl, Some("en-US"), None, None, None);
    assert_eq!((chosen.language(), chosen.format_locale()), (Language::Pl, "pl-PL"));
    assert_eq!(Preference::from_tag(Preference::Pl.tag()), Preference::Pl);
    assert_eq!(Preference::Pl.native_name(), "Polski");
    let _guard = nj_base::testlock::serial();
    let previous = saved_preference_for_test(Preference::Pl);
    assert_eq!(saved_preference(), Preference::Pl);
    saved_preference_for_test(previous);
}
#[test]
fn polish_plurals_follow_the_cldr_one_few_many_rule() {
    let pl = LocaleContext::resolve(Preference::Pl, None, None, None, None);
    for (n, category) in [
        (1, PluralCategory::One),
        (2, PluralCategory::Few),
        (5, PluralCategory::Many),
        (12, PluralCategory::Many),
        (22, PluralCategory::Few),
        (25, PluralCategory::Many),
        (101, PluralCategory::Many),
        (0, PluralCategory::Many),
    ] {
        assert_eq!(pl.plural(n), category, "{n}");
    }
    for (count, expected) in [
        (1, "1 film"),
        (2, "2 filmy"),
        (5, "5 filmów"),
        (12, "12 filmów"),
        (22, "22 filmy"),
        (25, "25 filmów"),
        (101, "101 filmów"),
    ] {
        assert_eq!(msg::browse_person_films_in(&pl, count), expected);
    }
}
#[test]
fn settings_replies_are_typed_and_refusals_do_not_look_like_success() {
    let s=parse_reply(r#"{"returnValue":true,"settings":{"localeInfo":{"locales":{"UI":"be_BY","FMT":"es-ES"},"clock":"12"}}}"#).unwrap();
    assert_eq!(s.ui.as_deref(), Some("be-BY"));
    assert_eq!(s.fmt.as_deref(), Some("es-ES"));
    assert_eq!(s.clock.as_deref(), Some("12"));
    for s in [
        "",
        "not json",
        r#"{"returnValue":false}"#,
        r#"{"returnValue":true,"settings":{}}"#,
    ] {
        assert!(parse_reply(s).is_none());
    }
    assert!(normalize("es-ES\r\nX-Test: injected").is_none());
    assert!(normalize("POSIX").is_none());
}
/// Each weight of the UI chain draws every catalog glyph: Poppins for Latin, Inter (the second
/// link, `gfx/text.rs`) for the Belarusian and Russian Cyrillic Poppins lacks.
#[test]
fn all_catalog_glyphs_exist_in_both_weights_of_the_shipped_chain() {
    for names in [["appfont.ttf", "appfont-inter.ttf"], ["appfont-bold.ttf", "appfont-inter-bold.ttf"]] {
        let covs = names.map(|n| nj_base::fontcov::shipped(n).as_ref().unwrap());
        for s in msg::CORPUS.iter().copied().chain(["ІіЎўЁё’"]) {
            for ch in s.chars().filter(|c| !c.is_control()) {
                assert!(
                    covs.iter().any(|c| c.contains(ch as u32)),
                    "{names:?}: missing {ch:?} U+{:04X}",
                    ch as u32
                );
            }
        }
    }
}

#[test]
fn pseudo_locale_exercises_expansion_without_changing_arguments() {
    let mut cx = LocaleContext::resolve(Preference::En, None, None, None, None);
    cx.language = Language::Pseudo;
    let text = msg::core_shared_by_in(&cx, "name {literal}");
    assert!(text.starts_with("[!! "));
    assert!(text.contains("name {literal}"));
    assert!(msg::core_system_default_in(&cx).len() > "System default".len());
    assert!(!msg::settings_language_contribute_body_in(&cx).contains("github.com"),
        "only the guide caption belongs to the translated catalog, never its address");
}
