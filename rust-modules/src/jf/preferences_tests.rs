use super::*;
use serde_json::json;

const USER: &str = "5c0fe2b1a8d84b0e9f3a6c7d8e9f0a1b";

fn request() -> PreferenceRequest {
    PreferenceRequest { server: "http://10.0.0.2:8096".into(), user_id: USER.into() }
}

fn me(config: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({ "Id": USER, "Name": "alex", "Configuration": config })).unwrap()
}

fn config() -> Value {
    json!({
        "AudioLanguagePreference": "eng",
        "PlayDefaultAudioTrack": true,
        "SubtitleLanguagePreference": "",
        "SubtitleMode": "Smart",
        "RememberAudioSelections": true,
        "RememberSubtitleSelections": true,
        "OrderedViews": ["a", "b"],
        "HidePlayedInLatest": false,
        "CastReceiverId": "F007D354",
    })
}

fn cultures_body() -> Vec<u8> {
    serde_json::to_vec(&json!([
        { "DisplayName": "English", "ThreeLetterISOLanguageName": "eng" },
        { "DisplayName": "French", "ThreeLetterISOLanguageName": "fre" },
        { "DisplayName": "Duplicate English", "ThreeLetterISOLanguageName": "eng" },
        { "DisplayName": "No code", "ThreeLetterISOLanguageName": null },
    ])).unwrap()
}

/// A fake server: answers by path, records every request.
struct Server {
    me: Answer,
    cultures: Answer,
    views: Answer,
    grouping: Answer,
    post: Answer,
    calls: Vec<(Method, String, Option<Value>)>,
}

impl Server {
    fn new(config: Value) -> Self {
        Self { me: Some((200, me(config))), cultures: Some((200, cultures_body())), views: None, grouping: None,
            post: Some((204, Vec::new())), calls: Vec::new() }
    }
    fn send(&mut self, method: Method, path: &str, body: Option<&[u8]>) -> Answer {
        self.calls.push((method, path.to_string(), body.map(|b| serde_json::from_slice(b).unwrap())));
        match (method, path) {
            (Method::Get, "/Users/Me") => self.me.clone(),
            (Method::Get, "/Localization/Cultures") => self.cultures.clone(),
            (Method::Get, p) if p.starts_with("/UserViews/GroupingOptions?") => self.grouping.clone(),
            (Method::Get, p) if p.starts_with("/UserViews?") => self.views.clone(),
            (Method::Post, _) => self.post.clone(),
            _ => None,
        }
    }
    /// The POSTed configurations, oldest first.
    fn posts(&self) -> Vec<Value> {
        self.calls.iter().filter(|(m, ..)| *m == Method::Post).filter_map(|(.., b)| b.clone()).collect()
    }
}

const FILMS: &str = "aaaa0000aaaa0000aaaa0000aaaa0000";
const SHOWS: &str = "bbbb0000bbbb0000bbbb0000bbbb0000";
const KIDS: &str = "cccc0000cccc0000cccc0000cccc0000";

fn views_body() -> Vec<u8> {
    serde_json::to_vec(&json!({ "Items": [
        { "Id": FILMS, "Name": "Films", "CollectionType": "movies" },
        { "Id": "BBBB0000-BBBB-0000-BBBB-0000BBBB0000", "Name": "Shows", "CollectionType": "tvshows" },
        { "Id": KIDS, "Name": "Kids", "CollectionType": "movies" },
        { "Id": FILMS, "Name": "Duplicate", "CollectionType": "movies" },
        { "Id": "", "Name": "No id" },
    ] })).unwrap()
}

fn grouping_body() -> Vec<u8> {
    serde_json::to_vec(&json!([{ "Id": FILMS, "Name": "Films" }, { "Id": KIDS, "Name": "Kids" }])).unwrap()
}

/// The account's whole configuration: the six playback fields, the eight Home and episode ones
/// (each away from the server's default where that tells the read apart), and two keys nothing
/// here edits.
fn full_config() -> Value {
    let mut c = config();
    let more = json!({
        "HidePlayedInLatest": true,
        "OrderedViews": [SHOWS, FILMS],
        "MyMediaExcludes": [KIDS],
        "LatestItemsExcludes": [],
        "EnableNextEpisodeAutoPlay": true,
        "DisplayMissingEpisodes": false,
        "DisplayCollectionsView": false,
        "GroupedFolders": [],
        "EnableLocalPassword": false,
    });
    for (k, v) in more.as_object().unwrap() {
        c[k] = v.clone();
    }
    c
}

fn loaded(config: Value) -> (Server, PreferenceSnapshot) {
    let mut server = Server::new(config);
    server.views = Some((200, views_body()));
    server.grouping = Some((200, grouping_body()));
    let base = load(&mut server).unwrap();
    server.calls.clear();
    (server, base)
}

// A load or save records the account's autoplay switch (`autoplay_off`), which is process-wide:
// each takes the test lock so the tests that read it see only their own.
fn load(server: &mut Server) -> Result<PreferenceSnapshot, PreferenceError> {
    let _serial = nj_base::testlock::serial();
    request().load_with(true, &mut |m, p, b| server.send(m, p, b))
}

fn save(server: &mut Server, base: &PreferenceSnapshot, update: PreferenceUpdate) -> Result<PreferenceSnapshot, PreferenceError> {
    let _serial = nj_base::testlock::serial();
    request().save_with(base, update, &mut |m, p, b| server.send(m, p, b))
}

/// Issue #41: a Jellyfin sign-in has no plex.tv credential, so the Audio & Subtitles page could
/// never capture a request and showed an error on every load and every Retry.
#[test]
fn a_jellyfin_sign_in_can_capture_a_preference_request() {
    let _serial = nj_base::testlock::serial();
    let origin = crate::catalog::Origin::parse("http://10.0.0.2:8096").unwrap();
    let mut stored = super::super::store::Stored::new(&origin, &Default::default());
    stored.token = "jf-token".into();
    stored.user_id = USER.into();
    super::super::store::set_live(Some(stored));
    let captured = PreferenceRequest::capture();
    let current = captured.as_ref().is_some_and(PreferenceRequest::is_current);
    super::super::store::set_live(None);
    assert!(captured.is_some(), "a signed-in Jellyfin user must be able to load the page");
    assert!(current);
    assert!(PreferenceRequest::capture().is_none(), "nobody signed in: nothing to load");
}

#[test]
fn a_load_reads_the_four_fields_and_the_servers_languages() {
    let mut server = Server::new(config());
    let snapshot = load(&mut server).unwrap();
    let p = &snapshot.preferences;
    assert_eq!(p.audio_language.as_deref(), Some("eng"));
    assert!(p.play_default_audio_track);
    assert_eq!(p.subtitle_language, None, "an empty language is unset");
    assert_eq!(p.subtitle_mode, SubtitleMode::Smart);
    assert_eq!(*p.cultures, vec![
        Culture { code: "eng".into(), name: "English".into() },
        Culture { code: "fre".into(), name: "French".into() },
    ], "named, coded and de-duplicated, in the server's order");
    assert!(server.calls.iter().all(|(m, ..)| *m == Method::Get), "a load writes nothing");
}

#[test]
fn a_load_refuses_an_answer_about_another_user() {
    let mut server = Server::new(config());
    server.me = Some((200, serde_json::to_vec(&json!({ "Id": "someone-else", "Configuration": config() })).unwrap()));
    assert_eq!(load(&mut server).unwrap_err(), PreferenceError::Stale);
}

#[test]
fn failures_are_told_apart() {
    let mut server = Server::new(config());
    server.me = Some((401, Vec::new()));
    assert_eq!(load(&mut server).unwrap_err(), PreferenceError::Refused);
    server.me = None;
    assert_eq!(load(&mut server).unwrap_err(), PreferenceError::Unavailable);
    server.me = Some((500, Vec::new()));
    assert_eq!(load(&mut server).unwrap_err(), PreferenceError::Unavailable);
    server.me = Some((200, b"not json".to_vec()));
    assert_eq!(load(&mut server).unwrap_err(), PreferenceError::InvalidResponse);
    server.me = Some((200, me(config())));
    server.cultures = Some((200, b"{}".to_vec()));
    assert_eq!(load(&mut server).unwrap_err(), PreferenceError::InvalidResponse);
}

/// `POST /Users/Configuration` replaces the whole configuration: everything the page does not
/// edit must go back exactly as the server gave it.
#[test]
fn a_save_changes_only_the_field_asked_for_and_keeps_the_rest() {
    let mut server = Server::new(config());
    let base = load(&mut server).unwrap();
    server.calls.clear();
    let saved = save(&mut server, &base, PreferenceUpdate::of(AccountField::SubtitleMode, FieldValue::Mode(SubtitleMode::OnlyForced))).unwrap();
    assert_eq!(saved.preferences.subtitle_mode, SubtitleMode::OnlyForced);
    let (method, path, body) = server.calls.last().unwrap().clone();
    assert_eq!((method, path.as_str()), (Method::Post, format!("/Users/Configuration?userId={USER}").as_str()));
    // Only the field asked for is written: the unset subtitle language goes back as the server's
    // own empty string, not rewritten as null.
    let mut expected = config();
    expected["SubtitleMode"] = json!("OnlyForced");
    assert_eq!(body.unwrap(), expected);
}

#[test]
fn a_save_writes_and_clears_languages() {
    let mut server = Server::new(config());
    let base = load(&mut server).unwrap();
    let saved = save(&mut server, &base, PreferenceUpdate::of(AccountField::AudioLanguage, FieldValue::Language(Some(String::new())))
        .and(AccountField::SubtitleLanguage, FieldValue::Language(Some("fre".into())))).unwrap();
    assert_eq!(saved.preferences.audio_language, None);
    assert_eq!(saved.preferences.subtitle_language.as_deref(), Some("fre"));
    let body = server.calls.last().unwrap().2.clone().unwrap();
    assert_eq!(body["AudioLanguagePreference"], Value::Null);
    assert_eq!(body["SubtitleLanguagePreference"], json!("fre"));
}

#[test]
fn a_save_refuses_to_overwrite_a_change_made_elsewhere() {
    let mut server = Server::new(config());
    let base = load(&mut server).unwrap();
    let mut changed = config();
    changed["AudioLanguagePreference"] = json!("ger");
    server.me = Some((200, me(changed)));
    server.calls.clear();
    let err = save(&mut server, &base, PreferenceUpdate::of(AccountField::PlayDefaultAudioTrack, FieldValue::Bool(false))).unwrap_err();
    assert_eq!(err, PreferenceError::Stale);
    assert!(server.calls.iter().all(|(m, ..)| *m == Method::Get), "nothing was written");
}

#[test]
fn a_save_that_changes_nothing_sends_nothing() {
    let mut server = Server::new(config());
    let base = load(&mut server).unwrap();
    server.calls.clear();
    save(&mut server, &base, PreferenceUpdate::of(AccountField::SubtitleMode, FieldValue::Mode(SubtitleMode::Smart))).unwrap();
    assert!(server.calls.iter().all(|(m, ..)| *m == Method::Get));
}

#[test]
fn a_refused_write_is_reported() {
    let mut server = Server::new(config());
    let base = load(&mut server).unwrap();
    server.post = Some((403, Vec::new()));
    let err = save(&mut server, &base, PreferenceUpdate::of(AccountField::PlayDefaultAudioTrack, FieldValue::Bool(false))).unwrap_err();
    assert_eq!(err, PreferenceError::Refused);
}

#[test]
fn a_language_that_is_not_a_code_is_refused_before_any_request() {
    let mut server = Server::new(config());
    let base = load(&mut server).unwrap();
    server.calls.clear();
    let err = save(&mut server, &base, PreferenceUpdate::of(AccountField::AudioLanguage, FieldValue::Language(Some("e n\"g".into())))).unwrap_err();
    assert_eq!(err, PreferenceError::InvalidPreference);
    assert!(server.calls.is_empty());
}

#[test]
fn a_snapshot_from_another_sign_in_cannot_be_saved() {
    let mut server = Server::new(config());
    let (_, other) = PreferenceRequest::fixture_for_test("http://10.0.0.2:8096", "another-user", AudioPreferences::default());
    let err = save(&mut server, &other, PreferenceUpdate::default()).unwrap_err();
    assert_eq!(err, PreferenceError::Stale);
    assert!(server.calls.is_empty());
}

#[test]
fn subtitle_modes_round_trip_and_unknown_reads_as_default() {
    for mode in SubtitleMode::ALL {
        assert_eq!(SubtitleMode::parse(mode.as_str()), mode);
    }
    assert_eq!(SubtitleMode::parse("smart"), SubtitleMode::Smart);
    assert_eq!(SubtitleMode::parse("Sometimes"), SubtitleMode::Default);
}

/// `RememberAudioSelections` / `RememberSubtitleSelections`: whether the server keeps each film's
/// last track pick and serves it back as the film's default. A server that omits one keeps its own
/// default, on.
#[test]
fn a_load_reads_whether_the_server_remembers_track_choices() {
    let mut remembers = config();
    remembers["RememberSubtitleSelections"] = json!(false);
    let p = load(&mut Server::new(remembers)).unwrap().preferences;
    assert!(p.remember_audio_selections);
    assert!(!p.remember_subtitle_selections);
    let mut silent = config();
    silent.as_object_mut().unwrap().remove("RememberAudioSelections");
    silent.as_object_mut().unwrap().remove("RememberSubtitleSelections");
    let p = load(&mut Server::new(silent)).unwrap().preferences;
    assert!(p.remember_audio_selections && p.remember_subtitle_selections, "absent reads as on");
}

#[test]
fn a_save_turns_remembering_off_and_keeps_the_rest() {
    let audio = PreferenceUpdate::of(AccountField::RememberAudioSelections, FieldValue::Bool(false));
    let subtitles = PreferenceUpdate::of(AccountField::RememberSubtitleSelections, FieldValue::Bool(false));
    for (update, key) in [(audio, "RememberAudioSelections"), (subtitles, "RememberSubtitleSelections")] {
        let mut server = Server::new(config());
        let base = load(&mut server).unwrap();
        save(&mut server, &base, update).unwrap();
        let mut expected = config();
        expected[key] = json!(false);
        assert_eq!(server.calls.last().unwrap().2.clone().unwrap(), expected, "{key}");
    }
}

/// The eight Home and episode fields read as the server holds them, and as the server's own
/// defaults when a server leaves a key out (`UserConfiguration`'s constructor: autoplay and
/// hide-watched on, the rest off or empty).
#[test]
fn a_load_reads_the_home_and_episode_fields() {
    let (_, base) = loaded(full_config());
    let p = &base.preferences;
    assert!(p.hide_played_in_latest && p.enable_next_episode_auto_play);
    assert!(!p.display_missing_episodes && !p.display_collections_view);
    assert_eq!(p.ordered_views, [SHOWS, FILMS]);
    assert_eq!(p.my_media_excludes, [KIDS]);
    assert!(p.latest_items_excludes.is_empty() && p.grouped_folders.is_empty());
    let mut bare = config();
    for key in ["OrderedViews", "HidePlayedInLatest"] {
        bare.as_object_mut().unwrap().remove(key);
    }
    let p = load(&mut Server::new(bare)).unwrap().preferences;
    assert!(p.hide_played_in_latest && p.enable_next_episode_auto_play, "absent reads as the server's default, on");
    assert!(!p.display_missing_episodes && !p.display_collections_view, "absent reads as off");
    assert!(p.ordered_views.is_empty() && p.my_media_excludes.is_empty());
}

/// The libraries come from Home's own list with the hidden ones back in, named, identified and
/// each once; the groupable ones from the grouping options. Neither is needed by the six playback
/// fields, so a server that will not list them costs only the Home rows.
#[test]
fn a_load_lists_every_view_and_the_groupable_libraries() {
    let mut server = Server::new(full_config());
    server.views = Some((200, views_body()));
    server.grouping = Some((200, grouping_body()));
    let p = load(&mut server).unwrap().preferences;
    let ids: Vec<&str> = p.libraries.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, [FILMS, SHOWS, KIDS], "normalized, de-duplicated, unnamed or unidentified dropped");
    assert_eq!(p.libraries[1].kind.as_deref(), Some("tvshows"));
    assert_eq!(p.groupable.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(), ["Films", "Kids"]);
    let views = server.calls.iter().find(|(_, path, _)| path.starts_with("/UserViews?")).unwrap();
    assert!(views.1.contains("includeHidden=true") && views.1.contains(&format!("userId={USER}")), "{}", views.1);

    let mut silent = Server::new(full_config());
    silent.views = Some((500, Vec::new()));
    let p = load(&mut silent).unwrap().preferences;
    assert!(p.libraries.is_empty() && p.groupable.is_empty());
    assert_eq!(p.subtitle_mode, SubtitleMode::Smart, "the playback fields still load");
}

/// Home lists the views in `OrderedViews` order first, then the rest in the server's order.
#[test]
fn the_libraries_are_ordered_as_home_orders_them() {
    let (_, base) = loaded(full_config());
    let order: Vec<String> = base.preferences.ordered_libraries().into_iter().map(|l| l.id).collect();
    assert_eq!(order, [SHOWS, FILMS, KIDS]);
}

/// Each new field, one at a time: the write changes that key alone and sends every other key,
/// untouched ones included, exactly as the server gave it.
#[test]
fn a_save_of_each_home_field_changes_only_that_field() {
    use AccountField as F;
    let cases: [(F, FieldValue, &str, Value); 8] = [
        (F::HidePlayedInLatest, FieldValue::Bool(false), "HidePlayedInLatest", json!(false)),
        (F::OrderedViews, FieldValue::List(vec![FILMS.into(), KIDS.into(), SHOWS.into()]), "OrderedViews", json!([FILMS, KIDS, SHOWS])),
        (F::MyMediaExcludes, FieldValue::List(vec![]), "MyMediaExcludes", json!([])),
        (F::LatestItemsExcludes, FieldValue::List(vec![SHOWS.into()]), "LatestItemsExcludes", json!([SHOWS])),
        (F::EnableNextEpisodeAutoPlay, FieldValue::Bool(false), "EnableNextEpisodeAutoPlay", json!(false)),
        (F::DisplayMissingEpisodes, FieldValue::Bool(true), "DisplayMissingEpisodes", json!(true)),
        (F::DisplayCollectionsView, FieldValue::Bool(true), "DisplayCollectionsView", json!(true)),
        (F::GroupedFolders, FieldValue::List(vec![KIDS.into()]), "GroupedFolders", json!([KIDS])),
    ];
    for (field, value, key, wire) in cases {
        let (mut server, base) = loaded(full_config());
        let saved = save(&mut server, &base, PreferenceUpdate::of(field, value.clone())).unwrap();
        assert_eq!(saved.preferences.value(field), value, "{key}: the snapshot holds the new value");
        let posts = server.posts();
        assert_eq!(posts.len(), 1, "{key}: one write");
        let mut expected = full_config();
        expected[key] = wire;
        assert_eq!(posts[0], expected, "{key}: only this key differs");
    }
}

/// A list keeps the order it was given, holds each id once, and is written lower-case without
/// dashes, the form the server answers with.
#[test]
fn a_list_keeps_its_order() {
    let (mut server, base) = loaded(full_config());
    let order = vec![KIDS.to_uppercase(), "BBBB0000-BBBB-0000-BBBB-0000BBBB0000".into(), FILMS.into(), KIDS.into()];
    let saved = save(&mut server, &base, PreferenceUpdate::of(AccountField::OrderedViews, FieldValue::List(order))).unwrap();
    assert_eq!(saved.preferences.ordered_views, [KIDS, SHOWS, FILMS]);
    assert_eq!(server.posts()[0]["OrderedViews"], json!([KIDS, SHOWS, FILMS]));
}

#[test]
fn a_list_of_things_that_are_not_ids_is_refused_before_any_request() {
    let (mut server, base) = loaded(full_config());
    for bad in [vec![String::new()], vec!["../Users".into()], vec!["x".repeat(40)]] {
        let err = save(&mut server, &base, PreferenceUpdate::of(AccountField::MyMediaExcludes, FieldValue::List(bad))).unwrap_err();
        assert_eq!(err, PreferenceError::InvalidPreference);
    }
    let err = save(&mut server, &base, PreferenceUpdate::of(AccountField::HidePlayedInLatest, FieldValue::List(vec![]))).unwrap_err();
    assert_eq!(err, PreferenceError::InvalidPreference, "a value of the wrong shape");
    assert!(server.calls.is_empty());
}

/// A new field changed on another client since the page read it refuses a save of that field,
/// and writes nothing.
#[test]
fn a_change_made_elsewhere_to_a_home_field_refuses_a_save_of_it() {
    use AccountField as F;
    let cases: [(F, &str, Value, FieldValue); 8] = [
        (F::HidePlayedInLatest, "HidePlayedInLatest", json!(false), FieldValue::Bool(false)),
        (F::OrderedViews, "OrderedViews", json!([FILMS, SHOWS]), FieldValue::List(vec![KIDS.into()])),
        (F::MyMediaExcludes, "MyMediaExcludes", json!([]), FieldValue::List(vec![FILMS.into()])),
        (F::LatestItemsExcludes, "LatestItemsExcludes", json!([FILMS]), FieldValue::List(vec![SHOWS.into()])),
        (F::EnableNextEpisodeAutoPlay, "EnableNextEpisodeAutoPlay", json!(false), FieldValue::Bool(false)),
        (F::DisplayMissingEpisodes, "DisplayMissingEpisodes", json!(true), FieldValue::Bool(true)),
        (F::DisplayCollectionsView, "DisplayCollectionsView", json!(true), FieldValue::Bool(true)),
        (F::GroupedFolders, "GroupedFolders", json!([FILMS]), FieldValue::List(vec![KIDS.into()])),
    ];
    for (field, key, elsewhere, value) in cases {
        let (mut server, base) = loaded(full_config());
        let mut changed = full_config();
        changed[key] = elsewhere;
        server.me = Some((200, me(changed)));
        assert_eq!(save(&mut server, &base, PreferenceUpdate::of(field, value)).unwrap_err(), PreferenceError::Stale, "{key}");
        assert!(server.posts().is_empty(), "{key}: nothing was written");
    }
}

/// A field the save does not change, changed on another client meanwhile, neither refuses the
/// save nor goes back: the write keeps that client's value. A playback field's save is refused
/// only by a change to one of the six playback fields, as before the Home fields joined.
#[test]
fn a_change_made_elsewhere_to_another_field_is_kept() {
    let elsewhere: [(&str, Value); 4] = [
        ("OrderedViews", json!([FILMS, SHOWS])), ("MyMediaExcludes", json!([])),
        ("DisplayCollectionsView", json!(true)), ("GroupedFolders", json!([FILMS])),
    ];
    let playback = PreferenceUpdate::of(AccountField::AudioLanguage, FieldValue::Language(Some("fre".into())));
    let home = PreferenceUpdate::of(AccountField::HidePlayedInLatest, FieldValue::Bool(false));
    for (key, value) in elsewhere {
        for (update, written, wire) in [(playback.clone(), "AudioLanguagePreference", json!("fre")), (home.clone(), "HidePlayedInLatest", json!(false))] {
            let (mut server, base) = loaded(full_config());
            let mut changed = full_config();
            changed[key] = value.clone();
            server.me = Some((200, me(changed.clone())));
            let saved = save(&mut server, &base, update).unwrap_or_else(|e| panic!("{key} / {written}: {e:?}"));
            let mut expected = changed;
            expected[written] = wire;
            assert_eq!(server.posts(), [expected], "{key} / {written}: the other client's value is kept");
            let mut one = serde_json::Map::new();
            one.insert(key.into(), value.clone());
            let kept = AudioPreferences::read(&Value::Object(one), Default::default(), Default::default(), Default::default());
            let field = FIELDS.iter().find(|f| f.key == key).unwrap().field;
            assert_eq!(saved.preferences.value(field), kept.value(field), "{key} / {written}: the snapshot shows it");
        }
    }
    // A Home field changed elsewhere is no reason to refuse a playback save; another playback
    // field is (`a_save_refuses_to_overwrite_a_change_made_elsewhere`).
    let (mut server, base) = loaded(full_config());
    let mut changed = full_config();
    changed["SubtitleMode"] = json!("Always");
    server.me = Some((200, me(changed)));
    assert_eq!(save(&mut server, &base, playback).unwrap_err(), PreferenceError::Stale);
}

/// The value the page already shows is no change: nothing is sent, for each new field.
#[test]
fn a_home_field_save_that_changes_nothing_sends_nothing() {
    use AccountField as F;
    let (mut server, base) = loaded(full_config());
    for update in [
        PreferenceUpdate::of(F::HidePlayedInLatest, FieldValue::Bool(true)),
        PreferenceUpdate::of(F::OrderedViews, FieldValue::List(vec![SHOWS.into(), FILMS.into()])),
        PreferenceUpdate::of(F::MyMediaExcludes, FieldValue::List(vec![KIDS.to_uppercase()])),
        PreferenceUpdate::of(F::LatestItemsExcludes, FieldValue::List(vec![])),
        PreferenceUpdate::of(F::EnableNextEpisodeAutoPlay, FieldValue::Bool(true)),
        PreferenceUpdate::of(F::DisplayMissingEpisodes, FieldValue::Bool(false)),
        PreferenceUpdate::of(F::DisplayCollectionsView, FieldValue::Bool(false)),
        PreferenceUpdate::of(F::GroupedFolders, FieldValue::List(vec![])),
    ] {
        save(&mut server, &base, update).unwrap();
    }
    assert!(server.posts().is_empty());
}

/// A snapshot made under another sign-in cannot write any new field either.
#[test]
fn a_home_field_cannot_be_saved_under_another_sign_in() {
    use AccountField as F;
    let (_, other) = PreferenceRequest::fixture_for_test("http://10.0.0.2:8096", "another-user", AudioPreferences::default());
    for (field, value) in [
        (F::HidePlayedInLatest, FieldValue::Bool(false)), (F::OrderedViews, FieldValue::List(vec![FILMS.into()])),
        (F::MyMediaExcludes, FieldValue::List(vec![FILMS.into()])), (F::LatestItemsExcludes, FieldValue::List(vec![FILMS.into()])),
        (F::EnableNextEpisodeAutoPlay, FieldValue::Bool(false)), (F::DisplayMissingEpisodes, FieldValue::Bool(true)),
        (F::DisplayCollectionsView, FieldValue::Bool(true)), (F::GroupedFolders, FieldValue::List(vec![FILMS.into()])),
    ] {
        let mut server = Server::new(full_config());
        let err = save(&mut server, &other, PreferenceUpdate::of(field, value)).unwrap_err();
        assert_eq!(err, PreferenceError::Stale, "{field:?}");
        assert!(server.calls.is_empty(), "{field:?}");
    }
}

/// Grouping moves libraries in and out of `/UserViews`: a grouping save lists the views again.
#[test]
fn a_grouping_save_lists_the_views_again() {
    let (mut server, base) = loaded(full_config());
    server.views = Some((200, serde_json::to_vec(&json!({ "Items": [{ "Id": KIDS, "Name": "Kids" }] })).unwrap()));
    let saved = save(&mut server, &base, PreferenceUpdate::of(AccountField::GroupedFolders, FieldValue::List(vec![FILMS.into()]))).unwrap();
    assert_eq!(saved.preferences.libraries.iter().map(|l| l.id.as_str()).collect::<Vec<_>>(), [KIDS]);
    let (mut server, base) = loaded(full_config());
    save(&mut server, &base, PreferenceUpdate::of(AccountField::HidePlayedInLatest, FieldValue::Bool(false))).unwrap();
    assert!(!server.calls.iter().any(|(_, p, _)| p.starts_with("/UserViews")), "no other save asks for them");
}

/// A grouping save whose fresh view list the server does not give keeps the list the page had, so
/// the Home rows that need it stay.
#[test]
fn a_grouping_save_keeps_the_views_when_they_cannot_be_listed_again() {
    let (mut server, base) = loaded(full_config());
    server.views = None;
    let saved = save(&mut server, &base, PreferenceUpdate::of(AccountField::GroupedFolders, FieldValue::List(vec![FILMS.into()]))).unwrap();
    assert_eq!(saved.preferences.grouped_folders, [FILMS]);
    assert_eq!(saved.preferences.libraries, base.preferences.libraries);
}

/// Up Next follows the account's autoplay switch for the sign-in it was read under, and only for it.
#[test]
fn autoplay_off_follows_the_active_sign_in() {
    let _serial = nj_base::testlock::serial();
    forget_autoplay_for_test();
    let _signed_in = LiveSignInForTest::new("http://10.0.0.2:8096", USER);
    assert!(!autoplay_off(), "nothing read yet");
    note_server_autoplay("http://10.0.0.2:8096", USER, false);
    assert!(autoplay_off());
    note_server_autoplay("http://10.0.0.2:8096", USER, true);
    assert!(!autoplay_off());
    note_server_autoplay("http://10.0.0.2:8096", "someone-else", false);
    assert!(!autoplay_off(), "another user's read is not recorded");
    note_server_autoplay("http://10.0.0.2:8096", USER, false);
    {
        let _other = LiveSignInForTest::new("http://10.0.0.2:8096", "dddd0000dddd0000dddd0000dddd0000");
        assert!(!autoplay_off(), "another sign-in does not inherit it");
    }
    assert!(autoplay_off());
    forget_autoplay_for_test();
}

/// What a load or save of the account read is what Up Next follows: a load that finds autoplay off
/// turns it off, a save that turns it on turns it on, and a page that loaded without the library
/// list still sets it.
#[test]
fn a_load_and_a_save_set_what_up_next_follows() {
    let _serial = nj_base::testlock::serial();
    forget_autoplay_for_test();
    let _signed_in = LiveSignInForTest::new("http://10.0.0.2:8096", USER);
    let mut off = full_config();
    off["EnableNextEpisodeAutoPlay"] = json!(false);
    let mut server = Server::new(off);
    let base = request().load_with(false, &mut |m, p, b| server.send(m, p, b)).unwrap();
    assert!(autoplay_off(), "the load read it off");
    assert!(!server.calls.iter().any(|(_, p, _)| p.starts_with("/UserViews")), "no library list was asked for");
    let update = PreferenceUpdate::of(AccountField::EnableNextEpisodeAutoPlay, FieldValue::Bool(true));
    request().save_with(&base, update, &mut |m, p, b| server.send(m, p, b)).unwrap();
    assert!(!autoplay_off(), "the save turned it on");
    forget_autoplay_for_test();
}
