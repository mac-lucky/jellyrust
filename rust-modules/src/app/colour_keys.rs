//! controls-debug slice: **what a colour button does** (Settings > Controls > Red, Green, Yellow and
//! Blue Button Action, Litefin's `RemoteButtonManager`), and Colored Buttons Reveal OSD.
//!
//! A colour button is unbound by itself (`ui::consts::colour`), so it stays as inert as LG's
//! checklist item 40 wants until Settings gives it an action. Each action reaches the existing
//! command it names, as the loop's own arms and requests do: Play / Pause becomes the remote's
//! Play/Pause key wherever it is pressed; in the player the panel actions open the panel its disc
//! opens (`bridge::open_player_overlay`), taking over from another panel as the panels' own rows
//! hand over, Stats for nerds flips as the More menu flips it, the chapter steps seek as the
//! transport's chapter buttons do, and Show controls brings the transport up as pointer motion
//! does; off the player Return to Home is the rail's Home and Open a random item the rail's Random,
//! over Settings or another panel too, which they close first as BACK would (Litefin's
//! `router.reset('/home')` and `randomItem` act on every page but the player), on every signed-in
//! page: the sign-in, Who's watching and first-run pages, nobody signed in yet, leave the key
//! inert. Send Wake-on-LAN works anywhere (`jf::wol::send_now`). An action with no
//! meaning where it is pressed leaves the key inert there, as Litefin ignores it.
//!
//! Colored Buttons Reveal OSD: JellyRust has no stealth layout to reveal from (OSD Layout offers
//! Left aligned and Centered), so the reveal is the transport coming up with an action pressed in
//! the player; a button set to None stays inert there too.
use std::ffi::c_uint;

use crate::catalog::session::ui_prefs::{ColourAction, UiPrefs};
use crate::screens::player::overlay::OverlayKind;
use crate::screens::registry::AppArg;
use crate::ui::consts::Colour;

/// The action Settings gives `colour`.
pub(super) fn action(prefs: &UiPrefs, colour: Colour) -> ColourAction {
    match colour {
        Colour::Red => prefs.remote_red,
        Colour::Green => prefs.remote_green,
        Colour::Yellow => prefs.remote_yellow,
        Colour::Blue => prefs.remote_blue,
    }
}

/// What one press of a colour button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Plan {
    /// Nothing: the press goes on as the inert key it always was.
    Pass,
    /// The remote key at this `wcode`, every edge of it, in the button's place.
    Rekey(c_uint),
    /// A panel of the player, as its disc opens it.
    Overlay(OverlayKind),
    /// Stats for nerds on or off, as the More menu's row flips it.
    Stats,
    /// The transport up.
    ShowOsd,
    /// The transport's chapter buttons.
    Chapter { forward: bool },
    /// The rail's Home.
    Home,
    /// The rail's Random.
    Random,
    Wol,
}

/// PURE: what `action` does pressed in the player or off it.
pub(super) fn plan(action: ColourAction, in_player: bool) -> Plan {
    use ColourAction as A;
    match (action, in_player) {
        (A::None, _) => Plan::Pass,
        (A::PlayPause, _) => Plan::Rekey(crate::ui::consts::WCODE_PLAYPAUSE),
        (A::SendWol, _) => Plan::Wol,
        (A::Home, false) => Plan::Home,
        (A::RandomItem, false) => Plan::Random,
        (A::Home | A::RandomItem, true) => Plan::Pass,
        (_, false) => Plan::Pass,
        (A::PlayerSubtitles, true) => Plan::Overlay(OverlayKind::Tracks { tab: 1 }),
        (A::PlayerAudio, true) => Plan::Overlay(OverlayKind::Tracks { tab: 0 }),
        (A::PlayerSettings, true) => Plan::Overlay(OverlayKind::More { quality: false }),
        (A::PlayerSubtitleOffset, true) => Plan::Overlay(OverlayKind::Timing),
        (A::PlayerChapters, true) => Plan::Overlay(OverlayKind::Chapters),
        (A::PlayerPlaybackInfo, true) => Plan::Stats,
        (A::PlayerShowOsd, true) => Plan::ShowOsd,
        (A::PlayerPreviousChapter, true) => Plan::Chapter { forward: false },
        (A::PlayerNextChapter, true) => Plan::Chapter { forward: true },
    }
}

/// PURE: whether a press planned as `plan` in the player also brings the transport up (Colored
/// Buttons Reveal OSD). The remote's own key does what it always does.
pub(super) fn reveals(plan: Plan, in_player: bool, reveal: bool) -> bool {
    in_player && reveal && !matches!(plan, Plan::Pass | Plan::Rekey(_))
}

/// **A colour button's press, ahead of the key ladder.** `Some((sym, wcode))` carries on through
/// the ladder (the press as it was, or the remote key it stands for); `None` when its action took
/// it. The action runs on a fresh press; its key-up and repeats are taken with it.
pub(super) fn ingest(app: &mut super::App, sym: c_uint, wcode: c_uint, state: u32) -> Option<(c_uint, c_uint)> {
    let Some(colour) = crate::ui::consts::colour(wcode) else { return Some((sym, wcode)) };
    // a lab build's diagnostics trigger is a colour button, and it outranks Settings
    if crate::ui::consts::is_bound(sym, wcode) {
        return Some((sym, wcode));
    }
    let prefs = crate::catalog::session::peek().ui_prefs.clone();
    let in_player = matches!(app.route(), AppArg::Player);
    let plan = match plan(action(&prefs, colour), in_player) {
        Plan::Home | Plan::Random if !signed_in_page(&app.route()) => Plan::Pass,
        // a failed playback's read-out and the player's questions keep every key
        plan if in_player && player_busy(app) => if matches!(plan, Plan::Rekey(_)) { plan } else { Plan::Pass },
        Plan::Overlay(OverlayKind::Chapters) if !crate::appkit::chapters_panel::has_chapters(app.bridge.metadata_view()) => Plan::Pass,
        // the Timing capsule is the Subtitles panel's, offered while a subtitle is on
        Plan::Overlay(OverlayKind::Timing) if crate::route::cur_sub_sid(&app.player.session) <= 0 => Plan::Pass,
        plan => plan,
    };
    match plan {
        Plan::Pass => return Some((sym, wcode)),
        Plan::Rekey(to) => return Some((0, to)),
        _ => {}
    }
    // a repeat is only a repeat of a press seen going down, as the ladder reads it (`App::down_sym`)
    let down = (state & 0xff) == 1;
    if !down || (state & 0x100 != 0 && sym == app.down_sym) {
        return None;
    }
    app.down_sym = sym;
    let now = super::clock::now();
    app.last_input = now;
    nj_base::eventlog::log(&format!("colour key: {colour:?} -> {plan:?}"));
    match plan {
        Plan::Overlay(kind) => {
            // another of the player's panels up hands over as its own rows hand over (`TrackOk::
            // OpenTiming`): dismissed, then this one presented; one in the same slot is re-addressed.
            // One asked for earlier this frame is not up yet: this press replaces it.
            app.pages.unpark(|op| matches!(op, nj_machine::machine::NavOp::Present(AppArg::PlayerOverlay(_))));
            if super::bridge::player_overlay_kind(&app.pages).is_some_and(|up| up.slot() != kind.slot()) {
                super::bridge::dismiss_player_overlays(&mut app.pages);
            }
            super::bridge::open_player_overlay(&app.player.session, app.bridge.metadata_view(), &mut app.pages, kind);
            extend_hud(app, now);
        }
        Plan::Stats => super::diagnostics::toggle(),
        Plan::ShowOsd => reveal(app, now),
        Plan::Chapter { forward } => {
            let starts = crate::appkit::chapters_panel::chapter_starts(app.bridge.metadata_view());
            let at = crate::player::intended_pos_ns(&app.player.session) / 1_000_000;
            if let Some(ms) = crate::appkit::chapters_panel::chapter_jump(&starts, at, forward) {
                super::playback::commit_seek(ms * 1_000_000, &mut app.repause_at);
            }
        }
        Plan::Home | Plan::Random => {
            // followups slice: a panel up (Settings, a menu) closes first, as BACK would
            super::bridge::dismiss_surfaces(&mut app.pages);
            if plan == Plan::Random {
                super::bridge::pick_random(&mut app.pages, &mut app.bridge, None);
            } else if !matches!(app.route(), AppArg::Home) {
                super::bridge::nav_home(&mut app.pages, None);
            }
        }
        Plan::Wol => crate::jf::wol::send_now(),
        Plan::Pass | Plan::Rekey(_) => {}
    }
    if reveals(plan, in_player, !prefs.colour_reveal_off) {
        reveal(app, now);
    }
    nj_machine::idle::invalidate();
    None
}

/// A page someone is signed in on: not the sign-in, who's-watching or first-run pages.
fn signed_in_page(route: &AppArg) -> bool {
    !matches!(route, AppArg::Login | AppArg::Profiles | AppArg::Onboard)
}

/// The player is showing its failure read-out or asking a question: the key is theirs.
fn player_busy(app: &super::App) -> bool {
    crate::appkit::player_hud::transport_hidden(&app.player.session)
        || super::bridge::player(&app.pages).is_some_and(|player| player.asking())
}

/// The transport's linger after a control, as a disc's OK leaves it (`activate_player_row`).
fn extend_hud(app: &mut super::App, now: u32) {
    if let Some(player) = super::bridge::player_mut(&mut app.pages) {
        player.hud.extend(now, crate::screens::player::input::HUD_LINGER_MS);
        player.publish();
    }
}

/// The transport up, as pointer motion brings it: a hand dismissal cleared and the linger restarted.
fn reveal(app: &mut super::App, now: u32) {
    if let Some(player) = super::bridge::player_mut(&mut app.pages) {
        player.hud.dismissed = false;
        player.hud.extend(now, crate::screens::player::input::HUD_LINGER_MS);
        player.publish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::session::ui_prefs::ColourAction as A;

    /// Each button reads its own action, and every action is None until Settings gives one.
    #[test]
    fn each_button_reads_its_own_action() {
        let p = UiPrefs { remote_red: A::Home, remote_green: A::PlayPause, remote_yellow: A::SendWol, remote_blue: A::PlayerChapters,
            ..Default::default() };
        assert_eq!([Colour::Red, Colour::Green, Colour::Yellow, Colour::Blue].map(|c| action(&p, c)),
            [A::Home, A::PlayPause, A::SendWol, A::PlayerChapters]);
        for c in [Colour::Red, Colour::Green, Colour::Yellow, Colour::Blue] {
            assert_eq!(action(&UiPrefs::default(), c), A::None);
            assert_eq!(plan(action(&UiPrefs::default(), c), true), Plan::Pass, "inert by default in the player");
            assert_eq!(plan(action(&UiPrefs::default(), c), false), Plan::Pass, "and off it");
        }
    }

    /// Every action, in the player and off it, reaches the command it names: the player's panels
    /// as their discs open them, Play / Pause as the remote's own key, the rail's Home and Random
    /// off the player only, Wake-on-LAN anywhere; what has no meaning where it is pressed passes.
    #[test]
    fn each_action_dispatches_to_its_command_in_and_out_of_the_player() {
        use crate::appkit::player_hud::{BTN_AUDIO, BTN_SUBTITLES};
        // the discs' own tabs (`activate_player_row`: Subtitles opens tab 1, Audio tab 0)
        let disc_tab = |btn: i32| if btn == 0 { 1 } else { 0 };
        let table = [
            (A::None, Plan::Pass, Plan::Pass),
            (A::Home, Plan::Pass, Plan::Home),
            (A::PlayPause, Plan::Rekey(crate::ui::consts::WCODE_PLAYPAUSE), Plan::Rekey(crate::ui::consts::WCODE_PLAYPAUSE)),
            (A::PlayerSubtitles, Plan::Overlay(OverlayKind::Tracks { tab: disc_tab(BTN_SUBTITLES) }), Plan::Pass),
            (A::PlayerAudio, Plan::Overlay(OverlayKind::Tracks { tab: disc_tab(BTN_AUDIO) }), Plan::Pass),
            (A::PlayerSettings, Plan::Overlay(OverlayKind::More { quality: false }), Plan::Pass),
            (A::PlayerSubtitleOffset, Plan::Overlay(OverlayKind::Timing), Plan::Pass),
            (A::PlayerChapters, Plan::Overlay(OverlayKind::Chapters), Plan::Pass),
            (A::PlayerPlaybackInfo, Plan::Stats, Plan::Pass),
            (A::PlayerShowOsd, Plan::ShowOsd, Plan::Pass),
            (A::PlayerPreviousChapter, Plan::Chapter { forward: false }, Plan::Pass),
            (A::PlayerNextChapter, Plan::Chapter { forward: true }, Plan::Pass),
            (A::SendWol, Plan::Wol, Plan::Wol),
            (A::RandomItem, Plan::Pass, Plan::Random),
        ];
        assert_eq!(table.len(), A::LADDER.len(), "every action is graded");
        for (action, in_player, off_player) in table {
            assert_eq!(plan(action, true), in_player, "{action:?} in the player");
            assert_eq!(plan(action, false), off_player, "{action:?} off the player");
        }
        // Play / Pause is the remote's own key: the ladder classifies it as that key
        assert_eq!(crate::ui::consts::classify(0, crate::ui::consts::WCODE_PLAYPAUSE), crate::ui::consts::Key::PlayPause);
    }

    /// Colored Buttons Reveal OSD: an action pressed in the player also brings the transport up
    /// while it is on (its default), and leaves it as it was while off; a button with no action, a
    /// press off the player and the remote's own Play/Pause key reveal nothing of their own.
    #[test]
    fn coloured_buttons_reveal_the_osd_with_their_action() {
        assert!(!UiPrefs::default().colour_reveal_off, "on by default, as in Litefin");
        for action in A::LADDER {
            let in_player = plan(action, true);
            let acts = !matches!(in_player, Plan::Pass | Plan::Rekey(_));
            assert_eq!(reveals(in_player, true, true), acts, "{action:?}");
            assert!(!reveals(in_player, true, false), "{action:?}: off, nothing is revealed");
            assert!(!reveals(plan(action, false), false, true), "{action:?}: off the player there is no transport");
        }
        assert!(reveals(Plan::Chapter { forward: true }, true, true));
        assert!(!reveals(Plan::Pass, true, true), "an inert button stays inert (LG checklist item 40)");
    }
}
