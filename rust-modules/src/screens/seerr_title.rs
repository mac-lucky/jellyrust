//! **Litefin's Seerr detail page** (`pages/SeerrDetailsPage.js`) for a title outside the library,
//! and its season picker (`components/SeerrRequestModal.js`).
//!
//! The page is the Jellyfin detail page's `posterLeft` split (`ui::detail_layout`, Litefin draws
//! the same layout for both): the backdrop under its black ramp, the poster, the title, a meta line
//! (the year, then the runtime or the season count), Seerr's status and the genres as chips, the
//! actions row and the overview. It reads the title from Seerr on a worker (`SeerrCall::Title`).
//!
//! The actions row ([`controls`]): **View in Jellyfin** while Seerr has the title in the library,
//! then **Request** for a movie nobody asked for, **Request seasons** for a series with a season
//! still to ask for (it opens the picker), or the title's state (**Requested**, **Available**),
//! which OK leaves alone; a series Seerr lists no season of yet has none. A request goes through
//! the shared client as the linked Seerr user (`X-Api-User`); each answer the client types
//! (`SeerrError`) is a line under the row ([`reason`]), and the title is read again so its status
//! follows, the row filing nothing until it has. Without a linked Seerr user the row has no
//! request control and the line says why.
//!
//! The picker is a `Style::Compact` surface anchored to the Request seasons control: one row per
//! season with its status, OK ticking the ones still to ask for, and a last row that reports the
//! chosen seasons to the page ([`AppMsg::SeerrSeasonsChosen`]), which files the request. A read
//! of the seasons that fails is a note saying why.
use std::borrow::Cow;
use std::convert::Infallible;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::screens::registry::{AppFx, AppLike, AppMsg, ContentArg, ContentLike, ContentPanel, ContentReq, PageMemory,
    SeerrCall, SeerrReply};
use crate::seerr::models::{MediaKind, MediaStatus, NewRequest, Title};
use crate::seerr::SeerrError;
use crate::ui::detail_layout as lay;
use crate::ui::form::{Form, FormSection, FormTable, RowKey, RowKind};
use crate::ui::frame::Budget;
use crate::ui::screen::{Activate, At, AxisMask, Dir, DrawFrame, EdgeRule, ElemKind, Enter, FocusSource, FocusTarget,
    Focusable, GroupKind, GroupSpec, HitSource, Hover, Placed, RenderStrategy, Screen, ScreenEvent, Scrim, Seat, Step, Stop};
use crate::ui::table::Row;
use crate::ui::widgets::{Button, ControlStyle, LfPlate, StatusKind, StatusOverlay};
use crate::ui::{theme, Env, Rect, Spring, View};
use nj_machine::machine::{Canon, Cx, Delivery, Edge, Effects, EntryId, FocusKey, Fx, GroupId, Handled, InputKind,
    InstanceId, Key, LogicalState, Machine, MachineId, NavOp, Tick};
use nj_machine::present::Provenance;

pub(crate) const SHAPE: &str = "SeerrTitleScreen{entry:u32,instance:u32,kind:str,tmdb:i64,load:u32,pending:bool,requesting:bool,outcome:opt<str>,pop:[Spring;2]}";
pub(crate) const SEASONS_SHAPE: &str = "SeerrSeasonsScreen{arg:SeerrSeasonsArg{host:u32,tmdb:i64,anchor:[u32;4]},pending:bool,failed:opt<str>,seasons:[{n:i64,status:u32}],chosen:[i64],sel:i32}";

const GROUP: GroupId = GroupId(0x5345_4552);
/// The actions row's controls are elements 1 and 2.
const FIRST_CTL: u32 = 1;
const META_SZ: std::os::raw::c_int = theme::size::lf::S22;
const NOTE_SZ: std::os::raw::c_int = theme::size::lf::S22;
const NAME_SZ: std::os::raw::c_int = theme::size::lf::S18;
/// A control's word, said on its pill while Show Button Names Tooltip is Hidden.
const PILL_SZ: std::os::raw::c_int = theme::size::lf::S20;
const OVERVIEW_LINES: usize = 6;

/// One control of the actions row.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Ctl {
    /// Open the title's Jellyfin page: Seerr has it in the library.
    Open,
    Request,
    RequestSeasons,
    /// The title is requested (or pending, or processing): a state, OK does nothing.
    Requested,
    Available,
}

impl Ctl {
    fn icon(self) -> crate::ui::icons::Icon {
        use crate::ui::icons::Icon;
        match self {
            Ctl::Open => Icon::PlayLine,
            Ctl::Request | Ctl::RequestSeasons => Icon::Plus,
            Ctl::Requested => Icon::Clock,
            Ctl::Available => Icon::CheckCircleFill,
        }
    }
    pub(crate) fn name(self) -> &'static std::ffi::CStr {
        use nj_platform::i18n::msg;
        match self {
            Ctl::Open => msg::seerr_action_open_c(),
            Ctl::Request => msg::seerr_action_request_c(),
            Ctl::RequestSeasons => msg::seerr_action_request_seasons_c(),
            Ctl::Requested => msg::seerr_action_requested_c(),
            Ctl::Available => msg::seerr_action_available_c(),
        }
    }
}

/// A request still on its way (pending or approved).
fn live_request(t: &Title) -> bool {
    t.media.requests.iter().any(|r| r.status.live())
}

/// Seasons nobody asked for yet, and not in the library.
pub(crate) fn requestable(t: &Title) -> Vec<i64> {
    t.seasons.iter().filter(|s| matches!(s.status, MediaStatus::Unknown | MediaStatus::Deleted)).map(|s| s.number).collect()
}

/// The Jellyfin item to open, once Seerr has the title in the library.
fn in_library(t: &Title) -> Option<&str> {
    matches!(t.media.status, MediaStatus::Available | MediaStatus::PartiallyAvailable)
        .then_some(t.media.jellyfin_media_id.as_deref()).flatten().filter(|id| !id.is_empty())
}

/// **The actions row** for `t`. `viewer`: a Seerr user is linked to the Jellyfin user, so requests
/// can be made at all; without one there is no request control.
pub(crate) fn controls(kind: MediaKind, t: &Title, viewer: bool) -> Vec<Ctl> {
    let mut out = Vec::new();
    if in_library(t).is_some() {
        out.push(Ctl::Open);
    }
    if !viewer {
        return out;
    }
    let status = t.media.status;
    let asked = matches!(status, MediaStatus::Pending | MediaStatus::Processing);
    let state = match kind {
        MediaKind::Movie if matches!(status, MediaStatus::Available | MediaStatus::PartiallyAvailable) => Ctl::Available,
        MediaKind::Movie if live_request(t) || asked => Ctl::Requested,
        MediaKind::Movie => Ctl::Request,
        MediaKind::Series if !requestable(t).is_empty() => Ctl::RequestSeasons,
        MediaKind::Series if status == MediaStatus::Available => Ctl::Available,
        MediaKind::Series if asked || t.seasons.iter().any(|s| matches!(s.status, MediaStatus::Pending | MediaStatus::Processing))
            || live_request(t) => Ctl::Requested,
        // Every season is in the library, whole or in part, and none is on its way.
        MediaKind::Series if status == MediaStatus::PartiallyAvailable => Ctl::Available,
        // No season Seerr lists (an upcoming series, or only specials): nothing to ask for yet.
        MediaKind::Series => return out,
    };
    // Open already says it is in the library.
    if !(state == Ctl::Available && out.contains(&Ctl::Open)) {
        out.push(state);
    }
    out
}

/// Seerr's status as the page and the picker name it: available, partly available, requested or
/// pending, or not requested.
pub(crate) fn status_word(status: MediaStatus) -> &'static str {
    use nj_platform::i18n::msg;
    match status {
        MediaStatus::Available => msg::seerr_status_available(),
        MediaStatus::PartiallyAvailable => msg::seerr_status_partial(),
        MediaStatus::Processing => msg::seerr_status_requested(),
        MediaStatus::Pending => msg::seerr_status_pending(),
        MediaStatus::Unknown | MediaStatus::Blocklisted | MediaStatus::Deleted => msg::seerr_status_not_requested(),
    }
}

/// What the page says about `e`: Settings' wording for the connection's own failures, and the
/// page's for the answers a Seerr that is plainly there gives about one title (Settings reads a
/// 404 or a bad answer to its check as "not Seerr", which this page knows it is).
pub(crate) fn reason(e: SeerrError) -> &'static str {
    use nj_platform::i18n::msg;
    match e {
        SeerrError::NoViewer => msg::seerr_requests_off(),
        SeerrError::NotFound => msg::seerr_error_not_found(),
        SeerrError::Status(_) | SeerrError::InvalidResponse => msg::seerr_error_server(),
        e => e.message(),
    }
}

/// The line under the actions row: what the last request did, or why requests are off.
pub(crate) fn outcome_line(outcome: Option<Result<(), SeerrError>>, viewer: bool) -> Option<&'static str> {
    match outcome {
        Some(Ok(())) => Some(nj_platform::i18n::msg::seerr_request_sent()),
        Some(Err(e)) => Some(reason(e)),
        None if !viewer => Some(nj_platform::i18n::msg::seerr_requests_off()),
        None => None,
    }
}

/// The meta line's runs: the year, then the runtime of a movie or the season count of a series.
pub(crate) fn meta_runs(kind: MediaKind, t: &Title) -> Vec<String> {
    use nj_platform::i18n::msg;
    let mut out = Vec::new();
    if !t.year.is_empty() {
        out.push(t.year.clone());
    }
    match kind {
        MediaKind::Movie => if let Some(m) = t.runtime {
            out.push(if m >= 60 { msg::details_runtime_hm(m / 60, m % 60) } else { msg::details_runtime_m(m) });
        },
        MediaKind::Series if !t.seasons.is_empty() => out.push(msg::seerr_seasons_count(t.seasons.len() as i64)),
        MediaKind::Series => {}
    }
    out
}

enum Load {
    Loading,
    Ready(Box<Title>),
    Failed(SeerrError),
}

pub(crate) struct SeerrTitleScreen {
    entry: EntryId,
    instance: InstanceId,
    kind: MediaKind,
    tmdb_id: i64,
    load: Load,
    pending: Option<Receiver<SeerrReply>>,
    requesting: Option<Receiver<SeerrReply>>,
    outcome: Option<Result<(), SeerrError>>,
    /// A Seerr user is linked to the Jellyfin user (the last connection check's answer).
    viewer: bool,
    /// The two controls' focus pops.
    pop: [Spring; 2],
    seated: bool,
}

impl SeerrTitleScreen {
    pub(crate) fn new(entry: EntryId, instance: InstanceId, kind: MediaKind, tmdb_id: i64) -> Self {
        let viewer = matches!(crate::seerr::store::last(), Some(Ok(s)) if s.viewer.is_some());
        Self { entry, instance, kind, tmdb_id, load: Load::Loading, pending: None, requesting: None, outcome: None, viewer,
            pop: [Spring::at(1.0); 2], seated: false }
    }

    fn title(&self) -> Option<&Title> {
        match &self.load {
            Load::Ready(t) => Some(t),
            _ => None,
        }
    }

    pub(crate) fn controls(&self) -> Vec<Ctl> {
        self.title().map(|t| controls(self.kind, t, self.viewer)).unwrap_or_default()
    }

    fn key(&self, elem: u32) -> FocusKey<u32> {
        FocusKey { entry: self.entry, elem }
    }

    fn fetch<H: ContentLike>(&mut self, fx: &mut Effects<'_, H>) {
        let (reply, rx) = mpsc::channel();
        self.pending = Some(rx);
        fx.push(Fx::App(AppFx::SeerrCall { call: SeerrCall::Title { kind: self.kind, tmdb_id: self.tmdb_id }, reply }));
    }

    /// File `request`, one at a time. The controls drawn until the title is read again after a
    /// request are the old ones, so they file nothing until it lands.
    fn file<H: ContentLike>(&mut self, request: NewRequest, fx: &mut Effects<'_, H>) {
        if self.requesting.is_some() || self.pending.is_some() { return; }
        let (reply, rx) = mpsc::channel();
        self.requesting = Some(rx);
        self.outcome = None;
        fx.push(Fx::App(AppFx::SeerrCall { call: SeerrCall::Request(request), reply }));
        fx.invalidate(Provenance::Input);
    }

    fn chain(&self, measure: &dyn nj_machine::machine::Measure) -> lay::HeroChain {
        let t = self.title();
        let title_h = t.map_or(lay::TITLE_LEAD, |t| title_view(&t.title, measure).measure_h(lay::title_w()));
        let overview_h = t.filter(|t| !t.overview.is_empty())
            .map_or(0.0, |t| overview_view(&t.overview, measure).measure_h(lay::info_w()));
        lay::split_chain(lay::HeroInput { title_h, meta: true, pills: true, tagline: true, overview_h,
            poster_h: lay::PosterShape::Portrait.h(), unnamed: unnamed(), ..Default::default() })
    }

    fn ctl_rect(&self, i: usize, measure: &dyn nj_machine::machine::Measure) -> Rect {
        let y = self.chain(measure).btn_y;
        let ctls = self.controls();
        let unnamed = unnamed();
        let x: f32 = ctls.iter().take(i).map(|c| ctl_w(*c, unnamed, measure) + crate::ui::widgets::ACTION_GAP).sum();
        let w = ctls.get(i).map_or(crate::ui::widgets::ACTION_D, |c| ctl_w(*c, unnamed, measure));
        Rect::new(lay::info_x() + x, y, w, crate::ui::widgets::ACTION_D)
    }

    fn index(&self, elem: u32) -> Option<usize> {
        elem.checked_sub(FIRST_CTL).map(|i| i as usize).filter(|i| *i < self.controls().len())
    }

    /// Take the workers' answers. A title landing seats focus on the actions row (or the rail
    /// when the row is empty); a request's answer becomes the line under the row and the title is
    /// read again, keeping the page on screen meanwhile.
    fn drain<H: ContentLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        let take = |rx: &Option<Receiver<SeerrReply>>| match rx.as_ref().map(Receiver::try_recv) {
            Some(Ok(reply)) => Some(Some(reply)),
            Some(Err(TryRecvError::Disconnected)) => Some(None),
            Some(Err(TryRecvError::Empty)) | None => None,
        };
        if let Some(reply) = take(&self.requesting) {
            self.requesting = None;
            self.outcome = Some(match reply {
                Some(SeerrReply::Requested(r)) => r,
                _ => Err(SeerrError::Unreachable),
            });
            self.fetch(fx);
            fx.invalidate(Provenance::Landing(MachineId::Instance(self.instance)));
        }
        if let Some(reply) = take(&self.pending) {
            self.pending = None;
            match reply {
                Some(SeerrReply::Title(Ok(t))) => self.load = Load::Ready(Box::new(t)),
                // A refresh that fails keeps the title on screen.
                Some(SeerrReply::Title(Err(e))) if self.title().is_none() => self.load = Load::Failed(e),
                None if self.title().is_none() => self.load = Load::Failed(SeerrError::Unreachable),
                _ => {}
            }
            // The worker's open checked the connection for this user: its answer says who requests as.
            if let Some(Ok(summary)) = crate::seerr::store::last() {
                self.viewer = summary.viewer.is_some();
            }
            fx.invalidate(Provenance::Landing(MachineId::Instance(self.instance)));
            let n = self.controls().len();
            let focus = cx.focus.current.filter(|k| k.entry == self.entry).map(|k| k.elem);
            let on_ctl = focus.is_some_and(|e| self.index(e).is_some());
            if !self.seated || (focus.is_some() && !on_ctl && focus.is_some_and(|e| e < crate::ui::dispatch::STRIP_BASE)) {
                self.seated = true;
                let target = if n > 0 { FocusTarget::ContainerGroup(GROUP) } else { FocusTarget::ContainerGroup(crate::ui::containers::tabs::STRIP) };
                if !on_ctl {
                    fx.push(Fx::Deliver(MachineId::Instance(self.instance), Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: target }))));
                }
            }
        }
    }

    fn activate<H: ContentLike>(&mut self, elem: u32, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        let Some(i) = self.index(elem) else { return Handled::No };
        let Some(t) = self.title() else { return Handled::No };
        match self.controls()[i] {
            Ctl::Open => {
                let rk = crate::jf::ids::rating_key(in_library(t).unwrap_or_default());
                fx.push(Fx::App(AppFx::Content(ContentReq::Push(ContentArg::Detail { sid: crate::catalog::current_server(), rk }))));
            }
            Ctl::Request => self.file(NewRequest::Movie { tmdb_id: self.tmdb_id }, fx),
            Ctl::RequestSeasons => {
                // The picker hangs under the control's floating name, not over it.
                let r = self.ctl_rect(i, cx.measure);
                let h = if unnamed() { r.h } else { r.h + lay::ACTION_LABEL_DY + NAME_SZ as f32 * 1.5 };
                let anchor = [r.x, r.y, r.w, h].map(f32::to_bits);
                fx.push(Fx::App(AppFx::Content(ContentReq::Panel(ContentPanel::SeerrSeasons { tmdb_id: self.tmdb_id, anchor }))));
            }
            Ctl::Requested | Ctl::Available => {}
        }
        Handled::Yes
    }

    fn tick<H: ContentLike>(&mut self, t: Tick, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        self.drain(cx, fx);
        let focused = cx.focus.current.filter(|k| k.entry == self.entry).and_then(|k| self.index(k.elem));
        let mut present = fx.present();
        // a pill pops 1.05 as the Details page's Play pill does, a circle 1.15
        let peak = if unnamed() { crate::ui::widgets::ACTION_PLAY_FOCUS_SCALE } else { crate::ui::widgets::ACTION_FOCUS_SCALE };
        for (i, sp) in self.pop.iter_mut().enumerate() {
            let target = if focused == Some(i) { peak } else { 1.0 };
            nj_machine::motion::spring(&mut sp.pos, &mut sp.vel, target, crate::ui::consts::K_SCALE, t, &mut present);
        }
    }

    fn draw_backdrop(p: crate::ui::Painter, t: &Title) {
        if let Some(url) = &t.backdrop {
            let (tex, w, h) = crate::ui::widgets::resolve_tex_wh_on(crate::seerr::ART_SRV, url, 1920, 1080, 0);
            if tex != 0 {
                p.tex_uv(tex, nj_gfx::gfx::UV_FULL, Rect::FULL.cover(w, h), 0.0, theme::TINT_WHITE);
            }
        }
        let ramp = &theme::details_lf::BACKDROP_RAMP;
        let h = crate::ui::consts::SCR_H;
        for w in ramp.windows(2) {
            let ((y0, a0), (y1, a1)) = (w[0], w[1]);
            p.rect(Rect::new(0.0, y0 * h, crate::ui::consts::SCR_W, (y1 - y0) * h), 0.0, theme::details_lf::backdrop(a0), theme::details_lf::backdrop(a1), 0.0);
        }
    }

    fn draw_title<H: ContentLike>(&self, f: &mut DrawFrame<'_, '_, H>, p: crate::ui::Painter, t: &Title) {
        let measure = f.measure;
        let chain = self.chain(measure);
        Self::draw_backdrop(p, t);
        let poster = Rect::new(lay::split_x(), lay::split_top(), lay::POSTER_W, lay::PosterShape::Portrait.h());
        p.rrect(poster, theme::radius::base(), theme::radius::base(), theme::card_bg());
        if let Some(url) = &t.poster {
            let (tex, w, h) = crate::ui::widgets::resolve_tex_wh_on(crate::seerr::ART_SRV, url, lay::POSTER_W as i32, poster.h as i32, 0);
            if tex != 0 {
                p.tex_uv(tex, poster.cover_uv(w, h, crate::ui::Crop::Centre), poster, theme::radius::base(), theme::TINT_WHITE);
            }
        }
        title_view(&t.title, measure).draw(p, Rect::new(lay::info_x(), chain.title_y, lay::title_w(), 0.0));
        // The meta line: its runs 20 apart.
        let ty = nj_gfx::text::text_vcenter_y(META_SZ, 0, chain.meta_cy());
        let mut x = lay::info_x();
        for run in meta_runs(self.kind, t) {
            if let Ok(c) = std::ffi::CString::new(run) {
                x += p.text(c.as_ptr(), x, ty, META_SZ, theme::text_secondary(), 0, 0) + 20.0;
            }
        }
        // Seerr's status, then the genres.
        let cy = chain.pills_cy();
        let mut x = lay::info_x();
        for chip in std::iter::once(status_word(t.status())).chain(t.genres.iter().map(String::as_str)) {
            let plate = LfPlate::Chip { focused: false };
            if x + plate.w(chip, measure) > lay::INFO_R { break; }
            x += plate.draw(p, x, cy, chip, measure) + 8.0;
        }
        self.draw_controls(f, p);
        if let Some(line) = outcome_line(self.outcome, self.viewer) {
            let run = measure.fit_line(line, lay::info_w(), NOTE_SZ, false);
            let ty = nj_gfx::text::text_vcenter_y(NOTE_SZ, 0, chain.tagline_y + lay::TAGLINE_H * 0.5);
            p.text(run.as_ptr(), lay::info_x(), ty, NOTE_SZ, theme::text_primary(), 0, 0);
        }
        if !t.overview.is_empty() {
            overview_view(&t.overview, measure).draw(p, Rect::new(lay::info_x(), chain.overview_y, lay::info_w(), 0.0));
        }
    }

    fn draw_controls<H: ContentLike>(&self, f: &mut DrawFrame<'_, '_, H>, p: crate::ui::Painter) {
        let focused = f.cx.focus.current.filter(|k| k.entry == self.entry).and_then(|k| self.index(k.elem));
        let press = if f.press.scale > 0.0 { f.press.scale } else { 1.0 };
        let names = action_names();
        for (i, ctl) in self.controls().into_iter().enumerate() {
            let rest = self.ctl_rect(i, f.measure);
            let scale = self.pop[i.min(1)].pos * if focused == Some(i) { press } else { 1.0 };
            let word = if names == crate::ui::widgets::ActionNames::Hidden { ctl.name() } else { c"" };
            Button::new(word.as_ptr(), PILL_SZ, rest)
                .icon(ctl.icon())
                .style(ControlStyle::Action { active: matches!(ctl, Ctl::Requested | Ctl::Available) })
                // followups slice: Open wears Litefin's Play (`.btn-primary seerr-play-btn`)
                .primary(ctl == Ctl::Open)
                .focused(focused == Some(i))
                .scale(scale)
                .draw(&Env::inert(), p);
            let rect = rest.scaled(scale);
            if focused == Some(i) {
                crate::ui::widgets::draw_action_name(p, ctl.name(), rect, lay::ACTION_LABEL_DY, names, f.measure);
            }
            if f.records_stops() {
                f.stop(p, Stop { key: self.key(FIRST_CTL + i as u32), rect, rest_rect: rest, clip: Rect::FULL,
                    hover: Hover::Focus, activate: Activate::Press });
            }
        }
    }
}

// sidebar-features slice: Show Button Names Tooltip
/// How the actions row names its controls.
fn action_names() -> crate::ui::widgets::ActionNames {
    crate::screens::registry::action_names(crate::catalog::session::peek().ui_prefs.action_tooltips)
}

/// Hidden: no name under the row, and each control says its word on a pill instead
/// (`.seerr-details-page.tooltips-disabled`, whose buttons keep their labels).
fn unnamed() -> bool {
    action_names() == crate::ui::widgets::ActionNames::Hidden
}

/// A control's width: the 72 circle, or its word's pill while [`unnamed`].
fn ctl_w(ctl: Ctl, unnamed: bool, measure: &dyn nj_machine::machine::Measure) -> f32 {
    if unnamed { crate::ui::widgets::action_word_pill_w(measure.width(ctl.name(), PILL_SZ, true)) } else { crate::ui::widgets::ACTION_D }
}

fn title_view<'a>(title: &'a str, measure: &'a dyn nj_machine::machine::Measure) -> crate::ui::text_view::TextView<'a> {
    crate::ui::text_view::TextView::new(title, theme::size::lf::S56, theme::text_primary())
        .with_measure(measure).bold().leading(lay::TITLE_LEAD).max_lines(lay::TITLE_LINES)
}

fn overview_view<'a>(overview: &'a str, measure: &'a dyn nj_machine::machine::Measure) -> crate::ui::text_view::TextView<'a> {
    crate::ui::text_view::TextView::new(overview, theme::size::lf::S24, theme::text_secondary())
        .with_measure(measure).leading(lay::OVERVIEW_LEAD).max_lines(OVERVIEW_LINES)
}

impl<H: ContentLike> Machine<H> for SeerrTitleScreen {
    type Ev = ScreenEvent<H>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        match ev {
            ScreenEvent::Mount => self.fetch(fx),
            ScreenEvent::Tick(t) => self.tick(*t, cx, fx),
            ScreenEvent::FocusMoved { .. } => fx.invalidate(Provenance::Input),
            ScreenEvent::Activate(elem) => return self.activate(*elem, cx, fx),
            ScreenEvent::PressCommit(_) | ScreenEvent::PressHold(_) => {
                let Some(key) = cx.focus.current.filter(|k| k.entry == self.entry) else { return Handled::No };
                return self.activate(key.elem, cx, fx);
            }
            ScreenEvent::App(AppMsg::SeerrSeasonsChosen { tmdb_id, seasons }) if *tmdb_id == self.tmdb_id && !seasons.is_empty() => {
                self.file(NewRequest::Series { tmdb_id: self.tmdb_id, seasons: seasons.clone() }, fx);
            }
            ScreenEvent::Input(input) => match input.kind {
                InputKind::Key { key: Key::Back, edge: Edge::Down, .. } => fx.push(Fx::App(AppFx::Content(ContentReq::Back))),
                _ => return Handled::No,
            },
            _ => return Handled::No,
        }
        Handled::Yes
    }
}

impl<H: ContentLike> Focusable<H> for SeerrTitleScreen {
    fn groups(&self, cx: &Cx<'_, H>, out: &mut Vec<GroupSpec>) {
        let n = self.controls().len();
        if n == 0 { return; }
        out.push(GroupSpec { id: GROUP, kind: GroupKind::Row { wrap: false }, seat: Seat::Remembered, reachable: AxisMask::BOTH,
            edge: [EdgeRule::Stop; 4], extent: self.ctl_rect(0, cx.measure), len: n, elem: ElemKind::Control });
    }
    fn group_of(&self, elem: &u32, _: &Cx<'_, H>) -> Option<GroupId> {
        self.index(*elem).map(|_| GROUP)
    }
    fn neighbour(&self, from: FocusKey<u32>, dir: Dir, _: &Cx<'_, H>) -> Step<u32> {
        let Some(i) = self.index(from.elem) else { return Step::Edge };
        let next = match dir {
            Dir::Left => i.checked_sub(1),
            Dir::Right => Some(i + 1).filter(|i| *i < self.controls().len()),
            _ => None,
        };
        next.map_or(Step::Edge, |i| Step::Move(self.key(FIRST_CTL + i as u32)))
    }
    fn place(&self, elem: &u32, cx: &Cx<'_, H>, at: At) -> Option<Placed> {
        let i = self.index(*elem)?;
        let rest = self.ctl_rect(i, cx.measure);
        let rect = if at == At::Drawn { rest.scaled(self.pop[i.min(1)].pos) } else { rest };
        Some(Placed { rect, rest_rect: rest, clip: Rect::FULL, index: Some(i as u32) })
    }
    fn reconcile(&self, want: FocusKey<u32>, _: &Cx<'_, H>) -> FocusKey<u32> {
        if want.entry == self.entry && self.index(want.elem).is_some() { return want; }
        if self.controls().is_empty() { want } else { self.key(FIRST_CTL) }
    }
    fn seat(&self, _: GroupId, _: Placed, _: &Cx<'_, H>) -> FocusKey<u32> {
        // Litefin seats the page on its request control: the last of the row.
        self.key(FIRST_CTL + self.controls().len().saturating_sub(1) as u32)
    }
}

impl<H: ContentLike> Screen<H> for SeerrTitleScreen {
    fn name(&self) -> &'static str { crate::screens::registry::word::SEERR_TITLE }
    fn state(&self) -> &dyn LogicalState { self }
    fn crumb(&self, _: &Cx<'_, H>) -> Option<Cow<'_, str>> { None }
    fn prepare(&mut self, _: &mut Budget, _: &Cx<'_, H>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        theme::clear_to_page();
        let p = f.painter.alpha(f.page_alpha);
        use nj_platform::i18n::msg;
        match &self.load {
            Load::Loading => StatusOverlay::new(Rect::FULL, msg::seerr_title_loading_c(), StatusKind::Working).phase(f.cx.tick.ms)
                .draw(&Env::inert(), p),
            Load::Failed(e) => {
                let reason = std::ffi::CString::new(reason(*e)).unwrap_or_default();
                StatusOverlay::new(Rect::FULL, msg::seerr_title_failed_c(), StatusKind::Failed)
                    .page(crate::ui::icons::Icon::ServerBadgeMinus).reason(&reason).draw(&Env::inert(), p);
            }
            Load::Ready(t) => self.draw_title(f, p, t),
        }
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn as_any(&self) -> Option<&dyn std::any::Any> { Some(self) }
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> { Some(self) }
}

impl LogicalState for SeerrTitleScreen {
    fn write(&self, c: &mut Canon) {
        c.u32(self.entry.0).u32(self.instance.0).str(self.kind.wire()).u64(self.tmdb_id as u64);
        c.u32(match self.load { Load::Loading => 0, Load::Ready(_) => 1, Load::Failed(_) => 2 });
        c.bool(self.pending.is_some()).bool(self.requesting.is_some());
        c.option(self.outcome.map(|o| o.map_or_else(|e| e.code(), |_| "sent")), |c, s| { c.str(s); });
        for sp in &self.pop { c.f32(sp.pos).f32(sp.vel); }
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("seerrtitle entry={} tmdb={} ctls={}", self.entry.0, self.tmdb_id, self.controls().len()));
    }
}

// ---- the season picker ---------------------------------------------------------------------

/// The picker's surface argument: the page it reports to, the series, and the control it hangs
/// from (bit-preserving, as `VersionsArg::anchor`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct SeerrSeasonsArg {
    pub(crate) host: InstanceId,
    pub(crate) tmdb_id: i64,
    pub(crate) anchor: [u32; 4],
}

impl LogicalState for SeerrSeasonsArg {
    fn write(&self, c: &mut Canon) {
        c.u32(self.host.0).u64(self.tmdb_id as u64);
        for v in self.anchor { c.u32(v); }
    }
    fn probe(&self, out: &mut String) { out.push_str("seerr_seasons_arg"); }
}

/// What OK on a picker row does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pick {
    Toggle(i64),
    Confirm,
}

/// The confirm row's key: season numbers are 1 and up.
const CONFIRM: RowKey = RowKey(0);

/// **The picker's rows** (PURE): every season with its status, the ones still to ask for ticked
/// when chosen, the rest dimmed and inert; then the confirm row naming how many are chosen. A
/// read of the seasons that `failed` is a note saying why, with nothing to press.
pub(crate) fn picker_form(seasons: &[crate::seerr::models::SeasonRow], chosen: &[i64], failed: Option<SeerrError>)
    -> Form<u32, Pick, Infallible> {
    use nj_platform::i18n::msg;
    let mut sec = FormSection::new(msg::seerr_action_request_seasons());
    if let Some(e) = failed {
        return Form::new().section(sec.note(reason(e)));
    }
    for s in seasons {
        let open = matches!(s.status, MediaStatus::Unknown | MediaStatus::Deleted);
        let mut row = Row::new(s.name.clone()).server_label().checked(chosen.contains(&s.number)).value(status_word(s.status)).dim(!open);
        if s.episodes > 0 {
            row = row.detail(msg::seerr_seasons_episodes(s.episodes));
        }
        sec = sec.item_keyed(s.number as u32, RowKey(s.number as u32), RowKind::Choice, Pick::Toggle(s.number), row);
        sec = sec.disabled(!open);
    }
    let confirm = if chosen.is_empty() { Row::new(msg::seerr_seasons_choose()).dim(true) }
        else { Row::new(msg::seerr_seasons_confirm(chosen.len() as i64)) };
    sec = sec.item_keyed(0, CONFIRM, RowKind::Button, Pick::Confirm, confirm);
    sec = sec.disabled(chosen.is_empty());
    Form::new().section(sec)
}

pub(crate) struct SeerrSeasonsScreen {
    entry: EntryId,
    arg: SeerrSeasonsArg,
    pending: Option<Receiver<SeerrReply>>,
    /// The seasons could not be read: why.
    failed: Option<SeerrError>,
    seasons: Vec<crate::seerr::models::SeasonRow>,
    chosen: Vec<i64>,
    pub(crate) form: FormTable<u32, Pick, Infallible>,
}

impl SeerrSeasonsScreen {
    pub(crate) fn new(entry: EntryId, arg: SeerrSeasonsArg) -> Self {
        let mut s = Self { entry, arg, pending: None, failed: None, seasons: Vec::new(), chosen: Vec::new(),
            form: FormTable::new(crate::ui::table_screen::BAND_BASE) };
        s.form.table.compact = false;
        s.rebuild(None);
        s
    }

    fn rebuild(&mut self, keep: Option<u32>) {
        self.form.set(picker_form(&self.seasons, &self.chosen, self.failed), keep.as_ref());
    }

    pub(crate) fn frame(&self, measure: &dyn nj_machine::machine::Measure) -> Rect {
        use crate::ui::consts::{MARGIN_X, SCR_H, SCR_W};
        let [x, y, w, h] = self.arg.anchor.map(f32::from_bits);
        let a = Rect::new(x, y, w, h);
        let width = self.form.table.measured_width(measure).clamp(crate::ui::table::MENU_MIN_W, crate::ui::table::MENU_MAX_W);
        let edge = theme::space::XL;
        let h = self.form.table.measured_height().clamp(120.0, SCR_H - 2.0 * edge);
        let below = a.y + a.h + theme::space::MD;
        let y = if below + h <= SCR_H - edge { below } else { (a.y - theme::space::MD - h).max(edge) };
        Rect::new(a.x.clamp(MARGIN_X, (SCR_W - MARGIN_X - width).max(MARGIN_X)), y, width, h)
    }

    fn commit<H: AppLike>(&mut self, elem: u32, fx: &mut Effects<'_, H>) {
        let action = match self.form.index_of_key(RowKey(elem)).and_then(|i| self.form.activate(i)) {
            Some(crate::ui::form::Activation::Action(a)) => a,
            _ => return,
        };
        match action {
            Pick::Toggle(n) => {
                if let Some(at) = self.chosen.iter().position(|c| *c == n) { self.chosen.remove(at); } else { self.chosen.push(n); }
                self.chosen.sort_unstable();
                self.rebuild(Some(elem));
                fx.invalidate(Provenance::Input);
            }
            Pick::Confirm => {
                fx.push(Fx::Nav(NavOp::Dismiss(self.entry)));
                fx.push(Fx::Deliver(MachineId::Instance(self.arg.host), Delivery::Screen(ScreenEvent::App(
                    AppMsg::SeerrSeasonsChosen { tmdb_id: self.arg.tmdb_id, seasons: self.chosen.clone() }))));
            }
        }
    }
}

impl<H: AppLike<Memory = PageMemory>> Machine<H> for SeerrSeasonsScreen {
    type Ev = ScreenEvent<H>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        match ev {
            ScreenEvent::Mount => {
                let (reply, rx) = mpsc::channel();
                self.pending = Some(rx);
                fx.push(Fx::App(AppFx::SeerrCall { call: SeerrCall::Title { kind: MediaKind::Series, tmdb_id: self.arg.tmdb_id }, reply }));
            }
            ScreenEvent::Tick(t) => {
                let landed = match self.pending.as_ref().map(Receiver::try_recv) {
                    Some(Ok(SeerrReply::Title(Ok(title)))) => Some(Ok(title.seasons)),
                    Some(Ok(SeerrReply::Title(Err(e)))) => Some(Err(e)),
                    // A worker that went away answered nothing.
                    Some(Ok(_)) | Some(Err(TryRecvError::Disconnected)) => Some(Err(SeerrError::Unreachable)),
                    _ => None,
                };
                if let Some(landed) = landed {
                    self.pending = None;
                    fx.invalidate(Provenance::Landing(fx.from()));
                    match landed {
                        Ok(seasons) => {
                            self.seasons = seasons;
                            // Litefin opens with every season still to ask for chosen.
                            self.chosen = self.seasons.iter().filter(|s| matches!(s.status, MediaStatus::Unknown | MediaStatus::Deleted))
                                .map(|s| s.number).collect();
                            self.rebuild(None);
                            fx.push(Fx::Deliver(fx.from(), Delivery::Screen(ScreenEvent::Enter(Enter::Fresh {
                                focus: FocusTarget::ContainerGroup(GroupId(0)) }))));
                        }
                        Err(e) => {
                            self.failed = Some(e);
                            self.rebuild(None);
                        }
                    }
                }
                self.form.table.sel = cx.focus.current.filter(|k| k.entry == self.entry)
                    .and_then(|k| self.form.index_of_key(RowKey(k.elem))).map_or(self.form.table.sel, |i| i as i32);
                self.form.table.update(t.dt(), self.frame(cx.measure).h);
            }
            ScreenEvent::FocusMoved { to, .. } => {
                if let Some(i) = self.form.index_of_key(RowKey(to.elem)) { self.form.table.sel = i as i32; }
                fx.invalidate(Provenance::Input);
            }
            ScreenEvent::Activate(elem) => self.commit(*elem, fx),
            ScreenEvent::PressCommit(_) => {
                if let Some(key) = cx.focus.current { self.commit(key.elem, fx); }
            }
            ScreenEvent::Input(input) => match input.kind {
                InputKind::Key { key: Key::Back, edge: Edge::Down, .. } => fx.push(Fx::Nav(NavOp::Dismiss(self.entry))),
                _ => return Handled::No,
            },
            _ => return Handled::No,
        }
        Handled::Yes
    }
}

impl<H: AppLike<Memory = PageMemory>> Focusable<H> for SeerrSeasonsScreen {
    fn groups(&self, cx: &Cx<'_, H>, out: &mut Vec<GroupSpec>) {
        out.push(GroupSpec { id: GroupId(0), kind: GroupKind::Column, seat: Seat::Remembered, reachable: AxisMask::BOTH,
            edge: [EdgeRule::Stop; 4], extent: self.frame(cx.measure), len: self.form.focusable_len(), elem: ElemKind::Bare });
    }
    fn group_of(&self, elem: &u32, _: &Cx<'_, H>) -> Option<GroupId> {
        self.form.index_of_key(RowKey(*elem)).map(|_| GroupId(0))
    }
    fn neighbour(&self, key: FocusKey<u32>, dir: Dir, _: &Cx<'_, H>) -> Step<u32> {
        let delta = match dir {
            Dir::Up => -1,
            Dir::Down => 1,
            _ => return Step::Edge,
        };
        self.form.step_key(RowKey(key.elem), delta).map_or(Step::Edge, |k| Step::Move(FocusKey { entry: self.entry, elem: k.0 }))
    }
    fn place(&self, elem: &u32, cx: &Cx<'_, H>, _: At) -> Option<Placed> {
        let index = self.form.index_of_key(RowKey(*elem))?;
        let frame = self.frame(cx.measure);
        let rect = self.form.table.row_frame(frame, index as i32)?;
        Some(Placed { rect, rest_rect: rect, clip: frame, index: Some(index as u32) })
    }
    fn reconcile(&self, want: FocusKey<u32>, cx: &Cx<'_, H>) -> FocusKey<u32> {
        if self.group_of(&want.elem, cx).is_some() { want }
        else { FocusKey { entry: self.entry, elem: self.form.opening_key().map_or(0, |k| k.0) } }
    }
    fn seat(&self, _: GroupId, _: Placed, _: &Cx<'_, H>) -> FocusKey<u32> {
        FocusKey { entry: self.entry, elem: self.form.selected_key().or_else(|| self.form.opening_key()).map_or(0, |k| k.0) }
    }
}

impl LogicalState for SeerrSeasonsScreen {
    fn write(&self, c: &mut Canon) {
        self.arg.write(c);
        c.bool(self.pending.is_some());
        c.option(self.failed.map(SeerrError::code), |c, s| { c.str(s); });
        c.seq(self.seasons.len());
        for s in &self.seasons { c.u64(s.number as u64).u32(s.status as u32); }
        c.seq(self.chosen.len());
        for n in &self.chosen { c.u64(*n as u64); }
        c.u32(self.form.table.sel as u32);
    }
    fn probe(&self, out: &mut String) { out.push_str("seerrseasons"); }
}

impl<H: AppLike<Memory = PageMemory>> Screen<H> for SeerrSeasonsScreen {
    fn name(&self) -> &'static str { "seerrseasons" }
    fn state(&self) -> &dyn LogicalState { self }
    fn crumb(&self, _: &Cx<'_, H>) -> Option<Cow<'_, str>> { None }
    fn prepare(&mut self, _: &mut Budget, _: &Cx<'_, H>) {}
    fn scrim(&self) -> Scrim { Scrim::dim(theme::underlay::DIM_PANEL) }
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        let appear = f.page_alpha;
        let r = self.frame(f.measure);
        let p = f.painter.alpha(appear).translate(0.0, crate::ui::popover::Popover::RISE * (1.0 - appear));
        crate::ui::widgets::panel_ground(p, r, theme::radius::menu(), f.underlay);
        if self.pending.is_some() {
            crate::ui::widgets::Spinner::new(r.cx(), r.cy(), crate::ui::widgets::Spinner::R_PAGE).phase(f.cx.tick.ms).draw(&Env::inert(), p);
            return;
        }
        self.form.table.draw(p, r, f.measure);
        let hit = f.painter.alpha(appear);
        for index in 0..self.form.table.n_rows() as usize {
            let Some(elem) = self.form.key_at(index).map(|k| k.0) else { continue };
            if let Some(placed) = <Self as Focusable<H>>::place(self, &elem, f.cx, At::Drawn) {
                f.stop(hit, Stop { key: FocusKey { entry: self.entry, elem }, rect: placed.rect, rest_rect: placed.rest_rect,
                    clip: placed.clip, hover: Hover::Focus, activate: Activate::Immediate });
            }
        }
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
    fn as_any(&self) -> Option<&dyn std::any::Any> { Some(self) }
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> { Some(self) }
}

#[cfg(test)]
#[path = "seerr_title_tests.rs"]
mod tests;
