//! MDBList's answers, read leniently, and Litefin's rules for showing them.
//!
//! MDBList documents a title's `ratings` as `{source, value, score, votes, url}` (api.mdblist.com
//! docs, Get Media Info): `value` in the source's own units, `score` on 0-100, either one null
//! when the source has none, and numbers sometimes sent as strings. The rules are Litefin's
//! (`plugins/installed/mdblist-ratings/ratingsFormatter.js`): its alias table folds a source's
//! variant spellings into one family, the family with the most votes wins, and each family writes
//! its number one way ([`score`]). MDBList's own aggregate, the title's `score_average`, is the
//! source `mdblist`, as the Jellyfin plugin Litefin reads exposes it.
use serde_json::Value;

/// `GET /user`: the key's account, its daily request limit and how many it has used today.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Account {
    pub limit: Option<i64>,
    pub used: Option<i64>,
}

impl Account {
    pub(crate) fn parse(body: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(body).ok()?;
        let o = v.as_object()?;
        Some(Self { limit: o.get("api_requests").and_then(int), used: o.get("api_requests_count").and_then(int) })
    }
}

/// How a source's number is written (Litefin's `formatRatingValue`). The screen spells it in the
/// UI language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Score {
    /// A rounded percentage: Rotten Tomatoes' critics and audience, Trakt, MDBList's own score.
    Percent(i64),
    /// Metacritic's rounded 0-100 number, written without a sign.
    Hundred(i64),
    /// A 10-point score to one decimal, in tenths (81 is 8.1): IMDb, TMDb, Letterboxd and the rest.
    Tenths(i64),
}

impl Score {
    /// The number on 0-100, what Litefin's fresh-or-rotten mark reads.
    pub fn on_100(self) -> i64 {
        match self {
            Score::Percent(n) | Score::Hundred(n) | Score::Tenths(n) => n,
        }
    }
}

/// One rating as a row draws it: the source's family ([`canonical`]) and its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub source: String,
    pub score: Score,
}

/// Litefin's alias table: a sub-provider's or a variant spelling's family.
pub fn canonical(source: &str) -> String {
    let s = source.trim().to_ascii_lowercase();
    let family = match s.as_str() {
        "whatson_imdb" | "simkl_imdb" => "imdb",
        "whatson_tmdb" => "tmdb",
        "whatson_trakt" => "trakt",
        "whatson_tomatoes" | "rt" | "rottentomatoes" | "rotten_tomatoes" => "tomatoes",
        "whatson_popcorn" | "tomatoesaudience" | "audience" | "rotten_tomatoes_audience" => "popcorn",
        "whatson_metacritic" => "metacritic",
        "whatson_metacriticuser" | "metacriticus" | "metacritic_user" => "metacriticuser",
        "whatson_letterboxd" => "letterboxd",
        "simkl_mal" | "mal" => "myanimelist",
        "allocine" => "allocine_critics",
        _ => return s,
    };
    family.to_owned()
}

/// **Litefin's `formatRatingValue`** for family `source`: `None` when it has neither number.
///
/// * Percentages (`tomatoes`, `popcorn`, `trakt`, `mdblist`, `whatson`) and Metacritic
///   (`metacritic`, `metacriticms`) read the score first, a 0-10 number above 0 scaled up, rounded.
/// * Everything else is a 10-point score to one decimal: the value first, else the score over
///   ten, and a number above 10 divided by ten.
pub fn score(source: &str, value: Option<f64>, score: Option<f64>) -> Option<Score> {
    let up = |n: f64| if n > 0.0 && n <= 10.0 { n * 10.0 } else { n };
    match source {
        "tomatoes" | "popcorn" | "trakt" | "mdblist" | "whatson" => Some(Score::Percent(up(score.or(value)?).round() as i64)),
        "metacritic" | "metacriticms" => Some(Score::Hundred(up(score.or(value)?).round() as i64)),
        _ => {
            let mut ten = value.or(score.map(|s| s / 10.0))?;
            if ten > 10.0 {
                ten /= 10.0;
            }
            Some(Score::Tenths((ten * 10.0).round() as i64))
        }
    }
}

/// One entry of a title's `ratings`.
#[derive(Clone, Debug, PartialEq)]
struct Raw {
    source: String,
    value: Option<f64>,
    score: Option<f64>,
    votes: Option<i64>,
}

impl Raw {
    fn of(v: &Value) -> Option<Self> {
        let o = v.as_object()?;
        let source = canonical(o.get("source")?.as_str()?);
        (!source.is_empty()).then(|| Raw {
            source,
            value: o.get("value").and_then(num),
            score: o.get("score").and_then(num),
            votes: o.get("votes").and_then(int),
        })
    }
}

/// **A title's marks**, in MDBList's order (Litefin shows every source, in the order the answer
/// lists them): each family once (the entry with the most votes, the first on a tie, Litefin's
/// `dedupeEquivalentRatings`), MDBList's own `score_average` last as `mdblist` when it is a real
/// score, and every source with neither number left out. `None` for a body that is not a title.
pub(crate) fn marks(body: &[u8]) -> Option<Vec<Mark>> {
    let v: Value = serde_json::from_slice(body).ok()?;
    let o = v.as_object()?;
    let mut rows: Vec<Raw> = o.get("ratings").and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Raw::of).collect()).unwrap_or_default();
    if let Some(avg) = o.get("score_average").and_then(num).filter(|s| *s > 0.0 && *s <= 100.0) {
        match rows.iter_mut().find(|r| r.source == "mdblist") {
            Some(r) => (r.value, r.score) = (Some(avg), Some(avg)),
            None => rows.push(Raw { source: "mdblist".into(), value: Some(avg), score: Some(avg), votes: None }),
        }
    }
    let mut best: Vec<Raw> = Vec::new();
    for r in rows {
        match best.iter_mut().find(|b| b.source == r.source) {
            Some(b) if r.votes.unwrap_or(-1) > b.votes.unwrap_or(-1) => *b = r,
            Some(_) => {}
            None => best.push(r),
        }
    }
    Some(best.into_iter().filter_map(|r| Some(Mark { score: score(&r.source, r.value, r.score)?, source: r.source })).collect())
}

/// A finite number, sent as a number or as a string ("7.4"); anything else ("N/A", "") is none.
fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
    .filter(|n| n.is_finite())
}

fn int(v: &Value) -> Option<i64> {
    num(v).map(|n| n as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn marks_of(v: Value) -> Vec<(String, Score)> {
        marks(&serde_json::to_vec(&v).unwrap()).unwrap().into_iter().map(|m| (m.source, m.score)).collect()
    }

    /// Each source's number in the shape Litefin writes it, from the answer MDBList documents for
    /// Jaws (api.mdblist.com docs, Get Media Info): IMDb and Letterboxd to one decimal, TMDb's
    /// 0-100 value brought back to ten, the percentages rounded, Metacritic's number bare, Roger
    /// Ebert's four stars as Litefin reads them, a source with neither number left out and
    /// MDBList's own score last.
    #[test]
    fn every_source_reads_in_litefins_shape() {
        let jaws = json!({"title": "Jaws", "score": 86, "score_average": 86, "ratings": [
            {"source": "imdb", "value": 8.1, "score": 81, "votes": 673852, "url": 99},
            {"source": "metacritic", "value": 87, "score": 87, "votes": 21, "url": "/jaws"},
            {"source": "metacriticuser", "value": null, "score": null, "votes": null, "url": null},
            {"source": "trakt", "value": 78, "score": 78, "votes": 14033, "url": null},
            {"source": "tomatoes", "value": 97, "score": 97, "votes": 102, "url": "/m/jaws"},
            {"source": "popcorn", "value": 90, "score": 90, "votes": 250000},
            {"source": "tmdb", "value": 76, "score": 76, "votes": 10114, "url": null},
            {"source": "letterboxd", "value": 8, "score": 80, "votes": 876082, "url": "/film/jaws/"},
            {"source": "rogerebert", "value": 4, "score": null, "votes": null, "url": "great-movie-jaws-1975"},
            {"source": "myanimelist", "value": null, "score": null, "votes": null, "url": null}]});
        assert_eq!(marks_of(jaws), [
            ("imdb".into(), Score::Tenths(81)),
            ("metacritic".into(), Score::Hundred(87)),
            ("trakt".into(), Score::Percent(78)),
            ("tomatoes".into(), Score::Percent(97)),
            ("popcorn".into(), Score::Percent(90)),
            ("tmdb".into(), Score::Tenths(76)),
            ("letterboxd".into(), Score::Tenths(80)),
            ("rogerebert".into(), Score::Tenths(40)),
            ("mdblist".into(), Score::Percent(86)),
        ]);
    }

    /// Litefin's scale rules one by one: a percentage on ten is scaled up, a 10-point source on
    /// one hundred is brought down, the score stands in when the value is missing (and the value
    /// when the score is), and nothing at all is no mark.
    #[test]
    fn the_formatter_follows_litefins_scale_rules() {
        assert_eq!(score("tomatoes", None, Some(8.5)), Some(Score::Percent(85)), "a percentage sent on ten");
        assert_eq!(score("trakt", Some(77.6), None), Some(Score::Percent(78)), "the value when there is no score");
        assert_eq!(score("popcorn", Some(91.0), Some(55.0)), Some(Score::Percent(55)), "the score first");
        assert_eq!(score("metacritic", Some(7.4), None), Some(Score::Hundred(74)));
        assert_eq!(score("metacriticuser", Some(8.6), Some(86.0)), Some(Score::Tenths(86)), "a user score is on ten");
        assert_eq!(score("metacriticuser", None, Some(73.0)), Some(Score::Tenths(73)), "the score over ten");
        assert_eq!(score("tmdb", Some(72.0), Some(72.0)), Some(Score::Tenths(72)), "TMDb's 0-100 value");
        assert_eq!(score("tmdb", Some(7.25), None), Some(Score::Tenths(73)), "rounded to one decimal");
        assert_eq!(score("imdb", Some(7.0), Some(70.0)), Some(Score::Tenths(70)));
        assert_eq!(score("simkl", None, Some(64.0)), Some(Score::Tenths(64)), "an unlisted source is on ten");
        assert_eq!(score("imdb", None, None), None);
        assert_eq!(score("mdblist", None, None), None);
        assert_eq!(Score::Tenths(81).on_100(), 81);
    }

    /// Variant spellings are one family, and the family keeps the entry with the most votes; numbers
    /// sent as strings read, `N/A` does not; an entry with no source is skipped; a real
    /// `mdblist` entry is overwritten by the title's aggregate, which is never a 0.
    #[test]
    fn families_fold_and_the_best_voted_entry_wins() {
        let v = json!({"score_average": 0, "ratings": [
            {"source": "RT", "value": "61", "score": null, "votes": 10},
            {"source": "rotten_tomatoes", "value": 64, "votes": 90},
            {"source": "whatson_imdb", "value": "7.4", "votes": null},
            {"source": "imdb", "value": 7.5, "votes": 2},
            {"value": 9},
            {"source": "mdblist", "value": null, "score": 55, "votes": null},
            {"source": "letterboxd", "value": "N/A", "score": ""}]});
        assert_eq!(marks_of(v), [
            ("tomatoes".into(), Score::Percent(64)),
            ("imdb".into(), Score::Tenths(75)),
            ("mdblist".into(), Score::Percent(55)),
        ]);
        let avg = json!({"score_average": 71.4, "ratings": [{"source": "mdblist", "score": 55}]});
        assert_eq!(marks_of(avg), [("mdblist".into(), Score::Percent(71))]);
    }

    /// A title MDBList has no ratings for is an empty answer, and a body that is not a title none.
    #[test]
    fn an_empty_title_has_no_marks_and_garbage_is_no_title() {
        assert_eq!(marks_of(json!({"title": "x", "ratings": []})), []);
        assert_eq!(marks_of(json!({"error": "Not found"})), []);
        assert!(marks(b"<html>").is_none());
        assert!(marks(b"[]").is_none());
    }

    /// `GET /user` names the daily limit and the count used, as numbers or strings.
    #[test]
    fn the_account_reads_its_limit_and_use() {
        let a = Account::parse(br#"{"api_requests": 1000, "api_requests_count": "276", "username": "x"}"#).unwrap();
        assert_eq!(a, Account { limit: Some(1000), used: Some(276) });
        assert_eq!(Account::parse(b"{}").unwrap(), Account::default());
        assert!(Account::parse(b"nope").is_none());
    }
}
