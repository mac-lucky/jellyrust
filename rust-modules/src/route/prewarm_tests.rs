//! playback-features slice: Instant Playback (`route::prewarm`) and Prefer Direct Play Audio at the
//! resolve. A prewarm is the details page's Play negotiated ahead of the press; Play starts from
//! it only while every input it was asked under still holds, and an unused one is released.

use super::*;
use super::test_support::*;
use crate::route::prewarm::{self as pw, AskKey, Prewarmed};

const STREAMS: &str = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"truehd","Index":1,"Channels":8},{"Type":"Audio","Codec":"ac3","Index":2,"Channels":6}"#;

fn part() -> String {
    format!("/Videos/{JF_GUID}/stream.mkv?static=true&MediaSourceId={JF_GUID}")
}

fn track(index: i64, codec: &str, channels: i64, default: bool) -> crate::metadata::Stream {
    crate::metadata::Stream { id: index + 1, index, lang_code: "eng".into(), codec: codec.into(), channels, default,
        ..Default::default() }
}

/// The loopback item: HEVC with an English TrueHD default and an English AC-3 sibling.
fn item(sid: ServerId) -> crate::metadata::PlayingItem {
    let mut item = fourk_item(sid, vec![track(1, "truehd", 8, true), track(2, "ac3", 6, false)]);
    item.rk = jf_rk();
    item.width = 1920;
    item.height = 1080;
    item
}

fn converted() -> String {
    let url = format!("/videos/{JF_GUID}/stream.mkv?VideoCodec=h264&AudioCodec=ac3&TranscodeReasons=VideoCodecNotSupported&PlaySessionId=ps-loopback");
    playback_info(false, "mkv", STREAMS, Some(&url))
}

/// The environment a Play of the loopback item captures, as `request_play_inner` and
/// `decision::prewarm` both build it.
fn env(ps: &PlaybackSession, sid: ServerId) -> ResolveEnv {
    let mut env = ResolveEnv::snapshot(ps, crate::stores::metadata::MetadataStore::default().view(), sid, &jf_rk());
    env.cached_item = Some(item(sid));
    env
}

fn count(requests: &[JfRequest], what: &str) -> usize {
    requests.iter().filter(|r| r.line.contains(what)).count()
}

/// The prewarm's resolve: what `decision::prewarm`'s worker files.
fn prewarm_now(env: &ResolveEnv) -> Prewarmed {
    let mut env = env.clone();
    env.prewarm = true;
    build_stream(&jf_rk(), &part(), "hevc", "truehd", &env).prewarmed.expect("a prewarmed answer")
}

fn key() -> AskKey {
    AskKey {
        sid: unregistered_sid(),
        rk: "rk".into(),
        media_source_id: Some("v1".into()),
        audio_index: Some(1),
        subtitle_index: None,
        start_ticks: 0,
        ceiling: None,
        direct_play: true,
        video_copy: true,
        forced: false,
        caps: nj_platform::devcaps::caps().clone(),
        profile: "p".into(),
        prefs: Default::default(),
    }
}

/// Every input Play's ask is built from is one the prewarm's must match: the item, its version,
/// the tracks, the start, the quality and direct play flags, the TV's capabilities and the local
/// settings. Each is a reason of its own in the log.
#[test]
fn a_prewarm_is_stale_for_each_input_play_asks_differently() {
    let k = key();
    assert_eq!(k.stale_for(&k.clone()), None, "the same ask is answered");
    let differs = |f: fn(&mut AskKey)| {
        let mut play = key();
        f(&mut play);
        k.stale_for(&play)
    };
    assert_eq!(differs(|p| p.rk = "other".into()), Some("another item"));
    assert_eq!(differs(|p| p.sid = crate::catalog::ServerId::from_raw(9)), Some("another item"));
    assert_eq!(differs(|p| p.media_source_id = Some("v2".into())), Some("another version"));
    assert_eq!(differs(|p| p.audio_index = Some(2)), Some("another audio track"));
    assert_eq!(differs(|p| p.subtitle_index = Some(3)), Some("another subtitle"));
    assert_eq!(differs(|p| p.start_ticks = 600_000_000), Some("another start"));
    assert_eq!(differs(|p| p.ceiling = Some(crate::catalog::Ceiling { max_kbps: 8_000, max_w: 1920, max_h: 1080 })),
        Some("another quality or direct play setting"));
    assert_eq!(differs(|p| p.direct_play = false), Some("another quality or direct play setting"));
    assert_eq!(differs(|p| p.forced = true), Some("another quality or direct play setting"));
    assert_eq!(differs(|p| p.profile = "dv=on".into()), Some("the TV's capabilities changed"));
    assert_eq!(differs(|p| p.caps.hevc = !p.caps.hevc), Some("the TV's capabilities changed"));
    assert_eq!(differs(|p| p.prefs.force_hevc = crate::catalog::session::ForceState::Disable), Some("a setting changed"));
    assert_eq!(differs(|p| p.prefs.max_audio_channels = crate::catalog::session::AudioChannels::C20), Some("a setting changed"));
}

/// The slot: a Play takes what is waiting (once), a prewarm still negotiating when Play is pressed
/// lands into nothing and is handed back for release, the page leaving drops only its own item's,
/// a newer prewarm replaces an older one, and an answer past Litefin's 3 minutes is not handed on.
#[test]
fn the_slot_hands_one_fresh_answer_to_one_play() {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    pw::reset_for_test();
    let answer = || Prewarmed::new(key(), "s".into(), crate::catalog::Negotiated::default());
    let sid = unregistered_sid();

    let gen = pw::begin(sid, "rk");
    assert!(pw::land(gen, answer()).is_none(), "filed");
    let (taken, age) = pw::take().expect("Play takes it");
    assert_eq!(taken.session, "s");
    assert!(age < 1_000);
    assert!(pw::take().is_none(), "used at most once");

    let gen = pw::begin(sid, "rk");
    assert!(pw::take().is_none(), "nothing ready yet: Play negotiates itself");
    assert!(pw::land(gen, answer()).is_some(), "the late answer is handed back for release");
    assert!(!pw::occupied());

    let gen = pw::begin(sid, "rk");
    assert!(pw::land(gen, answer()).is_none());
    pw::clear(sid, "another");
    assert!(pw::occupied(), "another page's leave keeps it");
    pw::clear(sid, "rk");
    assert!(!pw::occupied(), "its own page's leave drops it");

    let old = pw::begin(sid, "rk");
    let new = pw::begin(sid, "rk");
    assert!(pw::land(old, answer()).is_some(), "an older prewarm lands into nothing");
    assert!(pw::land(new, answer()).is_none());
    pw::reset_for_test();
    let gen = pw::begin(sid, "rk");
    pw::abandon(gen);
    assert!(!pw::occupied(), "a prewarm that found nothing empties the slot");

    if let Some(at) = std::time::Instant::now().checked_sub(pw::TTL) {
        let gen = pw::begin(sid, "rk");
        assert!(pw::land(gen, Prewarmed { at, ..answer() }).is_none());
        assert!(pw::take().is_none(), "an answer past the time-to-live is dropped");
    }
    pw::reset_for_test();
}

/// No prewarm while Instant Playback is off, while anything holds the player or a playback is
/// installed or resolving, and none for a request with nothing to play: the slot stays empty.
#[test]
fn no_prewarm_while_a_playback_runs_or_for_nothing_to_play() {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    let _session = crate::catalog::session::TempSession::new("prewarm-refusals");
    pw::reset_for_test();
    let meta = crate::stores::metadata::MetadataStore::default();
    let sid = unregistered_sid();
    let ask = |ps: &PlaybackSession, part: &str, playing: bool| {
        prewarm(ps, meta.view(), sid, "rk", part, "hevc", "ac3", "", 0, None, playing)
    };
    assert!(!ask(&ps, "/part.mkv", true), "an engine or a trailer preview holds the player");
    assert!(!ask(&ps, "", false), "nothing to play");
    set_url(&mut ps, "http://127.0.0.1/stream.mkv");
    assert!(!ask(&ps, "/part.mkv", false), "a playback is installed");
    clear_url(&mut ps);
    ps.preview = true;
    assert!(!ask(&ps, "/part.mkv", false), "a trailer preview is the session");
    ps.preview = false;
    PLAY_BUSY.store(true, Ordering::SeqCst);
    assert!(!ask(&ps, "/part.mkv", false), "a playback is resolving");
    PLAY_BUSY.store(false, Ordering::SeqCst);
    assert!(crate::catalog::session::ui_prefs::save(|p| p.prewarm_off = true));
    assert!(!ask(&ps, "/part.mkv", false), "Instant Playback is off");
    assert!(!pw::occupied());
}

/// With every gate clear a details page's ask negotiates on a worker and files the answer for
/// Play: one PlaybackInfo, no PlayQueue, and the slot then holds that item's answer.
#[test]
#[cfg(feature = "devtriggers")]
fn a_details_page_prewarm_files_its_answer_for_play() {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    let _session = crate::catalog::session::TempSession::new("prewarm-files");
    pw::reset_for_test();
    assert!(nj_net::net::global_init() && crate::curlio::available());
    let lb = JfLoopback::start(playback_info(true, "mkv", STREAMS, None), user_config(None, true, None, "Default"));
    lb.answer_item(&format!(r#"{{"Id":"{JF_GUID}","Name":"Film","Type":"Movie","MediaSources":[{{"Id":"{JF_GUID}","Container":"mkv","Protocol":"File","MediaStreams":[{STREAMS}]}}]}}"#));
    let meta = crate::stores::metadata::MetadataStore::default();
    assert!(prewarm(&ps, meta.view(), lb.sid, &jf_rk(), &part(), "hevc", "truehd", "", 0, None, false), "spawned");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !pw::ready() && pw::occupied() && std::time::Instant::now() < until {
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let (filed, _) = pw::take().expect("the answer waits for Play");
    assert_eq!((filed.key.sid, filed.key.rk.as_str()), (lb.sid, jf_rk().as_str()));
    assert_eq!(filed.negotiated.play_session_id, "ps-loopback");
    let requests = lb.finish();
    assert_eq!(count(&requests, "/PlaybackInfo"), 1, "{requests:?}");
    assert_eq!(count(&requests, &format!("GET /Items/{JF_GUID}?")), 1,
        "the tracks' read alone: a prewarm builds no PlayQueue, whose read is the same item's {requests:?}");
    pw::reset_for_test();
}

/// Only a fresh Play is handed the details page's prewarm: a retry of the playback and a trailer
/// preview leave it in the slot for the Play it was made for.
#[test]
fn only_a_fresh_play_takes_the_prewarm() {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    pw::reset_for_test();
    let mut meta = crate::stores::metadata::MetadataStore::default();
    let sid = unregistered_sid();
    let file = || {
        let gen = pw::begin(sid, "rk");
        assert!(pw::land(gen, Prewarmed::new(key(), "s".into(), crate::catalog::Negotiated::default())).is_none());
    };
    file();
    assert!(request_play(&mut ps, &mut meta, sid, "rk", "/part.mkv", "hevc", "ac3", "Film", "", 0));
    assert!(!pw::occupied(), "a fresh Play takes it");
    cancel_play(&mut ps);
    file();
    assert!(retry_current_play(&mut ps, &mut meta, 0, None));
    assert!(pw::ready(), "a retry of the playback leaves it");
    cancel_play(&mut ps);
    assert!(request_preview(&mut ps, &mut meta, sid, "rk", "/part.mkv", "hevc", "ac3", "Trailer"));
    assert!(pw::ready(), "a trailer preview leaves it");
    cancel_play(&mut ps);
    assert!(!play_pending());
    reset_session(&mut ps);
    pw::reset_for_test();
}

/// A prewarm asks the server for PlaybackInfo once and nothing else a Play would (no PlayQueue);
/// the Play that follows starts from that answer, under its PlaySessionId, without asking again.
#[test]
#[cfg(feature = "devtriggers")]
fn play_starts_from_a_fresh_prewarm_without_asking_the_server_again() {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    pw::reset_for_test();
    assert!(nj_net::net::global_init() && crate::curlio::available());
    let lb = JfLoopback::start(playback_info(true, "mkv", STREAMS, None), user_config(None, true, None, "Default"));
    let env = env(&ps, lb.sid);
    let prewarmed = prewarm_now(&env);
    let after_prewarm = lb.seen();
    assert_eq!(count(&after_prewarm, "/PlaybackInfo"), 1);
    assert!(after_prewarm.iter().all(|r| r.line.contains("/PlaybackInfo") || r.line.contains("/Users/Me")),
        "a prewarm asks no PlayQueue: {after_prewarm:?}");
    let session = prewarmed.session.clone();

    let mut play = env.clone();
    play.prewarmed = Some((std::sync::Arc::new(prewarmed), 40));
    let plan = build_stream(&jf_rk(), &part(), "hevc", "truehd", &play);
    let requests = lb.finish();
    assert_eq!(count(&requests, "/PlaybackInfo"), 1, "Play asked for no PlaybackInfo of its own");
    assert_eq!(plan.sess, session, "the reports name the prewarm's PlaySessionId");
    assert!(plan.url.contains("PlaySessionId=ps-loopback") && plan.url.contains("static=true"), "{}", plan.url);
    assert_eq!(plan.acodec, "ac3", "the plan is built from the answer as a negotiated one is");
    pw::reset_for_test();
}

/// A prewarm asked under another start (a Restart pressed in place of Resume) is not used: Play
/// negotiates as it always did, and the unused conversion's encoder is ended the way the server
/// expects an encoder nobody will open to end (`DELETE /Videos/ActiveEncodings`).
#[test]
#[cfg(feature = "devtriggers")]
fn a_stale_prewarm_is_released_and_play_negotiates_as_before() {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    pw::reset_for_test();
    assert!(nj_net::net::global_init() && crate::curlio::available());
    let lb = JfLoopback::start(converted(), user_config(None, true, None, "Default"));
    let mut env = env(&ps, lb.sid);
    env.direct_play_mode = DirectPlayMode::Disabled;
    env.start_ns = 600_000_000_000;
    let prewarmed = prewarm_now(&env);
    assert_eq!(prewarmed.negotiated.method, crate::catalog::PlayMethod::Transcode);

    let mut play = env.clone();
    play.start_ns = 0;
    play.prewarmed = Some((std::sync::Arc::new(prewarmed), 40));
    let plan = build_stream(&jf_rk(), &part(), "hevc", "truehd", &play);
    let requests = lb.finish();
    assert_eq!(count(&requests, "/PlaybackInfo"), 2, "Play negotiated its own: {requests:?}");
    let release = requests.iter().position(|r| r.line.starts_with("DELETE /Videos/ActiveEncodings"));
    let second = requests.iter().rposition(|r| r.line.contains("/PlaybackInfo"));
    assert!(release.is_some_and(|d| Some(d) < second), "the unused encoder is ended first: {requests:?}");
    assert!(!plan.tsession.is_empty() && plan.url.contains("VideoCodec=h264"), "{}", plan.url);
    pw::reset_for_test();
}

/// Prefer Direct Play Audio (on, Litefin's default): a conversion carries the English AC-3 the TV
/// plays as it is in place of the TrueHD default it would have encoded; switched off, it carries
/// the TrueHD default, as every build before the setting did.
#[test]
#[cfg(feature = "devtriggers")]
fn a_conversion_carries_the_playable_track_in_the_language_unless_switched_off() {
    let ask_audio = |off: bool| {
        let mut ps = PlaybackSession::IDLE;
        let _g = fresh_registry(&mut ps);
        assert!(nj_net::net::global_init() && crate::curlio::available());
        let lb = JfLoopback::start(converted(), user_config(None, true, None, "Default"));
        let mut env = env(&ps, lb.sid);
        env.direct_play_mode = DirectPlayMode::Disabled;
        env.prefer_dp_audio_off = off;
        let _ = build_stream(&jf_rk(), &part(), "hevc", "truehd", &env);
        playback_info_body(&lb.finish())["AudioStreamIndex"].clone()
    };
    assert_eq!(ask_audio(false), 2, "the AC-3 sibling");
    assert_eq!(ask_audio(true), 1, "the TrueHD default");
}
