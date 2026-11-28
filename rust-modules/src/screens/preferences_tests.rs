//! The field-list pages. The choice list's own transaction tests live beside it
//! (`preferences/picker_tests.rs`); this file also owns the fixtures both share.
use super::*;
use crate::jf::preferences::PreferenceRequest;
use nj_machine::machine::{FocusRead, InputOwner, PressRead, Stamped, Tick};
use nj_machine::present::Present;
use crate::ui::fixture::FixtureMeasure;

pub(super) fn context(focus: u32) -> Cx<'static, InnerHost> {
    static MEASURE: FixtureMeasure = FixtureMeasure;
    Cx { views: crate::stores::browse::DirectoryView::empty_for_test(), tick: Tick::default(),
        measure: &MEASURE, press: PressRead::default(),
        focus: FocusRead { current: Some(FocusKey { entry: EntryId(0), elem: focus }), ..Default::default() },
        owner: InputOwner::Entry(EntryId(0)) }
}
/// Step `page` with `ev` and return what it emitted.
pub(super) fn drive<M: Machine<InnerHost, Ev = ScreenEvent<InnerHost>>>(page: &mut M, ev: ScreenEvent<InnerHost>, focus: u32) -> Vec<Stamped<InnerHost>> {
    let mut out = Vec::new(); let mut present = Present::new();
    page.step(&ev, &context(focus), &mut Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present));
    out
}
pub(super) fn tick() -> ScreenEvent<InnerHost> { ScreenEvent::Tick(Tick { ms: 16, dt_us: 16_000 }) }
pub(super) fn preference_commands(emitted: &[Stamped<InnerHost>]) -> usize {
    emitted.iter().filter(|e| matches!(&e.fx, Fx::App(AppFx::Preferences(_)))).count()
}
pub(super) fn popped(emitted: &[Stamped<InnerHost>]) -> bool {
    emitted.iter().any(|e| matches!(&e.fx, Fx::Nav(nj_machine::machine::NavOp::Pop)))
}
pub(super) fn pushed(emitted: &[Stamped<InnerHost>]) -> Vec<SettingsPage> {
    emitted.iter().filter_map(|e| match &e.fx { Fx::Nav(nj_machine::machine::NavOp::Push(p)) => Some(*p), _ => None }).collect()
}

/// A live Jellyfin sign-in with a synthetic (request, snapshot) pair, restoring the previous
/// sign-in on drop. The caller holds `testlock::serial()`. `generation` is part of the user id, so
/// [`Account::go_stale`] can move the sign-in on.
pub(super) struct Account {
    pub request: PreferenceRequest,
    pub snapshot: PreferenceSnapshot,
    user_id: String,
    /// The sign-ins this account made, newest last; each restores the one before it when dropped.
    sign_ins: std::cell::RefCell<Vec<crate::jf::preferences::LiveSignInForTest>>,
}
const ACCOUNT_SERVER: &str = "http://10.0.0.2:8096";
impl Account {
    pub fn new(user: &str, generation: u32, prefs: AudioPreferences) -> Self {
        let user_id = format!("{user}-{generation}");
        let signed_in = crate::jf::preferences::LiveSignInForTest::new(ACCOUNT_SERVER, &user_id);
        let (request, snapshot) = PreferenceRequest::fixture_for_test(ACCOUNT_SERVER, &user_id, prefs);
        Self { request, snapshot, user_id, sign_ins: std::cell::RefCell::new(vec![signed_in]) }
    }
    /// A fresh receipt body for the same identity, carrying `prefs`.
    pub fn reply(&self, prefs: AudioPreferences) -> AccountPreferenceReply {
        let (request, snapshot) = PreferenceRequest::fixture_for_test(ACCOUNT_SERVER, &self.user_id, prefs);
        AccountPreferenceReply { request: Some(request), outcome: Ok(snapshot) }
    }
    /// Another user signs in: every request captured before is now stale.
    pub fn go_stale(&self) {
        let next = crate::jf::preferences::LiveSignInForTest::new(ACCOUNT_SERVER, &format!("{}-next", self.user_id));
        self.sign_ins.borrow_mut().push(next);
    }
}
impl Drop for Account {
    /// Newest first, so the sign-in before this account is the one left live.
    fn drop(&mut self) {
        while self.sign_ins.borrow_mut().pop().is_some() {}
    }
}
/// A `kind` field list that has loaded `account`'s snapshot (and published it).
pub(super) fn loaded_page(account: &Account, kind: Kind) -> PreferencesPage {
    let mut page = PreferencesPage::new(EntryId(0), kind);
    page.txn.request = Some(account.request.clone());
    page.txn.snapshot = Some(account.snapshot.clone());
    page.txn.publish();
    page.rebuild(None);
    page
}

#[test]
fn account_constructor_is_inert_and_first_enter_emits_one_load_effect() {
    let _serial = nj_base::testlock::serial();
    let _signed_in = crate::jf::preferences::LiveSignInForTest::new("http://10.0.0.2:8096", "pref-first-enter");
    let mut page = PreferencesPage::new(EntryId(0), Kind::Subtitles);
    assert!(page.txn.pending.is_none());
    assert!(page.txn.request.is_none());
    assert!(page.state.io.status.is_empty());
    let mut emitted = drive(&mut page, ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(GroupId(0)) }), 0);
    emitted.extend(drive(&mut page, tick(), 0));
    assert!(page.state.io.busy);
    assert!(page.txn.request.is_none(), "the screen never captures live credentials");
    assert_eq!(emitted.iter().filter(|event| matches!(&event.fx,
        Fx::App(AppFx::Preferences(PreferenceCmd::Load { .. })))).count(), 1);
}

#[test]
fn both_language_pickers_offer_the_servers_languages_and_an_empty_preference() {
    let prefs = AudioPreferences { cultures: std::sync::Arc::new(vec![
        crate::jf::preferences::Culture { code: "eng".into(), name: "English".into() },
        crate::jf::preferences::Culture { code: "fre".into(), name: "French".into() },
    ]), ..Default::default() };
    for field in [PickerKind::AudioLanguage, PickerKind::SubtitleLanguage] {
        let options = field_options(field, Quality::Original, DirectPlayMode::Auto, Some(&prefs));
        assert_eq!(options, vec![
            (nj_platform::i18n::msg::settings_audio_no_preference().to_string(), Value::Language(String::new())),
            ("English".to_string(), Value::Language("eng".into())),
            ("French".to_string(), Value::Language("fre".into())),
        ]);
    }
}

/// A stored code the server no longer lists still shows, so the checked row is never missing.
#[test]
fn a_stored_language_the_server_does_not_list_is_still_offered() {
    let prefs = AudioPreferences { audio_language: Some("tlh".into()), ..Default::default() };
    let options = field_options(PickerKind::AudioLanguage, Quality::Original, DirectPlayMode::Auto, Some(&prefs));
    assert_eq!(options.last().unwrap().1, Value::Language("tlh".into()));
}

/// Every field row is a `Nav` item onto its own picker page — the list pushes through the family's
/// one activation path and keeps no submenu of its own.
#[test]
fn every_field_row_pushes_its_picker_and_nothing_else() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("pref-field-rows-push");
    let account = Account::new("pref-field-rows", 11, AudioPreferences::default());
    let mut playback = loaded_page(&account, Kind::Player);
    let mut subtitles = loaded_page(&account, Kind::Subtitles);
    for (page, fields) in [
        (&mut playback, vec![PickerKind::Quality, PickerKind::DirectPlay, PickerKind::NextEpisode, PickerKind::SkipInterval,
            PickerKind::InstantDpadSeeking, PickerKind::EpisodeNavigation, PickerKind::Voice, PickerKind::AudioLanguage,
            PickerKind::DefaultAudioTrack, PickerKind::RememberAudio]),
        (&mut subtitles, vec![PickerKind::SubtitleSize, PickerKind::SubtitlePosition, PickerKind::SubtitleMode,
            PickerKind::SubtitleLanguage, PickerKind::RememberSubtitles]),
    ] {
        for field in fields {
            let key = RowId::Field(field).key().0;
            let emitted = drive(page, ScreenEvent::Activate(key), key);
            assert_eq!(pushed(&emitted), vec![SettingsPage::Picker(field)], "{field:?}");
            assert_eq!(preference_commands(&emitted), 0);
        }
    }
}

/// `field`'s place in `state.values`, which lists the page's fields alone: the UI preference rows
/// between them (the subtitles-osd slice's Custom size and Absolute position) have none.
fn value_at(page: &PreferencesPage, field: PickerKind) -> usize {
    (0..page.form.table.n_rows() as usize).filter_map(|i| page.form.id_at(i))
        .filter(|id| matches!(id, RowId::Field(f) if !matches!(f, PickerKind::Ui(_))))
        .position(|id| *id == RowId::Field(field)).expect("the page lists the field")
}

/// After a picker's durable write the list's own rows show the new value: the picker publishes the
/// confirmed snapshot and the list adopts it when it is returned to.
#[test]
fn the_field_list_shows_the_value_a_picker_committed_after_the_pop() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("pref-parent-refresh");
    let account = Account::new("pref-parent-refresh", 12, AudioPreferences { subtitle_mode: crate::jf::preferences::SubtitleMode::None, ..Default::default() });
    let mut parent = loaded_page(&account, Kind::Subtitles);
    let mode_row = value_at(&parent, PickerKind::SubtitleMode);
    assert_eq!(parent.state.values[mode_row], nj_platform::i18n::msg::settings_audio_manual());
    let mut picker = PickerPage::new(EntryId(0), PickerKind::SubtitleMode);
    let emitted = drive(&mut picker, ScreenEvent::Activate(2), 2);
    let Some(Fx::App(AppFx::Preferences(PreferenceCmd::Save { reply, .. }))) = emitted.into_iter().map(|e| e.fx).find(|f| matches!(f, Fx::App(AppFx::Preferences(_)))) else {
        panic!("choosing Always must save");
    };
    reply.send(account.reply(AudioPreferences { subtitle_mode: crate::jf::preferences::SubtitleMode::Always, ..Default::default() })).unwrap();
    assert!(popped(&drive(&mut picker, tick(), 2)), "the durable receipt pops the picker");
    // The page beneath is re-entered by the pop.
    drive(&mut parent, ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::FirstInGroup(GroupId(0)) }), 0);
    assert_eq!(parent.state.values[mode_row], nj_platform::i18n::msg::settings_audio_always(),
        "the list's readout is the committed value, with no reload");
}

/// The local fields have no snapshot to publish: the list re-reads the session values on its tick.
#[test]
fn the_field_list_rereads_a_local_value_a_picker_committed() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("pref-parent-local");
    let previous = crate::route::quality();
    crate::route::restore_quality(Quality::Original);
    let mut parent = PreferencesPage::new(EntryId(0), Kind::Player);
    let before = parent.state.values[0].clone();
    crate::route::restore_quality(Quality::P480);
    drive(&mut parent, tick(), 0);
    assert_ne!(parent.state.values[0], before);
    assert_eq!(parent.state.values[0], Quality::P480.label());
    crate::route::restore_quality(previous);
}

/// A Size/Position pick made anywhere (the player's Style pages publish the live value before
/// their write lands) shows in the list's cached read-outs on its next tick.
#[test]
fn the_field_list_rereads_a_subtitle_look_picked_elsewhere() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("pref-parent-look");
    let (size, position) = (crate::route::subtitle_size(), crate::route::subtitle_position());
    crate::route::restore_subtitle_size(crate::route::SubtitleSize::Medium);
    crate::route::restore_subtitle_position(crate::route::SubtitlePosition::Low);
    let mut parent = PreferencesPage::new(EntryId(0), Kind::Subtitles);
    let size_row = value_at(&parent, PickerKind::SubtitleSize);
    let position_row = value_at(&parent, PickerKind::SubtitlePosition);
    assert_eq!(parent.state.values[size_row], nj_platform::i18n::msg::settings_playback_subtitle_size_medium());

    crate::route::restore_subtitle_size(crate::route::SubtitleSize::Large);
    crate::route::restore_subtitle_position(crate::route::SubtitlePosition::High);
    drive(&mut parent, tick(), 0);
    assert_eq!(parent.state.values[size_row], nj_platform::i18n::msg::settings_playback_subtitle_size_large());
    assert_eq!(parent.state.values[position_row], nj_platform::i18n::msg::settings_playback_subtitle_position_high());
    crate::route::restore_subtitle_size(size);
    crate::route::restore_subtitle_position(position);
}

/// Every field belongs to exactly the page whose list shows it: Playback lists the local
/// playback fields, Dubbing and voice-over and the account's three audio fields; Subtitles the two
/// local caption fields and the account's three subtitle fields. So a picker's category (its
/// crumb, its BACK) can never disagree with the list that opened it.
#[test]
fn every_field_reports_the_page_whose_list_shows_it() {
    let prefs = AudioPreferences::default();
    for kind in [Kind::Player, Kind::Subtitles] {
        let inputs = FieldListInputs { kind, quality: Quality::Original, direct_play: DirectPlayMode::Auto,
            prefs: Some(&prefs), busy: false, show_retry: false, ui_rows: UI_PREF_ROWS, ui_values: &[] };
        for field in fields_of(&inputs) {
            assert_eq!(field.category(), kind.category(), "{field:?} is listed by {kind:?}");
        }
    }
}

/// The local rows are listed before the account answers and when it fails to; they lead the list,
/// so the cursor the page opened on stays on the first row when the account rows land under it.
#[test]
fn the_local_rows_are_listed_without_the_account_preferences() {
    for kind in [Kind::Player, Kind::Subtitles] {
        let inputs = |show_retry, prefs| FieldListInputs { kind, quality: Quality::Original,
            direct_play: DirectPlayMode::Auto, prefs, busy: false, show_retry, ui_rows: UI_PREF_ROWS, ui_values: &[] };
        assert_eq!(fields_of(&inputs(false, None)), local_fields(kind));
        assert_eq!(fields_of(&inputs(true, None)), local_fields(kind));
        let prefs = AudioPreferences::default();
        let loaded = fields_of(&inputs(false, Some(&prefs)));
        assert_eq!(&loaded[..local_fields(kind).len()], local_fields(kind), "{kind:?}: the local rows lead");
    }
}

/// Signed out there is no account to load: the first Enter asks for nothing.
#[test]
fn signed_out_a_preference_page_never_loads_the_account() {
    let _serial = nj_base::testlock::serial();
    for kind in [Kind::Player, Kind::Subtitles] {
        let mut page = PreferencesPage::new(EntryId(0), kind);
        let mut emitted = drive(&mut page, ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(GroupId(0)) }), 0);
        emitted.extend(drive(&mut page, tick(), 0));
        assert_eq!(preference_commands(&emitted), 0, "{kind:?}");
        assert!(!page.state.io.busy && page.state.io.status.is_empty(), "{kind:?}: no status, no Retry");
    }
}

/// A Toggle UI preference row listed on Playback, a test's own so the test owns its value.
static PLAYER_TOGGLE: &[super::super::ui_pref_rows::UiPrefRow] = &[super::super::ui_pref_rows::UiPrefRow {
    key: "test_hide_clock",
    category: SettingsCategory::Player,
    kind: super::super::ui_pref_rows::UiPrefKind::Toggle,
    title: nj_platform::i18n::msg::settings_time_format_none,
    detail: nj_platform::i18n::msg::settings_time_format_detail,
    get: |p| u8::from(p.time_format == crate::catalog::session::TimeFormat::None),
    set: |p, v| p.time_format = if v != 0 { crate::catalog::session::TimeFormat::None } else { Default::default() },
}];

fn state_hash(page: &PreferencesPage) -> u64 {
    let mut canon = Canon::new();
    LogicalState::write(&page.state, &mut canon);
    canon.finish()
}

/// A Toggle UI preference row on a preference page flips in place through the one Ui write.
#[test]
fn a_ui_preference_toggle_flips_in_place_on_a_preference_page() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("pref-ui-toggle");
    let mut page = PreferencesPage::with_ui_rows(EntryId(0), Kind::Player, PLAYER_TOGGLE);
    let key = UI_KEY_BASE;
    let index = page.form.index_of_key(RowKey(key)).expect("the Toggle is listed with the local rows");
    assert_eq!(index, local_fields(Kind::Player).len(), "after the local fields");
    let toggle = |page: &PreferencesPage| page.form.table.sections.iter().flat_map(|s| &s.rows).nth(index).and_then(|r| r.toggle);
    assert_eq!(toggle(&page), Some(false));
    let emitted = drive(&mut page, ScreenEvent::Activate(key), key);
    let reply = emitted.into_iter().find_map(|e| match e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::Ui { key: "test_hide_clock", value: 1, reply })) => Some(reply),
        _ => None,
    }).expect("one Ui write");
    assert_eq!(toggle(&page), Some(true), "shown on at once");
    assert_eq!(page.state.ui_pending, Some(("test_hide_clock", 1)));
    reply.send(false).unwrap();
    drive(&mut page, tick(), key);
    assert_eq!(toggle(&page), Some(false), "a refused write shows the stored value again");
    assert_eq!(page.state.ui_pending, None);
}

/// A UI preference row's value is part of the page's logical state, as it is on every other
/// category page: a landed flip changes the hash even after its pending write is gone.
#[test]
fn a_landed_ui_preference_flip_changes_the_page_state() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("pref-ui-state");
    let mut page = PreferencesPage::with_ui_rows(EntryId(0), Kind::Player, PLAYER_TOGGLE);
    let before = state_hash(&page);
    let emitted = drive(&mut page, ScreenEvent::Activate(UI_KEY_BASE), UI_KEY_BASE);
    let reply = emitted.into_iter().find_map(|e| match e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::Ui { reply, .. })) => Some(reply),
        _ => None,
    }).expect("one Ui write");
    assert!(crate::catalog::session::ui_prefs::save(|p| p.time_format = crate::catalog::session::TimeFormat::None));
    reply.send(true).unwrap();
    drive(&mut page, tick(), UI_KEY_BASE);
    assert_eq!(page.state.ui_pending, None, "the write landed");
    assert_eq!(page.state.ui, vec![1]);
    assert_ne!(state_hash(&page), before, "the flipped value is visible to a replay");
}

/// The account load holds only the account's rows: while it is in flight the local rows of
/// Playback and Subtitles draw live and open their pickers at once, as they did before those pages
/// listed account rows. The account rows and Retry wait for it.
#[test]
fn the_local_rows_never_wait_for_the_account() {
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("pref-local-rows-live");
    let account = Account::new("pref-local-rows-live", 13, AudioPreferences::default());
    let dim = |page: &PreferencesPage, field| {
        let index = page.form.index_of(&RowId::Field(field)).unwrap();
        page.form.table.sections.iter().flat_map(|s| &s.rows).nth(index).unwrap().dim
    };
    for kind in [Kind::Player, Kind::Subtitles] {
        let mut page = PreferencesPage::new(EntryId(0), kind);
        drive(&mut page, ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(GroupId(0)) }), 0);
        assert!(page.state.io.busy, "{kind:?}: the account is loading");
        for &field in local_fields(kind) {
            assert!(!dim(&page, field), "{field:?} is drawn live");
            let key = RowId::Field(field).key().0;
            assert_eq!(pushed(&drive(&mut page, ScreenEvent::Activate(key), key)), vec![SettingsPage::Picker(field)],
                "{field:?} opens at once");
        }
        // Loaded, then saving again: the account rows are the ones that wait.
        let mut page = loaded_page(&account, kind);
        page.state.io.busy = true;
        page.rebuild(None);
        for &field in account_fields(kind) {
            assert!(dim(&page, field), "{field:?} waits for the account");
            let key = RowId::Field(field).key().0;
            assert!(pushed(&drive(&mut page, ScreenEvent::Activate(key), key)).is_empty(), "{field:?} holds");
        }
        let quality = RowId::Field(local_fields(kind)[0]).key().0;
        assert_eq!(pushed(&drive(&mut page, ScreenEvent::Activate(quality), quality)).len(), 1);
    }
}

/// Signed in, an account with next-episode autoplay off reads as Off on the Playback page,
/// whatever the local style; on, or signed out, the local style.
#[test]
fn the_next_episode_row_reads_the_accounts_autoplay_switch() {
    let _serial = nj_base::testlock::serial();
    let previous = crate::route::next_episode_mode();
    crate::route::restore_next_episode_mode(NextEpisodeMode::AfterCredits);
    let readout = |prefs: Option<&AudioPreferences>| field_readout(PickerKind::NextEpisode, Quality::Original, DirectPlayMode::Auto, prefs);
    let off = AudioPreferences { enable_next_episode_auto_play: false, ..Default::default() };
    let on = AudioPreferences { enable_next_episode_auto_play: true, ..Default::default() };
    assert_eq!(readout(Some(&off)), next_episode_label(NextEpisodeMode::Off));
    assert_eq!(readout(Some(&on)), next_episode_label(NextEpisodeMode::AfterCredits));
    assert_eq!(readout(None), next_episode_label(NextEpisodeMode::AfterCredits));
    crate::route::restore_next_episode_mode(previous);
}

/// The account rows sit in their own section, headed by where they are saved; with none loaded the
/// header is not drawn.
#[test]
fn the_account_rows_are_headed_by_where_they_are_saved() {
    let prefs = AudioPreferences::default();
    for kind in [Kind::Player, Kind::Subtitles] {
        let inputs = |prefs| FieldListInputs { kind, quality: Quality::Original, direct_play: DirectPlayMode::Auto,
            prefs, busy: false, show_retry: false, ui_rows: UI_PREF_ROWS, ui_values: &[] };
        let mut form: FormTable<RowId, Action, SettingsPage> = FormTable::new(BAND);
        form.set(field_form(&inputs(Some(&prefs))), None);
        let headers: Vec<&str> = form.table.sections.iter().map(|s| s.header.as_str()).collect();
        // playback-features slice: the Playback page's fallback languages, saved on this TV, follow
        let fallbacks = (kind == Kind::Player).then(nj_platform::i18n::msg::settings_playback_features_fallbacks);
        assert_eq!(headers, [&["", nj_platform::i18n::msg::settings_account_section()][..], fallbacks.as_slice()].concat(),
            "{kind:?}");
        assert_eq!(form.table.sections[1].rows.len(), account_fields(kind).len(), "{kind:?}");
        form.set(field_form(&inputs(None)), None);
        assert_eq!(form.table.sections.len(), 1, "{kind:?}: no account, no header");
    }
}

/// osd-look slice: the Subtitles page shows Subtitle OSD Dodging and Font Weight under Vertical
/// position, after Absolute position, in Litefin's order; the table order `rows_in` gives is not
/// the order shown for rows placed beside a field.
#[test]
fn the_subtitles_page_lists_dodging_and_weight_under_the_position() {
    let inputs = FieldListInputs { kind: Kind::Subtitles, quality: Quality::Original, direct_play: DirectPlayMode::Auto,
        prefs: None, busy: false, show_retry: false, ui_rows: UI_PREF_ROWS, ui_values: &[] };
    let mut form: FormTable<RowId, Action, SettingsPage> = FormTable::new(BAND);
    form.set(field_form(&inputs), None);
    let shown: Vec<RowId> = (0..form.table.n_rows() as usize).filter_map(|i| form.id_at(i).copied()).take(8).collect();
    assert_eq!(shown, [RowId::Field(PickerKind::SubtitleSize), RowId::Field(PickerKind::Ui("subtitle_custom_size")),
        RowId::Field(PickerKind::SubtitlePosition), RowId::Field(PickerKind::Ui("subtitle_custom_position")),
        // subtitle-features slice: Overlapping Subtitles & Signs between them, as in Litefin's tab
        RowId::UiToggle("subtitle_osd_dodging"), RowId::UiToggle("subtitle_overlapping"), RowId::Field(PickerKind::Ui("subtitle_weight")),
        // playback-look slice: Subtitle delivery leads the rows after them, as in Litefin's tab
        RowId::Field(PickerKind::Ui("subtitle_delivery"))]);
}
