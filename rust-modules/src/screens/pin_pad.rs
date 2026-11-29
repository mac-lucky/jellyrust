//! **The profile PIN pad** (profiles-library slice): Litefin's `PinDialog`, a modal numeric keypad
//! for a profile's 4-digit PIN, over Who's watching (`screens::jf_users`) and Settings > Account
//! (`screens::settings`). Litefin is MPL-2.0: its measurements, words and rules, not its code.
//!
//! It asks one of three things ([`PinTask`]): the PIN of a profile (Verify), a new one entered
//! twice (Set), or the current one and then a new one twice (Change). Digits come from the remote's
//! number keys or from the on-screen keys, 1 to 9, 0 and delete, walked with the arrows; BACK
//! leaves. A wrong PIN is refused with a calm line in the secondary ink (`ui/CLAUDE.md` idiom 4:
//! never red), and after [`jf::store::PIN_TRIES`](crate::jf::store::PIN_TRIES) wrong ones in a row
//! the pad waits [`PIN_WAIT_MS`](crate::jf::store::PIN_WAIT_MS) before it takes another.
//!
//! **The digits are secret.** They live in this instance alone, never in its logical state, its
//! probe or any log (its canon carries their count), and while the pad is open the loop keeps every
//! key press out of the event log, and every key press and pointer event, whose place on the pad is
//! its digit, out of the recorder (`Screen::secret_entry`, read by
//! `app::bridge::secret_text_entry`). A PIN is kept only as its salted verifier
//! (`jf::store::ProfilePin`), made and checked on a worker: the PBKDF2 behind it takes too long for
//! the frame thread.
//!
//! Not a screen: shared plumbing a screen hosts, named through `super::` like `plaintext_question`.
//! Its host asks it first in every `Focusable` hook and in `step`, and draws it over its own page.
//! Nothing here animates: the focused key stands popped at Litefin's 1.08 from the frame it is
//! focused.

use std::ffi::{CStr, CString};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::jf::store::ProfilePin;
use crate::ui::label::{HAlign, Label};
use crate::ui::screen::{
    Activate, AxisMask, Dir, DrawFrame, EdgeRule, ElemKind, Enter, FocusTarget, GroupKind, GroupSpec, Hover, Placed,
    ScreenEvent, Seat, Step, Stop,
};
use crate::ui::{theme, Painter, Rect};
use nj_machine::machine::{
    Canon, Cx, Delivery, Edge, Effects, EntryId, FocusKey, Fx, GroupId, Handled, Host, InputEvent, InputKind, Key,
    MachineId,
};
use nj_platform::i18n::msg;

/// A PIN's length (Litefin's `PIN_LENGTH`).
pub(crate) const PIN_LEN: usize = 4;
/// The keypad: 1 to 9, a gap, 0 and delete, three to a row.
const KEYS: usize = 12;
const COLS: usize = 3;
const GAP_KEY: usize = 9;
const ZERO_KEY: usize = 10;
const DELETE_KEY: usize = 11;
/// `pin-dialog.css`: the 420 panel, its 28 foot; a 72 key in 7 of margin; 16 dots 9 apart.
const PANEL_W: f32 = 420.0;
const PAD_BOTTOM: f32 = 28.0;
const KEY_D: f32 = 72.0;
const KEY_MARGIN: f32 = 7.0;
const KEY_PITCH: f32 = KEY_D + 2.0 * KEY_MARGIN;
const KEY_POP: f32 = 1.08;
const DOT_D: f32 = 20.0;
const DOT_GAP: f32 = 18.0;
const DOT_RING_W: f32 = 2.0;
/// The header (`.modal-header`: 10 + 16 around a 1.5rem/600 title at line-height 1.4) and the
/// 8 under it; the subtitle line (1rem, 4 above, 18 below); the dots and their 26.
const TITLE_SZ: i32 = theme::size::lf::S24;
const TITLE_H: f32 = 34.0;
const HEADER_PAD: f32 = 26.0;
const HEADER_GAP: f32 = 8.0;
const SUBTITLE_SZ: i32 = theme::size::lf::S16;
const SUBTITLE_H: f32 = 22.0;
const SUBTITLE_TOP: f32 = 4.0;
const SUBTITLE_GAP: f32 = 18.0;
const SUBTITLE_PAD_X: f32 = 24.0;
const DOTS_GAP: f32 = 26.0;
/// A key's digit (1.7rem/500).
const KEY_SZ: i32 = theme::size::lf::S27;
/// The scrim over the page (`--jf-overlay-bg`, black .7).
const DIM: f32 = 0.7;

const LABELS: [&CStr; 10] = [c"1", c"2", c"3", c"4", c"5", c"6", c"7", c"8", c"9", c"0"];

/// What the pad is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PinTask {
    /// The profile's own PIN: Who's watching before going on as them, and Settings before turning
    /// it off.
    Verify,
    /// A new PIN, twice (Require PIN switched on).
    Set,
    /// The current PIN, then a new one twice (Change PIN).
    Change,
}

/// Which entry the pad is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// The profile's current PIN.
    Current,
    /// A new PIN.
    New,
    /// The new PIN again.
    Confirm,
}

/// The calm line under the title after a refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Note {
    None,
    Wrong,
    Mismatch,
    /// Too many wrong PINs: the pad waits.
    Wait,
}

/// A worker's answer: the digits checked, or the new PIN's verifier.
enum Work {
    Checked(bool),
    Made(ProfilePin),
}

/// How the pad finished.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PinDone {
    /// The profile's PIN was entered (Verify).
    Verified,
    /// A new PIN was entered twice (Set, Change): its verifier, never the digits.
    Set(ProfilePin),
    /// BACK left it.
    Cancelled,
}

/// What [`PinPad::step`] made of an event.
pub(crate) enum PinStep {
    /// Not the pad's: the host handles it as usual.
    Pass,
    /// The pad decided the event: return this.
    Done(Handled),
    /// The pad closed with this answer.
    Finished(PinDone),
}

/// The pad. While it is open its keys are the host's only focus group.
pub(crate) struct PinPad {
    open: bool,
    task: PinTask,
    phase: Phase,
    /// The digits typed so far: never logged, hashed or drawn.
    entered: String,
    /// The first entry of a new PIN, until it is entered again.
    first: String,
    note: Note,
    /// The profile's verifier (Verify, Change) and its key, which the back-off is kept under.
    against: Option<ProfilePin>,
    profile: String,
    /// The worker checking or hashing the digits.
    working: Option<Receiver<Work>>,
    /// The frame time the pad last saw, for the back-off's read-out.
    now: u32,
    group: GroupId,
    /// The keys' elements are `base..base + 12`, chosen by the host to collide with nothing of its.
    base: u32,
}

impl PinPad {
    pub(crate) fn new(group: GroupId, base: u32) -> Self {
        Self {
            open: false,
            task: PinTask::Verify,
            phase: Phase::Current,
            entered: String::new(),
            first: String::new(),
            note: Note::None,
            against: None,
            profile: String::new(),
            working: None,
            now: 0,
            group,
            base,
        }
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    /// Ask `task` of the profile `profile` (its key), whose PIN is `against` (none for Set), at
    /// frame time `now`, seating focus on 1 of the screen `to`.
    pub(crate) fn open<H: Host<Elem = u32>>(&mut self, task: PinTask, against: Option<ProfilePin>, profile: &str, now: u32,
        to: MachineId, fx: &mut Effects<'_, H>) {
        *self = Self { open: true, task, against, profile: profile.to_owned(), now, ..Self::new(self.group, self.base) };
        self.phase = if task == PinTask::Set { Phase::New } else { Phase::Current };
        if self.phase == Phase::Current && crate::jf::store::pin_wait(&self.profile, now) > 0 {
            self.note = Note::Wait;
        }
        fx.push(Fx::Deliver(to, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh {
            focus: FocusTarget::ContainerGroup(self.group),
        }))));
        fx.invalidate(nj_machine::present::Provenance::Input);
    }

    /// Close it with nothing decided, its digits gone.
    pub(crate) fn close(&mut self) {
        *self = Self::new(self.group, self.base);
    }

    /// Is `elem` one of the keys?
    pub(crate) fn owns(&self, elem: u32) -> bool {
        (self.base..self.base + KEYS as u32).contains(&elem) && elem != self.base + GAP_KEY as u32
    }

    fn key_of(&self, elem: u32) -> Option<usize> {
        self.owns(elem).then(|| (elem - self.base) as usize)
    }

    /// One digit typed, from a key or the remote.
    fn digit(&mut self, d: char) -> Option<PinDone> {
        if self.working.is_some() || self.entered.len() >= PIN_LEN {
            return None;
        }
        if self.phase == Phase::Current && crate::jf::store::pin_wait(&self.profile, self.now) > 0 {
            self.note = Note::Wait;
            return None;
        }
        self.entered.push(d);
        if self.entered.len() < PIN_LEN {
            return None;
        }
        self.complete()
    }

    fn delete(&mut self) {
        if self.working.is_none() {
            self.entered.pop();
        }
    }

    /// Four digits are in: check them, keep them for the second entry, or hash the PIN.
    fn complete(&mut self) -> Option<PinDone> {
        let digits = std::mem::take(&mut self.entered);
        match self.phase {
            Phase::Current => {
                let Some(pin) = self.against.clone() else {
                    // a profile without a PIN has nothing to check against: the lock's failure direction
                    self.refuse(Note::Wrong);
                    return None;
                };
                self.work(move || Work::Checked(pin.verify(&digits)));
                None
            }
            Phase::New => {
                self.first = digits;
                self.phase = Phase::Confirm;
                self.note = Note::None;
                None
            }
            Phase::Confirm if digits == self.first => {
                self.first.clear();
                self.work(move || Work::Made(ProfilePin::new(&digits)));
                None
            }
            Phase::Confirm => {
                self.first.clear();
                self.phase = Phase::New;
                self.note = Note::Mismatch;
                None
            }
        }
    }

    fn work(&mut self, job: impl FnOnce() -> Work + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.working = Some(rx);
        if !nj_base::task::spawn_small("pin", move || {
            let _ = tx.send(job());
        }) {
            // no worker: a refusal, never a pass
            self.working = None;
            self.refuse(Note::Wrong);
        }
    }

    fn refuse(&mut self, note: Note) {
        self.entered.clear();
        self.note = note;
    }

    /// Once a frame: the worker's answer, and the back-off's clock. `Some` when the pad finished;
    /// `changed` says whether what it draws moved.
    pub(crate) fn poll(&mut self, now: u32) -> (Option<PinDone>, bool) {
        let before = (self.note, self.wait_secs());
        self.now = now;
        let mut changed = before != (self.note, self.wait_secs());
        if self.note == Note::Wait && self.wait_secs() == 0 {
            self.note = Note::None;
            changed = true;
        }
        let Some(rx) = &self.working else { return (None, changed) };
        let work = match rx.try_recv() {
            Ok(work) => work,
            Err(TryRecvError::Empty) => return (None, changed),
            Err(TryRecvError::Disconnected) => Work::Checked(false),
        };
        self.working = None;
        let done = match work {
            Work::Checked(true) => {
                crate::jf::store::pin_passed(&self.profile);
                if self.task == PinTask::Change {
                    self.phase = Phase::New;
                    self.note = Note::None;
                    None
                } else {
                    Some(PinDone::Verified)
                }
            }
            Work::Checked(false) => {
                let wait = crate::jf::store::pin_failed(&self.profile, self.now);
                nj_base::eventlog::log("pin: a wrong PIN was refused");
                self.refuse(if wait > 0 { Note::Wait } else { Note::Wrong });
                None
            }
            Work::Made(pin) => Some(PinDone::Set(pin)),
        };
        if done.is_some() {
            self.close();
        }
        (done, true)
    }

    /// The back-off still to run, in whole seconds rounded up.
    fn wait_secs(&self) -> u32 {
        if self.phase != Phase::Current { return 0; }
        crate::jf::store::pin_wait(&self.profile, self.now).div_ceil(1000)
    }

    /// The remote's own keys while the pad is open: a digit, delete, BACK; the arrows and OK are
    /// the engine's.
    fn remote_key(&mut self, sym: u32) -> Option<PinDone> {
        match sym {
            s if (u32::from(b'0')..=u32::from(b'9')).contains(&s) => self.digit(char::from(s as u8)),
            s if s == crate::ui::consts::SDLK_BACKSPACE => {
                self.delete();
                None
            }
            _ => None,
        }
    }

    fn press(&mut self, elem: u32) -> Option<PinDone> {
        match self.key_of(elem)? {
            DELETE_KEY => {
                self.delete();
                None
            }
            ZERO_KEY => self.digit('0'),
            k => self.digit(char::from(b'1' + k as u8)),
        }
    }

    /// **Route one screen event through the pad first.** While it is open it takes OK on its
    /// keys, the remote's digits and delete, and BACK (which closes it); every other key falls
    /// through for the focus engine to walk the keys.
    pub(crate) fn step<H: Host<Elem = u32>>(&mut self, ev: &ScreenEvent<H>, cx: &Cx<'_, H>) -> PinStep {
        if !self.open {
            return PinStep::Pass;
        }
        self.now = cx.tick.ms;
        let done = match ev {
            ScreenEvent::FocusMoved { to, .. } if self.owns(to.elem) => return PinStep::Done(Handled::Yes),
            ScreenEvent::Activate(elem) => self.press(*elem),
            ScreenEvent::PressCommit(_) => match cx.focus.current.map(|k| k.elem) {
                Some(elem) => self.press(elem),
                None => None,
            },
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Back, edge, .. }, .. }) => {
                if *edge != Edge::Down {
                    return PinStep::Done(Handled::Yes);
                }
                self.close();
                Some(PinDone::Cancelled)
            }
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Other, sym, edge: Edge::Down, .. }, .. }) => {
                self.remote_key(*sym)
            }
            ScreenEvent::Input(InputEvent { kind: InputKind::Text(nj_machine::machine::TextEdit::Backspace), .. }) => {
                self.delete();
                None
            }
            // the text a keyboard commits is not a PIN: only the number keys and the pad type one
            ScreenEvent::Input(InputEvent { kind: InputKind::Text(_), .. }) => None,
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Other, .. }, .. }) => None,
            _ => return PinStep::Pass,
        };
        match done {
            Some(done) => PinStep::Finished(done),
            None => PinStep::Done(Handled::Yes),
        }
    }

    // ---- geometry: the panel centred on the screen

    fn panel(&self) -> Rect {
        let h = HEADER_PAD * 2.0 + TITLE_H + HEADER_GAP + SUBTITLE_TOP + SUBTITLE_H + SUBTITLE_GAP + DOT_D + DOTS_GAP
            + (KEYS / COLS) as f32 * KEY_PITCH + PAD_BOTTOM;
        Rect::new((crate::ui::consts::SCR_W - PANEL_W) * 0.5, (crate::ui::consts::SCR_H - h) * 0.5, PANEL_W, h)
    }

    fn title_rect(&self) -> Rect {
        let p = self.panel();
        Rect::new(p.x, p.y + HEADER_PAD, p.w, TITLE_H)
    }

    fn subtitle_rect(&self) -> Rect {
        let t = self.title_rect();
        let p = self.panel();
        Rect::new(p.x + SUBTITLE_PAD_X, t.y + t.h + HEADER_PAD + HEADER_GAP + SUBTITLE_TOP, p.w - 2.0 * SUBTITLE_PAD_X, SUBTITLE_H)
    }

    fn dot_rect(&self, i: usize) -> Rect {
        let s = self.subtitle_rect();
        let w = PIN_LEN as f32 * DOT_D + (PIN_LEN - 1) as f32 * DOT_GAP;
        let x = self.panel().cx() - w * 0.5 + i as f32 * (DOT_D + DOT_GAP);
        Rect::new(x, s.y + s.h + SUBTITLE_GAP, DOT_D, DOT_D)
    }

    /// Key `k`'s circle at rest.
    fn key_rect(&self, k: usize) -> Rect {
        let top = self.dot_rect(0).y + DOT_D + DOTS_GAP;
        let left = self.panel().cx() - COLS as f32 * KEY_PITCH * 0.5;
        Rect::new(left + (k % COLS) as f32 * KEY_PITCH + KEY_MARGIN, top + (k / COLS) as f32 * KEY_PITCH + KEY_MARGIN, KEY_D, KEY_D)
    }

    fn elem(&self, k: usize) -> u32 {
        self.base + k as u32
    }

    // ---- the host's `Focusable` hooks, each `None` while the pad is closed

    /// `Focusable::groups`: while open the keys are the ONLY group; `true` so the host adds none.
    pub(crate) fn groups(&self, out: &mut Vec<GroupSpec>) -> bool {
        if !self.open {
            return false;
        }
        out.push(GroupSpec {
            id: self.group,
            kind: GroupKind::Free,
            seat: Seat::First,
            reachable: AxisMask::BOTH,
            edge: [EdgeRule::Stop; 4],
            extent: self.key_rect(0).union(self.key_rect(KEYS - 1)),
            len: KEYS - 1,
            elem: ElemKind::Bare,
        });
        true
    }

    pub(crate) fn group_of(&self, key: u32) -> Option<Option<GroupId>> {
        self.open.then(|| self.owns(key).then_some(self.group))
    }

    /// The keys in their grid: the arrows move to the key beside, above or below; the gap left of 0
    /// and the panel's edges stop them.
    pub(crate) fn neighbour(&self, key: FocusKey<u32>, dir: Dir) -> Option<Step<u32>> {
        if !self.open {
            return None;
        }
        let Some(k) = self.key_of(key.elem) else { return Some(Step::Edge) };
        let (row, col) = (k / COLS, k % COLS);
        let to = match dir {
            Dir::Left => col.checked_sub(1).map(|c| row * COLS + c),
            Dir::Right => (col + 1 < COLS).then(|| row * COLS + col + 1),
            Dir::Up => row.checked_sub(1).map(|r| r * COLS + col),
            Dir::Down => (row + 1 < KEYS / COLS).then(|| (row + 1) * COLS + col),
        };
        Some(match to.filter(|&t| t != GAP_KEY) {
            Some(t) => Step::Move(FocusKey { entry: key.entry, elem: self.elem(t) }),
            None => Step::Edge,
        })
    }

    pub(crate) fn place(&self, key: u32) -> Option<Option<Placed>> {
        if !self.open {
            return None;
        }
        Some(self.key_of(key).map(|k| {
            let rect = self.key_rect(k);
            Placed { rect, rest_rect: rect, clip: Rect::FULL, index: Some(k as u32) }
        }))
    }

    /// A key that is not the pad's bounces to 1.
    pub(crate) fn reconcile(&self, want: FocusKey<u32>) -> Option<FocusKey<u32>> {
        if !self.open {
            return None;
        }
        Some(if self.owns(want.elem) { want } else { FocusKey { entry: want.entry, elem: self.elem(0) } })
    }

    pub(crate) fn seat(&self, g: GroupId, entry: EntryId) -> Option<FocusKey<u32>> {
        (self.open && g == self.group).then(|| FocusKey { entry, elem: self.elem(0) })
    }

    // ---- what it says

    fn title(&self) -> &'static str {
        match (self.task, self.phase) {
            (PinTask::Set, _) => msg::settings_profiles_library_pin_set(),
            (PinTask::Change, Phase::New | Phase::Confirm) => msg::settings_profiles_library_pin_change(),
            _ => msg::settings_profiles_library_pin_enter(),
        }
    }

    /// The line under the title: the refusal, else what this entry is for (nothing while checking
    /// a profile's PIN, as Litefin).
    fn subtitle(&self) -> String {
        match self.note {
            Note::Wrong => msg::settings_profiles_library_pin_wrong().to_owned(),
            Note::Mismatch => msg::settings_profiles_library_pin_mismatch().to_owned(),
            Note::Wait => msg::settings_profiles_library_pin_wait(i64::from(self.wait_secs().max(1))),
            Note::None => match self.phase {
                Phase::Current => String::new(),
                Phase::New => msg::settings_profiles_library_pin_new().to_owned(),
                Phase::Confirm => msg::settings_profiles_library_pin_confirm().to_owned(),
            },
        }
    }

    /// Type `digits` at frame time `now`, as the number keys do (another screen's tests).
    #[cfg(test)]
    pub(crate) fn type_for_test(&mut self, digits: &str, now: u32) {
        self.now = now;
        for d in digits.chars() {
            self.digit(d);
        }
    }

    /// Wait for the worker's answer at frame time `now` (another screen's tests).
    #[cfg(test)]
    pub(crate) fn settle_for_test(&mut self, now: u32) -> Option<PinDone> {
        for _ in 0..2000 {
            if self.working.is_none() {
                return None;
            }
            if let (Some(done), _) = self.poll(now) {
                return Some(done);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the PIN worker never answered");
    }

    /// The line under the title (another screen's tests).
    #[cfg(test)]
    pub(crate) fn subtitle_for_test(&self) -> String {
        self.subtitle()
    }

    /// Every line the pad can draw, for the fit tests.
    #[cfg(test)]
    pub(crate) fn all_lines() -> Vec<(String, bool)> {
        vec![
            (msg::settings_profiles_library_pin_enter().to_owned(), true),
            (msg::settings_profiles_library_pin_set().to_owned(), true),
            (msg::settings_profiles_library_pin_change().to_owned(), true),
            (msg::settings_profiles_library_pin_new().to_owned(), false),
            (msg::settings_profiles_library_pin_confirm().to_owned(), false),
            (msg::settings_profiles_library_pin_wrong().to_owned(), false),
            (msg::settings_profiles_library_pin_mismatch().to_owned(), false),
            (msg::settings_profiles_library_pin_wait(30), false),
        ]
    }

    /// The width a title (`true`) or a subtitle line has.
    #[cfg(test)]
    pub(crate) fn line_w(title: bool) -> f32 {
        if title { PANEL_W } else { PANEL_W - 2.0 * SUBTITLE_PAD_X }
    }

    #[cfg(test)]
    pub(crate) fn line_size(title: bool) -> i32 {
        if title { TITLE_SZ } else { SUBTITLE_SZ }
    }

    // ---- draw

    /// Draw the pad over the host's page, and register its keys' stops.
    pub(crate) fn draw<H: Host<Elem = u32>>(&self, f: &mut DrawFrame<'_, '_, H>, entry: EntryId) {
        if !self.open {
            return;
        }
        let focus = f.focus.current.filter(|k| k.entry == entry).and_then(|k| self.key_of(k.elem));
        self.paint(Painter::root(), focus);
        if f.records_stops() {
            for k in (0..KEYS).filter(|&k| k != GAP_KEY) {
                let rect = self.key_rect(k);
                f.stop(Painter::root(), Stop {
                    key: FocusKey { entry, elem: self.elem(k) },
                    rect,
                    rest_rect: rect,
                    clip: Rect::FULL,
                    hover: Hover::Focus,
                    activate: Activate::Direct,
                });
            }
        }
    }

    fn paint(&self, p: Painter, focus: Option<usize>) {
        p.rect(Rect::FULL, 0.0, theme::overlay_dim(DIM), theme::overlay_dim(DIM), 0.0);
        let panel = self.panel();
        p.rect(panel, theme::radius::lg(), theme::surface_panel(), theme::surface_panel(), 0.0);
        p.rring(panel, theme::radius::lg(), 1.0, theme::pin_lf::panel_rim());
        let title = CString::new(self.title()).unwrap_or_default();
        Label::new(title.as_ptr(), TITLE_SZ, theme::text_primary()).bold().h(HAlign::Center).draw(p, self.title_rect());
        let subtitle = CString::new(self.subtitle()).unwrap_or_default();
        Label::new(subtitle.as_ptr(), SUBTITLE_SZ, theme::text_secondary()).h(HAlign::Center).draw(p, self.subtitle_rect());
        let filled = if self.working.is_some() { PIN_LEN } else { self.entered.len() };
        for i in 0..PIN_LEN {
            let dot = self.dot_rect(i);
            if i < filled {
                p.rect(dot, dot.w * 0.5, theme::brand_fill(), theme::brand_fill(), 0.0);
            } else {
                p.rring(dot, dot.w * 0.5, DOT_RING_W, theme::text_secondary());
            }
        }
        for k in (0..KEYS).filter(|&k| k != GAP_KEY) {
            let focused = focus == Some(k);
            let rect = if focused { self.key_rect(k).scaled(KEY_POP) } else { self.key_rect(k) };
            let (fill, ink) = if focused {
                (theme::brand_fill(), theme::brand_ink())
            } else {
                (theme::pin_lf::key_fill(), if k == DELETE_KEY { theme::text_secondary() } else { theme::text_primary() })
            };
            p.rect(rect, rect.w * 0.5, fill, fill, 0.0);
            if !focused {
                p.rring(rect, rect.w * 0.5, 1.0, theme::pin_lf::key_rim());
            }
            match k {
                DELETE_KEY => {
                    let mark = Rect::new(rect.cx() - 16.0, rect.cy() - 16.0, 32.0, 32.0);
                    crate::ui::icons::draw(p, crate::ui::icons::Icon::Backspace, mark, ink);
                }
                ZERO_KEY => {
                    Label::new(LABELS[9].as_ptr(), KEY_SZ, ink).h(HAlign::Center).draw(p, rect);
                }
                k => {
                    Label::new(LABELS[k].as_ptr(), KEY_SZ, ink).h(HAlign::Center).draw(p, rect);
                }
            }
        }
    }

    /// The pad in a host's canon: whether it is open and on what, how many digits are in and
    /// whether a check runs - never the digits.
    pub(crate) fn write(&self, c: &mut Canon) {
        c.bool(self.open);
        if self.open {
            c.u32(self.task as u32).u32(self.phase as u32).u32(self.entered.len() as u32).u32(self.note as u32)
                .bool(self.working.is_some());
        }
    }
}

#[cfg(test)]
#[path = "pin_pad_tests.rs"]
mod tests;
