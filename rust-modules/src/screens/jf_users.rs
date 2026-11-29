//! **Who's watching?** — every Jellyfin user kept on this television (`jf::store::roster`), one
//! avatar each, and *Add user* at the end of the row.
//!
//! Litefin's *modern* sign-in (`docs/litefin-look.md` 8): the brand pane on the left
//! (`widgets::draw_login_brand`) and, centred in the pane beside it, the title and the user
//! picker — 215-wide tiles whose 208px circle holds the person's avatar (their initial on a disc in
//! their own tone, `widgets::avatar_disc`) and whose focused one pops 1.08 in a 4px accent ring —
//! with the server they belong to along the bottom.
//!
//! The screen never handles a token. A pick is the user's POSITION in the roster it showed. It
//! first asks the app whether the server still honours that user (`JfAuthCmd::CheckKept`, the
//! app reads the token): a refusal — the sign-in was revoked or has expired — asks for their
//! password again (`LoopReq::ReauthJellyfinUser`) instead of switching onto a server that would
//! answer every request with 401. Anything else is `LoopReq::PickJellyfinUser`: the loop reads the
//! roster again, and either carries on as the user already signed in or switches to the one picked
//! (`app::jf_login::pick_user`); a server that cannot be reached says so on the page it lands on.
//! BACK carries on as the signed-in user when there is one — this screen is a question, not a gate.
//!
//! **A profile with a PIN** (profiles-library slice, Settings > Account > Require PIN for this
//! profile) is asked for it first, on the PIN pad over this screen (`screens::pin_pad`): the pick
//! goes on only once it is entered. BACK into the signed-in profile asks for it too while that
//! profile waits for it, i.e. when the app started or came back into it
//! (`jf::store::profile_locked`). The loop's pick checks the same (`jf::store::profile_open`), and
//! a fresh sign-in into such a profile lands here (`app::bridge::follow_auth_landing`), so no
//! other page's way into a profile skips it.

use std::borrow::Cow;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::ui::frame::Budget;
use crate::ui::label::HAlign;
use crate::ui::screen::{
    Activate, At, AxisMask, Dir, DrawFrame, EdgeRule, ElemKind, Enter, FocusSource, FocusTarget,
    Focusable, GroupKind, GroupSpec, HitSource, Hover, Placed, RenderStrategy, Screen, ScreenEvent,
    Seat, Step, Stop,
};
use crate::ui::text_view::TextView;
use crate::ui::widgets::{login_pane, CtlPop, LOGIN_AVATAR, LOGIN_AVATAR_POP, LOGIN_NAME_GAP, LOGIN_NAME_H,
    LOGIN_PERSON_GAP, LOGIN_PERSON_W};
use crate::ui::{theme, Painter, Rect, View};
use nj_machine::machine::{
    Canon, Cx, Delivery, Edge, Effects, EntryId, FocusKey, Fx, GroupId, Handled, InputKind, Key,
    LogicalState, Machine, Measure,
};
use nj_machine::present::Provenance;
use nj_platform::i18n::msg;

use super::registry::{word, AppFx, AppLike, JfAuthCmd, JfAuthReply, LoopReq};

pub(crate) const SHAPE: &str = "JfUsersScreen{entry:u32,users:u32,active:Option<u32>,checking:Option<u32>,pin:PinPad{open:bool,task:u32,phase:u32,entered:u32,note:u32,working:bool},then:Option<Pick|Back(u32)>}";

/// The *Add user* tile's element; a person's element is their position in the roster.
const ADD: u32 = 1000;
const GROUP: GroupId = GroupId(0);
/// profiles-library slice: the PIN pad's keys, past every tile.
const PIN_GROUP: GroupId = GroupId(1);
const PIN_BASE: u32 = 2000;
/// Every kept user and *Add user*.
const TILES: usize = crate::jf::store::MAX_USERS + 1;
/// How the circles stand: Litefin's full tiles, four to a row, for up to two rows; more in two
/// compact rows of seven, so every kept user and *Add user* always fit under the title.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Grid {
    avatar: f32,
    gap: f32,
    per_row: usize,
}
const FULL: Grid = Grid { avatar: LOGIN_AVATAR, gap: LOGIN_PERSON_W + LOGIN_PERSON_GAP - LOGIN_AVATAR, per_row: 4 };
const COMPACT: Grid = Grid { avatar: 128.0, gap: 32.0, per_row: 7 };
/// The title (8: 51.2/700) and the air under it; the air between two rows.
const TITLE_SZ: i32 = theme::size::lf::S51;
const TITLE_H: f32 = 60.0;
const TITLE_GAP: f32 = theme::space::LG;
const ROW_AIR: f32 = theme::space::LG;
/// The server line along the bottom.
const FOOTER_H: f32 = 40.0;
const FOOTER_MARK: f32 = 28.0;

/// One person on the screen: what is drawn of them, never their token.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Person {
    id: String,
    name: String,
    /// profiles-library slice: their profile's PIN and the key it is kept under.
    pin: Option<crate::jf::store::ProfilePin>,
    key: String,
}

/// profiles-library slice: what the PIN pad is open for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Then {
    /// Picking the person at this position.
    Pick(usize),
    /// BACK into the signed-in person, at this position.
    Back(usize),
}

pub(crate) struct JfUsersScreen {
    entry: EntryId,
    people: Vec<Person>,
    /// The user signed in underneath (`Roster::active`): focus starts on them and BACK resumes them.
    active: Option<usize>,
    /// "Living Room · 192.168.1.20:8096" — the server these people belong to.
    server: String,
    pop: CtlPop<TILES>,
    /// The pick being checked with the server, and where its answer comes back.
    checking: Option<(u8, Receiver<JfAuthReply>)>,
    spin: nj_machine::motion::Phase,
    spin_ms: f32,
    /// profiles-library slice: the PIN pad, and what it is open for.
    pin: super::pin_pad::PinPad,
    then: Option<Then>,
}

impl JfUsersScreen {
    pub(crate) fn new(entry: EntryId) -> Self {
        let roster = crate::jf::store::roster();
        let people = roster
            .users
            .iter()
            .map(|u| Person {
                id: u.user_id.clone(),
                name: if u.user_name.trim().is_empty() { u.user_id.clone() } else { u.user_name.clone() },
                pin: u.pin.clone(),
                key: u.profile_key(),
            })
            .collect();
        let server = roster
            .current()
            .or(roster.users.first())
            .map(|u| {
                let address = u.origin().map(|o| format!("{}:{}", o.host(), o.port())).unwrap_or_default();
                match (u.server_name.trim().is_empty(), address.is_empty()) {
                    (true, _) => address,
                    (false, true) => u.server_name.clone(),
                    (false, false) => format!("{} \u{b7} {address}", u.server_name),
                }
            })
            .unwrap_or_default();
        Self {
            entry,
            people,
            active: roster.active,
            server,
            pop: CtlPop::new(),
            checking: None,
            spin: nj_machine::motion::Phase::default(),
            spin_ms: 0.0,
            pin: super::pin_pad::PinPad::new(PIN_GROUP, PIN_BASE),
            then: None,
        }
    }

    fn key(&self, elem: u32) -> FocusKey<u32> {
        FocusKey { entry: self.entry, elem }
    }

    /// How many tiles: everyone, and *Add user*.
    fn tiles(&self) -> usize {
        self.people.len() + 1
    }

    fn elem_of(&self, tile: usize) -> u32 {
        if tile < self.people.len() { tile as u32 } else { ADD }
    }

    fn tile_of(&self, elem: u32) -> Option<usize> {
        match elem {
            ADD => Some(self.people.len()),
            i if (i as usize) < self.people.len() => Some(i as usize),
            _ => None,
        }
    }

    /// Where focus starts: the user signed in underneath, else the first person, else *Add user*.
    fn first(&self) -> u32 {
        self.elem_of(self.active.filter(|&i| i < self.people.len()).unwrap_or(0))
    }

    fn grid(&self) -> Grid {
        if self.tiles() <= 2 * FULL.per_row { FULL } else { COMPACT }
    }

    /// One column's pitch: the circle and the gap to the next; a name's cell is bounded by it.
    fn pitch(&self) -> f32 {
        self.grid().avatar + self.grid().gap
    }

    /// One row's pitch: the circle, its name and the air under it.
    fn row_h(&self) -> f32 {
        self.grid().avatar + LOGIN_NAME_GAP + LOGIN_NAME_H + ROW_AIR
    }

    /// The title's rect: the head of the block the title and the rows make, centred in the pane
    /// above the server line.
    fn title_rect(&self) -> Rect {
        let pane = login_pane();
        let rows = self.tiles().div_ceil(self.grid().per_row);
        let block = TITLE_H + TITLE_GAP + rows as f32 * self.row_h() - ROW_AIR;
        let top = pane.y + ((pane.h - FOOTER_H - block) * 0.5).max(0.0);
        Rect::new(pane.x, top, pane.w, TITLE_H)
    }

    /// Tile `i`'s circle, at rest: rows of [`Grid::per_row`], each centred in the pane.
    fn tile_rect(&self, i: usize) -> Rect {
        let g = self.grid();
        let pane = login_pane();
        let n = self.tiles();
        let row = i / g.per_row;
        let in_row = (n - row * g.per_row).min(g.per_row);
        let row_w = in_row as f32 * g.avatar + (in_row - 1) as f32 * g.gap;
        let x = pane.cx() - row_w * 0.5 + (i % g.per_row) as f32 * (g.avatar + g.gap);
        let title = self.title_rect();
        let y = title.y + title.h + TITLE_GAP + row as f32 * self.row_h();
        Rect::new(x, y, g.avatar, g.avatar)
    }

    /// The tile `dir` leads to from tile `i`: LEFT/RIGHT along a row, UP/DOWN to the same column
    /// of the row above or below (the nearest tile of a shorter last row).
    fn step_from(&self, i: usize, dir: Dir) -> Option<usize> {
        let n = self.tiles();
        let per_row = self.grid().per_row;
        match dir {
            Dir::Left if i % per_row > 0 => Some(i - 1),
            Dir::Right if i % per_row < per_row - 1 && i + 1 < n => Some(i + 1),
            Dir::Up => i.checked_sub(per_row),
            Dir::Down if (i / per_row + 1) * per_row < n => Some((i + per_row).min(n - 1)),
            _ => None,
        }
    }

    fn reseat<H: AppLike>(&self, elem: u32, fx: &mut Effects<'_, H>) {
        let me = fx.from();
        fx.push(Fx::Deliver(
            me,
            Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::Elem(self.key(elem)) })),
        ));
    }

    fn activate<H: AppLike>(&mut self, elem: u32, now: u32, fx: &mut Effects<'_, H>) {
        if self.checking.is_some() || self.pin.is_open() {
            return;
        }
        match self.tile_of(elem) {
            Some(i) if i == self.people.len() => fx.push(Fx::App(AppFx::Loop(LoopReq::AccountAddUser))),
            // profiles-library slice: their PIN first
            Some(i) if self.people[i].pin.is_some() => self.ask_pin(Then::Pick(i), now, fx),
            Some(i) => self.check(i, fx),
            None => {}
        }
    }

    /// Ask the server whether it still honours the person at `i` (`drain` has its answer).
    fn check<H: AppLike>(&mut self, i: usize, fx: &mut Effects<'_, H>) {
        let (tx, rx) = mpsc::channel();
        let index = i as u8;
        self.checking = Some((index, rx));
        fx.push(Fx::App(AppFx::JfAuth(JfAuthCmd::CheckKept { index, reply: tx })));
        fx.invalidate(Provenance::Input);
    }

    /// profiles-library slice: open the PIN pad on the person `then` is about.
    fn ask_pin<H: AppLike>(&mut self, then: Then, now: u32, fx: &mut Effects<'_, H>) {
        let (Then::Pick(i) | Then::Back(i)) = then;
        let Some(person) = self.people.get(i) else { return };
        let me = fx.from();
        self.pin.open(super::pin_pad::PinTask::Verify, person.pin.clone(), &person.key, now, me, fx);
        self.then = Some(then);
    }

    /// profiles-library slice: the PIN pad closed. The right PIN goes on with what it was asked
    /// for: BACK into the signed-in profile lets it in at once (`jf::store::pin_entered`, which the
    /// loop's pick checks); a pick goes on to the server's check, whose answer lets the profile in
    /// (`drain`), so a pick abandoned meanwhile lets nobody in. BACK out of the pad returns to the
    /// tile it was asked about.
    fn pin_done<H: AppLike>(&mut self, done: super::pin_pad::PinDone, fx: &mut Effects<'_, H>) {
        match (done, self.then.take()) {
            (super::pin_pad::PinDone::Verified, Some(Then::Pick(i))) => self.check(i, fx),
            (super::pin_pad::PinDone::Verified, Some(Then::Back(i))) => {
                if let Some(person) = self.people.get(i) {
                    crate::jf::store::pin_entered(&person.key);
                }
                fx.push(Fx::App(AppFx::Loop(LoopReq::PickJellyfinUser(i as u8))));
            }
            (_, Some(Then::Pick(i) | Then::Back(i))) => self.reseat(self.elem_of(i), fx),
            _ => {}
        }
        fx.invalidate(Provenance::Input);
    }

    /// The server's answer about the person picked: revoked (`BadCredentials`, a 401) means sign in
    /// again, anything else goes ahead (an unreachable or refusing server is said on the page it
    /// lands on).
    fn drain<H: AppLike>(&mut self, fx: &mut Effects<'_, H>) {
        let Some((index, rx)) = &self.checking else { return };
        let index = *index;
        let verdict = match rx.try_recv() {
            Ok(JfAuthReply::Checked(answered, verdict)) if answered == index => verdict,
            // Not this pick's answer: keep waiting for it.
            Ok(_) => return,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(crate::jf::auth::AuthError::Unreachable),
        };
        self.checking = None;
        // profiles-library slice: a profile with a PIN, entered on the way here (`pin_done`), is let
        // in now that its pick goes on, to the server or to its password
        if let Some(person) = self.people.get(usize::from(index)).filter(|p| p.pin.is_some()) {
            crate::jf::store::pin_entered(&person.key);
        }
        let req = match verdict {
            Err(crate::jf::auth::AuthError::BadCredentials) => LoopReq::ReauthJellyfinUser(index),
            _ => LoopReq::PickJellyfinUser(index),
        };
        fx.push(Fx::App(AppFx::Loop(req)));
        fx.invalidate(Provenance::Input);
    }

    /// BACK: carry on as the user signed in underneath, or hand the screen to the television when
    /// nobody is (the last one just signed out).
    fn back<H: AppLike>(&mut self, now: u32, fx: &mut Effects<'_, H>) {
        // profiles-library slice: a pick still being checked is abandoned, its answer goes nowhere
        self.checking = None;
        let req = match self.active.filter(|&i| i < self.people.len()) {
            // profiles-library slice: a signed-in profile that waits for its PIN asks for it
            Some(i) if self.people[i].pin.is_some() && crate::jf::store::profile_locked() => {
                return self.ask_pin(Then::Back(i), now, fx);
            }
            Some(i) => LoopReq::PickJellyfinUser(i as u8),
            None => LoopReq::BackAtRoot,
        };
        fx.push(Fx::App(AppFx::Loop(req)));
    }

    /// Tile `i` (`widgets::draw_login_person`): the person's avatar, or *Add user*'s plus, its name,
    /// and the spinner while that person is being checked with the server.
    fn draw_tile(&self, p: Painter, i: usize, focused: bool, scale: f32) {
        use crate::ui::widgets::{draw_login_person, LoginPerson};
        let rest = self.tile_rect(i);
        let pitch = self.pitch();
        match self.people.get(i) {
            Some(person) => draw_login_person(p, rest, pitch, LoginPerson::Person { name: &person.name, id: &person.id },
                &person.name, None, focused, scale),
            None => draw_login_person(p, rest, pitch, LoginPerson::Mark(crate::ui::icons::Icon::Plus),
                msg::settings_account_add_user(), None, focused, scale),
        }
        if self.checking.as_ref().is_some_and(|(index, _)| usize::from(*index) == i) {
            let gutter = crate::ui::widgets::Spinner::inline_gutter();
            let y = rest.y + rest.h + LOGIN_NAME_GAP + LOGIN_NAME_H + theme::space::MD;
            crate::ui::widgets::Spinner::leading(rest.cx() - gutter * 0.5, y)
                .phase(self.spin_ms as u32)
                .tint(theme::text_secondary())
                .draw(&crate::ui::Env::inert(), p);
        }
    }

    fn draw_footer(&self, p: Painter, measure: &dyn Measure) {
        if self.server.is_empty() {
            return;
        }
        let pane = login_pane();
        let y = pane.y + pane.h - FOOTER_H;
        let gap = theme::space::SM;
        let room = pane.w - FOOTER_MARK - gap;
        let tw = measure.width_str(&self.server, theme::size::lf::S19, false).min(room);
        let x = pane.cx() - (FOOTER_MARK + gap + tw) * 0.5;
        crate::ui::icons::draw(
            p,
            crate::ui::icons::Icon::Server,
            Rect::new(x, y + (FOOTER_H - FOOTER_MARK) * 0.5, FOOTER_MARK, FOOTER_MARK),
            theme::text_tertiary(),
        );
        TextView::new(&self.server, theme::size::lf::S19, theme::text_tertiary())
            .max_lines(1)
            .draw(p, Rect::new(x + FOOTER_MARK + gap, y + (FOOTER_H - measure.cap_h(theme::size::lf::S19)) * 0.5, tw + 1.0, FOOTER_H));
    }
}

impl<H: AppLike> Focusable<H> for JfUsersScreen {
    fn groups(&self, _cx: &Cx<'_, H>, out: &mut Vec<GroupSpec>) {
        // profiles-library slice: the open PIN pad's keys alone (a modal traps focus)
        if self.pin.groups(out) {
            return;
        }
        let extent = (0..self.tiles()).map(|i| self.tile_rect(i)).reduce(|a, b| a.union(b)).unwrap_or(Rect::FULL);
        out.push(GroupSpec {
            id: GROUP,
            kind: GroupKind::Free,
            seat: Seat::First,
            reachable: AxisMask::BOTH,
            edge: [EdgeRule::Stop; 4],
            extent,
            len: self.tiles(),
            elem: ElemKind::Bare,
        });
    }
    fn group_of(&self, key: &u32, _cx: &Cx<'_, H>) -> Option<GroupId> {
        if let Some(group) = self.pin.group_of(*key) {
            return group;
        }
        self.tile_of(*key).map(|_| GROUP)
    }
    /// LEFT/RIGHT along a row, UP/DOWN to the same column of the row above or below (the nearest
    /// tile of a shorter last row).
    fn neighbour(&self, key: FocusKey<u32>, dir: Dir, _cx: &Cx<'_, H>) -> Step<u32> {
        if let Some(step) = self.pin.neighbour(key, dir) {
            return step;
        }
        match self.tile_of(key.elem).and_then(|i| self.step_from(i, dir)) {
            Some(j) => Step::Move(self.key(self.elem_of(j))),
            None => Step::Edge,
        }
    }
    fn place(&self, key: &u32, _cx: &Cx<'_, H>, _at: At) -> Option<Placed> {
        if let Some(placed) = self.pin.place(*key) {
            return placed;
        }
        let i = self.tile_of(*key)?;
        let rect = self.tile_rect(i);
        Some(Placed { rect, rest_rect: rect, clip: Rect::FULL, index: Some(i as u32) })
    }
    fn reconcile(&self, want: FocusKey<u32>, _cx: &Cx<'_, H>) -> FocusKey<u32> {
        if let Some(key) = self.pin.reconcile(want) {
            return key;
        }
        if self.tile_of(want.elem).is_some() { want } else { self.key(self.first()) }
    }
    fn seat(&self, g: GroupId, _from: Placed, _cx: &Cx<'_, H>) -> FocusKey<u32> {
        self.pin.seat(g, self.entry).unwrap_or_else(|| self.key(self.first()))
    }
}

impl<H: AppLike> Machine<H> for JfUsersScreen {
    type Ev = ScreenEvent<H>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        // profiles-library slice: the open PIN pad answers first
        match self.pin.step(ev, cx) {
            super::pin_pad::PinStep::Pass => {}
            super::pin_pad::PinStep::Done(handled) => return handled,
            super::pin_pad::PinStep::Finished(done) => {
                self.pin_done(done, fx);
                return Handled::Yes;
            }
        }
        match ev {
            ScreenEvent::Mount => self.reseat(self.first(), fx),
            ScreenEvent::Tick(t) => {
                let (done, changed) = self.pin.poll(t.ms);
                if changed {
                    fx.invalidate(Provenance::Input);
                }
                if let Some(done) = done {
                    self.pin_done(done, fx);
                }
                self.drain(fx);
                if self.checking.is_some() {
                    self.spin_ms = self.spin.advance(*t, &mut fx.present());
                }
                let focused = cx.focus.current.filter(|k| k.entry == self.entry).and_then(|k| self.tile_of(k.elem));
                self.pop.step(focused, t.dt());
            }
            ScreenEvent::Unmount => {
                self.checking = None;
                self.pin.close();
            }
            ScreenEvent::Activate(elem) => self.activate(*elem, cx.tick.ms, fx),
            ScreenEvent::FocusMoved { .. } => fx.invalidate(Provenance::Input),
            ScreenEvent::Input(input) => match input.kind {
                InputKind::Key { key: Key::Back, edge: Edge::Down, .. } => self.back(cx.tick.ms, fx),
                _ => return Handled::No,
            },
            _ => return Handled::No,
        }
        Handled::Yes
    }
}

impl<H: AppLike> Screen<H> for JfUsersScreen {
    fn name(&self) -> &'static str {
        word::PROFILES
    }
    fn state(&self) -> &dyn LogicalState {
        self
    }
    fn crumb(&self, _cx: &Cx<'_, H>) -> Option<Cow<'_, str>> {
        None
    }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, H>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        let p = f.painter;
        // Litefin's sign-in stands on the flat black page (`docs/litefin-look.md` 2.1, 8)
        Painter::root().rect(Rect::FULL, 0.0, theme::surface_app(), theme::surface_app(), 0.0);
        crate::ui::widgets::draw_login_brand(p, f.measure);
        TextView::new(msg::settings_profiles_title(), TITLE_SZ, theme::text_heading())
            .bold()
            .h(HAlign::Center)
            .max_lines(1)
            .draw(p, self.title_rect());
        let focus = f.focus.current.filter(|k| k.entry == self.entry).and_then(|k| self.tile_of(k.elem));
        for i in 0..self.tiles() {
            let pop = crate::ui::widgets::pop_progress(&self.pop, i, f.press.scale);
            self.draw_tile(p, i, focus == Some(i), 1.0 + (LOGIN_AVATAR_POP - 1.0) * pop);
        }
        self.draw_footer(p, f.measure);
        // profiles-library slice: the PIN pad over the page, whose tiles take no pointer meanwhile
        self.pin.draw(f, self.entry);
        if f.records_stops() && !self.pin.is_open() {
            for i in 0..self.tiles() {
                let rect = self.tile_rect(i);
                f.stop(
                    p,
                    Stop {
                        key: self.key(self.elem_of(i)),
                        rect,
                        rest_rect: rect,
                        clip: Rect::FULL,
                        hover: Hover::Focus,
                        activate: Activate::Direct,
                    },
                );
            }
        }
    }
    fn render(&self) -> RenderStrategy {
        RenderStrategy::Page
    }
    fn secret_entry(&self) -> bool {
        self.pin.is_open()
    }
    fn focus_source(&self) -> FocusSource {
        FocusSource::Engine
    }
    fn hit_source(&self) -> HitSource {
        HitSource::Engine
    }
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
}

impl LogicalState for JfUsersScreen {
    fn write(&self, c: &mut Canon) {
        c.u32(self.entry.0).u32(self.people.len() as u32);
        c.option(self.active, |c, i| {
            c.u32(i as u32);
        });
        c.option(self.checking.as_ref().map(|(i, _)| *i), |c, i| {
            c.u32(u32::from(i));
        });
        // profiles-library slice: the pad as its count and phase, never its digits
        self.pin.write(c);
        c.option(self.then, |c, then| {
            match then {
                Then::Pick(i) => c.u32(0).u32(i as u32),
                Then::Back(i) => c.u32(1).u32(i as u32),
            };
        });
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("jf-users users={} active={:?}", self.people.len(), self.active));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest host the screen's effects can be stepped on.
    struct TestHost;
    impl nj_machine::machine::Host for TestHost {
        type Arg = super::super::family::SettingsPage;
        type Fx = AppFx;
        type Msg = crate::screens::registry::AppMsg;
        type Elem = u32;
        type Views<'a> = crate::auth::SessionRead<'a>;
        type Init = super::super::family::NoInit;
        type Memory = ();
    }

    fn screen(names: &[&str], active: Option<usize>) -> JfUsersScreen {
        let mut s = JfUsersScreen::new(EntryId(3));
        s.people = names.iter().map(|n| Person { id: format!("id-{n}"), name: n.to_string(), pin: None, key: format!("jf:{n}") }).collect();
        s.active = active;
        s
    }

    fn requests(s: &mut JfUsersScreen, f: impl FnOnce(&mut JfUsersScreen, &mut Effects<'_, TestHost>)) -> Vec<LoopReq> {
        let mut out = Vec::new();
        let mut present = nj_machine::present::Present::new();
        let mut fx = Effects::new(&mut out, nj_machine::machine::MachineId::Session, &mut present);
        f(s, &mut fx);
        drop(fx);
        out.into_iter()
            .filter_map(|e| match e.fx {
                Fx::App(AppFx::Loop(req)) => Some(req),
                _ => None,
            })
            .collect()
    }

    /// Focus starts on the user signed in underneath; with nobody signed in, on the first person;
    /// with nobody kept at all, on *Add user*.
    #[test]
    fn focus_starts_on_the_signed_in_user() {
        assert_eq!(screen(&["Alex", "Sam", "Kids"], Some(1)).first(), 1);
        assert_eq!(screen(&["Alex", "Sam"], None).first(), 0);
        assert_eq!(screen(&[], None).first(), ADD);
    }

    /// One row is centred on the screen, *Add user* last; a full roster stands in two compact rows,
    /// every circle inside the safe area and clear of the title and the server line; DOWN reaches
    /// the second row from any column, landing on the nearest tile of the shorter row.
    #[test]
    fn tiles_centre_in_rows_and_focus_walks_them() {
        let s = screen(&["Alex", "Sam", "Kids"], Some(0));
        assert_eq!(s.grid(), FULL);
        let (first, add) = (s.tile_rect(0), s.tile_rect(3));
        assert!(((first.x + add.x + add.w) * 0.5 - login_pane().cx()).abs() < 0.5, "the row is centred in the pane");
        assert_eq!(first.y, add.y);
        assert_eq!(s.elem_of(3), ADD);

        let s = screen(&["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"], None);
        assert_eq!(s.tiles(), TILES, "the most a roster keeps, and Add user");
        for r in (0..s.tiles()).map(|i| s.tile_rect(i)) {
            assert!(crate::ui::consts::inside_safe(r), "{r:?} leaves the safe area");
        }
        let last = s.tile_rect(TILES - 1);
        let pane = login_pane();
        assert!(last.y + last.h + LOGIN_NAME_GAP + LOGIN_NAME_H < pane.y + pane.h - FOOTER_H,
            "the last row's names clear the server line");
        assert!(s.tile_rect(0).y > s.title_rect().y + TITLE_H, "the first row clears the title");
        assert!(s.tile_rect(0).x >= pane.x && last.x + last.w <= pane.x + pane.w, "the rows stay in the pane");

        let s = screen(&["a", "b", "c", "d", "e", "f", "g"], None);
        assert_eq!(s.grid(), FULL, "two full rows of four");
        let s = screen(&["a", "b", "c", "d", "e", "f", "g", "h"], None);
        assert_eq!(s.grid(), COMPACT);
        assert!(s.tile_rect(7).y > s.tile_rect(0).y, "a second row");
        assert_eq!(s.step_from(6, Dir::Down), Some(8), "the nearest tile of the shorter row");
        assert_eq!(s.step_from(7, Dir::Up), Some(0));
        assert_eq!(s.step_from(6, Dir::Right), None, "a row ends at its last tile");
        assert_eq!(s.step_from(0, Dir::Left), None);
        assert_eq!(s.step_from(8, Dir::Down), None);
    }

    /// Neighbours' names never meet: a name's cell is bounded by its grid's pitch, so the compact
    /// grid's 160 px columns do not draw 255 px names over each other.
    #[test]
    fn neighbouring_names_keep_clear_in_either_grid() {
        use crate::ui::widgets::login_name_span;
        for n in [3, crate::jf::store::MAX_USERS] {
            let names: Vec<String> = (0..n).map(|i| format!("user{i}")).collect();
            let s = screen(&names.iter().map(String::as_str).collect::<Vec<_>>(), None);
            let (ax, aw) = login_name_span(s.tile_rect(0), s.pitch());
            let (bx, _) = login_name_span(s.tile_rect(1), s.pitch());
            assert!(ax + aw < bx, "{:?}: names {ax}+{aw} and {bx} overlap", s.grid());
        }
    }

    /// profiles-library slice: **a profile with a PIN asks for it first.** OK on them opens the PIN
    /// pad and asks the server nothing; a wrong PIN leaves the pad up with its calm line and goes
    /// nowhere; the right one goes on to the server's check; BACK out of the pad returns to their
    /// tile. A profile without one is checked at once, as before.
    #[test]
    fn a_profile_with_a_pin_asks_for_it_before_the_pick() {
        use crate::jf::store::{self, ProfilePin, Stored};
        let _g = nj_base::testlock::serial();
        store::forget_everything();
        let kept = |id: &str, name: &str| Stored { server: "https://jf.example.org:443".into(), token: "t".into(),
            user_id: id.into(), user_name: name.into(), ..Default::default() };
        store::remember(kept("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "Sam"));
        store::remember(kept("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "Alex"));
        assert!(store::set_pin("https://jf.example.org:443", "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", Some(ProfilePin::new("7395"))));
        let mut s = JfUsersScreen::new(EntryId(3));
        assert_eq!((s.people[0].name.as_str(), s.people[1].name.as_str()), ("Alex", "Sam"));
        assert_eq!(requests(&mut s, |s, fx| s.activate(1, 0, fx)), []);
        assert!(s.pin.is_open() && s.checking.is_none(), "the PIN first, no server asked");
        assert!(<JfUsersScreen as Screen<TestHost>>::secret_entry(&s), "the loop keeps its keys out of the log");
        s.pin.type_for_test("0000", 0);
        assert_eq!(s.pin.settle_for_test(0), None);
        assert!(s.pin.is_open() && s.checking.is_none(), "a wrong PIN goes nowhere");
        assert_eq!(s.pin.subtitle_for_test(), msg::settings_profiles_library_pin_wrong());
        s.pin.type_for_test("7395", 0);
        let done = s.pin.settle_for_test(0).expect("the right PIN");
        assert!(!store::profile_open(&store::roster().users[1]), "premise: Sam waits for their PIN");
        assert_eq!(requests(&mut s, |s, fx| s.pin_done(done, fx)), []);
        assert_eq!(s.checking.as_ref().map(|(i, _)| *i), Some(1), "then the server is asked, as for anyone");
        assert!(!store::profile_open(&store::roster().users[1]), "Sam is let in only once the pick goes on (`drain`)");
        s.checking = None;
        // BACK out of the pad: back on the tile, nothing picked
        assert_eq!(requests(&mut s, |s, fx| s.activate(1, 0, fx)), []);
        assert_eq!(requests(&mut s, |s, fx| { s.pin.close(); s.pin_done(super::super::pin_pad::PinDone::Cancelled, fx) }), []);
        assert!(!s.pin.is_open() && s.checking.is_none() && s.then.is_none());
        // no PIN, no pad
        assert_eq!(requests(&mut s, |s, fx| s.activate(0, 0, fx)), []);
        assert!(!s.pin.is_open() && s.checking.is_some());
        store::pin_passed(&s.people[1].key);
        store::forget_everything();
    }

    /// profiles-library slice: **a pick abandoned while the server is asked lets nobody in.** Sam's
    /// right PIN goes on to the server's check; BACK meanwhile carries on as Alex, who has no PIN,
    /// and drops the check, and Sam still waits for their PIN, so no later way into Sam (the
    /// sign-in page's "On this TV") skips it. The pick that goes on, refused or not, lets Sam in.
    #[test]
    fn a_pick_abandoned_while_it_is_checked_lets_nobody_in() {
        use crate::jf::auth::AuthError;
        use crate::jf::store::{self, ProfilePin, Stored};
        let _g = nj_base::testlock::serial();
        store::forget_everything();
        let kept = |id: &str, name: &str| Stored { server: "https://jf.example.org:443".into(), token: "t".into(),
            user_id: id.into(), user_name: name.into(), ..Default::default() };
        store::remember(kept("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", "Sam"));
        store::remember(kept("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", "Alex"));
        assert!(store::set_pin("https://jf.example.org:443", "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", Some(ProfilePin::new("7395"))));
        let mut s = JfUsersScreen::new(EntryId(3));
        assert_eq!((s.active, s.people[1].name.as_str()), (Some(0), "Sam"), "premise: Alex is signed in");
        let sam = || store::roster().users[1].clone();
        let sams_right_pin = |s: &mut JfUsersScreen| {
            assert_eq!(requests(s, |s, fx| s.activate(1, 0, fx)), []);
            s.pin.type_for_test("7395", 0);
            let done = s.pin.settle_for_test(0).expect("the right PIN");
            assert_eq!(requests(s, |s, fx| s.pin_done(done, fx)), []);
            assert_eq!(s.checking.as_ref().map(|(i, _)| *i), Some(1), "the server is asked");
        };
        sams_right_pin(&mut s);
        assert!(!store::profile_open(&sam()), "not before the pick goes on");
        assert_eq!(requests(&mut s, |s, fx| s.back(0, fx)), [LoopReq::PickJellyfinUser(0)], "BACK carries on as Alex");
        assert!(s.checking.is_none(), "and abandons the pick");
        assert!(!store::profile_open(&sam()), "Sam still waits for their PIN");
        for (verdict, want) in [(Ok(()), LoopReq::PickJellyfinUser(1)), (Err(AuthError::BadCredentials), LoopReq::ReauthJellyfinUser(1))] {
            store::lock_profiles();
            sams_right_pin(&mut s);
            // Stand in for the app's worker, which holds the sender while it asks.
            let (tx, rx) = mpsc::channel();
            s.checking = Some((1, rx));
            tx.send(JfAuthReply::Checked(1, verdict)).unwrap();
            assert_eq!(requests(&mut s, |s, fx| s.drain(fx)), [want]);
            assert!(store::profile_open(&sam()), "{want:?} goes on as Sam");
        }
        store::pin_passed(&s.people[1].key);
        store::forget_everything();
    }

    /// profiles-library slice: **BACK into a profile that waits for its PIN asks for it**: started
    /// or come back into Who's watching (`jf::store::lock_profiles`), BACK opens the pad on the
    /// signed-in person and their PIN carries on as them; once let through, BACK is BACK.
    #[test]
    fn back_into_a_locked_profile_asks_for_its_pin() {
        use crate::jf::store::{self, ProfilePin, Stored};
        let _g = nj_base::testlock::serial();
        store::forget_everything();
        store::set_live(Some(Stored { server: "https://jf.example.org:443".into(), token: "t".into(),
            user_id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(), user_name: "Alex".into(), ..Default::default() }));
        store::set_pin("https://jf.example.org:443", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", Some(ProfilePin::new("2468")));
        store::lock_profiles();
        let mut s = JfUsersScreen::new(EntryId(3));
        assert_eq!(s.active, Some(0));
        assert_eq!(requests(&mut s, |s, fx| s.back(0, fx)), [], "not before the PIN");
        assert!(s.pin.is_open());
        s.pin.type_for_test("2468", 0);
        let done = s.pin.settle_for_test(0).expect("the right PIN");
        assert_eq!(requests(&mut s, |s, fx| s.pin_done(done, fx)), [LoopReq::PickJellyfinUser(0)]);
        assert!(!store::profile_locked(), "let through");
        assert_eq!(requests(&mut s, |s, fx| s.back(0, fx)), [LoopReq::PickJellyfinUser(0)], "BACK is BACK again");
        store::pin_passed(&s.people[0].key);
        store::forget_everything();
    }

    /// OK on a person checks them with the server first, then asks the loop for that position — or,
    /// refused, for their password again; OK on *Add user* asks for the add flow; BACK resumes the
    /// user signed in underneath, or hands the screen back when nobody is.
    #[test]
    fn picks_and_back_are_requests_the_loop_performs() {
        let mut s = screen(&["Alex", "Sam"], Some(0));
        assert_eq!(requests(&mut s, |s, fx| s.activate(ADD, 0, fx)), [LoopReq::AccountAddUser]);
        assert_eq!(requests(&mut s, |s, fx| s.activate(7, 0, fx)), [], "no such person");
        assert_eq!(requests(&mut s, |s, fx| s.back(0, fx)), [LoopReq::PickJellyfinUser(0)]);
        s.active = None;
        assert_eq!(requests(&mut s, |s, fx| s.back(0, fx)), [LoopReq::BackAtRoot]);

        use crate::jf::auth::AuthError;
        for (verdict, want) in [
            (Ok(()), LoopReq::PickJellyfinUser(1)),
            (Err(AuthError::BadCredentials), LoopReq::ReauthJellyfinUser(1)),
            (Err(AuthError::Unreachable), LoopReq::PickJellyfinUser(1)),
        ] {
            assert_eq!(requests(&mut s, |s, fx| s.activate(1, 0, fx)), [], "a pick asks the server first");
            assert_eq!(requests(&mut s, |s, fx| s.activate(0, 0, fx)), [], "one pick at a time");
            // Stand in for the app's worker, which holds the sender while it asks.
            let (tx, rx) = mpsc::channel();
            assert_eq!(s.checking.replace((1, rx)).map(|(i, _)| i), Some(1), "checking Sam");
            assert_eq!(requests(&mut s, |s, fx| s.drain(fx)), [], "no answer yet");
            tx.send(JfAuthReply::Checked(0, Ok(()))).unwrap();
            assert_eq!(requests(&mut s, |s, fx| s.drain(fx)), [], "another pick's answer is not this one's");
            tx.send(JfAuthReply::Checked(1, verdict)).unwrap();
            assert_eq!(requests(&mut s, |s, fx| s.drain(fx)), [want]);
            assert!(s.checking.is_none());
        }
    }
}
