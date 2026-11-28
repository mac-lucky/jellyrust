//! home-rows slice: the option types of Litefin's extra Home rows (`docs/litefin-settings.md` 3):
//! the recommendation rows and the collection rows. Every row is off by default, Litefin's
//! default, so Home is what it was until one is turned on.
use serde::{Deserialize, Deserializer, Serialize};

/// Recommendation Rows Per Type: rows of each recommendation kind, 1 to 3.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub(crate) struct RecoRowCount(pub(crate) u16);

impl Default for RecoRowCount {
    fn default() -> Self { Self(1) }
}

impl RecoRowCount {
    /// Every option, in the order the picker lists them.
    pub(crate) const LADDER: &'static [u16] = &[1, 2, 3];
}

impl<'de> Deserialize<'de> for RecoRowCount {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = u16::deserialize(d)?;
        Self::LADDER.contains(&v).then_some(Self(v)).ok_or_else(|| serde::de::Error::custom("not an option"))
    }
}

/// A collection or playlist the viewer picked, by its server id; the name heads its row and reads
/// out in Settings without asking the server again (Litefin stores the pair the same way).
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq, Eq)]
pub(crate) struct CollectionPick {
    pub(crate) id: String,
    pub(crate) name: String,
}

/// What feeds a Trending row: nothing (no row), Litefin's search for a collection named like
/// "Trending", the best rated titles, or one collection or playlist.
#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum TrendingCollection {
    #[default]
    None,
    Auto,
    TopRated,
    Collection(CollectionPick),
}

/// A write the Home rows' collection pages make: one of the two Trending choices, or the whole
/// list of additional collections.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum HomeRowsEdit {
    Trending { series: bool, choice: TrendingCollection },
    Collections(Vec<CollectionPick>),
}

impl HomeRowsEdit {
    pub(crate) fn apply(self, p: &mut super::UiPrefs) {
        match self {
            Self::Trending { series: false, choice } => p.trending_movies = choice,
            Self::Trending { series: true, choice } => p.trending_series = choice,
            Self::Collections(list) => p.custom_collections = list,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::UiPrefs;
    use super::*;

    /// Off by default, nothing written; a stored choice round-trips; an unknown one softens to off.
    #[test]
    fn the_home_rows_default_off_and_round_trip() {
        let p = UiPrefs::default();
        assert!(!p.reco_rows && !p.because_you_watched && !p.collection_rows && !p.trending_collection_name);
        assert!(!p.reco_actors && !p.reco_directors && !p.reco_studios && !p.reco_genres);
        assert_eq!((p.reco_row_count.0, &p.trending_movies, &p.trending_series), (1, &TrendingCollection::None, &TrendingCollection::None));
        assert!(p.custom_collections.is_empty());
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
        let mut q = UiPrefs::default();
        HomeRowsEdit::Trending { series: true, choice: TrendingCollection::Collection(CollectionPick { id: "c1".into(), name: "Picks".into() }) }.apply(&mut q);
        HomeRowsEdit::Trending { series: false, choice: TrendingCollection::TopRated }.apply(&mut q);
        HomeRowsEdit::Collections(vec![CollectionPick { id: "p2".into(), name: "Weekend".into() }]).apply(&mut q);
        q.reco_row_count = RecoRowCount(3);
        let back: UiPrefs = serde_json::from_str(&serde_json::to_string(&q).unwrap()).unwrap();
        assert_eq!(back, q);
        let soft: UiPrefs = serde_json::from_str(r#"{"trending_movies":"sideways","reco_row_count":7,"reco_rows":true}"#).unwrap();
        assert_eq!((soft.trending_movies, soft.reco_row_count.0), (TrendingCollection::None, 1));
        assert!(soft.reco_rows, "a neighbour keeps its value");
    }
}
