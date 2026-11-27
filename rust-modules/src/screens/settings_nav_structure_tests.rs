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
/// in to a multi-user account, Account joins them. The categories no slice has given a row yet
/// are never listed.
#[test]
fn the_root_lists_exactly_the_visible_categories_in_litefins_order() {
    use SettingsCategory as C;
    let _g = nj_base::testlock::serial();
    {
        let _sess = scratch_session("nav-structure-categories-out");
        assert_eq!(listed(), [C::Display, C::Home, C::Details, C::Player, C::Subtitles, C::Controls, C::About]);
    }
    let _sess = multi_user_session("nav-structure-categories-in");
    assert_eq!(listed(), [C::Display, C::Home, C::Details, C::Player, C::Subtitles, C::Controls, C::Account, C::About]);
    for hidden in [C::Layout, C::Sidebar, C::Osd, C::Performance, C::Plugins, C::Libraries] {
        assert!(!listed().contains(&hidden), "{hidden:?} has no row yet and must not be listed");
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
    assert_eq!(rows_of(C::Display), [RowId::Language, RowId::Ui("time_format")]);
    let ui = |c: C| super::super::ui_pref_rows::rows_in(UI_PREF_ROWS, c).map(|(_, r)| RowId::Ui(r.key));
    assert_eq!(rows_of(C::Home), [RowId::Favourites].into_iter().chain(ui(C::Home)).collect::<Vec<_>>());
    assert_eq!(rows_of(C::Details), [RowId::TrailerAutoplay].into_iter().chain(ui(C::Details)).collect::<Vec<_>>());
    assert_eq!(rows_of(C::Controls), [RowId::RootBack].into_iter().chain(ui(C::Controls)).collect::<Vec<_>>());
    assert_eq!(rows_of(C::Account), [RowId::AutoSignIn]);
    assert_eq!(rows_of(C::About), [RowId::Privacy, RowId::Legal, RowId::About]);
    for c in [C::Layout, C::Sidebar, C::Osd, C::Performance, C::Plugins, C::Libraries] {
        assert!(rows_of(c).is_empty(), "{c:?}");
    }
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
    assert_eq!(pickers(Kind::Player, Some(&prefs)),
        [&local[..], &ui, &[p(K::AudioLanguage), p(K::DefaultAudioTrack), p(K::RememberAudio)]].concat());
    assert!(ui.contains(&p(K::Ui("resume_rewind"))) && ui.contains(&p(K::Ui("transcode_audio_codec"))), "{ui:?}");
    assert_eq!(pickers(Kind::Subtitles, Some(&prefs)), [p(K::SubtitleSize), p(K::SubtitlePosition), p(K::SubtitleMode),
        p(K::SubtitleLanguage), p(K::RememberSubtitles)]);
    assert_eq!(pickers(Kind::Player, None), [&local[..], &ui].concat(), "the account rows wait for the account");
    assert_eq!(pickers(Kind::Subtitles, None), [p(K::SubtitleSize), p(K::SubtitlePosition)]);
}

/// **Every picker's parent is the page that lists it**: a picker is pushed from exactly the
/// category its `parent()` names, so its BACK and its crumb land where its OK came from.
#[test]
fn every_pickers_parent_is_the_page_that_lists_it() {
    use super::super::family::PickerKind as K;
    use super::super::preferences::Kind;
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("nav-structure-picker-parents");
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
    let inputs = super::root_navigation_tests::inputs_for(true);
    // Playback and Subtitles mount their preference page (above), never a category page.
    for c in SettingsCategory::ALL.into_iter().filter(|c| Kind::of(*c).is_none()) {
        let mut t = FormTable::<RowId, Action, SettingsPage>::new(registry::BAND);
        t.set(category_form(c, &inputs), None);
        for (_, dest) in nav_items(&t) {
            if let SettingsPage::Picker(field) = dest {
                assert_eq!(field.parent(), SettingsPage::Category(c), "{field:?}");
                seen.push(field);
            }
        }
    }
    let mut all = vec![K::Quality, K::DirectPlay, K::SubtitleSize, K::SubtitlePosition, K::NextEpisode, K::SkipInterval,
        K::AudioLanguage, K::SubtitleMode, K::SubtitleLanguage, K::DefaultAudioTrack, K::RememberAudio,
        K::RememberSubtitles, K::InstantDpadSeeking, K::EpisodeNavigation, K::Voice];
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
    for c in [SettingsCategory::Display, SettingsCategory::Home, SettingsCategory::Controls, SettingsCategory::About] {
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
    assert_eq!(items.len(), 7 + 11, "the seven local rows and the player-settings slice's eleven pickers: {items:?}");
    assert_every_nav_item_pushes_exactly_its_dest("playback", &items, &|| surface_opened(SettingsPage::Category(SettingsCategory::Player)));
}

#[test]
fn every_subtitles_field_pushes_its_picker() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("nav-structure-subtitles");
    let _signed_in = crate::jf::preferences::LiveSignInForTest::new("http://10.0.0.2:8096", "nav-structure-subtitles");
    let (request, snapshot) = PreferenceRequest::fixture_for_test("http://10.0.0.2:8096", "nav-structure-subtitles", AudioPreferences::default());
    let items = super::super::preferences::nav_items_for_test(super::super::preferences::Kind::Subtitles, Some(&AudioPreferences::default()));
    assert_eq!(items.len(), 5, "{items:?}");
    assert_every_nav_item_pushes_exactly_its_dest("subtitles", &items, &|| {
        let (mut d, mut rig, id) = surface_opened(SettingsPage::Category(SettingsCategory::Subtitles));
        frame(&mut d, &mut rig, 32, vec![]);
        let Some(registry::PreferenceCmd::Load { reply }) = rig.preference_commands.pop() else {
            panic!("the page asks its host for the load");
        };
        reply.send(registry::AccountPreferenceReply { request: Some(request.clone()), outcome: Ok(snapshot.clone()) }).unwrap();
        frame(&mut d, &mut rig, 48, vec![]);
        (d, rig, id)
    });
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
