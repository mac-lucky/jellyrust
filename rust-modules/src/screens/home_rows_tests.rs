use super::*;
use crate::ui::table::{Section, TableView};
use nj_machine::machine::Stamped;
use nj_machine::present::Present;
use nj_platform::i18n::{language_on_this_thread_for_test, Preference, SHIPPED};

fn pick(id: &str, name: &str) -> CollectionPick {
    CollectionPick { id: id.into(), name: name.into() }
}

fn rows_of(list: HomeRowsList, prefs: &UiPrefs, listed: Option<&[CollectionPick]>, retry: bool) -> FormTable<RowId, Act, SettingsPage> {
    let mut form = FormTable::new(BAND);
    super::super::family::style_page_table(&mut form.table);
    form.set(page_form(list, prefs, listed, false, retry), None);
    form
}

fn labels(form: &FormTable<RowId, Act, SettingsPage>) -> Vec<(String, bool, Option<bool>)> {
    form.table.sections.iter().flat_map(|s| s.rows.iter()).map(|r| (r.label.clone(), r.checked, r.toggle)).collect()
}

fn effects(page: &mut HomeRowsPage, key: u32) -> Vec<Stamped<InnerHost>> {
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
    page.activate(key, &mut fx);
    out
}

fn writes(out: Vec<Stamped<InnerHost>>) -> Vec<(HomeRowsEdit, std::sync::mpsc::Sender<bool>)> {
    out.into_iter().filter_map(|e| match e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::HomeRows { edit, reply })) => Some((edit, reply)),
        _ => None,
    }).collect()
}

/// A Trending page lists None, Auto and Top rated, then the server's collections by name, the
/// current choice checked; before the server answers, a stored collection is still there.
#[test]
fn a_trending_page_lists_litefins_options_then_the_servers_collections() {
    let _language = language_on_this_thread_for_test(Preference::En);
    let listed = [pick("c1", "Silent Classics"), pick("c2", "Weekend")];
    let mut p = UiPrefs { trending_series: TrendingCollection::Auto, ..Default::default() };
    let form = rows_of(HomeRowsList::TrendingSeries, &p, Some(&listed), false);
    assert_eq!(labels(&form), [("None".into(), false, None), ("Auto".into(), true, None), ("Top rated".into(), false, None),
        ("Silent Classics".into(), false, None), ("Weekend".into(), false, None)]);
    p.trending_movies = TrendingCollection::Collection(pick("c2", "Weekend"));
    let before = rows_of(HomeRowsList::TrendingMovies, &p, None, false);
    assert_eq!(labels(&before).last(), Some(&("Weekend".into(), true, None)), "the stored pick waits for nobody");
    assert_eq!(labels(&rows_of(HomeRowsList::TrendingMovies, &p, Some(&listed), false)).len(), 5, "and is listed once");
}

/// The Additional collections page is one switch per collection, on for each picked; a pick the
/// server no longer lists stays, so it can be turned off; a failed load offers Retry.
#[test]
fn the_additional_collections_page_switches_each_collection() {
    let _language = language_on_this_thread_for_test(Preference::En);
    let p = UiPrefs { custom_collections: vec![pick("c2", "Weekend"), pick("c9", "Gone")], ..Default::default() };
    let listed = [pick("c1", "Silent Classics"), pick("c2", "Weekend")];
    assert_eq!(labels(&rows_of(HomeRowsList::Collections, &p, Some(&listed), false)), [("Silent Classics".into(), false, Some(false)),
        ("Weekend".into(), false, Some(true)), ("Gone".into(), false, Some(true))]);
    let failed = rows_of(HomeRowsList::Collections, &UiPrefs::default(), None, true);
    assert_eq!(labels(&failed).len(), 1, "only Retry");
    assert_eq!(toggled(&p.custom_collections, &pick("c1", "Silent Classics")).len(), 3, "a new pick goes last");
    assert_eq!(toggled(&p.custom_collections, &pick("c2", "Weekend")), [pick("c9", "Gone")]);
}

/// Picking writes the choice; the checked one writes nothing and leaves; a durable write leaves,
/// a refused one stays and says so.
#[test]
fn a_trending_pick_is_written_and_leaves_once_durable() {
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("home-rows-trending-pick");
    let mut page = HomeRowsPage::new(EntryId(0), HomeRowsList::TrendingMovies);
    assert_eq!(page.state.selected, 0, "opened on the checked option, None");
    assert!(writes(effects(&mut page, 0)).is_empty(), "the checked option writes nothing");
    let (edit, reply) = writes(effects(&mut page, 2)).remove(0);
    assert_eq!(edit, HomeRowsEdit::Trending { series: false, choice: TrendingCollection::TopRated });
    assert!(page.state.busy && writes(effects(&mut page, 1)).is_empty(), "one write at a time");
    reply.send(false).unwrap();
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
    assert!(page.poll_save(&mut fx));
    assert_eq!(page.state.status, Status::SaveFailed);
    let (_, reply) = writes(effects(&mut page, 1)).remove(0);
    reply.send(true).unwrap();
    let mut out = Vec::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
    assert!(page.poll_save(&mut fx));
    assert!(out.iter().any(|e| matches!(e.fx, Fx::Nav(NavOp::Pop))), "a durable pick returns to Home's settings");
}

/// A switch writes the whole list with its collection added or taken out, and shows the flip at
/// once.
#[test]
fn a_collection_switch_writes_the_list_and_shows_its_flip() {
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("home-rows-collection-switch");
    let mut page = HomeRowsPage::new(EntryId(0), HomeRowsList::Collections);
    page.listed = Some(vec![pick("c1", "Silent Classics"), pick("c2", "Weekend")]);
    page.state.status = Status::Ready;
    page.rebuild();
    let (edit, _reply) = writes(effects(&mut page, 1)).remove(0);
    assert_eq!(edit, HomeRowsEdit::Collections(vec![pick("c2", "Weekend")]));
    assert_eq!(page.state.rows, [("c1".to_string(), false), ("c2".to_string(), true)], "shown before the receipt");
    assert!(!page.state.busy, "the page stays");
}

/// Every row and header line of both pages fits in every shipped language: the options, the
/// statuses, and the Home page's read-outs of each choice.
#[test]
fn the_home_rows_pages_fit_in_every_language() {
    let _g = nj_base::testlock::serial();
    let mut out = Vec::new();
    let w = RouteLayout::panel().sectioned_table().w;
    let listed = [pick("c1", "Silent Classics"), pick("c2", "Weekend")];
    for language in SHIPPED {
        let _language = language_on_this_thread_for_test(language);
        let tag = language.tag();
        for list in [HomeRowsList::TrendingMovies, HomeRowsList::TrendingSeries, HomeRowsList::Collections] {
            for (listed, retry) in [(None, false), (Some(&listed[..]), false), (None, true)] {
                out.extend(rows_of(list, &UiPrefs::default(), listed, retry).table.app_fit_failures(w, &format!("{tag} {list:?}")));
            }
            for status in [Status::Ready, Status::Loading, Status::Failed, Status::SaveFailed] {
                let line = copy(list, status, Some(&[]));
                if crate::ui::route_screen::RouteLayout::panel_subtitle(line)
                    .with_measure(&nj_base::fontcov::advances::ShippedMeasure).truncates(RouteLayout::panel().narrative.w) {
                    out.push(format!("{tag} {list:?}: {line:?} is cut"));
                }
            }
        }
        // the Home page's rows read out every choice
        let picked: Vec<CollectionPick> = (0..12).map(|i| pick(&format!("c{i}"), "x")).collect();
        for prefs in [UiPrefs { trending_movies: TrendingCollection::Auto, trending_series: TrendingCollection::TopRated,
                custom_collections: picked.clone(), ..Default::default() },
            UiPrefs { trending_movies: TrendingCollection::TopRated, custom_collections: picked[..1].to_vec(), ..Default::default() }] {
            let section = ["trending_movies", "trending_series", "custom_collections", "reco_row_count"].iter()
                .fold(Section::new(""), |s, key| s.row(super::super::ui_pref_rows::row(key).unwrap().table_row(&prefs)));
            let mut table = TableView::new();
            super::super::family::style_page_table(&mut table);
            table.set_sections(vec![section], 0, false);
            out.extend(table.app_fit_failures(w, &format!("{tag} Home read-outs")));
        }
    }
    crate::ui::table::assert_no_fit_failures(&out);
}
