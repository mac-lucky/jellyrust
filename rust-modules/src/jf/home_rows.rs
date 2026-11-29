//! home-rows slice: Litefin's extra Home rows, asked of Jellyfin the way Litefin asks
//! (`HomePage.js` `_getRowDescriptors` and `_getRecommendationDescriptors`, `BecauseYouWatched.js`,
//! `TasteRecommendations.js`): the Trending Movies and Trending Series rows and the additional
//! collection rows, then the Because You Watched rows and the actor, director, studio and genre
//! rows. Litefin is MPL-2.0: this follows its queries and selection rules, not its code.
//!
//! Every row is off by default ([`HomeRows::of`] the default settings is [`HomeRows::default`]),
//! and Home asks nothing of this module then. The rows are read with the rest of Home, on its
//! worker, once per Home load: the played list and the taste profile are read once and shared by
//! the rows that need them.
use std::collections::{HashMap, HashSet};

use super::api::{list_fields, Jf, JfShelf, Q};
use super::ids;
use super::models::{BaseItemDto, QueryResult};
use crate::catalog::session::ui_prefs::{CollectionPick, TrendingCollection};
use crate::catalog::session::UiPrefs;
use nj_platform::i18n::msg;

/// Minimum suggestions a Because You Watched row needs (`BYW_MIN_ITEMS`).
const BYW_MIN_ITEMS: usize = 3;
/// Recently played entries scanned for distinct source titles (`SOURCE_SCAN_LIMIT`).
const SOURCE_SCAN_LIMIT: usize = 60;
/// Recently played titles that feed the taste profile (`PROFILE_SOURCE_LIMIT`).
const PROFILE_SOURCE_LIMIT: usize = 30;
/// Billing positions counted per title.
const ACTORS_PER_TITLE: usize = 5;
const DIRECTORS_PER_TITLE: usize = 2;
/// A taste source must come from at least this many distinct titles.
const MIN_SUPPORT: usize = 2;
/// A taste row with fewer suggestions than this is not shown.
const MIN_ROW_ITEMS: usize = 3;
/// Weight of a favourite against the newest watched title (1.0).
const FAVORITE_WEIGHT: f64 = 1.5;
/// Candidate sources tried per row before giving up (`MAX_TRIES`). Litefin's Because You Watched
/// rows scan up to 60 sources one request at a time; on a television they get the taste rows'
/// bound too, so a library with little left unwatched cannot hold Home's landing for a minute.
const MAX_TRIES: usize = 5;
/// The played list Litefin asks for.
const PLAYED_LIMIT: i64 = 60;
/// Favourites that feed the taste profile.
const FAVORITES_LIMIT: i64 = 20;
/// `Fields` of the taste profile's two reads.
const DETAIL_FIELDS: &str = "People,Studios,StudioItems,Genres,GenreItems,PrimaryImageAspectRatio";

/// The four taste kinds, in Litefin's row order (`TASTE_KINDS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Taste {
    Actor,
    Director,
    Studio,
    Genre,
}

impl Taste {
    pub(crate) const ALL: [Self; 4] = [Self::Actor, Self::Director, Self::Studio, Self::Genre];

    /// The kind's word in its rows' identifiers.
    fn word(self) -> &'static str {
        match self {
            Self::Actor => "actor",
            Self::Director => "director",
            Self::Studio => "studio",
            Self::Genre => "genre",
        }
    }

    /// A row's heading, naming the row's source.
    fn title(self, source: &str) -> String {
        match self {
            Self::Actor => msg::home_rows_more_with(source),
            Self::Director => msg::home_rows_directed_by(source),
            Self::Studio => msg::home_rows_more_from(source),
            Self::Genre => msg::home_rows_because_you_like(source),
        }
    }
}

/// What the settings ask Home's fetch for. A master switch that is off clears everything under it,
/// so the default settings, and any settings that turn every row off, are [`HomeRows::default`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct HomeRows {
    pub(crate) because: bool,
    /// The taste kinds turned on, in [`Taste::ALL`]'s order.
    pub(crate) tastes: Vec<Taste>,
    /// Rows of each recommendation kind; 0 when there are none.
    pub(crate) per_type: usize,
    pub(crate) trending_movies: TrendingCollection,
    pub(crate) trending_series: TrendingCollection,
    /// A Trending row fed by a collection takes its name; false when no row could.
    pub(crate) collection_names: bool,
    pub(crate) collections: Vec<CollectionPick>,
}

impl HomeRows {
    pub(crate) fn of(p: &UiPrefs) -> Self {
        let mut rows = Self::default();
        if p.reco_rows {
            rows.because = p.because_you_watched;
            let on = [p.reco_actors, p.reco_directors, p.reco_studios, p.reco_genres];
            rows.tastes = Taste::ALL.into_iter().zip(on).filter(|(_, on)| *on).map(|(t, _)| t).collect();
            if rows.because || !rows.tastes.is_empty() {
                rows.per_type = usize::from(p.reco_row_count.0).clamp(1, 3);
            }
        }
        if p.collection_rows {
            rows.trending_movies = p.trending_movies.clone();
            rows.trending_series = p.trending_series.clone();
            rows.collections = p.custom_collections.clone();
            rows.collection_names = p.trending_collection_name
                && [&rows.trending_movies, &rows.trending_series].iter()
                    .any(|t| matches!(t, TrendingCollection::Auto | TrendingCollection::Collection(_)));
        }
        rows
    }

    /// No extra row is asked for, so nothing extra is requested.
    pub(crate) fn is_off(&self) -> bool {
        *self == Self::default()
    }

    /// The most rows these settings add to Home.
    pub(crate) fn most_rows(&self) -> usize {
        let trending = [&self.trending_movies, &self.trending_series].iter().filter(|t| ***t != TrendingCollection::None).count();
        (usize::from(self.because) + self.tastes.len()) * self.per_type + trending + self.collections.len()
    }

    fn reco_on(&self) -> bool {
        self.because || !self.tastes.is_empty()
    }

    fn collections_on(&self) -> bool {
        self.trending_movies != TrendingCollection::None || self.trending_series != TrendingCollection::None
            || !self.collections.is_empty()
    }
}

/// The extra rows one Home load found, in Litefin's order within each group: the collection rows
/// stand after Continue Watching, the recommendation rows after Next Up.
#[derive(Debug, Default, Clone)]
pub(crate) struct HomeRowShelves {
    pub(crate) collections: Vec<JfShelf>,
    pub(crate) recommendations: Vec<JfShelf>,
}

/// The identifiers the rows are known by (focus memory, restore): stable across reloads whatever
/// the row's source is this time.
pub(crate) const TRENDING_MOVIES: &str = "home.trending.movies";
pub(crate) const TRENDING_SERIES: &str = "home.trending.series";
fn collection_id(pick: &CollectionPick) -> String {
    format!("home.collection.{}", ids::normalize(&pick.id))
}
fn because_id(slot: usize) -> String {
    format!("home.because.{}", slot + 1)
}
fn taste_id(taste: Taste, slot: usize) -> String {
    format!("home.reco.{}.{}", taste.word(), slot + 1)
}

fn shelf(identifier: String, title: String, items: Vec<BaseItemDto>) -> JfShelf {
    JfShelf { identifier, title, key: String::new(), section: 0, library: String::new(), items }
}

// ---- the selection rules (pure) ------------------------------------------------------------

/// A recently played title a row can be drawn from.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Source {
    id: String,
    name: String,
}

/// One recommendation row: the title, person, studio or genre it came from and its items.
#[derive(Clone, Debug)]
struct RecoRow {
    source: String,
    items: Vec<BaseItemDto>,
}

/// Recently played items as distinct source titles, newest first; an episode stands for its
/// series, so one binge does not fill every row (`pickSources`).
fn pick_sources(played: &[BaseItemDto]) -> Vec<Source> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in played {
        let episode = item.kind == "Episode" && item.series_id.as_deref().is_some_and(|s| !s.is_empty());
        let (id, name) = if episode {
            (item.series_id.as_deref().unwrap_or(""), item.series_name.as_deref().unwrap_or(""))
        } else {
            (item.id.as_str(), item.name.as_str())
        };
        let key = ids::normalize(id);
        if key.is_empty() || name.is_empty() || !seen.insert(key.clone()) {
            continue;
        }
        out.push(Source { id: key, name: name.to_string() });
    }
    out
}

fn played(item: &BaseItemDto) -> bool {
    item.user_data.as_ref().is_some_and(|u| u.played)
}

/// `items` without the ones already watched or in `exclude` (`filterSimilar`).
fn usable(items: Vec<BaseItemDto>, exclude: &HashSet<String>) -> Vec<BaseItemDto> {
    items.into_iter().filter(|i| !i.id.is_empty() && !exclude.contains(&ids::normalize(&i.id)) && !played(i)).collect()
}

/// `rows` Because You Watched rows, slot by slot (`createBecauseWatchedLoader`): each takes the next
/// source whose similar titles still hold [`BYW_MIN_ITEMS`] the viewer has not watched and no
/// earlier row suggested; a failed read moves on to the next source. A slot that finds none is
/// `None`. Every suggestion a row takes joins `exclude`.
fn because_rows(sources: &[Source], rows: usize, exclude: &mut HashSet<String>,
    similar: &mut dyn FnMut(&str) -> Option<Vec<BaseItemDto>>) -> Vec<Option<RecoRow>> {
    let mut cursor = 0;
    (0..rows).map(|_| {
        let mut tries = 0;
        while cursor < sources.len() && tries < MAX_TRIES {
            let source = &sources[cursor];
            cursor += 1;
            tries += 1;
            let Some(found) = similar(&source.id) else { continue };
            let items = usable(found, exclude);
            if items.len() < BYW_MIN_ITEMS {
                continue;
            }
            exclude.extend(items.iter().map(|i| ids::normalize(&i.id)));
            return Some(RecoRow { source: source.name.clone(), items });
        }
        None
    }).collect()
}

/// A person, studio or genre the viewer's taste leans to: its weight and how many distinct titles
/// stand behind it.
#[derive(Clone, Debug, PartialEq)]
struct Candidate {
    id: String,
    name: String,
    score: f64,
    support: usize,
}

/// The viewer's taste per kind, best first (`buildTasteProfile`).
#[derive(Debug, Default)]
struct Profile([Vec<Candidate>; 4]);

impl Profile {
    fn of(&self, taste: Taste) -> &[Candidate] {
        &self.0[taste as usize]
    }
}

/// Rank people, studios and genres by how much of the viewer's recent viewing they cover: the
/// newest watched title counts 1 and older ones fade (`1 / (1 + 0.15 i)`), a favourite counts 1.5;
/// only the top five billed actors and two directors of a title count; a studio needs an id (its
/// rows filter by `StudioIds`), a genre is known by its name.
fn taste_profile(watched: &[BaseItemDto], favorites: &[BaseItemDto]) -> Profile {
    // per kind: id -> (name, score, titles)
    let mut maps: [HashMap<String, (String, f64, HashSet<String>)>; 4] = Default::default();
    let mut add = |kind: Taste, id: &str, name: &str, weight: f64, item: &str| {
        if id.is_empty() || name.is_empty() {
            return;
        }
        let entry = maps[kind as usize].entry(id.to_string()).or_insert_with(|| (name.to_string(), 0.0, HashSet::new()));
        entry.1 += weight;
        entry.2.insert(item.to_string());
    };
    let mut collect = |item: &BaseItemDto, weight: f64| {
        let (mut actors, mut directors) = (0, 0);
        for p in &item.people {
            if p.kind == "Actor" && actors < ACTORS_PER_TITLE {
                add(Taste::Actor, &p.id, &p.name, weight, &item.id);
                actors += 1;
            } else if p.kind == "Director" && directors < DIRECTORS_PER_TITLE {
                add(Taste::Director, &p.id, &p.name, weight, &item.id);
                directors += 1;
            }
        }
        for s in &item.studios {
            add(Taste::Studio, &s.id, &s.name, weight, &item.id);
        }
        for g in &item.genres {
            add(Taste::Genre, g, g, weight, &item.id);
        }
    };
    for (i, item) in watched.iter().enumerate() {
        collect(item, 1.0 / (1.0 + i as f64 * 0.15));
    }
    for item in favorites {
        collect(item, FAVORITE_WEIGHT);
    }
    // shortcut: names tie-break by code point, where Litefin uses the locale's collation; it only
    // orders candidates of equal score and support.
    Profile(maps.map(|m| {
        let mut list: Vec<Candidate> = m.into_iter()
            .map(|(id, (name, score, titles))| Candidate { id, name, score, support: titles.len() }).collect();
        list.sort_by(|a, b| b.score.total_cmp(&a.score).then(b.support.cmp(&a.support)).then(a.name.cmp(&b.name)));
        list
    }))
}

/// `details` in the order of `order` (the played list's recency), titles it does not name left out:
/// the server answers an `Ids` read in its own order.
fn in_order(details: Vec<BaseItemDto>, order: &[String]) -> Vec<BaseItemDto> {
    let rank: HashMap<&str, usize> = order.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
    let mut kept: Vec<(usize, BaseItemDto)> = details.into_iter()
        .filter_map(|d| rank.get(ids::normalize(&d.id).as_str()).map(|&r| (r, d))).collect();
    kept.sort_by_key(|(r, _)| *r);
    kept.into_iter().map(|(_, d)| d).collect()
}

/// `rows` rows of one taste kind, slot by slot (`createTasteRowLoader` with `claimTitles` off, as
/// Home uses it): each tries the best [`MAX_TRIES`] candidates of at least [`MIN_SUPPORT`] titles
/// that no earlier row of the kind used, and keeps the first whose titles, less the watched ones,
/// the ones in `exclude` and the ones an earlier row of the kind showed, still hold
/// [`MIN_ROW_ITEMS`]; it shows `limit` of them. A failed read moves on to the next candidate.
fn taste_rows(candidates: &[Candidate], rows: usize, limit: usize, exclude: &HashSet<String>,
    fetch: &mut dyn FnMut(&Candidate) -> Option<Vec<BaseItemDto>>) -> Vec<Option<RecoRow>> {
    let mut used: HashSet<&str> = HashSet::new();
    let mut claimed: HashSet<String> = HashSet::new();
    (0..rows).map(|_| {
        let tries: Vec<&Candidate> = candidates.iter()
            .filter(|c| c.support >= MIN_SUPPORT && !used.contains(c.id.as_str())).take(MAX_TRIES).collect();
        for candidate in tries {
            used.insert(&candidate.id);
            let Some(found) = fetch(candidate) else { continue };
            let items: Vec<BaseItemDto> = usable(usable(found, exclude), &claimed).into_iter().take(limit).collect();
            if items.len() < MIN_ROW_ITEMS {
                continue;
            }
            claimed.extend(items.iter().map(|i| ids::normalize(&i.id)));
            return Some(RecoRow { source: candidate.name.clone(), items });
        }
        None
    }).collect()
}

/// The collection Trending Auto picks (`HomePage.js` keywords): the first collection or playlist
/// whose name matches the earliest of the type's patterns, case-insensitively.
fn trending_match(listed: &[BaseItemDto], series: bool) -> Option<&BaseItemDto> {
    /// `a.*b`.
    fn then(h: &str, a: &str, b: &str) -> bool {
        h.find(a).is_some_and(|i| h[i + a.len()..].contains(b))
    }
    /// `em\s*alta` right at the start of `rest`, after optional space.
    fn em_alta(rest: &str) -> bool {
        rest.trim_start().strip_prefix("em").is_some_and(|r| r.trim_start().starts_with("alta"))
    }
    /// `<stem>s?\s*em\s*alta`.
    fn stem_em_alta(h: &str, stems: &[&str]) -> bool {
        stems.iter().any(|stem| h.match_indices(stem).any(|(i, _)| {
            let rest = &h[i + stem.len()..];
            em_alta(rest) || rest.strip_prefix('s').is_some_and(em_alta)
        }))
    }
    let movies: [fn(&str) -> bool; 4] = [
        |h| stem_em_alta(h, &["filme"]),
        |h| h.match_indices("em").any(|(i, _)| em_alta(&h[i..])),
        |h| then(h, "trending", "movie"),
        |h| h.contains("trending"),
    ];
    let shows: [fn(&str) -> bool; 4] = [
        |h| stem_em_alta(h, &["serie", "s\u{e9}rie"]),
        |h| then(h, "tv", "trending"),
        |h| then(h, "trending", "show"),
        |h| then(h, "trending", "series"),
    ];
    let names: Vec<String> = listed.iter().map(|c| c.name.to_lowercase()).collect();
    (if series { shows } else { movies }).iter()
        .find_map(|pattern| names.iter().position(|n| pattern(n)).map(|i| &listed[i]))
}

// ---- the requests, as Litefin sends them (its `getItems` defaults included), with the fields
// a card draws -------------------------------------------------------------------------------

/// What a card draws, as Home's other rows ask for it.
fn cards(q: Q) -> Q {
    q.s("Fields", list_fields()).s("ImageTypeLimit", "1").s("EnableImageTypes", "Primary,Backdrop,Logo,Thumb")
}

/// The viewer's recently played films and episodes, newest first.
fn played_query(uid: &str) -> Q {
    Q::new("/Items").s("userId", uid).s("Filters", "IsPlayed").s("SortBy", "DatePlayed").s("SortOrder", "Descending")
        .s("IncludeItemTypes", "Movie,Episode").s("Fields", "SeriesId,SeriesName").i("Limit", PLAYED_LIMIT).b("Recursive", true)
}

fn similar_query(uid: &str, id: &str, limit: i64) -> Q {
    cards(Q::new(format!("/Items/{id}/Similar")).s("userId", uid).i("Limit", limit + 6).s("IncludeItemTypes", "Movie,Series"))
}

/// The played titles' people, studios and genres.
fn details_query(uid: &str, ids: &[String]) -> Q {
    Q::new("/Items").s("userId", uid).s("Ids", &ids.join(",")).i("Limit", ids.len() as i64).s("SortBy", "SortName")
        .s("Fields", DETAIL_FIELDS).b("Recursive", true)
}

fn favorites_query(uid: &str) -> Q {
    Q::new("/Items").s("userId", uid).s("Filters", "IsFavorite").s("IncludeItemTypes", "Movie,Series")
        .i("Limit", FAVORITES_LIMIT).s("Fields", DETAIL_FIELDS).b("Recursive", true).s("SortBy", "SortName")
        .s("SortOrder", "Ascending")
}

/// Unwatched films and series of one taste source, at random from a pool wide enough that a row
/// of `limit` survives what is left out.
fn taste_query(uid: &str, taste: Taste, source: &Candidate, limit: i64) -> Q {
    let q = Q::new("/Items").s("userId", uid).s("IncludeItemTypes", "Movie,Series").s("Filters", "IsUnplayed")
        .s("SortBy", "Random").i("Limit", limit * 2 + 10).b("Recursive", true);
    let q = match taste {
        Taste::Actor => q.s("PersonIds", &source.id).s("PersonTypes", "Actor"),
        Taste::Director => q.s("PersonIds", &source.id).s("PersonTypes", "Director"),
        Taste::Studio => q.s("StudioIds", &source.id),
        Taste::Genre => q.s("Genres", &source.name),
    };
    cards(q)
}

/// Every collection and playlist the viewer can see.
fn collections_query(uid: &str) -> Q {
    Q::new("/Items").s("userId", uid).s("IncludeItemTypes", "BoxSet,Playlist").b("Recursive", true)
        .b("EnableTotalRecordCount", false).s("SortBy", "SortName").s("SortOrder", "Ascending").i("Limit", 100)
}

fn playlist_query(uid: &str, id: &str, limit: i64) -> Q {
    cards(Q::new(format!("/Playlists/{id}/Items")).s("userId", uid).i("Limit", limit))
}

/// A collection's members of `types` (all of them for `""`).
fn members_query(uid: &str, id: &str, types: &str, limit: i64) -> Q {
    cards(Q::new("/Items").s("userId", uid).s("ParentId", id).i("Limit", limit).s("IncludeItemTypes", types)
        .b("Recursive", true).s("SortBy", "SortName").s("SortOrder", "Ascending"))
}

/// The best rated films (never a folder) or series.
fn top_rated_query(uid: &str, series: bool, limit: i64) -> Q {
    cards(Q::new("/Items").s("userId", uid).s("IncludeItemTypes", if series { "Series" } else { "Movie" })
        .s("SortBy", "CommunityRating,PremiereDate").s("SortOrder", "Descending").b("Recursive", true).i("Limit", limit)
        .s("Filters", if series { "" } else { "IsNotFolder" }))
}

/// What a collection or playlist id is known to be.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Only its id: asked as a playlist first, then as a collection.
    Unknown,
    Playlist,
    BoxSet,
}

impl Jf<'_> {
    /// The extra Home rows `rows` asks for, `limit` items each. Nothing is requested while every
    /// row is off. The collection rows are read beside the recommendation rows; the played list
    /// and the taste profile are read once for every row that needs them.
    pub(crate) fn home_rows(&self, rows: &HomeRows, limit: i64) -> HomeRowShelves {
        if rows.is_off() {
            return HomeRowShelves::default();
        }
        let Some(uid) = self.user_id() else { return HomeRowShelves::default() };
        let uid = uid.as_str();
        std::thread::scope(|s| {
            let collections = rows.collections_on()
                .then(|| nj_base::task::beside(s, "home-collections", move || self.collection_rows(rows, uid, limit)));
            let recommendations = if rows.reco_on() { self.recommendation_rows(rows, uid, limit) } else { Vec::new() };
            HomeRowShelves { collections: collections.map_or_else(Vec::new, |c| c.finish()), recommendations }
        })
    }

    /// The viewer's collections and playlists by name, for the Settings pages that pick them.
    pub(crate) fn home_collections(&self) -> Option<Vec<CollectionPick>> {
        let uid = self.user_id()?;
        let r: QueryResult<BaseItemDto> = self.get(&collections_query(&uid).build())?;
        Some(r.items.into_iter().filter(|c| !c.id.is_empty()).map(|c| CollectionPick { id: ids::normalize(&c.id), name: c.name }).collect())
    }

    fn list(&self, q: Q) -> Option<Vec<BaseItemDto>> {
        self.get::<QueryResult<BaseItemDto>>(&q.build()).map(|r| r.items)
    }

    fn some(&self, q: Q) -> Option<Vec<BaseItemDto>> {
        self.list(q).filter(|items| !items.is_empty())
    }

    /// A collection's or playlist's items in its order: a playlist's own list, else the
    /// collection's members of `types`, else all its members.
    fn members(&self, uid: &str, id: &str, kind: Kind, types: &str, limit: i64) -> Option<Vec<BaseItemDto>> {
        if kind != Kind::BoxSet {
            if let Some(items) = self.some(playlist_query(uid, id, limit)) {
                return Some(items);
            }
            if kind == Kind::Playlist {
                return None;
            }
        }
        self.some(members_query(uid, id, types, limit)).or_else(|| self.some(members_query(uid, id, "", limit)))
    }

    /// The Trending rows, then each additional collection's.
    fn collection_rows(&self, rows: &HomeRows, uid: &str, limit: i64) -> Vec<JfShelf> {
        let auto = [&rows.trending_movies, &rows.trending_series].iter().any(|t| **t == TrendingCollection::Auto);
        // one read of the list, shared by both Auto rows
        let listed = if auto { self.list(collections_query(uid)).unwrap_or_default() } else { Vec::new() };
        let mut out = Vec::new();
        for (choice, series, id) in [(&rows.trending_movies, false, TRENDING_MOVIES), (&rows.trending_series, true, TRENDING_SERIES)] {
            if let Some((title, items)) = self.trending(choice, series, rows.collection_names, &listed, uid, limit) {
                out.push(shelf(id.to_string(), title, items));
            }
        }
        for pick in &rows.collections {
            if let Some(items) = self.members(uid, &pick.id, Kind::Unknown, "Movie,Series", limit) {
                out.push(shelf(collection_id(pick), pick.name.clone(), items));
            }
        }
        out
    }

    /// One Trending row's heading and items: the chosen collection's, or the one Auto finds, else
    /// (Top rated, or the collection had nothing) the best rated titles of its type.
    fn trending(&self, choice: &TrendingCollection, series: bool, names: bool, listed: &[BaseItemDto], uid: &str, limit: i64)
        -> Option<(String, Vec<BaseItemDto>)> {
        let types = if series { "Series" } else { "Movie" };
        let mut title = if series { msg::home_rows_trending_series() } else { msg::home_rows_trending_movies() }.to_string();
        match choice {
            TrendingCollection::None => return None,
            TrendingCollection::Collection(pick) => {
                // the stored name heads the row from the start, as in Litefin
                if names && !pick.name.is_empty() {
                    title.clone_from(&pick.name);
                }
                if let Some(items) = self.members(uid, &pick.id, Kind::Unknown, types, limit) {
                    return Some((title, items));
                }
            }
            TrendingCollection::Auto => {
                if let Some(found) = trending_match(listed, series) {
                    let kind = if found.kind == "Playlist" { Kind::Playlist } else { Kind::BoxSet };
                    if let Some(items) = self.members(uid, &ids::normalize(&found.id), kind, types, limit) {
                        if names && !found.name.is_empty() {
                            title.clone_from(&found.name);
                        }
                        return Some((title, items));
                    }
                }
            }
            TrendingCollection::TopRated => {}
        }
        self.some(top_rated_query(uid, series, limit)).map(|items| (title, items))
    }

    /// The Because You Watched rows, then each taste kind's, from one played list.
    fn recommendation_rows(&self, rows: &HomeRows, uid: &str, limit: i64) -> Vec<JfShelf> {
        let Some(played) = self.list(played_query(uid)) else { return Vec::new() };
        let per_type = rows.per_type;
        let take = usize::try_from(limit).unwrap_or(0);
        let (because, tastes) = std::thread::scope(|s| {
            let played = &played;
            let because = rows.because.then(|| nj_base::task::beside(s, "home-because", move || {
                let mut sources = pick_sources(played);
                sources.truncate(SOURCE_SCAN_LIMIT);
                // never suggest something the viewer just watched
                let mut exclude: HashSet<String> = sources.iter().map(|s| s.id.clone()).collect();
                because_rows(&sources, per_type, &mut exclude, &mut |id| self.list(similar_query(uid, id, limit)))
            }));
            let tastes = self.taste_kind_rows(rows, uid, played, limit, take);
            (because.map_or_else(Vec::new, |b| b.finish()), tastes)
        });
        let mut out = Vec::new();
        for (slot, row) in because.into_iter().enumerate() {
            if let Some(row) = row {
                let items = row.items.into_iter().take(take).collect();
                out.push(shelf(because_id(slot), msg::home_rows_because_watched(&row.source), items));
            }
        }
        for (taste, slots) in tastes {
            for (slot, row) in slots.into_iter().enumerate() {
                if let Some(row) = row {
                    out.push(shelf(taste_id(taste, slot), taste.title(&row.source), row.items));
                }
            }
        }
        out
    }

    /// Each taste kind's rows, from one profile of the played titles and the favourites. A failed
    /// read of the played titles' details leaves the profile empty, as in Litefin; failed
    /// favourites only weigh nothing.
    fn taste_kind_rows(&self, rows: &HomeRows, uid: &str, played: &[BaseItemDto], limit: i64, take: usize)
        -> Vec<(Taste, Vec<Option<RecoRow>>)> {
        if rows.tastes.is_empty() {
            return Vec::new();
        }
        let mut sources = pick_sources(played);
        sources.truncate(PROFILE_SOURCE_LIMIT);
        let order: Vec<String> = sources.into_iter().map(|s| s.id).collect();
        let (details, favorites) = std::thread::scope(|s| {
            let favorites = nj_base::task::beside(s, "home-favorites", || self.list(favorites_query(uid)).unwrap_or_default());
            let details = if order.is_empty() { Some(Vec::new()) } else { self.list(details_query(uid, &order)) };
            (details, favorites.finish())
        });
        let Some(details) = details else { return Vec::new() };
        let profile = taste_profile(&in_order(details, &order), &favorites);
        let exclude: HashSet<String> = order.iter().cloned().collect();
        rows.tastes.iter().map(|&taste| {
            let found = taste_rows(profile.of(taste), rows.per_type, take, &exclude,
                &mut |c| self.list(taste_query(uid, taste, c, limit)));
            (taste, found)
        }).collect()
    }
}

#[cfg(test)]
#[path = "home_rows_tests.rs"]
mod tests;
