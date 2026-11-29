//! playback-tech slice: fMP4 HLS through the demuxer. An fMP4 segment is read after its map's
//! initialization section, which is fetched once per map, after that map's first segment's body,
//! and is not the segment's body.
//!
//! The first two drive the prefixed AVIO callback and the section cache alone and run in `make
//! check`. The last demuxes a real fMP4 segment (`tests/fixtures/fmp4-hls`: 64x36 H.264 and AAC,
//! 1 s, written by ffmpeg's hls muxer) through the FFmpeg the app ships, so like
//! `ff_image_subtitle_tests` it needs the host build of that FFmpeg and is `#[ignore]`d outside
//! `make check-ffmpeg`.
use super::*;

/// The callback hands out the initialization section first, in whatever pieces libavformat asks
/// for, then reads the body; the section reaches neither the body's offset nor its byte count.
#[test]
fn the_prefixed_avio_reads_the_section_before_the_body_and_counts_only_the_body() {
    let mut aq = crate::aq::aq_new(1 << 20);
    let (reserve_deadline, _runtime) = SegmentAcquisition::for_test(None, false, false).begin(&mut *aq);
    let mut body = AvioState {
        src: Src::Idle,
        aq: &mut *aq,
        off: 0,
        size: -1,
        io_failed: false,
        body_active_us: 0,
        body_bytes: 0,
        first_byte_at: None,
        reserve_deadline,
        transport_watchdog: None,
        acquisition: None,
        bounce: Vec::new(),
        bounce_pos: 0,
        heal: HealBudget::default(),
    };
    let init: std::sync::Arc<[u8]> = (0u8..10).collect::<Vec<u8>>().into();
    let mut dst = [0u8; 8];
    let mut read = |prefixed: &mut InitPrefixed, n: c_int| {
        let got = init_prefixed_read_cb(prefixed as *mut InitPrefixed as *mut c_void, dst.as_mut_ptr(), n);
        (got, dst[..got.max(0) as usize].to_vec())
    };
    let mut prefixed = InitPrefixed { init: init.clone(), drained: Vec::new(), pos: 0, body: &mut body };
    assert_eq!(read(&mut prefixed, 4), (4, vec![0, 1, 2, 3]));
    assert_eq!(read(&mut prefixed, 4), (4, vec![4, 5, 6, 7]));
    assert_eq!(read(&mut prefixed, 4), (2, vec![8, 9]), "the section's tail, not padded with body bytes");
    assert_eq!(read(&mut prefixed, 4).0, AVERROR_EOF, "then the body, here an idle source's end");
    // A body read ahead of its section follows the section, then the source's end.
    let mut ahead = InitPrefixed { init, drained: vec![20, 21, 22], pos: 0, body: &mut body };
    assert_eq!(read(&mut ahead, 8), (8, (0u8..8).collect::<Vec<u8>>()));
    assert_eq!(read(&mut ahead, 8), (2, vec![8, 9]), "the section's tail alone");
    assert_eq!(read(&mut ahead, 8), (3, vec![20, 21, 22]), "then the body read ahead of it");
    assert_eq!(read(&mut ahead, 8).0, AVERROR_EOF);
    assert_eq!((body.off, body.body_bytes), (0, 0), "neither is counted here");
    crate::aq::aq_abort(&mut *aq);
    let mut fresh = InitPrefixed { init: std::sync::Arc::from(vec![1u8; 4]), drained: Vec::new(), pos: 0, body: &mut body };
    let got = init_prefixed_read_cb(&mut fresh as *mut InitPrefixed as *mut c_void, dst.as_mut_ptr(), 4);
    assert_eq!(got, AVERROR_EOF, "a torn-down lane reads nothing more");
    crate::aq::aq_destroy(&mut *aq);
}

/// The transport keeps the sections of the active rung and the candidates tried beside it, so a
/// candidate's trial does not cost the active rung's next segment a fresh fetch of its own; past
/// [`HlsNet::INITS`] maps the oldest goes.
#[test]
fn a_candidate_trial_keeps_the_active_rungs_initialization_section() {
    let origin = crate::catalog::Origin::http("192.0.2.10", 8096);
    let map = |rung: u32| crate::hls::Resource::new(origin.clone(), format!("/videos/item/hls{rung}/main/-1.mp4")).unwrap();
    let mut net = HlsNet { hs: std::ptr::null_mut(), curl: None, init: Vec::new() };
    let section = |b: u8| -> std::sync::Arc<[u8]> { std::sync::Arc::from(vec![b; 3]) };
    net.keep_init(&map(1), section(1));
    net.keep_init(&map(2), section(2));
    assert_eq!(net.held_init(&map(1)).as_deref(), Some(&[1u8; 3][..]), "the active rung's, after a trial's");
    assert_eq!(net.held_init(&map(2)).as_deref(), Some(&[2u8; 3][..]));
    for rung in 3..=HlsNet::INITS as u32 + 1 {
        net.keep_init(&map(rung), section(rung as u8));
    }
    assert_eq!(net.init.len(), HlsNet::INITS);
    assert!(net.held_init(&map(1)).is_none(), "the oldest goes");
    assert!(net.held_init(&map(2)).is_some() && net.held_init(&map(HlsNet::INITS as u32 + 1)).is_some());
}

fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/fmp4-hls").join(name))
        .expect("the committed fMP4 fixture")
}

/// A loopback HTTP/1.1 server answering `files` by path (keep-alive, `Content-Length`), and the
/// path of every request it read.
fn serve(files: Vec<(&'static str, Vec<u8>)>) -> (u16, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    serve_framed(files, false)
}

/// [`serve`], each body sent `chunked` (no declared length) when asked.
fn serve_framed(files: Vec<(&'static str, Vec<u8>)>, chunked: bool) -> (u16, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let port = listener.local_addr().unwrap().port();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let (files, log) = (files.clone(), log.clone());
            std::thread::spawn(move || {
                let mut pending = Vec::new();
                let mut chunk = [0u8; 4096];
                loop {
                    let end = loop {
                        if let Some(at) = pending.windows(4).position(|w| w == b"\r\n\r\n") {
                            break at + 4;
                        }
                        match stream.read(&mut chunk) {
                            Ok(0) | Err(_) => return,
                            Ok(n) => pending.extend_from_slice(&chunk[..n]),
                        }
                    };
                    let head = String::from_utf8_lossy(&pending[..end]).to_string();
                    pending.drain(..end);
                    let target = head.split_whitespace().nth(1).unwrap_or("");
                    let path = target.split('?').next().unwrap_or("").to_string();
                    log.lock().unwrap().push(path.clone());
                    let reply = match files.iter().find(|(p, _)| *p == path) {
                        Some((_, body)) if chunked => {
                            let mut r = b"HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nTransfer-Encoding: chunked\r\n\r\n".to_vec();
                            for piece in body.chunks(64 * 1024) {
                                r.extend_from_slice(format!("{:x}\r\n", piece.len()).as_bytes());
                                r.extend_from_slice(piece);
                                r.extend_from_slice(b"\r\n");
                            }
                            r.extend_from_slice(b"0\r\n\r\n");
                            r
                        }
                        Some((_, body)) => {
                            let mut r = format!("HTTP/1.1 200 OK\r\nContent-Type: video/mp4\r\nContent-Length: {}\r\n\r\n", body.len())
                                .into_bytes();
                            r.extend_from_slice(body);
                            r
                        }
                        None => b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec(),
                    };
                    if stream.write_all(&reply).is_err() {
                        return;
                    }
                }
            });
        }
    });
    (port, seen)
}

/// The fixture's segment demuxes after its initialization section into what the pipeline is fed:
/// Annex-B H.264 with the parameter sets on its keyframe, ADTS-framed AAC, the segment's own
/// timeline, the segment's bytes alone counted; and the section is fetched once for its map,
/// after the first segment.
#[test]
#[ignore = "requires the bundled host FFmpeg; run make check-ffmpeg"]
fn an_fmp4_segment_demuxes_after_its_initialization_section() {
    let _guard = nj_base::testlock::serial();
    super::image_subtitle_tests::bind_host_ffmpeg();
    let (init, seg) = (fixture("init.mp4"), fixture("0.mp4"));
    let (port, seen) =
        serve(vec![("/videos/item/hls1/main/-1.mp4", init), ("/videos/item/hls1/main/0.mp4", seg.clone())]);
    let origin = crate::catalog::Origin::http("127.0.0.1", i32::from(port));
    let master = crate::hls::Resource::new(origin.clone(), "/videos/item/master.m3u8?ApiKey=k1").unwrap();
    let auth = crate::hls::InheritedAuth::capture(&master).unwrap();
    let playlist = "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-TARGETDURATION:1\n#EXT-X-MEDIA-SEQUENCE:0\n\
        #EXT-X-MAP:URI=\"hls1/main/-1.mp4\"\n#EXTINF:1.000000,\nhls1/main/0.mp4\n#EXT-X-ENDLIST\n";
    let media = crate::hls::parse_media(&crate::hls::Resource::new(origin, "/videos/item/main.m3u8").unwrap(), playlist)
        .expect("the fixture's playlist");
    let segment = media.segments[0].clone();
    let mut hs = nj_net::stream::http_stream_boxed();
    let mut aq = crate::aq::aq_new(1 << 20);
    let mut net = HlsNet { hs: &mut *hs, curl: None, init: Vec::new() };
    let mut demux = |net: &mut HlsNet| {
        let mut clock = crate::hls::SegmentTimeline::default().begin(segment.duration).expect("fixture clock");
        unsafe { hls_demux_segment(&segment, &auth, &mut clock, &mut *aq, net, "aac", SegmentAcquisition::for_test(None, false, false)) }
    };
    let out = match demux(&mut net) {
        Ok(out) => out,
        Err(e) => panic!("the fMP4 segment did not demux: {e:?}"),
    };
    assert_eq!((out.video_width, out.video_height), (64, 36));
    let video: Vec<&HlsAu> = out.aus.iter().filter(|au| au.es == 1).collect();
    let audio: Vec<&HlsAu> = out.aus.iter().filter(|au| au.es == 2).collect();
    assert_eq!(video.len(), 24, "one second at 24 fps");
    assert!(video.iter().all(|au| au.data.starts_with(&[0, 0, 0, 1])), "Annex-B, not length-prefixed");
    assert_eq!(video[0].key, 1, "the segment opens on its IDR");
    assert_eq!(video[0].data[4] & 0x1f, 7, "with the avcC's SPS put in front of it");
    assert_eq!(video[0].pts_ns, 0, "on the segment's own timeline");
    assert!(video.iter().all(|au| (0..1_000_000_000).contains(&au.pts_ns)), "inside its EXTINF");
    assert!(audio.len() >= 40, "about 47 AAC frames a second: {}", audio.len());
    assert!(audio.iter().all(|au| au.data[0] == 0xff && au.data[1] & 0xf6 == 0xf0), "ADTS-framed");
    assert_eq!(out.transfer.bytes, seg.len() as u64, "the segment's bytes alone");
    let again = demux(&mut net).unwrap_or_else(|e| panic!("the second demux: {e:?}"));
    assert_eq!(again.aus.len(), out.aus.len());
    let paths = seen.lock().unwrap().clone();
    let names: Vec<&str> = paths.iter().map(|p| p.rsplit('/').next().unwrap_or("")).collect();
    // Jellyfin writes the section per encode: asked for before the segment it starts an encode at
    // 0:00, which the segment's own request then restarts at its position.
    assert_eq!(names, ["0.mp4", "-1.mp4", "0.mp4"], "the segment first, then its section, once: {paths:?}");
    nj_net::stream::http_close(&mut *hs);
    crate::aq::aq_destroy(&mut *aq);
}

/// followups slice: a map's first segment of `len` bytes, sent with its length declared or chunked,
/// read for a playlist whose section the server does not have: how the segment failed, and the
/// path of every request. Nothing here reaches FFmpeg.
fn first_segment(len: usize, chunked: bool) -> (Option<String>, Vec<String>) {
    let (port, seen) = serve_framed(vec![("/videos/item/hls1/main/0.mp4", vec![0u8; len])], chunked);
    let origin = crate::catalog::Origin::http("127.0.0.1", i32::from(port));
    let master = crate::hls::Resource::new(origin.clone(), "/videos/item/master.m3u8?ApiKey=k1").unwrap();
    let auth = crate::hls::InheritedAuth::capture(&master).unwrap();
    let playlist = "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-TARGETDURATION:2\n#EXT-X-MEDIA-SEQUENCE:0\n\
        #EXT-X-MAP:URI=\"hls1/main/-1.mp4\"\n#EXTINF:2.000000,\nhls1/main/0.mp4\n#EXT-X-ENDLIST\n";
    let media = crate::hls::parse_media(&crate::hls::Resource::new(origin, "/videos/item/main.m3u8").unwrap(), playlist)
        .expect("the playlist");
    let segment = media.segments[0].clone();
    let mut hs = nj_net::stream::http_stream_boxed();
    let mut aq = crate::aq::aq_new(1 << 20);
    let mut net = HlsNet { hs: &mut *hs, curl: None, init: Vec::new() };
    let mut clock = crate::hls::SegmentTimeline::default().begin(segment.duration).expect("a clock");
    let out = unsafe {
        hls_demux_segment(&segment, &auth, &mut clock, &mut *aq, &mut net, "aac", SegmentAcquisition::for_test(None, false, false))
    };
    let failure = out.err().map(|e| format!("{e:?}"));
    let paths = seen.lock().unwrap().clone();
    nj_net::stream::http_close(&mut *hs);
    crate::aq::aq_destroy(&mut *aq);
    (failure, paths)
}

/// followups slice: a map's first segment is held whole until its section lands, so one whose body
/// is past [`FIRST_SEGMENT_MAX_BYTES`] fails as a segment does, before the section is asked for,
/// rather than being buffered on a set with little memory to spare.
#[test]
fn a_first_segment_past_the_cap_fails_before_its_section_is_asked_for() {
    let _guard = nj_base::testlock::serial();
    let (failure, paths) = first_segment(FIRST_SEGMENT_MAX_BYTES + 1, false);
    assert_eq!(failure, Some(format!("{:?}", HlsExit::Failed(FIRST_SEGMENT_CAP))));
    assert_eq!(paths, ["/videos/item/hls1/main/0.mp4"], "its section was never asked for");
}

/// followups slice: a first segment of no declared length (chunked, or through a proxy) is held to
/// the same cap as it streams in: one of exactly the cap is read whole and its section asked for,
/// one a byte past it fails there, its section never asked for.
#[test]
fn a_first_segment_of_no_declared_length_is_capped_as_it_streams() {
    let _guard = nj_base::testlock::serial();
    let capped = Some(format!("{:?}", HlsExit::Failed(FIRST_SEGMENT_CAP)));
    let (failure, paths) = first_segment(FIRST_SEGMENT_MAX_BYTES, true);
    assert!(failure.is_some() && failure != capped, "at the cap the body is held; the missing section fails it: {failure:?}");
    assert_eq!(paths, ["/videos/item/hls1/main/0.mp4", "/videos/item/hls1/main/-1.mp4"], "its section was asked for");
    let (failure, paths) = first_segment(FIRST_SEGMENT_MAX_BYTES + 1, true);
    assert_eq!(failure, capped);
    assert_eq!(paths, ["/videos/item/hls1/main/0.mp4"], "its section was never asked for");
}
