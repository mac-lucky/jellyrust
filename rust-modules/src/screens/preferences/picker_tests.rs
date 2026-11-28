//! The choice list owns its transaction: a checked pick is a no-op pop, a write pops on a durable
//! receipt, a failure keeps the page with its status and a Retry, Force is asked before it is
//! persisted, and a stale request leaves rather than writing.
use super::*;
use super::super::tests::{drive, popped, preference_commands, tick, Account, context};
use nj_machine::machine::{Source, Stamped, Tick};

fn save_reply(emitted: Vec<Stamped<InnerHost>>) -> mpsc::Sender<AccountPreferenceReply> {
    for e in emitted {
        if let Fx::App(AppFx::Preferences(PreferenceCmd::Save { reply, .. })) = e.fx { return reply; }
    }
    panic!("expected a Save command");
}
fn key_of(page: &PickerPage, value: &Value) -> u32 {
    let i = page.form.index_of(&OptionId::Choice(value.clone())).expect("option present");
    page.form.key_at(i).unwrap().0
}
fn audio_picker(account: &Account, field: PickerKind) -> PickerPage {
    let kind = if field.category() == SettingsCategory::Subtitles { Kind::Subtitles } else { Kind::Player };
    let _parent = super::super::tests::loaded_page(account, kind);
    PickerPage::new(EntryId(0), field)
}

#[test]
fn a_picker_opens_on_the_checked_option_with_position_keys() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-opens-checked");
    let previous = crate::route::quality();
    crate::route::restore_quality(Quality::P480);
    let page = PickerPage::new(EntryId(0), PickerKind::Quality);
    let ladder = crate::route::available_quality_ladder();
    let at = ladder.iter().position(|q| *q == Quality::P480).unwrap();
    assert_eq!(page.state.selected, at as u32, "the cursor starts on the checked option");
    assert_eq!(page.form.key_at(at), Some(RowKey(at as u32)), "an option's key is its position");
    assert_eq!(page.state.checked, at as u32);
    crate::route::restore_quality(previous);
}

#[test]
fn choosing_the_checked_value_pops_without_a_write() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-checked-noop");
    let previous = crate::route::quality();
    crate::route::restore_quality(Quality::P480);
    let mut page = PickerPage::new(EntryId(0), PickerKind::Quality);
    let key = page.state.selected;
    let emitted = drive(&mut page, ScreenEvent::Activate(key), key);
    assert!(popped(&emitted));
    assert_eq!(preference_commands(&emitted), 0);
    assert!(page.txn.pending.is_none());
    crate::route::restore_quality(previous);
}

/// OK on the already-checked language is not a change and must not write to the server; a
/// different one still does.
#[test]
fn picking_the_already_current_language_writes_nothing_and_a_different_one_still_does() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-noop-language");
    let cultures = std::sync::Arc::new(vec![
        crate::jf::preferences::Culture { code: "eng".into(), name: "English".into() },
        crate::jf::preferences::Culture { code: "fre".into(), name: "French".into() },
    ]);
    let account = Account::new("picker-noop-language", 21, AudioPreferences { audio_language: Some("eng".into()), cultures, ..Default::default() });
    let mut page = audio_picker(&account, PickerKind::AudioLanguage);
    let same = key_of(&page, &Value::Language("eng".into()));
    let emitted = drive(&mut page, ScreenEvent::Activate(same), same);
    assert_eq!(preference_commands(&emitted), 0, "a no-op pick must not emit a preference command");
    assert!(popped(&emitted));
    let other = key_of(&page, &Value::Language("fre".into()));
    let emitted = drive(&mut page, ScreenEvent::Activate(other), other);
    assert_eq!(preference_commands(&emitted), 1, "a different pick still saves");
    assert!(!popped(&emitted), "the page stays until the receipt is durable");
    assert!(page.state.io.busy);
}

#[test]
fn a_durable_account_receipt_pops_and_a_failed_one_keeps_the_page_with_retry() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-receipt");
    let account = Account::new("picker-receipt", 22, AudioPreferences::default());
    let mut page = audio_picker(&account, PickerKind::SubtitleMode);
    let always = key_of(&page, &Value::Mode(crate::jf::preferences::SubtitleMode::Always));
    // failure first
    let reply = save_reply(drive(&mut page, ScreenEvent::Activate(always), always));
    reply.send(AccountPreferenceReply { request: Some(account.request.clone()), outcome: Err(PreferenceError::Unavailable) }).unwrap();
    let emitted = drive(&mut page, tick(), always);
    assert!(!popped(&emitted), "a failed write keeps the picker");
    assert!(!page.state.io.status.is_empty(), "the failure is shown");
    assert!(!page.state.io.busy);
    let retry = page.form.index_of_key(RowKey(RETRY_KEY)).expect("a failed account write offers Retry");
    assert_eq!(page.form.table.sel, retry as i32, "the cursor lands on Retry");
    // Retry re-sends the SAME update, and its durable receipt pops
    let reply = save_reply(drive(&mut page, ScreenEvent::Activate(RETRY_KEY), RETRY_KEY));
    reply.send(account.reply(AudioPreferences { subtitle_mode: crate::jf::preferences::SubtitleMode::Always, ..Default::default() })).unwrap();
    let emitted = drive(&mut page, tick(), always);
    assert!(popped(&emitted), "the durable receipt pops the picker");
}

#[test]
fn a_local_write_pops_on_its_receipt_and_a_refusal_keeps_the_page() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-local");
    let previous = crate::route::quality();
    crate::route::restore_quality(Quality::Original);
    for ok in [true, false] {
        let mut page = PickerPage::new(EntryId(0), PickerKind::Quality);
        let other = crate::route::available_quality_ladder().iter().position(|q| *q != Quality::Original).unwrap() as u32;
        let emitted = drive(&mut page, ScreenEvent::Activate(other), other);
        let Some(Fx::App(AppFx::Preferences(PreferenceCmd::Quality { reply, .. }))) = emitted.into_iter().map(|e| e.fx)
            .find(|f| matches!(f, Fx::App(AppFx::Preferences(_)))) else { panic!("a quality pick saves locally") };
        reply.send(ok).unwrap();
        let emitted = drive(&mut page, tick(), other);
        assert_eq!(popped(&emitted), ok);
        assert_eq!(page.state.io.status.is_empty(), ok);
    }
    crate::route::restore_quality(previous);
}

#[test]
fn force_requires_acknowledgement_and_cancel_never_saves() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("force-confirm-cancel");
    crate::route::restore_direct_play_mode(DirectPlayMode::Auto);
    let mut page = PickerPage::new(EntryId(0), PickerKind::DirectPlay);
    let forced = key_of(&page, &Value::DirectPlay(DirectPlayMode::Forced));
    let emitted = drive(&mut page, ScreenEvent::Activate(forced), forced);
    assert!(page.alert.is_open());
    assert!(!page.alert.choice(), "Cancel is the default answer");
    assert_eq!(preference_commands(&emitted), 0, "opening the warning must not persist Force");
    assert!(page.txn.pending.is_none());
    assert_eq!(crate::route::direct_play_mode(), DirectPlayMode::Auto);
    let cancel = ScreenEvent::Input(InputEvent { at: Tick::default(), source: Source::RemoteFifo,
        kind: InputKind::Key { key: Key::Back, edge: Edge::Down, sym: 0, wcode: 0, at_edge: false } });
    let emitted = drive(&mut page, cancel, ALERT);
    assert!(!page.alert.is_open());
    assert_eq!(preference_commands(&emitted), 0);
    assert!(page.txn.pending.is_none());
    assert_eq!(crate::route::direct_play_mode(), DirectPlayMode::Auto);
}

#[test]
fn confirming_force_emits_a_preference_effect_without_executing_it() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("force-confirm-yes");
    let previous = crate::route::direct_play_mode();
    crate::route::restore_direct_play_mode(DirectPlayMode::Auto);
    let mut page = PickerPage::new(EntryId(0), PickerKind::DirectPlay);
    let forced = key_of(&page, &Value::DirectPlay(DirectPlayMode::Forced));
    drive(&mut page, ScreenEvent::Activate(forced), forced);
    let emitted = drive(&mut page, ScreenEvent::PressCommit(nj_machine::machine::PressId(1)), ALERT + 1);
    assert!(page.state.io.busy);
    assert!(emitted.iter().any(|event| matches!(&event.fx,
        Fx::App(AppFx::Preferences(PreferenceCmd::DirectPlay { mode: DirectPlayMode::Forced, .. })))));
    assert_eq!(crate::route::direct_play_mode(), DirectPlayMode::Auto,
        "only an admitted app executor can persist and activate Force");
    crate::route::restore_direct_play_mode(previous);
}

/// A request captured for a profile that is no longer active must not be written through: the
/// picker leaves, and the field list beneath reloads.
#[test]
fn a_stale_request_leaves_the_picker_without_a_write_and_the_list_reloads() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-stale");
    let account = Account::new("picker-stale", 23, AudioPreferences::default());
    let mut parent = super::super::tests::loaded_page(&account, Kind::Player);
    let mut page = PickerPage::new(EntryId(0), PickerKind::DefaultAudioTrack);
    assert!(page.txn.snapshot.is_some(), "the picker starts from its parent's confirmed snapshot");
    account.go_stale();
    let emitted = drive(&mut page, tick(), 0);
    assert!(popped(&emitted));
    assert_eq!(preference_commands(&emitted), 0);
    let emitted = drive(&mut parent, tick(), 0);
    assert_eq!(emitted.iter().filter(|e| matches!(&e.fx, Fx::App(AppFx::Preferences(PreferenceCmd::Load { .. })))).count(), 1,
        "the field list drops its stale snapshot and loads again");
}

#[test]
fn back_is_held_while_an_account_write_is_in_flight() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-back-held");
    let account = Account::new("picker-back-held", 24, AudioPreferences::default());
    let mut page = audio_picker(&account, PickerKind::DefaultAudioTrack);
    let other = key_of(&page, &Value::DefaultTrack(true));
    drive(&mut page, ScreenEvent::Activate(other), other);
    let back = ScreenEvent::Input(InputEvent { at: Tick::default(), source: Source::RemoteFifo,
        kind: InputKind::Key { key: Key::Back, edge: Edge::Down, sym: 0, wcode: 0, at_edge: false } });
    let mut out = Vec::new(); let mut present = nj_machine::present::Present::new();
    let handled = page.step(&back, &context(other), &mut Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present));
    assert_eq!(handled, Handled::Yes, "BACK is swallowed until the receipt lands");
}

/// Subtitle Size and Position are Local-save pickers like Quality: the checked entry pops with no
/// write; another entry emits exactly its command and pops on the receipt.
#[test]
fn the_subtitle_pickers_write_locally_and_pop_on_the_receipt() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-subtitle-local");
    let (size, position) = (crate::route::subtitle_size(), crate::route::subtitle_position());
    crate::route::restore_subtitle_size(crate::route::SubtitleSize::Medium);
    crate::route::restore_subtitle_position(crate::route::SubtitlePosition::Low);
    for field in [PickerKind::SubtitleSize, PickerKind::SubtitlePosition] {
        let mut page = PickerPage::new(EntryId(0), field);
        let checked = page.state.checked;
        let emitted = drive(&mut page, ScreenEvent::Activate(checked), checked);
        assert!(popped(&emitted), "{field:?}: the checked value pops");
        assert_eq!(preference_commands(&emitted), 0, "{field:?}: and writes nothing");

        let mut page = PickerPage::new(EntryId(0), field);
        let other = if checked == 0 { 1 } else { 0 };
        let emitted = drive(&mut page, ScreenEvent::Activate(other), other);
        assert!(!popped(&emitted), "{field:?}: a write waits for its receipt");
        let reply = emitted.into_iter().find_map(|e| match e.fx {
            Fx::App(AppFx::Preferences(PreferenceCmd::SubtitleSize { reply, .. }))
            | Fx::App(AppFx::Preferences(PreferenceCmd::SubtitlePosition { reply, .. })) => Some(reply),
            _ => None,
        }).expect("a local subtitle command");
        reply.send(true).unwrap();
        assert!(popped(&drive(&mut page, tick(), other)), "{field:?}: pops on the receipt");
    }
    crate::route::restore_subtitle_size(size);
    crate::route::restore_subtitle_position(position);
}

/// The optimistic path publishes the live value before the receipt: the open picker moves its
/// checkmark on the next tick instead of waiting for the write.
#[test]
fn the_size_picker_moves_its_checkmark_when_the_live_value_is_published() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-optimistic-check");
    let (size, position) = (crate::route::subtitle_size(), crate::route::subtitle_position());
    crate::route::restore_subtitle_size(crate::route::SubtitleSize::Medium);
    let mut page = PickerPage::new(EntryId(0), PickerKind::SubtitleSize);
    let before = page.state.checked;
    crate::route::restore_subtitle_size(crate::route::SubtitleSize::Large);
    drive(&mut page, tick(), before);
    assert_ne!(page.state.checked, before, "the checked option follows the published value");
    crate::route::restore_subtitle_size(size);
    crate::route::restore_subtitle_position(position);
}

/// A failed Size write leaves the live value (and so the checkmark) on the new rung while the disk
/// keeps the old one. OK on that checked row must write again, not pop and strand the pick.
#[test]
fn ok_on_the_checked_size_after_a_failed_write_retries_the_write() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-size-retry");
    let (size, position) = (crate::route::subtitle_size(), crate::route::subtitle_position());
    crate::route::restore_subtitle_size(crate::route::SubtitleSize::Medium);
    let mut page = PickerPage::new(EntryId(0), PickerKind::SubtitleSize);
    let other = if page.state.checked == 0 { 1 } else { 0 };
    let emitted = drive(&mut page, ScreenEvent::Activate(other), other);
    let reply = emitted.into_iter().find_map(|e| match e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::SubtitleSize { size, reply })) => {
            // what select_subtitle_size does on the main thread before the write lands
            crate::route::restore_subtitle_size(size);
            Some(reply)
        }
        _ => None,
    }).expect("a size command");
    reply.send(false).unwrap();
    assert!(!popped(&drive(&mut page, tick(), other)), "a failed write keeps the page");
    assert_eq!(page.state.checked, other, "the live pick is the checked row");
    let emitted = drive(&mut page, ScreenEvent::Activate(other), other);
    assert!(!popped(&emitted), "OK on the unsaved checked row does not pop");
    assert_eq!(preference_commands(&emitted), 1, "it writes again");
    crate::route::restore_subtitle_size(size);
    crate::route::restore_subtitle_position(position);
}

/// Subtitle size and position are LOCAL per-television settings. Opening their picker must not
/// start the Jellyfin preferences load (whose failure puts a Retry row under the cursor), must not
/// read as an account field, and must not carry the account note.
#[test]
fn the_local_subtitle_pickers_never_touch_the_jellyfin_preferences() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("pref-local-subtitle-pickers");
    for field in [PickerKind::SubtitleSize, PickerKind::SubtitlePosition] {
        let mut page = PickerPage::new(EntryId(0), field);
        let mut emitted = drive(&mut page, ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(GroupId(0)) }), 0);
        emitted.extend(drive(&mut page, tick(), 0));
        assert_eq!(preference_commands(&emitted), 0, "{field:?}: no account load");
        assert!(page.txn.pending.is_none(), "{field:?}: nothing in flight");
        assert!(!page.state.io.busy, "{field:?}: not busy");
        assert!(page.state.io.status.is_empty(), "{field:?}: no loading status");
        assert!(page.form.index_of_key(RowKey(RETRY_KEY)).is_none(), "{field:?}: no Retry row");
        assert!(!page.copy.contains(nj_platform::i18n::msg::settings_audio_account_note()), "{field:?}: no account note");
        assert_eq!(field.category(), SettingsCategory::Subtitles, "{field:?} belongs to the Subtitles page");
        assert_eq!(page.view().header.crumb, Some(nj_platform::i18n::msg::settings_category_subtitles()),
            "{field:?}: the crumb names the page it opened from");
    }
}

/// Each Remember picker writes its own server field and only that one.
#[test]
fn each_remember_picker_writes_its_own_field() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-remember");
    let prefs = AudioPreferences { remember_audio_selections: true, remember_subtitle_selections: true, ..Default::default() };
    for field in [PickerKind::RememberAudio, PickerKind::RememberSubtitles] {
        let account = Account::new("picker-remember", 25, prefs.clone());
        let mut page = audio_picker(&account, field);
        assert_eq!(page.state.checked, key_of(&page, &Value::Remember(true)), "{field:?}: on is checked");
        let off = key_of(&page, &Value::Remember(false));
        let emitted = drive(&mut page, ScreenEvent::Activate(off), off);
        let update = emitted.into_iter().find_map(|e| match e.fx {
            Fx::App(AppFx::Preferences(PreferenceCmd::Save { update, .. })) => Some(update),
            _ => None,
        }).expect("a save");
        let want = |kind| (kind == field).then_some(FieldValue::Bool(false));
        assert_eq!(update.value(AccountField::RememberAudioSelections).cloned(), want(PickerKind::RememberAudio), "{field:?}");
        assert_eq!(update.value(AccountField::RememberSubtitleSelections).cloned(), want(PickerKind::RememberSubtitles), "{field:?}");
    }
}

/// The dubbing/lektor picker opens from Playback, beside the account audio rows, but is saved on
/// this TV: it loads nothing from the account, shows the server's note nowhere, and a pick is a
/// local write.
#[test]
fn the_voice_picker_is_local_on_the_audio_page() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-voice");
    let previous = crate::route::voice_preference();
    crate::route::restore_voice_preference(VoicePreference::Any);
    let mut page = PickerPage::new(EntryId(0), PickerKind::Voice);
    let mut emitted = drive(&mut page, ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(GroupId(0)) }), 0);
    emitted.extend(drive(&mut page, tick(), 0));
    assert_eq!(preference_commands(&emitted), 0, "no account load");
    assert!(page.form.index_of_key(RowKey(RETRY_KEY)).is_none(), "no Retry row");
    assert!(!page.copy.contains(nj_platform::i18n::msg::settings_audio_account_note()), "no account note");
    assert_eq!(PickerKind::Voice.category().title(), nj_platform::i18n::msg::settings_category_player(), "the crumb names Playback");
    assert_eq!(page.state.checked, key_of(&page, &Value::Voice(VoicePreference::Any)));
    let never = key_of(&page, &Value::Voice(VoicePreference::DubbingNoLektor));
    let emitted = drive(&mut page, ScreenEvent::Activate(never), never);
    let saved = emitted.into_iter().find_map(|e| match e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::VoicePreference { value, .. })) => Some(value),
        _ => None,
    });
    assert_eq!(saved, Some(VoicePreference::DubbingNoLektor));
    crate::route::restore_voice_preference(previous);
}

/// **A UI preference's picker**: it lists the row's options, opens on the stored one, names its
/// category in the crumb, loads nothing from the account, and a pick is the one Ui write, popping
/// on its durable receipt.
#[test]
fn the_time_format_picker_writes_its_ui_preference() {
    use crate::catalog::session::TimeFormat;
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-time-format");
    let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    let field = PickerKind::Ui("time_format");
    let mut page = PickerPage::new(EntryId(0), field);
    let labels: Vec<&str> = page.form.table.sections[0].rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["24-hour", "12-hour", "Hide"]);
    assert_eq!(page.state.checked, 0, "the stored 24-hour clock is checked");
    assert_eq!(field.category(), SettingsCategory::Display);
    assert_eq!(page.view().header.crumb, Some(nj_platform::i18n::msg::settings_category_display()));
    let mut emitted = drive(&mut page, ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(GroupId(0)) }), 0);
    emitted.extend(drive(&mut page, tick(), 0));
    assert_eq!(preference_commands(&emitted), 0, "no account load");
    let emitted = drive(&mut page, ScreenEvent::Activate(1), 1);
    let reply = emitted.into_iter().find_map(|e| match e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::Ui { key: "time_format", value: 1, reply })) => Some(reply),
        _ => None,
    }).expect("12-hour is the one Ui write");
    assert!(crate::catalog::session::ui_prefs::save(|p| p.time_format = TimeFormat::H12));
    reply.send(true).unwrap();
    assert!(popped(&drive(&mut page, tick(), 1)), "the durable receipt pops the picker");
    let page = PickerPage::new(EntryId(0), field);
    assert_eq!(page.state.checked, 1, "it reopens on the stored 12-hour clock");
}

// ---- account slice: the Home and Details pickers, Next episode signed in -------------------

const FILMS: &str = "aaaa0000aaaa0000aaaa0000aaaa0000";
const SHOWS: &str = "bbbb0000bbbb0000bbbb0000bbbb0000";
const KIDS: &str = "cccc0000cccc0000cccc0000cccc0000";
const LIVE: &str = "dddd0000dddd0000dddd0000dddd0000";

/// Four views as the server lists them, the account ordering Shows first.
fn views_prefs() -> AudioPreferences {
    let library = |id: &str, name: &str| crate::jf::preferences::Library { id: id.into(), name: name.into(), kind: Some("movies".into()) };
    AudioPreferences {
        libraries: std::sync::Arc::new(vec![library(FILMS, "Films"), library(SHOWS, "Shows"), library(KIDS, "Kids"), library(LIVE, "Live TV")]),
        ordered_views: vec![SHOWS.into()],
        ..Default::default()
    }
}

fn account_save(emitted: Vec<Stamped<InnerHost>>) -> (PreferenceUpdate, mpsc::Sender<AccountPreferenceReply>) {
    emitted.into_iter().find_map(|e| match e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::Save { update, reply, .. })) => Some((update, reply)),
        _ => None,
    }).expect("an account save")
}

fn refetches_home(emitted: &[Stamped<InnerHost>]) -> bool {
    emitted.iter().any(|e| matches!(&e.fx, Fx::App(AppFx::Store(crate::stores::StoreId::Hubs,
        crate::stores::StoreCmd::Hubs(crate::stores::hubs::HubsCmd::RefetchHubs)))))
}

/// **The place picker moves one view and writes the whole order**: the first to the end, the last
/// to the front, one in the middle up one; OK on its own place writes nothing.
#[test]
fn the_place_picker_moves_first_last_and_middle_and_writes_the_full_order() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-library-place");
    // Home's order is Shows, Films, Kids, Live TV
    for (from, to, want) in [
        (0u8, 3u8, [FILMS, KIDS, LIVE, SHOWS]),
        (3, 0, [LIVE, SHOWS, FILMS, KIDS]),
        (2, 1, [SHOWS, KIDS, FILMS, LIVE]),
    ] {
        let account = Account::new("libraries-place", 2, views_prefs());
        let _home = super::super::tests::loaded_page(&account, Kind::Player);
        let mut picker = PickerPage::new(EntryId(0), PickerKind::LibraryPosition(from));
        assert_eq!(picker.state.checked, u32::from(from), "its own place is checked");
        assert_eq!(picker.title, ["Shows", "Films", "Kids", "Live TV"][usize::from(from)], "titled with the view's name");
        assert_eq!(picker.view().header.crumb, Some(nj_platform::i18n::msg::settings_account_library_order()));
        let emitted = drive(&mut picker, ScreenEvent::Activate(u32::from(to)), u32::from(to));
        let (update, reply) = account_save(emitted);
        assert_eq!(update.value(AccountField::OrderedViews), Some(&FieldValue::List(want.map(String::from).to_vec())),
            "{from} -> {to}");
        let mut next = views_prefs();
        next.ordered_views = want.map(String::from).to_vec();
        reply.send(account.reply(next)).unwrap();
        let emitted = drive(&mut picker, tick(), u32::from(to));
        assert!(popped(&emitted), "a durable save pops the picker");
        assert!(refetches_home(&emitted), "Home fetches its rows again");
    }
    let account = Account::new("libraries-place", 3, views_prefs());
    let _home = super::super::tests::loaded_page(&account, Kind::Player);
    let mut picker = PickerPage::new(EntryId(0), PickerKind::LibraryPosition(1));
    let emitted = drive(&mut picker, ScreenEvent::Activate(1), 1);
    assert!(popped(&emitted) && super::super::tests::preference_commands(&emitted) == 0, "no move, no write");
}


/// The two account switches of Home and Details: each writes its own field alone; only the Home
/// one fetches Home again once it is saved.
#[test]
fn the_home_and_details_switches_write_their_own_fields() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-account-switches");
    for (field, key, home) in [(PickerKind::HidePlayedInLatest, AccountField::HidePlayedInLatest, true),
        (PickerKind::DisplayMissingEpisodes, AccountField::DisplayMissingEpisodes, false)] {
        let prefs = AudioPreferences { hide_played_in_latest: true, display_missing_episodes: false, ..Default::default() };
        let account = Account::new("picker-account-switches", 26, prefs.clone());
        let mut page = audio_picker(&account, field);
        let on = matches!(field, PickerKind::HidePlayedInLatest);
        assert_eq!(page.state.checked, key_of(&page, &Value::Remember(on)), "{field:?}: the server's value is checked");
        assert_eq!(page.copy, field.copy(), "{field:?}: its own description, not the shared note");
        let other = key_of(&page, &Value::Remember(!on));
        let (update, reply) = account_save(drive(&mut page, ScreenEvent::Activate(other), other));
        assert_eq!(update.value(key), Some(&FieldValue::Bool(!on)), "{field:?}");
        for f in [AccountField::HidePlayedInLatest, AccountField::DisplayMissingEpisodes, AccountField::OrderedViews] {
            if f != key { assert_eq!(update.value(f), None, "{field:?} leaves {f:?}"); }
        }
        reply.send(account.reply(prefs)).unwrap();
        let emitted = drive(&mut page, tick(), other);
        assert!(popped(&emitted));
        assert_eq!(refetches_home(&emitted), home, "{field:?}");
    }
}

fn next_episode_command(emitted: &[Stamped<InnerHost>]) -> Option<NextEpisodeMode> {
    emitted.iter().find_map(|e| match &e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::NextEpisode { mode, .. })) => Some(*mode),
        _ => None,
    })
}

/// **Signed in, Next episode's Off is the account's autoplay switch**: it writes
/// `EnableNextEpisodeAutoPlay` false and leaves the local style; the server's false then reads as
/// Off.
#[test]
fn next_episode_off_is_the_accounts_autoplay_switch() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-next-off");
    let previous = crate::route::next_episode_mode();
    crate::route::restore_next_episode_mode(NextEpisodeMode::Countdown);
    let on = AudioPreferences { enable_next_episode_auto_play: true, ..Default::default() };
    let account = Account::new("picker-next-off", 27, on);
    let _parent = super::super::tests::loaded_page(&account, Kind::Player);
    let mut page = PickerPage::new(EntryId(0), PickerKind::NextEpisode);
    assert_eq!(page.state.checked, key_of(&page, &Value::NextEpisode(NextEpisodeMode::Countdown)));
    let off = key_of(&page, &Value::NextEpisode(NextEpisodeMode::Off));
    let emitted = drive(&mut page, ScreenEvent::Activate(off), off);
    assert_eq!(next_episode_command(&emitted), None, "the local style is left as it is");
    let (update, reply) = account_save(emitted);
    assert_eq!(update.value(AccountField::EnableNextEpisodeAutoPlay), Some(&FieldValue::Bool(false)));
    reply.send(account.reply(AudioPreferences { enable_next_episode_auto_play: false, ..Default::default() })).unwrap();
    assert!(popped(&drive(&mut page, tick(), off)), "one durable write");
    assert_eq!(crate::route::next_episode_mode(), NextEpisodeMode::Countdown);
    let page = PickerPage::new(EntryId(0), PickerKind::NextEpisode);
    assert_eq!(page.state.checked, key_of(&page, &Value::NextEpisode(NextEpisodeMode::Off)), "the server's false reads as Off");
    crate::route::restore_next_episode_mode(previous);
}

/// With the account switch off, another option turns it on first, then saves the style when the
/// style changes, popping on the second receipt; the style already saved pops on the first.
#[test]
fn another_next_episode_option_turns_the_account_switch_on_then_saves_the_style() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-next-on");
    let previous = crate::route::next_episode_mode();
    for (pick, writes_style) in [(NextEpisodeMode::AfterCredits, true), (NextEpisodeMode::Countdown, false)] {
        crate::route::restore_next_episode_mode(NextEpisodeMode::Countdown);
        let account = Account::new("picker-next-on", 28, AudioPreferences { enable_next_episode_auto_play: false, ..Default::default() });
        let _parent = super::super::tests::loaded_page(&account, Kind::Player);
        let mut page = PickerPage::new(EntryId(0), PickerKind::NextEpisode);
        assert_eq!(page.state.checked, key_of(&page, &Value::NextEpisode(NextEpisodeMode::Off)));
        let key = key_of(&page, &Value::NextEpisode(pick));
        let emitted = drive(&mut page, ScreenEvent::Activate(key), key);
        assert_eq!(next_episode_command(&emitted), None, "{pick:?}: the account first");
        let (update, reply) = account_save(emitted);
        assert_eq!(update.value(AccountField::EnableNextEpisodeAutoPlay), Some(&FieldValue::Bool(true)));
        reply.send(account.reply(AudioPreferences { enable_next_episode_auto_play: true, ..Default::default() })).unwrap();
        let emitted = drive(&mut page, tick(), key);
        if writes_style {
            assert!(!popped(&emitted), "{pick:?}: the style is still to save");
            assert_eq!(next_episode_command(&emitted), Some(pick));
            let reply = emitted.into_iter().find_map(|e| match e.fx {
                Fx::App(AppFx::Preferences(PreferenceCmd::NextEpisode { reply, .. })) => Some(reply),
                _ => None,
            }).unwrap();
            reply.send(true).unwrap();
            assert!(popped(&drive(&mut page, tick(), key)), "{pick:?}: the second receipt pops");
        } else {
            assert!(popped(&emitted), "{pick:?}: the style was already saved");
            assert_eq!(next_episode_command(&emitted), None);
        }
    }
    crate::route::restore_next_episode_mode(previous);
}

fn style_reply(emitted: Vec<Stamped<InnerHost>>) -> mpsc::Sender<bool> {
    emitted.into_iter().find_map(|e| match e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::NextEpisode { reply, .. })) => Some(reply),
        _ => None,
    }).expect("a style save")
}

/// Signed in, Retry redoes the step that failed: a failed account write is sent again and the
/// picked style still follows it; a failed style save is saved again, never swapped for a reload.
#[test]
fn next_episode_retry_redoes_the_step_that_failed() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-next-retry");
    let previous = crate::route::next_episode_mode();
    crate::route::restore_next_episode_mode(NextEpisodeMode::Countdown);
    let after = Value::NextEpisode(NextEpisodeMode::AfterCredits);
    for autoplay in [false, true] {
        let account = Account::new("picker-next-retry", 30 + u32::from(autoplay), AudioPreferences { enable_next_episode_auto_play: autoplay, ..Default::default() });
        let _parent = super::super::tests::loaded_page(&account, Kind::Player);
        let mut page = PickerPage::new(EntryId(0), PickerKind::NextEpisode);
        let key = key_of(&page, &after);
        let mut emitted = drive(&mut page, ScreenEvent::Activate(key), key);
        if !autoplay {
            // The account write fails: Retry sends it again, and the style follows its receipt.
            let (_, reply) = account_save(emitted);
            reply.send(AccountPreferenceReply { request: Some(account.request.clone()), outcome: Err(PreferenceError::Unavailable) }).unwrap();
            drive(&mut page, tick(), key);
            let (update, reply) = account_save(drive(&mut page, ScreenEvent::Activate(RETRY_KEY), RETRY_KEY));
            assert_eq!(update.value(AccountField::EnableNextEpisodeAutoPlay), Some(&FieldValue::Bool(true)));
            reply.send(account.reply(AudioPreferences { enable_next_episode_auto_play: true, ..Default::default() })).unwrap();
            emitted = drive(&mut page, tick(), RETRY_KEY);
            assert!(!popped(&emitted));
        }
        assert_eq!(next_episode_command(&emitted), Some(NextEpisodeMode::AfterCredits), "autoplay={autoplay}: the pick is saved");
        // The style's save fails: Retry saves the style again rather than loading the account.
        style_reply(emitted).send(false).unwrap();
        drive(&mut page, tick(), RETRY_KEY);
        let emitted = drive(&mut page, ScreenEvent::Activate(RETRY_KEY), RETRY_KEY);
        assert_eq!((next_episode_command(&emitted), preference_commands(&emitted)), (Some(NextEpisodeMode::AfterCredits), 1),
            "autoplay={autoplay}: Retry is the style's save");
        style_reply(emitted).send(true).unwrap();
        assert!(popped(&drive(&mut page, tick(), RETRY_KEY)), "autoplay={autoplay}: its receipt pops");
    }
    crate::route::restore_next_episode_mode(previous);
}

/// Signed out, Next episode is the local style alone: no account load, no account write.
#[test]
fn signed_out_next_episode_stays_local() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-next-local");
    let previous = crate::route::next_episode_mode();
    crate::route::restore_next_episode_mode(NextEpisodeMode::Countdown);
    let mut page = PickerPage::new(EntryId(0), PickerKind::NextEpisode);
    let mut emitted = drive(&mut page, ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(GroupId(0)) }), 0);
    emitted.extend(drive(&mut page, tick(), 0));
    assert_eq!(super::super::tests::preference_commands(&emitted), 0, "no account load");
    let off = key_of(&page, &Value::NextEpisode(NextEpisodeMode::Off));
    let emitted = drive(&mut page, ScreenEvent::Activate(off), off);
    assert_eq!(next_episode_command(&emitted), Some(NextEpisodeMode::Off));
    assert!(!emitted.iter().any(|e| matches!(&e.fx, Fx::App(AppFx::Preferences(PreferenceCmd::Save { .. } | PreferenceCmd::Load { .. })))));
    crate::route::restore_next_episode_mode(previous);
}

/// Signed in, Next episode answers before the account has loaded: it asks for no load of its own
/// and a pick is the local style, and the Playback page's snapshot is taken when it lands.
#[test]
fn signed_in_next_episode_answers_before_the_account_loads() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-next-early");
    let previous = crate::route::next_episode_mode();
    crate::route::restore_next_episode_mode(NextEpisodeMode::Countdown);
    let account = Account::new("picker-next-early", 29, AudioPreferences { enable_next_episode_auto_play: false, ..Default::default() });
    let enter = || ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(GroupId(0)) });
    let mut early = PickerPage::new(EntryId(0), PickerKind::NextEpisode);
    let mut emitted = drive(&mut early, enter(), 0);
    emitted.extend(drive(&mut early, tick(), 0));
    assert_eq!(super::super::tests::preference_commands(&emitted), 0, "no load of its own");
    let after = key_of(&early, &Value::NextEpisode(NextEpisodeMode::AfterCredits));
    let emitted = drive(&mut early, ScreenEvent::Activate(after), after);
    assert_eq!(next_episode_command(&emitted), Some(NextEpisodeMode::AfterCredits), "a pick is not held for the account");

    let mut page = PickerPage::new(EntryId(0), PickerKind::NextEpisode);
    drive(&mut page, enter(), 0);
    assert_eq!(page.state.checked, key_of(&page, &Value::NextEpisode(NextEpisodeMode::Countdown)), "the local style until it lands");
    let _parent = super::super::tests::loaded_page(&account, Kind::Player);
    drive(&mut page, tick(), 0);
    assert_eq!(page.state.checked, key_of(&page, &Value::NextEpisode(NextEpisodeMode::Off)), "then the account's switch");
    crate::route::restore_next_episode_mode(previous);
}

/// playback-features slice: a fallback language's picker lists the account's culture list (with
/// No preference first), opens on the stored code, and a pick is the local AudioFallback write
/// for its slot, never a write to the account.
#[test]
fn a_fallback_language_picker_lists_the_cultures_and_writes_its_slot_locally() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-audio-fallback");
    let cultures = std::sync::Arc::new(vec![
        crate::jf::preferences::Culture { code: "eng".into(), name: "English".into() },
        crate::jf::preferences::Culture { code: "fre".into(), name: "French".into() },
    ]);
    let account = Account::new("picker-audio-fallback", 23, AudioPreferences { audio_language: Some("pol".into()), cultures,
        ..Default::default() });
    let mut page = audio_picker(&account, PickerKind::AudioFallback(1));
    assert_eq!(page.title, nj_platform::i18n::msg::settings_playback_features_fallback_2());
    assert_eq!(page.state.checked, key_of(&page, &Value::Language(String::new())), "none is stored");
    let french = key_of(&page, &Value::Language("fre".into()));
    let emitted = drive(&mut page, ScreenEvent::Activate(french), french);
    let saved: Vec<_> = emitted.into_iter().filter_map(|e| match e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::AudioFallback { slot, language, .. })) => Some((slot, language)),
        Fx::App(AppFx::Preferences(PreferenceCmd::Save { .. })) => panic!("a fallback is not the account's"),
        _ => None,
    }).collect();
    assert_eq!(saved, [(1, "fre".to_string())]);
    assert!(page.state.io.busy, "it pops on the durable receipt");
}

// ---- subtitle-features slice

/// Favorite Languages narrows a language picker as Litefin's opens on its favourites: No
/// preference, the favourites and the checked language, then the Show all row; OK on it lists every
/// language and keeps the cursor on it, OK again goes back to the favourites.
#[test]
fn favorite_languages_narrow_a_language_picker_behind_show_all() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("picker-favorite-languages");
    let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    let culture = |code: &str, name: &str| crate::jf::preferences::Culture { code: code.into(), name: name.into() };
    let cultures = std::sync::Arc::new(vec![culture("ger", "German"), culture("eng", "English"), culture("jpn", "Japanese"),
        culture("pol", "Polish")]);
    assert!(crate::catalog::session::ui_prefs::save(|p| p.favorite_languages = vec!["pol".into(), "eng".into()]));
    let account = Account::new("picker-favorite-languages", 22, AudioPreferences { audio_language: Some("jpn".into()), cultures, ..Default::default() });
    let mut page = audio_picker(&account, PickerKind::AudioLanguage);
    let labels = |page: &PickerPage| page.form.table.sections.iter().flat_map(|s| s.rows.iter()).map(|r| r.label.clone()).collect::<Vec<_>>();
    let none = nj_platform::i18n::msg::settings_audio_no_preference().to_string();
    assert_eq!(labels(&page), [none.as_str(), "English", "Japanese", "Polish", "Show all (5)"], "the checked Japanese stays");
    assert_eq!(page.state.checked, 2);
    let toggle = page.form.key_at(page.form.index_of(&OptionId::ShowAll).unwrap()).unwrap().0;
    let emitted = drive(&mut page, ScreenEvent::Activate(toggle), toggle);
    assert!(!popped(&emitted) && preference_commands(&emitted) == 0, "listing all writes nothing");
    assert_eq!(labels(&page), [none.as_str(), "German", "English", "Japanese", "Polish", "Favorite languages only"]);
    assert_eq!(page.form.selected_id(), Some(&OptionId::ShowAll), "the cursor stays on the row");
    drive(&mut page, ScreenEvent::Activate(toggle), toggle);
    assert_eq!(labels(&page).len(), 5, "the favourites again");
}
