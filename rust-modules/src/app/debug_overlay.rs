//! controls-debug slice: **the debug overlay** (Settings > Debug > Show Debug Overlay, Litefin's
//! debug console): the event log's latest lines in a panel at a corner of the screen, over the page
//! and over the player, in the width, height and corner Settings > Debug gives it. It steps aside
//! while a surface is up (Settings, a menu, a player panel), so at Full by Full it still never
//! covers the page that turns it off ([`DebugOverlay::drawn`]).
//!
//! It shows exactly what the event log writes: the lines come from the log's own in-memory tail
//! (`nj_base::eventlog::try_tail`), which holds each line after the log's redaction
//! (`eventlog::scrub`), so no token or header value reaches it that the file would not carry, and
//! it leaves out the bytes of every text event (what was typed), which the file keeps for a field
//! that is not secret ([`without_typed_bytes`]; a secret field's are in neither). The
//! frame never waits for it: the copy is taken with a `try_lock` at most every [`COPY_MS`] and only
//! when the log has a line the copy lacks, and no file is read. Like Stats for nerds it is an
//! engineering instrument (the `DIAGNOSTIC` size rung over the panel ground, `ui/CLAUDE.md`), takes no
//! keys and draws only while Enable Debug Logs is on.
use crate::catalog::session::ui_prefs::{OverlayPosition, OverlaySize, UiPrefs};
use crate::ui::consts::{SCR_H, SCR_W};
use crate::ui::label::Label;
use crate::ui::{theme, Painter, Rect};
use std::ffi::CString;

/// How often the copy may be refreshed: the event log can write several lines a second, and the
/// panel repaints the frame each time it changes.
pub(crate) const COPY_MS: u32 = 500;
const PAD: f32 = 16.0;
const LINE_H: f32 = 24.0;
/// Litefin's distance from the screen's edges, none once either axis is Full.
const MARGIN: f32 = 20.0;

/// The panel's box for Overlay Width, Height and Position, Litefin's sizes on the 1920x1080 canvas.
pub(crate) fn geometry(width: OverlaySize, height: OverlaySize, position: OverlayPosition) -> Rect {
    let w = match width {
        OverlaySize::Small => 450.0,
        OverlaySize::Medium => 600.0,
        OverlaySize::Large => 800.0,
        OverlaySize::Full => SCR_W,
    };
    let h = match height {
        OverlaySize::Small => 300.0,
        OverlaySize::Medium => 400.0,
        OverlaySize::Large => 600.0,
        OverlaySize::Full => SCR_H,
    };
    let margin = if width == OverlaySize::Full || height == OverlaySize::Full { 0.0 } else { MARGIN };
    let corner = position.corner();
    let x = if corner.left { margin } else { SCR_W - margin - w };
    let y = if corner.top { margin } else { SCR_H - margin - h };
    Rect::new(x, y, w, h)
}

/// Where the overlay stands now: `None` while it is off, or while the log it shows is off.
pub(crate) fn placed(p: &UiPrefs) -> Option<Rect> {
    (p.debug_overlay && !p.debug_logs_off).then(|| geometry(p.debug_overlay_width, p.debug_overlay_height, p.debug_overlay_position))
}

/// The overlay's state: the copy of the log's tail it draws, laid out for its box.
#[derive(Default)]
pub(crate) struct DebugOverlay {
    frame: Option<Rect>,
    /// The log's line count the copy was taken at.
    seq: u64,
    next_copy: u32,
    /// The latest lines wrapped to the box, oldest first, as many as it holds.
    lines: Vec<CString>,
    title: Option<CString>,
}

impl DebugOverlay {
    /// Follow the settings and the log; `true` when what is on screen changed (the caller asks for
    /// a frame). At rest, with nothing new logged, it answers `false`.
    pub(crate) fn update(&mut self, prefs: &UiPrefs, now: u32) -> bool {
        self.update_from(prefs, now, nj_base::eventlog::tail_seq(), nj_base::eventlog::try_tail)
    }

    /// [`update`](Self::update) over a log whose line count is `seq` and whose tail `tail` reads.
    fn update_from(&mut self, prefs: &UiPrefs, now: u32, seq: u64, tail: impl FnOnce() -> Option<(u64, Vec<String>)>) -> bool {
        let frame = placed(prefs);
        if frame != self.frame {
            let was_shown = self.frame.is_some();
            *self = Self { frame, ..Self::default() };
            if frame.is_none() {
                return was_shown;
            }
        }
        let Some(frame) = frame else { return false };
        let early = now.wrapping_sub(self.next_copy) > u32::MAX / 2;
        if self.title.is_some() && (seq == self.seq || early) {
            return false;
        }
        // a writer holds the tail: keep what is drawn and look again next frame
        let Some((seq, tail)) = tail() else { return false };
        self.seq = seq;
        self.next_copy = now.wrapping_add(COPY_MS);
        self.title = CString::new(nj_platform::i18n::msg::settings_controls_debug_overlay_title()).ok();
        self.lines = layout(&tail, frame);
        true
    }

    /// Where the panel draws this frame: nowhere while a surface is up (Settings, a menu, a player
    /// panel), so the control that turns it off is never under it, even at Full by Full.
    pub(crate) fn drawn(&self, surface_up: bool) -> Option<Rect> {
        self.frame.filter(|_| !surface_up && self.title.is_some())
    }

    pub(crate) fn draw(&self, surface_up: bool) {
        let (Some(frame), Some(title)) = (self.drawn(surface_up), &self.title) else { return };
        let p = Painter::root();
        p.rect(frame, theme::radius::base(), theme::panel_top(), theme::panel_bot(), 0.0);
        let x = frame.x + PAD;
        let w = frame.w - 2.0 * PAD;
        Label::new(title.as_ptr(), theme::size::DIAGNOSTIC, theme::text_secondary())
            .bold()
            .draw(p, Rect::new(x, frame.y + PAD, w, LINE_H));
        let top = frame.y + PAD + LINE_H;
        for (i, line) in self.lines.iter().enumerate() {
            Label::new(line.as_ptr(), theme::size::DIAGNOSTIC, theme::text_primary())
                .draw(p, Rect::new(x, top + i as f32 * LINE_H, w, LINE_H));
        }
    }

    #[cfg(test)]
    fn shown(&self) -> Vec<String> {
        self.lines.iter().map(|l| l.to_string_lossy().into_owned()).collect()
    }
}

/// How many lines the box holds under its title.
fn capacity(frame: Rect) -> usize {
    ((frame.h - 2.0 * PAD - LINE_H) / LINE_H).max(0.0) as usize
}

/// `tail` wrapped to `frame`'s width with nothing elided, the newest lines kept, oldest first.
/// Wrapped newest first and only until the box is full: the lines it has no room for are never
/// measured.
fn layout(tail: &[String], frame: Rect) -> Vec<CString> {
    let (width, room) = (frame.w - 2.0 * PAD, capacity(frame));
    let mut kept: Vec<String> = Vec::with_capacity(room);
    for line in tail.iter().rev() {
        if kept.len() == room {
            break;
        }
        let wrapped = crate::ui::widgets::diagnostic_lines(&without_typed_bytes(line), width, false);
        // a line taller than the room left shows its last rows, as the box's top cuts it
        kept.extend(wrapped.into_iter().rev().take(room - kept.len()));
    }
    kept.into_iter().rev().filter_map(|l| CString::new(l).ok()).collect()
}

/// A text or pre-edit event's line (`app::run`'s `text type=0x303 raw=...`) without its bytes,
/// which are what was typed: the overlay shows none, whatever field they were typed into. A key
/// event's line keeps its bytes, the remote's codes.
fn without_typed_bytes(line: &str) -> std::borrow::Cow<'_, str> {
    let typed = line.contains(" text type=0x") || line.contains(" edit type=0x");
    match line.find(" raw=") {
        Some(at) if typed => format!("{}<withheld>", &line[..at + " raw=".len()]).into(),
        _ => line.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefs(width: OverlaySize, height: OverlaySize, position: OverlayPosition) -> UiPrefs {
        UiPrefs { debug_overlay: true, debug_overlay_width: width, debug_overlay_height: height,
            debug_overlay_position: position, ..Default::default() }
    }

    /// Every width, height and corner: Litefin's sizes, 20 px in from the corner's two edges, flush
    /// once either axis is Full, and always on the canvas.
    #[test]
    fn the_overlay_stands_where_its_settings_put_it() {
        for width in OverlaySize::LADDER {
            for height in OverlaySize::LADDER {
                for position in OverlayPosition::LADDER {
                    let r = geometry(width, height, position);
                    let (w, h) = ([450.0, 600.0, 800.0, SCR_W][width as usize], [300.0, 400.0, 600.0, SCR_H][height as usize]);
                    assert_eq!((r.w, r.h), (w, h), "{width:?} x {height:?}");
                    let m = if width == OverlaySize::Full || height == OverlaySize::Full { 0.0 } else { 20.0 };
                    let c = position.corner();
                    assert_eq!(if c.left { r.x } else { SCR_W - r.x - r.w }, m, "{width:?} {height:?} {position:?}: side margin");
                    assert_eq!(if c.top { r.y } else { SCR_H - r.y - r.h }, m, "{width:?} {height:?} {position:?}: top or bottom margin");
                    assert!(r.x >= 0.0 && r.y >= 0.0 && r.x + r.w <= SCR_W && r.y + r.h <= SCR_H);
                    assert!(capacity(r) >= 9, "even the smallest box shows a screenful of lines");
                }
            }
        }
        assert_eq!(geometry(OverlaySize::Small, OverlaySize::Small, OverlayPosition::default()), Rect::new(1450.0, 760.0, 450.0, 300.0),
            "Litefin's default: small, bottom right");
    }

    /// Off by default; on, it shows nothing while the log it reads is off.
    #[test]
    fn the_overlay_is_off_by_default_and_needs_the_debug_logs() {
        assert_eq!(placed(&UiPrefs::default()), None);
        let mut p = prefs(OverlaySize::Small, OverlaySize::Small, OverlayPosition::TopLeft);
        assert!(placed(&p).is_some());
        p.debug_logs_off = true;
        assert_eq!(placed(&p), None);
    }

    /// The lines are the event log's own, redacted as the file writes them (the log's tail, read
    /// back here), and the box keeps the newest that fit it, nothing elided.
    #[test]
    fn the_overlay_shows_the_logs_redacted_lines() {
        let _g = nj_base::testlock::serial();
        nj_base::eventlog::log("debug-overlay-test: GET /videos/1/stream?ApiKey=OVERLAYSECRET&Static=true");
        // other tests log meanwhile: keep this test's line from the real tail, read once no writer
        // holds it
        let (seq, tail) = std::iter::repeat_with(nj_base::eventlog::try_tail).find_map(|t| t).unwrap();
        let mine: Vec<String> = tail.into_iter().filter(|l| l.contains("debug-overlay-test")).collect();
        assert!(!mine.is_empty(), "the log keeps its latest lines in memory");
        let p = prefs(OverlaySize::Large, OverlaySize::Medium, OverlayPosition::BottomLeft);
        let mut overlay = DebugOverlay::default();
        assert!(overlay.update_from(&p, 1_000, seq, || Some((seq, mine))), "turning it on draws it");
        let shown = overlay.shown().join(" ");
        assert!(shown.contains("debug-overlay-test") && shown.contains("ApiKey=<redacted>"), "{shown}");
        assert!(!shown.contains("OVERLAYSECRET"), "never a credential: {shown}");
        let many: Vec<String> = (0..80).map(|i| format!("line {i}")).collect();
        let mut overlay = DebugOverlay::default();
        overlay.update_from(&p, 1_000, 80, || Some((80, many)));
        let box_ = geometry(OverlaySize::Large, OverlaySize::Medium, OverlayPosition::BottomLeft);
        assert_eq!(overlay.shown().len(), capacity(box_), "as many as the box holds");
        assert_eq!(overlay.shown().last().map(String::as_str), Some("line 79"), "the newest at the foot");
    }

    /// A text or pre-edit event's bytes are what was typed: the overlay shows that the event came
    /// and never its hex, whatever page it was typed on, while a key event keeps its codes.
    #[test]
    fn the_overlay_never_shows_typed_bytes() {
        let typed: String = "hunter2".bytes().map(|b| format!("{b:02x}")).collect();
        let tail = vec![
            format!("[1200] text type=0x303 raw=0000000000000000{typed}00000000"),
            format!("[1210] edit type=0x302 raw={typed}"),
            "[1220] key type=0x300 raw=00000000000000000000000001e2000000000000".to_owned(),
        ];
        let p = prefs(OverlaySize::Full, OverlaySize::Medium, OverlayPosition::TopLeft);
        let mut overlay = DebugOverlay::default();
        overlay.update_from(&p, 1_000, 3, || Some((3, tail)));
        let shown = overlay.shown().join("\n");
        assert!(!shown.contains(&typed), "{shown}");
        assert!(shown.contains("[1200] text type=0x303 raw=<withheld>") && shown.contains("[1210] edit type=0x302 raw=<withheld>"), "{shown}");
        assert!(shown.contains("raw=00000000000000000000000001e2"), "a key keeps its codes: {shown}");
    }

    /// A new line asks for one frame, no sooner than the copy interval; with nothing new it asks
    /// for none however many frames pass; switching it off asks for the frame that clears it.
    #[test]
    fn the_overlay_repaints_for_a_new_line_and_is_quiet_at_rest() {
        let p = prefs(OverlaySize::Small, OverlaySize::Small, OverlayPosition::TopRight);
        let tail = |n: u64| move || Some((n, (0..n).map(|i| format!("line {i}")).collect::<Vec<_>>()));
        let mut overlay = DebugOverlay::default();
        assert!(overlay.update_from(&p, 1_000, 3, tail(3)));
        for now in [1_016, 1_600, 5_000, 60_000] {
            assert!(!overlay.update_from(&p, now, 3, tail(3)), "quiet at rest at {now}");
        }
        let mut overlay = DebugOverlay::default();
        overlay.update_from(&p, 1_000, 3, tail(3));
        assert!(!overlay.update_from(&p, 1_200, 4, tail(4)), "not before the copy interval");
        assert!(overlay.update_from(&p, 1_500, 4, tail(4)), "a new line repaints once the interval has passed");
        assert_eq!(overlay.shown().last().map(String::as_str), Some("line 3"));
        assert!(!overlay.update_from(&p, 1_516, 4, tail(4)));
        assert!(!overlay.update_from(&p, 2_100, 5, || None), "a held tail is not waited for");
        assert_eq!(overlay.shown().last().map(String::as_str), Some("line 3"), "and what is drawn stays");
        assert!(overlay.update_from(&UiPrefs::default(), 1_700, 4, tail(4)), "switching it off clears it");
        assert!(!overlay.update_from(&UiPrefs::default(), 1_800, 5, tail(5)));
        let moved = prefs(OverlaySize::Full, OverlaySize::Small, OverlayPosition::TopRight);
        let mut overlay = DebugOverlay::default();
        overlay.update_from(&p, 1_000, 3, tail(3));
        assert!(overlay.update_from(&moved, 1_010, 3, tail(3)), "a new size or corner repaints at once");
    }

    /// Full by Full covers the whole canvas, so it steps aside while any surface is up: the
    /// Settings page that turns it off, a menu or a player panel is never under it. With no
    /// surface it draws over the page in every size and corner.
    #[test]
    fn the_overlay_steps_aside_for_a_surface_in_every_size() {
        for width in OverlaySize::LADDER {
            for height in OverlaySize::LADDER {
                let p = prefs(width, height, OverlayPosition::BottomRight);
                let mut overlay = DebugOverlay::default();
                assert_eq!(overlay.drawn(false), None, "nothing before the first copy");
                overlay.update_from(&p, 1_000, 1, || Some((1, vec!["line".into()])));
                assert_eq!(overlay.drawn(false), Some(geometry(width, height, OverlayPosition::BottomRight)), "{width:?} {height:?}");
                assert_eq!(overlay.drawn(true), None, "{width:?} {height:?}: a surface is up");
            }
        }
        assert_eq!(geometry(OverlaySize::Full, OverlaySize::Full, OverlayPosition::TopLeft), Rect::new(0.0, 0.0, SCR_W, SCR_H));
    }
}
