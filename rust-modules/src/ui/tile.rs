//! `Tile` — the library's item abstraction for a shelf tile (restructure spec §10): the title,
//! the poster (a server id + path, resolved through `ui::tex`), the resume progress and the
//! watch marks — and [`TileFacts`], the plain value the application fills from its catalog row.
//! The widgets that draw a tile ask a `&dyn Tile` or read a [`TileFacts`] and never a Plex type,
//! which is the boundary the layer gate (§2.1, `docs/module-layers.md`) holds: `ui` names no
//! application type, so a caller above it (a screen) converts its row INTO these facts
//! (`screens::registry::tile_facts::of` is the one converter for a `pms::PmsMovie`) rather than
//! the library reaching into the row. [`TileFacts`] is itself a [`Tile`]. Phase 3a:
//! `widgets::poster_mark` reads through [`Tile`].
//!
//! The trait itself is `nj_base::tile::Tile`, defined in `base` so that the data layer can implement
//! it without naming `ui` (and `ui` without naming the data layer); this is its library spelling.

pub(crate) use nj_base::tile::Tile;

/// What an item IS, as far as a tile's caption and art care. The library draws a season, an
/// episode and a collection differently from everything else, so those three are named; a movie
/// and a show are named for completeness, and a kind the application sends that the library has no
/// rule for is [`TileKind::Other`] (it reads as none of the three).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum TileKind {
    #[default]
    Movie,
    Show,
    Season,
    Episode,
    Collection,
    /// An actor's credit on a Cast & Crew card: worded "as {role}" under the name.
    Person,
    /// A crew member's credit: the job under the name, as it is.
    Crew,
    Other,
}

/// How far into an item the viewer is: the resume bar's fraction and the time still to play.
/// Present exactly when the application's own resume rule says the item is IN PROGRESS, so the
/// bar, the watched mark and the Continue Watching caption all read one answer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Resume {
    /// Played fraction, 0..1 — the resume bar's width.
    pub frac: f32,
    /// Milliseconds left to play — the Continue Watching caption's "8 min left".
    pub left_ms: i64,
}

/// What a catalog card's label block says (Litefin's Card Labels).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CardLabels {
    #[default]
    TitleAndSubtitle,
    TitleOnly,
    /// The title alone, wrapped onto a second line in the subtitle's place.
    TitleTwoLines,
    Hidden,
}

/// How the viewer's Layout settings dress a catalog card: its label's words, whether a focused
/// title that overflows marquees, and which marks the picture wears. The application answers it
/// from its preferences (`screens::registry::tile_facts`); the default is the card every build
/// before those settings drew.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CardLook {
    pub labels: CardLabels,
    /// An episode names itself first and its show under it.
    pub swap_episode_titles: bool,
    pub loop_titles: bool,
    /// A show's or season's unplayed count badge.
    pub episode_counts: bool,
    pub progress_bar: bool,
    /// The episode code as a badge on the picture; without it the code is written into the label.
    pub episode_badges: bool,
    // ---- browse-look slice
    /// Card Label Alignment: where the label's lines sit in the card's column.
    pub label_align: LabelAlign,
    /// Badge Style Dark: translucent black badges with white ink, rather than the accent.
    pub dark_badges: bool,
    /// The rating badge beside the episode code, when ratings are on.
    pub rating: Option<CardRating>,
    /// The resolution (and dynamic range) badge beside the unplayed count.
    pub quality: bool,
    /// A season's `Season N` badge where an episode wears its code.
    pub season_badges: bool,
    /// A favourite's heart, bottom left.
    pub favorite_badges: bool,
    /// details-features slice: an item with more than one version counts them, bottom left
    /// (Show Version Counts, on by default as Litefin's).
    pub version_counts: bool,
}

/// Card Label Alignment, inside the card's own column.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum LabelAlign {
    Center,
    #[default]
    Start,
    End,
}

/// The score a card's rating badge shows and the mark before it (Litefin's Card Rating Source and
/// Icon).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CardRating {
    /// The critic score (a percent and, with [`RatingIcon::Source`], the tomato) rather than the
    /// community one (one decimal and the star).
    pub critic: bool,
    pub icon: RatingIcon,
    /// Score Visibility Watched: only a watched item shows its score (Mystery shows no badge).
    pub watched_only: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RatingIcon {
    Star,
    /// The score's own mark: the tomato for a critic score, the star for a community one.
    Source,
    None,
}
// ---- end browse-look slice

impl Default for CardLook {
    fn default() -> Self {
        Self { labels: CardLabels::TitleAndSubtitle, swap_episode_titles: false, loop_titles: true, episode_counts: true,
            progress_bar: true, episode_badges: true, label_align: LabelAlign::Start, dark_badges: false, rating: None,
            quality: false, season_badges: false, favorite_badges: false, version_counts: true }
    }
}

/// Everything a poster or a still tile reads of one catalog row, as plain values borrowed from it.
///
/// The application fills this (a screen, from its `PmsMovie`); the widgets take it where they used
/// to take the row, which is what keeps `ui` free of the Plex types. Every field is the row's own
/// fact copied across, never a decision: the resume rule, the composite-thumb test and the kind
/// mapping stay with the layer that owns them, and arrive here already answered. The fields that
/// are not the row's are [`TileFacts::look`], the viewer's card settings, and [`TileFacts::res`],
/// the screen's request box, answered the same way.
#[derive(Clone, Copy, Debug, Default)]
pub struct TileFacts<'a> {
    /// The identity of the row these facts were read from (its address, in practice). Opaque to
    /// the library: two tiles drawn from one row share it, which is what `card_motion` keys a
    /// card's placement history on.
    pub owner: usize,
    /// The raw id of the server `thumb`, `still` and `art` are paths on (`ui::tex`'s `srv`). A
    /// path is only meaningful on the server that issued it, so it travels WITH the facts.
    pub src: u16,
    pub kind: TileKind,
    pub title: &'a str,
    /// An episode's show / a season's show; empty on everything else.
    pub show_title: &'a str,
    /// A person card's credit — the character an actor plays, or a crew member's job; empty on
    /// everything else.
    pub role: &'a str,
    /// The portrait poster's path.
    pub thumb: &'a str,
    /// The item's OWN landscape art where `thumb` holds a substitute (an episode's 16:9 still);
    /// empty on everything else.
    pub still: &'a str,
    /// The backdrop's path — the last resort of a landscape tile's fallback chain.
    pub art: &'a str,
    pub year: i32,
    /// A season's number; an episode's season number.
    pub season_index: i32,
    /// An episode's number within its season.
    pub ep_index: i32,
    /// A collection's member count; 0 on every other kind.
    pub child_count: i64,
    /// A show's or a season's episodes not watched yet — Litefin's unplayed-count badge; 0 on
    /// every other kind.
    pub unplayed: i64,
    /// `Some` while the item is in progress — see [`Resume`].
    pub resume: Option<Resume>,
    /// Finished — the corner tick's fact (see [`Tile::watched`]).
    pub watched: bool,
    /// Never started at all (see [`Tile::unwatched`]).
    pub unwatched: bool,
    /// `thumb` is the server's generated 2×2 composite of a collection, which the application
    /// bakes into a fan of its members; the collection's name is then set over it, live.
    pub composite_thumb: bool,
    /// The four-corner ambient colours the item's artwork lends the page behind it, when it has
    /// any.
    pub blur: Option<[[f32; 3]; 4]>,
    /// How the viewer's settings dress the card (see [`CardLook`]).
    pub look: CardLook,
    // ---- browse-look slice: the facts the optional badges read
    /// The community score out of 10, 0 for none.
    pub score: f32,
    /// The critic score out of 10, 0 for none.
    pub critic: f32,
    pub favorite: bool,
    /// The quality badge's words (`4K`, `1080p HDR`), empty when the row knows no resolution.
    pub quality: &'a str,
    /// details-features slice: how many versions (media sources) the item has, 0 when the row
    /// does not say.
    pub versions: i64,
    /// library-modes slice: the BlurHash a loading card paints until its picture lands
    /// (`ui::blur_card`), empty for none; only the Library sets it.
    pub blurhash: &'a str,
    /// library-modes slice: a My Media tile under Library Thumbnails: its name (`title`) stands on
    /// the picture under a tint instead of in a label under it.
    pub tile_name: bool,
    /// library-modes slice: the box a still asks the transcoder for in place of the shared one
    /// (`widgets::still_res`), set by a card much wider than it (the Library's wide thumbs and
    /// banners); `None` for the shared box.
    pub res: Option<(i32, i32)>,
}

impl Tile for TileFacts<'_> {
    fn title(&self) -> &str {
        self.title
    }
    fn poster(&self) -> Option<(u16, &str)> {
        (!self.thumb.is_empty()).then_some((self.src, self.thumb))
    }
    fn progress(&self) -> Option<f32> {
        self.resume.map(|r| r.frac)
    }
    fn watched(&self) -> bool {
        self.watched
    }
    fn unwatched(&self) -> bool {
        self.unwatched
    }
}
