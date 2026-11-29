//! Hero pool ordering and rotation across borrowed and owned pages.

use super::*;
#[allow(unused_imports)]
use super::test_support::*;

/// The rule: one page moves to the front, nothing is dropped, and nothing else is reordered.
#[test]
fn a_borrowed_page_never_opens_the_door_while_we_have_one_of_our_own() {
    let mut p = pool_of(&["friend", "friend", "", "", "friend"]);
    own_items_first(&mut p);
    assert_eq!(sources_of(&p), ["", "friend", "friend", "", "friend"]);
    assert_eq!(
        p.iter().map(|s| s.idx).collect::<Vec<_>>(),
        [2, 0, 1, 3, 4],
        "the pages themselves survive"
    );
}

#[test]
fn a_pool_that_already_opens_on_one_of_ours_is_left_exactly_alone() {
    for start in [
        vec!["", "friend", "", "friend"],
        vec!["", "", ""],
        vec!["", "friend"],
    ] {
        let mut p = pool_of(&start);
        own_items_first(&mut p);
        assert_eq!(
            sources_of(&p),
            start,
            "an ordering that already holds must not be re-derived"
        );
    }
}

/// Filtering instead of ordering would leave this account with NO hero at all.
#[test]
fn a_borrowed_only_account_still_gets_a_hero_and_it_holds_the_first_rotation() {
    let mut p = pool_of(&["friend", "friend2"]);
    own_items_first(&mut p);
    assert_eq!(
        sources_of(&p),
        ["friend", "friend2"],
        "nothing of ours to promote, so nothing moves"
    );
}

#[test]
fn the_ordering_holds_at_the_empty_and_single_page_ends() {
    let mut empty: Vec<HeroSlot> = Vec::new();
    own_items_first(&mut empty);
    assert!(empty.is_empty());
    for one in [vec![""], vec!["friend"]] {
        let mut p = pool_of(&one);
        own_items_first(&mut p);
        assert_eq!(sources_of(&p), one);
    }
}

/// The hero pool, on a MERGED deck. Two things it can only get right by knowing which source
/// each ROW came from: our own item opens the rotation, and two servers' identical ratingKeys
/// are two different films. The deck's own `source` is empty by design, so a slot that read its
/// handle from its shelf would attribute every borrowed film to nobody — and `own_items_first`
/// would think one of ours had already opened the door.
#[test]
fn the_hero_pool_opens_on_our_own_item_and_never_dedups_across_servers() {
    let _g = nj_base::testlock::serial();
    let mut o = Owner::default();
    reset(&mut o.state, &o.adapter);
    seed(&mut o.state, vec![
        src(
            0,
            "",
            HubState::Ready,
            Some(built(0, &[(100, "1")], vec![])),
        ),
        src(
            1,
            "friend",
            HubState::Ready,
            Some(built(1, &[(900, "1")], vec![])),
        ),
    ]);
    assert_eq!(
        rks(&o.state, 0),
        ["1", "1"],
        "the deck orders them by recency: theirs first"
    );
    assert_eq!(hero_pool_len(&o.state), 2, "one ratingKey, two servers, two films");
    assert_eq!(hero_pool_source(&o.state, 0), "", "the door opens on our own library");
    assert_eq!(
        hero_pool_source(&o.state, 1),
        "friend",
        "…and the borrowed film rotates in behind it, attributed"
    );
    assert!(
        std::ptr::eq(hero_pool_item(&o.state, 0).unwrap(), movie(&o.state, 1).unwrap()),
        "catalog row 1 is ours (row 0 is theirs, watched later)"
    );
    reset(&mut o.state, &o.adapter);
}

/// **Litefin's Home** (`docs/litefin-look.md` 4.2): My Media first, then Continue Watching, then the
/// source's own rows in its order (Next Up, then one Latest row per library); a source's hero shelf
/// is no row at all but the pool itself, its cards in the catalog for the hero to name.
#[test]
fn my_media_leads_the_deck_and_a_sources_hero_shelf_is_the_pool() {
    let _g = nj_base::testlock::serial();
    let mut o = Owner::default();
    reset(&mut o.state, &o.adapter);
    let mut no_art = shelf(0, "", HUB_HERO, &["h3"]);
    no_art.items[0].art.clear();
    let mut hero = shelf(0, "", HUB_HERO, &["h1", "h2"]);
    hero.items.extend(no_art.items);
    seed(&mut o.state, vec![src(0, "", HubState::Ready, Some(built(0, &[(5, "cw")], vec![
        shelf(0, "Next Up", HUB_NEXT_UP, &["next"]),
        shelf(0, "My Media", HUB_MY_MEDIA, &["films", "series"]),
        shelf(0, "Films: recently added", "movie.recentlyadded.1", &["new"]),
        hero,
    ])))]);
    let titles: Vec<&str> = (0..hub_count(&o.state)).map(|h| hub_title(&o.state, h)).collect();
    assert_eq!(titles, ["My Media", nj_platform::i18n::msg::browse_home_continue_watching(), "Next Up", "Films: recently added"]);
    assert!(hub_is_continue(&o.state, 1), "the deck is still the deck behind My Media");
    assert_eq!(rks(&o.state, 0), ["films", "series"]);
    assert_eq!(hero_pool_len(&o.state), 2, "the hero shelf, less its card without a backdrop");
    assert_eq!(hero_pool_item(&o.state, 0).unwrap().rk, "h1");
    assert_eq!(hero_pool_item(&o.state, 1).unwrap().rk, "h2");

    // without a hero shelf the pool is drawn from the deck and the recent rows, as before
    seed(&mut o.state, vec![src(0, "", HubState::Ready, Some(built(0, &[(5, "cw")], vec![
        shelf(0, "Films: recently added", "movie.recentlyadded.1", &["new"]),
    ])))]);
    assert_eq!(hero_pool_len(&o.state), 2);
    assert_eq!(hero_pool_item(&o.state, 0).unwrap().rk, "cw");
    reset(&mut o.state, &o.adapter);
}

/// A Jellyfin source projects in Litefin's order: Next Up first among its shelves (the merge puts
/// the deck and My Media ahead of it), the libraries as My Media tiles, Latest rows headed with
/// their library's name, and a hero shelf of the films and series that have a backdrop.
#[test]
fn a_jellyfin_source_projects_next_up_my_media_latest_and_the_hero() {
    let item = |json: &str| -> crate::jf::models::BaseItemDto { serde_json::from_str(json).unwrap() };
    let film = |id: &str, backdrop: bool| item(&format!(
        r#"{{"Id":"{id}","Name":"F{id}","Type":"Movie","ImageTags":{{"Primary":"p"}}{}}}"#,
        if backdrop { r#","BackdropImageTags":["b"]"# } else { "" }));
    let view = item(r#"{"Id":"aaaaaaaaaaaaa000000000000000000a","Name":"Filmy","Type":"CollectionFolder","CollectionType":"movies","ImageTags":{"Primary":"lib"}}"#);
    let episode = item(r#"{"Id":"ccccccccccccc000000000000000000c","Name":"E3","Type":"Episode","SeriesId":"ddddddddddddd000000000000000000d","SeriesName":"S","ImageTags":{"Primary":"st"},"SeriesPrimaryImageTag":"sp"}"#);
    let shelves = vec![
        crate::jf::JfShelf { identifier: HUB_MY_MEDIA.into(), title: "My Media".into(), items: vec![view], ..Default::default() },
        crate::jf::JfShelf { identifier: "movie.recentlyadded.7".into(), title: "x".into(), section: 7, library: "Filmy".into(),
            items: vec![film("bbbbbbbbbbbbb000000000000000000b", false)], ..Default::default() },
    ];
    let b = project_jf(&shelves, &[], &[episode], &[film("eeeeeeeeeeeee000000000000000000e", true), film("fffffffffffff000000000000000000f", false)], ServerId::from_raw(1),
        HomeFetch { episode_images: true, ..HomeFetch::default() });
    let ids: Vec<&str> = b.shelves.iter().map(|s| s.hub_id.as_str()).collect();
    assert_eq!(ids, [HUB_NEXT_UP, HUB_MY_MEDIA, "movie.recentlyadded.7", HUB_HERO]);
    assert_eq!(b.shelves[0].title, nj_platform::i18n::msg::home_next_up());
    assert_eq!(b.shelves[1].items[0].title, "Filmy");
    assert_eq!(b.shelves[2].title, nj_platform::i18n::msg::browse_home_hub_recently_added_in("Filmy"));
    assert_eq!(b.shelves[3].items.len(), 1, "a hero needs a backdrop");
}

// ---- home-details slice

/// A source's own pool holds the Carousel Item Count it was asked with (its `total`), up to
/// Litefin's 30, and two sources share one carousel of that size; the pool drawn from the rows
/// stays at HERO_MAX.
#[test]
fn a_sources_own_pool_holds_the_carousel_count() {
    let _g = nj_base::testlock::serial();
    let mut o = Owner::default();
    reset(&mut o.state, &o.adapter);
    let names: Vec<String> = (0..40).map(|i| format!("h{i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let asked = |slot: u16, rks: &[&str], total: usize| Shelf { total, ..shelf(slot, "", HUB_HERO, rks) };
    seed(&mut o.state, vec![src(0, "", HubState::Ready, Some(built(0, &[], vec![asked(0, &names[..40], 30)])))]);
    assert_eq!(hero_pool_len(&o.state), 30);
    seed(&mut o.state, vec![
        src(0, "", HubState::Ready, Some(built(0, &[], vec![asked(0, &names[..5], 5)]))),
        src(1, "Friend", HubState::Ready, Some(built(1, &[], vec![asked(1, &names[5..10], 5)]))),
    ]);
    assert_eq!(hero_pool_len(&o.state), 5, "two sources asked for 5 each: the carousel holds 5");
    seed(&mut o.state, vec![src(0, "", HubState::Ready, Some(built(0, &[], vec![
        shelf(0, "Films: recently added", "movie.recentlyadded.1", &names[..20])])))]);
    assert_eq!(hero_pool_len(&o.state), HERO_MAX, "a pool from the rows keeps its cap");
    reset(&mut o.state, &o.adapter);
}

/// A Jellyfin JSON item.
fn jf_item(json: &str) -> crate::jf::models::BaseItemDto {
    serde_json::from_str(json).unwrap()
}

/// Prefer Episode Images off (Litefin's default): a deck or Next Up episode's still is the series'
/// backdrop, which a landscape card draws first (`still_key`: still, thumb, art), so it shows
/// neither the episode's own picture nor the cropped series poster in `thumb`. On, its own still
/// stays. A film is never touched.
#[test]
fn prefer_episode_images_decides_the_deck_and_next_up_stills() {
    let episode = jf_item(r#"{"Id":"ccccccccccccc000000000000000000c","Name":"E3","Type":"Episode","SeriesId":"ddddddddddddd000000000000000000d","SeriesName":"S","ImageTags":{"Primary":"st"},"SeriesPrimaryImageTag":"sp","ParentBackdropItemId":"ddddddddddddd000000000000000000d","ParentBackdropImageTags":["bd"]}"#);
    let film = jf_item(r#"{"Id":"eeeeeeeeeeeee000000000000000000e","Name":"F","Type":"Movie","ImageTags":{"Primary":"p"},"BackdropImageTags":["b"]}"#);
    for on in [false, true] {
        let f = HomeFetch { episode_images: on, ..HomeFetch::default() };
        let b = project_jf(&[], &[episode.clone(), film.clone()], std::slice::from_ref(&episode), &[], ServerId::from_raw(1), f);
        let next_up = &b.shelves.iter().find(|s| s.hub_id == HUB_NEXT_UP).expect("Next Up").items[0];
        for m in [&b.cw[0].m, next_up] {
            assert!(m.art.ends_with("/art/ddddddddddddd000000000000000000d-bd"), "{}", m.art);
            assert!(m.thumb.ends_with("-sp"), "premise: the episode's thumb is the series poster: {}", m.thumb);
            if on {
                assert!(m.still.ends_with("/thumb/ccccccccccccc000000000000000000c-st"), "{}", m.still);
            } else {
                assert_eq!(m.still, m.art, "the card draws the series' backdrop");
            }
        }
        assert!(b.cw[1].m.still.is_empty() && b.cw[1].m.kind != 3, "a film has no still to touch");
    }
}

/// When the random read brings no pool (it failed, or Ignore Watched Content found nothing
/// unplayed), the source's deck and Latest rows stand in, under the same settings: watched titles
/// left out with Ignore Watched Content, the Carousel Item Count carried as the pool's `total`.
/// With the carousel off there is no pool at all.
#[test]
fn the_stand_in_pool_follows_the_carousel_settings() {
    let film = |id: &str, played: bool| jf_item(&format!(
        r#"{{"Id":"{id}","Name":"F{id}","Type":"Movie","ImageTags":{{"Primary":"p"}},"BackdropImageTags":["b"],"UserData":{{"Played":{played}}}}}"#));
    let latest = vec![crate::jf::JfShelf { identifier: "movie.recentlyadded.7".into(), title: "x".into(), section: 7,
        library: "Filmy".into(), items: vec![film("aaaaaaaaaaaaa000000000000000000a", true), film("bbbbbbbbbbbbb000000000000000000b", false)],
        ..Default::default() }];
    let deck = [film("ccccccccccccc000000000000000000c", false)];
    let pool = |f: HomeFetch| project_jf(&latest, &deck, &[], &[], ServerId::from_raw(1), f)
        .shelves.into_iter().find(|s| s.hub_id == HUB_HERO);
    let rks = |sh: &Shelf| sh.items.iter().map(|m| m.title.clone()).collect::<Vec<_>>();
    let all = pool(HomeFetch { hero_count: 3, ..HomeFetch::default() }).expect("a stand-in pool");
    assert_eq!(all.total, 3);
    assert_eq!(rks(&all).len(), 3, "the deck, then the Latest row: {:?}", rks(&all));
    let unplayed = pool(HomeFetch { hero_count: 2, hero_unplayed: true, ..HomeFetch::default() }).expect("a stand-in pool");
    assert_eq!(unplayed.total, 2);
    assert_eq!(rks(&unplayed), ["Fccccccccccccc000000000000000000c", "Fbbbbbbbbbbbbb000000000000000000b"], "no watched title");
    assert!(pool(HomeFetch { hero_count: 0, ..HomeFetch::default() }).is_none(), "the carousel off asks for none");
}

/// Home Rows Limit at its largest: every library's Latest row still fits the catalogue, which
/// grows with the rows (the budget at the default would drop the ninth library's row and all after).
#[test]
fn long_rows_keep_every_library_row() {
    let names: Vec<String> = (0..300).map(|i| format!("r{i}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let deck: Vec<(i64, &str)> = names[..24].iter().map(|&r| (1, r)).collect();
    let mut shelves = vec![shelf(0, "My Media", HUB_MY_MEDIA, &names[24..28]), shelf(0, "Next Up", HUB_NEXT_UP, &names[28..52])];
    for lib in 0..9 {
        let at = 52 + lib * 24;
        shelves.push(shelf(0, "Latest", &format!("movie.recentlyadded.{lib}"), &names[at..at + 24]));
    }
    let srcs = vec![src(0, "", HubState::Ready, Some(built(0, &deck, shelves)))];
    let latest = |budget: usize| merge_within(&srcs, &BrowseScope::standalone(), budget, &[]).1.iter()
        .filter(|h| h.hub_id.starts_with("movie.recentlyadded")).count();
    assert_eq!(latest(PMS_MAX_MOVIES), 8, "premise: the default budget drops a row");
    assert_eq!(latest(catalog_budget(24)), 9);
    assert_eq!(catalog_budget(12), PMS_MAX_MOVIES, "the default rows limit keeps the budget");
    assert_eq!(catalog_budget(8), PMS_MAX_MOVIES, "shorter rows do not shrink it");
}

/// The Home fetch reads Litefin's Home tab: the rows limit (capped at what a row draws), Next Up's
/// age, the carousel count (none with the carousel off) and Ignore Watched Content.
#[test]
fn the_home_fetch_follows_the_home_settings() {
    use crate::catalog::session::{HeroCount, HomeRowsLimit, NextUpDays, UiPrefs};
    let f = HomeFetch::default();
    assert_eq!((f.rows, f.next_up_days, f.hero_count, f.hero_unplayed, f.episode_images), (12, 365, 5, false, false));
    let mut p = UiPrefs::default();
    p.home_rows_limit = HomeRowsLimit(8);
    p.next_up_days = NextUpDays(0);
    p.hero_count = HeroCount(30);
    p.hero_ignore_watched = true;
    p.prefer_episode_images = true;
    let f = HomeFetch::of(&p);
    assert_eq!((f.rows, f.next_up_days, f.hero_count, f.hero_unplayed, f.episode_images), (8, 0, 30, true, true));
    p.home_rows_limit = HomeRowsLimit(200);
    assert_eq!(HomeFetch::of(&p).rows, MAX_SHELF_ITEMS as i64, "a row draws no more than this");
    p.hero_carousel_off = true;
    assert_eq!(HomeFetch::of(&p).hero_count, 0, "no carousel, no pool");
    assert_ne!(HomeFetch::of(&p), HomeFetch::default(), "a changed fetch is a refetch");
}
