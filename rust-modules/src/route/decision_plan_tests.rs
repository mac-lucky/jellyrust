//! Plan tests: plan round-trips, and `build_stream` against a loopback Jellyfin — the
//! PlaybackInfo it asks, and the plan it builds from each answer.

use super::*;
#[allow(unused_imports)]
use super::test_support::*;
use super::test_support::apply_plan;

/// The identity round trip: `request_play`'s captured id reaches `cur_sid` unchanged, through
/// `ResolveEnv` (the main-thread snapshot) and `Plan` (the worker's output).
///
/// Graded on the resolve that FAILS, deliberately — it is the exit `build_stream` takes first,
/// before any network, and a plan that carries no server is one `apply_plan` cannot install an
/// honest `cur_sid` from. Every richer exit builds on the same field.
#[test]
#[cfg(feature = "devtriggers")]
fn a_plan_round_trips_the_server_the_request_captured() {
    let mut ps = crate::route::PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    let sid = unregistered_sid();

    let env = ResolveEnv::snapshot(&ps, crate::stores::metadata::MetadataStore::default().view(), sid, "rk-7");
    assert_eq!(
        env.sid, sid,
        "the snapshot carries the id the request was made with"
    );

    let plan = build_stream("rk-7", "/library/parts/5/1/f.mkv", "h264", "ac3", &env);
    assert_eq!(
        plan.sid, sid,
        "a plan that could not resolve still names its server"
    );
    assert!(
        plan.url.is_empty(),
        "no client for that slot, so nothing resolved"
    );

    apply_plan(&mut ps, plan, "rk-7");
    assert_eq!(cur_sid(&ps), sid, "the installed identity is the captured one");
    assert_eq!(cur_rk(&ps), "rk-7", "and its other half");
}

/// **A plan that never reached the codec gate must not claim the source is undecodable.**
///
/// `Plan::source_decodable` is a `bool`, `bool::default()` is `false`, and `false` is a CLAIM —
/// the quality menu renders it as "Converts on server" on the Original row. `build_stream` has
/// an exit (no client for the server slot) that returns before the gate runs at all, so the
/// value has to be `true` on the way in and be overwritten by evidence, not the other way
/// round.
///
/// Differential: with the initializer's explicit `true` removed this fails, and the failure is
/// a line of copy asserting something about a file nobody opened.
#[test]
fn a_plan_that_never_resolved_makes_no_claim_about_the_source() {
    let mut ps = crate::route::PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    let sid = unregistered_sid();
    let env = ResolveEnv::snapshot(&ps, crate::stores::metadata::MetadataStore::default().view(), sid, "rk-7");

    let plan = build_stream("rk-7", "/library/parts/5/1/f.mkv", "h264", "ac3", &env);
    assert!(
        plan.url.is_empty(),
        "the test needs the exit that precedes the codec gate"
    );
    assert!(
        plan.source_decodable,
        "nobody looked at this file, so nothing may be said about it",
    );
    apply_plan(&mut ps, plan, "rk-7");
    assert!(
        source_decodable(&ps),
        "and the session carries the same silence"
    );
}

/// Issue #266: `apply_plan` is the ONE place a resolve's audio facts enter the session. The
/// contract's `audio` (what the URL asked for), the outcome (what the decision did with it) and
/// the carried track (what the pipeline feeds) are installed exactly as the plan built them —
/// no fabricated `CarriedAudio` from the flat codec fields, and a plan without a track installs
/// `None` rather than a confident default.
#[test]
fn apply_plan_installs_contract_outcome_audio() {
    let mut ps = crate::route::PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    let carried = CarriedAudio {
        sid: 31,
        ordinal: 2,
        codec: "truehd".into(),
        channels: 8,
        can_normalize_loudness: true,
        immersive: false,
    };
    let audio = crate::catalog::AudioEnhancements { boost_dialog: true, normalize_loudness: false };
    apply_plan(
        &mut ps,
        Plan {
            url: "https://example.invalid/start.mkv".into(),
            acodec: "ac3".into(),
            src_acodec: "truehd".into(),
            contract: crate::catalog::EncodeContract { audio, ..Default::default() },
            enhancement: EnhancementOutcome::Applied,
            audio: Some(carried.clone()),
            ..Default::default()
        },
        "rk-enh",
    );
    assert_eq!(ps.cur_contract.audio, audio, "the contract carries what the URL asked for");
    assert_eq!(ps.cur_enhancement, EnhancementOutcome::Applied);
    assert_eq!(ps.cur_audio, Some(carried), "the plan's own track, not one rebuilt from acodec");

    // A plan that carried no track (server default, list not fetched) installs no track.
    apply_plan(
        &mut ps,
        Plan {
            url: "https://example.invalid/f.mkv".into(),
            acodec: "eac3".into(),
            src_acodec: "eac3".into(),
            ..Default::default()
        },
        "rk-plain",
    );
    assert_eq!(ps.cur_contract.audio, crate::catalog::AudioEnhancements::NONE);
    assert_eq!(ps.cur_enhancement, EnhancementOutcome::Off);
    assert_eq!(ps.cur_audio, None, "no fabricated track from the flat codec fields");
}

const HEVC_EAC3: &str = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"eac3","Index":1,"Channels":6}"#;

fn jf_part() -> String {
    format!("/Videos/{JF_GUID}/stream.mkv?static=true&MediaSourceId={JF_GUID}")
}

/// An embedded track the way `jf::convert` files it: id = stream index + 1.
fn jf_track(index: i64, codec: &str, channels: i64, lang: &str, default: bool) -> crate::metadata::Stream {
    crate::metadata::Stream {
        id: index + 1,
        index,
        lang_code: lang.into(),
        codec: codec.into(),
        channels,
        default,
        ..Default::default()
    }
}

fn jf_item(
    sid: ServerId,
    audio: Vec<crate::metadata::Stream>,
    subs: Vec<crate::metadata::Stream>,
) -> crate::metadata::PlayingItem {
    let mut item = fourk_item_with_subs(sid, audio, subs);
    item.rk = jf_rk();
    item.width = 1920;
    item.height = 1080;
    item
}

/// One resolve of the loopback item against `info` / `me`, under `configure`; returns the plan
/// and every request the server saw.
fn resolve_jf(
    info: String,
    me: String,
    audio: Vec<crate::metadata::Stream>,
    subs: Vec<crate::metadata::Stream>,
    configure: impl FnOnce(&mut ResolveEnv),
) -> (Plan, Vec<JfRequest>) {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    assert!(nj_net::net::global_init() && crate::curlio::available());
    restore_quality(Quality::Original);
    let lb = JfLoopback::start(info, me);
    let rk = jf_rk();
    let mut env = ResolveEnv::snapshot(&ps, crate::stores::metadata::MetadataStore::default().view(), lb.sid, &rk);
    let acodec = audio.iter().find(|a| a.default).or(audio.first()).map(|a| a.codec.clone()).unwrap_or_default();
    env.cached_item = Some(jf_item(lb.sid, audio, subs));
    configure(&mut env);
    let plan = build_stream(&rk, &jf_part(), "hevc", &acodec, &env);
    let requests = lb.finish();
    (plan, requests)
}

fn default_user() -> String {
    user_config(None, true, None, "Default")
}

fn eac3_only() -> Vec<crate::metadata::Stream> {
    vec![jf_track(1, "eac3", 6, "eng", true)]
}

#[test]
#[cfg(feature = "devtriggers")]
fn a_direct_play_answer_returns_the_static_stream_url() {
    let (plan, requests) =
        resolve_jf(playback_info(true, "mkv", HEVC_EAC3, None), default_user(), eac3_only(), Vec::new(), |_| {});
    let body = playback_info_body(&requests);
    assert_eq!(body["UserId"], "user-loopback");
    assert_eq!(body["EnableDirectPlay"], true);
    assert_eq!(body["AudioStreamIndex"], 1, "the file's own track, by stream index");
    assert_eq!(body["SubtitleStreamIndex"], -1, "subtitles off");
    assert_eq!(body["AutoOpenLiveStream"], false);
    assert!(plan.url.contains(&format!("/Videos/{JF_GUID}/stream.mkv?static=true")), "{}", plan.url);
    assert!(plan.url.contains("PlaySessionId=ps-loopback"), "{}", plan.url);
    assert!(plan.url.contains("ApiKey=jf-token"), "{}", plan.url);
    assert!(plan.tsession.is_empty(), "direct play has no conversion to stop");
    assert!(plan.verdict.is_none());
    assert_eq!((plan.vcodec.as_str(), plan.acodec.as_str()), ("hevc", "eac3"));
}

/// The ask names the media source the part points at. The server applies `AudioStreamIndex` and
/// `SubtitleStreamIndex` only to the source whose id matches `MediaSourceId`
/// (`MediaInfoHelper.SetDeviceSpecificData`), so an ask without one has its track picks ignored.
#[test]
#[cfg(feature = "devtriggers")]
fn the_playback_info_ask_names_the_parts_media_source() {
    let (_, requests) =
        resolve_jf(playback_info(true, "mkv", HEVC_EAC3, None), default_user(), eac3_only(), Vec::new(), |_| {});
    assert_eq!(playback_info_body(&requests)["MediaSourceId"], JF_GUID);
}

/// An item with several versions answers with several sources. The one played is the one asked
/// for — by id — not whichever the server happened to list first.
#[test]
#[cfg(feature = "devtriggers")]
fn the_answer_source_is_the_one_asked_for_not_merely_the_first() {
    let other = "fedcba9876543210fedcba9876543210";
    let url = format!("/videos/{JF_GUID}/stream.mkv?VideoCodec=h264&AudioCodec=aac&TranscodeReasons=VideoCodecNotSupported&MediaSourceId={other}");
    let info = format!(
        r#"{{"MediaSources":[{{"Id":"{other}","Container":"avi","Protocol":"File","SupportsDirectPlay":false,"SupportsDirectStream":false,"SupportsTranscoding":true,"TranscodingUrl":{url:?},"MediaStreams":[{HEVC_EAC3}]}},{{"Id":"{JF_GUID}","Container":"mkv","Protocol":"File","SupportsDirectPlay":true,"SupportsDirectStream":true,"SupportsTranscoding":true,"MediaStreams":[{HEVC_EAC3}]}}],"PlaySessionId":"ps-loopback"}}"#
    );
    let (plan, _) = resolve_jf(info, default_user(), eac3_only(), Vec::new(), |_| {});
    assert!(plan.url.contains(&format!("stream.mkv?static=true&MediaSourceId={JF_GUID}")), "{}", plan.url);
    assert!(plan.tsession.is_empty(), "the requested version direct-plays: {}", plan.url);
}

#[test]
#[cfg(feature = "devtriggers")]
fn smart_direct_play_asks_for_the_ac3_sibling_of_a_truehd_default() {
    let streams = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"truehd","Index":1,"Channels":8},{"Type":"Audio","Codec":"ac3","Index":2,"Channels":6}"#;
    let audio = vec![jf_track(1, "truehd", 8, "eng", true), jf_track(2, "ac3", 6, "eng", false)];
    let (plan, requests) =
        resolve_jf(playback_info(true, "mkv", streams, None), default_user(), audio, Vec::new(), |_| {});
    let body = playback_info_body(&requests);
    assert_eq!(body["AudioStreamIndex"], 2, "the sibling the panel can decode");
    assert_eq!(plan.acodec, "ac3");
    assert_eq!(plan.audio.as_ref().map(|a| a.sid), Some(3));
}

/// **The Detail page's pre-play audio choice is the track that plays.** A chosen track the panel
/// can decode direct-plays on that track, ahead of the file's default and the user's preference.
#[test]
#[cfg(feature = "devtriggers")]
fn a_chosen_audio_track_that_direct_plays_is_the_one_played() {
    let streams = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"ac3","Index":1,"Channels":6},{"Type":"Audio","Codec":"aac","Index":2,"Channels":2}"#;
    let audio = vec![jf_track(1, "ac3", 6, "eng", true), jf_track(2, "aac", 2, "fra", false)];
    let (plan, requests) = resolve_jf(playback_info(true, "mkv", streams, None), default_user(), audio, Vec::new(), |env| {
        env.audio_sid = 3;
        env.audio_explicit = true;
    });
    assert_eq!(playback_info_body(&requests)["AudioStreamIndex"], 2);
    assert_eq!(plan.acodec, "aac");
    assert_eq!(plan.audio.as_ref().map(|a| a.sid), Some(3));
}

/// **A chosen track the panel cannot decode is CONVERTED, not swapped.** Smart direct play would
/// take the AC-3 sibling of a TrueHD default (the test above this one); a viewer who chose the
/// TrueHD track gets that track, from the server's conversion — as a pick in the player's own
/// track menu does. Without the explicit flag (a retry's carried id) the sibling still wins.
#[test]
#[cfg(feature = "devtriggers")]
fn a_chosen_audio_track_that_cannot_direct_play_is_converted_not_swapped() {
    let streams = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"truehd","Index":1,"Channels":8},{"Type":"Audio","Codec":"ac3","Index":2,"Channels":6}"#;
    let audio = || vec![jf_track(1, "truehd", 8, "eng", true), jf_track(2, "ac3", 6, "eng", false)];
    let url = format!(
        "/videos/{JF_GUID}/stream.mkv?VideoCodec=hevc&AudioCodec=eac3&AudioStreamIndex=1&TranscodeReasons=AudioCodecNotSupported&PlaySessionId=ps-loopback"
    );
    let (plan, requests) = resolve_jf(playback_info(false, "mkv", streams, Some(&url)), default_user(), audio(), Vec::new(), |env| {
        env.audio_sid = 2;
        env.audio_explicit = true;
    });
    let body = playback_info_body(&requests);
    assert_eq!(body["EnableDirectPlay"], false, "the chosen track rules out direct play: {body}");
    assert_eq!(body["AudioStreamIndex"], 1, "the chosen TrueHD track, not its AC-3 sibling");
    assert!(!plan.tsession.is_empty(), "a conversion: {}", plan.url);
    assert_eq!(plan.audio.as_ref().map(|a| a.sid), Some(2));

    let (plan, requests) = resolve_jf(playback_info(true, "mkv", streams, None), default_user(), audio(), Vec::new(), |env| {
        env.audio_sid = 2;
    });
    assert_eq!(playback_info_body(&requests)["AudioStreamIndex"], 2, "a carried id still yields to smart direct play");
    assert_eq!(plan.acodec, "ac3");
}

/// **A chosen Off beats a subtitle the user's preferences would turn on** (`SubtitleMode::Always`
/// with a matching track).
#[test]
#[cfg(feature = "devtriggers")]
fn a_chosen_subtitle_off_beats_the_users_automatic_subtitle() {
    let streams = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"eac3","Index":1,"Channels":6},{"Type":"Subtitle","Codec":"subrip","Index":2,"Language":"eng"}"#;
    let subs = || {
        vec![crate::metadata::Stream { id: 3, index: 2, lang_code: "eng".into(), codec: "srt".into(), ..Default::default() }]
    };
    let me = user_config(None, true, Some("eng"), "Always");
    let (plan, _) = resolve_jf(playback_info(true, "mkv", streams, None), me.clone(), eac3_only(), subs(), |_| {});
    assert_eq!(plan.sub_sid, 3, "the preference turns the English track on");
    let (plan, _) = resolve_jf(playback_info(true, "mkv", streams, None), me, eac3_only(), subs(), |env| {
        env.sub_sid = 0;
        env.subtitle_override = Some(0);
    });
    assert_eq!(plan.sub_sid, 0, "the viewer chose Off");
}

#[test]
#[cfg(feature = "devtriggers")]
fn a_transcode_answer_plays_the_transcoding_url_in_its_output_codecs() {
    let url = format!(
        "/videos/{JF_GUID}/master.m3u8?VideoCodec=h264&AudioCodec=aac&TranscodeReasons=VideoCodecNotSupported,AudioCodecNotSupported&PlaySessionId=ps-loopback"
    );
    let (plan, requests) =
        resolve_jf(playback_info(false, "mkv", HEVC_EAC3, Some(&url)), default_user(), eac3_only(), Vec::new(), |_| {});
    let _ = playback_info_body(&requests);
    assert!(plan.url.contains(&format!("/videos/{JF_GUID}/master.m3u8?")), "{}", plan.url);
    assert!(plan.url.contains("ApiKey=jf-token"), "{}", plan.url);
    assert_eq!((plan.vcodec.as_str(), plan.acodec.as_str()), ("h264", "aac"));
    assert!(!plan.contract.remux, "a re-encode is not a remux");
    assert!(!plan.tsession.is_empty() && plan.tsession == plan.sess, "the conversion is stoppable by its session");
}

/// Resolve the loopback's conversion with the press's resume, install it, and run the landing's
/// resume to `resume_ns`; returns every request the server saw.
fn resume_jf_conversion(start_ns: i64, resume_ns: i64) -> Vec<JfRequest> {
    let url = format!(
        "/videos/{JF_GUID}/stream.mkv?VideoCodec=h264&AudioCodec=aac&TranscodeReasons=VideoCodecNotSupported&PlaySessionId=ps-loopback"
    );
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    assert!(nj_net::net::global_init() && crate::curlio::available());
    restore_quality(Quality::Original);
    let lb = JfLoopback::start(playback_info(false, "mkv", HEVC_EAC3, Some(&url)), default_user());
    let rk = jf_rk();
    let mut env = ResolveEnv::snapshot(&ps, crate::stores::metadata::MetadataStore::default().view(), lb.sid, &rk);
    env.cached_item = Some(jf_item(lb.sid, eac3_only(), Vec::new()));
    env.start_ns = start_ns;
    let plan = build_stream(&rk, &jf_part(), "hevc", "eac3", &env);
    assert!(!plan.tsession.is_empty(), "the loopback converts: {}", plan.url);
    apply_plan(&mut ps, plan, &rk);
    assert_eq!(crate::player::resume_at(&mut ps, resume_ns), crate::player::ResumeOutcome::Prepared);
    lb.finish()
}

/// **Regression: a transcode showed no total length.** The item's runtime from the negotiation is
/// the only total a progressive conversion has, so the resolve carries it onto the route, where
/// the Engine start hands it to the demuxer. It is the WHOLE film's, and a resume — which restarts
/// the encode at `&offset` — does not shorten it.
#[test]
#[cfg(feature = "devtriggers")]
fn a_conversion_carries_the_items_runtime_onto_the_route() {
    let url = format!(
        "/videos/{JF_GUID}/stream.mkv?VideoCodec=h264&AudioCodec=aac&TranscodeReasons=VideoCodecNotSupported&PlaySessionId=ps-loopback"
    );
    let info = playback_info(false, "mkv", HEVC_EAC3, Some(&url))
        .replacen(r#""Protocol":"File""#, r#""Protocol":"File","RunTimeTicks":81772160000"#, 1);
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    assert!(nj_net::net::global_init() && crate::curlio::available());
    restore_quality(Quality::Original);
    let lb = JfLoopback::start(info, default_user());
    let rk = jf_rk();
    let mut env = ResolveEnv::snapshot(&ps, crate::stores::metadata::MetadataStore::default().view(), lb.sid, &rk);
    env.cached_item = Some(jf_item(lb.sid, eac3_only(), Vec::new()));
    let plan = build_stream(&rk, &jf_part(), "hevc", "eac3", &env);
    assert!(!plan.tsession.is_empty(), "the loopback converts: {}", plan.url);
    assert_eq!(plan.runtime_ns, 8_177_216_000_000);
    apply_plan(&mut ps, plan, &rk);
    let installed = crate::route::runtime_ns(&ps);
    let resumed = crate::player::resume_at(&mut ps, 4_000_000_000_000);
    let after_resume = crate::route::runtime_ns(&ps);
    let _ = lb.finish();
    assert_eq!(installed, 8_177_216_000_000, "the route carries the film's runtime");
    assert_eq!(resumed, crate::player::ResumeOutcome::Prepared);
    assert_eq!(after_resume, 8_177_216_000_000, "a resumed encode is still the whole film");
}

/// A resumed conversion asks the server once. The press knows the resume before the resolve
/// starts, so the first PlaybackInfo already starts the encoder there, and the landing's resume
/// finds it in place instead of negotiating a second encoder and ending the first.
#[test]
#[cfg(feature = "devtriggers")]
fn a_resumed_conversion_is_negotiated_once_at_the_resume() {
    let seen = resume_jf_conversion(754_400_000_000, 754_400_000_000);
    let asks: Vec<_> = seen.iter().filter(|r| r.line.contains("/PlaybackInfo")).collect();
    assert_eq!(asks.len(), 1, "{seen:?}");
    assert_eq!(asks[0].json()["StartTimeTicks"], 754_i64 * 10_000_000);
    assert!(!seen.iter().any(|r| r.line.starts_with("DELETE ")), "no encoder to retire: {seen:?}");
}

/// The encoder only stands in for the resume it was started at. A landing that resumes somewhere
/// else still restarts the conversion there.
#[test]
#[cfg(feature = "devtriggers")]
fn a_landing_resuming_elsewhere_still_restarts_the_conversion() {
    let seen = resume_jf_conversion(754_400_000_000, 100_000_000_000);
    let asks: Vec<_> = seen.iter().filter(|r| r.line.contains("/PlaybackInfo")).collect();
    assert_eq!(asks.len(), 2, "{seen:?}");
    assert_eq!(asks[1].json()["StartTimeTicks"], 100_i64 * 10_000_000);
}

#[test]
#[cfg(feature = "devtriggers")]
fn a_direct_stream_answer_is_a_remux_that_keeps_the_source_codecs() {
    let url = format!(
        "/videos/{JF_GUID}/stream.mkv?VideoCodec=hevc&AudioCodec=eac3&TranscodeReasons=ContainerNotSupported&PlaySessionId=ps-loopback"
    );
    let (plan, _) =
        resolve_jf(playback_info(false, "avi", HEVC_EAC3, Some(&url)), default_user(), eac3_only(), Vec::new(), |_| {});
    assert!(plan.contract.remux, "{}", plan.url);
    assert_eq!((plan.vcodec.as_str(), plan.acodec.as_str()), ("hevc", "eac3"));
    assert!(!plan.tsession.is_empty());
}

#[test]
#[cfg(feature = "devtriggers")]
fn a_playback_info_error_code_is_the_servers_verdict() {
    let info = r#"{"MediaSources":[],"ErrorCode":"NoCompatibleStream"}"#.to_string();
    let (plan, _) = resolve_jf(info, default_user(), eac3_only(), Vec::new(), |_| {});
    assert!(plan.url.is_empty());
    let verdict = plan.verdict.expect("a refusal is a verdict");
    assert_eq!(verdict, PlayVerdict::Server(crate::catalog::Refusal::NoCompatibleStream));
    // The viewer reads a sentence, not the API's enum name.
    assert!(!verdict.text().contains("NoCompatibleStream"), "{}", verdict.text());
}

/// Each `PlaybackErrorCode` the API defines is its own category, and a code this client does not
/// know is still a refusal — worded generically, never echoed.
#[test]
#[cfg(feature = "devtriggers")]
fn every_playback_error_code_is_a_typed_refusal() {
    use crate::catalog::Refusal;
    for (code, expected) in [
        ("NotAllowed", Refusal::NotAllowed),
        ("RateLimitExceeded", Refusal::RateLimitExceeded),
        ("SomethingNew", Refusal::Unrecognized("SomethingNew".into())),
    ] {
        let info = format!(r#"{{"MediaSources":[],"ErrorCode":"{code}"}}"#);
        let (plan, _) = resolve_jf(info, default_user(), eac3_only(), Vec::new(), |_| {});
        let verdict = plan.verdict.expect("a refusal is a verdict");
        assert_eq!(verdict, PlayVerdict::Server(expected), "{code}");
        assert!(!verdict.text().contains(code), "{code}: {}", verdict.text());
    }
    let (plan, _) = resolve_jf(r#"{"MediaSources":[]}"#.to_string(), default_user(), eac3_only(), Vec::new(), |_| {});
    assert_eq!(plan.verdict, Some(PlayVerdict::Server(Refusal::NoMediaSource)));
}

#[test]
#[cfg(feature = "devtriggers")]
fn the_users_audio_language_preference_picks_the_track() {
    let streams = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"ac3","Index":1,"Channels":6,"Language":"eng"},{"Type":"Audio","Codec":"ac3","Index":2,"Channels":6,"Language":"fre"}"#;
    let audio = || vec![jf_track(1, "ac3", 6, "eng", true), jf_track(2, "ac3", 6, "fre", false)];
    for (play_default, expected) in [(false, 2), (true, 1)] {
        let (_, requests) = resolve_jf(
            playback_info(true, "mkv", streams, None),
            user_config(Some("fre"), play_default, None, "Default"),
            audio(),
            Vec::new(),
            |_| {},
        );
        assert_eq!(
            playback_info_body(&requests)["AudioStreamIndex"], expected,
            "PlayDefaultAudioTrack={play_default}"
        );
    }
}

#[test]
#[cfg(feature = "devtriggers")]
fn subtitle_mode_always_turns_on_the_preferred_language() {
    let streams = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"eac3","Index":1,"Channels":6},{"Type":"Subtitle","Codec":"subrip","Index":2,"Language":"eng"}"#;
    let subs = vec![jf_track(2, "srt", 0, "eng", false)];
    let (plan, requests) = resolve_jf(
        playback_info(true, "mkv", streams, None),
        user_config(None, true, Some("eng"), "Always"),
        eac3_only(),
        subs,
        |_| {},
    );
    assert_eq!(playback_info_body(&requests)["SubtitleStreamIndex"], 2);
    assert_eq!(plan.sub_sid, 3, "the client renders it over direct play");
}

/// **"Dubbing, never lektor" with no Polish dub plays the original, and the Smart subtitle mode
/// judges by that track.** The server picks the Polish lektor for a Polish user; the preference
/// skips it for the English original, so the Polish subtitles come on, where under Any the lektor
/// plays and they stay off. The conversion leg: nothing direct-plays and the lektor is the file's
/// default, and the subtitle still follows the track the conversion carries.
#[test]
#[cfg(feature = "devtriggers")]
fn never_lektor_plays_the_original_and_smart_subtitles_follow_it() {
    let lektor = |index, codec: &str, default| crate::metadata::Stream {
        title: "Lektor".into(), selected: true, ..jf_track(index, codec, 6, "pol", default)
    };
    let subs = || vec![jf_track(3, "srt", 0, "pol", false)];
    let me = || user_config(Some("pol"), true, Some("pol"), "Smart");
    let streams = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"ac3","Index":1,"Channels":6,"Language":"eng"},{"Type":"Audio","Codec":"ac3","Index":2,"Channels":6,"Language":"pol","Title":"Lektor"},{"Type":"Subtitle","Codec":"subrip","Index":3,"Language":"pol"}"#;
    for (voice, audio_index, subtitle_index) in [(VoicePreference::DubbingNoLektor, 1, 3), (VoicePreference::Any, 2, -1)] {
        let audio = vec![jf_track(1, "ac3", 6, "eng", true), lektor(2, "ac3", false)];
        let (_, requests) = resolve_jf(playback_info(true, "mkv", streams, None), me(), audio, subs(), |env| env.voice = voice);
        let body = playback_info_body(&requests);
        assert_eq!(body["AudioStreamIndex"], audio_index, "{voice:?}: {body}");
        assert_eq!(body["SubtitleStreamIndex"], subtitle_index, "{voice:?}: {body}");
    }

    let streams = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"truehd","Index":1,"Channels":8,"Language":"pol","Title":"Lektor"},{"Type":"Audio","Codec":"truehd","Index":2,"Channels":8,"Language":"eng"},{"Type":"Subtitle","Codec":"subrip","Index":3,"Language":"pol"}"#;
    let url = format!(
        "/videos/{JF_GUID}/stream.mkv?VideoCodec=hevc&AudioCodec=eac3&AudioStreamIndex=2&TranscodeReasons=AudioCodecNotSupported&PlaySessionId=ps-loopback"
    );
    let audio = vec![lektor(1, "truehd", true), jf_track(2, "truehd", 8, "eng", false)];
    let (_, requests) = resolve_jf(playback_info(false, "mkv", streams, Some(&url)), me(), audio, subs(), |env| {
        env.voice = VoicePreference::DubbingNoLektor;
    });
    let body = playback_info_body(&requests);
    assert_eq!(body["AudioStreamIndex"], 2, "the English original: {body}");
    assert_eq!(body["SubtitleStreamIndex"], 3, "Polish subtitles over English audio: {body}");
}

/// **A track picked by hand plays as picked, whatever the voice preference says about it**: the
/// viewer chose the lektor "Dubbing, never lektor" would skip.
#[test]
#[cfg(feature = "devtriggers")]
fn a_hand_picked_track_the_voice_preference_excludes_is_played() {
    let streams = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"ac3","Index":1,"Channels":6,"Language":"eng"},{"Type":"Audio","Codec":"ac3","Index":2,"Channels":6,"Language":"pol","Title":"Lektor"}"#;
    let lektor = crate::metadata::Stream { title: "Lektor".into(), ..jf_track(2, "ac3", 6, "pol", false) };
    let audio = vec![jf_track(1, "ac3", 6, "eng", true), lektor];
    let (plan, requests) = resolve_jf(playback_info(true, "mkv", streams, None), default_user(), audio, Vec::new(), |env| {
        env.voice = VoicePreference::DubbingNoLektor;
        env.audio_sid = 3;
        env.audio_explicit = true;
    });
    assert_eq!(playback_info_body(&requests)["AudioStreamIndex"], 2);
    assert_eq!(plan.audio.as_ref().map(|a| a.sid), Some(3));
}

/// **A carried sidecar stays on the conversion that plays it.** A retry or a quality change while
/// the AI lektor sidecar plays carries its id without the explicit flag; smart direct play would
/// swap it for the English the file holds, so the carry is converted in again instead.
#[test]
#[cfg(feature = "devtriggers")]
fn a_carried_sidecar_audio_track_is_converted_not_swapped() {
    let streams = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"ac3","Index":1,"Channels":6,"Language":"eng"},{"Type":"Audio","Codec":"aac","Index":2,"Channels":2,"Language":"pol","Title":"Lektor AI","IsExternal":true}"#;
    let url = format!(
        "/videos/{JF_GUID}/stream.mkv?VideoCodec=hevc&AudioCodec=aac&AudioStreamIndex=2&TranscodeReasons=DirectPlayError&PlaySessionId=ps-loopback"
    );
    let sidecar = crate::metadata::Stream { title: "Lektor AI".into(), external: true, ..jf_track(2, "aac", 2, "pol", false) };
    let audio = vec![jf_track(1, "ac3", 6, "eng", true), sidecar];
    let (_, requests) = resolve_jf(playback_info(false, "mkv", streams, Some(&url)), default_user(), audio, Vec::new(), |env| {
        env.audio_sid = 3;
    });
    let body = playback_info_body(&requests);
    assert_eq!(body["EnableDirectPlay"], false, "{body}");
    assert_eq!(body["AudioStreamIndex"], 2, "the sidecar it was playing: {body}");
}

/// **Smart subtitles judge by the audio a conversion carries, not by the direct-play pick it did
/// not use.** Direct play is off, so the server converts its own pick, the English TrueHD; the
/// direct-play ladder would have taken the Polish AC-3, under which Polish subtitles stay off.
#[test]
#[cfg(feature = "devtriggers")]
fn smart_subtitles_judge_by_the_track_a_conversion_carries() {
    let streams = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"ac3","Index":1,"Channels":6,"Language":"pol"},{"Type":"Audio","Codec":"truehd","Index":2,"Channels":8,"Language":"eng"},{"Type":"Subtitle","Codec":"subrip","Index":3,"Language":"pol"}"#;
    let url = format!(
        "/videos/{JF_GUID}/stream.mkv?VideoCodec=hevc&AudioCodec=eac3&AudioStreamIndex=2&TranscodeReasons=DirectPlayError&PlaySessionId=ps-loopback"
    );
    let english = crate::metadata::Stream { selected: true, ..jf_track(2, "truehd", 8, "eng", false) };
    let audio = vec![jf_track(1, "ac3", 6, "pol", true), english];
    let (_, requests) = resolve_jf(
        playback_info(false, "mkv", streams, Some(&url)),
        user_config(Some("pol"), true, Some("pol"), "Smart"),
        audio,
        vec![jf_track(3, "srt", 0, "pol", false)],
        |env| env.direct_play_mode = DirectPlayMode::Disabled,
    );
    let body = playback_info_body(&requests);
    assert_eq!(body["AudioStreamIndex"], 2, "the server's English pick: {body}");
    assert_eq!(body["SubtitleStreamIndex"], 3, "Polish subtitles over the English it carries: {body}");
}

#[test]
#[cfg(feature = "devtriggers")]
fn an_unconfirmed_profile_5_withdraws_video_copy() {
    let url = format!("/videos/{JF_GUID}/master.m3u8?VideoCodec=h264&AudioCodec=eac3&TranscodeReasons=VideoCodecNotSupported");
    for capability in [
        nj_platform::devcaps::dv::DvCapability::Unknown,
        nj_platform::devcaps::dv::DvCapability::Unsupported,
    ] {
        let (plan, requests) = resolve_jf(
            playback_info(false, "mkv", HEVC_EAC3, Some(&url)),
            default_user(),
            eac3_only(),
            Vec::new(),
            |env| {
                env.dv_capability = Some(capability);
                if let Some(item) = env.cached_item.as_mut() {
                    item.dovi = p5();
                }
            },
        );
        let body = playback_info_body(&requests);
        assert_eq!(body["AllowVideoStreamCopy"], false, "{capability:?}");
        assert!(!plan.contract.remux, "{capability:?}");
        assert_eq!(plan.dovi, crate::metadata::Dovi::NONE);
        assert_eq!(plan.dv_decision.presentation, crate::metadata::DvPresentation::NotDv);
    }
}

#[test]
#[cfg(feature = "devtriggers")]
fn a_fixed_quality_bounds_max_streaming_bitrate() {
    let (_, requests) = resolve_jf(playback_info(true, "mkv", HEVC_EAC3, None), default_user(), eac3_only(), Vec::new(), |env| {
        env.quality = Quality::P720;
    });
    let body = playback_info_body(&requests);
    let kbps = Quality::P720.ceiling().expect("a fixed rung has a ceiling").max_kbps;
    assert_eq!(body["MaxStreamingBitrate"].as_i64(), Some(kbps * 1000));
    assert!(!requests.iter().any(|r| r.line.contains("/Playback/BitrateTest")), "a fixed rung measures nothing");
}

#[test]
#[cfg(feature = "devtriggers")]
fn remote_auto_measures_the_link_and_bounds_the_ask() {
    let (_, requests) = resolve_jf(playback_info(true, "mkv", HEVC_EAC3, None), default_user(), eac3_only(), Vec::new(), |env| {
        env.quality = Quality::Auto;
        crate::catalog::client_for(env.sid).unwrap().set_link(crate::catalog::probe::Location::Remote);
    });
    let test = requests.iter().position(|r| r.line.contains("/Playback/BitrateTest")).expect("Auto measured the link");
    let info = requests.iter().position(|r| r.line.contains("/PlaybackInfo")).unwrap();
    assert!(test < info, "the measurement bounds the ask, so it comes first");
    let bps = playback_info_body(&requests)["MaxStreamingBitrate"].as_i64().unwrap();
    assert!((1_000_000..50_000_000).contains(&bps), "70% of the ~10 Mbit/s measured: {bps}");
}

#[test]
#[cfg(feature = "devtriggers")]
fn local_auto_asks_unbounded_without_measuring() {
    let (_, requests) = resolve_jf(playback_info(true, "mkv", HEVC_EAC3, None), default_user(), eac3_only(), Vec::new(), |env| {
        env.quality = Quality::Auto;
        crate::catalog::client_for(env.sid).unwrap().set_link(crate::catalog::probe::Location::Local);
    });
    assert!(!requests.iter().any(|r| r.line.contains("/Playback/BitrateTest")));
    assert_eq!(playback_info_body(&requests)["MaxStreamingBitrate"].as_i64(), Some(200_000_000));
}

#[test]
#[cfg(feature = "devtriggers")]
fn a_preview_never_plays_a_conversion() {
    let url = format!("/videos/{JF_GUID}/master.m3u8?VideoCodec=h264&AudioCodec=aac&TranscodeReasons=VideoCodecNotSupported");
    let (plan, requests) = resolve_jf(playback_info(false, "mkv", HEVC_EAC3, Some(&url)), default_user(), eac3_only(), Vec::new(), |env| {
        env.preview = true;
    });
    assert!(plan.url.is_empty() && plan.tsession.is_empty());
    assert!(
        requests.iter().any(|r| r.line.starts_with("DELETE /Videos/ActiveEncodings?")),
        "the conversion the server started for it is ended: {requests:?}"
    );
    assert!(
        !requests.iter().any(|r| r.line.contains("/Sessions/Playing/Stopped")),
        "a preview that never played reports no stop, which would rewrite the resume point: {requests:?}"
    );
}

// ---- subtitles on a conversion (W1) ---------------------------------------------------------
// The server says how a conversion delivers the selected subtitle, per stream, in
// `MediaStream.DeliveryMethod` (`MediaInfoHelper.SetDeviceSpecificSubtitleInfo`, for every play
// method): `External` with a `DeliveryUrl` for a text track it extracts, `Embed` for a track it
// muxes into the converted Matroska (the ONLY subtitle there — `EncodingHelper.GetMapArgs`), and
// `Encode` when it burns it. A conversion used to ask with subtitles off, and every later pick
// was sent as a forced burn.

/// A TrueHD film: the panel cannot decode the audio, so it converts (a remux: video copied).
fn truehd_remux_url() -> String {
    format!("/videos/{JF_GUID}/stream.mkv?VideoCodec=hevc&AudioCodec=ac3&TranscodeReasons=AudioCodecNotSupported&PlaySessionId=ps-loopback")
}

fn truehd_streams(subs: &str) -> String {
    format!(r#"{{"Type":"Video","Codec":"hevc","Index":0}},{{"Type":"Audio","Codec":"truehd","Index":1,"Channels":8,"Language":"eng","IsDefault":true}},{subs}"#)
}

fn truehd_only() -> Vec<crate::metadata::Stream> {
    vec![jf_track(1, "truehd", 8, "eng", true)]
}

/// [`resolve_jf`], then install the plan, with both checks run under the same serialization
/// lock: `apply_plan` drives the process-wide renderer state the checks read.
fn resolve_and_apply_jf(
    info: String,
    me: String,
    audio: Vec<crate::metadata::Stream>,
    subs: Vec<crate::metadata::Stream>,
    planned: impl FnOnce(&Plan, &[JfRequest]),
    applied: impl FnOnce(&PlaybackSession),
) {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    assert!(nj_net::net::global_init() && crate::curlio::available());
    crate::player::reset_subtitle();
    let lb = JfLoopback::start(info, me);
    let rk = jf_rk();
    let mut env = ResolveEnv::snapshot(&ps, crate::stores::metadata::MetadataStore::default().view(), lb.sid, &rk);
    let acodec = audio.iter().find(|a| a.default).or(audio.first()).map(|a| a.codec.clone()).unwrap_or_default();
    env.cached_item = Some(jf_item(lb.sid, audio, subs));
    let plan = build_stream(&rk, &jf_part(), "hevc", &acodec, &env);
    let requests = lb.finish();
    planned(&plan, &requests);
    apply_plan(&mut ps, plan, &rk);
    applied(&ps);
    crate::player::reset_subtitle();
    reset_session(&mut ps);
    install_active_encoder("");
}

/// The preferred text subtitle rides a conversion as the server's own extracted file: asked for,
/// not burned, the video still copied, and the client draws it from `DeliveryUrl` — fetched under
/// the request header, so the `api_key` the server put in the URL is not kept.
#[test]
#[cfg(feature = "devtriggers")]
fn a_conversion_carries_the_preferred_subtitle_as_the_servers_external_file() {
    let delivery = format!("/Videos/{JF_GUID}/{JF_GUID}/Subtitles/2/0/Stream.srt?api_key=jf-token");
    let subs = format!(r#"{{"Type":"Subtitle","Codec":"subrip","Index":2,"Language":"eng","DeliveryMethod":"External","DeliveryUrl":{delivery:?}}}"#);
    resolve_and_apply_jf(
        playback_info(false, "mkv", &truehd_streams(&subs), Some(&truehd_remux_url())),
        user_config(None, true, Some("eng"), "Always"),
        truehd_only(),
        vec![jf_track(2, "srt", 0, "eng", false)],
        |plan, requests| {
            let body = playback_info_body(requests);
            assert_eq!(body["SubtitleStreamIndex"], 2, "the preferred subtitle is asked for on a conversion");
            assert_eq!(body["AlwaysBurnInSubtitleWhenTranscoding"], false);
            assert_eq!(body["AllowVideoStreamCopy"], true);
            assert!(plan.contract.remux, "the video is still copied");
            assert_eq!(plan.sub_sid, 3);
            assert_eq!(
                plan.sub_delivery,
                Some(crate::catalog::SubtitleDelivery::External {
                    path: format!("/Videos/{JF_GUID}/{JF_GUID}/Subtitles/2/0/Stream.srt"),
                    codec: "srt".into(),
                }),
            );
        },
        |ps| {
            assert_eq!(cur_sub_sid(ps), 3);
            assert!(client_renders_subtitle(ps), "a soft delivery is the client's to draw");
            assert!(crate::player::sidecar::selected(), "the server's file is the sidecar");
            assert_eq!(crate::player::desired_sub_idx(), -1, "no embedded track is drawn beside it");
        },
    );
}

/// A bitmap subtitle the server muxes into the converted Matroska is the ONLY subtitle stream of
/// that output, so the renderer is pointed at ordinal 0 — not at the track's ordinal in the
/// source, where an earlier text track puts it at 1.
#[test]
#[cfg(feature = "devtriggers")]
fn an_embedded_subtitle_is_drawn_from_the_converted_streams_own_ordering() {
    let subs = r#"{"Type":"Subtitle","Codec":"subrip","Index":2,"Language":"eng"},{"Type":"Subtitle","Codec":"PGSSUB","Index":3,"Language":"fre","DeliveryMethod":"Embed"}"#;
    resolve_and_apply_jf(
        playback_info(false, "mkv", &truehd_streams(subs), Some(&truehd_remux_url())),
        user_config(None, true, Some("fre"), "Always"),
        truehd_only(),
        vec![jf_track(2, "srt", 0, "eng", false), jf_track(3, "pgs", 0, "fre", false)],
        |plan, requests| {
            let body = playback_info_body(requests);
            assert_eq!(body["SubtitleStreamIndex"], 3);
            assert_eq!(body["AlwaysBurnInSubtitleWhenTranscoding"], false);
            assert!(plan.contract.remux, "a muxed subtitle needs no re-encode");
            assert_eq!(plan.sub_sid, 4);
            assert_eq!(plan.sub_delivery, Some(crate::catalog::SubtitleDelivery::Embedded));
        },
        |ps| {
            assert_eq!(cur_sub_sid(ps), 4);
            assert!(client_renders_subtitle(ps));
            assert_eq!(crate::player::desired_sub_idx(), 0, "the output's own ordering");
            assert!(!crate::player::sidecar::selected());
        },
    );
}

/// Only the server's `Encode` is a burn — here a bitmap track on an HLS conversion, whose MPEG-TS
/// segments cannot carry it. The ask itself never forces one; the client then draws nothing.
#[test]
#[cfg(feature = "devtriggers")]
fn an_encoded_subtitle_is_the_servers_burn_and_the_client_draws_nothing() {
    let url = format!("/videos/{JF_GUID}/master.m3u8?VideoCodec=h264&AudioCodec=aac&SubtitleStreamIndex=3&SubtitleMethod=Encode&TranscodeReasons=AudioCodecNotSupported&PlaySessionId=ps-loopback");
    let subs = r#"{"Type":"Subtitle","Codec":"PGSSUB","Index":3,"Language":"fre","DeliveryMethod":"Encode"}"#;
    resolve_and_apply_jf(
        playback_info(false, "mkv", &truehd_streams(subs), Some(&url)),
        user_config(None, true, Some("fre"), "Always"),
        truehd_only(),
        vec![jf_track(3, "pgs", 0, "fre", false)],
        |plan, requests| {
            assert_eq!(playback_info_body(requests)["AlwaysBurnInSubtitleWhenTranscoding"], false, "the server chose the burn");
            assert_eq!(plan.sub_sid, 4);
            assert_eq!(plan.sub_delivery, Some(crate::catalog::SubtitleDelivery::Burned));
        },
        |ps| {
            assert_eq!(cur_sub_sid(ps), 4, "the menu and the reports still name the burned track");
            assert!(!client_renders_subtitle(ps), "the picture already carries it");
            assert_eq!(crate::player::desired_sub_idx(), -1);
        },
    );
}

/// A Dolby Vision Profile 8.1 item on a panel that takes Dolby Vision, against `answer`.
fn resolve_dv(answer: &str) -> Plan {
    let streams = r#"{"Type":"Video","Codec":"hevc","Index":0,"VideoRangeType":"DOVIWithHDR10"},{"Type":"Audio","Codec":"dts","Index":1,"Channels":6}"#;
    let url = format!("/videos/{JF_GUID}/stream.mkv?{answer}&MediaSourceId={JF_GUID}");
    let (plan, _) = resolve_jf(
        playback_info(false, "mkv", streams, Some(&url)),
        default_user(),
        vec![jf_track(1, "dca", 6, "eng", true)],
        Vec::new(),
        |env| {
            env.dv_capability = Some(nj_platform::devcaps::dv::DvCapability::Supported);
            if let Some(item) = env.cached_item.as_mut() {
                item.dovi = crate::metadata::Dovi { present: true, profile: 8, bl_compat: 1, ..crate::metadata::Dovi::NONE };
            }
        },
    );
    plan
}

/// **A conversion that copies the video keeps the file's Dolby Vision** (upstream #839). A C1 has
/// no DTS decoder, so a DV file with DTS audio is remuxed with the audio converted; the copied
/// HEVC lane still carries the DOVI configuration record, and the Load must declare it as the
/// direct play would have, or the panel shows the HDR10 base layer.
#[test]
#[cfg(feature = "devtriggers")]
fn a_conversion_that_copies_the_video_keeps_the_dolby_vision_declaration() {
    let plan = resolve_dv("VideoCodec=hevc&AudioCodec=ac3&TranscodeReasons=AudioCodecNotSupported");
    assert!(plan.contract.remux, "the video lane is copied");
    assert_eq!(plan.vcodec, "hevc");
    assert_eq!((plan.dovi.present, plan.dovi.profile), (true, 8));
    assert_eq!(plan.dv_decision.presentation.declared().map(|n| n.profile_id), Some(8));
}

/// A conversion that re-encodes the video hands on the server's picture, which carries no DOVI
/// record: nothing is declared.
#[test]
#[cfg(feature = "devtriggers")]
fn a_conversion_that_reencodes_the_video_declares_no_dolby_vision() {
    let plan = resolve_dv("VideoCodec=hevc&AudioCodec=ac3&TranscodeReasons=VideoBitrateNotSupported%2CAudioCodecNotSupported");
    assert!(!plan.contract.remux);
    assert_eq!(plan.dovi, crate::metadata::Dovi::NONE);
    assert_eq!(plan.dv_decision, crate::metadata::DvDecision::NONE);
}

/// **A conversion that copies the video declares the source's frame rate** (upstream #832). The
/// copied lane is the file's own elementary stream, so the Load describes it as a direct play's:
/// an H.264 24p stream declared at the 60 an unknown rate keeps is presented at ~13 fps
/// (`player/CLAUDE.md`, "Load's adaptiveStreaming ceiling"). A re-encode owns its rate and
/// declares none.
#[test]
#[cfg(feature = "devtriggers")]
fn a_conversion_that_copies_the_video_declares_the_source_rate() {
    let copy = resolve_dv("VideoCodec=hevc&AudioCodec=ac3&TranscodeReasons=AudioCodecNotSupported");
    assert!(copy.fps > 23.0 && copy.fps < 24.0, "the file's own rate: {}", copy.fps);
    assert_eq!(copy.src_fps, copy.fps);
    let encode = resolve_dv("VideoCodec=hevc&AudioCodec=ac3&TranscodeReasons=VideoBitrateNotSupported%2CAudioCodecNotSupported");
    assert_eq!(encode.fps, 0.0, "a re-encode owns its rate");
    assert_eq!(encode.src_fps, copy.src_fps, "the file's rate is still the file's");
}

// ---- the server's remembered tracks ---------------------------------------------------------
// Jellyfin fills each source's `DefaultAudioStreamIndex`/`DefaultSubtitleStreamIndex` for the
// asking user: the film's remembered pick (`RememberAudioSelections`/`RememberSubtitleSelections`,
// -1 = subtitles remembered Off), else its own ranking of the user's preferences.

/// A 1080p HEVC film: an English E-AC-3 default and a Polish AC-3, an embedded and an external
/// Polish SubRip.
const REMEMBERED_STREAMS: &str = r#"{"Type":"Video","Codec":"hevc","Index":0,"Width":1920,"Height":1080},{"Type":"Audio","Codec":"eac3","Index":1,"Channels":6,"Language":"eng","IsDefault":true},{"Type":"Audio","Codec":"ac3","Index":2,"Channels":6,"Language":"pol"},{"Type":"Subtitle","Codec":"subrip","Index":3,"Language":"pol"},{"Type":"Subtitle","Codec":"subrip","Index":4,"Language":"pol","IsExternal":true}"#;

/// The film's item answer; `defaults` is the source's `"Default...StreamIndex":n,` fields.
fn remembered_item(defaults: &str) -> String {
    format!(r#"{{"Id":"{JF_GUID}","Name":"Remembered","Type":"Movie","MediaSources":[{{"Id":"{JF_GUID}","Container":"mkv","Protocol":"File",{defaults}"MediaStreams":[{REMEMBERED_STREAMS}]}}]}}"#)
}

/// Resolve the film from the server's own item answer (no cached page: the play-from-Home path,
/// through `jf::convert`), offered for direct play, then install the plan.
fn resolve_item_and_apply(item: String, me: String, planned: impl FnOnce(&Plan, &[JfRequest]), applied: impl FnOnce(&PlaybackSession)) {
    resolve_item_against(playback_info(true, "mkv", REMEMBERED_STREAMS, None), item, me, planned, applied);
}

/// [`resolve_item_and_apply`], the server answering `PlaybackInfo` with `info`.
fn resolve_item_against(info: String, item: String, me: String, planned: impl FnOnce(&Plan, &[JfRequest]), applied: impl FnOnce(&PlaybackSession)) {
    resolve_item_prepared(info, item, me, || (), planned, applied);
}

/// [`resolve_item_against`] with `prep` run under the suite's lock before the resolve, and what it
/// returns (a test's own session) held until the end.
fn resolve_item_prepared<G>(info: String, item: String, me: String, prep: impl FnOnce() -> G,
    planned: impl FnOnce(&Plan, &[JfRequest]), applied: impl FnOnce(&PlaybackSession)) {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    let _prep = prep();
    assert!(nj_net::net::global_init() && crate::curlio::available());
    crate::player::reset_subtitle();
    restore_quality(Quality::Original);
    let lb = JfLoopback::start(info, me);
    lb.answer_item(&item);
    let rk = jf_rk();
    let env = ResolveEnv::snapshot(&ps, crate::stores::metadata::MetadataStore::default().view(), lb.sid, &rk);
    let plan = build_stream(&rk, &jf_part(), "hevc", "eac3", &env);
    let requests = lb.finish();
    assert!(requests.iter().any(|r| r.line.starts_with(&format!("GET /Items/{JF_GUID}?"))), "the tracks came from the item: {requests:?}");
    planned(&plan, &requests);
    apply_plan(&mut ps, plan, &rk);
    applied(&ps);
    crate::player::reset_subtitle();
    reset_session(&mut ps);
    install_active_encoder("");
}

/// A remembered external SubRip on a direct play is switched on as the client's own sidecar.
#[test]
#[cfg(feature = "devtriggers")]
fn a_remembered_external_subtitle_is_restored_as_a_sidecar_on_direct_play() {
    resolve_item_and_apply(
        remembered_item(r#""DefaultAudioStreamIndex":1,"DefaultSubtitleStreamIndex":4,"#),
        default_user(),
        |plan, requests| {
            assert_eq!(plan.sub_render_ordinal, None, "not an embedded track");
            assert_eq!(playback_info_body(requests)["SubtitleStreamIndex"], 4, "asked for, should the answer be a conversion");
        },
        |ps| {
            assert_eq!(cur_sub_sid(ps), 5, "the remembered track, what the reports will name");
            assert!(crate::player::sidecar::selected(), "drawn from the server's file");
            assert_eq!(crate::player::desired_sub_idx(), -1, "no embedded track beside it");
        },
    );
}

/// **A remembered external SubRip survives a direct-play candidate the server converts.** The ask
/// names it, so the conversion delivers it as the server's own file (not burned) and the client
/// draws it; asked with subtitles off, the conversion carried none, and a conversion's landing
/// never restores a sidecar.
#[test]
#[cfg(feature = "devtriggers")]
fn a_remembered_external_subtitle_rides_a_conversion_of_a_direct_play_candidate() {
    let path = format!("/Videos/{JF_GUID}/{JF_GUID}/Subtitles/4/0/Stream.srt");
    let external = r#""Index":4,"Language":"pol","IsExternal":true}"#;
    let delivered = format!(r#""Index":4,"Language":"pol","IsExternal":true,"DeliveryMethod":"External","DeliveryUrl":"{path}?api_key=jf-token"}}"#);
    let streams = REMEMBERED_STREAMS.replace(external, &delivered);
    assert_ne!(streams, REMEMBERED_STREAMS);
    let url = format!("/videos/{JF_GUID}/stream.mkv?VideoCodec=hevc&AudioCodec=eac3&TranscodeReasons=ContainerBitrateExceedsLimit&PlaySessionId=ps-loopback");
    resolve_item_against(
        playback_info(false, "mkv", &streams, Some(&url)),
        remembered_item(r#""DefaultAudioStreamIndex":1,"DefaultSubtitleStreamIndex":4,"#),
        default_user(),
        |plan, requests| {
            let body = playback_info_body(requests);
            assert_eq!(body["EnableDirectPlay"], true, "a direct-play candidate: {body}");
            assert_eq!(body["SubtitleStreamIndex"], 4, "the remembered sidecar is asked for");
            assert_eq!(body["AlwaysBurnInSubtitleWhenTranscoding"], false);
            assert!(!plan.tsession.is_empty(), "the server converts: {}", plan.url);
            assert_eq!(plan.sub_sid, 5);
            assert_eq!(plan.sub_delivery, Some(crate::catalog::SubtitleDelivery::External { path: path.clone(), codec: "srt".into() }));
        },
        |ps| {
            assert_eq!(cur_sub_sid(ps), 5, "the menu and the reports name it");
            assert!(client_renders_subtitle(ps));
            assert!(crate::player::sidecar::selected(), "drawn from the server's file");
        },
    );
}

/// A film whose subtitles were remembered Off stays off, even under `Always` with an embedded
/// track in the preferred language.
#[test]
#[cfg(feature = "devtriggers")]
fn a_remembered_off_keeps_subtitles_off_whatever_the_preferences() {
    resolve_item_and_apply(
        remembered_item(r#""DefaultAudioStreamIndex":1,"DefaultSubtitleStreamIndex":-1,"#),
        user_config(None, true, Some("pol"), "Always"),
        |plan, requests| {
            assert_eq!(plan.sub_sid, 0);
            assert_eq!(playback_info_body(requests)["SubtitleStreamIndex"], -1);
        },
        |ps| {
            assert_eq!(cur_sub_sid(ps), 0);
            assert!(!crate::player::sidecar::selected());
            assert_eq!(crate::player::desired_sub_idx(), -1);
        },
    );
}

/// The server's audio pick is played even when it is not the file's default track.
#[test]
#[cfg(feature = "devtriggers")]
fn the_servers_audio_pick_beats_the_files_default_track() {
    resolve_item_and_apply(
        remembered_item(r#""DefaultAudioStreamIndex":2,"#),
        default_user(),
        |plan, requests| {
            assert_eq!(playback_info_body(requests)["AudioStreamIndex"], 2, "the Polish track, not the English default");
            assert_eq!(plan.acodec, "ac3");
            assert_eq!(plan.audio.as_ref().map(|a| a.sid), Some(3));
        },
        |_| {},
    );
}

/// With no pick from the server, `Default` turns on the external SubRip ahead of the unflagged
/// embedded one (the server ranks external tracks first), through the sidecar path.
#[test]
#[cfg(feature = "devtriggers")]
fn an_automatic_external_subtitle_is_switched_on_as_a_sidecar() {
    resolve_item_and_apply(
        remembered_item(""),
        user_config(None, true, Some("pol"), "Default"),
        |plan, _| assert_eq!(plan.sub_render_ordinal, None, "not the embedded twin"),
        |ps| {
            assert_eq!(cur_sub_sid(ps), 5);
            assert!(crate::player::sidecar::selected());
        },
    );
}

/// subtitles-osd slice: with Prefer External Subtitles off (Litefin's default), `Always` takes the
/// preferred language's first track in the file's order, here the embedded SubRip before its
/// external twin.
#[test]
#[cfg(feature = "devtriggers")]
fn always_takes_the_files_order_without_prefer_external_subtitles() {
    resolve_item_and_apply(
        remembered_item(""),
        user_config(None, true, Some("pol"), "Always"),
        |plan, _| assert_eq!(plan.sub_render_ordinal, Some(0), "the embedded track"),
        |ps| {
            assert_eq!(cur_sub_sid(ps), 4);
            assert!(!crate::player::sidecar::selected());
        },
    );
}

/// subtitles-osd slice: Prefer External Subtitles on, `Always` ranks the preferred language's
/// external SubRip ahead of the embedded one and switches it on as a sidecar.
#[test]
#[cfg(feature = "devtriggers")]
fn always_takes_the_external_track_under_prefer_external_subtitles() {
    resolve_item_prepared(
        playback_info(true, "mkv", REMEMBERED_STREAMS, None),
        remembered_item(""),
        user_config(None, true, Some("pol"), "Always"),
        || {
            let session = crate::catalog::session::TempSession::new("prefer-external-subtitles");
            assert!(crate::catalog::session::ui_prefs::save(|p| p.prefer_external_subtitles = true));
            session
        },
        |plan, _| assert_eq!(plan.sub_render_ordinal, None, "not the embedded twin"),
        |ps| {
            assert_eq!(cur_sub_sid(ps), 5);
            assert!(crate::player::sidecar::selected(), "drawn from the server's file");
        },
    );
}

// ---- what the reports say about subtitles -----------------------------------------------------
// The server stores every `SubtitleStreamIndex` a report carries (`RememberSubtitleSelections`,
// `SessionManager.UpdatePlaybackSettings`) and serves a stored -1 as the film's remembered Off on
// every client. So -1 is sent only for an Off somebody chose; a film that simply played without a
// subtitle says nothing.

/// Resolve the cached film under `configure`, install it, report the start, one progress, the
/// app-switch park and the stop, and return each report's `SubtitleStreamIndex` (`None`: not sent).
fn reported_subtitles(
    subs: Vec<crate::metadata::Stream>,
    configure: impl FnOnce(&mut ResolveEnv),
) -> Vec<Option<serde_json::Value>> {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    assert!(nj_net::net::global_init() && crate::curlio::available());
    crate::player::reset_subtitle();
    let lb = JfLoopback::start(playback_info(true, "mkv", HEVC_EAC3, None), default_user());
    let rk = jf_rk();
    let mut env = ResolveEnv::snapshot(&ps, crate::stores::metadata::MetadataStore::default().view(), lb.sid, &rk);
    env.cached_item = Some(jf_item(lb.sid, eac3_only(), subs));
    configure(&mut env);
    let plan = build_stream(&rk, &jf_part(), "hevc", "eac3", &env);
    apply_plan(&mut ps, plan, &rk);
    let lease = begin_timeline_reporting(&ps).expect("a timeline lease");
    assert!(report_timeline(&lease, crate::catalog::TimelineState::Playing, 1_000, 7_200_000));
    assert!(report_timeline(&lease, crate::catalog::TimelineState::Playing, 11_000, 7_200_000));
    report_parked(&mut ps, crate::catalog::TimelineState::Paused, 12_000_000_000, 7_200_000_000_000);
    scrobble_stop(&mut ps, Some((rk.clone(), 12_000, 7_200_000)), None, true);
    drain_scrobble();
    let seen = lb.finish();
    crate::player::reset_subtitle();
    reset_session(&mut ps);
    install_active_encoder("");
    let reports: Vec<_> = seen.iter().filter(|r| r.line.starts_with("POST /Sessions/Playing")).collect();
    assert_eq!(reports.len(), 4, "start, progress, park, stop: {seen:?}");
    reports.iter().map(|r| r.json().get("SubtitleStreamIndex").cloned()).collect()
}

/// A film with no subtitle to show, and nobody choosing Off, reports no subtitle at all: a -1
/// would be stored as this film's Off for every client, so the subtitle added to it later would
/// never come on by itself.
#[test]
#[cfg(feature = "devtriggers")]
fn a_film_played_without_a_subtitle_nobody_turned_off_reports_none() {
    assert_eq!(reported_subtitles(Vec::new(), |_| {}), [None, None, None, None]);
    // A retry of such a playback carries its "no subtitle" as `Some(0)`, which is not a choice.
    let retried = reported_subtitles(vec![jf_track(2, "srt", 0, "eng", true)], |env| env.subtitle_override = Some(0));
    assert_eq!(retried, [None, None, None, None]);
}

/// The server's pick is a track this TV cannot draw (an external image subtitle): nothing is shown,
/// and nothing is reported either. A -1 would overwrite the server's pick with Off everywhere.
#[test]
#[cfg(feature = "devtriggers")]
fn an_undrawable_server_pick_is_not_reported_as_off() {
    let sup = crate::metadata::Stream {
        id: 6,
        index: 5,
        lang_code: "pol".into(),
        codec: "pgssub".into(),
        external: true,
        selected: true,
        key: format!("/Videos/{JF_GUID}/{JF_GUID}/Subtitles/5/0/Stream.sup"),
        ..Default::default()
    };
    assert_eq!(reported_subtitles(vec![sup], |_| {}), [None, None, None, None]);
}

/// An Off somebody chose is reported as one: before play on the Detail page, or remembered by the
/// server (which a film started from it must keep saying, or the next report would forget it).
#[test]
#[cfg(feature = "devtriggers")]
fn a_chosen_or_remembered_off_is_reported_as_minus_one() {
    let srt = || vec![jf_track(2, "srt", 0, "eng", true)];
    let off = Some(serde_json::json!(-1));
    let chosen = reported_subtitles(srt(), |env| {
        env.sub_sid = 0;
        env.subtitle_override = Some(0);
        env.subtitle_off = true;
    });
    assert_eq!(chosen, [off.clone(), off.clone(), off.clone(), off.clone()]);
    let remembered = reported_subtitles(srt(), |env| {
        env.cached_item.as_mut().expect("cached").subs_off = true;
    });
    assert_eq!(remembered, [off.clone(), off.clone(), off.clone(), off]);
}
