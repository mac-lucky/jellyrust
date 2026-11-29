//! The poster watch-state mark and its write-verb twin (`poster_mark` vs. `row_watch_state`), and
//! the Litefin badges a card draws from them (`card_badges`).
//!
//! These grade the mark's CHOICE over plain [`TileFacts`]: the library names no application row.
//! The half that needs a real catalog row — that its resume rule (an offset past the end is
//! finished, a row with no runtime cannot be in progress) and the facts built from it agree with
//! the bar the caller draws — is graded where the row is converted,
//! `screens::registry::tile_facts`.

use super::*;
#[allow(unused_imports)]
use super::test_support::*;

#[test]
fn a_poster_nobody_has_started_wears_no_mark_at_all() {
    // the common case on any real server, and the whole reason the polarity inverted
    assert_eq!(poster_mark(&row(false, false)), PosterMark::None);
}

#[test]
fn a_finished_poster_wears_the_watched_disc() {
    assert_eq!(poster_mark(&row(true, false)), PosterMark::Watched);
}

#[test]
fn a_re_watch_in_flight_outranks_the_watched_flag() {
    // PMS reports BOTH on a finished-then-restarted item; the bar wins, so the tile never
    // wears two marks — and what it says is what the viewer is actually doing.
    let m = row(true, true);
    assert_eq!(poster_mark(&m), PosterMark::InProgress);
    assert!(
        m.resume.is_some(),
        "InProgress must be exactly when the caller draws the bar"
    );
}

#[test]
fn a_part_watched_poster_that_was_never_finished_is_in_progress_too() {
    assert_eq!(poster_mark(&row(false, true)), PosterMark::InProgress);
}

#[test]
fn a_show_three_episodes_in_is_not_a_watched_show() {
    // The device capture that caught this: a library filtered to `unwatchedLeaves=1` — every
    // tile has an unseen episode by construction — had five posters wearing a watched disc,
    // because `!unwatched` is true for a container the moment ONE episode is played. A show is
    // marked only when it is DONE, so partly-watched sits with never-started under "no mark".
    let mut m = TileFacts::default();
    m.kind = TileKind::Show;
    m.unwatched = false; // some episode has been played…
    m.watched = false; // …but not all of them
    assert_eq!(poster_mark(&m), PosterMark::None);
    m.watched = true;
    assert_eq!(
        poster_mark(&m),
        PosterMark::Watched,
        "every leaf seen IS the disc"
    );
}

// ── …and the same three states asked as the WRITE-VERB question ───────────────────────────
//
// `row_watch_state` is `poster_mark` plus one rule, and the one rule is the whole reason it
// exists: a mark DESCRIBES, a menu row PROMISES. These grade the difference and the sameness.

/// **The only place the two resolvers disagree** — and it is the case the owner reported: a
/// show in the middle wears no poster mark (a tile cannot say where a series stands) but is
/// reachable from a menu in BOTH directions, so it is `InProgress` here and gets both rows.
#[test]
fn a_container_mid_run_is_in_the_middle_for_a_menu_though_it_wears_no_mark() {
    let mut m = TileFacts::default();
    m.kind = TileKind::Show;
    m.unwatched = false; // some episode has been played…
    m.watched = false; // …but not all of them
    assert_eq!(
        poster_mark(&m),
        PosterMark::None,
        "the tile still claims nothing"
    );
    assert_eq!(
        row_watch_state(&m),
        PosterMark::InProgress,
        "…but both verbs are reachable"
    );
    // and a SEASON is a container on the same terms — the rule is the flag pair, not the kind
    m.kind = TileKind::Season;
    assert_eq!(row_watch_state(&m), PosterMark::InProgress);
}

/// The two ENDS are the same answer from both resolvers, on containers as much as leaves.
/// A container's `watched` is the strict `viewedLeafCount >= leafCount` (`pms::parse_item`), so
/// a finished show is genuinely finished and its menu offers only the way back — which is what
/// the shelf menu got wrong before, offering "Mark as Watched" on a show already done.
#[test]
fn the_two_ends_of_the_range_answer_the_same_either_way() {
    let mut show = TileFacts::default();
    show.kind = TileKind::Show;
    for (unwatched, watched, want) in [
        (true, false, PosterMark::None),
        (false, true, PosterMark::Watched),
    ] {
        show.unwatched = unwatched;
        show.watched = watched;
        assert_eq!(row_watch_state(&show), want);
        assert_eq!(
            poster_mark(&show),
            want,
            "an END is not where the two questions differ"
        );
    }
}

/// A LEAF is delegated whole, so every state `poster_mark` keeps holds for the menu too without
/// being restated. The flags are complements on a leaf, so the extra rule is unreachable there by
/// construction.
#[test]
fn a_leaf_asks_the_poster_and_gets_its_answer_unchanged() {
    for m in [
        row(false, false),
        row(true, false),
        row(false, true),
        row(true, true),
    ] {
        assert_eq!(
            row_watch_state(&m),
            poster_mark(&m),
            "a leaf must not answer twice"
        );
    }
}

/// A collection with no `thumb` draws the neutral tile (its mark and its name); one with a
/// composite or custom thumb is artwork and draws as an ordinary poster, as does every other kind.
#[test]
fn only_a_thumbless_collection_draws_the_neutral_tile() {
    fn collection(thumb: &str) -> TileFacts<'_> {
        TileFacts {
            kind: TileKind::Collection,
            title: "Empty Collection",
            thumb,
            ..Default::default()
        }
    }
    assert_eq!(neutral_collection_name(Some(&collection(""))), Some("Empty Collection"));
    assert_eq!(neutral_collection_name(Some(&collection("/library/collections/50001/composite/1"))), None);
    assert_eq!(neutral_collection_name(Some(&TileFacts { title: "Film", ..Default::default() })), None,
        "a film without art keeps the ordinary skeleton");
    assert_eq!(neutral_collection_name(None), None);
}

/// library-modes slice: the same rules for a collection drawn landscape (the Library's thumb and
/// banner views): no picture anywhere in its still chain is the neutral tile, a still that falls
/// back to the server's composite wears the fan's name, and its own landscape art is a picture.
#[test]
fn a_landscape_collection_keeps_the_neutral_tile_and_the_fan_name() {
    let collection = |still, thumb, composite_thumb| TileFacts {
        kind: TileKind::Collection, title: "Box", still, thumb, composite_thumb, ..Default::default()
    };
    let composite = "/library/collections/50001/composite/1";
    assert_eq!(neutral_collection_still(Some(&collection("", "", false))), Some("Box"));
    assert_eq!(neutral_collection_still(Some(&collection("", composite, true))), None);
    assert_eq!(neutral_collection_still(Some(&collection("/library/metadata/9/art/a", "", false))), None);
    assert_eq!(neutral_collection_still(Some(&TileFacts { title: "Film", ..Default::default() })), None,
        "a film without art keeps the ordinary skeleton");
    assert_eq!(composite_still_name(Some(&collection("", composite, true))), Some("Box"));
    assert_eq!(composite_still_name(Some(&collection("/library/metadata/9/art/a", composite, true))), None,
        "its own backdrop is no fan");
    assert_eq!(composite_still_name(Some(&collection("", "/library/metadata/9/thumb/t", false))), None, "a custom poster");
}

// ── Litefin's card badges ─────────────────────────────────────────────────────────────────

/// The episode code is two zero-padded numbers in the catalog's letters, on numbered episodes
/// only; the household's Polish keeps Litefin's own `S01E05`.
#[test]
fn an_episode_badge_reads_its_zero_padded_code_in_every_language() {
    let _serial = nj_base::testlock::serial();
    let ep = TileFacts { kind: TileKind::Episode, season_index: 1, ep_index: 5, ..Default::default() };
    for (lang, want) in [
        (nj_platform::i18n::Preference::En, "S01E05"),
        (nj_platform::i18n::Preference::Pl, "S01E05"),
        (nj_platform::i18n::Preference::Es, "T01E05"),
        (nj_platform::i18n::Preference::Ru, "С01Э05"),
        (nj_platform::i18n::Preference::Be, "С01Э05"),
    ] {
        let _lang = nj_platform::i18n::language_on_this_thread_for_test(lang);
        assert_eq!(episode_code(&ep).as_deref(), Some(want), "{}", lang.tag());
    }
    let _lang = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    assert_eq!(episode_code(&TileFacts { season_index: 12, ep_index: 104, ..ep }).as_deref(), Some("S12E104"));
    assert_eq!(episode_code(&TileFacts { ep_index: 0, ..ep }), None, "an unnumbered episode has no code");
    assert_eq!(episode_code(&TileFacts { kind: TileKind::Movie, ..ep }), None);
}

/// Badges sit 12 in from their corners at a fixed 40px height, so the focus pop carries them with
/// the picture's corner without resizing them.
#[test]
fn badges_hug_their_corners_at_a_fixed_size_through_the_pop() {
    let card = Rect::new(178.0, 300.0, 228.0, 351.0);
    for s in [1.0, CARD_FOCUS_SCALE] {
        let r = card.scaled(s);
        let code = badge_rect(r, 70.0, BadgeCorner::TopLeft);
        assert_eq!((code.x - r.x, code.y - r.y, code.w, code.h), (12.0, 12.0, 70.0, 40.0));
        let count = badge_rect(r, count_badge_w(30.0), BadgeCorner::TopRight);
        assert!((r.x + r.w - (count.x + count.w) - 12.0).abs() < 1e-3);
        assert_eq!((count.y - r.y, count.w, count.h), (12.0, 46.0, 40.0));
        let check = badge_rect(r, 40.0, BadgeCorner::BottomRight);
        assert!((r.x + r.w - (check.x + check.w) - 12.0).abs() < 1e-3);
        assert!((r.y + r.h - (check.y + check.h) - 12.0).abs() < 1e-3);
        assert_eq!((check.w, check.h), (40.0, 40.0));
    }
    assert_eq!(count_badge_w(9.0), 40.0, "a one-digit count is a square");
}
