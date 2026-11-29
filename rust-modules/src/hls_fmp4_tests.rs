//! playback-tech slice: the fMP4 HLS shape Jellyfin serves for `SegmentContainer=mp4` (one
//! `#EXT-X-MAP` initialization section ahead of `.mp4` segments; synthetic ids) and the forms the
//! strict parser still refuses around it.
use super::*;

fn source(path: &str) -> Resource {
    Resource::new(Origin::http("192.0.2.10", 8096), path).unwrap()
}

const HEAD: &str = "#EXTM3U\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-VERSION:7\n#EXT-X-TARGETDURATION:3\n#EXT-X-MEDIA-SEQUENCE:0\n";

fn fmp4_text(map: &str, ext: &str) -> String {
    let mut text = format!("{HEAD}{map}\n");
    for n in 0..3 {
        text.push_str(&format!("#EXTINF:2.002000, nodesc\nhls1/main/{n}.{ext}?PlaySessionId=ps&ApiKey=k1\n"));
    }
    text.push_str("#EXT-X-ENDLIST\n");
    text
}

const JELLYFIN_MAP: &str = "#EXT-X-MAP:URI=\"hls1/main/-1.mp4?PlaySessionId=ps&ApiKey=k1\"";

fn base() -> Resource {
    source("/videos/0000-item/main.m3u8?PlaySessionId=ps&ApiKey=k1")
}

/// Jellyfin's fMP4 playlist parses whole: its map resolves beside the playlist on the same origin,
/// and every segment carries it.
#[test]
fn a_jellyfin_fmp4_playlist_carries_its_map_on_every_segment() {
    let media = parse_media(&base(), &fmp4_text(JELLYFIN_MAP, "mp4")).unwrap();
    let map = media.segments[0].map.clone().expect("the initialization map");
    assert_eq!(map.path, "/videos/0000-item/hls1/main/-1.mp4?PlaySessionId=ps&ApiKey=k1");
    assert_eq!(map.origin, base().origin);
    assert_eq!(media.segments.len(), 3);
    assert!(media.segments.iter().all(|s| s.map.as_ref() == Some(&map)));
    assert!(media.segments[1].resource.path.starts_with("/videos/0000-item/hls1/main/1.mp4?"));
    let auth = InheritedAuth::capture(&source("/videos/0000-item/master.m3u8?PlaySessionId=ps&ApiKey=k1")).unwrap();
    assert_eq!(auth.request_path(&map).unwrap(), map.path, "the map's credential is the route's");
    // a refresh replays the same map-bearing segments and adds nothing
    let mut tracker = MediaTracker::default();
    assert_eq!(tracker.apply(&media).unwrap().new_segments.len(), 3);
    assert!(tracker.apply(&media).unwrap().new_segments.is_empty());
}

/// `.m4s` is an fMP4 segment too; an MPEG-TS playlist carries no map, as before.
#[test]
fn m4s_segments_parse_and_mpeg_ts_carries_no_map() {
    let media = parse_media(&base(), &fmp4_text("#EXT-X-MAP:URI=\"init.m4s\"", "m4s")).unwrap();
    assert!(media.segments.iter().all(|s| s.map.as_ref().is_some_and(|m| m.path == "/videos/0000-item/init.m4s")));
    let ts = parse_media(&base(), &fmp4_text("", "ts").replacen("\n\n", "\n", 1)).unwrap();
    assert!(ts.segments.iter().all(|s| s.map.is_none()));
}

/// The strict forms around a map: one map, ahead of every segment, quoted, on the playlist's origin,
/// naming an MP4 object, over MP4 segments; and a master still carries none.
#[test]
fn the_map_forms_the_player_cannot_assemble_are_refused() {
    let one_segment = |tags: &str, segment: &str| format!("{HEAD}{tags}#EXTINF:2.0,\n{segment}\n#EXT-X-ENDLIST\n");
    let cases = [
        (one_segment("#EXT-X-MAP:URI=\"init.mp4\"\n#EXTINF:2.0,\n0.mp4\n#EXT-X-MAP:URI=\"next.mp4\"\n", "1.mp4"),
            Error::UnsupportedFeature("fMP4 initialization map change")),
        (one_segment("#EXT-X-MAP:URI=\"init.mp4\"\n#EXT-X-MAP:URI=\"init.mp4\"\n", "0.mp4"),
            Error::Malformed { line: 7, reason: "duplicate initialization map" }),
        (one_segment("#EXT-X-MAP:URI=\"init.mp4\",BYTERANGE=\"720@0\"\n", "0.mp4"), Error::UnsupportedFeature("byte-range segments")),
        (one_segment("#EXT-X-MAP:URI=init.mp4\n", "0.mp4"),
            Error::Malformed { line: 6, reason: "EXT-X-MAP must carry exactly one quoted URI" }),
        (one_segment("#EXT-X-MAP:URI=\"http://198.51.100.7/init.mp4\"\n", "0.mp4"), Error::CrossOrigin),
        (one_segment("#EXT-X-MAP:URI=\"init.ts\"\n", "0.mp4"), Error::SegmentIsNotFmp4),
        (one_segment("#EXT-X-MAP:URI=\"init.mp4\"\n", "0.ts"), Error::UnsupportedFeature("fMP4 initialization map")),
        (one_segment("", "0.mp4"), Error::SegmentIsNotMpegTs),
    ];
    for (text, error) in cases {
        assert_eq!(parse_media(&base(), &text), Err(error.clone()), "{text}");
    }
    let master = "#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXT-X-STREAM-INF:BANDWIDTH=1\nmain.m3u8\n";
    assert_eq!(parse_master(&base(), master), Err(Error::UnsupportedFeature("fMP4 initialization map")));
}
