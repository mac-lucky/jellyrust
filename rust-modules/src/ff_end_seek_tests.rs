//! A demuxer seek to exactly the end of a part whose size is known.
//!
//! Field report (LG C1, two films from Jellyfin over https): an MP4 whose `moov` sits after its
//! `mdat` stopped within a second of Play, every time. Such a file with chapters makes libavformat
//! seek there: `mov_read_chapters` notes the position the header ended at, which is the end of the
//! file, reads the chapter titles at the head of `mdat` and goes back. A server answers that Range
//! with a correct 416. libavformat ignores the refusal and reads on from its buffer, over a source
//! the refused seek had detached, so the first read past the buffer failed the film.
//!
//! All but the first test drive `read_cb` / `seek_cb` alone and run in `make check`. The first
//! demuxes through the FFmpeg the app ships and is `#[ignore]`d outside `make check-ffmpeg`.
use super::late_audio_tests::{tool_present, Scratch};
use super::*;
use std::sync::atomic::AtomicUsize;

/// The start of every `Range` a [`range_server`] was asked for, in order (`None`: no `Range`).
type Asked = std::sync::Arc<std::sync::Mutex<Vec<Option<usize>>>>;

/// A loopback server over `body` that answers a `Range` as Jellyfin does: 206 from the byte asked
/// for, 416 for one that starts at or past the end. One request per connection.
fn range_server(body: Vec<u8>) -> (u16, Asked) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind loopback");
    let port = listener.local_addr().unwrap().port();
    let asked = Asked::default();
    let (body, log) = (std::sync::Arc::new(body), asked.clone());
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { return };
            let (body, log) = (body.clone(), log.clone());
            std::thread::spawn(move || {
                let (mut raw, mut chunk) = (Vec::new(), [0u8; 2048]);
                while !raw.windows(4).any(|w| w == b"\r\n\r\n") {
                    match stream.read(&mut chunk) {
                        Ok(0) | Err(_) => return,
                        Ok(n) => raw.extend_from_slice(&chunk[..n]),
                    }
                }
                let head = String::from_utf8_lossy(&raw).to_ascii_lowercase();
                let start = head
                    .lines()
                    .find_map(|l| l.strip_prefix("range: bytes=")?.split('-').next()?.trim().parse::<usize>().ok());
                log.lock().unwrap().push(start);
                let (n, at) = (body.len(), start.unwrap_or(0));
                let (status, range) = match start {
                    None => ("200 OK", String::new()),
                    Some(_) if at >= n => ("416 Range Not Satisfiable", format!("Content-Range: bytes */{n}\r\n")),
                    Some(_) => ("206 Partial Content", format!("Content-Range: bytes {at}-{}/{n}\r\n", n - 1)),
                };
                let rest = &body[at.min(n)..];
                let head = format!("HTTP/1.1 {status}\r\n{range}Content-Length: {}\r\nConnection: close\r\n\r\n", rest.len());
                let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(rest));
            });
        }
    });
    (port, asked)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Over {
    Socket,
    Curl,
}

/// The transports this host can drive, with the crate-wide lock held.
fn transports() -> (nj_base::testlock::Serial, Vec<Over>) {
    let serial = nj_base::testlock::serial();
    let curl = nj_net::net::global_init() && crate::curlio::available();
    (serial, if curl { vec![Over::Curl, Over::Socket] } else { vec![Over::Socket] })
}

/// A part of `size` bytes (-1: no length) opened at byte 0 `over` a transport, as `ff::demux` does.
fn with_part<R>(over: Over, port: u16, size: i64, f: impl FnOnce(&mut AvioState) -> R) -> R {
    let mut hs = nj_net::stream::http_stream_boxed();
    let mut aq = crate::aq::aq_new(1 << 20);
    let path = "/Videos/a/stream.mov?static=true";
    let src = match over {
        Over::Socket => Src::Socket {
            hs: &mut *hs,
            host: CString::new("127.0.0.1").unwrap(),
            port: c_int::from(port),
            path: CString::new(path).unwrap(),
        },
        Over::Curl => Src::Curl(
            crate::curlio::CurlSource::open(&format!("http://127.0.0.1:{port}{path}"), 0).expect("open"),
        ),
    };
    let mut state = AvioState {
        src,
        aq: &mut *aq,
        off: 0,
        size,
        io_failed: false,
        body_active_us: 0,
        body_bytes: 0,
        first_byte_at: None,
        reserve_deadline: ReserveDeadlineState::new(None, false),
        transport_watchdog: None,
        acquisition: None,
        bounce: Vec::new(),
        bounce_pos: 0,
        heal: HealBudget::default(),
    };
    if over == Over::Socket {
        assert_eq!(seek(&mut state, 0), 0, "the first open");
    }
    let out = f(&mut state);
    drop(state);
    nj_net::stream::http_close(&mut *hs);
    crate::aq::aq_destroy(&mut *aq);
    out
}

fn seek(s: &mut AvioState, to: i64) -> i64 {
    seek_cb(s as *mut AvioState as *mut c_void, to, SEEK_SET)
}

/// Seeks to the end of the part libavformat made: the shape the first test is about.
static END_SEEKS: AtomicUsize = AtomicUsize::new(0);

extern "C" fn counting_seek_cb(op: *mut c_void, offset: i64, whence: c_int) -> i64 {
    if whence == SEEK_SET && offset == unsafe { (*(op as *const AvioState)).size } {
        END_SEEKS.fetch_add(1, Ordering::Relaxed);
    }
    seek_cb(op, offset, whence)
}

/// Demux the whole part the way `ff::demux` does: how many packets it held, and whether the end of
/// it was a transport failure.
fn demux_all(state: &mut AvioState) -> (usize, bool) {
    SHARED.demux_io_failed.store(false, Ordering::Relaxed);
    let mut packets = 0;
    unsafe {
        let buf = av_malloc(65536) as *mut u8;
        let op = state as *mut AvioState as *mut c_void;
        let avio = avio_alloc_context(buf, 65536, 0, op, Some(read_cb), None, Some(counting_seek_cb));
        let mut fmt = avformat_alloc_context();
        assert!(!buf.is_null() && !avio.is_null() && !fmt.is_null());
        (*fmt).pb = avio;
        let opened = avformat_open_input(&mut fmt, std::ptr::null(), std::ptr::null_mut(), std::ptr::null_mut());
        assert!(opened >= 0, "open_input: {opened}");
        assert!(avformat_find_stream_info(fmt, std::ptr::null_mut()) >= 0);
        let mut pkt = av_packet_alloc();
        while !frame_read_failed(state, av_read_frame(fmt, pkt)) {
            packets += 1;
            av_packet_unref(pkt);
        }
        av_packet_free(&mut pkt);
        avformat_close_input(&mut fmt);
        free_avio(avio);
    }
    (packets, SHARED.demux_io_failed.swap(false, Ordering::Relaxed))
}

/// The types of an MP4's top-level boxes, in file order.
fn top_level_boxes(file: &[u8]) -> Vec<String> {
    let (mut at, mut kinds) = (0, Vec::new());
    while let Some(head) = file.get(at..at + 8) {
        kinds.push(String::from_utf8_lossy(&head[4..]).into_owned());
        at += u32::from_be_bytes(head[..4].try_into().unwrap()).max(8) as usize;
    }
    kinds
}

/// Two seconds of H.264 noise and AC-3 with two chapters, `moov` last as ffmpeg writes it, and the
/// same media remuxed with `moov` first. Noise at 1 Mbit/s puts far more media past the chapter
/// titles than one AVIO buffer holds.
fn generate(dir: &std::path::Path) -> (Vec<u8>, Vec<u8>) {
    let ffmpeg = |args: &[&str]| {
        let status = std::process::Command::new("ffmpeg")
            .current_dir(dir)
            .args(["-nostdin", "-v", "error", "-y"])
            .args(args)
            .status()
            .expect("run ffmpeg");
        assert!(status.success(), "ffmpeg could not write the fixture");
    };
    let chapter = |from: u32, title: &str| format!("[CHAPTER]\nTIMEBASE=1/1\nSTART={from}\nEND={}\ntitle={title}\n", from + 1);
    std::fs::write(dir.join("chapters.txt"), format!(";FFMETADATA1\n{}{}", chapter(0, "One"), chapter(1, "Two"))).unwrap();
    ffmpeg(&[
        "-f", "lavfi", "-i", "color=c=gray:s=320x180:r=25:d=2,noise=alls=100:allf=t+u",
        "-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000:duration=2",
        "-i", "chapters.txt", "-map", "0:v", "-map", "1:a", "-map_chapters", "2",
        "-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-g", "25",
        "-b:v", "1M", "-maxrate", "1M", "-bufsize", "1M", "-c:a", "ac3", "-b:a", "192k", "moov_last.mp4",
    ]);
    ffmpeg(&["-i", "moov_last.mp4", "-map", "0:v", "-map", "0:a", "-c", "copy", "-movflags", "+faststart", "moov_first.mp4"]);
    let read = |name: &str| std::fs::read(dir.join(name)).expect("read the fixture");
    (read("moov_last.mp4"), read("moov_first.mp4"))
}

/// The reported film: every packet of it, to a clean end, as many as the faststart copy holds.
#[test]
#[ignore = "requires the bundled host FFmpeg; run make check-ffmpeg"]
fn an_mp4_with_its_moov_last_demuxes_to_a_clean_end() {
    let (_serial, transports) = transports();
    if !tool_present("ffmpeg") {
        assert!(std::env::var_os("CI").is_none(), "ffmpeg is missing under CI");
        eprintln!("SKIP: the ffmpeg command line tool is not installed");
        return;
    }
    super::image_subtitle_tests::bind_host_ffmpeg();
    let scratch = Scratch::new("end-seek");
    let (moov_last, moov_first) = generate(&scratch.0);
    assert_eq!(top_level_boxes(&moov_last), ["ftyp", "free", "mdat", "moov"]);
    assert_eq!(top_level_boxes(&moov_first), ["ftyp", "moov", "free", "mdat"]);
    for over in transports {
        let demux = |file: &[u8]| {
            let (port, asked) = range_server(file.to_vec());
            END_SEEKS.store(0, Ordering::Relaxed);
            let (packets, failed) = with_part(over, port, file.len() as i64, demux_all);
            let asked = asked.lock().unwrap().clone();
            (packets, failed, END_SEEKS.load(Ordering::Relaxed), asked)
        };
        let (want, failed, _, _) = demux(&moov_first);
        assert!(want > 100 && !failed, "{over:?}: the faststart copy: {want} packets, failed={failed}");
        let (packets, failed, end_seeks, asked) = demux(&moov_last);
        assert_eq!((packets, failed), (want, false), "{over:?}: packets, transport failure; asked {asked:?}");
        assert!(end_seeks > 0, "{over:?}: the fixture must make libavformat seek to the end");
        assert!(asked.iter().flatten().all(|at| *at < moov_last.len()), "{over:?}: {asked:?}");
    }
}

/// One `read_cb`: the bytes delivered, or the terminal answer.
fn read(s: &mut AvioState) -> Result<Vec<u8>, c_int> {
    let mut dst = vec![0u8; 32 * 1024];
    let n = read_cb(s as *mut AvioState as *mut c_void, dst.as_mut_ptr(), dst.len() as c_int);
    if n <= 0 {
        return Err(n);
    }
    dst.truncate(n as usize);
    Ok(dst)
}

fn read_to_end(s: &mut AvioState) -> (Vec<u8>, c_int) {
    let mut got = Vec::new();
    loop {
        match read(s) {
            Ok(bytes) => got.extend_from_slice(&bytes),
            Err(end) => return (got, end),
        }
    }
}

/// Larger than the bounce buffer, a curl transfer step and the socket's header read together, so a
/// part opened at its head always has more of the body on the way.
fn part() -> Vec<u8> {
    (0..2_000_000usize).map(|i| (i * 7 + i / 251) as u8).collect()
}

fn an_end_seek_and_back(over: Over) {
    let body = part();
    let end = body.len() as i64;
    let (port, asked) = range_server(body.clone());
    with_part(over, port, end, |s| {
        let opened = asked.lock().unwrap().len();
        assert_eq!(seek(s, end), end, "{over:?}");
        assert_eq!((read(s), read(s)), (Err(AVERROR_EOF), Err(AVERROR_EOF)), "{over:?}: a clean end, and it stays one");
        assert!(!s.io_failed, "{over:?}");
        assert_eq!(asked.lock().unwrap().len(), opened, "{over:?}: the end seek asked the server");
        let back = 1_900_000;
        assert_eq!(seek(s, back), back, "{over:?}");
        let (got, terminal) = read_to_end(s);
        assert!(got == body[back as usize..] && terminal == AVERROR_EOF, "{over:?}: {} bytes, {terminal}", got.len());
        assert_eq!(asked.lock().unwrap()[opened..], [Some(back as usize)], "{over:?}");
    });
}

#[test]
fn an_end_seek_over_curl_asks_nothing_and_a_seek_back_reads_on() {
    let (_serial, transports) = transports();
    if transports.contains(&Over::Curl) {
        an_end_seek_and_back(Over::Curl);
    }
}

#[test]
fn an_end_seek_over_the_socket_asks_nothing_and_a_seek_back_reads_on() {
    let (_serial, _) = transports();
    an_end_seek_and_back(Over::Socket);
}

/// The end of the file is known without the transport, so reaching it says nothing about one that
/// died: a film cut in the middle must not read as finished. Only a seek that lands clears it.
#[test]
fn an_end_seek_after_a_transport_failure_still_ends_as_one() {
    let (_serial, transports) = transports();
    let body = part();
    let end = body.len() as i64;
    let (port, _) = range_server(body.clone());
    for over in transports {
        with_part(over, port, end, |s| {
            s.io_failed = true;
            seek(s, end);
            let terminal = read(s).expect_err("nothing is past the end");
            assert_eq!(terminal, AVERROR_IO, "{over:?}");
            SHARED.demux_io_failed.store(false, Ordering::Relaxed);
            assert!(frame_read_failed(s, terminal), "{over:?}");
            assert!(SHARED.demux_io_failed.swap(false, Ordering::Relaxed), "{over:?}: the pump must see the failure");
            assert_eq!(seek(s, 0), 0, "{over:?}");
            assert_eq!(read(s).as_deref().map(|got| got[0]), Ok(body[0]), "{over:?}: a seek that lands recovers");
        });
        // The drain leaves a transfer that failed under curl for the next read to report.
        with_part(over, port, end, |s| {
            let Src::Curl(cs) = &mut s.src else { return };
            cs.fail_body_for_test(56);
            seek(s, end);
            assert_eq!(read(s), Err(AVERROR_IO), "a failed transfer did not end");
            assert!(s.io_failed);
        });
    }
}

#[test]
fn an_end_seek_during_teardown_fails_and_asks_nothing() {
    let (_serial, transports) = transports();
    let body = part();
    let end = body.len() as i64;
    let (port, asked) = range_server(body);
    for over in transports {
        with_part(over, port, end, |s| {
            let opened = asked.lock().unwrap().len();
            crate::aq::aq_abort(s.aq);
            assert_eq!(seek(s, end), -1, "{over:?}");
            assert_eq!(seek_cb(s as *mut AvioState as *mut c_void, 0, AVSEEK_SIZE), end, "{over:?}: a size query is not I/O");
            assert_eq!(asked.lock().unwrap().len(), opened, "{over:?}");
        });
    }
}

/// What the drain already took, what the transfer holds and what is still on the wire all belong to
/// the position the demuxer left.
#[test]
fn an_end_seek_drops_the_bytes_of_the_old_position() {
    let (_serial, transports) = transports();
    let body = part();
    let end = body.len() as i64;
    let (port, _) = range_server(body);
    for over in transports {
        for drained in [false, true] {
            with_part(over, port, end, |s| {
                assert!(read(s).is_ok(), "{over:?}: the head of the part");
                let began = std::time::Instant::now();
                while drained && !s.bounce_remaining() {
                    s.drain_wire();
                    assert!(began.elapsed() < std::time::Duration::from_secs(5), "{over:?}: nothing drained");
                }
                assert_eq!(seek(s, end), end, "{over:?}");
                // Long enough for the server to have written more of the old position.
                std::thread::sleep(std::time::Duration::from_millis(20));
                assert!(!s.drain_wire() && !s.bounce_remaining(), "{over:?}: drained past the end");
                assert_eq!(read(s), Err(AVERROR_EOF), "{over:?}: drained before={drained}");
            });
        }
    }
}

/// A transcode has no length, so no position is known to be its end; and past a known end is not
/// the end. Both stay the server's to answer, and a refusal still costs only that seek.
#[test]
fn only_the_known_end_is_answered_without_the_server() {
    let (_serial, transports) = transports();
    let body = part();
    let end = body.len() as i64;
    let (port, asked) = range_server(body);
    for over in transports {
        for (size, to) in [(-1, end), (end, end + 1)] {
            with_part(over, port, size, |s| {
                assert_eq!(seek(s, to), -1, "{over:?}: size {size}");
                assert_eq!(asked.lock().unwrap().last(), Some(&Some(to as usize)), "{over:?}: size {size}");
                assert_eq!(seek(s, end - 1), end - 1, "{over:?}: size {size}");
                assert_eq!(read(s).map(|got| got.len()), Ok(1), "{over:?}: size {size}");
            });
        }
    }
}

/// A server that ignored a Range leaves the source refused for good; the end is no way around it.
#[test]
fn an_end_seek_does_not_revive_a_source_whose_server_ignored_a_range() {
    let (_serial, transports) = transports();
    if !transports.contains(&Over::Curl) {
        return;
    }
    super::test_support::with_counting_listener(|port, _, _| {
        with_part(Over::Curl, port, 8, |s| {
            assert_eq!(seek(s, 4), -1, "a 200 for a Range");
            assert!(SHARED.demux_range_ignored.swap(false, Ordering::Relaxed));
            assert_eq!(seek(s, 8), -1);
            assert_eq!(read(s), Err(AVERROR_IO));
        });
        SHARED.demux_range_ignored.store(false, Ordering::Relaxed);
    });
}
