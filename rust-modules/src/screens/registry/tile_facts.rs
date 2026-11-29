//! The one place a catalog row (`pms::PmsMovie`) becomes the plain [`TileFacts`] `ui` draws a tile
//! from.
//!
//! `ui` is the library and names no application type (`docs/module-layers.md`, the `ui` layer), so
//! its poster and still tiles, its captions and its page wash take a value the caller fills rather
//! than the row. A screen is the lowest layer that may name both, so the conversion lives here, in
//! the registry every screen is allowed to reach, and not in `ui` (which cannot name the row) or on
//! `PmsMovie` (the data layer cannot name `ui`). Every rule that DECIDES something stays with the
//! layer that owns it and arrives already answered:
//!
//! - **what is in progress** is [`PmsMovie::resume_frac`], the one resume rule, applied here to fill
//!   [`TileFacts::resume`], so the bar, the watched mark and the Continue Watching caption cannot
//!   read it differently;
//! - **whether a thumb is the server's generated collection composite** is
//!   [`crate::catalog::collections::composite_parts`], answered here as `composite_thumb`;
//! - **what kind a row is** is the row's numeric `kind`, named here.
//!
//! Cheap by construction: every text field is a borrow of the row, so building one per tile per
//! frame allocates nothing; the card settings are the ones the app last [`publish`]ed on this
//! thread, once a frame, so a changed setting reaches the next frame's cards. Callers build it where
//! they use it (`Art::Poster(Some(of(item)))`) and keep none.

use std::cell::Cell;
use std::os::raw::c_int;

use crate::catalog_fetch::{PmsMovie, KIND_COLLECTION};
use crate::ui::tile::{CardLabels, CardLook, Resume, TileFacts, TileKind};

thread_local! {
    /// The card settings this thread's cards wear ([`publish`]). Per thread rather than a session
    /// read per card, so [`of`] reads nothing process-wide: a test on another thread never sees
    /// the settings a test here published.
    static LOOK: Cell<CardLook> = Cell::new(CardLook::default());
}

/// The viewer's card settings, as the cards this thread builds wear them: [`TileFacts::look`] for
/// a row's card, and the dress of the words a screen lends a card with no row
/// (`card_row::TileLabel::dressed`).
pub(crate) fn look() -> CardLook {
    LOOK.with(Cell::get)
}

/// Publish `p`'s card settings ([`look_of`]) for every card this thread builds after it; `true`
/// when they changed. The app does it once a frame from the cached session (`app::bridge`
/// `capture_chrome`).
pub(crate) fn publish(p: &crate::catalog::session::UiPrefs) -> bool {
    let look = look_of(p);
    LOOK.with(|l| l.replace(look)) != look
}

/// What `ui` reads of `m`. The result borrows from the row for `'a`, and carries the row's address
/// as [`TileFacts::owner`], which is how a card's placement history stays keyed to the ROW and not
/// to the short-lived facts built from it.
pub(crate) fn of(m: &PmsMovie) -> TileFacts<'_> {
    TileFacts {
        owner: m as *const PmsMovie as usize,
        src: m.sid.raw(),
        kind: kind_of(m.kind),
        title: &m.title,
        show_title: &m.show_title,
        role: "",
        thumb: &m.thumb,
        still: &m.still,
        art: &m.art,
        year: m.year,
        season_index: m.season_index,
        ep_index: m.ep_index,
        child_count: m.child_count,
        unplayed: m.unplayed,
        resume: m.resume_frac().map(|frac| Resume {
            frac,
            left_ms: m.dur_ns / 1_000_000 - m.resume_ms,
        }),
        watched: m.watched,
        unwatched: m.unwatched,
        // Only a collection's thumb can be a composite, and only a collection tile reads the
        // flag, so the path is parsed for those alone rather than for every tile every frame.
        composite_thumb: m.kind == KIND_COLLECTION && is_composite_thumb(&m.thumb),
        blur: m.has_blur.then_some(m.blur),
        look: look(),
        score: m.score,
        critic: m.critic,
        favorite: m.favorite,
        quality: &m.quality,
        versions: m.versions,
        blurhash: "",
        tile_name: false,
        res: None,
    }
}

/// The viewer's Layout settings as a card draws them (`docs/litefin-settings.md` 2).
pub(crate) fn look_of(p: &crate::catalog::session::UiPrefs) -> CardLook {
    use crate::catalog::session::CardLabels as Stored;
    CardLook {
        labels: match p.card_labels {
            Stored::TitleAndSubtitle => CardLabels::TitleAndSubtitle,
            Stored::TitleOnly => CardLabels::TitleOnly,
            Stored::TitleTwoLines => CardLabels::TitleTwoLines,
            Stored::Hidden => CardLabels::Hidden,
        },
        swap_episode_titles: p.swap_episode_titles,
        loop_titles: !p.loop_text_off,
        episode_counts: !p.hide_episode_counts,
        progress_bar: !p.hide_progress_bar,
        episode_badges: !p.episode_badges_off,
        // browse-look slice
        label_align: match p.card_label_align {
            crate::catalog::session::ui_prefs::CardLabelAlign::Center => crate::ui::tile::LabelAlign::Center,
            crate::catalog::session::ui_prefs::CardLabelAlign::Start => crate::ui::tile::LabelAlign::Start,
            crate::catalog::session::ui_prefs::CardLabelAlign::End => crate::ui::tile::LabelAlign::End,
        },
        dark_badges: p.badge_style == crate::catalog::session::ui_prefs::BadgeStyle::Dark,
        // Score Visibility holds on cards as on the detail page: Mystery shows none, Watched only
        // a watched item's
        rating: (p.card_ratings && p.score_visibility.shows(true)).then(|| {
            use crate::catalog::session::ui_prefs::{CardRatingIcon as Icon, CardRatingSource};
            use crate::ui::tile::RatingIcon;
            crate::ui::tile::CardRating {
                critic: p.card_rating_source == CardRatingSource::Critic,
                icon: match p.card_rating_icon { Icon::Star => RatingIcon::Star, Icon::Source => RatingIcon::Source, Icon::None => RatingIcon::None },
                watched_only: !p.score_visibility.shows(false),
            }
        }),
        quality: p.quality_badges,
        season_badges: p.season_badges,
        favorite_badges: p.favorite_badges,
        version_counts: !p.version_counts_off, // details-features slice
    }
}

/// Whether `thumb` is the server's generated composite of a collection
/// (`/library/collections/{rk}/composite/{stamp}`), the thumb the poster store bakes into our fan
/// and whose collection name the card then sets live. A custom poster, or no art at all, is not.
pub(crate) fn is_composite_thumb(thumb: &str) -> bool {
    crate::catalog::collections::composite_parts(thumb).is_some()
}

/// The row's numeric kind (`0` movie, `1` show, `2` season, `3` episode, `4` collection), named.
/// A value outside that table is [`TileKind::Other`], which the library reads as none of the three
/// it draws differently.
fn kind_of(kind: c_int) -> TileKind {
    match kind {
        0 => TileKind::Movie,
        1 => TileKind::Show,
        2 => TileKind::Season,
        3 => TileKind::Episode,
        KIND_COLLECTION => TileKind::Collection,
        _ => TileKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::widgets::{poster_mark, row_watch_state, PosterMark};

    /// A MOVIE row at a given watched state. `dur_ns` is 100 min, so `resume_ms` reads as a
    /// percentage of the way in. For a LEAF the two flags really are each other's negation.
    fn row(watched: bool, resume_ms: i64) -> PmsMovie {
        let mut m = PmsMovie::default();
        m.dur_ns = 100 * 60 * 1000 * 1_000_000;
        m.watched = watched;
        m.unwatched = !watched;
        m.resume_ms = resume_ms;
        m
    }

    #[test]
    fn the_kind_table_is_named_and_an_unknown_kind_is_other() {
        let kind = |k: c_int| of(&PmsMovie { kind: k, ..Default::default() }).kind;
        assert_eq!(kind(0), TileKind::Movie);
        assert_eq!(kind(1), TileKind::Show);
        assert_eq!(kind(2), TileKind::Season);
        assert_eq!(kind(3), TileKind::Episode);
        assert_eq!(kind(KIND_COLLECTION), TileKind::Collection);
        assert_eq!(kind(9), TileKind::Other);
    }

    #[test]
    fn the_facts_are_the_rows_own_values_and_remember_which_row() {
        let m = PmsMovie {
            title: "Pilot".into(),
            show_title: "Show".into(),
            thumb: "/poster".into(),
            still: "/still".into(),
            art: "/art".into(),
            year: 1999,
            season_index: 2,
            ep_index: 5,
            child_count: 7,
            unplayed: 4,
            kind: 3,
            ..Default::default()
        };
        let f = of(&m);
        assert_eq!(f.owner, &m as *const PmsMovie as usize);
        assert_eq!(f.src, m.sid.raw());
        assert_eq!((f.title, f.show_title), ("Pilot", "Show"));
        assert_eq!((f.thumb, f.still, f.art), ("/poster", "/still", "/art"));
        assert_eq!((f.year, f.season_index, f.ep_index, f.child_count, f.unplayed), (1999, 2, 5, 7, 4));
        assert_eq!(f.kind, TileKind::Episode);
    }

    /// The facts carry the row's own resume answer: a time left that is the runtime less the
    /// offset, present exactly when `resume_frac` says the item is in progress.
    #[test]
    fn progress_is_the_rows_resume_rule_with_the_time_left() {
        let m = row(false, 30 * 60 * 1000);
        let resume = of(&m).resume.expect("30 of 100 minutes is in progress");
        assert_eq!(Some(resume.frac), m.resume_frac());
        assert_eq!(resume.left_ms, 70 * 60 * 1000);
        assert_eq!(of(&row(false, 0)).resume, None);
    }

    /// A row with no blur colours lends the page nothing; one with them hands over all four corners.
    #[test]
    fn a_rows_blur_is_present_only_when_it_has_one() {
        assert_eq!(of(&PmsMovie::default()).blur, None);
        let blur = [[0.1, 0.2, 0.3]; 4];
        let m = PmsMovie { has_blur: true, blur, ..Default::default() };
        assert_eq!(of(&m).blur, Some(blur));
    }

    /// Only a server composite is a fan; a collection with a custom thumb, or none, is not. (The
    /// path rule itself is `plex::collections::composite_parts`'s, graded there.)
    #[test]
    fn only_a_collections_server_composite_is_a_fan() {
        let collection = |thumb: &str| {
            let m = PmsMovie { kind: KIND_COLLECTION, thumb: thumb.into(), ..Default::default() };
            of(&m).composite_thumb
        };
        assert!(collection("/library/collections/7/composite/1700000000?width=400"));
        assert!(!collection("/library/metadata/7/thumb/1700000000"));
        assert!(!collection(""));
        assert!(is_composite_thumb("/library/collections/7/composite/1700000000?width=400"));
        assert!(!is_composite_thumb("/library/metadata/7/thumb/1700000000"));
        assert!(!is_composite_thumb(""));
        // a composite path on anything but a collection is not read as one: no tile asks
        let film = PmsMovie { thumb: "/library/collections/7/composite/1".into(), ..Default::default() };
        assert!(!of(&film).composite_thumb);
    }

    // ── The poster mark over a REAL row: the resume rule and the mark must agree ────────────────
    //
    // `ui::widgets`' own tests grade the mark's CHOICE over plain facts. These grade the half that
    // needs the row: that what the row's `resume_frac` calls in progress is what the facts say, so
    // the bar the caller draws and the mark the card wears can never disagree.

    #[test]
    fn a_re_watch_in_flight_draws_a_bar_and_wears_no_disc() {
        // PMS reports BOTH on a finished-then-restarted item; the bar wins.
        let m = row(true, 30 * 60 * 1000);
        let f = of(&m);
        assert_eq!(poster_mark(&f), PosterMark::InProgress);
        assert!(m.resume_frac().is_some(), "InProgress must be exactly when the caller draws the bar");
    }

    #[test]
    fn an_offset_the_server_never_cleared_is_finished_not_in_progress() {
        // resume AT or PAST the end: a full-width bar there read as a rendering bug, and it would
        // also hide the disc the item has earned. Both the mark and the bar must agree.
        for resume in [100 * 60 * 1000, 200 * 60 * 1000] {
            let m = row(true, resume);
            assert_eq!(m.resume_frac(), None, "resume {resume} must not draw a bar");
            assert_eq!(poster_mark(&of(&m)), PosterMark::Watched, "resume {resume}");
        }
    }

    #[test]
    fn a_row_with_no_runtime_cannot_be_in_progress() {
        // dur_ns == 0 (the server sent no duration): a fraction is undefined, so there is no bar to
        // draw and the watched flag alone decides.
        let mut m = row(true, 30 * 60 * 1000);
        m.dur_ns = 0;
        assert_eq!(m.resume_frac(), None);
        assert_eq!(poster_mark(&of(&m)), PosterMark::Watched);
        let mut m = row(false, 30 * 60 * 1000);
        m.dur_ns = 0;
        assert_eq!(poster_mark(&of(&m)), PosterMark::None);
    }

    /// A LEAF is delegated whole, so every resume-point edge `poster_mark` keeps — an offset past
    /// the end is finished, a row with no runtime cannot be in progress — holds for the menu too
    /// without being restated.
    #[test]
    fn a_leaf_asks_the_poster_and_gets_its_answer_unchanged() {
        for m in [
            row(false, 0),
            row(true, 0),
            row(false, 30 * 60 * 1000),
            row(true, 30 * 60 * 1000),
            row(true, 200 * 60 * 1000),
        ] {
            let f = of(&m);
            assert_eq!(row_watch_state(&f), poster_mark(&f), "a leaf must not answer twice");
        }
    }

    /// look-settings slice: each Layout setting reaches the one card field it drives, and a card
    /// built from a row wears the published settings, on the publishing thread alone.
    #[test]
    fn the_layout_settings_dress_every_card() {
        use crate::catalog::session::{CardLabels as Stored, UiPrefs};
        assert_eq!(look_of(&UiPrefs::default()), CardLook::default(), "the defaults draw today's card");
        let one = |edit: fn(&mut UiPrefs)| {
            let mut p = UiPrefs::default();
            edit(&mut p);
            look_of(&p)
        };
        let d = CardLook::default();
        assert_eq!(one(|p| p.swap_episode_titles = true), CardLook { swap_episode_titles: true, ..d });
        assert_eq!(one(|p| p.loop_text_off = true), CardLook { loop_titles: false, ..d });
        assert_eq!(one(|p| p.hide_episode_counts = true), CardLook { episode_counts: false, ..d });
        assert_eq!(one(|p| p.hide_progress_bar = true), CardLook { progress_bar: false, ..d });
        assert_eq!(one(|p| p.episode_badges_off = true), CardLook { episode_badges: false, ..d });
        let labels = [Stored::TitleAndSubtitle, Stored::TitleOnly, Stored::TitleTwoLines, Stored::Hidden]
            .map(|labels| look_of(&UiPrefs { card_labels: labels, ..Default::default() }).labels);
        assert_eq!(labels, [CardLabels::TitleAndSubtitle, CardLabels::TitleOnly, CardLabels::TitleTwoLines, CardLabels::Hidden]);
        assert_eq!(of(&PmsMovie::default()).look, CardLook::default(), "nothing published: today's card");
        assert!(publish(&UiPrefs { card_labels: Stored::Hidden, ..Default::default() }), "a change");
        assert!(!publish(&UiPrefs { card_labels: Stored::Hidden, ..Default::default() }), "the same settings again");
        assert_eq!(of(&PmsMovie::default()).look.labels, CardLabels::Hidden, "a published setting reaches the next card built");
        assert_eq!(look().labels, CardLabels::Hidden, "and the words a screen lends a card");
        std::thread::spawn(|| assert_eq!(of(&PmsMovie::default()).look, CardLook::default(), "another thread's cards"))
            .join().unwrap();
        assert!(publish(&UiPrefs::default()));
        assert_eq!(of(&PmsMovie::default()).look, CardLook::default());
    }

    // ---- browse-look slice

    /// Each browse-look card setting reaches its field of the card look, and a row carries the facts
    /// its optional badges read.
    #[test]
    fn the_browse_look_card_settings_reach_the_card() {
        use crate::catalog::session::ui_prefs::{BadgeStyle, CardLabelAlign, CardRatingIcon, CardRatingSource};
        use crate::catalog::session::UiPrefs;
        use crate::ui::tile::{CardRating, LabelAlign, RatingIcon};
        let one = |edit: fn(&mut UiPrefs)| {
            let mut p = UiPrefs::default();
            edit(&mut p);
            look_of(&p)
        };
        let d = CardLook::default();
        assert_eq!(one(|p| p.card_label_align = CardLabelAlign::Center), CardLook { label_align: LabelAlign::Center, ..d });
        assert_eq!(one(|p| p.card_label_align = CardLabelAlign::End), CardLook { label_align: LabelAlign::End, ..d });
        assert_eq!(one(|p| p.badge_style = BadgeStyle::Dark), CardLook { dark_badges: true, ..d });
        assert_eq!(one(|p| p.badge_style = BadgeStyle::Tinted), d, "tinted is what auto draws on the classic rows");
        assert_eq!(one(|p| p.card_rating_source = CardRatingSource::Critic), d, "the source alone shows no badge");
        assert_eq!(one(|p| { p.card_ratings = true; p.card_rating_source = CardRatingSource::Critic; p.card_rating_icon = CardRatingIcon::None; }),
            CardLook { rating: Some(CardRating { critic: true, icon: RatingIcon::None, watched_only: false }), ..d });
        // Score Visibility: Mystery hides the badge, Watched keeps it for watched items only
        use crate::catalog::session::ScoreVisibility;
        assert_eq!(one(|p| { p.card_ratings = true; p.score_visibility = ScoreVisibility::Mystery; }), d);
        assert_eq!(one(|p| { p.card_ratings = true; p.score_visibility = ScoreVisibility::Watched; }),
            CardLook { rating: Some(CardRating { critic: false, icon: RatingIcon::Star, watched_only: true }), ..d });
        assert_eq!(one(|p| p.quality_badges = true), CardLook { quality: true, ..d });
        assert_eq!(one(|p| p.season_badges = true), CardLook { season_badges: true, ..d });
        assert_eq!(one(|p| p.favorite_badges = true), CardLook { favorite_badges: true, ..d });
        // details-features slice: Show Version Counts is on by default and off on its switch
        assert_eq!(one(|p| p.version_counts_off = true), CardLook { version_counts: false, ..d });
        let m = PmsMovie { score: 7.1, critic: 8.4, favorite: true, quality: "4K".into(), versions: 2, ..Default::default() };
        let f = of(&m);
        assert_eq!((f.score, f.critic, f.favorite, f.quality, f.versions), (7.1, 8.4, true, "4K", 2));
    }
}
