//! **One navigation architecture, enforced structurally** (docs/settings-form.md, "Navigation").
//!
//! For every form page the Settings family mounts - the root (signed out, and signed in to a
//! multi-user account), each category page with a door, Playback, and Subtitles with a loaded
//! snapshot - and for every
//! `Nav` row of each, driven through the REAL dispatcher and focus engine: OK, RIGHT (rule 8) and a
//! pointer click each push exactly that row's destination, and BACK re-seats focus on the same
//! row. A page that grew a private submenu, or a `Nav` row whose activation path differs from its
//! siblings', fails here rather than on the television.
//!
//! The last test is the grep gate: no screen outside the family surface owns a `RoutePush`.

use super::composed_tests::{surface_opened, frame, opened, path, settle_frames, walk_to, SurfaceRig};
use super::*;
use super::test_support::*;
use crate::jf::preferences::{AudioPreferences, PreferenceRequest};
use crate::screens::registry;
use crate::ui::dispatch::Dispatcher;
use crate::ui::fixture::{key, tick};
use crate::ui::form::{FormTable, RowKind};
use nj_machine::machine::{Edge, InputEvent, InputKind, Source, Tick};
use crate::ui::screen::{Activate, Hover, Stop};

#[derive(Clone, Copy, Debug)]
enum Method { Ok, Right, Click }

/// `(key, dest)` of each `Nav` item of `form`.
fn nav_items<Id: PartialEq + Clone, A: Clone>(form: &FormTable<Id, A, SettingsPage>) -> Vec<(u32, SettingsPage)> {
    (0..form.table.n_rows() as usize).filter_map(|i| match form.binding_at(i)?.kind.clone() {
        RowKind::Nav(dest) => Some((form.key_at(i)?.0, dest)),
        _ => None,
    }).collect()
}

/// The segment a page adds to the surface's stack path.
fn segment(dest: SettingsPage) -> String {
    let mut s = String::new();
    dest.probe(&mut s);
    format!("/{s}:")
}

/// Drive `method` on the row `key` of the page the dispatcher is on.
fn activate(d: &mut Dispatcher<InnerHost>, rig: &mut SurfaceRig, id: EntryId, key_elem: u32, method: Method, ms: u32) {
    let focused = FocusKey { entry: id, elem: key_elem };
    match method {
        Method::Ok => frame(d, rig, ms, vec![key(Key::Ok, tick(ms))]),
        Method::Right => frame(d, rig, ms, vec![key(Key::Right, tick(ms))]),
        Method::Click => {
            let c = cx(None);
            let screen = &d.nav.entry(id).unwrap().inst.as_ref().unwrap().screen;
            let placed = screen.place(&key_elem, &c, At::Drawn).expect("the row has geometry");
            // No GL draw on the host: publish the row's real queried geometry to the real hit map.
            d.input.hit.fill(vec![Stop { key: focused, rect: placed.rect, rest_rect: placed.rest_rect,
                clip: placed.clip, hover: Hover::Focus, activate: Activate::Direct }]);
            d.input.hit.swap();
            d.input.hit.dpad_mode = false;
            let (x, y) = (placed.rect.cx(), placed.rect.cy());
            frame(d, rig, ms, vec![InputEvent { at: tick(ms), source: Source::Script, kind: InputKind::Pointer { x, y, hit: None } }]);
            frame(d, rig, ms + 16, vec![InputEvent { at: tick(ms + 16), source: Source::Script, kind: InputKind::Click { x, y, hit: None } }]);
        }
    }
}

/// Every `Nav` item of the page a fresh dispatcher (from `build`) stands on, by each method.
fn assert_every_nav_item_pushes_exactly_its_dest(label: &str, items: &[(u32, SettingsPage)],
    build: &dyn Fn() -> (Dispatcher<InnerHost>, SurfaceRig, EntryId))
{
    assert!(!items.is_empty(), "{label}: a form page with no Nav item proves nothing");
    for &(elem, dest) in items {
        for method in [Method::Ok, Method::Right, Method::Click] {
            let (mut d, mut rig, id) = build();
            let ms = settle_frames(&mut d, &mut rig, 16);
            // let the scroll spring bring the row on screen: a click needs its drawn geometry
            let ms = walk_to(&mut d, &mut rig, ms, elem);
            let mut ms = ms;
            for _ in 0..10 { ms = settle_frames(&mut d, &mut rig, ms); }
            let before = path(&d, id);
            activate(&mut d, &mut rig, id, elem, method, ms + 16);
            let after = path(&d, id);
            assert_eq!(after.matches(&segment(dest)).count(), 1,
                "{label}: {method:?} on key {elem} must push {dest:?}\n  before: {before}\n  after:  {after}");
            assert_eq!(after.matches('/').count(), before.matches('/').count() + 1,
                "{label}: {method:?} on key {elem} pushed exactly one page: {after}");
            let ms = settle_frames(&mut d, &mut rig, ms + 48);
            frame(&mut d, &mut rig, ms + 16, vec![key(Key::Back, tick(ms + 16))]);
            settle_frames(&mut d, &mut rig, ms + 16);
            let page_only = |p: String| p.split(" seats=").next().unwrap_or("").to_string();
            assert_eq!(page_only(path(&d, id)), page_only(before), "{label}: BACK from {dest:?} ({method:?}) pops to the same page");
            assert_eq!(d.focus(), Some(FocusKey { entry: id, elem }),
                "{label}: BACK from {dest:?} ({method:?}) re-seats the row that opened it");
        }
    }
}

fn root_items() -> Vec<(u32, SettingsPage)> {
    let page = RootPage::new(EntryId(0), crate::stores::browse::DirectoryView::empty_for_test());
    nav_items(&page.form)
}

/// The categories the root lists, in order.
fn listed() -> Vec<SettingsCategory> {
    let page = RootPage::new(EntryId(0), crate::stores::browse::DirectoryView::empty_for_test());
    (0..page.form.table.n_rows() as usize).filter_map(|i| page.form.id_at(i).copied()).collect()
}

/// **The root lists exactly the categories whose page has a row, in Litefin's order**: signed
/// out, the account-backed one (Account) is absent, Home and Details keep their local rows; signed
/// in to a multi-user account, Account joins them. Plugins is listed either way: its Seerr row
/// needs no sign-in, and so is Performance, whose rows are local (performance-fixed slice). The
/// categories no slice has given a row yet are never listed.
#[test]
fn the_root_lists_exactly_the_visible_categories_in_litefins_order() {
    use SettingsCategory as C;
    let _g = nj_base::testlock::serial();
    {
        let _sess = scratch_session("nav-structure-categories-out");
        assert_eq!(listed(), [C::Display, C::Layout, C::Home, C::Details, C::Sidebar, C::Osd, C::Player, C::Subtitles,
            C::Performance, C::Controls, C::Plugins, C::About, C::Debug]);
    }
    let _sess = multi_user_session("nav-structure-categories-in");
    assert_eq!(listed(), [C::Display, C::Layout, C::Home, C::Details, C::Sidebar, C::Osd, C::Player, C::Subtitles,
        C::Performance, C::Controls, C::Plugins, C::Account, C::About, C::Debug]);
    for hidden in [C::Libraries] {
        assert!(!listed().contains(&hidden), "{hidden:?} has no row for this user and must not be listed");
    }
    // every listed row carries its category's icon pair
    let page = RootPage::new(EntryId(0), crate::stores::browse::DirectoryView::empty_for_test());
    for (i, row) in page.form.table.sections.iter().flat_map(|s| &s.rows).enumerate() {
        let c = *page.form.id_at(i).unwrap();
        assert_eq!(row.icon, Some(c.icon()), "{c:?}");
        assert_eq!(row.label, c.title());
    }
}

/// **Every row the old pages held is reachable under its category**, row by row: each category
/// page's form (signed in to a multi-user account, the account loaded) lists it, and nothing is
/// listed twice across the pages.
#[test]
fn every_moved_row_is_reachable_under_its_category() {
    use super::super::family::PickerKind as K;
    use SettingsCategory as C;
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("nav-structure-moved-rows");
    let inputs = super::root_navigation_tests::inputs_for(true);
    let rows_of = |c: C| -> Vec<RowId> {
        let mut t = FormTable::<RowId, Action, SettingsPage>::new(registry::BAND);
        t.set(category_form(c, &inputs), None);
        (0..t.table.n_rows() as usize).filter_map(|i| t.id_at(i).cloned()).collect()
    };
    // display-misc slice: its rows stand at their own places (`ui_pref_rows`' own test)
    let older = |c: C| rows_of(c).into_iter()
        .filter(|r| !matches!(r, RowId::Ui(k) if super::super::ui_pref_rows::display_misc_key(k))).collect::<Vec<_>>();
    // display-look slice: Text scale and the icon rows before Theme mode, the loader, button and
    // border rows before Rounded corners
    assert_eq!(older(C::Display), [RowId::Language, RowId::Ui("favorite_languages"), RowId::Ui("text_scale"), RowId::Ui("icon_style"),
        RowId::Ui("icon_variant"), RowId::Ui("theme_mode"), RowId::Ui("theme_color"), RowId::Ui("loader_style"), RowId::Ui("button_style"),
        RowId::Ui("hide_unfocused_borders"), RowId::Ui("focus_border_style"), RowId::Ui("rounded_corners"),
        RowId::Ui("time_format"), RowId::Ui("wol_on_startup"), RowId::Ui("wol_on_timeout"), RowId::Ui("wol_on_discovery"),
        RowId::Ui("wol_extended_wait"), RowId::Ui("wol_mac")]);
    let ui = |c: C| super::super::ui_pref_rows::rows_in(UI_PREF_ROWS, c).map(|(_, r)| RowId::Ui(r.key));
    assert_eq!(rows_of(C::Display), [RowId::Language].into_iter().chain(ui(C::Display)).collect::<Vec<_>>());
    // connection-features slice: Litefin's Wake-on-LAN section, together and in its order
    let wol = [RowId::Ui("wol_on_startup"), RowId::Ui("wol_on_timeout"), RowId::Ui("wol_on_discovery"),
        RowId::Ui("wol_extended_wait"), RowId::Ui("wol_mac")];
    assert!(rows_of(C::Display).windows(wol.len()).any(|w| w == wol), "{:?}", rows_of(C::Display));
    assert_eq!(rows_of(C::Home), [RowId::Favourites].into_iter().chain(ui(C::Home)).collect::<Vec<_>>());
    assert_eq!(rows_of(C::Details), [RowId::TrailerAutoplay].into_iter().chain(ui(C::Details)).collect::<Vec<_>>());
    assert_eq!(rows_of(C::Controls), [RowId::RootBack].into_iter().chain(ui(C::Controls)).collect::<Vec<_>>());
    // profiles-library slice: Litefin's Profile PIN rows lead its Account tab
    assert_eq!(rows_of(C::Account), [RowId::RequirePin, RowId::ChangePin, RowId::AutoSignIn]);
    // controls-debug slice: Device specifications after About, as Litefin's About tab lists it
    assert_eq!(rows_of(C::About), [RowId::Privacy, RowId::Legal, RowId::About, RowId::DeviceInfo]);
    // mdblist slice: MDBList's door beside Seerr's; controls-debug slice: Skip Intro & Outro after them;
    // player-extras slice: Local Intros before it, as Litefin's tab lists the plugin before Skip Intro
    assert_eq!(rows_of(C::Plugins), [RowId::Seerr, RowId::MdbList, RowId::Ui("local_intros"), RowId::Ui("skip_intro_outro")]);
    // controls-debug slice: Litefin's Controls tab in its order, then the Debug tab's rows
    assert_eq!(rows_of(C::Controls), [RowId::RootBack, RowId::Ui("confirm_exit"), RowId::Ui("profiles_on_resume"), RowId::Ui("scroll_navigation"),
        RowId::Ui("focus_first_item"), RowId::Ui("remote_red"), RowId::Ui("remote_green"), RowId::Ui("remote_yellow"),
        RowId::Ui("remote_blue")]);
    assert_eq!(rows_of(C::Debug), ["debug_logs", "debug_overlay", "debug_overlay_width", "debug_overlay_height",
        "debug_overlay_position", "hud_mode", "hud_position"].map(RowId::Ui));
    // look-settings slice: Layout and Sidebar hold their local rows alone
    assert_eq!(rows_of(C::Layout), ui(C::Layout).collect::<Vec<_>>());
    assert_eq!(rows_of(C::Sidebar), ui(C::Sidebar).collect::<Vec<_>>());
    assert!(!rows_of(C::Layout).is_empty() && !rows_of(C::Sidebar).is_empty());
    assert!(rows_of(C::Libraries).is_empty());
    // performance-fixed slice: the Performance page is its local rows alone, in Litefin's order
    assert_eq!(rows_of(C::Performance), ["use_items_search", "vertical_scroll", "horizontal_scroll", "scroll_smoothing", "scroll_physics",
        "scroll_alignment", "library_page_size", "alpha_quick_jump", "only_blurhash_backdrop", "disable_card_scaling",
        "snap_large_scrolls", // home-layouts slice
        "disable_blurhash",
        // library-modes slice: Disable BlurHash in Library after Disable BlurHash, as in Litefin's tab
        "disable_library_blurhash", "disable_focus_restore", "disable_home_cache", "disable_library_cache"].map(RowId::Ui));
    // subtitles-osd slice: the Player OSD page is its local rows alone
    assert_eq!(rows_of(C::Osd), ui(C::Osd).collect::<Vec<_>>());
    assert_eq!(rows_of(C::Osd).len(), 30,
        "osd-features slice: six more; controls-debug slice: Colored buttons reveal OSD; playback-tech slice: OSD HDR darker white; \
         player-extras slice: Playback screen lock");
    let osd = rows_of(C::Osd);
    let at = |k: &'static str| osd.iter().position(|r| *r == RowId::Ui(k)).unwrap();
    assert_eq!(at("ok_shows_osd_only") + 1, at("colour_buttons_reveal"), "after OK shows OSD only, as in Litefin's tab");
    let prefs = AudioPreferences::default();
    let pickers = |kind, prefs| super::super::preferences::nav_items_for_test(kind, prefs).into_iter()
        .map(|(_, d)| d).collect::<Vec<_>>();
    use super::super::preferences::Kind;
    let p = SettingsPage::Picker;
    // The Playback page's UI preference pickers, between its local rows and the account's, except
    // Skip back length, which sits beside Skip forward length as in Litefin.
    let ui: Vec<_> = super::super::ui_pref_rows::rows_in(super::super::ui_pref_rows::UI_PREF_ROWS, C::Player)
        .filter(|(_, r)| r.choice().is_some() && r.key != "skip_back").map(|(_, r)| p(K::Ui(r.key))).collect();
    let local = [p(K::Quality), p(K::DirectPlay), p(K::NextEpisode), p(K::SkipInterval), p(K::Ui("skip_back")),
        p(K::InstantDpadSeeking), p(K::EpisodeNavigation), p(K::Voice)];
    // playback-features slice: then the three fallback languages, under a header of their own
    assert_eq!(pickers(Kind::Player, Some(&prefs)),
        [&local[..], &ui, &[p(K::AudioLanguage), p(K::DefaultAudioTrack), p(K::RememberAudio)],
            &[p(K::AudioFallback(0)), p(K::AudioFallback(1)), p(K::AudioFallback(2))]].concat());
    assert!(ui.contains(&p(K::Ui("resume_rewind"))) && ui.contains(&p(K::Ui("transcode_audio_codec"))), "{ui:?}");
    // subtitles-osd slice: Custom size and Absolute position under the picks they stand in for,
    // the Subtitles page's other UI preference pickers after them, then the account's
    let sub_ui: Vec<_> = super::super::ui_pref_rows::rows_in(super::super::ui_pref_rows::UI_PREF_ROWS, C::Subtitles)
        .filter(|(_, r)| r.choice().is_some() && !["subtitle_custom_size", "subtitle_custom_position", "subtitle_weight"].contains(&r.key))
        .map(|(_, r)| p(K::Ui(r.key))).collect();
    // osd-look slice: Font weight under the position as well
    let sub_local = [p(K::SubtitleSize), p(K::Ui("subtitle_custom_size")), p(K::SubtitlePosition),
        p(K::Ui("subtitle_custom_position")), p(K::Ui("subtitle_weight"))];
    assert_eq!(pickers(Kind::Subtitles, Some(&prefs)),
        [&sub_local[..], &sub_ui, &[p(K::SubtitleMode), p(K::SubtitleLanguage), p(K::RememberSubtitles)]].concat());
    assert!(sub_ui.contains(&p(K::Ui("subtitle_background"))) && sub_ui.contains(&p(K::Ui("ass_letter_spacing"))), "{sub_ui:?}");
    assert_eq!(pickers(Kind::Player, None), [&local[..], &ui].concat(), "the account rows wait for the account");
    assert_eq!(pickers(Kind::Subtitles, None), [&sub_local[..], &sub_ui].concat());

    // account slice: once the account loads, Home and the Details page list its rows under theirs
    let with_account = |c: C| -> Vec<RowId> {
        let inputs = CategoryInputs { account: account_rows_for(c), ..super::root_navigation_tests::inputs_for(true) };
        let mut t = FormTable::<RowId, Action, SettingsPage>::new(registry::BAND);
        t.set(category_form(c, &inputs), None);
        (0..t.table.n_rows() as usize).filter_map(|i| t.id_at(i).cloned()).collect()
    };
    let then = |head: RowId, c: C, account: &[RowId]| -> Vec<RowId> {
        [head].into_iter().chain(super::super::ui_pref_rows::rows_in(UI_PREF_ROWS, c).map(|(_, r)| RowId::Ui(r.key)))
            .chain(account.iter().cloned()).collect()
    };
    assert_eq!(with_account(C::Home), then(RowId::Favourites, C::Home, &[RowId::Account(16), RowId::Account(100),
        RowId::Account(101), RowId::Account(102), RowId::Account(103)]));
    assert_eq!(with_account(C::Details), then(RowId::TrailerAutoplay, C::Details, &[RowId::Account(17)]));
}

/// Every view and library of the account the structure tests load, and the Home/Details rows it
/// gives `c`.
fn account_prefs() -> AudioPreferences {
    let library = |id: &str, name: &str| crate::jf::preferences::Library { id: id.into(), name: name.into(), kind: Some("movies".into()) };
    AudioPreferences {
        libraries: std::sync::Arc::new(vec![library("aaaa0000aaaa0000aaaa0000aaaa0000", "Films"),
            library("bbbb0000bbbb0000bbbb0000bbbb0000", "Shows")]),
        groupable: std::sync::Arc::new(vec![library("aaaa0000aaaa0000aaaa0000aaaa0000", "Films")]),
        ..Default::default()
    }
}

fn account_rows_for(c: SettingsCategory) -> Vec<super::super::preferences::AccountRow> {
    super::super::preferences::account_rows(c, Some(&account_prefs()), false)
}

/// **Every picker's parent is the page that lists it**: a picker is pushed from exactly the
/// category its `parent()` names, so its BACK and its crumb land where its OK came from.
#[test]
fn every_pickers_parent_is_the_page_that_lists_it() {
    use super::super::family::PickerKind as K;
    use super::super::preferences::Kind;
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("nav-structure-picker-parents");
    let _seerr = super::super::ui_pref_rows::list_seerr_rows_for_test();
    let prefs = AudioPreferences::default();
    let mut seen = Vec::new();
    for kind in [Kind::Player, Kind::Subtitles] {
        let category = if kind == Kind::Player { SettingsCategory::Player } else { SettingsCategory::Subtitles };
        for (_, dest) in super::super::preferences::nav_items_for_test(kind, Some(&prefs)) {
            let SettingsPage::Picker(field) = dest else { panic!("{dest:?} is not a picker") };
            assert_eq!(field.parent(), SettingsPage::Category(category), "{field:?}");
            seen.push(field);
        }
    }
    // Playback and Subtitles mount their preference page (above), never a category page.
    for c in SettingsCategory::ALL.into_iter().filter(|c| Kind::of(*c).is_none()) {
        let inputs = CategoryInputs { account: account_rows_for(c), ..super::root_navigation_tests::inputs_for(true) };
        let mut t = FormTable::<RowId, Action, SettingsPage>::new(registry::BAND);
        t.set(category_form(c, &inputs), None);
        for (_, dest) in nav_items(&t) {
            match dest {
                SettingsPage::Picker(field) => {
                    assert_eq!(field.parent(), SettingsPage::Category(c), "{field:?}");
                    seen.push(field);
                }
                SettingsPage::Libraries(list) => {
                    assert_eq!(dest.parent(), Some(SettingsPage::Category(c)), "{list:?}");
                    // a Library order row opens the place picker of its own position
                    for (key, place) in super::super::preferences::library_nav_items_for_test(list, &account_prefs()) {
                        let SettingsPage::Picker(field @ K::LibraryPosition(i)) = place else { panic!("{place:?}") };
                        assert_eq!((key, field.parent()), (u32::from(i), dest), "{field:?}");
                        seen.push(field);
                    }
                }
                _ => {}
            }
        }
    }
    let mut all = vec![K::Quality, K::DirectPlay, K::SubtitleSize, K::SubtitlePosition, K::NextEpisode, K::SkipInterval,
        K::AudioLanguage, K::SubtitleMode, K::SubtitleLanguage, K::DefaultAudioTrack, K::RememberAudio,
        K::RememberSubtitles, K::InstantDpadSeeking, K::EpisodeNavigation, K::Voice,
        K::HidePlayedInLatest, K::DisplayMissingEpisodes, K::LibraryPosition(0), K::LibraryPosition(1),
        // playback-features slice
        K::AudioFallback(0), K::AudioFallback(1), K::AudioFallback(2)];
    // every Choice UI preference row opens its picker from its own category's page
    all.extend(UI_PREF_ROWS.iter().filter(|r| r.choice().is_some()).map(|r| K::Ui(r.key)));
    for &field in &all {
        assert_eq!(seen.iter().filter(|f| **f == field).count(), 1, "{field:?} is listed exactly once");
    }
    assert_eq!(seen.len(), all.len());
}

#[test]
fn every_root_nav_item_pushes_exactly_its_dest_signed_out() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("nav-structure-root-out");
    let items = root_items();
    assert!(items.iter().any(|(_, d)| *d == SettingsPage::Category(SettingsCategory::Player)), "{items:?}");
    assert_every_nav_item_pushes_exactly_its_dest("root (signed out)", &items, &opened);
}

#[test]
fn every_root_nav_item_pushes_exactly_its_dest_signed_in() {
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("nav-structure-root-in");
    let items = root_items();
    assert!(items.iter().any(|(_, d)| *d == SettingsPage::Category(SettingsCategory::Account)), "{items:?}");
    assert_every_nav_item_pushes_exactly_its_dest("root (signed in)", &items, &opened);
}

/// Every door of every category page that has one, through the real dispatcher.
#[test]
fn every_category_door_pushes_exactly_its_dest() {
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("nav-structure-category-doors");
    let inputs = super::root_navigation_tests::inputs_for(true);
    for c in [SettingsCategory::Display, SettingsCategory::Home, SettingsCategory::Controls, SettingsCategory::Plugins,
        SettingsCategory::About] {
        let mut t = FormTable::<RowId, Action, SettingsPage>::new(registry::BAND);
        t.set(category_form(c, &inputs), None);
        let items = nav_items(&t);
        assert_every_nav_item_pushes_exactly_its_dest(&format!("{c:?}"), &items, &|| surface_opened(SettingsPage::Category(c)));
    }
}

#[test]
fn every_playback_field_pushes_its_picker() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("nav-structure-playback");
    let items = super::super::preferences::nav_items_for_test(super::super::preferences::Kind::Player, None);
    assert_eq!(items.len(), 7 + 11 + 8 + 1 + 1,
        "the seven local rows, the player-settings slice's eleven pickers, the playback-look slice's eight, the \
        playback-features slice's one (signed out, the fallback languages have no culture list to pick from) and the \
        playback-tech slice's one: {items:?}");
    assert_every_nav_item_pushes_exactly_its_dest("playback", &items, &|| surface_opened(SettingsPage::Category(SettingsCategory::Player)));
}

#[test]
fn every_subtitles_field_pushes_its_picker() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("nav-structure-subtitles");
    let _signed_in = crate::jf::preferences::LiveSignInForTest::new("http://10.0.0.2:8096", "nav-structure-subtitles");
    let (request, snapshot) = PreferenceRequest::fixture_for_test("http://10.0.0.2:8096", "nav-structure-subtitles", AudioPreferences::default());
    let items = super::super::preferences::nav_items_for_test(super::super::preferences::Kind::Subtitles, Some(&AudioPreferences::default()));
    assert_eq!(items.len(), 5 + 12 + 5 + 2 + 3 + 3, "the five local and account pickers, the subtitles-osd slice's twelve, the \
        osd-look slice's five, the playback-look slice's two, the subtitle-features slice's three and the playback-tech \
        slice's three: {items:?}");
    assert_every_nav_item_pushes_exactly_its_dest("subtitles", &items, &|| {
        let (mut d, mut rig, id) = surface_opened(SettingsPage::Category(SettingsCategory::Subtitles));
        frame(&mut d, &mut rig, 32, vec![]);
        let Some(registry::PreferenceCmd::Load { reply, .. }) = rig.preference_commands.pop() else {
            panic!("the page asks its host for the load");
        };
        reply.send(registry::AccountPreferenceReply { request: Some(request.clone()), outcome: Ok(snapshot.clone()) }).unwrap();
        frame(&mut d, &mut rig, 48, vec![]);
        (d, rig, id)
    });
}

/// `page` opened through the real surface for a signed-in user whose account loads `prefs`: every
/// account load the pages of its trail ask for is answered.
fn signed_in_opened(page: SettingsPage, user: &str, prefs: &AudioPreferences) -> (Dispatcher<InnerHost>, SurfaceRig, EntryId) {
    let (request, snapshot) = PreferenceRequest::fixture_for_test("http://10.0.0.2:8096", user, prefs.clone());
    let (mut d, mut rig, id) = surface_opened(page);
    frame(&mut d, &mut rig, 32, vec![]);
    let loads = std::mem::take(&mut rig.preference_commands);
    assert!(!loads.is_empty(), "{page:?}: the account loads");
    for command in loads {
        let registry::PreferenceCmd::Load { reply, .. } = command else { panic!("{page:?}: only loads") };
        reply.send(registry::AccountPreferenceReply { request: Some(request.clone()), outcome: Ok(snapshot.clone()) }).unwrap();
    }
    frame(&mut d, &mut rig, 48, vec![]);
    (d, rig, id)
}

/// **The rows saved to the account push exactly their page** (account slice): Home's hide-watched
/// picker and its four library lists, the Details page's missing-episodes picker, and each
/// Library order row's place picker.
#[test]
fn every_account_row_pushes_exactly_its_dest() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("nav-structure-account");
    let user = "eeee0000eeee0000eeee0000eeee0000";
    let _signed_in = crate::jf::preferences::LiveSignInForTest::new("http://10.0.0.2:8096", user);
    let prefs = account_prefs();
    for c in [SettingsCategory::Home, SettingsCategory::Details] {
        let items: Vec<(u32, SettingsPage)> = account_rows_for(c).iter().map(|r| (ACCOUNT_KEY_BASE + r.key, r.dest)).collect();
        assert_eq!(items.len(), if c == SettingsCategory::Home { 5 } else { 1 }, "{c:?}");
        assert_every_nav_item_pushes_exactly_its_dest(&format!("{c:?} account"), &items,
            &|| signed_in_opened(SettingsPage::Category(c), user, &prefs));
    }
    let order = SettingsPage::Libraries(super::super::family::LibraryList::Order);
    let items = super::super::preferences::library_nav_items_for_test(super::super::family::LibraryList::Order, &prefs);
    assert_eq!(items.len(), 2);
    assert_every_nav_item_pushes_exactly_its_dest("library order", &items, &|| signed_in_opened(order, user, &prefs));
}

/// The Language page's Nav rows, driven through the real `RouteSurface` by OK (`Activate`) and
/// RIGHT. Not through the dispatcher like the other pages: the pushed `Contribute` page draws a QR
/// code, which the host test build has no GL context for.
#[test]
fn every_language_nav_item_pushes_exactly_its_dest() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("nav-structure-language");
    let items = nav_items(&LanguagePage::new(EntryId(0)).form);
    assert_eq!(items.iter().map(|(_, d)| *d).collect::<Vec<_>>(), [SettingsPage::Contribute]);
    for &(elem, dest) in &items {
        for method in [Method::Ok, Method::Right] {
            let mut surface = RouteSurface::new(EntryId(0), InstanceId(0), Family::Settings, SettingsPage::Language,
                crate::catalog_fetch::HubsSnapshot::empty_for_test().view());
            step(&mut surface, ScreenEvent::Mount, None);
            let focus = FocusKey { entry: EntryId(0), elem };
            let ev = match method {
                Method::Ok => ScreenEvent::Activate(elem),
                _ => ScreenEvent::Input(InputEvent { at: Tick::default(), source: Source::Sdl,
                    kind: InputKind::Key { key: Key::Right, sym: 0, wcode: 0, edge: Edge::Down, at_edge: true } }),
            };
            assert_eq!(surface.inner.top().unwrap().arg, SettingsPage::Language);
            let depth = surface.inner.depth();
            step(&mut surface, ev, Some(focus));
            assert_eq!(surface.inner.top().unwrap().arg, dest,
                "language: {method:?} on key {elem} must push exactly {dest:?}");
            assert_eq!(surface.inner.depth(), depth + 1, "language: {method:?} pushed exactly one page");
        }
    }
}

#[test]
fn every_legal_index_row_pushes_its_own_document() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("nav-structure-legal");
    let items = super::super::legal::nav_items_for_test();
    assert_eq!(items.len(), 6, "{items:?}");
    assert!(items.iter().all(|(_, d)| matches!(d, SettingsPage::Document(_))), "{items:?}");
    assert_every_nav_item_pushes_exactly_its_dest("legal index", &items, &|| surface_opened(SettingsPage::Legal));
}

/// **No page in the family owns a `RoutePush` but the family itself.** A picker (or any future
/// drill-down) is a stack page pushed through `Fx::Nav`; the surface's one push spring carries it.
/// A `RoutePush` field anywhere else in `screens/` is a private submenu coming back.
#[test]
fn only_the_family_surface_owns_a_route_push() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() { walk(&p, out); } else if p.extension().is_some_and(|e| e == "rs") { out.push(p); }
        }
    }
    let mut files = Vec::new();
    walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/screens"), &mut files);
    assert!(files.len() > 20, "the walk found the screens tree");
    let mut offenders = Vec::new();
    for file in files {
        let name = file.file_name().unwrap().to_string_lossy().into_owned();
        if name == "settings.rs" || name.contains("_tests") || name == "tests.rs" { continue; }
        for (n, line) in std::fs::read_to_string(&file).unwrap().lines().enumerate() {
            if line.contains("RoutePush") && !line.trim_start().starts_with("//") {
                offenders.push(format!("{}:{}: {}", file.display(), n + 1, line.trim()));
            }
        }
    }
    assert!(offenders.is_empty(), "a screen owns a RoutePush: {offenders:#?}");
}

// ---------------------------------------------------------------------------------------------
// admin-libraries slice: the administrator's Libraries category
// ---------------------------------------------------------------------------------------------

const ADMIN_SERVER: &str = "http://10.0.0.2:8096";
const ADMIN_USER: &str = "eeee0000eeee0000eeee0000eeee0000";

/// **Libraries is listed for a server administrator, right before About**, and for nobody else:
/// not signed out, not for a signed-in user the server does not call one, and not once the server
/// refused them (a 401 or 403 demotes the seat, and the root drops the row on its next tick).
#[test]
fn libraries_is_listed_for_an_administrator_alone_before_about() {
    use crate::jf::seat::AdministratorForTest;
    use SettingsCategory as C;
    let _g = nj_base::testlock::serial();
    {
        let _sess = scratch_session("nav-structure-admin-out");
        let _left = AdministratorForTest::seat_only(ADMIN_SERVER, ADMIN_USER, true);
        let _nobody = crate::jf::preferences::LiveSignInForTest::nobody();
        assert!(!listed().contains(&C::Libraries), "signed out, an administrator's seat left behind");
    }
    let _sess = multi_user_session("nav-structure-admin-in");
    {
        let _user = AdministratorForTest::new(ADMIN_SERVER, ADMIN_USER, false);
        assert!(!listed().contains(&C::Libraries), "a signed-in user who is not an administrator");
    }
    let _admin = AdministratorForTest::new(ADMIN_SERVER, ADMIN_USER, true);
    assert_eq!(listed(), [C::Display, C::Layout, C::Home, C::Details, C::Sidebar, C::Osd, C::Player, C::Subtitles,
        C::Performance, C::Controls, C::Plugins, C::Account, C::Libraries, C::About, C::Debug]);
    assert!(root_items().contains(&(cat_key(C::Libraries), SettingsPage::AdminLibraries)),
        "the row opens the administrator's page, not a category page and not the Home library lists");
    let mut root = RootPage::new(EntryId(0), crate::stores::browse::DirectoryView::empty_for_test());
    crate::jf::seat::demote(ADMIN_SERVER, ADMIN_USER);
    let mut out = Vec::new();
    let mut present = nj_machine::present::Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Session, &mut present);
    root.step(&ScreenEvent::Tick(Tick::default()), &cx(None), &mut fx);
    let after: Vec<_> = (0..root.form.table.n_rows() as usize).filter_map(|i| root.form.id_at(i).copied()).collect();
    assert!(!after.contains(&C::Libraries), "a refusal hides it from the root on screen: {after:?}");
}

#[test]
fn every_root_nav_item_pushes_exactly_its_dest_as_an_administrator() {
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("nav-structure-root-admin");
    let _admin = crate::jf::seat::AdministratorForTest::new(ADMIN_SERVER, ADMIN_USER, true);
    let items = root_items();
    assert!(items.iter().any(|(_, d)| *d == SettingsPage::AdminLibraries), "{items:?}");
    assert_every_nav_item_pushes_exactly_its_dest("root (administrator)", &items, &opened);
}

/// The administrator's page opened through the real surface, its list answered with two libraries.
fn admin_opened() -> (Dispatcher<InnerHost>, SurfaceRig, EntryId) {
    use crate::jf::admin::{AdminAnswer, AdminOp};
    let (mut d, mut rig, id) = surface_opened(SettingsPage::AdminLibraries);
    frame(&mut d, &mut rig, 32, vec![]);
    let mut answered = 0;
    for command in std::mem::take(&mut rig.preference_commands) {
        let registry::PreferenceCmd::Admin { op: AdminOp::Libraries, reply } = command else { panic!("only the list is asked for") };
        let library = |id: char, name: &str| crate::jf::preferences::Library { id: id.to_string().repeat(32), name: name.into(),
            kind: Some("movies".into()) };
        reply.send(Ok(AdminAnswer::Libraries(vec![library('a', "Films"), library('b', "Shows")]))).unwrap();
        answered += 1;
    }
    assert_eq!(answered, 1, "the page asks for its list once");
    frame(&mut d, &mut rig, 48, vec![]);
    (d, rig, id)
}

/// Each library row of the administrator's page pushes exactly the refresh modes of its library.
#[test]
fn every_admin_library_row_pushes_its_refresh_modes() {
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("nav-structure-admin-rows");
    let _admin = crate::jf::seat::AdministratorForTest::new(ADMIN_SERVER, ADMIN_USER, true);
    let items: Vec<(u32, SettingsPage)> = (0..2u8)
        .map(|i| (super::super::admin_libraries::library_key(i), SettingsPage::AdminRefresh(i))).collect();
    assert_every_nav_item_pushes_exactly_its_dest("admin libraries", &items, &admin_opened);
}

/// **Through the real focus engine, Scan All sends nothing until its question is answered yes, and
/// then exactly one request**: OK opens the question seated on Cancel, OK there closes it with
/// nothing sent, and only RIGHT then OK sends the scan.
#[test]
fn scan_all_is_sent_once_and_only_after_the_question_is_answered_yes() {
    use crate::jf::admin::AdminOp;
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("nav-structure-admin-scan");
    let _admin = crate::jf::seat::AdministratorForTest::new(ADMIN_SERVER, ADMIN_USER, true);
    let ok = |ms| {
        let down = key(Key::Ok, tick(ms));
        let mut up = down.clone();
        if let InputKind::Key { edge, .. } = &mut up.kind { *edge = Edge::Up; }
        vec![down, up]
    };
    let scans = |rig: &SurfaceRig| rig.preference_commands.iter()
        .filter(|c| matches!(c, registry::PreferenceCmd::Admin { op: AdminOp::ScanAll, .. })).count();
    let (mut d, mut rig, id) = admin_opened();
    let mut ms = settle_frames(&mut d, &mut rig, 64);
    assert_eq!(d.focus(), Some(FocusKey { entry: id, elem: 0 }), "the page opens on Scan All Libraries");
    for confirm in [false, true] {
        ms += 16;
        frame(&mut d, &mut rig, ms, ok(ms));
        for _ in 0..24 { ms += 16; frame(&mut d, &mut rig, ms, vec![]); }
        assert_eq!(d.focus(), Some(FocusKey { entry: id, elem: registry::ALERT }), "the question opens on Cancel");
        assert_eq!(scans(&rig), 0, "the question alone sends nothing");
        if confirm {
            ms += 16;
            frame(&mut d, &mut rig, ms, vec![key(Key::Right, tick(ms))]);
            assert_eq!(d.focus(), Some(FocusKey { entry: id, elem: registry::ALERT + 1 }));
        }
        ms += 16;
        frame(&mut d, &mut rig, ms, ok(ms));
        // the answer's press dip, then the question's fade out (an OK during it does nothing)
        for _ in 0..120 { ms += 16; frame(&mut d, &mut rig, ms, vec![]); }
        assert!(path(&d, id).contains("confirm=false"), "the answer closes the question: {}", path(&d, id));
        assert_eq!(d.focus(), Some(FocusKey { entry: id, elem: 0 }), "focus goes back to Scan All Libraries");
        assert_eq!(scans(&rig), usize::from(confirm), "confirm={confirm}");
    }
}

/// **BACK, then a refusal while the page slides out, leaves Settings open.** The page on its way out
/// still ticks through the reverse push, and a second Pop with only the root left would dismiss the
/// whole surface. The same from the refresh modes, where the page under them leaves as well.
#[test]
fn a_refusal_while_a_page_slides_out_does_not_close_settings() {
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("nav-structure-admin-leaving");
    for picker in [false, true] {
        let _admin = crate::jf::seat::AdministratorForTest::new(ADMIN_SERVER, ADMIN_USER, true);
        let (mut d, mut rig, id) = admin_opened();
        let mut ms = settle_frames(&mut d, &mut rig, 64);
        if picker {
            ms = walk_to(&mut d, &mut rig, ms, super::super::admin_libraries::library_key(0));
            ms += 16;
            frame(&mut d, &mut rig, ms, vec![key(Key::Ok, tick(ms))]);
            for _ in 0..10 { ms = settle_frames(&mut d, &mut rig, ms); }
            assert!(path(&d, id).contains(&segment(SettingsPage::AdminRefresh(0))), "{}", path(&d, id));
        }
        ms += 16;
        frame(&mut d, &mut rig, ms, vec![key(Key::Back, tick(ms))]);
        crate::jf::seat::demote(ADMIN_SERVER, ADMIN_USER);
        for _ in 0..10 { ms = settle_frames(&mut d, &mut rig, ms); }
        assert_eq!(d.nav.modals.top().map(|m| m.entry.id), Some(id), "picker={picker}: Settings stays open");
        let now = path(&d, id);
        assert!(!now.contains(&segment(SettingsPage::AdminLibraries)), "picker={picker}: back on the root: {now}");
        assert!(now.contains(&segment(SettingsPage::Root)), "picker={picker}: {now}");
    }
}

// ---- theme-accent slice
/// **Display > Theme color mounts Litefin's swatch grid**, not the shared list every other UI
/// pref's picker is: one ten-a-row grid over the fifty swatches, where Time format's picker is the
/// list.
#[test]
fn theme_color_mounts_the_swatch_grid_and_other_pickers_the_list() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("nav-structure-theme-color");
    let groups = |key: &'static str| {
        let s = surface_at(SettingsPage::Picker(PickerKind::Ui(key)));
        let top = s.top().expect("the picker is mounted");
        let mut out = Vec::new();
        top.screen.groups(&cx(None), &mut out);
        out.iter().map(|g| (matches!(g.kind, crate::ui::screen::GroupKind::Grid { cols: 10, .. }), g.len)).collect::<Vec<_>>()
    };
    assert_eq!(groups(super::super::ui_pref_rows::THEME_COLOR), [(true, crate::ui::theme::SWATCHES.len())]);
    let list = groups("time_format");
    assert!(!list.is_empty() && list.iter().all(|&(grid, _)| !grid), "Time format's picker is the list: {list:?}");
}
