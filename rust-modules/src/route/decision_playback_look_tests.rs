//! playback-look slice: what the app asks of Jellyfin with every Playback and Subtitles row at
//! its default, pinned byte for byte against the asks every build before those rows sent
//! (`tests/fixtures/playback-look/defaults.json`, captured on the tree the rows were added to).
//!
//! Two halves: the DeviceProfile over a matrix of capability fixtures and profile asks, and the
//! whole PlaybackInfo request body of real plans over the loopback server. Set
//! `NJ_PLAYBACK_LOOK_BLESS=1` to rewrite the fixture; a change to it is a change to what every
//! default install asks of its server.
use super::*;
use super::test_support::*;
use crate::catalog::session::{ForceState, PgsMode, SubtitleBurnIn, TrueHdForce, UiPrefs};
use nj_platform::devcaps::{dv::DvCapability, hdr::HdrCapability, Caps};
use serde_json::Value;

const HEVC_EAC3: &str = r#"{"Type":"Video","Codec":"hevc","Index":0},{"Type":"Audio","Codec":"eac3","Index":1,"Channels":6}"#;

fn fixture_path() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/fixtures/playback-look/defaults.json")
}

/// The capability sets the profile tests already use, and the ones each force row moves.
fn devices() -> Vec<(&'static str, Caps)> {
    let assumed = Caps::assumed();
    let mut dts = Caps::assumed();
    dts.audio = "aac,ac3,eac3,dts".into();
    dts.audio_channels.insert("dts".into(), 6);
    let mut vp9_av1 = Caps::assumed();
    vp9_av1.vp9 = true;
    vp9_av1.vp9_row = (3840, 2160, 60);
    vp9_av1.vp9_bit_depth = 10;
    vp9_av1.av1 = true;
    vp9_av1.av1_row = (1920, 1080, 60);
    let mut no_hevc = Caps::assumed();
    no_hevc.hevc = false;
    no_hevc.hevc_max = (1920, 1088);
    no_hevc.audio = "aac,ac3".into();
    let mut converter = Caps::assumed();
    converter.audio_converter = true;
    converter.audio_channels.insert("ac3".into(), 6);
    let refused = converter.without_audio("eac3", 6);
    vec![("assumed", assumed), ("dts", dts), ("vp9_av1", vp9_av1), ("no_hevc", no_hevc), ("converter", converter),
        ("refused_eac3", refused)]
}

fn asks() -> Vec<(&'static str, crate::jf::playback::ProfileAsk)> {
    use crate::jf::playback::ProfileAsk;
    let ask = |direct, forced, burn, hls, embed_bitmap| ProfileAsk { direct, forced, ceiling: None, burn, hls, embed_bitmap };
    vec![("direct", ask(true, false, false, None, true)), ("forced", ask(true, true, false, None, true)),
        ("convert", ask(false, false, false, None, true)), ("sidecar", ask(false, false, false, None, false)),
        ("hls", ask(false, false, false, Some(2), true)), ("burn", ask(false, false, true, None, true))]
}

/// One negotiation's profile under `prefs`, as the negotiation builds it: the attempt's forced
/// capabilities (`start_caps`, `Capabilities::for_attempt`) and the composed profile.
fn profile_under(prefs: &UiPrefs, device: &Caps, dv: DvCapability, hdr: HdrCapability, ask: &crate::jf::playback::ProfileAsk) -> Value {
    use crate::catalog::capabilities::{forced_dv, forced_hdr, with_forces, Capabilities};
    let device = with_forces(device.clone(), prefs);
    let caps = Capabilities::of(&device, forced_dv(dv, prefs)).with_hdr(forced_hdr(hdr, prefs));
    crate::jf::playback::negotiation_profile(&caps, ask, prefs)
}

/// One negotiation's profile at the default settings.
fn profile(device: &Caps, dv: DvCapability, hdr: HdrCapability, ask: &crate::jf::playback::ProfileAsk) -> Value {
    profile_under(&UiPrefs::default(), device, dv, hdr, ask)
}

fn profiles() -> Vec<(String, Value)> {
    let mut out = Vec::new();
    for (name, device) in devices() {
        for (ask_name, ask) in asks() {
            out.push((format!("{name}/{ask_name}"), profile(&device, DvCapability::Unknown, HdrCapability::Unknown, &ask)));
        }
    }
    let direct = &asks()[0].1;
    for (name, device) in devices().into_iter().filter(|(n, _)| matches!(*n, "assumed" | "vp9_av1")) {
        for (panel, dv, hdr) in [("dv_hdr", DvCapability::Supported, HdrCapability::Supported),
            ("sdr", DvCapability::Unsupported, HdrCapability::Unsupported), ("hdr", DvCapability::Unknown, HdrCapability::Supported)] {
            out.push((format!("{name}/{panel}/direct"), profile(&device, dv, hdr, direct)));
        }
    }
    out
}

/// The PlaybackInfo body one direct-play-capable plan sends for the loopback 4K HEVC item, with
/// `subs` on the item and the server's answer `info`, at the default settings.
fn planned_ask(info: String, subs: Vec<crate::metadata::Stream>) -> Value {
    planned_ask_under(&UiPrefs::default(), |_| {}, info, subs)
}

/// The PlaybackInfo body a conversion of the loopback item sends under `contract`, subtitle `sub`.
fn converted_ask(contract: crate::catalog::EncodeContract, sub: i64) -> Value {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    assert!(nj_net::net::global_init() && crate::curlio::available());
    let streams = format!(r#"{HEVC_EAC3},{{"Type":"Subtitle","Codec":"subrip","Index":2,"IsTextSubtitleStream":true}}"#);
    let url = format!("/videos/{JF_GUID}/stream.mkv?VideoCodec=h264&AudioCodec=aac&TranscodeReasons=VideoCodecNotSupported&PlaySessionId=ps-loopback");
    let lb = JfLoopback::start(playback_info(false, "mkv", &streams, Some(&url)), user_config(None, true, None, "Default"));
    let client = crate::catalog::client_for(lb.sid).expect("loopback registered");
    let rk = jf_rk();
    let caps = crate::catalog::capabilities::start_caps();
    let spec = transcode_spec(&rk, "jf-look", "jf-look", "", crate::catalog::TranscodeOffset::from_seconds(60), 2, sub, contract, &caps);
    let _ = client.transcode(&spec);
    playback_info_body(&lb.finish())
}

fn plans() -> Vec<(String, Value)> {
    let pgs = crate::metadata::Stream { id: 3, index: 2, lang_code: "eng".into(), codec: "pgs".into(), selected: true,
        ..Default::default() };
    let pgs_streams = format!(r#"{HEVC_EAC3},{{"Type":"Subtitle","Codec":"PGSSUB","Index":2}}"#);
    let hls = crate::catalog::EncodeContract {
        delivery: crate::catalog::TranscodeDelivery::FixedHls { seconds_per_segment: 2 },
        ceiling: Some(crate::catalog::Ceiling { max_kbps: 4000, max_w: 1280, max_h: 720 }),
        ..Default::default()
    };
    vec![
        ("direct".into(), planned_ask(playback_info(true, "mkv", HEVC_EAC3, None), Vec::new())),
        ("direct_pgs".into(), planned_ask(playback_info(true, "mkv", &pgs_streams, None), vec![pgs])),
        ("convert".into(), converted_ask(crate::catalog::EncodeContract { no_video_copy: true, ..Default::default() }, 0)),
        ("convert_subrip".into(), converted_ask(crate::catalog::EncodeContract { remux: true, ..Default::default() }, 3)),
        ("hls".into(), converted_ask(hls, 0)),
    ]
}

/// Every name with its value on one line, so a change reads as the lines it moved.
fn render(section: &[(String, Value)]) -> String {
    section.iter().map(|(name, v)| format!("    {}: {}", Value::from(name.as_str()), v)).collect::<Vec<_>>().join(",\n")
}

#[test]
fn the_defaults_ask_jellyfin_exactly_what_every_build_before_the_playback_rows_asked() {
    let _boot = nj_platform::devcaps::caps_on_this_thread_for_test(Caps::assumed());
    let got = format!("{{\n  \"profiles\": {{\n{}\n  }},\n  \"plans\": {{\n{}\n  }}\n}}\n", render(&profiles()), render(&plans()));
    if std::env::var_os("NJ_PLAYBACK_LOOK_BLESS").is_some() {
        std::fs::create_dir_all(fixture_path().parent().unwrap()).unwrap();
        std::fs::write(fixture_path(), &got).unwrap();
    }
    let want = std::fs::read_to_string(fixture_path()).expect("the pinned defaults");
    for (got, want) in got.lines().zip(want.lines()) {
        assert_eq!(got, want, "a default changed what is asked of the server");
    }
    assert_eq!(got.lines().count(), want.lines().count());
}

// ---- each row away from its default changes what is asked of the server ----

fn device(name: &str) -> Caps {
    devices().into_iter().find(|(n, _)| *n == name).expect("a fixture").1
}

fn with(edit: impl FnOnce(&mut UiPrefs)) -> UiPrefs {
    let mut prefs = UiPrefs::default();
    edit(&mut prefs);
    prefs
}

/// The direct-play ask's profile on fixture `name` under `prefs`, panel probes unmeasured.
fn direct_under(prefs: &UiPrefs, name: &str) -> Value {
    profile_under(prefs, &device(name), DvCapability::Unknown, HdrCapability::Unknown, &asks()[0].1)
}

fn dp(p: &Value, lane: &str) -> Vec<String> {
    p["DirectPlayProfiles"][0][lane].as_str().unwrap().split(',').map(str::to_owned).collect()
}

fn channel_limit(p: &Value, codec: &str) -> Option<String> {
    p["CodecProfiles"].as_array().unwrap().iter().find(|r| r["Type"] == "VideoAudio" && r["Codec"] == codec)
        .map(|r| r["Conditions"][0]["Value"].as_str().unwrap().to_string())
}

#[test]
fn each_video_force_state_advertises_or_withholds_its_codec() {
    let hevc = |state, name| direct_under(&with(|p| p.force_hevc = state), name);
    assert_eq!(dp(&hevc(ForceState::Auto, "no_hevc"), "VideoCodec"), ["h264"], "Auto: the probe");
    assert_eq!(dp(&hevc(ForceState::Enable, "no_hevc"), "VideoCodec"), ["h264", "hevc"], "Enable over a probe without it");
    let off = hevc(ForceState::Disable, "assumed");
    assert_eq!(dp(&off, "VideoCodec"), ["h264"], "Disable over a probe with it");
    let convert = profile_under(&with(|p| p.force_hevc = ForceState::Disable), &device("assumed"), DvCapability::Unknown,
        HdrCapability::Unknown, &asks()[2].1);
    assert_eq!(convert["TranscodingProfiles"][0]["VideoCodec"], "h264", "nor copied or encoded to");
    // Force Direct Play takes the file as it is: it offers HEVC whatever the table or the force state
    // says, as Litefin's strict direct play declares every codec
    let forced = profile_under(&with(|p| p.force_hevc = ForceState::Disable), &device("assumed"), DvCapability::Unknown,
        HdrCapability::Unknown, &asks()[1].1);
    assert!(dp(&forced, "VideoCodec").contains(&"hevc".into()), "{forced}");
    let rows: [(fn(&mut UiPrefs, ForceState), &str); 2] = [(|p, s| p.force_vp9 = s, "vp9"), (|p, s| p.force_av1 = s, "av1")];
    for (row, codec) in rows {
        let under = |state, name| direct_under(&with(|p| row(p, state)), name);
        assert!(!dp(&under(ForceState::Auto, "assumed"), "VideoCodec").contains(&codec.to_string()), "{codec}: Auto");
        assert!(dp(&under(ForceState::Enable, "assumed"), "VideoCodec").contains(&codec.to_string()), "{codec}: Enable");
        assert!(dp(&under(ForceState::Auto, "vp9_av1"), "VideoCodec").contains(&codec.to_string()), "{codec}: Auto");
        assert!(!dp(&under(ForceState::Disable, "vp9_av1"), "VideoCodec").contains(&codec.to_string()), "{codec}: Disable");
    }
}

#[test]
fn each_audio_force_state_advertises_or_withholds_its_codec() {
    let audio = |prefs: UiPrefs, name| dp(&direct_under(&prefs, name), "AudioCodec");
    // DTS: Enable states the receiver's 7.1, as Litefin's forced passthrough does
    let on = direct_under(&with(|p| p.force_dts = ForceState::Enable), "assumed");
    assert!(dp(&on, "AudioCodec").contains(&"dts".into()) && channel_limit(&on, "dts").as_deref() == Some("8"));
    assert!(!audio(UiPrefs::default(), "assumed").contains(&"dts".into()));
    let off = direct_under(&with(|p| p.force_dts = ForceState::Disable), "dts");
    assert!(!dp(&off, "AudioCodec").contains(&"dts".into()) && channel_limit(&off, "dts").is_none());
    assert_eq!(channel_limit(&direct_under(&UiPrefs::default(), "dts"), "dts").as_deref(), Some("6"), "Auto: the table's row");
    // E-AC3
    assert!(audio(with(|p| p.force_eac3 = ForceState::Enable), "no_hevc").contains(&"eac3".into()));
    assert!(!audio(UiPrefs::default(), "no_hevc").contains(&"eac3".into()));
    let off = profile_under(&with(|p| p.force_eac3 = ForceState::Disable), &device("assumed"), DvCapability::Unknown,
        HdrCapability::Unknown, &asks()[2].1);
    assert!(!off["TranscodingProfiles"][0]["AudioCodec"].as_str().unwrap().contains("eac3"), "nor encoded to: {off}");
    assert!(!audio(with(|p| p.force_eac3 = ForceState::Disable), "assumed").contains(&"eac3".into()));
    // TrueHD: converted to AC-3 on the TV under Auto, the server's to convert under Disable
    assert!(audio(UiPrefs::default(), "converter").contains(&"truehd".into()));
    let off = audio(with(|p| p.force_truehd = TrueHdForce(ForceState::Disable)), "converter");
    assert!(!off.contains(&"truehd".into()) && !off.contains(&"mlp".into()) && off.contains(&"flac".into()), "{off:?}");
    // a stored refusal is evidence Enable does not outrank
    let refused = Caps::assumed().without_audio("eac3", 2);
    let p = profile_under(&with(|p| p.force_eac3 = ForceState::Enable), &refused, DvCapability::Unknown, HdrCapability::Unknown,
        &asks()[0].1);
    assert!(!dp(&p, "AudioCodec").contains(&"eac3".into()), "{p}");
}

/// Opus stays withheld whatever the force rows say: no profile names it.
#[test]
fn no_force_state_offers_opus() {
    for state in ForceState::LADDER {
        let prefs = with(|p| {
            (p.force_hevc, p.force_hdr, p.force_dolby_vision, p.force_av1, p.force_vp9, p.force_dts, p.force_eac3) =
                (state, state, state, state, state, state, state);
        });
        for (name, device) in devices() {
            for (_, ask) in asks() {
                let p = profile_under(&prefs, &device, DvCapability::Supported, HdrCapability::Supported, &ask);
                assert!(!p.to_string().to_ascii_lowercase().contains("opus"), "{name} {state:?}");
            }
        }
    }
}

fn hevc_ranges(prefs: &UiPrefs, dv: DvCapability, hdr: HdrCapability) -> Option<String> {
    let p = profile_under(prefs, &Caps::assumed(), dv, hdr, &asks()[0].1);
    p["CodecProfiles"].as_array().unwrap().iter().find(|r| r["Codec"] == "hevc")
        .map(|r| r["Conditions"][0]["Value"].as_str().unwrap().to_string())
}

#[test]
fn hdr_and_dolby_vision_force_states_move_the_advertised_ranges() {
    use DvCapability as Dv;
    use HdrCapability as Hdr;
    let tokens = |r: Option<String>| r.map(|r| r.split('|').map(str::to_owned).collect::<Vec<_>>());
    assert_eq!(hevc_ranges(&UiPrefs::default(), Dv::Unknown, Hdr::Unknown), None, "Auto over an unmeasured panel: no ranges");
    let hdr_on = tokens(hevc_ranges(&with(|p| p.force_hdr = ForceState::Enable), Dv::Unknown, Hdr::Unknown)).unwrap();
    assert!(hdr_on.contains(&"HDR10".into()) && hdr_on.contains(&"HLG".into()), "{hdr_on:?}");
    assert_eq!(hevc_ranges(&with(|p| p.force_hdr = ForceState::Disable), Dv::Unknown, Hdr::Supported).as_deref(),
        Some("SDR|DOVIWithSDR"), "Disable over an HDR panel: the server tone-maps");
    let dv_on = tokens(hevc_ranges(&with(|p| p.force_dolby_vision = ForceState::Enable), Dv::Unknown, Hdr::Supported)).unwrap();
    assert!(dv_on.contains(&"DOVI".into()), "Enable offers Profile 5 over an unconfirmed probe: {dv_on:?}");
    let dv_off = tokens(hevc_ranges(&with(|p| p.force_dolby_vision = ForceState::Disable), Dv::Supported, Hdr::Supported)).unwrap();
    assert!(!dv_off.contains(&"DOVI".into()) && dv_off.contains(&"DOVIWithHDR10".into()), "base layers stay: {dv_off:?}");
    // the dual-layer rule stays: Dolby Vision forced on adds Profile 5 alone, never an enhancement
    // layer the HDR10 confirmation would refuse
    assert_eq!(hevc_ranges(&with(|p| p.force_dolby_vision = ForceState::Enable), Dv::Unknown, Hdr::Unsupported).as_deref(),
        Some("SDR|DOVI|DOVIWithSDR"));
}

/// The force states reach every gate of an attempt through the two production readers: the
/// attempt's capability snapshot and the Dolby Vision answer the route declares from.
#[test]
fn the_attempt_readers_apply_the_stored_force_states() {
    let _g = nj_base::testlock::serial();
    let _boot = nj_platform::devcaps::caps_on_this_thread_for_test(Caps::assumed());
    let _session = crate::catalog::session::TempSession::new("playback-look-readers");
    let probed = nj_platform::devcaps::dv::capability();
    assert_eq!(*crate::catalog::capabilities::start_caps(), Caps::assumed(), "Auto: the measured value");
    assert_eq!(crate::catalog::capabilities::dv_capability(), probed);
    assert!(crate::catalog::session::ui_prefs::save(|p| {
        p.force_hevc = ForceState::Disable;
        p.force_dolby_vision = ForceState::Disable;
    }));
    assert!(!crate::catalog::capabilities::start_caps().hevc);
    assert_eq!(crate::catalog::capabilities::dv_capability(), DvCapability::Unsupported);
    assert!(crate::catalog::session::ui_prefs::save(|p| p.force_dolby_vision = ForceState::Enable));
    assert_eq!(crate::catalog::capabilities::dv_capability(), DvCapability::Supported);
}

fn subtitle_methods(prefs: &UiPrefs, ask: usize) -> Vec<(String, String)> {
    let p = profile_under(prefs, &Caps::assumed(), DvCapability::Unknown, HdrCapability::Unknown, &asks()[ask].1);
    p["SubtitleProfiles"].as_array().unwrap().iter()
        .map(|s| (s["Format"].as_str().unwrap().to_owned(), s["Method"].as_str().unwrap().to_owned())).collect()
}

#[test]
fn subtitle_delivery_and_the_pgs_engine_change_the_subtitle_method_asked_for() {
    let encoded = |m: &[(String, String)]| m.iter().filter(|(_, how)| how == "Encode").map(|(f, _)| f.clone()).collect::<Vec<_>>();
    for ask in [0, 2] {
        assert!(encoded(&subtitle_methods(&UiPrefs::default(), ask)).is_empty(), "client rendering burns nothing");
        let complex = subtitle_methods(&with(|p| p.subtitle_burn_in = SubtitleBurnIn::Complex), ask);
        let mut burned = encoded(&complex);
        burned.sort();
        assert_eq!(burned, ["ass", "dvbsub", "dvdsub", "pgssub", "ssa"], "ask {ask}");
        assert!(complex.iter().all(|(f, how)| how == "Encode" || !matches!(f.as_str(), "ass" | "ssa" | "pgssub")),
            "a burned format is offered no other way: {complex:?}");
        assert!(complex.iter().any(|(f, how)| f == "srt" && how != "Encode"), "plain text is still drawn");
        let all = subtitle_methods(&with(|p| p.subtitle_burn_in = SubtitleBurnIn::All), ask);
        assert!(all.iter().all(|(_, how)| how == "Encode"), "{all:?}");
        let mut formats: Vec<_> = all.iter().map(|(f, _)| f.clone()).collect();
        let n = formats.len();
        formats.dedup();
        assert_eq!(formats.len(), n, "each format once");
        let pgs = subtitle_methods(&with(|p| p.pgs_mode = PgsMode::Burn), ask);
        let mut burned = encoded(&pgs);
        burned.sort();
        assert_eq!(burned, ["dvbsub", "dvdsub", "pgssub"], "the picture formats, as Litefin's burn");
        assert_eq!(subtitle_methods(&with(|p| p.pgs_mode = PgsMode::Disable), ask), subtitle_methods(&UiPrefs::default(), ask),
            "Disable hides tracks; the profile is the client's");
    }
    let burn = profile_under(&with(|p| p.subtitle_burn_in = SubtitleBurnIn::All), &Caps::assumed(), DvCapability::Unknown,
        HdrCapability::Unknown, &asks()[5].1);
    assert!(burn["SubtitleProfiles"].as_array().unwrap().is_empty(), "an asked burn withdraws every method as before");
}

/// The plan of a direct-play-capable item with its PGS track selected asks for it burned under
/// PGS Subtitle Engine's Burn, and asks for no subtitle under Disable.
#[test]
fn the_pgs_engine_changes_the_plans_subtitle_ask() {
    let pgs = crate::metadata::Stream { id: 3, index: 2, lang_code: "eng".into(), codec: "pgs".into(), selected: true,
        ..Default::default() };
    let streams = format!(r#"{HEVC_EAC3},{{"Type":"Subtitle","Codec":"PGSSUB","Index":2}}"#);
    let ask = |mode| planned_ask_under(&with(|p| p.pgs_mode = mode), |_| {}, playback_info(true, "mkv", &streams, None),
        vec![pgs.clone()]);
    let burn = ask(PgsMode::Burn);
    assert_eq!(burn["SubtitleStreamIndex"], 2);
    let methods = burn["DeviceProfile"]["SubtitleProfiles"].as_array().unwrap().iter()
        .filter(|s| s["Format"] == "pgssub").map(|s| s["Method"].clone()).collect::<Vec<_>>();
    assert_eq!(methods, [serde_json::json!("Encode")], "the server's burn path, and no soft method beside it");
    assert_eq!(ask(PgsMode::Disable)["SubtitleStreamIndex"], -1, "a hidden PGS track is not picked");
    assert_eq!(ask(PgsMode::Client)["SubtitleStreamIndex"], 2);
}

/// [`planned_ask`] with `prefs` stored first and `edit` applied to the plan's environment.
fn planned_ask_under(prefs: &UiPrefs, edit: impl FnOnce(&mut ResolveEnv), info: String,
    subs: Vec<crate::metadata::Stream>) -> Value {
    let mut ps = PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    let _session = crate::catalog::session::TempSession::new("playback-look-plan");
    let prefs = prefs.clone();
    assert!(crate::catalog::session::ui_prefs::save(move |p| *p = prefs));
    assert!(nj_net::net::global_init());
    let lb = JfLoopback::start(info, user_config(None, true, None, "Default"));
    let rk = jf_rk();
    let mut env = ResolveEnv::snapshot(&ps, crate::stores::metadata::MetadataStore::default().view(), lb.sid, &rk);
    let mut track = eac3_track();
    track.id = 2;
    let mut item = fourk_item_with_subs(lb.sid, vec![track], subs);
    item.rk = rk.clone();
    env.cached_item = Some(item);
    env.caps = crate::catalog::capabilities::start_caps();
    edit(&mut env);
    let part = format!("/Videos/{JF_GUID}/stream.mkv?static=true&MediaSourceId={JF_GUID}");
    let _plan = build_stream(&rk, &part, "hevc", "eac3", &env);
    playback_info_body(&lb.finish())
}

/// Force Direct Play plays the file as it is, so no burn row makes its subtitle a burn it has no
/// conversion for: the selected PGS track is still offered as the client draws it.
#[test]
fn force_direct_play_keeps_the_subtitle_the_client_draws_under_every_burn_row() {
    let pgs = crate::metadata::Stream { id: 3, index: 2, lang_code: "eng".into(), codec: "pgs".into(), selected: true,
        ..Default::default() };
    let streams = format!(r#"{HEVC_EAC3},{{"Type":"Subtitle","Codec":"PGSSUB","Index":2}}"#);
    let burns = [("PGS burn-in", with(|p| p.pgs_mode = PgsMode::Burn)),
        ("burn complex", with(|p| p.subtitle_burn_in = SubtitleBurnIn::Complex)),
        ("always burn", with(|p| p.subtitle_burn_in = SubtitleBurnIn::All))];
    for (row, prefs) in &burns {
        assert_eq!(subtitle_methods(prefs, 1), subtitle_methods(&UiPrefs::default(), 1), "the forced profile: {row}");
        let body = planned_ask_under(prefs, |env| env.direct_play_mode = DirectPlayMode::Forced,
            playback_info(true, "mkv", &streams, None), vec![pgs.clone()]);
        assert_eq!(body["SubtitleStreamIndex"], 2);
        let methods = body["DeviceProfile"]["SubtitleProfiles"].as_array().unwrap().iter()
            .filter(|s| s["Format"] == "pgssub").map(|s| s["Method"].clone()).collect::<Vec<_>>();
        assert_eq!(methods, [serde_json::json!("Embed")], "{row}");
    }
}

/// The viewer's pre-play pick of a PGS track (the Details page's Audio & Subtitles chooser) is no
/// pick under PGS Subtitle Engine's Disable, on a direct-play candidate and on a conversion alike:
/// the plan asks for no subtitle. Under Client the pick is asked for as before.
#[test]
fn a_pre_play_pick_of_a_hidden_pgs_track_is_not_asked_for() {
    let pgs = crate::metadata::Stream { id: 3, index: 2, lang_code: "eng".into(), codec: "pgs".into(),
        ..Default::default() };
    let streams = format!(r#"{HEVC_EAC3},{{"Type":"Subtitle","Codec":"PGSSUB","Index":2}}"#);
    for route in [DirectPlayMode::Auto, DirectPlayMode::Disabled] {
        let ask = |mode| planned_ask_under(&with(|p| p.pgs_mode = mode), |env| {
            env.direct_play_mode = route;
            env.sub_sid = 3;
            env.subtitle_override = Some(3);
        }, playback_info(true, "mkv", &streams, None), vec![pgs.clone()]);
        assert_eq!(ask(PgsMode::Client)["SubtitleStreamIndex"], 2, "{route:?}");
        assert_eq!(ask(PgsMode::Disable)["SubtitleStreamIndex"], -1, "{route:?}: a hidden PGS pick plays no subtitle");
    }
}
