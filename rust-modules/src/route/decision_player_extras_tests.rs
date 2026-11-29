//! player-extras slice: what a Ghost Mode playback and a Local Intros intro tell the server, and the
//! order a film's intros play in (`docs/litefin-settings.md` 4, 6 and 11).
use super::test_support::*;
use super::test_support::apply_plan;
use super::*;

fn request(rk: &str, sid: ServerId) -> PlaybackRequest {
    PlaybackRequest {
        sid,
        rk: rk.into(),
        part: String::new(),
        vcodec: "h264".into(),
        acodec: "aac".into(),
        title: rk.into(),
        ctx: String::new(),
        preview: false,
        tracks: None,
        ghost: false,
        preroll: Preroll::None,
    }
}

fn rows(rks: &[&str]) -> Vec<crate::catalog::QueueRow> {
    rks.iter()
        .map(|rk| crate::catalog::QueueRow { rk: rk.to_string(), part: format!("/parts/{rk}"), ..Default::default() })
        .collect()
}

/// Every write a loopback saw: the `/Sessions/Playing*` reports and the watched marks.
fn writes(lb: &JfLoopback) -> Vec<String> {
    lb.seen()
        .into_iter()
        .map(|r| r.line)
        .filter(|l| l.starts_with("POST /Sessions/Playing") || l.contains("/UserPlayedItems/"))
        .collect()
}

/// **Ghost Mode tells the server nothing, and the next playback is told as ever.** A session whose
/// request was a ghost's starts no reporter (`/Sessions/Playing`, `/Progress`), parks without a
/// paused report, and stops without a `Stopped` or a watched mark, finished or not; an intro's
/// session is withheld the same way. The very next session, an ordinary one of the same item,
/// reports its start, its park, its stop and its mark.
#[test]
#[cfg(feature = "devtriggers")]
fn a_ghost_or_intro_session_reports_nothing_and_the_next_playback_reports() {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    assert!(nj_net::net::global_init() && crate::curlio::available());
    drain_scrobble();
    reset_player_control_for_test(&ps);
    let server = JfLoopback::start(String::new(), user_config(None, true, None, "Default"));
    let rk = jf_rk();
    let play = |ps: &mut PlaybackSession, request: PlaybackRequest| {
        ps.request = Some(request);
        apply_plan(ps, Plan { sid: server.sid, sess: "logical".into(), url: "https://example.invalid/f.mkv".into(), ..Default::default() }, &rk);
        install_active_encoder("");
        let lease = begin_timeline_reporting(ps);
        report_parked(ps, crate::catalog::TimelineState::Paused, 30_000_000_000, 60_000_000_000);
        drain_scrobble();
        ps.finished = true;
        scrobble_stop(ps, Some((rk.clone(), 59_000, 60_000)), None, true);
        drain_scrobble();
        reset_player_control_for_test(ps);
        lease.is_some()
    };
    let ghost = PlaybackRequest { ghost: true, ..request(&rk, server.sid) };
    assert!(!play(&mut ps, ghost), "a ghost starts no reporter");
    assert!(is_ghost(&ps) && reports_withheld(&ps));
    assert!(writes(&server).is_empty(), "Ghost Mode: no start, progress, park, stop or watched mark: {:?}", server.seen());
    let intro = PlaybackRequest { preroll: Preroll::Intro { then: vec![request("film", server.sid)] }, ..request(&rk, server.sid) };
    assert!(!play(&mut ps, intro), "an intro starts no reporter");
    assert!(is_intro(&ps) && !is_ghost(&ps));
    assert!(writes(&server).is_empty(), "an intro writes nothing for itself: {:?}", server.seen());

    assert!(play(&mut ps, request(&rk, server.sid)), "the next playback reports again");
    assert!(!reports_withheld(&ps));
    let seen = writes(&server);
    for line in ["POST /Sessions/Playing ", "POST /Sessions/Playing/Stopped ", "POST /UserPlayedItems/"] {
        assert!(seen.iter().any(|l| l.starts_with(line)), "{line} missing: {seen:?}");
    }
    let _ = server.finish();
    reset_session(&mut ps);
    reset_player_control_for_test(&ps);
}

/// A film's intros play first, in the server's order, each an intro of the film's (its Ghost Mode
/// carried), and the film follows as the request it was, asking for no intros again; no intros is
/// straight to the film.
#[test]
fn a_films_intros_play_first_in_order_and_the_film_follows_them() {
    let film = PlaybackRequest { preroll: Preroll::Ask, ghost: true, ..request("film", ServerId::from_raw(0)) };
    let first = preroll_of(&film, &rows(&["a", "b"])).expect("intros");
    assert_eq!((first.rk.as_str(), first.ctx.as_str(), first.ghost), ("a", crate::metadata::INTRO_CONTEXT, true));
    assert_eq!(first.title, nj_platform::i18n::msg::player_extras_intro(), "an intro with no name of its own");
    assert!(crate::metadata::context_omits_queue_continuous(&first.ctx), "an intro's end is no Up Next");
    let second = preroll_next(&first).expect("the second intro");
    assert_eq!(second.rk, "b");
    assert!(matches!(&second.preroll, Preroll::Intro { then } if then.len() == 1));
    let last = preroll_next(&second).expect("the film");
    assert_eq!(last, PlaybackRequest { preroll: Preroll::None, ..film.clone() }, "the film itself, asking nothing again");
    assert!(preroll_next(&last).is_none(), "nothing plays after the film");
    assert!(preroll_of(&film, &[]).is_none(), "no intros: straight to the film");
    assert!(preroll_of(&film, &rows(&[""])).is_none(), "a row with no item is no intro");
}

/// A film's landing that carries its intros installs nothing and asks for the first intro at once,
/// with the rest and the film behind it; the film's own resolve waits for them.
#[test]
fn a_landing_with_intros_plays_the_first_and_installs_nothing() {
    let mut ps = PlaybackSession::IDLE;
    let _g = nj_base::testlock::serial();
    reset_session(&mut ps);
    reset_player_control_for_test(&ps);
    ps.request = Some(PlaybackRequest { preroll: Preroll::Ask, ..request("film", ServerId::from_raw(0)) });
    PLAY_GEN.store(7, Ordering::SeqCst);
    *PLAY_SLOT.lock().unwrap_or_else(|e| e.into_inner()) = Some(PlayLanding {
        gen: 7,
        trace_generation: 1,
        contract_revision: desired_contract_revision(),
        plan: Plan { intros: rows(&["a"]), ..Default::default() },
        rk: "film".into(),
    });
    assert_eq!(pump_play(&mut ps, &mut crate::stores::metadata::MetadataStore::default()), None, "nothing to start");
    assert!(!has_url(&ps), "the film's landing installs no stream");
    let asked = ps.request.clone().expect("the intro's request");
    assert_eq!(asked.rk, "a");
    assert!(matches!(&asked.preroll, Preroll::Intro { then } if then.len() == 1 && then[0].rk == "film"
        && then[0].preroll == Preroll::None));
    assert!(play_pending(), "the intro resolves");
    cancel_play(&mut ps);
    reset_session(&mut ps);
}

/// The intro on screen ends (or is skipped) into what follows it: the next intro, then the film
/// from its own start; a session that is no intro has nothing to follow.
#[test]
fn an_intro_ends_into_the_film_from_its_start() {
    let mut ps = PlaybackSession::IDLE;
    let _g = nj_base::testlock::serial();
    reset_session(&mut ps);
    reset_player_control_for_test(&ps);
    let mut meta = crate::stores::metadata::MetadataStore::default();
    ps.request = Some(request("film", ServerId::from_raw(0)));
    apply_plan(&mut ps, Plan { sess: "film".into(), ..Default::default() }, "film");
    assert!(!play_after_intro(&mut ps, &mut meta), "a film is no intro");
    let film = PlaybackRequest { preroll: Preroll::Ask, ..request("film", ServerId::from_raw(0)) };
    ps.request = preroll_of(&film, &rows(&["a"]));
    apply_plan(&mut ps, Plan { sess: "intro".into(), ..Default::default() }, "a");
    assert!(is_intro(&ps));
    assert!(play_after_intro(&mut ps, &mut meta));
    let next = ps.request.clone().expect("the film's request");
    assert_eq!((next.rk.as_str(), next.preroll.clone()), ("film", Preroll::None));
    assert_eq!(ps.requested_resume_ns, 0, "the film starts from its start");
    cancel_play(&mut ps);
    reset_session(&mut ps);
}

/// Local Intros asks the film's server with `GET /Items/{id}/Intros?userId=` and reads its
/// `QueryResult` in order, each row the item that plays.
#[test]
#[cfg(feature = "devtriggers")]
fn the_intros_are_the_servers_list_in_its_order() {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    assert!(nj_net::net::global_init() && crate::curlio::available());
    let server = JfLoopback::start(String::new(), user_config(None, true, None, "Default"));
    server.answer_intros(r#"{"Items":[{"Id":"11111111111111111111111111111111","Name":"Studio ident","Type":"Video"},
        {"Id":"22222222222222222222222222222222","Name":"Cinema rules","Type":"Video"}],"TotalRecordCount":2}"#);
    let client = crate::catalog::client_for(server.sid).expect("loopback registered");
    let intros = client.intros(&jf_rk());
    let titles: Vec<&str> = intros.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(titles, ["Studio ident", "Cinema rules"]);
    assert!(intros.iter().all(|r| !r.rk.is_empty() && r.sid == server.sid));
    let seen = server.finish();
    let ask = seen.iter().find(|r| r.line.starts_with(&format!("GET /Items/{JF_GUID}/Intros?"))).expect("asked");
    assert_eq!(query_param(&ask.line, "userId"), Some("user-loopback"), "{}", ask.line);
    reset_session(&mut ps);
}

/// **A resume that Resume Rewind takes back to the start is still a resume.** With Local Intros
/// on and a 30 s rewind, a film saved at 20 s starts at 0 and its resolve asks the server for its
/// intros, but plays none: the film's own user data says it is a resume, and the film is the plan.
/// The same film saved at nothing (or under the 10 s a resume needs) plays its intros first, and
/// so does Play from Start on it saved at 40 min, which a rewind could not have taken back to 0.
#[test]
#[cfg(feature = "devtriggers")]
fn a_resume_rewound_to_the_start_plays_no_intros() {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    let _session = crate::catalog::session::TempSession::new("intros-rewound-resume");
    assert!(crate::catalog::session::ui_prefs::save(|p| {
        p.local_intros = true;
        p.resume_rewind = crate::catalog::session::ResumeRewind::S30;
    }));
    assert!(nj_net::net::global_init() && crate::curlio::available());
    reset_player_control_for_test(&ps);
    let url = format!("/videos/{JF_GUID}/stream.mkv?VideoCodec=h264&AudioCodec=aac&TranscodeReasons=VideoCodecNotSupported&PlaySessionId=ps-loopback");
    let server = JfLoopback::start(playback_info(false, "mkv", "", Some(&url)), user_config(None, true, None, "Default"));
    server.answer_intros(r#"{"Items":[{"Id":"11111111111111111111111111111111","Name":"Studio ident","Type":"Video"}],"TotalRecordCount":1}"#);
    let mut meta = crate::stores::metadata::MetadataStore::default();
    let rk = jf_rk();
    for (saved_ms, intros) in [(20_000i64, 0usize), (0, 1), (5_000, 1), (2_400_000, 1)] {
        server.answer_item(&format!(r#"{{"Id":"{JF_GUID}","Name":"Film","Type":"Movie","RunTimeTicks":72000000000,
            "UserData":{{"PlaybackPositionTicks":{},"Played":false}}}}"#, saved_ms * 10_000));
        // a film saved at 40 min resumes past 0, so a start at 0 is its Play from Start
        let start = if saved_ms > 60_000 { 0 } else { crate::metadata::resume_ns(saved_ms, 7_200_000) };
        assert_eq!(start, 0, "premise: saved at {saved_ms} ms, the play starts at 0");
        assert!(request_play(&mut ps, &mut meta, server.sid, &rk, "/part.mkv", "h264", "aac", "Film", "", start));
        assert_eq!(ps.request.as_ref().map(|r| r.preroll.clone()), Some(Preroll::Ask), "premise: it asks for its intros");
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        let landed = loop {
            if let Some(n) = PLAY_SLOT.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|l| l.plan.intros.len()) {
                break Some(n);
            }
            if std::time::Instant::now() > until { break None; }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!(landed, Some(intros), "saved at {saved_ms} ms");
        cancel_play(&mut ps);
        reset_player_control_for_test(&ps);
    }
    let _ = server.finish();
    reset_session(&mut ps);
}

/// **A Ghost Mode playback's and an intro's encoder ends with the `DELETE` alone.** On a server
/// that refuses `DELETE /Videos/ActiveEncodings` (405, a proxy that rejects the method) an ordinary
/// playback's encoder is ended with a `Failed` stop; a ghost's and an intro's get no stop of any
/// kind, and an encoder replacing theirs inherits that.
#[test]
#[cfg(feature = "devtriggers")]
fn a_ghosts_encoder_ends_with_no_stop_on_a_server_without_its_delete() {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    assert!(nj_net::net::global_init() && crate::curlio::available());
    drain_scrobble();
    reset_player_control_for_test(&ps);
    let url = format!("/videos/{JF_GUID}/stream.mkv?VideoCodec=h264&AudioCodec=aac&TranscodeReasons=VideoCodecNotSupported&PlaySessionId=ps-loopback");
    let server = JfLoopback::start(playback_info(false, "mkv", "", Some(&url)), user_config(None, true, None, "Default"));
    server.refuse_delete();
    let rk = jf_rk();
    let film = || request(&rk, server.sid);
    let stop = |ps: &mut PlaybackSession, request: PlaybackRequest, encoder: &str| {
        negotiate_jf_session(server.sid, &rk, encoder, Default::default());
        ps.request = Some(request);
        apply_plan(ps, Plan { sid: server.sid, sess: encoder.into(), tsession: encoder.into(),
            url: "https://example.invalid/t.mkv".into(), ..Default::default() }, &rk);
        install_active_encoder(encoder);
        scrobble_stop(ps, Some((rk.clone(), 1_000, 60_000)), None, false);
        drain_scrobble();
        reset_player_control_for_test(ps);
    };
    stop(&mut ps, PlaybackRequest { ghost: true, ..film() }, "jf-ghost");
    stop(&mut ps, PlaybackRequest { preroll: Preroll::Intro { then: vec![film()] }, ..film() }, "jf-intro");
    // a seek's replacement of a ghost's encoder: the old one's end, then the new one's
    negotiate_jf_session(server.sid, &rk, "jf-ghost-seek", Default::default());
    ps.request = Some(PlaybackRequest { ghost: true, ..film() });
    apply_plan(&mut ps, Plan { sid: server.sid, sess: "jf-ghost-seek".into(), tsession: "jf-ghost-seek".into(),
        url: "https://example.invalid/t.mkv".into(), ..Default::default() }, &rk);
    let client = crate::catalog::client_for(server.sid).expect("loopback registered");
    let spec = transcode_spec(&rk, "jf-ghost-seek-2", "jf-ghost-seek-2", "jf-ghost-seek",
        crate::catalog::TranscodeOffset::from_seconds(30), 0, 0, Default::default(), nj_platform::devcaps::caps());
    assert!(matches!(client.transcode(&spec), crate::catalog::Negotiation::Playable(_)));
    assert!(!client.transcode_stop("jf-ghost-seek") && !client.transcode_stop("jf-ghost-seek-2"), "405: not ended");
    let seen = server.seen();
    assert_eq!(seen.iter().filter(|r| r.line.starts_with("DELETE /Videos/ActiveEncodings?")).count(), 4,
        "each encoder's DELETE was tried: {seen:?}");
    assert!(writes(&server).is_empty(), "no stop of any kind: {seen:?}");

    stop(&mut ps, film(), "jf-plain");
    assert!(writes(&server).iter().any(|l| l.starts_with("POST /Sessions/Playing/Stopped")),
        "an ordinary playback's encoder is ended with the Failed stop: {:?}", server.seen());
    let _ = server.finish();
    reset_session(&mut ps);
    reset_player_control_for_test(&ps);
}

/// **Instant Playback with Local Intros on.** A film that asks for its intros takes the details
/// page's prewarmed answer once it knows it has none, as a plain Play takes it at the press; an
/// intro never takes it, so with intros it waits in the slot for the film's own request.
#[test]
fn a_film_asking_for_intros_keeps_the_prewarm_for_itself() {
    use crate::route::prewarm as pw;
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    let _session = crate::catalog::session::TempSession::new("intros-prewarm");
    assert!(crate::catalog::session::ui_prefs::save(|p| p.local_intros = true));
    pw::reset_for_test();
    let mut meta = crate::stores::metadata::MetadataStore::default();
    let sid = unregistered_sid();
    let file = || {
        let key = pw::AskKey {
            sid, rk: "rk".into(), media_source_id: None, audio_index: None, subtitle_index: None, start_ticks: 0,
            ceiling: None, direct_play: true, video_copy: true, forced: false, caps: nj_platform::devcaps::caps().clone(),
            profile: String::new(), prefs: Default::default(),
        };
        let gen = pw::begin(sid, "rk");
        assert!(pw::land(gen, pw::Prewarmed::new(key, "s".into(), crate::catalog::Negotiated::default())).is_none());
    };
    let landed = || {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while PLAY_SLOT.lock().unwrap_or_else(|e| e.into_inner()).is_none() && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(PLAY_SLOT.lock().unwrap_or_else(|e| e.into_inner()).is_some(), "the resolve landed");
    };
    file();
    assert!(request_play(&mut ps, &mut meta, sid, "rk", "/part.mkv", "hevc", "ac3", "Film", "", 0));
    assert_eq!(ps.request.as_ref().map(|r| r.preroll.clone()), Some(Preroll::Ask), "premise: it asks for its intros");
    landed();
    assert!(!pw::occupied(), "no intros: the film took it");
    cancel_play(&mut ps);
    file();
    let film = PlaybackRequest { preroll: Preroll::None, ..request("rk", sid) };
    let intro = preroll_of(&film, &rows(&["a"])).expect("an intro");
    assert!(request_play_inner(&mut ps, &mut meta, intro, 0, None, None, false));
    landed();
    assert!(pw::ready(), "an intro leaves it for the film");
    cancel_play(&mut ps);
    assert!(!play_pending());
    reset_session(&mut ps);
    pw::reset_for_test();
}

/// **The Ghost Mode badge and the carry read the request**, not the last landing: a ghost's next
/// episode (Up Next, the episode controls) is a ghost from its press, and an ordinary play pressed
/// after a ghost is none from its press, though the ghost's session is still the one landed.
#[test]
fn a_ghosts_next_episode_is_one_and_an_ordinary_play_after_it_is_none_from_the_press() {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    let _session = crate::catalog::session::TempSession::new("ghost-carry");
    reset_player_control_for_test(&ps);
    let mut meta = crate::stores::metadata::MetadataStore::default();
    let sid = unregistered_sid();
    ps.request = Some(PlaybackRequest { ghost: true, ..request("1", sid) });
    apply_plan(&mut ps, Plan { sid, sess: "ghost".into(), ..Default::default() }, "1");
    assert!(is_ghost(&ps) && reports_withheld(&ps));
    let next = UpNext { rk: "2".into(), part: "/p2".into(), ep_title: "Two".into(), ..Default::default() };
    assert!(request_play_up_next(&mut ps, &mut meta, next, "S01 E02", 0));
    assert!(is_ghost(&ps), "the next episode of a ghost is one");
    cancel_play(&mut ps);
    assert!(request_play(&mut ps, &mut meta, sid, "3", "/p3", "h264", "aac", "Film", "", 0));
    assert!(!is_ghost(&ps), "an ordinary play shows no badge while it resolves");
    assert!(reports_withheld(&ps), "premise: the ghost's own session is still the landed one");
    cancel_play(&mut ps);
    reset_session(&mut ps);
}

/// An intro whose resolve was refused or lost, which may land no session of its own, still goes
/// on to what follows it.
#[test]
fn an_intro_that_landed_nothing_still_goes_on_to_the_film() {
    let mut ps = PlaybackSession::IDLE;
    let _g = nj_base::testlock::serial();
    reset_session(&mut ps);
    reset_player_control_for_test(&ps);
    let mut meta = crate::stores::metadata::MetadataStore::default();
    let film = PlaybackRequest { preroll: Preroll::Ask, ..request("film", ServerId::from_raw(0)) };
    ps.request = preroll_of(&film, &rows(&["a"]));
    assert!(is_intro(&ps) && !ps.resolved_as_intro, "premise: the intro's request, nothing landed");
    assert!(play_after_intro(&mut ps, &mut meta));
    assert_eq!(ps.request.as_ref().map(|r| (r.rk.as_str(), r.preroll.clone())), Some(("film", Preroll::None)));
    assert!(!is_intro(&ps), "the film's header from its press");
    cancel_play(&mut ps);
    reset_session(&mut ps);
}
