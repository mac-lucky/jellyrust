//! The crop an art tile samples (`art_uv`): every picture keeps its own aspect in its tile.

use super::*;
use crate::ui::card_row::RowStyle;

/// The crop never reads which server a picture came from, so any raw id will do.
const SRC: u16 = 0;

/// The cast row's poster card (Litefin's 2:3 classic card), at rest and popped. The shape is what
/// matters; the position is not.
fn cast_card(scale: f32) -> Rect {
    Rect::new(172.0, 700.0, RowStyle::home().w, RowStyle::home().h).scaled(scale)
}

fn headshot(key: &str) -> Art<'_> {
    Art::Person { sid: SRC, key, res: (300, 300) }
}

/// Texels per drawn pixel on each axis — equal ⇔ an even scale, i.e. no distortion.
fn texel_scale(uv: [f32; 4], tw: f32, th: f32, r: Rect) -> (f32, f32) {
    (uv[2] * tw / r.w, uv[3] * th / r.h)
}

/// **The reported bug, on Litefin's poster card.** A headshot decodes at whatever aspect the
/// server stores it; sampling the whole texture into the tile squashes it. The tile samples an
/// even-scaled window instead, at rest and through the focus pop: a square photo keeps its full
/// height and loses its sides, a photo taller than the card keeps its width and rides high.
#[test]
fn a_headshot_on_the_cast_row_is_cropped_not_squashed() {
    for scale in [1.0, RowStyle::home().focus_scale()] {
        let r = cast_card(scale);
        for (tw, th) in [(300.0, 300.0), (300.0, 600.0)] {
            let uv = art_uv(&headshot("/library/metadata/1/thumb"), tw, th, r);
            let (sx, sy) = texel_scale(uv, tw, th, r);
            assert!((sx - sy).abs() < 1e-4, "cast headshot drawn with uneven scale {sx} x {sy} (uv {uv:?})");
        }
        let square = art_uv(&headshot("k"), 300.0, 300.0, r);
        assert!(square[3] == 1.0 && square[2] < 1.0, "a square photo keeps its height: {square:?}");
        let tall = art_uv(&headshot("k"), 300.0, 600.0, r);
        assert_eq!(tall[2], 1.0, "the full width of a tall photo survives");
        assert!(tall[1] < (1.0 - tall[3]) * 0.5, "a headshot's crop must keep more of the top than the bottom: {tall:?}");
    }
}

/// Every surface that draws a person's photo draws it through `Art::Person` — the cast row, the
/// person page's portrait and Search's person results — so all of them get the headshot crop.
#[test]
fn every_person_photo_takes_the_headshot_crop_and_other_art_is_even() {
    assert_eq!(art_crop(&headshot("k")), crate::ui::Crop::Headshot);
    assert_eq!(art_crop(&Art::Poster(None)), crate::ui::Crop::Centre);
    assert_eq!(art_crop(&Art::Still(None)), crate::ui::Crop::Centre);
    assert_eq!(
        art_crop(&Art::Thumb { sid: SRC, key: "k", res: (300, 300) }),
        crate::ui::Crop::Centre
    );
}

/// Art already at its tile's aspect is sampled whole, so posters in poster tiles and 16:9 stills in
/// the episode filmstrip draw exactly as before; only art of ANOTHER aspect changes, and it
/// changes from squashed to cropped — here the poster a landscape tile falls back to.
#[test]
fn art_at_its_tiles_aspect_is_untouched_and_a_poster_in_a_landscape_tile_is_cropped() {
    let poster = Rect::new(0.0, 0.0, 250.0, 375.0);
    assert_eq!(art_uv(&Art::Poster(None), 250.0, 375.0, poster), nj_gfx::gfx::UV_FULL);
    let still = Rect::new(0.0, 0.0, RowStyle::episode().w, RowStyle::episode().h);
    let uv = art_uv(&Art::Still(None), 250.0, 375.0, still);
    let (sx, sy) = texel_scale(uv, 250.0, 375.0, still);
    assert!((sx - sy).abs() < 1e-4, "poster fallback drawn with uneven scale {sx} x {sy}");
    assert!(uv[3] < 1.0 && uv[2] == 1.0, "a tall poster in a wide tile loses top and bottom: {uv:?}");
    // an undecoded texture answers the whole window, never a NaN
    assert_eq!(art_uv(&headshot("k"), 0.0, 0.0, cast_card(1.0)), nj_gfx::gfx::UV_FULL);
}
