//! The Home library lists: Library order's place picker writes the whole order with one view moved,
//! each switch list writes its own list and round-trips, a Home save fetches Home again, and every
//! row and option fits in every shipped language.
use super::*;
use super::super::tests::{drive, popped, tick, Account};
use nj_machine::machine::Stamped;
use std::sync::Arc;

const FILMS: &str = "aaaa0000aaaa0000aaaa0000aaaa0000";
const SHOWS: &str = "bbbb0000bbbb0000bbbb0000bbbb0000";
const KIDS: &str = "cccc0000cccc0000cccc0000cccc0000";
const LIVE: &str = "dddd0000dddd0000dddd0000dddd0000";

fn library(id: &str, name: &str, kind: &str) -> Library {
    Library { id: id.into(), name: name.into(), kind: Some(kind.into()) }
}

/// Four views as the server lists them, ordered by the account as Shows first; Kids is hidden from
/// Recently Added; Live TV can have no Latest row; two libraries can group.
fn prefs() -> AudioPreferences {
    AudioPreferences {
        libraries: Arc::new(vec![library(FILMS, "Films", "movies"), library(SHOWS, "Shows", "tvshows"),
            library(KIDS, "Kids", "movies"), library(LIVE, "Live TV", "livetv")]),
        groupable: Arc::new(vec![library(FILMS, "Films", "movies"), library(KIDS, "Kids", "movies")]),
        ordered_views: vec![SHOWS.into()],
        latest_items_excludes: vec![KIDS.into()],
        ..Default::default()
    }
}

/// `list`'s page over `account`'s published snapshot (the Home page loaded it).
fn page(account: &Account, list: LibraryList) -> LibraryPage {
    let _home = super::super::tests::loaded_page(account, Kind::Player);
    LibraryPage::new(EntryId(0), list)
}

fn names(page: &LibraryPage) -> Vec<String> {
    page.form.table.sections[0].rows.iter().map(|r| r.label.clone()).collect()
}

fn saved(emitted: Vec<Stamped<InnerHost>>) -> (PreferenceUpdate, mpsc::Sender<AccountPreferenceReply>) {
    emitted.into_iter().find_map(|e| match e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::Save { update, reply, .. })) => Some((update, reply)),
        _ => None,
    }).expect("a save")
}

fn refetches_home(emitted: &[Stamped<InnerHost>]) -> bool {
    emitted.iter().any(|e| matches!(&e.fx, Fx::App(AppFx::Store(crate::stores::StoreId::Hubs,
        crate::stores::StoreCmd::Hubs(crate::stores::hubs::HubsCmd::RefetchHubs)))))
}

/// The save asks the browse store to read the server's sections again (a view Home now lists).
fn rereads_views(emitted: &[Stamped<InnerHost>]) -> bool {
    emitted.iter().any(|e| matches!(&e.fx, Fx::App(AppFx::Store(crate::stores::StoreId::Browse,
        crate::stores::StoreCmd::Browse(crate::stores::browse::BrowseCmd::ViewsChanged { .. })))))
}

/// Library order lists every view in Home's order, each a door onto the picker of its place.
#[test]
fn library_order_lists_every_view_in_homes_order() {
    let _serial = nj_base::testlock::serial();
    let account = Account::new("libraries-order", 1, prefs());
    let page = page(&account, LibraryList::Order);
    assert_eq!(names(&page), ["Shows", "Films", "Kids", "Live TV"]);
    let dests: Vec<_> = (0..4).map(|i| page.form.binding_at(i).unwrap().kind.clone()).collect();
    assert_eq!(dests, (0..4u8).map(|i| RowKind::Nav(SettingsPage::Picker(PickerKind::LibraryPosition(i)))).collect::<Vec<_>>());
    assert!(page.form.table.sections[0].rows.iter().all(|r| r.label_origin == crate::ui::table::Origin::Server), "the names are the server's");
}

/// Show in My Media: one switch per view, on unless hidden; off adds the view to
/// `MyMediaExcludes`, on again takes it out.
#[test]
fn my_media_switches_round_trip() {
    let _serial = nj_base::testlock::serial();
    let account = Account::new("libraries-my-media", 1, prefs());
    let mut page = page(&account, LibraryList::MyMedia);
    assert_eq!(page.state.rows, [(SHOWS.to_string(), true), (FILMS.into(), true), (KIDS.into(), true), (LIVE.into(), true)]);
    let (update, reply) = saved(drive(&mut page, ScreenEvent::Activate(1), 1));
    assert_eq!(update.value(AccountField::MyMediaExcludes), Some(&FieldValue::List(vec![FILMS.into()])));
    assert!(page.state.io.busy, "the switches wait for the receipt");
    let mut hidden = prefs();
    hidden.my_media_excludes = vec![FILMS.into()];
    reply.send(account.reply(hidden)).unwrap();
    let emitted = drive(&mut page, tick(), 1);
    assert!(!popped(&emitted), "a switch saves in place");
    assert!(refetches_home(&emitted));
    assert!(rereads_views(&emitted), "a library shown again must open from its Home tile");
    assert_eq!(page.state.rows[1], (FILMS.to_string(), false));
    let (update, _) = saved(drive(&mut page, ScreenEvent::Activate(1), 1));
    assert_eq!(update.value(AccountField::MyMediaExcludes), Some(&FieldValue::List(vec![])), "on again: back out of the list");
}

/// Show in Recently Added: the views that can have a Latest row (Live TV cannot), on unless
/// excluded; each switch writes `LatestItemsExcludes`, both ways.
#[test]
fn recently_added_switches_round_trip() {
    let _serial = nj_base::testlock::serial();
    let account = Account::new("libraries-latest", 1, prefs());
    let mut page = page(&account, LibraryList::Latest);
    assert_eq!(names(&page), ["Shows", "Films", "Kids"]);
    assert_eq!(page.state.rows[2], (KIDS.to_string(), false));
    let (update, reply) = saved(drive(&mut page, ScreenEvent::Activate(2), 2));
    assert_eq!(update.value(AccountField::LatestItemsExcludes), Some(&FieldValue::List(vec![])));
    reply.send(account.reply(AudioPreferences { latest_items_excludes: vec![], ..prefs() })).unwrap();
    let emitted = drive(&mut page, tick(), 2);
    assert!(refetches_home(&emitted) && !rereads_views(&emitted), "Recently Added lists no views");
    assert_eq!(page.state.rows[2], (KIDS.to_string(), true));
    let (update, _) = saved(drive(&mut page, ScreenEvent::Activate(0), 0));
    assert_eq!(update.value(AccountField::LatestItemsExcludes), Some(&FieldValue::List(vec![SHOWS.into()])));
}

/// Grouped folders lists the server's grouping options, not the views, and writes `GroupedFolders`.
#[test]
fn grouped_folders_list_the_grouping_options() {
    let _serial = nj_base::testlock::serial();
    let account = Account::new("libraries-grouped", 1, prefs());
    let mut page = page(&account, LibraryList::Grouped);
    assert_eq!(names(&page), ["Films", "Kids"]);
    assert!(page.state.rows.iter().all(|(_, on)| !on));
    let (update, reply) = saved(drive(&mut page, ScreenEvent::Activate(1), 1));
    assert_eq!(update.value(AccountField::GroupedFolders), Some(&FieldValue::List(vec![KIDS.into()])));
    reply.send(account.reply(AudioPreferences { grouped_folders: vec![KIDS.into()], ..prefs() })).unwrap();
    assert!(rereads_views(&drive(&mut page, tick(), 1)), "the combined view must open from its Home tile");
}

/// A failed switch keeps the page with the server's message and a Retry that sends it again.
#[test]
fn a_failed_switch_offers_retry() {
    let _serial = nj_base::testlock::serial();
    let account = Account::new("libraries-retry", 1, prefs());
    let mut page = page(&account, LibraryList::MyMedia);
    let (update, reply) = saved(drive(&mut page, ScreenEvent::Activate(0), 0));
    reply.send(AccountPreferenceReply { request: Some(account.request.clone()), outcome: Err(PreferenceError::Unavailable) }).unwrap();
    drive(&mut page, tick(), 0);
    assert!(!page.state.io.status.is_empty());
    assert_eq!(page.copy, page.state.io.status, "the message is the page's subtitle");
    let retry = page.form.index_of_key(RowKey(RETRY_KEY)).expect("a Retry row");
    assert_eq!(page.form.key_at(retry), Some(RowKey(RETRY_KEY)));
    let (again, _) = saved(drive(&mut page, ScreenEvent::Activate(RETRY_KEY), RETRY_KEY));
    assert_eq!(again.value(AccountField::MyMediaExcludes), update.value(AccountField::MyMediaExcludes));
}

/// Every row of every list, and every place of the picker, fits in every shipped language (the
/// names are the server's and exempt; the switch words and Retry are ours).
#[test]
fn every_library_list_and_place_fits_its_column_in_every_language() {
    use nj_platform::i18n::{language_on_this_thread_for_test, SHIPPED};
    let w = RouteLayout::panel().sectioned_table().w;
    let mut out = Vec::new();
    let p = prefs();
    for language in SHIPPED {
        let _guard = language_on_this_thread_for_test(language);
        let tag = language.tag();
        for list in [LibraryList::Order, LibraryList::MyMedia, LibraryList::Latest, LibraryList::Grouped] {
            for (busy, retry) in [(false, false), (true, false), (false, true)] {
                let mut form: FormTable<LibId, LibAction, SettingsPage> = FormTable::new(BAND);
                super::super::super::family::style_page_table(&mut form.table);
                form.set(library_form(list, Some(&p), busy, retry), None);
                out.extend(form.table.app_fit_failures(w, &format!("{tag} {list:?} busy={busy} retry={retry}")));
            }
        }
        let options = field_options(PickerKind::LibraryPosition(0), Quality::Original, DirectPlayMode::Auto, Some(&p));
        assert_eq!(options.len(), 4);
        out.extend(super::super::picker::option_fit_failures_for_test(options, &Value::Position(0), &format!("{tag} place picker")));
        for field in [PickerKind::HidePlayedInLatest, PickerKind::DisplayMissingEpisodes] {
            out.extend(super::super::picker::option_fit_failures_for_test(
                field_options(field, Quality::Original, DirectPlayMode::Auto, Some(&p)), &Value::Remember(true), &format!("{tag} {field:?} picker")));
        }
    }
    crate::ui::table::assert_no_fit_failures(&out);
}
