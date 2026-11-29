//! Live executor for Settings preference effects. The bridge's controlled-IO guard must admit
//! the effect before this entrypoint: profile capture, thread admission and persistence all live
//! here, never in a screen constructor or step.
use crate::jf::preferences::{PreferenceError, PreferenceRequest};
use crate::screens::registry::{AccountPreferenceReply, PreferenceCmd};

pub(super) fn execute(command: PreferenceCmd) {
    match command {
        PreferenceCmd::Load { libraries, reply } => {
            let Some(request) = PreferenceRequest::capture() else {
                let _ = reply.send(AccountPreferenceReply {
                    request: None, outcome: Err(PreferenceError::Unavailable),
                });
                nj_machine::idle::invalidate();
                return;
            };
            // A refused spawn drops the reply sender. The screen reports its disconnected
            // receipt as retryable without claiming that an account call ran.
            nj_base::task::spawn_small("account preferences", move || {
                let outcome = request.load(libraries);
                let _ = reply.send(AccountPreferenceReply { request: Some(request), outcome });
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::Save { request, base, update, reply } => {
            nj_base::task::spawn_small("account preferences", move || {
                let outcome = request.save(&base, update);
                let _ = reply.send(AccountPreferenceReply { request: Some(request), outcome });
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::Quality { quality, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::route::set_default_quality(quality));
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::Language { language, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::catalog::session::set_language(language));
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::DirectPlay { mode, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::route::set_direct_play_mode(mode));
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::NextEpisode { mode, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::route::set_next_episode_mode(mode));
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::InstantDpadSeeking { value, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::route::set_instant_dpad_seeking(value));
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::EpisodeNavigation { value, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::route::set_episode_navigation(value));
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::VoicePreference { value, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::route::set_voice_preference(value));
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::SkipInterval { interval, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::route::set_skip_interval(interval));
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::RootBack { choice, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::route::set_root_back(choice));
                nj_machine::idle::invalidate();
            });
        }
        // The optimistic picks run HERE, on the main thread: the live value is published before
        // anything is persisted and the persistence rides the storage worker on its own
        // (`route::select_subtitle_size`), so there is no outer worker submission to republish.
        PreferenceCmd::SubtitleSize { size, reply } => crate::route::select_subtitle_size(size, Some(reply)),
        PreferenceCmd::SubtitlePosition { position, reply } => {
            crate::route::select_subtitle_position(position, Some(reply))
        }
        PreferenceCmd::Admin { op, reply } => {
            let Some(request) = PreferenceRequest::capture() else {
                let _ = reply.send(Err(PreferenceError::Unavailable));
                nj_machine::idle::invalidate();
                return;
            };
            // a refusal has demoted the seat (`jf::admin::run`) before the page hears of it
            nj_base::task::spawn_small("library admin", move || {
                let _ = reply.send(crate::jf::admin::run(&request, op));
                nj_machine::idle::invalidate();
            });
        }
        // home-rows slice: the server is the one signed in when the page asked
        PreferenceCmd::HomeCollections { reply } => {
            let Some(client) = crate::catalog::client_opt() else {
                let _ = reply.send(None);
                nj_machine::idle::invalidate();
                return;
            };
            nj_base::task::spawn_small("home collections", move || {
                let _ = reply.send(client.jf().and_then(|j| j.home_collections()));
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::HomeRows { edit, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::catalog::session::ui_prefs::save(|prefs| edit.apply(prefs)));
                nj_machine::idle::invalidate();
            });
        }
        // playback-features slice
        PreferenceCmd::AudioFallback { slot, language, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::catalog::session::ui_prefs::save(|prefs| {
                    if let Some(l) = prefs.audio_fallbacks.get_mut(usize::from(slot)) { *l = language; }
                }));
                nj_machine::idle::invalidate();
            });
        }
        // subtitle-features slice
        PreferenceCmd::FavoriteLanguages { codes, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::catalog::session::ui_prefs::save(|prefs| prefs.favorite_languages = codes));
                nj_machine::idle::invalidate();
            });
        }
        // display-misc slice: the server is the one signed in when the page asked
        PreferenceCmd::FallbackFonts { reply } => {
            let Some(client) = crate::catalog::client_opt() else {
                let _ = reply.send(None);
                nj_machine::idle::invalidate();
                return;
            };
            nj_base::task::spawn_small("fallback fonts", move || {
                let _ = reply.send(client.jf().and_then(|j| crate::jf::fallback_font::list(&j)));
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::FallbackFont { name, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::catalog::session::ui_prefs::save(|prefs| prefs.fallback_font = name));
                nj_machine::idle::invalidate();
            });
        }
        // library-modes slice
        PreferenceCmd::LibraryView { key, view, reply } => {
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::catalog::session::ui_prefs::save(|prefs| { prefs.library_view_picks.insert(key, view); }));
                nj_machine::idle::invalidate();
            });
        }
        PreferenceCmd::Ui { key, value, reply } => {
            // An unknown key (a row a newer table had) writes nothing and reports a failure.
            let Some(row) = crate::screens::ui_pref_rows::row(key) else {
                let _ = reply.send(false);
                return;
            };
            let set = row.set;
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::catalog::session::ui_prefs::save(|prefs| set(prefs, value)));
                nj_machine::idle::invalidate();
            });
        }
        // home-layouts slice: the profile is the one signed in when the page wrote
        PreferenceCmd::HomeLayout { rows, reply } => {
            let user = crate::catalog::session::current_profile_key();
            let _ = nj_base::storage_worker::submit_retained(move || {
                let _ = reply.send(crate::catalog::session::save_layout(&user, rows));
                nj_machine::idle::invalidate();
            });
        }
        // answered by the bridge, which holds the Hubs store; an empty list here
        PreferenceCmd::HomeLayoutRows { reply } => {
            let _ = reply.send(Vec::new());
        }
    }
}

#[cfg(test)]
mod tests {
    /// The Ui command reaches the durable session write through the storage worker, and the
    /// receipt says so; an unknown key writes nothing.
    #[test]
    fn a_ui_preference_command_writes_the_session_durably() {
        use crate::catalog::session::TimeFormat;
        let _g = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("ui-pref-command");
        let (reply, receipt) = std::sync::mpsc::channel();
        super::execute(super::PreferenceCmd::Ui { key: "time_format", value: 1, reply });
        nj_base::storage_worker::drain_for_test();
        assert_eq!(receipt.recv(), Ok(true), "the write is durable");
        assert_eq!(crate::catalog::session::peek().ui_prefs.time_format, TimeFormat::H12);
        assert_eq!(crate::catalog::session::load().ui_prefs.time_format, TimeFormat::H12, "it survives a restart");

        let (reply, receipt) = std::sync::mpsc::channel();
        super::execute(super::PreferenceCmd::Ui { key: "no_such_row", value: 1, reply });
        nj_base::storage_worker::drain_for_test();
        assert_eq!(receipt.recv(), Ok(false));
        assert_eq!(crate::catalog::session::load().ui_prefs.time_format, TimeFormat::H12, "nothing else moved");
    }

    /// subtitle-features slice: Favorite Languages' list is written whole, durably, and read back
    /// after a restart.
    #[test]
    fn a_favorite_languages_command_writes_the_list_durably() {
        let _g = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("favorite-languages-command");
        let (reply, receipt) = std::sync::mpsc::channel();
        super::execute(super::PreferenceCmd::FavoriteLanguages { codes: vec!["pol".into(), "eng".into()], reply });
        nj_base::storage_worker::drain_for_test();
        assert_eq!(receipt.recv(), Ok(true));
        assert_eq!(crate::catalog::session::load().ui_prefs.favorite_languages, ["pol", "eng"], "it survives a restart");
    }

    /// playback-features slice: a fallback language's pick is written to its own slot, durably;
    /// "" clears it.
    #[test]
    fn an_audio_fallback_command_writes_its_slot_durably() {
        let _g = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("audio-fallback-command");
        let set = |slot, language: &str| {
            let (reply, receipt) = std::sync::mpsc::channel();
            super::execute(super::PreferenceCmd::AudioFallback { slot, language: language.into(), reply });
            nj_base::storage_worker::drain_for_test();
            receipt.recv()
        };
        assert_eq!(set(1, "fre"), Ok(true));
        assert_eq!(set(0, "eng"), Ok(true));
        assert_eq!(crate::catalog::session::load().ui_prefs.audio_fallbacks, ["eng", "fre", ""]);
        assert_eq!(set(0, ""), Ok(true));
        assert_eq!(crate::catalog::session::peek().ui_prefs.audio_fallback_languages().collect::<Vec<_>>(), ["fre"]);
    }

    /// home-layouts slice: Home Screen Layout is written for the profile signed in, durably,
    /// survives a restart, and is that profile's alone; a placed row the editor did not list (Home
    /// lacked it then) keeps its place and its hidden flag.
    #[test]
    fn a_home_layout_command_writes_the_profiles_layout_durably() {
        use crate::catalog::session::{self, HomeLayoutRow};
        let _g = nj_base::testlock::serial();
        let _session = session::TempSession::new("home-layout-command");
        let row = |id: &str, hidden| HomeLayoutRow { id: id.into(), hidden, ..Default::default() };
        let write = |user: &str, rows: Vec<HomeLayoutRow>| {
            session::set_jellyfin_profile(Some(user));
            let (reply, receipt) = std::sync::mpsc::channel();
            super::execute(super::PreferenceCmd::HomeLayout { rows, reply });
            nj_base::storage_worker::drain_for_test();
            receipt.recv()
        };
        assert_eq!(write("anna", vec![row("home.nextup", false), row("home.continue", true)]), Ok(true));
        assert_eq!(write("ben", vec![row("home.mymedia", true)]), Ok(true));
        session::set_jellyfin_profile(None);
        let restarted = session::load();
        assert_eq!(restarted.layout_for(&session::jellyfin_profile_key("anna")),
            [row("home.nextup", false), row("home.continue", true)], "it survives a restart");
        assert_eq!(restarted.layout_for(&session::jellyfin_profile_key("ben")), [row("home.mymedia", true)], "each profile its own");
        assert!(restarted.layout_for("").is_empty(), "nobody else's");
        // Continue Watching is empty now, so the editor lists the other row alone and moves nothing
        assert_eq!(write("anna", vec![row("home.nextup", false)]), Ok(true));
        session::set_jellyfin_profile(None);
        assert_eq!(session::load().layout_for(&session::jellyfin_profile_key("anna")),
            [row("home.nextup", false), row("home.continue", true)], "the absent row stays hidden in its place");
        assert_eq!(write("anna", vec![row("home.mymedia", false), row("home.nextup", true)]), Ok(true));
        session::set_jellyfin_profile(None);
        assert_eq!(session::load().layout_for(&session::jellyfin_profile_key("anna")),
            [row("home.mymedia", false), row("home.nextup", true), row("home.continue", true)], "after the row above it");
        let mut forget = session::load();
        forget.set_layout_for(&session::jellyfin_profile_key("ben"), Vec::new());
        assert_eq!(forget.home_layouts.len(), 1, "an empty layout is forgotten");
    }

    /// library-modes slice: the Library's View Mode pick is kept for its own listing, durably,
    /// and Default Library View Mode is left as it was.
    #[test]
    fn a_library_view_pick_is_kept_for_its_listing_alone() {
        use crate::catalog::session::ui_prefs::{view_pick_key, LibraryView};
        let _g = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("library-view-command");
        let (reply, receipt) = std::sync::mpsc::channel();
        super::execute(super::PreferenceCmd::LibraryView { key: view_pick_key(5, None), view: LibraryView::List, reply });
        nj_base::storage_worker::drain_for_test();
        assert_eq!(receipt.recv(), Ok(true));
        let prefs = crate::catalog::session::load().ui_prefs;
        assert_eq!((prefs.library_view_of(5, None), prefs.library_view_of(6, None), prefs.library_view),
            (LibraryView::List, LibraryView::Poster, LibraryView::Poster));
    }
}
