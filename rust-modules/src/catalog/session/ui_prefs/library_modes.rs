//! library-modes slice: the option types of Litefin's Default Library View Mode with its per-mode
//! Default Items Per Row, Library Thumbnails and Disable BlurHash in Library
//! (`docs/litefin-settings.md` 2, 3 and 9). The stored names are Litefin's own values; each default
//! is Litefin's, which is also what every build before these rows drew (the poster grid, the
//! libraries' own art on My Media, no BlurHash placeholder).
use serde::{Deserialize, Deserializer, Serialize};

use super::{GridColumns, UiPrefs};

/// Default Library View Mode: how the Library's grid draws its titles.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum LibraryView {
    /// The 2:3 poster grid, four to seven a row.
    #[default]
    Poster,
    /// Tighter posters, eight to twelve a row.
    SmallPoster,
    /// 16:9 landscape stills.
    Thumb,
    /// Wide banners, the title's Banner image.
    Banner,
    /// One row per title, its poster and its facts.
    List,
}

impl LibraryView {
    pub(crate) const LADDER: [Self; 5] = [Self::Poster, Self::SmallPoster, Self::Thumb, Self::Banner, Self::List];
}

numeric_choice!(
    /// Default Items Per Row in the small-poster view. 9 is Litefin's default.
    SmallPosterColumns, 9, [8, 9, 10, 12]);
numeric_choice!(
    /// Default Items Per Row in the thumb view. 4 is Litefin's default and the Episodes grid every
    /// build drew.
    ThumbColumns, 4, [3, 4, 5, 6]);
numeric_choice!(
    /// Default Items Per Row in the banner view: Litefin's Layout tab offers two or three.
    BannerColumns, 3, [2, 3]);

/// The key a View Mode pick is kept under: the library's (its section key) for its own listing,
/// with the listing type's code for another of its listings (`tab`), as Litefin keeps a tab's view
/// apart from its library's.
pub(crate) fn view_pick_key(library: i64, tab: Option<u32>) -> String {
    match tab { Some(tab) => format!("{library}:{tab}"), None => library.to_string() }
}

impl UiPrefs {
    /// The view library `library`'s listing `tab` draws: its own pick, else its library's, else
    /// Default Library View Mode.
    pub(crate) fn library_view_of(&self, library: i64, tab: Option<u32>) -> LibraryView {
        tab.and_then(|tab| self.library_view_picks.get(&view_pick_key(library, Some(tab))))
            .or_else(|| self.library_view_picks.get(&view_pick_key(library, None)))
            .copied().unwrap_or(self.library_view)
    }

    /// Whether a listing of `library` may draw `view`: the default is it, or one of its picks.
    pub(crate) fn library_may_show(&self, library: i64, view: LibraryView) -> bool {
        let own = library.to_string();
        self.library_view == view || self.library_view_picks.iter()
            .any(|(key, v)| *v == view && key.split(':').next() == Some(own.as_str()))
    }

    /// The columns Default Items Per Row holds for `view` (1 for the list).
    pub(crate) fn library_columns(&self, view: LibraryView) -> u16 {
        match view {
            LibraryView::Poster => self.grid_columns.0,
            LibraryView::SmallPoster => self.small_poster_columns.0,
            LibraryView::Thumb => self.thumb_columns.0,
            LibraryView::Banner => self.banner_columns.0,
            LibraryView::List => 1,
        }
    }

    /// `view`'s column ladder, the Items per row row's options in that view (none for the list).
    pub(crate) fn library_column_ladder(view: LibraryView) -> &'static [u16] {
        match view {
            LibraryView::Poster => GridColumns::LADDER,
            LibraryView::SmallPoster => SmallPosterColumns::LADDER,
            LibraryView::Thumb => ThumbColumns::LADDER,
            LibraryView::Banner => BannerColumns::LADDER,
            LibraryView::List => &[],
        }
    }
}

/// Library Thumbnails: what a My Media tile draws.
#[derive(Serialize, Deserialize, Default, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum LibraryThumbs {
    /// The library's own image from the server (Litefin's "From Jellyfin").
    #[default]
    Off,
    /// One random backdrop of the library's titles, kept until Regenerate Thumbnails.
    Static,
    /// A new random backdrop each time Home loads its rows.
    Dynamic,
}

impl LibraryThumbs {
    pub(crate) const LADDER: [Self; 3] = [Self::Off, Self::Static, Self::Dynamic];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn litefins_names_round_trip_and_the_defaults_store_nothing() {
        let p = UiPrefs::default();
        assert_eq!((p.library_view, p.library_thumbs, p.library_blurhash, p.library_thumb_seed), (LibraryView::Poster,
            LibraryThumbs::Off, false, 0));
        assert_eq!((p.library_columns(LibraryView::SmallPoster), p.library_columns(LibraryView::Thumb),
            p.library_columns(LibraryView::Banner), p.library_columns(LibraryView::List)), (9, 4, 3, 1));
        assert_eq!(serde_json::to_string(&p).unwrap(), "{}");
        let names: Vec<_> = LibraryView::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect();
        assert_eq!(names, ["\"poster\"", "\"small-poster\"", "\"thumb\"", "\"banner\"", "\"list\""]);
        let names: Vec<_> = LibraryThumbs::LADDER.iter().map(|v| serde_json::to_string(v).unwrap()).collect();
        assert_eq!(names, ["\"off\"", "\"static\"", "\"dynamic\""]);
        let q: UiPrefs = serde_json::from_str(r#"{"library_view":"list","small_poster_columns":12,"banner_columns":5,
            "library_thumbs":"static","library_thumb_seed":3,"library_blurhash":true}"#).unwrap();
        assert_eq!((q.library_view, q.library_columns(LibraryView::SmallPoster)), (LibraryView::List, 12));
        assert_eq!(q.banner_columns, BannerColumns::default(), "5 is not on the banner's list");
        assert_eq!((q.library_thumbs, q.library_thumb_seed, q.library_blurhash), (LibraryThumbs::Static, 3, true));
        let q: UiPrefs = serde_json::from_str(r#"{"library_view":"mosaic","library_thumbs":7}"#).unwrap();
        assert_eq!((q.library_view, q.library_thumbs), (LibraryView::Poster, LibraryThumbs::Off), "an unknown value softens");
    }

    /// A View Mode pick holds for its own library and listing type: a listing type without one
    /// takes its library's, a library without one the default, and the default stays the default.
    #[test]
    fn a_view_pick_belongs_to_its_library_and_listing() {
        let mut p = UiPrefs { library_view: LibraryView::Thumb, ..Default::default() };
        assert_eq!(p.library_view_of(7, None), LibraryView::Thumb, "no pick: the default");
        p.library_view_picks.insert(view_pick_key(7, None), LibraryView::List);
        p.library_view_picks.insert(view_pick_key(7, Some(2)), LibraryView::Banner);
        assert_eq!((p.library_view_of(7, None), p.library_view_of(7, Some(2)), p.library_view_of(7, Some(5))),
            (LibraryView::List, LibraryView::Banner, LibraryView::List));
        assert_eq!(p.library_view_of(17, None), LibraryView::Thumb, "another library keeps the default");
        assert!(p.library_may_show(7, LibraryView::Banner) && !p.library_may_show(17, LibraryView::Banner));
        assert!(!p.library_may_show(77, LibraryView::Banner), "a library is its whole key, not a prefix");
        let q: UiPrefs = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(q.library_view_picks, p.library_view_picks, "kept as Litefin's names");
        assert_eq!(serde_json::to_value(&p).unwrap()["library_view_picks"]["7:2"], "banner");
    }
}
