//! home-rows slice: the selection rules ported from Litefin's own tests
//! (`tests/BecauseYouWatched.test.js`, `tests/TasteRecommendations.test.js`), the settings the
//! fetch reads, and each request as it goes on the wire. Ids are hex, as a server's are (the rules
//! compare them normalized).
use super::*;
use serde_json::json;

fn dto(v: serde_json::Value) -> BaseItemDto {
    serde_json::from_value(v).expect("a BaseItemDto")
}
fn movie(id: &str, name: &str) -> BaseItemDto {
    dto(json!({"Id": id, "Name": name, "Type": "Movie"}))
}
fn episode(id: &str, series: &str, series_name: &str) -> BaseItemDto {
    dto(json!({"Id": id, "Name": "Ep", "Type": "Episode", "SeriesId": series, "SeriesName": series_name}))
}
fn item(id: &str) -> BaseItemDto {
    dto(json!({"Id": id, "Name": id, "Type": "Movie"}))
}
fn watched(id: &str) -> BaseItemDto {
    dto(json!({"Id": id, "Name": id, "Type": "Movie", "UserData": {"Played": true}}))
}
fn items(ids: &[&str]) -> Vec<BaseItemDto> {
    ids.iter().map(|id| item(id)).collect()
}
fn ids_of(row: &Option<RecoRow>) -> Vec<String> {
    row.as_ref().expect("a row").items.iter().map(|i| i.id.clone()).collect()
}
/// A title with `people` (`(id, name, type)`), studios and genres.
fn title(id: &str, people: &[(&str, &str, &str)], studios: &[(&str, &str)], genres: &[&str]) -> BaseItemDto {
    dto(json!({"Id": id, "Name": id, "Type": "Movie",
        "People": people.iter().map(|(id, name, kind)| json!({"Id": id, "Name": name, "Type": kind})).collect::<Vec<_>>(),
        "Studios": studios.iter().map(|(id, name)| json!({"Id": id, "Name": name})).collect::<Vec<_>>(),
        "Genres": genres}))
}
fn source(id: &str, name: &str) -> Source {
    Source { id: id.into(), name: name.into() }
}

// ---- Because You Watched ----

#[test]
fn pick_sources_collapses_episodes_to_their_series_and_keeps_order() {
    let sources = pick_sources(&[episode("e1", "b1", "Show A"), episode("e2", "b1", "Show A"), movie("a1", "Movie One"),
        episode("e3", "b2", "Show B")]);
    assert_eq!(sources, [source("b1", "Show A"), source("a1", "Movie One"), source("b2", "Show B")]);
}

#[test]
fn pick_sources_ignores_nameless_entries() {
    assert_eq!(pick_sources(&[dto(json!({"Id": "c1"})), movie("a1", "Ok")]), [source("a1", "Ok")]);
    assert!(pick_sources(&[]).is_empty());
}

#[test]
fn usable_drops_excluded_and_already_watched_items() {
    let list = vec![item("a"), watched("b"), dto(json!({"Id": "c", "Name": "c", "UserData": {"Played": false}})), item("d")];
    let kept: Vec<String> = usable(list, &HashSet::from(["d".to_string()])).into_iter().map(|i| i.id).collect();
    assert_eq!(kept, ["a", "c"]);
}

#[test]
fn because_rows_use_different_sources_and_never_repeat_a_suggestion() {
    let sources = [source("b1", "Show A"), source("a1", "Movie One")];
    let mut exclude = HashSet::new();
    let rows = because_rows(&sources, 2, &mut exclude, &mut |id| Some(match id {
        "b1" => items(&["c1", "c2", "1"]),
        _ => items(&["c2", "c3", "2", "3"]),
    }));
    assert_eq!(rows[0].as_ref().unwrap().source, "Show A");
    assert_eq!(ids_of(&rows[0]), ["c1", "c2", "1"]);
    assert_eq!(rows[1].as_ref().unwrap().source, "Movie One");
    assert_eq!(ids_of(&rows[1]), ["c3", "2", "3"]);
}

#[test]
fn because_rows_skip_sources_with_nothing_usable_or_a_failed_read() {
    let sources = [source("a1", "Empty"), source("a2", "Broken"), source("a3", "Good")];
    let mut asked = Vec::new();
    let rows = because_rows(&sources, 2, &mut HashSet::new(), &mut |id| {
        asked.push(id.to_string());
        match id { "a1" => Some(Vec::new()), "a2" => None, _ => Some(items(&["d1", "d2", "d3"])) }
    });
    assert_eq!(rows[0].as_ref().unwrap().source, "Good");
    assert!(rows[1].is_none(), "no source is left for the second row");
    assert_eq!(asked, ["a1", "a2", "a3"], "each source is asked once");
}

#[test]
fn because_rows_never_suggest_what_was_just_watched() {
    let sources = [source("a1", "One"), source("a2", "Two")];
    let mut exclude: HashSet<String> = sources.iter().map(|s| s.id.clone()).collect();
    let rows = because_rows(&sources, 1, &mut exclude, &mut |_| Some(items(&["a2", "d1", "d2", "d3"])));
    assert_eq!(ids_of(&rows[0]), ["d1", "d2", "d3"]);
}

#[test]
fn because_rows_skip_a_source_with_fewer_than_three_suggestions() {
    assert_eq!(BYW_MIN_ITEMS, 3);
    let sources = [source("a1", "Sparse"), source("a2", "Full")];
    let rows = because_rows(&sources, 1, &mut HashSet::new(), &mut |id| Some(if id == "a1" {
        items(&["b1", "b2"])
    } else {
        items(&["f1", "f2", "f3"])
    }));
    assert_eq!(rows[0].as_ref().unwrap().source, "Full");
}

/// The television's bound: a row asks at most `MAX_TRIES` sources, however many are left.
#[test]
fn a_because_row_asks_at_most_five_sources() {
    let sources: Vec<Source> = (0..20).map(|i| source(&format!("a{i:x}"), "None here")).collect();
    let mut asked = 0;
    let rows = because_rows(&sources, 2, &mut HashSet::new(), &mut |_| { asked += 1; Some(Vec::new()) });
    assert!(rows.iter().all(Option::is_none));
    assert_eq!(asked, 2 * MAX_TRIES);
}

// ---- taste profile ----

#[test]
fn the_profile_ranks_sources_by_recency_weighted_coverage() {
    let p = taste_profile(&[
        title("e1", &[("a1", "Ann", "Actor"), ("a2", "Bob", "Actor")], &[], &["Drama"]),
        title("e2", &[("a1", "Ann", "Actor")], &[], &["Drama", "Crime"]),
        title("e3", &[("a2", "Bob", "Actor")], &[], &["Crime"]),
    ], &[]);
    assert_eq!((p.of(Taste::Actor)[0].name.as_str(), p.of(Taste::Actor)[0].support), ("Ann", 2));
    assert_eq!(p.of(Taste::Genre)[0].name, "Drama");
    assert!(p.of(Taste::Genre)[0].score > p.of(Taste::Genre)[1].score);
}

#[test]
fn a_newer_title_outweighs_an_older_one() {
    let p = taste_profile(&[
        title("e1", &[("a1", "Recent", "Actor")], &[], &[]),
        title("e2", &[("a3", "Other", "Actor")], &[], &[]),
        title("e3", &[("a2", "Old", "Actor")], &[], &[]),
    ], &[]);
    let names: Vec<&str> = p.of(Taste::Actor).iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Recent", "Other", "Old"]);
}

#[test]
fn only_the_top_billed_actors_and_directors_count() {
    let mut people: Vec<(String, String, &str)> = (0..8).map(|i| (format!("a{i}"), format!("Actor {i}"), "Actor")).collect();
    people.extend((1..=3).map(|i| (format!("d{i}"), format!("D{i}"), "Director")));
    let refs: Vec<(&str, &str, &str)> = people.iter().map(|(a, b, c)| (a.as_str(), b.as_str(), *c)).collect();
    let p = taste_profile(&[title("e1", &refs, &[], &[])], &[]);
    assert_eq!((p.of(Taste::Actor).len(), p.of(Taste::Director).len()), (5, 2));
}

/// A studio is filtered by `StudioIds`, so one without an id never becomes a row.
#[test]
fn a_studio_counts_only_with_its_id() {
    let p = taste_profile(&[
        title("e1", &[], &[("51", "Universal")], &[]),
        title("e2", &[], &[("51", "Universal")], &[]),
        title("e3", &[], &[("", "Warner Bros.")], &[]),
    ], &[]);
    assert_eq!(p.of(Taste::Studio).len(), 1);
    assert_eq!((p.of(Taste::Studio)[0].id.as_str(), p.of(Taste::Studio)[0].support), ("51", 2));
}

#[test]
fn favorites_add_weight_and_titles() {
    let p = taste_profile(&[title("e1", &[], &[("51", "Studio One")], &[])],
        &[title("f1", &[], &[("51", "Studio One")], &["Sci-Fi"])]);
    assert_eq!(p.of(Taste::Studio)[0].support, 2);
    assert_eq!(p.of(Taste::Genre)[0].name, "Sci-Fi");
    assert!((p.of(Taste::Genre)[0].score - FAVORITE_WEIGHT).abs() < 1e-9);
}

#[test]
fn an_empty_history_is_an_empty_profile() {
    let p = taste_profile(&[], &[]);
    assert!(Taste::ALL.iter().all(|t| p.of(*t).is_empty()));
}

/// The server answers `Ids` in its own order; the profile reads the titles newest first.
#[test]
fn details_are_put_back_in_recency_order() {
    let order = pick_sources(&[episode("e1", "b1", "Show"), movie("a1", "Movie")]).into_iter().map(|s| s.id).collect::<Vec<_>>();
    let back = in_order(vec![title("a1", &[("c2", "Older", "Actor")], &[], &[]), title("b1", &[("c1", "Newer", "Actor")], &[], &[]),
        title("f9", &[], &[], &[])], &order);
    assert_eq!(back.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["b1", "a1"], "an unasked title is left out");
    assert_eq!(taste_profile(&back, &[]).of(Taste::Actor)[0].name, "Newer");
}

// ---- taste rows ----

fn rich() -> Vec<Candidate> {
    let c = |id: &str, name: &str, score: f64, support: usize| Candidate { id: id.into(), name: name.into(), score, support };
    vec![c("a1", "Ann", 3.0, 3), c("a2", "Solo", 5.0, MIN_SUPPORT - 1), c("a3", "Bob", 2.0, 2)]
}

#[test]
fn a_taste_row_skips_one_off_sources_and_sources_with_too_few_titles() {
    let mut tried = Vec::new();
    let rows = taste_rows(&rich(), 1, 12, &HashSet::new(), &mut |c| {
        tried.push(c.id.clone());
        Some(if c.id == "a1" { items(&["c1"]) } else { items(&["d1", "d2", "d3"]) })
    });
    assert_eq!(tried, ["a1", "a3"]);
    assert_eq!(rows[0].as_ref().unwrap().source, "Bob");
    assert_eq!(rows[0].as_ref().unwrap().items.len(), 3);
}

#[test]
fn a_kind_with_no_candidates_has_no_row() {
    let rows = taste_rows(&[], 2, 12, &HashSet::new(), &mut |_| panic!("nothing to ask"));
    assert!(rows.iter().all(Option::is_none));
}

#[test]
fn a_failed_read_moves_on_to_the_next_candidate() {
    let rows = taste_rows(&rich(), 1, 12, &HashSet::new(), &mut |c| (c.id != "a1").then(|| items(&["1", "2", "3"])));
    assert_eq!(rows[0].as_ref().unwrap().source, "Bob");
}

#[test]
fn rows_of_one_kind_use_different_sources_and_share_no_titles() {
    let rows = taste_rows(&rich(), 2, 12, &HashSet::new(), &mut |c| Some(if c.id == "a1" {
        items(&["1", "2", "3"])
    } else {
        items(&["2", "3", "4", "5", "6"])
    }));
    let (a, b) = (rows[0].as_ref().unwrap(), rows[1].as_ref().unwrap());
    assert_ne!(a.source, b.source);
    let all: Vec<String> = a.items.iter().chain(&b.items).map(|i| i.id.clone()).collect();
    assert_eq!(all.iter().collect::<HashSet<_>>().len(), all.len());
}

/// A row shows `limit` titles and claims only those, so the next row of the kind is not starved;
/// watched titles and the excluded (just watched) ones never show.
#[test]
fn a_taste_row_shows_its_limit_and_leaves_out_watched_and_excluded_titles() {
    let pool: Vec<BaseItemDto> = (0..10).map(|i| item(&format!("{i:x}"))).chain([watched("ff")]).collect();
    let exclude = HashSet::from(["0".to_string()]);
    let rows = taste_rows(&rich(), 2, 4, &exclude, &mut |_| Some(pool.clone()));
    assert_eq!(ids_of(&rows[0]), ["1", "2", "3", "4"]);
    assert_eq!(ids_of(&rows[1]), ["5", "6", "7", "8"]);
}

// ---- Trending Auto ----

#[test]
fn trending_auto_finds_the_collection_named_like_litefins_patterns() {
    let list = |names: &[&str]| names.iter().enumerate()
        .map(|(i, n)| dto(json!({"Id": format!("{i:x}"), "Name": n, "Type": "BoxSet"}))).collect::<Vec<_>>();
    let found = |names: &[&str], series: bool| { let l = list(names); trending_match(&l, series).map(|c| c.name.clone()) };
    // the earlier pattern wins over list order
    assert_eq!(found(&["Trending", "Trending Movies"], false).as_deref(), Some("Trending Movies"));
    assert_eq!(found(&["Filmes em Alta"], false).as_deref(), Some("Filmes em Alta"));
    assert_eq!(found(&["filmesemalta"], false).as_deref(), Some("filmesemalta"));
    assert_eq!(found(&["TV Trending Now"], true).as_deref(), Some("TV Trending Now"));
    assert_eq!(found(&["Trending Shows"], true).as_deref(), Some("Trending Shows"));
    assert_eq!(found(&["S\u{c9}RIES EM ALTA"], true).as_deref(), Some("S\u{c9}RIES EM ALTA"));
    assert_eq!(found(&["Weekend Picks", "Silent Classics"], false), None);
    assert_eq!(found(&["Trending"], true), None, "a series row needs a show or series word");
}

// ---- the settings the fetch reads ----

#[test]
fn every_row_off_asks_for_nothing() {
    assert_eq!(HomeRows::of(&UiPrefs::default()), HomeRows::default());
    assert!(HomeRows::default().is_off());
    // a row under a master switch that is off asks for nothing either
    let mut p = UiPrefs { because_you_watched: true, reco_genres: true, reco_row_count: crate::catalog::session::ui_prefs::RecoRowCount(3),
        trending_movies: TrendingCollection::Auto, trending_collection_name: true, ..Default::default() };
    p.custom_collections.push(CollectionPick { id: "c1".into(), name: "Picks".into() });
    assert!(HomeRows::of(&p).is_off());
    assert_eq!(HomeRows::of(&p).most_rows(), 0);
}

#[test]
fn the_masters_turn_their_rows_on_in_litefins_order() {
    let mut p = UiPrefs { reco_rows: true, reco_genres: true, reco_actors: true,
        reco_row_count: crate::catalog::session::ui_prefs::RecoRowCount(2), ..Default::default() };
    let rows = HomeRows::of(&p);
    assert_eq!((rows.because, rows.tastes.as_slice(), rows.per_type), (false, &[Taste::Actor, Taste::Genre][..], 2));
    assert_eq!(rows.most_rows(), 4);
    p.collection_rows = true;
    p.trending_series = TrendingCollection::TopRated;
    p.trending_collection_name = true;
    let rows = HomeRows::of(&p);
    assert!(!rows.collection_names, "no Trending row can take a collection's name");
    assert_eq!(rows.most_rows(), 5);
    p.trending_movies = TrendingCollection::Collection(CollectionPick { id: "c1".into(), name: "Picks".into() });
    assert!(HomeRows::of(&p).collection_names);
}

// ---- the wire ----

fn path(q: Q) -> String {
    q.build()
}

#[test]
fn each_request_goes_out_as_litefin_sends_it() {
    // details-features slice: `MediaSourceCount` rides every card read while Show Version Counts
    // is on, its default, as Litefin asks it (`jf::api::list_fields`). That reads the session, so
    // the test holds it at its defaults while no other test can switch the counts off.
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("home-rows-wire");
    let cards = "Fields=PrimaryImageAspectRatio%2COverview%2CGenres%2CDateCreated%2CChildCount%2CRecursiveItemCount%2CProviderIds%2CTaglines%2CWidth%2CHeight%2CMediaSourceCount&ImageTypeLimit=1&EnableImageTypes=Primary%2CBackdrop%2CLogo%2CThumb";
    assert_eq!(path(played_query("u1")), "/Items?userId=u1&Filters=IsPlayed&SortBy=DatePlayed&SortOrder=Descending\
        &IncludeItemTypes=Movie%2CEpisode&Fields=SeriesId%2CSeriesName&Limit=60&Recursive=true");
    assert_eq!(path(similar_query("u1", "a1", 12)), format!("/Items/a1/Similar?userId=u1&Limit=18&IncludeItemTypes=Movie%2CSeries&{cards}"));
    let detail = "Fields=People%2CStudios%2CStudioItems%2CGenres%2CGenreItems%2CPrimaryImageAspectRatio";
    assert_eq!(path(details_query("u1", &["a1".into(), "b2".into()])),
        format!("/Items?userId=u1&Ids=a1%2Cb2&Limit=2&SortBy=SortName&{detail}&Recursive=true"));
    assert_eq!(path(favorites_query("u1")),
        format!("/Items?userId=u1&Filters=IsFavorite&IncludeItemTypes=Movie%2CSeries&Limit=20&{detail}&Recursive=true&SortBy=SortName&SortOrder=Ascending"));
    let c = Candidate { id: "f1".into(), name: "Science Fiction".into(), score: 1.0, support: 2 };
    let taste = "/Items?userId=u1&IncludeItemTypes=Movie%2CSeries&Filters=IsUnplayed&SortBy=Random&Limit=34&Recursive=true";
    assert_eq!(path(taste_query("u1", Taste::Actor, &c, 12)), format!("{taste}&PersonIds=f1&PersonTypes=Actor&{cards}"));
    assert_eq!(path(taste_query("u1", Taste::Director, &c, 12)), format!("{taste}&PersonIds=f1&PersonTypes=Director&{cards}"));
    assert_eq!(path(taste_query("u1", Taste::Studio, &c, 12)), format!("{taste}&StudioIds=f1&{cards}"));
    assert_eq!(path(taste_query("u1", Taste::Genre, &c, 12)), format!("{taste}&Genres=Science%20Fiction&{cards}"));
    assert_eq!(path(collections_query("u1")), "/Items?userId=u1&IncludeItemTypes=BoxSet%2CPlaylist&Recursive=true\
        &EnableTotalRecordCount=false&SortBy=SortName&SortOrder=Ascending&Limit=100");
    assert_eq!(path(playlist_query("u1", "c1", 12)), format!("/Playlists/c1/Items?userId=u1&Limit=12&{cards}"));
    assert_eq!(path(members_query("u1", "c1", "Movie", 12)),
        format!("/Items?userId=u1&ParentId=c1&Limit=12&IncludeItemTypes=Movie&Recursive=true&SortBy=SortName&SortOrder=Ascending&{cards}"));
    assert_eq!(path(members_query("u1", "c1", "", 12)),
        format!("/Items?userId=u1&ParentId=c1&Limit=12&Recursive=true&SortBy=SortName&SortOrder=Ascending&{cards}"));
    assert_eq!(path(top_rated_query("u1", false, 12)), format!("/Items?userId=u1&IncludeItemTypes=Movie\
        &SortBy=CommunityRating%2CPremiereDate&SortOrder=Descending&Recursive=true&Limit=12&Filters=IsNotFolder&{cards}"));
    assert_eq!(path(top_rated_query("u1", true, 12)), format!("/Items?userId=u1&IncludeItemTypes=Series\
        &SortBy=CommunityRating%2CPremiereDate&SortOrder=Descending&Recursive=true&Limit=12&{cards}"));
}

/// The row identifiers are the slot's, never the source's, so a row keeps its focus memory when
/// it is drawn from another title next time.
#[test]
fn row_identities_are_stable_and_never_read_as_recently_added() {
    let ids = [because_id(0), because_id(2), taste_id(Taste::Studio, 1), collection_id(&CollectionPick { id: "AB-12".into(), name: "x".into() }),
        TRENDING_MOVIES.into(), TRENDING_SERIES.into()];
    assert_eq!(ids, ["home.because.1", "home.because.3", "home.reco.studio.2", "home.collection.ab12", "home.trending.movies",
        "home.trending.series"]);
    // the hero's stand-in pool reads every `recent` row
    assert!(ids.iter().all(|id| !id.contains("recent") && !crate::catalog::hub_title::is_recently_added_hub(id)));
}
