//! **Every Settings row's title and sub-line fits its row, in every shipped language.**
//!
//! A table row elides both lines to its label column (`TableView::label_width`), so a translation
//! that is a few characters too long does not break anything a unit test would notice — it just
//! ends in `…` on the television. The Belarusian root shipped exactly that way ("Неабавязковыя
//! справаздачы, звесткі пра прыватнасць і лака…"), invisible in the simulator because its newer
//! SDL_ttf sums fractional advances while the device rounds each glyph to a whole pixel.
//! [`nj_base::fontcov::advances::ShippedMeasure`] measures the shipped faces the device's way, so
//! these assertions are about the television, not the Mac. The Legal notices and Privacy & data
//! pages carry the same guard in their own modules (`legal.rs`, `consent_text_fit_tests.rs`).

use super::*;
use nj_base::fontcov::advances::ShippedMeasure;
use nj_platform::i18n::{language_on_this_thread_for_test, SHIPPED};
use crate::ui::route_screen::RouteLayout;
use crate::ui::table::{TableStyle, TableView};

/// The app-owned findings for `table` at the width it is drawn at: the category list's for the
/// root (each label beside its icon), the content panel's for a page. The root's descriptions are
/// not in its rows: they are the content panel's subtitle while their category is focused, which
/// wraps to two lines and must not be cut there.
fn overflowing(page: &str, table: &TableView, out: &mut Vec<String>) {
    let layout = RouteLayout::panel();
    let frame_w = match table.style() {
        TableStyle::Menu => layout.menu_table().w,
        _ => layout.sectioned_table().w,
    };
    // Most variants below change one row of one page, so the other pages come back identical; a
    // table already graded clean at these widths is not measured again (the test took ~130 s
    // without this). Only clean results are kept, so every failure is still reported by name.
    thread_local!(static CLEAN: std::cell::RefCell<std::collections::HashSet<String>> = Default::default());
    let key = format!("{}|{}|{}", frame_w, layout.narrative.w, table.fit_key());
    if CLEAN.with(|c| c.borrow().contains(&key)) {
        return;
    }
    let before = out.len();
    out.extend(table.app_fit_failures(frame_w, page));
    if table.style() == TableStyle::Menu {
        for row in table.sections.iter().flat_map(|s| s.rows.iter()) {
            if RouteLayout::panel_subtitle(&row.detail).with_measure(&ShippedMeasure).truncates(layout.narrative.w) {
                out.push(format!("{page}: description {:?} is cut at the subtitle's line cap", row.detail));
            }
        }
    }
    if out.len() == before {
        CLEAN.with(|c| c.borrow_mut().insert(key));
    }
}

/// The baseline `CategoryInputs` each variant below changes one field of (a sum over fields, not
/// a product).
fn base_inputs() -> CategoryInputs {
    CategoryInputs {
        signed_in: true, multi_user: true, library_count: 0,
        auto_sign_in: false, trailer_autoplay: true,
        language: nj_platform::i18n::Preference::System, plaintext: Vec::new(),
        ui_rows: UI_PREF_ROWS, ui: vec![Default::default(); UI_PREF_ROWS.len()],
        account: Vec::new(), account_retry: false, seerr: Default::default(), mdblist: Default::default(),
        pin: Some(true),
    }
}

/// Home's and Details' account rows for `prefs`: every row either page lists, at once (their keys
/// are distinct), so one sweep reads all of them.
fn account_rows(prefs: &crate::jf::preferences::AudioPreferences, busy: bool) -> Vec<super::super::preferences::AccountRow> {
    let mut rows = super::super::preferences::account_rows(SettingsCategory::Home, Some(prefs), busy);
    rows.extend(super::super::preferences::account_rows(SettingsCategory::Details, Some(prefs), busy));
    rows
}

/// Every category page `inputs` builds, through the real [`category_form`] in the page's own
/// style, and the root's list of them (icons and all) through [`root_form`].
fn overflowing_pages(tag: &str, inputs: &CategoryInputs, out: &mut Vec<String>) {
    for c in SettingsCategory::ALL {
        let mut form = FormTable::<RowId, Action, SettingsPage>::new(super::super::registry::BAND);
        super::super::family::style_page_table(&mut form.table);
        form.set(category_form(c, inputs), None);
        overflowing(&format!("{tag} {c:?}"), &form.table, out);
    }
    let mut root = FormTable::<SettingsCategory, (), SettingsPage>::new(super::super::registry::BAND);
    root.table.compact = false;
    root.table.set_style(ROOT_STYLE);
    root.set(root_form(&listed_categories(inputs, false)), None);
    overflowing(&format!("{tag} root"), &root.table, out);
}

/// The Settings root, with its icons, every category page in every `CategoryInputs` shape, and the
/// Language page, through the real builders.
#[test]
fn every_settings_row_fits_its_column_in_every_language() {
    let mut out = Vec::new();
    let _seerr = super::super::ui_pref_rows::list_seerr_rows_for_test();
    for language in SHIPPED {
        let _guard = language_on_this_thread_for_test(language);
        let tag = language.tag();
        overflowing(&format!("{tag} root (signed out)"), &RootPage::new(EntryId(0), test_support::cx(None).views).form.table, &mut out);
        overflowing(&format!("{tag} language"), &LanguagePage::new(EntryId(0)).form.table, &mut out);
        // every category listed, so every one of their descriptions is checked as a subtitle
        let mut all = FormTable::<SettingsCategory, (), SettingsPage>::new(super::super::registry::BAND);
        all.table.compact = false;
        all.table.set_style(ROOT_STYLE);
        all.set(root_form(&SettingsCategory::ALL), None);
        overflowing(&format!("{tag} every category"), &all.table, &mut out);

        overflowing_pages(&format!("{tag} signed in"), &base_inputs(), &mut out);
        overflowing_pages(&format!("{tag} signed out"), &CategoryInputs { signed_in: false, ..base_inputs() }, &mut out);
        overflowing_pages(&format!("{tag} one user"), &CategoryInputs { multi_user: false, ..base_inputs() }, &mut out);
        for auto_sign_in in [true, false] {
            overflowing_pages(&format!("{tag} auto_sign_in={auto_sign_in}"),
                &CategoryInputs { auto_sign_in, ..base_inputs() }, &mut out);
        }
        for trailer_autoplay in [true, false] {
            overflowing_pages(&format!("{tag} trailer_autoplay={trailer_autoplay}"),
                &CategoryInputs { trailer_autoplay, ..base_inputs() }, &mut out);
        }
        for &library_count in &[0i64, 1, 88] {
            overflowing_pages(&format!("{tag} library_count={library_count}"),
                &CategoryInputs { library_count, ..base_inputs() }, &mut out);
        }
        for language_pref in LANGUAGES {
            overflowing_pages(&format!("{tag} language={language_pref:?}"),
                &CategoryInputs { language: language_pref, ..base_inputs() }, &mut out);
        }
        // each UI preference's every value
        for (i, row) in UI_PREF_ROWS.iter().enumerate() {
            for v in 0..row.choice().map_or(2, |o| o.len()) as u8 {
                let mut ui = vec![crate::catalog::session::UiPrefs::default(); UI_PREF_ROWS.len()];
                (row.set)(&mut ui[i], v);
                overflowing_pages(&format!("{tag} {}={v}", row.key), &CategoryInputs { ui, ..base_inputs() }, &mut out);
            }
        }
        // The rows saved to the Jellyfin account (account slice), each switch both ways, with and
        // without the library lists, and the Retry of a failed load.
        let library = |id: &str| crate::jf::preferences::Library { id: id.into(), name: "Films".into(), kind: Some("movies".into()) };
        for on in [true, false] {
            let prefs = crate::jf::preferences::AudioPreferences { hide_played_in_latest: on, display_missing_episodes: on,
                libraries: std::sync::Arc::new(vec![library("aaaa")]), groupable: std::sync::Arc::new(vec![library("aaaa")]),
                ..Default::default() };
            overflowing_pages(&format!("{tag} account on={on}"), &CategoryInputs { account: account_rows(&prefs, false), ..base_inputs() }, &mut out);
        }
        overflowing_pages(&format!("{tag} account busy"),
            &CategoryInputs { account: account_rows(&Default::default(), true), ..base_inputs() }, &mut out);
        overflowing_pages(&format!("{tag} account retry"), &CategoryInputs { account_retry: true, ..base_inputs() }, &mut out);
        // A machine name is server text (exempt); the fallback "Server" and the detail and
        // toggle word beside either are app text.
        for named in [true, false] {
            for on in [true, false] {
                for connected in [true, false] {
                    overflowing_pages(&format!("{tag} plaintext named={named} on={on} connected={connected}"),
                        &CategoryInputs { plaintext: vec![PlaintextRowInput {
                            machine: ServerMachineId("machine".into()),
                            name: if named { "some-server-machine-name-that-is-very-long".into() }
                                  else { nj_platform::i18n::msg::settings_plaintext_server().into() },
                            named, on, connected,
                        }], ..base_inputs() }, &mut out);
                }
            }
        }
        // seerr-client slice: the Plugins page's Seerr row in each state it reports
        let set_up = crate::seerr::store::Stored { enabled: true, url: "https://seerr.example.org".into(), api_key: "k".into(), ..Default::default() };
        let connected = crate::seerr::Summary { version: "2.7.3".into(), viewer: None, images: crate::seerr::ImageSource::Tmdb };
        for (state, seerr) in [("off", super::super::seerr::Card::default()), ("untested", super::super::seerr::Card::of(&set_up, None)),
            ("connected", super::super::seerr::Card::of(&set_up, Some(Ok(connected)))),
            ("failed", super::super::seerr::Card::of(&set_up, Some(Err(crate::seerr::SeerrError::Unreachable))))] {
            overflowing_pages(&format!("{tag} seerr {state}"), &CategoryInputs { seerr, ..base_inputs() }, &mut out);
        }
        // mdblist slice: the Plugins page's MDBList row in each state it reports
        let keyed = crate::mdblist::store::Stored { enabled: true, api_key: "k".into(), hero_off: false };
        let account = crate::mdblist::Account { limit: Some(1000), used: Some(3) };
        for (state, mdblist) in [("off", super::super::mdblist::Card::default()),
            ("untested", super::super::mdblist::Card::of(&keyed, None)),
            ("connected", super::super::mdblist::Card::of(&keyed, Some(Ok(account)))),
            ("failed", super::super::mdblist::Card::of(&keyed, Some(Err(crate::mdblist::MdbError::BadKey))))] {
            overflowing_pages(&format!("{tag} mdblist {state}"), &CategoryInputs { mdblist, ..base_inputs() }, &mut out);
        }
    }
    crate::ui::table::assert_no_fit_failures(&out);
}

/// library-modes slice: the rows a page lists only under another view or static thumbnails (each
/// view's Items per row, Regenerate thumbnails) fit too, in every shipped language.
#[test]
fn the_library_modes_rows_fit_under_every_view() {
    use crate::catalog::session::ui_prefs::{save, LibraryThumbs, LibraryView};
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-modes-fit");
    let mut out = Vec::new();
    for language in SHIPPED {
        let _guard = language_on_this_thread_for_test(language);
        for view in LibraryView::LADDER {
            assert!(save(|p| { p.library_view = view; p.library_thumbs = LibraryThumbs::Static; }));
            overflowing_pages(&format!("{} {view:?}", language.tag()), &base_inputs(), &mut out);
        }
    }
    crate::ui::table::assert_no_fit_failures(&out);
}

/// The measure itself: whole pixels per glyph from each shipped face's own metrics, and a longer
/// string never measures narrower.
#[test]
fn the_shipped_measure_sums_whole_pixel_advances_like_the_device() {
    use nj_machine::machine::Measure;
    let m = ShippedMeasure;
    let a = m.width_str("Privacy & data", theme::size::CAPTION, false);
    let b = m.width_str("Privacy & data, and more", theme::size::CAPTION, false);
    assert!(a > 0.0 && b > a);
    assert_eq!(a.fract(), 0.0, "whole pixels per glyph");
    assert!(m.width_str("Прыватнасць", theme::size::CAPTION, false) > 0.0, "Cyrillic is mapped");
    assert!(m.width_str("Settings", theme::size::HEADLINE, true) > m.width_str("Settings", theme::size::HEADLINE, false),
        "the bold face is its own metrics");
}
