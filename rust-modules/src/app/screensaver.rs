//! display-misc slice: **when the screensaver comes up, and how it leaves** (Settings > Display >
//! Display time, Prevent screensaver during playback; the page is `screens::screensaver`).
//!
//! Litefin's `ScreensaverManager` polls the platform's idle time every 5 s and shows its plugin
//! once the delay has passed, never while a video plays; any key or click hides it and does
//! nothing else. Here the loop pushes `AppArg::Screensaver` once the delay has passed since the
//! last fresh key or pointer move (`App::last_input`), and pops it on the next one, which is
//! swallowed with the rest of its press.
//!
//! Never over the player: the player page owns the hardware video plane and the loop keeps it on
//! top while a film is loaded (`run::pump_play`), so a page pushed over it would end playback; a
//! paused film is the player's too. Nor over a trailer the viewer promoted to full screen, which
//! Litefin plays in its player. Prevent screensaver during playback then governs the one other
//! picture that plays, a detail page's background trailer: on, the screensaver waits until it
//! stops. Whatever held it off, the delay starts again when it ends, and on a return to the
//! foreground, as Litefin's manager restarts its idle clock on `player:stopped`. shortcut: never
//! over a surface (Settings, a menu, a panel) either, since a page pushed while one is up stands
//! under it; present the screensaver as a surface to reach those.
use super::{App, SDL_KEYDOWN, SDL_KEYUP, SDL_MOUSEBUTTONDOWN, SDL_MOUSEBUTTONUP, SDL_MOUSEMOTION, SDL_MOUSEWHEEL};
use crate::screens::registry::AppArg;

/// What the screensaver's start depends on, gathered for [`due`].
#[derive(Clone, Copy)]
pub(crate) struct Idle<'a> {
    /// Display time, in ms; 0 is Never.
    pub(crate) delay_ms: u32,
    /// Since the last fresh key or pointer move, or the end of what last held it off.
    pub(crate) idle_ms: u32,
    /// The top page.
    pub(crate) top: Option<&'a AppArg>,
    /// A surface (Settings, a menu, a panel) is up, or a page navigation is under way.
    pub(crate) busy: bool,
}

/// Is the screensaver due now? Display time set and passed, the top page neither the player nor
/// the screensaver, and nothing over or leaving it.
pub(crate) fn due(i: Idle<'_>) -> bool {
    i.delay_ms > 0 && i.idle_ms >= i.delay_ms && !i.busy
        && i.top.is_some_and(|top| !matches!(top, AppArg::Player | AppArg::Screensaver))
}

/// Does playback hold the screensaver off (and restart its delay)? The player page, a trailer
/// promoted to full screen, and with Prevent screensaver during playback on, a playing background
/// trailer.
pub(crate) fn held_off(top: Option<&AppArg>, full_trailer: bool, trailer: bool, prevent: bool) -> bool {
    matches!(top, Some(AppArg::Player)) || full_trailer || (prevent && trailer)
}

/// Display time in ms; under the dev trigger `nativejelly-screensaverms` (read once) that many
/// instead, a capture's short delay.
fn delay_ms(seconds: u16) -> u32 {
    #[cfg(feature = "devtriggers")]
    if seconds > 0 {
        static SHORT: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
        let short = SHORT.get_or_init(|| nj_base::devtrig::read("screensaverms").and_then(|v| v.trim().parse().ok()));
        if let Some(ms) = *short {
            return ms;
        }
    }
    u32::from(seconds) * 1000
}

/// Push the screensaver once it is [`due`]; every loop iteration. Never in a controlled boot or
/// a replay, which must draw the same frames on every run.
pub(super) fn tick(app: &mut App, now: u32) {
    if app.boot_initial.is_some() || crate::stores::tape::active() {
        return;
    }
    let prefs = &crate::catalog::session::peek().ui_prefs;
    let top = app.pages.top_arg();
    let full_trailer = app.pages.top_screen().and_then(|s| s.as_any())
        .and_then(|s| s.downcast_ref::<crate::screens::detail::DetailScreen>())
        .is_some_and(crate::screens::detail::DetailScreen::full_trailer);
    if app.backgrounded || held_off(top, full_trailer, crate::player::preview::bound_or_playing(), prefs.screensaver_playback_prevent) {
        app.screensaver_held.restart(now);
        return;
    }
    let held = &app.screensaver_held;
    let idle = Idle {
        delay_ms: delay_ms(prefs.screensaver_delay.0),
        idle_ms: now.wrapping_sub(app.last_input).min(now.wrapping_sub(held.quiet)),
        top,
        busy: app.pages.surface_up() || app.pages.has_pending_navigation(),
    };
    let landing = held.asked.is_some_and(|at| now.wrapping_sub(at) < LANDING_MS);
    if due(idle) && !landing {
        nj_base::eventlog::log(&format!("screensaver: up after {} ms idle", idle.idle_ms));
        app.screensaver_held.asked = Some(now);
        super::bridge::nav_push(&mut app.pages, AppArg::Screensaver);
    }
}

/// The press that dismissed the screensaver: its key, until when its repeats are still its (a
/// key-up the platform eats must not leave the key swallowed for good), and whether it was a
/// pointer button's.
#[derive(Default)]
pub(super) struct Held {
    /// The key: its sym, and its wcode, which is all a key without a sym has (BACK, the
    /// transport and colour keys).
    key: (u32, u32),
    until: u32,
    button: bool,
    /// When the loop last asked for the page, which lands a few frames later; it is not asked
    /// again meanwhile.
    asked: Option<u32>,
    /// When what last held the screensaver off ended (playback, a background): the delay counts
    /// from here too.
    quiet: u32,
}

impl Held {
    /// The delay starts again at `now`: playback holds it off, or the app came back to the
    /// foreground.
    pub(super) fn restart(&mut self, now: u32) {
        self.quiet = now;
    }
}

/// How long an asked-for page may take to land before it is asked for again.
const LANDING_MS: u32 = 2_000;

/// How long after the dismissing key-down its first auto-repeat may still arrive: the press
/// machine's own hold ceiling (`ui::press`'s `MAX_HOLD_MS`), past the initial repeat delays seen
/// (X11's 660 ms).
const FIRST_REPEAT_MS: u32 = 1_000;

/// How long after each of its repeats a press of the same key is still the dismissing one.
const HELD_MS: u32 = 500;

/// Is `b` the key `a` is: the same sym, or for a key without one, the same wcode.
fn same_key(a: (u32, u32), b: (u32, u32)) -> bool {
    if a.0 != 0 { a.0 == b.0 } else { a.1 != 0 && a.1 == b.1 }
}

/// Does the SDL event `et` dismiss the screensaver, or belong to the press that did? Then nothing
/// else may act on it: the caller drops it. A dismissal pops the page and counts as input, so the
/// idle clock starts again from it.
pub(super) fn swallow(app: &mut App, et: u32, now: u32) -> bool {
    let up = matches!(app.pages.top_arg(), Some(AppArg::Screensaver));
    let key = || {
        let (_, wcode, sym) = super::events::decode_key(&app.ev);
        (sym, wcode)
    };
    let held = &mut app.screensaver_held;
    let ours = |held: &Held, k| same_key(held.key, k) && (held.until.wrapping_sub(now) as i32) >= 0;
    // a button pressed while the screensaver is down starts a press of its own: a dismissing
    // click whose button-up never came must not take this one's
    if et == SDL_MOUSEBUTTONDOWN && !up {
        held.button = false;
    }
    match et {
        SDL_KEYDOWN if ours(held, key()) => {
            held.until = now.wrapping_add(HELD_MS);
            return true;
        }
        SDL_KEYUP if ours(held, key()) => {
            held.key = (0, 0);
            return true;
        }
        SDL_MOUSEBUTTONUP if std::mem::take(&mut held.button) => return true,
        _ => {}
    }
    if !up || !matches!(et, SDL_KEYDOWN | SDL_MOUSEBUTTONDOWN | SDL_MOUSEMOTION | SDL_MOUSEWHEEL) {
        return false;
    }
    held.asked = None;
    if et == SDL_KEYDOWN {
        (held.key, held.until, held.button) = (key(), now.wrapping_add(FIRST_REPEAT_MS), false);
    } else {
        held.button = et == SDL_MOUSEBUTTONDOWN;
    }
    app.last_input = now;
    // a second event before the dismissal lands is the same wake-up: one pop, or the page under
    // the screensaver would go too
    if !app.pages.has_pending_navigation() {
        nj_base::eventlog::log("screensaver: dismissed");
        super::bridge::nav_pop(&mut app.pages);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn idle(top: &AppArg) -> Idle<'_> {
        Idle { delay_ms: 60_000, idle_ms: 60_000, top: Some(top), busy: false }
    }

    /// After Display time with no input, outside playback; never with Display time at Never,
    /// before the delay, over the player, over itself or under a surface.
    #[test]
    fn the_screensaver_is_due_after_the_delay_outside_playback() {
        let home = AppArg::Home;
        assert!(due(idle(&home)));
        assert!(due(Idle { idle_ms: 600_000, ..idle(&home) }));
        assert!(!due(Idle { delay_ms: 0, idle_ms: u32::MAX, ..idle(&home) }), "Never is every build's: no screensaver");
        assert!(!due(Idle { idle_ms: 59_999, ..idle(&home) }), "not before the delay");
        assert!(!due(idle(&AppArg::Player)), "never over the player");
        assert!(!due(idle(&AppArg::Screensaver)), "once is enough");
        assert!(!due(Idle { busy: true, ..idle(&home) }), "not under a surface or mid-navigation");
        assert!(!due(Idle { top: None, ..idle(&home) }));
        assert_eq!(delay_ms(300), 300_000);
        assert_eq!(delay_ms(0), 0, "Never stays never, whatever a trigger says");
    }

    /// The player and a full-screen trailer always hold it off; a background trailer only with
    /// Prevent screensaver during playback on.
    #[test]
    fn playback_holds_the_screensaver_off() {
        let (home, player) = (AppArg::Home, AppArg::Player);
        assert!(held_off(Some(&player), false, false, false), "a film, paused or playing");
        assert!(held_off(Some(&home), true, true, false), "a trailer the viewer promoted to full screen, Prevent or not");
        assert!(!held_off(Some(&home), false, true, false), "a background trailer does not by default");
        assert!(held_off(Some(&home), false, true, true), "Prevent keeps it off while one plays");
        assert!(!held_off(Some(&home), false, false, true), "and only then");
    }

    /// The dismissing key is its sym, or for a key without one (BACK, wcode 482) its wcode.
    #[test]
    fn a_key_without_a_sym_is_its_wcode() {
        assert!(same_key((1073741905, 0), (1073741905, 7)));
        assert!(!same_key((1073741905, 0), (1073741906, 0)));
        assert!(same_key((0, 482), (0, 482)), "BACK");
        assert!(!same_key((0, 482), (0, 412)));
        assert!(!same_key((0, 0), (0, 0)), "nothing is no key");
    }
}
