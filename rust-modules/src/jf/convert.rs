//! Jellyfin DTOs → the catalog records the detail page, the player and the route planner read.
//!
//! List rows (Home, Library, Search, Person, Collection, Related) no longer pass through here:
//! `catalog_fetch::jf_row` builds them straight from a `BaseItemDto`. What remains is the full
//! item record — streams, chapters, cast, markers — and the rules it encodes are the port's
//! semantic decisions (docs/jellyfin-port.md):
//!
//! * identities are interned ([`super::ids`]) — `ratingKey`, section keys and person ids stay
//!   decimal integers;
//! * time is ticks on the wire and milliseconds here ([`super::ticks`]);
//! * artwork paths come from [`super::images`];
//! * a part key IS the Jellyfin direct-play path, so `Client::direct_play_url` only has to append
//!   the play session and the credential;
//! * track ids are `Index + 1`, so `0` keeps meaning "off".
use super::images::{self, art_path};
use super::models::*;
use super::{ids, ticks};
use crate::catalog::{
    Chapter, Hub, LibrarySection, Marker, Media, MediaContainer, MediaPart, Metadata, Rating,
    Stream, Tag,
};

/// `Type` → the Plex `type` the app switches on.
pub fn kind(jf_type: &str) -> &'static str {
    match jf_type {
        "Movie" => "movie",
        "Series" => "show",
        "Season" => "season",
        "Episode" => "episode",
        "BoxSet" => "collection",
        "Person" => "person",
        "Trailer" | "Video" | "MusicVideo" => "clip",
        _ => "",
    }
}

/// An item's kind. A plain `Video` or `MusicVideo` (what Home Videos and Music Videos libraries
/// hold, and the odd file of a mixed one) opens and plays like a film; one with an `ExtraType`
/// (a trailer, a featurette) is an extra and stays a clip.
fn item_kind(it: &BaseItemDto) -> &'static str {
    match it.kind.as_str() {
        "Video" | "MusicVideo" if it.extra_type.is_none() => "movie",
        other => kind(other),
    }
}

/// What a mixed ("Mixed Movies and Shows") library lists: films, series and plain videos.
pub const MIXED_ITEM_TYPES: &str = "Movie,Series,Video";

/// What a library view holds, as `IncludeItemTypes`, or `None` for a view this client does not
/// browse. A mixed library is a `CollectionFolder` with no `CollectionType` (issue #35); Home Videos
/// and Music Videos hold `Video` / `MusicVideo` items, never `Movie` (issue #38).
pub fn view_item_types(view: &BaseItemDto) -> Option<&'static str> {
    match view.collection_type.as_deref() {
        Some("movies") => Some("Movie"),
        Some("tvshows") => Some("Series"),
        Some("homevideos") => Some("Video"),
        Some("musicvideos") => Some("MusicVideo"),
        None if view.kind == "CollectionFolder" => Some(MIXED_ITEM_TYPES),
        _ => None,
    }
}

/// What a library listing asks for: an explicit `type=` filter, else what the library holds. A
/// view that could not be read (`None`: the request failed, or the library is gone) lists films as
/// it always did; it is never taken for a mixed library.
pub fn listing_item_types(filter: Option<&'static str>, view: Option<&BaseItemDto>) -> &'static str {
    filter.or_else(|| view.and_then(view_item_types)).unwrap_or("Movie")
}

/// The inverse for `IncludeItemTypes`.
pub fn jf_type(plex_kind: &str) -> Option<&'static str> {
    Some(match plex_kind {
        "movie" => "Movie",
        "show" => "Series",
        "season" => "Season",
        "episode" => "Episode",
        "collection" => "BoxSet",
        _ => return None,
    })
}

/// Plex numeric metadata type (`type=1` movie, `2` show, `3` season, `4` episode, `18` collection).
pub fn jf_type_of_number(n: i64) -> Option<&'static str> {
    Some(match n {
        1 => "Movie",
        2 => "Series",
        3 => "Season",
        4 => "Episode",
        18 => "BoxSet",
        _ => return None,
    })
}

fn is_folder_kind(k: &str) -> bool {
    matches!(k, "show" | "season" | "collection")
}

/// `2024-05-01T12:34:56.1234567Z` → unix seconds; 0 for anything unparseable (and for the
/// `0001-01-01` sentinel Jellyfin sends for "never").
pub fn iso_to_unix(s: &str) -> i64 {
    let b = s.as_bytes();
    if b.len() < 19 {
        return 0;
    }
    let num = |r: std::ops::Range<usize>| s.get(r).and_then(|x| x.parse::<i64>().ok());
    let (Some(y), Some(mo), Some(d), Some(h), Some(mi), Some(se)) =
        (num(0..4), num(5..7), num(8..10), num(11..13), num(14..16), num(17..19))
    else {
        return 0;
    };
    if y < 1971 {
        return 0;
    }
    // days from civil (Howard Hinnant)
    let y2 = if mo <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (mo + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    days * 86_400 + h * 3600 + mi * 60 + se
}

/// ISO 639-2 (bibliographic or terminology) → (ISO 639-1, English name).
fn language(code: &str) -> Option<(&'static str, &'static str)> {
    const T: &[(&str, &str, &str, &str)] = &[
        ("eng", "eng", "en", "English"), ("fre", "fra", "fr", "French"), ("ger", "deu", "de", "German"),
        ("spa", "spa", "es", "Spanish"), ("ita", "ita", "it", "Italian"), ("por", "por", "pt", "Portuguese"),
        ("dut", "nld", "nl", "Dutch"), ("swe", "swe", "sv", "Swedish"), ("nor", "nor", "no", "Norwegian"),
        ("nob", "nob", "nb", "Norwegian Bokmål"), ("dan", "dan", "da", "Danish"), ("fin", "fin", "fi", "Finnish"),
        ("ice", "isl", "is", "Icelandic"), ("pol", "pol", "pl", "Polish"), ("cze", "ces", "cs", "Czech"),
        ("slo", "slk", "sk", "Slovak"), ("slv", "slv", "sl", "Slovenian"), ("hun", "hun", "hu", "Hungarian"),
        ("rum", "ron", "ro", "Romanian"), ("bul", "bul", "bg", "Bulgarian"), ("hrv", "hrv", "hr", "Croatian"),
        ("srp", "srp", "sr", "Serbian"), ("gre", "ell", "el", "Greek"), ("tur", "tur", "tr", "Turkish"),
        ("rus", "rus", "ru", "Russian"), ("ukr", "ukr", "uk", "Ukrainian"), ("est", "est", "et", "Estonian"),
        ("lav", "lav", "lv", "Latvian"), ("lit", "lit", "lt", "Lithuanian"), ("heb", "heb", "he", "Hebrew"),
        ("ara", "ara", "ar", "Arabic"), ("per", "fas", "fa", "Persian"), ("hin", "hin", "hi", "Hindi"),
        ("tam", "tam", "ta", "Tamil"), ("tel", "tel", "te", "Telugu"), ("kan", "kan", "kn", "Kannada"),
        ("mal", "mal", "ml", "Malayalam"), ("ben", "ben", "bn", "Bengali"), ("tha", "tha", "th", "Thai"),
        ("vie", "vie", "vi", "Vietnamese"), ("ind", "ind", "id", "Indonesian"), ("may", "msa", "ms", "Malay"),
        ("fil", "fil", "tl", "Filipino"), ("chi", "zho", "zh", "Chinese"), ("jpn", "jpn", "ja", "Japanese"),
        ("kor", "kor", "ko", "Korean"), ("cat", "cat", "ca", "Catalan"), ("baq", "eus", "eu", "Basque"),
        ("glg", "glg", "gl", "Galician"), ("aze", "aze", "az", "Azerbaijani"), ("kaz", "kaz", "kk", "Kazakh"),
        ("kir", "kir", "ky", "Kyrgyz"), ("sin", "sin", "si", "Sinhala"), ("urd", "urd", "ur", "Urdu"),
        ("afr", "afr", "af", "Afrikaans"), ("alb", "sqi", "sq", "Albanian"), ("arm", "hye", "hy", "Armenian"),
        ("geo", "kat", "ka", "Georgian"), ("mac", "mkd", "mk", "Macedonian"), ("bos", "bos", "bs", "Bosnian"),
        ("wel", "cym", "cy", "Welsh"), ("gle", "gle", "ga", "Irish"), ("lat", "lat", "la", "Latin"),
    ];
    let c = code.trim().to_ascii_lowercase();
    T.iter().find(|(b, t, one, _)| *b == c || *t == c || *one == c).map(|(_, _, one, name)| (*one, *name))
}

/// Jellyfin codec spellings → the PMS ones the routing and track UI were written against.
pub fn codec(jf: &str) -> String {
    let c = jf.to_ascii_lowercase();
    match c.as_str() {
        "dts" => "dca".into(),
        "subrip" => "srt".into(),
        "pgssub" | "hdmv_pgs_subtitle" => "pgs".into(),
        "dvdsub" | "dvd_subtitle" => "vobsub".into(),
        "webvtt" => "vtt".into(),
        "ssa" => "ssa".into(),
        "mpeg2video" => "mpeg2video".into(),
        _ => c,
    }
}

fn stream_type(kind: &str) -> i64 {
    match kind {
        "Video" => 1,
        "Audio" => 2,
        "Subtitle" => 3,
        _ => 0,
    }
}

/// A Dolby Vision stream's layering — `(profile, base-layer compatibility id, enhancement layer)`
/// — as the route's `metadata::Dovi` reads it, all zero for a stream that is not Dolby Vision.
///
/// The server's own configuration record (`DvProfile`, `DvBlSignalCompatibilityId`,
/// `ElPresentFlag`) decides. Without it, the range type implies the layering: plain `DOVI` is
/// Profile 5, a `DOVIWith<base>` range is a Profile 8 single layer over that base (compat id 1 =
/// HDR10, 2 = SDR, 4 = HLG; HDR10+ rides the HDR10 base), and `DOVIWithEL*` is the Blu-ray dual
/// layer. `DOVIInvalid` is the server's verdict that the record is unusable, so it stays
/// undeclared whatever the fields say (issue #22 was a `DOVIWithHDR10Plus` file that a narrower
/// table left at profile 0, so it played as HDR10).
fn dovi_layering(s: &MediaStream, range: &str) -> (i64, i64, bool) {
    let mut implied = match range {
        "DOVI" => (5, 0, false),
        "DOVIWithHDR10" | "DOVIWithHDR10Plus" => (8, 1, false),
        "DOVIWithSDR" => (8, 2, false),
        "DOVIWithHLG" => (8, 4, false),
        "DOVIWithEL" | "DOVIWithELHDR10Plus" => (7, 6, true),
        _ => return (0, 0, false),
    };
    // Range-only metadata describes the base layer; AV1 carries it as Profile 10, not HEVC P8.
    // Keep explicit profiles and EL claims intact so the route can reject mismatches.
    if !implied.2 && s.codec.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("av1")) {
        implied.0 = 10;
    }
    (
        s.dv_profile.filter(|&p| p > 0).unwrap_or(implied.0),
        s.dv_bl_signal_compatibility_id.unwrap_or(implied.1),
        // Either source identifies an enhancement layer; route eligibility and the feed's
        // independent container check decide whether it can be converted safely.
        implied.2 || s.el_present_flag.is_some_and(|f| f != 0),
    )
}

/// One `MediaStream` → `Stream`. `item_guid`/`source_id` build an external subtitle's key.
pub fn stream(s: &MediaStream, item_guid: &str, source_id: &str) -> Stream {
    let st = stream_type(&s.kind);
    let lang = s.language.as_deref().unwrap_or("");
    let (one, name) = language(lang).unwrap_or(("", ""));
    let range = s.video_range_type.as_deref().unwrap_or("");
    let dovi = range.starts_with("DOVI");
    let (dovi_profile, dovi_bl_compat_id, dovi_el_present) = dovi_layering(s, range);
    let dv_field = |f: Option<i64>| if dovi { f.unwrap_or(0) } else { 0 };
    let dovi_version = match (dovi, s.dv_version_major) {
        (true, Some(major)) => format!("{major}.{}", s.dv_version_minor.unwrap_or(0)),
        _ => String::new(),
    };
    let key = if st == 3 && s.is_external {
        let fmt = codec(s.codec.as_deref().unwrap_or("srt"));
        format!("/Videos/{}/{}/Subtitles/{}/0/Stream.{fmt}", ids::normalize(item_guid), ids::normalize(source_id), s.index)
    } else {
        String::new()
    };
    Stream {
        id: ids::track_id(s.index),
        stream_type: st,
        index: s.index,
        key,
        external: s.is_external,
        codec: codec(s.codec.as_deref().unwrap_or("")),
        language: if name.is_empty() { lang.to_string() } else { name.to_string() },
        language_code: if lang.is_empty() { String::new() } else { lang.to_ascii_lowercase() },
        language_tag: one.to_string(),
        frame_rate: s.real_frame_rate.or(s.average_frame_rate).unwrap_or(0.0),
        color_trc: s.color_transfer.clone().unwrap_or_default(),
        dovi_present: dovi as i64,
        dovi_profile,
        dovi_bl_compat_id,
        dovi_el_present: dovi_el_present as i64,
        dovi_level: dv_field(s.dv_level),
        dovi_version,
        dovi_bl_present: dv_field(s.bl_present_flag).min(1),
        dovi_rpu_present: dv_field(s.rpu_present_flag).min(1),
        bitrate: s.bit_rate.unwrap_or(0) / 1000,
        profile: s.profile.clone().unwrap_or_default().to_ascii_lowercase(),
        bit_depth: s.bit_depth.unwrap_or(0),
        channels: s.channels.unwrap_or(0),
        audio_channel_layout: s.channel_layout.clone().unwrap_or_default(),
        display_title: s.display_title.clone().unwrap_or_default(),
        title: s.title.clone().unwrap_or_default(),
        hearing_impaired: s.is_hearing_impaired as i64,
        forced: s.is_forced as i64,
        is_default: s.is_default as i64,
        ..Default::default()
    }
}

fn resolution_class(w: i64, h: i64) -> String {
    match (w, h) {
        (w, h) if w >= 3200 || h >= 1800 => "4k".into(),
        (w, h) if w >= 1800 || h >= 1000 => "1080".into(),
        (w, h) if w >= 1200 || h >= 700 => "720".into(),
        (_, h) if h >= 560 => "576".into(),
        (_, h) if h > 0 => "sd".into(),
        _ => String::new(),
    }
}

/// The direct-play path for one media source — `Part.key`. `static=true` asks for the file's
/// own bytes with HTTP Range (measured: 206 on 12.0); the play session and `ApiKey` are added by
/// `Client::direct_play_url`.
pub fn part_key(item_guid: &str, source: &MediaSourceInfo) -> String {
    format!(
        "/Videos/{}/stream.{}?static=true&MediaSourceId={}",
        ids::normalize(item_guid),
        stream_ext(source.container.as_deref().unwrap_or("")),
        ids::normalize(&source.id)
    )
}

/// The media source a [`part_key`] names — the version a playback of that part asks for.
pub fn media_source_id(part_key: &str) -> Option<&str> {
    part_key.split_once('?')?.1.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        (k.eq_ignore_ascii_case("MediaSourceId") && !v.is_empty()).then_some(v)
    })
}

/// subtitle-features slice: the server path of subtitle stream `index` of the media source a
/// [`part_key`] names, as SubRip: an external track's key's shape, where the server extracts and
/// converts an embedded text track too (Litefin's secondary subtitle fetch).
pub fn subtitle_key(part_key: &str, index: i64) -> Option<String> {
    let item = part_key.strip_prefix("/Videos/")?.split(['/', '?']).next().filter(|s| !s.is_empty())?;
    let source = media_source_id(part_key)?;
    Some(format!("/Videos/{item}/{source}/Subtitles/{index}/0/Stream.srt"))
}

/// The file extension a static stream is requested under. Jellyfin reports a source's container
/// as ffprobe's demuxer list — an MP4 is `mov,mp4,m4a,3gp,3g2,mj2` and a Matroska file
/// `matroska,webm` on some versions — so the first entry is not the file's own extension, and the
/// app's direct-play gate keys on the extension.
pub fn stream_ext(container: &str) -> &str {
    let list = || container.split(',').map(str::trim);
    if list().any(|c| c.eq_ignore_ascii_case("mkv") || c.eq_ignore_ascii_case("matroska")) {
        "mkv"
    } else if list().any(|c| c.eq_ignore_ascii_case("mp4")) {
        "mp4"
    } else if list().any(|c| c.eq_ignore_ascii_case("m4v")) {
        "m4v"
    } else {
        list().next().filter(|c| !c.is_empty()).unwrap_or("mkv")
    }
}

/// A source's video stream and its default (else first) audio stream.
fn primary_streams(source: &MediaSourceInfo) -> (Option<&MediaStream>, Option<&MediaStream>) {
    let video = source.media_streams.iter().find(|s| s.kind == "Video");
    let audio_idx = source.default_audio_stream_index;
    let audio = source
        .media_streams
        .iter()
        .filter(|s| s.kind == "Audio")
        .find(|s| Some(s.index) == audio_idx)
        .or_else(|| source.media_streams.iter().find(|s| s.kind == "Audio"));
    (video, audio)
}

/// `(video codec, audio codec)` of a source, in the spelling the route planner matches on.
pub fn primary_codecs(source: &MediaSourceInfo) -> (String, String) {
    let (video, audio) = primary_streams(source);
    (
        video.and_then(|v| v.codec.as_deref()).map(codec).unwrap_or_default(),
        audio.and_then(|a| a.codec.as_deref()).map(codec).unwrap_or_default(),
    )
}

/// One `MediaSourceInfo` → one `Media` version with its one `Part`.
///
/// The server's pick for the asking user (`DefaultAudioStreamIndex`/`DefaultSubtitleStreamIndex`:
/// the film's remembered choice under `RememberAudioSelections`/`RememberSubtitleSelections`, or
/// else its own ranking of the user's preferences) is the `selected` stream of each kind, and a
/// subtitle default of -1 (remembered Off) is [`MediaPart::subtitles_off`].
pub fn media(item_guid: &str, source: &MediaSourceInfo) -> Media {
    let (video, _) = primary_streams(source);
    let (video_codec, audio_codec) = primary_codecs(source);
    let (w, h) = video.map(|v| (v.width.unwrap_or(0), v.height.unwrap_or(0))).unwrap_or((0, 0));
    let container = source.container.clone().unwrap_or_default();
    Media {
        video_codec,
        audio_codec,
        bitrate: source.bitrate.unwrap_or(0) / 1000,
        width: w,
        height: h,
        video_resolution: resolution_class(w, h),
        container: container.clone(),
        aspect_ratio: if h > 0 { (w as f64 / h as f64 * 100.0).round() / 100.0 } else { 0.0 },
        video_profile: video.and_then(|v| v.profile.clone()).unwrap_or_default().to_ascii_lowercase(),
        title: source.name.clone().unwrap_or_default(),
        part: vec![MediaPart {
            id: ids::intern(&source.id),
            key: part_key(item_guid, source),
            file: source.path.clone().unwrap_or_default(),
            size: source.size.unwrap_or(0),
            container,
            stream: source.media_streams.iter().filter(|s| stream_type(&s.kind) != 0)
                .map(|s| {
                    let mut out = stream(s, item_guid, &source.id);
                    let default = match out.stream_type {
                        2 => source.default_audio_stream_index,
                        3 => source.default_subtitle_stream_index,
                        _ => None,
                    };
                    out.selected = (default == Some(s.index)) as i64;
                    out
                }).collect(),
            subtitles_off: source.default_subtitle_stream_index == Some(-1),
            ..Default::default()
        }],
    }
}

fn person_tag(p: &BaseItemPerson) -> Tag {
    Tag {
        tag: p.name.clone(),
        role: p.role.clone().unwrap_or_default(),
        thumb: art_path(&p.id, "thumb", p.primary_image_tag.as_deref()),
        id: ids::intern(&p.id),
        tag_key: ids::normalize(&p.id),
        ..Default::default()
    }
}

fn ratings(it: &BaseItemDto) -> Vec<Rating> {
    let mut out = Vec::new();
    if let Some(c) = it.critic_rating.filter(|c| *c > 0.0) {
        let state = if c >= 60.0 { "ripe" } else { "rotten" };
        out.push(Rating { image: format!("rottentomatoes://image.rating.{state}"), value: c / 10.0, kind: "critic".into() });
    }
    if let Some(c) = it.community_rating.filter(|c| *c > 0.0) {
        // Jellyfin's community rating comes from the TMDb/IMDb provider the library uses; TMDb is
        // the default metadata provider, so that is the attribution.
        out.push(Rating { image: "themoviedb://image.rating".into(), value: c, kind: "audience".into() });
    }
    out
}

fn extra_type(t: &str) -> (i64, &'static str) {
    match t {
        "Trailer" => (1, "trailer"),
        "DeletedScene" => (2, "deletedScene"),
        "Interview" => (3, "interview"),
        "BehindTheScenes" => (5, "behindTheScenes"),
        "Scene" | "Sample" | "Clip" => (6, "sceneOrSample"),
        "Short" => (11, "short"),
        _ => (10, "featurette"),
    }
}

/// The portable identity "Also available" matches copies by: a provider id when the item has
/// one, the server-local GUID otherwise.
pub fn portable_guid(it: &BaseItemDto) -> String {
    for (key, scheme) in [("Imdb", "imdb"), ("Tmdb", "tmdb"), ("Tvdb", "tvdb")] {
        if let Some(v) = it.provider_ids.get(key).filter(|v| !v.is_empty()) {
            return format!("{scheme}://{v}");
        }
    }
    format!("jellyfin://{}", ids::normalize(&it.id))
}

/// One item → `Metadata`. `section_id` stamps `librarySectionID` when the caller knows which
/// library the row came from (0 otherwise — an un-gateable row, see `pms::feeds_home_item`).
pub fn item(it: &BaseItemDto, section_id: i64) -> Metadata {
    let k = item_kind(it);
    let rk = ids::rating_key(&it.id);
    let ud = it.user_data.clone().unwrap_or_default();
    let duration = ticks::to_ms(it.run_time_ticks.unwrap_or(0));
    let leaf_count = match k {
        "show" | "season" => it.recursive_item_count.or(it.child_count).unwrap_or(0),
        _ => 0,
    };
    let viewed_leaf_count = match (k, ud.unplayed_item_count) {
        ("show" | "season", Some(unplayed)) => (leaf_count - unplayed).max(0),
        ("show" | "season", None) if ud.played => leaf_count,
        _ => 0,
    };

    let series = it.series_id.as_deref().unwrap_or("");
    let series_thumb = images::series_primary(it);
    let thumb = images::thumb(it);
    let art = images::backdrop(it);
    images::note_logo(it);

    let (parent_rk, parent_title, grand_rk, grand_title, parent_thumb, grand_thumb) = match k {
        "season" => (ids::rating_key(series), it.series_name.clone().unwrap_or_default(),
            String::new(), String::new(), series_thumb.clone(), String::new()),
        "episode" => (
            ids::rating_key(it.season_id.as_deref().unwrap_or("")),
            it.season_name.clone().unwrap_or_default(),
            ids::rating_key(series),
            it.series_name.clone().unwrap_or_default(),
            series_thumb.clone(),
            series_thumb.clone(),
        ),
        _ => Default::default(),
    };

    let people = |t: &[&str]| -> Vec<Tag> {
        it.people.iter().filter(|p| t.contains(&p.kind.as_str())).map(person_tag).collect()
    };
    let chapters = {
        let n = it.chapters.len();
        it.chapters.iter().enumerate().map(|(i, c)| Chapter {
            index: i as i64 + 1,
            start_time_offset: ticks::to_ms(c.start_position_ticks),
            end_time_offset: it.chapters.get(i + 1).map(|n| ticks::to_ms(n.start_position_ticks))
                .unwrap_or(duration).max(ticks::to_ms(c.start_position_ticks)),
            tag: c.name.clone().filter(|_| n > 0).unwrap_or_default(),
            thumb: images::chapter(it, i, c.image_tag.as_deref()),
        }).collect()
    };
    let (extra_type_num, subtype) = match it.extra_type.as_deref() {
        Some(t) => { let (n, s) = extra_type(t); (n, s.to_string()) }
        None if k == "clip" => (1, "trailer".to_string()),
        None => (0, String::new()),
    };

    Metadata {
        kind: k.to_string(),
        key: if is_folder_kind(k) { format!("/library/metadata/{rk}/children") } else { format!("/library/metadata/{rk}") },
        rating_key: rk,
        subtype,
        extra_type: extra_type_num,
        guid: portable_guid(it),
        tmdb: it.provider_ids.get("Tmdb").cloned().unwrap_or_default(),
        title: it.name.clone(),
        library_section_id: section_id,
        year: it.production_year.unwrap_or(0),
        content_rating: it.official_rating.clone().unwrap_or_default(),
        summary: it.overview.clone().unwrap_or_default(),
        tagline: it.taglines.first().cloned().unwrap_or_default(),
        studio: it.studios.first().map(|s| s.name.clone()).unwrap_or_default(),
        studios: it.studios.iter().map(|s| s.name.clone()).filter(|n| !n.is_empty()).collect(),
        original_title: it.original_title.clone().unwrap_or_default(),
        added_at: it.date_created.as_deref().map(iso_to_unix).unwrap_or(0),
        favorite: ud.is_favorite,
        // details-features slice
        media_source_count: it.media_source_count.unwrap_or(0),
        has_logo: it.image_tags.contains_key("Logo") || it.parent_logo_image_tag.is_some(),
        // library-modes slice
        card_hash: images::card_hash(it, "Primary"),
        art_hash: images::land_hash(it),
        banner: images::banner(it),
        thumb_land: images::thumb_land(it),
        wide: images::wide(it), // home-layouts slice
        originally_available_at: it.premiere_date.as_deref().and_then(|d| d.get(..10)).unwrap_or("").to_string(),
        duration,
        view_offset: ticks::to_ms(ud.playback_position_ticks),
        last_viewed_at: ud.last_played_date.as_deref().map(iso_to_unix).unwrap_or(0),
        index: it.index_number.unwrap_or(0),
        child_count: it.child_count.unwrap_or(0),
        updated_at: it.date_created.as_deref().map(iso_to_unix).unwrap_or(0),
        parent_index: it.parent_index_number.unwrap_or(0),
        parent_rating_key: parent_rk,
        parent_title,
        grandparent_rating_key: grand_rk,
        grandparent_title: grand_title,
        leaf_count,
        viewed_leaf_count,
        view_count: if ud.played { ud.play_count.max(1) } else { 0 },
        thumb,
        parent_thumb,
        art,
        grandparent_thumb: grand_thumb,
        media: it.media_sources.iter().map(|s| media(&it.id, s)).collect(),
        genre: it.genres.iter().map(|g| Tag { tag: g.clone(), ..Default::default() }).collect(),
        director: people(&["Director"]),
        writer: people(&["Writer"]),
        role: people(&["Actor", "GuestStar"]),
        chapter: chapters,
        ultra_blur_colors: images::ultra_blur(it),
        ratings: ratings(it),
        rating: it.critic_rating.map(|c| c / 10.0).unwrap_or(0.0),
        audience_rating: it.community_rating.unwrap_or(0.0),
        missing: k == "episode" && it.location_type.as_deref() == Some("Virtual"),
        collection_sort: match it.display_order.as_deref() {
            Some("PremiereDate") => Some(0),
            Some("SortName") => Some(1),
            Some("Default") => Some(2),
            _ => None,
        },
        ..Default::default()
    }
}

/// `MediaSegmentDto[]` to `Marker[]`. Intro is `intro`, Outro `credits`, Recap `recap`, Preview
/// `preview` (the player offers those two only where Settings asks it to); Commercial/Unknown are
/// dropped. Credits are final when they reach the last 2 % of
/// the item, carried on through any Preview segments that follow them: a next-episode preview after
/// the credits (intro-skipper's anime shape) is still the end, so Up Next shows and Skip finishes.
pub fn markers(segs: &[MediaSegmentDto], duration_ms: i64) -> Vec<Marker> {
    let span = |s: &MediaSegmentDto| (ticks::to_ms(s.start_ticks), ticks::to_ms(s.end_ticks));
    let mut previews: Vec<_> = segs.iter().filter(|s| s.kind == "Preview").map(span).collect();
    previews.sort_unstable();
    let slack = duration_ms * 2 / 100;
    let reach = |end: i64| previews.iter().fold(end, |end, &(s, e)| if s <= end + slack { end.max(e) } else { end });
    segs.iter()
        .filter_map(|s| {
            let kind = match s.kind.as_str() {
                "Intro" => "intro",
                "Outro" => "credits",
                "Recap" => "recap",
                "Preview" => "preview",
                _ => return None,
            };
            let (start, end) = span(s);
            (end > start).then(|| Marker {
                kind: kind.into(),
                start_time_offset: start,
                end_time_offset: end,
                is_final: (kind == "credits" && duration_ms > 0 && reach(end) >= duration_ms * 98 / 100) as i64,
            })
        })
        .collect()
}

// ---- playback-features slice: segments named by chapters (Litefin's skip-intro plugin rules)

const TICKS_PER_SECOND: i64 = 10_000_000;

/// Does `name` hold `word` as a whole word, as JavaScript's `/\bword\b/i` reads it (ASCII word
/// characters only)?
fn has_word(name: &str, word: &str) -> bool {
    let is_word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    let lower = name.to_ascii_lowercase();
    lower.match_indices(word)
        .any(|(i, _)| !is_word(lower[..i].chars().next_back()) && !is_word(lower[i + word.len()..].chars().next()))
}

/// Two segments of one kind are the same one: they overlap, or start within 5 seconds.
fn same_segment(a: &MediaSegmentDto, b: &MediaSegmentDto) -> bool {
    a.kind == b.kind
        && (a.start_ticks.max(b.start_ticks) < a.end_ticks.min(b.end_ticks)
            || (a.start_ticks - b.start_ticks).abs() < 5 * TICKS_PER_SECOND)
}

/// The segments a file's chapter NAMES mark, as MediaSegments: an intro chapter (its name holds
/// "intro" or "opening", or the word "OP") up to the next chapter, unless that is 3 minutes or
/// more; else a credits chapter ("credit", "ending" or the word "ED") to the end of the item; else
/// a recap ("recap") up to the next chapter. A last chapter ends 2 minutes on as an intro, 1 as a
/// recap; credits of an item with no runtime end 5 minutes on. English names in any case, as
/// Litefin's skip-intro plugin reads them; two of one kind that are the same one merge.
pub fn chapter_segments(chapters: &[ChapterInfo], run_ticks: Option<i64>) -> Vec<MediaSegmentDto> {
    let mut sorted: Vec<&ChapterInfo> = chapters.iter().collect();
    sorted.sort_by_key(|c| c.start_position_ticks);
    let seg = |kind: &str, start, end| MediaSegmentDto { kind: kind.into(), start_ticks: start, end_ticks: end, ..Default::default() };
    let found = sorted.iter().enumerate().filter_map(|(i, c)| {
        let name = c.name.as_deref()?.to_lowercase();
        let start = c.start_position_ticks;
        let next = sorted.get(i + 1).map(|n| n.start_position_ticks);
        if name.contains("intro") || name.contains("opening") || has_word(&name, "op") {
            let end = next.unwrap_or(start + 120 * TICKS_PER_SECOND);
            (end - start < 180 * TICKS_PER_SECOND).then(|| seg("Intro", start, end))
        } else if name.contains("credit") || name.contains("ending") || has_word(&name, "ed") {
            Some(seg("Outro", start, run_ticks.filter(|&t| t > 0).unwrap_or(start + 300 * TICKS_PER_SECOND)))
        } else if name.contains("recap") {
            Some(seg("Recap", start, next.unwrap_or(start + 60 * TICKS_PER_SECOND)))
        } else {
            None
        }
    });
    let mut out: Vec<MediaSegmentDto> = Vec::new();
    for s in found {
        match out.iter_mut().rev().find(|o| same_segment(o, &s)) {
            Some(o) => o.end_ticks = o.end_ticks.max(s.end_ticks),
            None => out.push(s),
        }
    }
    out
}

/// What `source` makes of the server's segments and the chapter-named ones: under `both` a
/// chapter segment joins only when the server has no segment of its kind, so the server's always
/// stand and one kind never comes from both.
pub fn segments_from(
    source: crate::catalog::session::SegmentSource, server: Vec<MediaSegmentDto>, chapters: Vec<MediaSegmentDto>,
) -> Vec<MediaSegmentDto> {
    use crate::catalog::session::SegmentSource;
    match source {
        SegmentSource::Server => server,
        SegmentSource::Chapters => chapters,
        SegmentSource::Both => {
            let added: Vec<_> = chapters.into_iter().filter(|c| !server.iter().any(|s| s.kind == c.kind)).collect();
            server.into_iter().chain(added).collect()
        }
    }
}

/// The Segment data source an item of Jellyfin type `kind` reads: Litefin's skip-intro plugin
/// reads episodes only, so a film or any other video keeps the server's segments alone (a film's
/// last chapter named "Ending" is its last scene, not its credits).
pub fn segment_source_for(kind: &str, source: crate::catalog::session::SegmentSource) -> crate::catalog::session::SegmentSource {
    if kind == "Episode" { source } else { crate::catalog::session::SegmentSource::Server }
}
// ---- end playback-features slice

/// A user view → `LibrarySection`, or `None` for a view this client does not browse.
pub fn section(view: &BaseItemDto) -> Option<LibrarySection> {
    let types = view_item_types(view)?;
    let kind = match types {
        "Series" => "show",
        _ => "movie",
    };
    Some(LibrarySection {
        key: ids::intern(&view.id).to_string(),
        kind: kind.into(),
        title: view.name.clone(),
        size: view.child_count.or(view.recursive_item_count).unwrap_or(0),
        assorted: !matches!(types, "Movie" | "Series"),
    })
}

pub fn container(items: Vec<Metadata>, total: i64, offset: i64) -> MediaContainer {
    MediaContainer {
        size: items.len() as i64,
        total_size: total.max(items.len() as i64),
        offset,
        metadata: items,
        ..Default::default()
    }
}

pub fn hub(identifier: &str, title: &str, kind: &str, key: &str, items: Vec<Metadata>) -> Hub {
    Hub {
        kind: kind.into(),
        hub_identifier: identifier.into(),
        key: key.into(),
        title: title.into(),
        size: items.len() as i64,
        total_size: items.len() as i64,
        metadata: items,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jf::images::{jf_image_path, split_art_tag};

    /// A virtual episode (the server lists it for a user who shows missing episodes) is a missing
    /// row; a film or a present episode never is.
    #[test]
    fn a_virtual_episode_is_missing() {
        let of = |kind: &str, location: &str| item(&serde_json::from_value::<BaseItemDto>(serde_json::json!({
            "Id": "36edf81507b5c8eda566778b2a316c29", "Name": "n", "Type": kind, "LocationType": location,
        })).unwrap(), 0).missing;
        assert!(of("Episode", "Virtual"));
        assert!(!of("Episode", "FileSystem"));
        assert!(!of("Movie", "Virtual"));
    }

    #[test]
    fn av1_dolby_ranges_infer_profile10_without_overwriting_explicit_facts() {
        for (range, compat) in [("DOVI", 0), ("DOVIWithHDR10", 1),
            ("DOVIWithHDR10Plus", 1), ("DOVIWithSDR", 2), ("DOVIWithHLG", 4)] {
            let av1 = MediaStream { codec: Some("AV1".into()), ..Default::default() };
            assert_eq!(dovi_layering(&av1, range), (10, compat, false));
            let explicit = MediaStream { dv_profile: Some(8), ..av1.clone() };
            assert_eq!(dovi_layering(&explicit, range), (8, compat, false));
            let el = MediaStream { el_present_flag: Some(1), ..av1.clone() };
            assert_eq!(dovi_layering(&el, range), (10, compat, true));
            assert_eq!(dovi_layering(&av1, "DOVIWithEL"), (7, 6, true));
            assert_eq!(dovi_layering(&av1, "DOVIInvalid"), (0, 0, false));
        }
    }

    fn movie() -> BaseItemDto {
        serde_json::from_str(r#"{
            "Id":"36edf81507b5c8eda566778b2a316c29","Name":"Synthetic Film","Type":"Movie",
            "ProductionYear":2014,"OfficialRating":"PG-13","Overview":"o","Taglines":["t"],
            "RunTimeTicks":81772160000,"CommunityRating":7.1,"CriticRating":73,
            "PremiereDate":"2014-04-10T00:00:00.0000000Z",
            "ProviderIds":{"Imdb":"tt0000001","Tmdb":"1"},
            "ImageTags":{"Primary":"aaaa","Logo":"llll"},"BackdropImageTags":["bbbb"],
            "ImageBlurHashes":{"Backdrop":{"bbbb":"LEHV6nWB2yk8pyo0adR*.7kCMdnj"}},
            "UserData":{"PlaybackPositionTicks":435781990,"PlayCount":0,"Played":false,
                        "LastPlayedDate":"2026-10-01T10:00:00.000Z"},
            "People":[{"Name":"A Person","Id":"9be3b02066ce8ad30a366e955449ec10","Role":"Hero","Type":"Actor","PrimaryImageTag":"pppp"},
                      {"Name":"D Person","Id":"792fd63ffc2432a5fa6a29bfac8b79db","Type":"Director"}],
            "Chapters":[{"StartPositionTicks":0,"Name":"Chapter 01"},{"StartPositionTicks":3000000000,"Name":"Chapter 02"}],
            "MediaSources":[{"Id":"36edf81507b5c8eda566778b2a316c29","Container":"mkv","Size":10,"Bitrate":59256274,
              "DefaultAudioStreamIndex":1,
              "MediaStreams":[
                {"Type":"Video","Index":0,"Codec":"hevc","Width":3840,"Height":1608,"VideoRangeType":"DOVIWithHDR10",
                 "ColorTransfer":"smpte2084","Profile":"Main 10","BitDepth":10,"RealFrameRate":23.976},
                {"Type":"Audio","Index":1,"Codec":"truehd","Language":"eng","Channels":8,"IsDefault":true},
                {"Type":"Audio","Index":2,"Codec":"dts","Language":"ger","Channels":6},
                {"Type":"Subtitle","Index":3,"Codec":"PGSSUB","Language":"fre","IsForced":true},
                {"Type":"Subtitle","Index":4,"Codec":"subrip","Language":"eng","IsExternal":true}
              ]}]
        }"#).unwrap()
    }

    #[test]
    fn a_movie_becomes_the_plex_record_every_screen_reads() {
        let m = item(&movie(), 7);
        assert_eq!(m.kind, "movie");
        assert_eq!(m.rating_key, ids::intern("36edf81507b5c8eda566778b2a316c29").to_string());
        assert_eq!(m.key, format!("/library/metadata/{}", m.rating_key));
        assert_eq!(m.guid, "imdb://tt0000001");
        assert_eq!((m.year, m.duration, m.view_offset), (2014, 8_177_216, 43_578));
        assert_eq!(m.library_section_id, 7);
        assert_eq!(m.originally_available_at, "2014-04-10");
        assert_eq!(m.thumb, format!("/library/metadata/{}/thumb/36edf81507b5c8eda566778b2a316c29-aaaa", m.rating_key));
        assert_eq!(m.art, format!("/library/metadata/{}/art/36edf81507b5c8eda566778b2a316c29-bbbb", m.rating_key));
        assert!(m.ultra_blur_colors.and_then(|u| u.corners()).is_some());
        assert_eq!(m.role.len(), 1);
        assert_eq!(m.role[0].role, "Hero");
        assert_eq!(m.director[0].tag, "D Person");
        assert_eq!(m.chapter[1].start_time_offset, 300_000);
        assert_eq!(m.chapter[0].end_time_offset, 300_000);
        assert_eq!(m.chapter[1].end_time_offset, 8_177_216);
        assert_eq!(m.last_viewed_at, 1_790_848_800);
        assert_eq!(m.ratings.len(), 2);
    }

    #[test]
    fn a_part_key_names_its_media_source() {
        let m = item(&movie(), 0);
        for media in &m.media {
            let key = &media.part[0].key;
            let id = media_source_id(key).expect("every part names its source");
            assert!(key.ends_with(&format!("MediaSourceId={id}")), "{key}");
        }
        assert_eq!(media_source_id("/library/parts/5/1/f.mkv"), None, "a Plex-shaped part names none");
    }

    #[test]
    fn media_streams_keep_index_order_and_shift_ids_off_zero() {
        let m = item(&movie(), 0);
        let media = &m.media[0];
        assert_eq!((media.video_codec.as_str(), media.audio_codec.as_str()), ("hevc", "truehd"));
        assert_eq!(media.video_resolution, "4k");
        assert_eq!(media.bitrate, 59_256);
        let part = &media.part[0];
        assert!(part.key.starts_with("/Videos/36edf81507b5c8eda566778b2a316c29/stream.mkv?static=true&MediaSourceId="));
        let s = &part.stream;
        assert_eq!(s.iter().map(|x| x.id).collect::<Vec<_>>(), vec![1, 2, 3, 4, 5]);
        assert_eq!(s[0].dovi_present, 1);
        assert_eq!(s[0].dovi_bl_compat_id, 1);
        assert_eq!(s[2].codec, "dca");
        assert_eq!((s[1].language.as_str(), s[1].language_code.as_str(), s[1].language_tag.as_str()), ("English", "eng", "en"));
        assert_eq!(s[3].codec, "pgs");
        assert_eq!(s[3].forced, 1);
        assert!(s[3].key.is_empty(), "embedded subtitles carry no key");
        assert!(s[4].key.ends_with("/Subtitles/4/0/Stream.srt"), "{}", s[4].key);
    }

    /// The server's pick for the asking user (`DefaultAudioStreamIndex` /
    /// `DefaultSubtitleStreamIndex`: a remembered choice, else its ranking of the user's
    /// preferences) is the `selected` stream, and only that one of its kind.
    #[test]
    fn the_servers_default_streams_are_the_selected_ones() {
        let mut it = movie();
        it.media_sources[0].default_audio_stream_index = Some(2);
        it.media_sources[0].default_subtitle_stream_index = Some(4);
        let m = item(&it, 0);
        let picked: Vec<(i64, i64)> = m.media[0].part[0].stream.iter().map(|s| (s.index, s.selected)).collect();
        assert_eq!(picked, vec![(0, 0), (1, 0), (2, 1), (3, 0), (4, 1)], "the German track and the external English subtitle");
        it.media_sources[0].default_subtitle_stream_index = None;
        let m = item(&it, 0);
        assert!(m.media[0].part[0].stream.iter().filter(|s| s.stream_type == 3).all(|s| s.selected == 0), "no default, nothing selected");
        assert!(!m.media[0].part[0].subtitles_off, "no default is not a remembered Off");
        it.media_sources[0].default_subtitle_stream_index = Some(-1);
        let m = item(&it, 0);
        assert!(m.media[0].part[0].subtitles_off, "-1 is the remembered Off");
        assert!(m.media[0].part[0].stream.iter().filter(|s| s.stream_type == 3).all(|s| s.selected == 0));
    }

    #[test]
    fn artwork_paths_translate_to_anonymous_item_images() {
        let m = item(&movie(), 0);
        let p = jf_image_path(&m.thumb, 300, 450, false).unwrap();
        assert_eq!(p, "/Items/36edf81507b5c8eda566778b2a316c29/Images/Primary?fillWidth=300&fillHeight=450&quality=90&tag=aaaa");
        let logo = jf_image_path(&format!("/library/metadata/{}/clearLogo", m.rating_key), 600, 240, true).unwrap();
        assert!(logo.contains("/Images/Logo?") && logo.ends_with("&format=Png"), "{logo}");
        assert!(!p.contains("ApiKey"));
        assert!(jf_image_path("https://metadata-static.plex.tv/x.jpg", 1, 1, false).is_none());
    }

    /// A chapter the server extracted a picture for draws it, fetched as Litefin's Chapters list
    /// does (`/Items/{id}/Images/Chapter/{index}?tag=`, the index counted from 0); one without a
    /// picture keeps the placeholder card.
    #[test]
    fn a_chapter_with_an_image_tag_draws_the_servers_picture() {
        let film: BaseItemDto = serde_json::from_str(r#"{"Id":"36edf81507b5c8eda566778b2a316c29","Type":"Movie",
            "Name":"F","RunTimeTicks":6000000000,"Chapters":[{"StartPositionTicks":0,"Name":"One"},
            {"StartPositionTicks":3000000000,"Name":"Two","ImageTag":"ch2"}]}"#).unwrap();
        let m = item(&film, 0);
        assert!(m.chapter[0].thumb.is_empty(), "no tag, no picture: {}", m.chapter[0].thumb);
        let p = jf_image_path(&m.chapter[1].thumb, 480, 270, false).expect("an artwork path");
        assert_eq!(p, "/Items/36edf81507b5c8eda566778b2a316c29/Images/Chapter/1?fillWidth=480&fillHeight=270&quality=90&tag=ch2");
    }

    #[test]
    fn a_persisted_artwork_path_resolves_without_this_process_having_minted_it() {
        let never_minted = "/library/metadata/1/art/eeeeeeeeeeeee00000000000000000ff-bt";
        let p = jf_image_path(never_minted, 10, 10, false).unwrap();
        assert_eq!(p, "/Items/eeeeeeeeeeeee00000000000000000ff/Images/Backdrop?fillWidth=10&fillHeight=10&quality=90&tag=bt");
        assert_eq!(split_art_tag("plain"), (None, "plain"));
    }

    #[test]
    fn an_episode_borrows_its_series_poster_and_logo() {
        let ep: BaseItemDto = serde_json::from_str(r#"{"Id":"aaaaaaaaaaaaa000000000000000000b","Type":"Episode","Name":"E",
            "SeriesId":"bbbbbbbbbbbbb000000000000000000c","SeriesName":"S","SeasonId":"ccccccccccccc000000000000000000d",
            "SeasonName":"Season 1","IndexNumber":3,"ParentIndexNumber":1,"SeriesPrimaryImageTag":"sp",
            "ParentLogoItemId":"bbbbbbbbbbbbb000000000000000000c","ImageTags":{"Primary":"still"}}"#).unwrap();
        let m = item(&ep, 0);
        assert_eq!((m.index, m.parent_index), (3, 1));
        assert_eq!(m.grandparent_title, "S");
        assert_eq!(m.parent_title, "Season 1");
        assert_eq!(m.grandparent_rating_key, ids::intern("bbbbbbbbbbbbb000000000000000000c").to_string());
        assert!(m.grandparent_thumb.ends_with("/thumb/bbbbbbbbbbbbb000000000000000000c-sp"), "{}", m.grandparent_thumb);
        let logo = jf_image_path(&format!("/library/metadata/{}/clearLogo", m.rating_key), 1, 1, true).unwrap();
        assert!(logo.starts_with("/Items/bbbbbbbbbbbbb000000000000000000c/Images/Logo"), "{logo}");
    }

    /// details-features slice: `has_logo` (Title and Icon Style's logo as the title) is the item's
    /// own `ImageTags.Logo` or its series' `ParentLogoImageTag`, and no other picture.
    #[test]
    fn has_logo_reads_the_items_logo_or_its_series() {
        let logo = |json: &str| item(&serde_json::from_str::<BaseItemDto>(json).unwrap(), 0).has_logo;
        assert!(logo(r#"{"Id":"d1f0a7e5e0001000000000000000000a","Type":"Movie","Name":"M","ImageTags":{"Logo":"l"}}"#));
        assert!(logo(r#"{"Id":"d1f0a7e5e0002000000000000000000b","Type":"Episode","Name":"E","ParentLogoImageTag":"l"}"#));
        assert!(!logo(r#"{"Id":"d1f0a7e5e0003000000000000000000c","Type":"Movie","Name":"M","ImageTags":{"Primary":"p","Thumb":"t"}}"#));
        assert!(!logo(r#"{"Id":"d1f0a7e5e0004000000000000000000d","Type":"Episode","Name":"E","ParentThumbImageTag":"t",
            "ParentBackdropImageTags":["b"]}"#));
    }

    #[test]
    fn segments_map_to_markers_and_unknown_kinds_are_dropped() {
        let segs: Vec<MediaSegmentDto> = serde_json::from_str(r#"[
            {"Type":"Intro","StartTicks":10000000,"EndTicks":900000000},
            {"Type":"Recap","StartTicks":0,"EndTicks":10000000},
            {"Type":"Commercial","StartTicks":1000000000,"EndTicks":2000000000},
            {"Type":"Outro","StartTicks":30000000000,"EndTicks":31000000000}]"#).unwrap();
        let m = markers(&segs, 3_100_000);
        assert_eq!(m.len(), 3);
        assert_eq!((m[0].kind.as_str(), m[0].start_time_offset, m[0].end_time_offset), ("intro", 1000, 90_000));
        assert_eq!((m[1].kind.as_str(), m[1].end_time_offset), ("recap", 1000));
        assert_eq!((m[2].kind.as_str(), m[2].is_final), ("credits", 1));
    }

    /// intro-skipper's anime shape: the credits, then a next-episode Preview to the end. The
    /// preview is still the end of the episode, so the credits are final (Up Next, Skip finishes).
    #[test]
    fn credits_followed_only_by_a_preview_are_final() {
        const DUR_MS: i64 = 1_440_000;
        let segs = |rest: &str| -> Vec<MediaSegmentDto> {
            serde_json::from_str(&format!(
                r#"[{{"Type":"Outro","StartTicks":12900000000,"EndTicks":13500000000}}{rest}]"#
            ))
            .unwrap()
        };
        let finality = |rest: &str| markers(&segs(rest), DUR_MS).iter().filter(|m| m.kind == "credits").map(|m| m.is_final).collect::<Vec<_>>();
        assert_eq!(finality(r#",{"Type":"Preview","StartTicks":13500000000,"EndTicks":14400000000}"#), [1]);
        assert_eq!(finality(r#",{"Type":"Preview","StartTicks":13510000000,"EndTicks":14400000000}"#), [1],
            "a second's gap between the credits and the preview");
        assert_eq!(finality(""), [0], "a scene after the credits");
        assert_eq!(finality(r#",{"Type":"Preview","StartTicks":13500000000,"EndTicks":13800000000}"#), [0],
            "a scene after the preview");
    }

    // ---- playback-features slice

    fn chapter(secs: i64, name: &str) -> ChapterInfo {
        ChapterInfo { start_position_ticks: secs * 10_000_000, name: Some(name.into()), image_tag: None }
    }
    /// (kind, start s, end s) of each segment.
    fn spans(segs: &[MediaSegmentDto]) -> Vec<(String, i64, i64)> {
        segs.iter().map(|s| (s.kind.clone(), s.start_ticks / 10_000_000, s.end_ticks / 10_000_000)).collect()
    }

    /// Litefin's names, in any case: "intro", "opening" or the word OP; "credit", "ending" or the
    /// word ED; "recap". Intro runs to the next chapter, credits to the end, recap to the next.
    #[test]
    fn chapter_names_mark_intro_credits_and_recap_as_litefin_reads_them() {
        let run = Some(1_500 * 10_000_000);
        let ch = [chapter(0, "Previously: RECAP"), chapter(40, "Opening"), chapter(130, "Part A"), chapter(1_400, "End Credits")];
        assert_eq!(spans(&chapter_segments(&ch, run)),
            [("Recap".into(), 0, 40), ("Intro".into(), 40, 130), ("Outro".into(), 1_400, 1_500)]);
        for name in ["Intro", "INTRODUCTION", "OP", "Ep. 3 - op", "OP 1", "Opening Theme"] {
            assert_eq!(chapter_segments(&[chapter(0, name), chapter(90, "Story")], run)[0].kind, "Intro", "{name}");
        }
        for name in ["Credits", "ending", "ED", "ED 2", "Closing credit roll"] {
            assert_eq!(chapter_segments(&[chapter(0, "Story"), chapter(1_300, name)], run)[0].kind, "Outro", "{name}");
        }
        for name in ["Chapter 1", "OPS", "Opera", "edit", "Pedro", "Topic", "Kapitel 2", "Napisy ko\u{144}cowe", "Czo\u{142}\u{f3}wka"] {
            assert!(chapter_segments(&[chapter(0, name), chapter(90, "Story")], run).is_empty(), "{name}");
        }
        assert_eq!(spans(&chapter_segments(&[chapter(0, "Opening Credits"), chapter(60, "Story")], run)),
            [("Intro".into(), 0, 60)], "an intro name wins over a credits one");
    }

    /// An intro of 3 minutes or more is a story chapter that happens to be named so; a last
    /// chapter gets Litefin's fixed lengths; credits with no runtime end 5 minutes on.
    #[test]
    fn chapter_segments_take_litefins_lengths() {
        assert!(chapter_segments(&[chapter(0, "Intro"), chapter(180, "Story")], None).is_empty());
        assert_eq!(spans(&chapter_segments(&[chapter(0, "Intro"), chapter(179, "Story")], None)), [("Intro".into(), 0, 179)]);
        assert_eq!(spans(&chapter_segments(&[chapter(100, "Story"), chapter(10, "Intro")], None)), [("Intro".into(), 10, 100)],
            "chapters are read in time order");
        assert_eq!(spans(&chapter_segments(&[chapter(0, "Story"), chapter(900, "Intro")], None)), [("Intro".into(), 900, 1_020)]);
        assert_eq!(spans(&chapter_segments(&[chapter(0, "Story"), chapter(900, "Recap")], None)), [("Recap".into(), 900, 960)]);
        assert_eq!(spans(&chapter_segments(&[chapter(1_200, "Credits")], None)), [("Outro".into(), 1_200, 1_500)]);
        assert_eq!(spans(&chapter_segments(&[chapter(0, "Intro"), chapter(3, "OP"), chapter(80, "Story")], None)),
            [("Intro".into(), 0, 80)], "two intro chapters starting within 5 seconds are one intro");
        assert_eq!(chapter_segments(&[chapter(0, "Intro"), chapter(30, "OP part 2"), chapter(80, "Story")], None).len(), 2,
            "two that only touch stay two, as Litefin keeps them");
    }

    /// Under `both` the server's segments stand and a chapter one joins only when the server has
    /// none of its kind; `server` ignores chapters, `chapters` ignores the server.
    #[test]
    fn segment_sources_never_let_a_chapter_override_the_server() {
        use crate::catalog::session::SegmentSource;
        let seg = |kind: &str, s: i64, e: i64| MediaSegmentDto { kind: kind.into(), start_ticks: s * 10_000_000,
            end_ticks: e * 10_000_000, id: "server".into(), ..Default::default() };
        let server = vec![seg("Intro", 42, 125)];
        let chapters = chapter_segments(&[chapter(40, "Opening"), chapter(130, "Story"), chapter(1_400, "Credits")], Some(1_500 * 10_000_000));
        let both = segments_from(SegmentSource::Both, server.clone(), chapters.clone());
        assert_eq!(spans(&both), [("Intro".into(), 42, 125), ("Outro".into(), 1_400, 1_500)],
            "the server's intro stands, the chapter credits join");
        assert_eq!(spans(&segments_from(SegmentSource::Server, server.clone(), chapters.clone())), [("Intro".into(), 42, 125)]);
        assert_eq!(spans(&segments_from(SegmentSource::Chapters, server.clone(), chapters.clone())),
            [("Intro".into(), 40, 130), ("Outro".into(), 1_400, 1_500)]);
        assert_eq!(spans(&segments_from(SegmentSource::Both, vec![seg("Intro", 300, 380)], chapters.clone())),
            [("Intro".into(), 300, 380), ("Outro".into(), 1_400, 1_500)], "no second intro elsewhere: the server has one");
        assert_eq!(segments_from(SegmentSource::Both, Vec::new(), chapters.clone()).len(), 2, "no server segments: the chapters'");
        // The player reads them as it reads the server's: the Skip pill's intro, the final credits.
        let m = markers(&segments_from(SegmentSource::Both, Vec::new(), chapters), 1_500_000);
        assert_eq!(m.iter().map(|m| (m.kind.as_str(), m.is_final)).collect::<Vec<_>>(), [("intro", 0), ("credits", 1)]);
    }

    /// Chapter names mark segments of an episode only, as Litefin's skip-intro plugin reads them:
    /// a film or other video reads the server's segments whatever the source says.
    #[test]
    fn chapter_segments_are_an_episodes_only() {
        use crate::catalog::session::SegmentSource;
        for source in SegmentSource::LADDER {
            assert_eq!(segment_source_for("Episode", source), source);
            assert_eq!(segment_source_for("Movie", source), SegmentSource::Server, "{source:?}");
            assert_eq!(segment_source_for("Video", source), SegmentSource::Server, "{source:?}");
        }
    }

    #[test]
    fn a_series_counts_episodes_for_the_watched_badge() {
        let s: BaseItemDto = serde_json::from_str(r#"{"Id":"ddddddddddddd000000000000000000e","Type":"Series","Name":"S",
            "ChildCount":2,"RecursiveItemCount":20,"UserData":{"UnplayedItemCount":5,"Played":false}}"#).unwrap();
        let m = item(&s, 0);
        assert_eq!(m.kind, "show");
        assert!(m.key.ends_with("/children"));
        assert_eq!((m.child_count, m.leaf_count, m.viewed_leaf_count), (2, 20, 15));
    }

    /// The detail page's facts beyond Plex's shape: every studio, the original title, when the
    /// item was added and the viewer's favourite mark.
    #[test]
    fn an_item_carries_its_studios_original_title_added_date_and_favourite() {
        let f: BaseItemDto = serde_json::from_str(r#"{"Id":"36edf81507b5c8eda566778b2a316c29","Type":"Movie","Name":"Amélie",
            "OriginalTitle":"Le Fabuleux Destin d'Amélie Poulain","DateCreated":"2025-11-20T08:30:00.0000000Z",
            "Studios":[{"Name":"Claudie Ossard"},{"Name":"UGC"}],"UserData":{"IsFavorite":true}}"#).unwrap();
        let m = item(&f, 0);
        assert_eq!(m.studios, ["Claudie Ossard", "UGC"]);
        assert_eq!(m.studio, "Claudie Ossard");
        assert_eq!(m.original_title, "Le Fabuleux Destin d'Amélie Poulain");
        assert_eq!(m.added_at, iso_to_unix("2025-11-20T08:30:00Z"));
        assert!(m.favorite);
        let plain: BaseItemDto = serde_json::from_str(r#"{"Id":"36edf81507b5c8eda566778b2a316c29","Type":"Movie","Name":"F"}"#).unwrap();
        let m = item(&plain, 0);
        assert!(m.studios.is_empty() && m.original_title.is_empty() && m.added_at == 0 && !m.favorite);
    }

    #[test]
    fn only_browsable_views_become_sections() {
        let v = |t: &str| BaseItemDto { id: "eeeeeeeeeeeee000000000000000000f".into(), name: "L".into(),
            collection_type: Some(t.into()), ..Default::default() };
        assert_eq!(section(&v("movies")).unwrap().kind, "movie");
        assert_eq!(section(&v("tvshows")).unwrap().kind, "show");
        assert!(section(&v("music")).is_none());
        assert!(section(&v("boxsets")).is_none());
    }

    /// Issue #35: a "Mixed Movies and Shows" library is a `CollectionFolder` with no
    /// `CollectionType`, and it was dropped from the library list.
    #[test]
    fn a_mixed_library_is_listed_and_other_untyped_views_are_not() {
        let view = |kind: &str| BaseItemDto { id: "eeeeeeeeeeeee000000000000000000f".into(), name: "Mixed".into(),
            kind: kind.into(), collection_type: None, ..Default::default() };
        let mixed = section(&view("CollectionFolder")).expect("a mixed library is browsable");
        assert_eq!(mixed.kind, "movie");
        assert_eq!(mixed.title, "Mixed");
        assert!(section(&view("UserView")).is_none(), "an untyped view that is not a library stays out");
    }

    /// Mixed, Home Videos and Music Videos libraries list under the movie kind but hold more than
    /// films, so they are marked assorted (their TYPE menu reads "All").
    #[test]
    fn libraries_that_are_not_only_films_or_shows_are_assorted() {
        let typed = |t: Option<&str>| BaseItemDto { id: "eeeeeeeeeeeee000000000000000000f".into(),
            kind: "CollectionFolder".into(), collection_type: t.map(Into::into), ..Default::default() };
        for (t, assorted) in [(Some("movies"), false), (Some("tvshows"), false), (Some("homevideos"), true),
            (Some("musicvideos"), true), (None, true)] {
            assert_eq!(section(&typed(t)).unwrap().assorted, assorted, "{t:?}");
        }
    }

    #[test]
    fn a_listing_asks_for_what_the_library_holds() {
        let view = |kind: &str, t: Option<&str>| BaseItemDto { kind: kind.into(),
            collection_type: t.map(Into::into), ..Default::default() };
        let lists = |v: &BaseItemDto| listing_item_types(None, Some(v));
        assert_eq!(lists(&view("CollectionFolder", Some("movies"))), "Movie");
        assert_eq!(lists(&view("CollectionFolder", Some("tvshows"))), "Series");
        assert_eq!(lists(&view("CollectionFolder", Some("homevideos"))), "Video");
        assert_eq!(lists(&view("CollectionFolder", Some("musicvideos"))), "MusicVideo");
        assert_eq!(lists(&view("CollectionFolder", None)), "Movie,Series,Video");
        assert_eq!(listing_item_types(None, None), "Movie", "an unread view is not a mixed library");
        assert_eq!(listing_item_types(Some("Episode"), Some(&view("CollectionFolder", None))), "Episode",
            "an explicit type filter wins");
    }

    /// Issue #38: Home Videos and Music Videos hold `Video` / `MusicVideo` items, which must open
    /// and play like a film; an extra (a trailer, a featurette) stays a clip.
    #[test]
    fn plain_videos_and_music_videos_open_as_films_and_extras_stay_clips() {
        let it = |kind: &str, extra: Option<&str>| BaseItemDto { id: "c".repeat(32), name: "V".into(),
            kind: kind.into(), extra_type: extra.map(Into::into), ..Default::default() };
        assert_eq!(item(&it("Video", None), 0).kind, "movie");
        assert_eq!(item(&it("MusicVideo", None), 0).kind, "movie");
        assert_eq!(item(&it("Video", Some("Featurette")), 0).kind, "clip");
        assert_eq!(item(&it("Trailer", None), 0).kind, "clip");
    }

    /// A box set's `DisplayOrder` is the order the collection page names over its grid (release,
    /// title, or its owner's own); a box set without one states none.
    #[test]
    fn a_box_set_states_its_member_order() {
        for (order, sort) in [("PremiereDate", Some(0)), ("SortName", Some(1)), ("Default", Some(2)), ("Other", None)] {
            let it: BaseItemDto = serde_json::from_str(&format!(
                r#"{{"Id":"eeeeeeeeeeeee000000000000000000f","Name":"Trilogy","Type":"BoxSet","DisplayOrder":"{order}"}}"#)).unwrap();
            assert_eq!(item(&it, 0).collection_sort, sort, "{order}");
        }
        let none = BaseItemDto { id: "e".repeat(32), kind: "BoxSet".into(), ..Default::default() };
        assert_eq!(item(&none, 0).collection_sort, None);
    }

    #[test]
    fn iso_dates_and_the_never_sentinel() {
        assert_eq!(iso_to_unix("1970-01-02T00:00:00Z"), 0, "pre-1971 is the sentinel range");
        assert_eq!(iso_to_unix("0001-01-01T00:00:00.0000000Z"), 0);
        assert_eq!(iso_to_unix("2000-03-01T00:00:00Z"), 951_868_800);
        assert_eq!(iso_to_unix("garbage"), 0);
    }
}
