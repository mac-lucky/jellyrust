//! Jellyfin artwork addressing: which image an item draws, and the request that fetches it.
//!
//! An item's artwork is held as `/library/metadata/{key}/{thumb|art|clearLogo|chapterN}/{guid}-{tag}`,
//! the path shape the poster store keys its memo, disk cache and cold-open Home cache by; the GUID
//! rides in the tag segment so a path persisted by an earlier run still resolves. [`jf_image_path`]
//! turns one into `/Items/{id}/Images/{Primary|Backdrop|Logo|Chapter/N}` at request time.
use super::ids;
use super::models::BaseItemDto;
use crate::catalog::{HexColor, UltraBlurColors};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Which item's Logo image stands for an interned key — an episode or season has none of its own
/// and borrows its series', which `/library/metadata/{rk}/clearLogo` (built by the poster store
/// from a key alone) cannot say.
fn logo_owners() -> &'static Mutex<HashMap<i64, String>> {
    static T: OnceLock<Mutex<HashMap<i64, String>>> = OnceLock::new();
    T.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn logo_owner(rk: i64) -> Option<String> {
    logo_owners().lock().ok()?.get(&rk).cloned()
}

fn note_logo_owner(rk: i64, owner: &str) {
    if rk == 0 || owner.is_empty() {
        return;
    }
    if let Ok(mut t) = logo_owners().lock() {
        t.insert(rk, ids::normalize(owner));
    }
}

/// Record whose Logo `it`'s key draws: its own, else its parent's or series'.
pub fn note_logo(it: &BaseItemDto) {
    let rk = ids::intern(&it.id);
    if it.image_tags.contains_key("Logo") {
        note_logo_owner(rk, &it.id);
    } else if let Some(owner) = it.parent_logo_item_id.as_deref().or(it.series_id.as_deref()) {
        note_logo_owner(rk, owner);
    }
}

/// `/library/metadata/{rk}/{slot}/{guid}-{tag}` for `guid`'s image, `""` without a tag.
pub fn art_path(guid: &str, slot: &str, tag: Option<&str>) -> String {
    match (ids::intern(guid), tag) {
        (rk, Some(tag)) if rk != 0 && !tag.is_empty() => {
            format!("/library/metadata/{rk}/{slot}/{}-{tag}", ids::normalize(guid))
        }
        _ => String::new(),
    }
}

/// The item's own Primary image, `""` when it has none.
pub fn primary(it: &BaseItemDto) -> String {
    art_path(&it.id, "thumb", it.image_tags.get("Primary").map(String::as_str))
}

/// The series' Primary image an episode or season carries, `""` when there is none.
pub fn series_primary(it: &BaseItemDto) -> String {
    art_path(it.series_id.as_deref().unwrap_or(""), "thumb", it.series_primary_image_tag.as_deref())
}

/// The poster an item wears as itself: its own Primary, or a season without one its series'.
pub fn thumb(it: &BaseItemDto) -> String {
    let own = primary(it);
    if own.is_empty() && it.kind == "Season" { series_primary(it) } else { own }
}

/// Chapter `index`'s picture (counted from 0, as the server numbers them), `""` when the server
/// extracted none (`ImageTag` absent: chapter image extraction is a per-library setting).
pub fn chapter(it: &BaseItemDto, index: usize, tag: Option<&str>) -> String {
    art_path(&it.id, &format!("chapter{index}"), tag)
}

/// home-layouts slice: the item's 16:9 thumb (Jellyfin's `Thumb` image), else its parent's, `""`
/// when neither has one.
pub fn wide(it: &BaseItemDto) -> String {
    match it.image_tags.get("Thumb") {
        Some(tag) => art_path(&it.id, "thumbLand", Some(tag)),
        None => match (&it.parent_thumb_item_id, &it.parent_thumb_image_tag) {
            (Some(owner), Some(tag)) => art_path(owner, "thumbLand", Some(tag)),
            _ => String::new(),
        },
    }
}

/// The item's backdrop, else the one it inherits from its parent (an episode's series).
pub fn backdrop(it: &BaseItemDto) -> String {
    match it.backdrop_image_tags.first() {
        Some(tag) => art_path(&it.id, "art", Some(tag)),
        None => match (&it.parent_backdrop_item_id, it.parent_backdrop_image_tags.first()) {
            (Some(owner), Some(tag)) => art_path(owner, "art", Some(tag)),
            _ => String::new(),
        },
    }
}

/// A person's portrait as a search hit carries it: keyed by the person's interned id alone.
pub fn person_thumb(p: &BaseItemDto) -> String {
    p.image_tags.get("Primary").map(|t| format!("/library/metadata/{}/thumb/{t}", ids::intern(&p.id)))
        .unwrap_or_default()
}

/// `{guid}-{tag}` → (`guid`, `tag`); a bare tag (an app-built path) → (`None`, `tag`).
pub(crate) fn split_art_tag(seg: &str) -> (Option<&str>, &str) {
    match seg.split_at_checked(32) {
        Some((g, rest)) if rest.starts_with('-') && g.bytes().all(|b| b.is_ascii_hexdigit()) => (Some(g), &rest[1..]),
        _ => (None, seg),
    }
}

/// display-misc slice: how an image is asked for, the box already scaled by its preset
/// (`catalog::session::ImageQuality::ask`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ask {
    pub w: i64,
    pub h: i64,
    /// The JPEG quality; `None` asks for none, which is the server's own.
    pub quality: Option<u8>,
}

impl Ask {
    /// A `w`x`h` box at quality 90, the request every build before Image Quality made.
    pub fn of(w: i64, h: i64) -> Self {
        Self { w, h, quality: Some(90) }
    }
}

/// The Jellyfin image request for an artwork path, or `None` when `src` is not one.
/// Anonymous on every supported server (measured: 200 with no credential on 12.0), so no token.
pub fn jf_image_path(src: &str, w: i64, h: i64, png: bool) -> Option<String> {
    jf_image_path_at(src, Ask::of(w, h), png)
}

/// [`jf_image_path`] at a preset's [`Ask`].
pub fn jf_image_path_at(src: &str, ask: Ask, png: bool) -> Option<String> {
    let rest = src.strip_prefix("/library/metadata/")?;
    let mut parts = rest.splitn(3, '/');
    let rk: i64 = parts.next()?.parse().ok()?;
    let slot = parts.next()?;
    let (carried, tag) = match parts.next().filter(|t| !t.is_empty()).map(split_art_tag) {
        Some((g, t)) => (g.map(str::to_string), Some(t).filter(|t| !t.is_empty())),
        None => (None, None),
    };
    let chapter;
    let image_type = match slot {
        "thumb" => "Primary",
        "art" => "Backdrop",
        "clearLogo" => "Logo",
        "thumbLand" => "Thumb",
        "banner" => "Banner",
        _ => {
            chapter = format!("Chapter/{}", slot.strip_prefix("chapter")?.parse::<u32>().ok()?);
            &chapter
        }
    };
    let owner = if slot == "clearLogo" { logo_owner(rk) } else { None }
        .or(carried)
        .or_else(|| ids::guid_of(rk))?;
    // fill, not max: the box is COVERED (never upscaled past the source), the contract every card's
    // cover crop assumes (`ui::widgets::art_uv`) — a fit leaves a 2:3 portrait in a square box short.
    let Ask { w, h, quality } = ask;
    let mut q = format!("/Items/{owner}/Images/{image_type}?fillWidth={w}&fillHeight={h}");
    if let Some(quality) = quality {
        q.push_str(&format!("&quality={quality}"));
    }
    if let Some(tag) = tag {
        q.push_str("&tag=");
        q.push_str(&crate::catalog::urlenc_str(tag));
    }
    if png {
        q.push_str("&format=Png");
    }
    Some(q)
}

/// The four ambient-wash corners from the backdrop's BlurHash, else the poster's; none while
/// Disable BlurHash is on (performance-fixed slice).
pub fn ultra_blur(it: &BaseItemDto) -> Option<UltraBlurColors> {
    if crate::catalog::session::peek().ui_prefs.blurhash_off {
        return None;
    }
    let pick = |slot: &str, tag: Option<&str>| {
        let m = it.image_blur_hashes.get(slot)?;
        tag.and_then(|t| m.get(t)).or_else(|| m.values().next()).cloned()
    };
    let hash = pick("Backdrop", it.backdrop_image_tags.first().map(String::as_str))
        .or_else(|| pick("Primary", it.image_tags.get("Primary").map(String::as_str)))?;
    let c = super::blurhash::corners(&hash)?;
    Some(UltraBlurColors {
        top_left: HexColor(c[0]),
        top_right: HexColor(c[1]),
        bottom_right: HexColor(c[2]),
        bottom_left: HexColor(c[3]),
    })
}

/// library-modes slice: whether a loading Library card wears its BlurHash: Disable BlurHash in
/// Library off, and Disable BlurHash, which takes every BlurHash away, off too.
pub fn card_blurhash_on() -> bool {
    let p = &crate::catalog::session::peek().ui_prefs;
    p.library_blurhash && !p.blurhash_off
}

/// library-modes slice: the BlurHash of the item's own `slot` image (`Primary`, `Backdrop`), its
/// tag's or else the slot's first, while a Library card would wear one ([`card_blurhash_on`]);
/// `""` otherwise, so a row carries none at the defaults.
pub fn card_hash(it: &BaseItemDto, slot: &str) -> String {
    if !card_blurhash_on() {
        return String::new();
    }
    let tag = if slot == "Backdrop" { it.backdrop_image_tags.first() } else { it.image_tags.get(slot) };
    it.image_blur_hashes.get(slot)
        .and_then(|m| tag.and_then(|t| m.get(t)).or_else(|| m.values().next()))
        .cloned().unwrap_or_default()
}

/// library-modes slice: the item's own Banner image, `""` when the listing sent no Banner tag
/// (only a listing that may draw the banner view asks for one, `api::listing_image_types`).
pub fn banner(it: &BaseItemDto) -> String {
    art_path(&it.id, "banner", it.image_tags.get("Banner").map(String::as_str))
}

/// library-modes slice: the item's own Thumb image (landscape art, often with the title on it),
/// `""` without one.
pub fn thumb_land(it: &BaseItemDto) -> String {
    art_path(&it.id, "thumbLand", it.image_tags.get("Thumb").map(String::as_str))
}

/// library-modes slice: the BlurHash of the item's landscape picture: its Thumb image's, else its
/// backdrop's ([`card_hash`]).
pub fn land_hash(it: &BaseItemDto) -> String {
    let thumb = if it.image_tags.contains_key("Thumb") { card_hash(it, "Thumb") } else { String::new() };
    if thumb.is_empty() { card_hash(it, "Backdrop") } else { thumb }
}

#[cfg(test)]
mod blur_hash_tests {
    /// library-modes slice: a row carries its poster's and backdrop's BlurHashes only while Disable
    /// BlurHash in Library is off and Disable BlurHash is off too; a banner only with its tag.
    #[test]
    fn a_card_hash_is_read_only_while_a_library_card_wears_it() {
        let _g = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("library-modes-card-hash");
        let it: super::BaseItemDto = serde_json::from_str(r#"{"Id":"36edf81507b5c8eda566778b2a316c29","Name":"F","Type":"Movie",
            "ImageTags":{"Primary":"pppp","Banner":"nnnn"},"BackdropImageTags":["bbbb"],
            "ImageBlurHashes":{"Primary":{"pppp":"LEHV6nWB2yk8pyo0adR*.7kCMdnj"},"Backdrop":{"bbbb":"L00000fQfQfQfQfQfQfQfQfQfQfQ"}}}"#).unwrap();
        assert_eq!((super::card_hash(&it, "Primary"), super::card_hash(&it, "Backdrop")), (String::new(), String::new()),
            "the default: Disable BlurHash in Library is on");
        assert!(super::banner(&it).ends_with("-nnnn") && super::banner(&it).contains("/banner/"));
        assert!(crate::catalog::session::ui_prefs::save(|p| p.library_blurhash = true));
        assert_eq!(super::card_hash(&it, "Primary"), "LEHV6nWB2yk8pyo0adR*.7kCMdnj");
        assert_eq!(super::card_hash(&it, "Backdrop"), "L00000fQfQfQfQfQfQfQfQfQfQfQ");
        assert!(crate::catalog::session::ui_prefs::save(|p| p.blurhash_off = true));
        assert_eq!(super::card_hash(&it, "Primary"), "", "Disable BlurHash takes it away");
        let plain: super::BaseItemDto = serde_json::from_str(r#"{"Id":"46edf81507b5c8eda566778b2a316c29","Name":"G","Type":"Movie"}"#).unwrap();
        assert_eq!(super::banner(&plain), "");
    }

    /// performance-fixed slice: Disable BlurHash takes no colours from an item's BlurHash; with it
    /// off (the default) the backdrop's BlurHash gives the four corners as before.
    #[test]
    fn disable_blurhash_takes_no_colours() {
        let _serial = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("performance-fixed-blurhash-off");
        let it: super::BaseItemDto = serde_json::from_str(r#"{"Id":"a","BackdropImageTags":["bbbb"],
            "ImageBlurHashes":{"Backdrop":{"bbbb":"LEHV6nWB2yk8pyo0adR*.7kCMdnj"}}}"#).unwrap();
        assert!(super::ultra_blur(&it).and_then(|u| u.corners()).is_some());
        assert!(crate::catalog::session::ui_prefs::save(|p| p.blurhash_off = true));
        assert!(super::ultra_blur(&it).is_none());
    }
}
