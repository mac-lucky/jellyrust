//! display-look slice: the Display page's new pickers list their options in Litefin's order and
//! every option fits its row in every shipped language.
use super::*;
use nj_platform::i18n::{language_on_this_thread_for_test, Preference, SHIPPED};

const PICKERS: [&str; 6] = ["text_scale", "icon_style", "icon_variant", "loader_style", "button_style", "focus_border_style"];

#[test]
fn the_display_look_pickers_list_litefins_options_and_fit_in_every_language() {
    {
        let _en = language_on_this_thread_for_test(Preference::En);
        let names = |key| field_options(PickerKind::Ui(key), Quality::Original, DirectPlayMode::Auto, None).into_iter()
            .map(|(n, _)| n).collect::<Vec<_>>();
        assert_eq!(names("loader_style"), ["Fading dots", "Pulsing dots", "Rotating ring", "Dual ring", "Orbital bead",
            "Satellite ring", "Triple gyro", "Dotted eclipse", "Crescent sweep", "Sonar aperture", "Push pulse", "Fading trio",
            "Morphing grid"], "the app's own default, then Litefin's twelve in its order");
        assert_eq!(names("button_style"), ["Theme accent", "Theme inverted", "White & black", "Black & white", "White & accent",
            "Black & accent", "Accent & white", "Accent & black"]);
        assert_eq!(names("focus_border_style"), ["Hidden", "Follow theme", "Inverted", "White", "Black"]);
        assert_eq!(names("icon_variant"), ["Dynamic (outlined/filled)", "Always outlined", "Always filled"]);
        assert_eq!(names("icon_style"), ["Default", "Material 3"]);
        let scales = names("text_scale");
        assert_eq!((scales.len(), scales[0].as_str(), scales[4].as_str(), scales[12].as_str()), (13, "80%", "Normal (100%)", "140%"));
    }
    let mut out = Vec::new();
    for language in SHIPPED {
        let _guard = language_on_this_thread_for_test(language);
        for key in PICKERS {
            let options = field_options(PickerKind::Ui(key), Quality::Original, DirectPlayMode::Auto, None);
            out.extend(picker::option_fit_failures_for_test(options, &Value::Ui(key, 0), &format!("{} {key}", language.tag())));
        }
    }
    crate::ui::table::assert_no_fit_failures(&out);
}
