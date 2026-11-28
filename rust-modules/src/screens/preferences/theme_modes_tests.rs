//! theme-modes slice: the Theme mode picker lists Litefin's dark modes in its order, and every
//! name fits its row in every shipped language.
use super::*;
use nj_platform::i18n::{language_on_this_thread_for_test, Preference, SHIPPED};

#[test]
fn the_theme_mode_picker_lists_the_dark_modes_and_fits_in_every_language() {
    let field = PickerKind::Ui("theme_mode");
    {
        let _en = language_on_this_thread_for_test(Preference::En);
        let names: Vec<_> = field_options(field, Quality::Original, DirectPlayMode::Auto, None).into_iter().map(|(n, _)| n).collect();
        assert_eq!(names, ["Black (OLED)", "Ambient Glow", "Ember", "Sunset", "Nocturne", "Abyss", "Cyberpunk", "Tinted",
            "Dark Classic"]);
    }
    let mut out = Vec::new();
    for language in SHIPPED {
        let _guard = language_on_this_thread_for_test(language);
        let options = field_options(field, Quality::Original, DirectPlayMode::Auto, None);
        out.extend(picker::option_fit_failures_for_test(options, &Value::Ui("theme_mode", 0), &format!("{} theme mode", language.tag())));
    }
    crate::ui::table::assert_no_fit_failures(&out);
}
