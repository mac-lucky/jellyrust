//! display-misc slice: **the screensaver** (`AppArg::Screensaver`), Litefin's `ScreensaverManager`
//! and its three plugins (`core/screensaver/*.js`, `styles/screensaver.css`). The loop pushes the
//! page after Settings > Display > Display time of no input, on any page but the player
//! (`app::screensaver`), and pops it on the next key or pointer move, which does nothing else.
//!
//! * **Backdrop**: up to 50 random films and series with a backdrop (`AppFx::Screensaver`, read on
//!   a worker), each for 10 s, crossfading over 1.5 s once the next one is resident (one whose
//!   picture fails, or is not there 10 s later, is passed over), dimmed by Backdrop dim level, under a bottom gradient with the title (its logo, Use Logo for Title) and
//!   catchphrase at the bottom left unless Hide title and catchphrase. Signed out, or a server with
//!   no backdrops, it is the logo style, as Litefin's falls back.
//! * **Logo**: the app's mark in the middle of black, swelling once every 3 s (the scale half of
//!   Litefin's `tada` keyframes, its interval and its 900 ms).
//! * **Black**: black.
//!
//! Between a crossfade's end and the next one the page reports no motion, so nothing is presented
//! (`nj_machine::idle`); the logo reports motion only during its 900 ms.
use std::borrow::Cow;
use std::cell::Cell;
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::catalog::session::ui_prefs::ScreensaverStyle;
use crate::screens::registry::{AppFx, AppLike};
use crate::ui::frame::Budget;
use crate::ui::screen::{At, Dir, DrawFrame, Focusable, GroupSpec, Placed, RenderStrategy, Screen, ScreenEvent, Step};
use crate::ui::{theme, Painter, Rect};
use nj_machine::machine::{Canon, Cx, Effects, EntryId, FocusKey, Fx, GroupId, Handled, LogicalState, Machine, MachineId};
use nj_machine::present::{PresentEvent, Provenance};

/// The page's heartbeat word.
pub(crate) const NAME: &str = "screensaver";
/// What the page records of itself (`screens::registry::SCREEN_SHAPES`).
pub(crate) const SHAPE: &str = "Screensaver{style:u8,slides:u32,at:u32,shown:bool}";

/// Litefin's slide time (`BackdropScreensaver`'s default 10 s) and crossfade (`screensaver.css`'s
/// `opacity 1.5s`).
pub(crate) const SLIDE_MS: u32 = 10_000;
pub(crate) const FADE_MS: u32 = 1_500;
/// Litefin's logo beat: an animation every 3 s, each 900 ms.
pub(crate) const BEAT_MS: u32 = 3_000;
pub(crate) const SWELL_MS: u32 = 900;

/// One backdrop slide, as the worker built it from the server's title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Slide {
    /// The server's raw id (`ServerId::raw`), which the art and logo are paths on.
    pub(crate) sid: u16,
    pub(crate) art: String,
    /// The key its clear logo is fetched by (`ui::tex::logo_src`).
    pub(crate) logo_rk: String,
    pub(crate) name: String,
    pub(crate) tagline: String,
}

/// Where a slide's picture is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Art {
    Ready,
    Coming,
    /// It failed (`ui::tex::failed_on`): it will not come.
    Failed,
}

/// The slideshow's clock: the slide up now, when it came up, the one it is fading in over, and
/// how many after it were passed over for the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) struct Show {
    pub(crate) at: usize,
    pub(crate) since: Option<u32>,
    pub(crate) from: Option<usize>,
    pub(crate) skip: usize,
}

impl Show {
    /// How far the current slide has faded in at `now`, 0 to 1 (0 before any is up).
    pub(crate) fn fade(&self, now: u32) -> f32 {
        self.since.map_or(0.0, |t| (now.wrapping_sub(t) as f32 / FADE_MS as f32).min(1.0))
    }

    /// Step to `now` over `n` slides, `art(i)` saying where slide `i`'s picture is: the first one
    /// comes up once it is ready, and each next one after [`SLIDE_MS`], when it is. A picture that
    /// failed, or is still not ready one more [`SLIDE_MS`] on, is passed over for the one after it,
    /// as Litefin's show moves on every interval whether its image loaded or not (once every other
    /// one is passed over, the next is the one up now). Answers whether the show moved on.
    pub(crate) fn step(&mut self, now: u32, n: usize, art: impl Fn(usize) -> Art) -> bool {
        if n == 0 {
            return false;
        }
        let Some(t) = self.since else {
            match art(self.at) {
                Art::Ready => self.since = Some(now),
                Art::Failed => self.at = (self.at + 1) % n,
                Art::Coming => {}
            }
            return self.since.is_some();
        };
        let held = now.wrapping_sub(t);
        if n < 2 || held < SLIDE_MS {
            return false;
        }
        let next = (self.at + 1 + self.skip) % n;
        match art(next) {
            Art::Ready => {
                *self = Self { at: next, since: Some(now), from: Some(self.at), skip: 0 };
                true
            }
            Art::Coming if held < SLIDE_MS * (2 + self.skip as u32) => false,
            Art::Coming | Art::Failed => {
                self.skip += 1;
                false
            }
        }
    }

    /// The slide whose picture to warm now: the next one once the current is up.
    pub(crate) fn wanted(&self, n: usize) -> Option<usize> {
        (n > 0).then(|| if self.since.is_some() { (self.at + 1 + self.skip) % n } else { self.at })
    }
}

/// The logo's scale `ms` after the page came up: Litefin's `tada` (1, .9, 1.1 and back to 1) for
/// [`SWELL_MS`] at the start of every [`BEAT_MS`], 1 between.
pub(crate) fn swell(ms: u32) -> f32 {
    let t = (ms % BEAT_MS) as f32 / SWELL_MS as f32;
    match t {
        t if t >= 1.0 => 1.0,
        t if t < 0.1 => 1.0 - t,
        t if t < 0.2 => 0.9,
        t if t < 0.3 => 0.9 + (t - 0.2) * 2.0,
        t if t < 0.9 => 1.1,
        t => 1.1 - (t - 0.9),
    }
}

pub(crate) struct ScreensaverScreen {
    entry: EntryId,
    style: ScreensaverStyle,
    /// Backdrop dim level, 0 to 0.9.
    dim: f32,
    hide_text: bool,
    use_logo: bool,
    slides: Vec<Slide>,
    load: Option<Receiver<Option<Vec<Slide>>>>,
    /// The backdrop list answered (empty: the logo style instead).
    answered: bool,
    show: Show,
    /// When the page came up (the logo's beat counts from it).
    began: Option<u32>,
    /// The app's mark, uploaded on the first draw that needs it and deleted with the page.
    icon: Cell<u32>,
}

impl ScreensaverScreen {
    pub(crate) fn new(entry: EntryId) -> Self {
        let p = crate::catalog::session::peek().ui_prefs.clone();
        Self { entry, style: p.screensaver_style, dim: f32::from(p.backdrop_dim.0) / 100.0, hide_text: p.backdrop_hide_text,
            use_logo: !p.backdrop_logo_off, slides: Vec::new(), load: None, answered: false, show: Show::default(),
            began: None, icon: Cell::new(0) }
    }

    /// The style drawn now: Backdrop needs its slides, and falls back to the logo without them.
    fn drawn_style(&self) -> ScreensaverStyle {
        match self.style {
            ScreensaverStyle::Backdrop if self.answered && self.slides.is_empty() => ScreensaverStyle::Logo,
            style => style,
        }
    }

    fn tick<H: AppLike>(&mut self, now: u32, fx: &mut Effects<'_, H>) {
        self.tick_with(now, fx, |s| match crate::ui::tex::peek_wh_on(s.sid, &s.art, 1920, 1080, false).0 {
            0 if crate::ui::tex::failed_on(s.sid, &s.art, 1920, 1080, false) => Art::Failed,
            0 => Art::Coming,
            _ => Art::Ready,
        });
    }

    /// [`Self::tick`] with `art` saying where a slide's picture is.
    fn tick_with<H: AppLike>(&mut self, now: u32, fx: &mut Effects<'_, H>, art: impl Fn(&Slide) -> Art) {
        let began = *self.began.get_or_insert(now);
        if let Some(receipt) = &self.load {
            match receipt.try_recv() {
                Ok(answer) => {
                    self.slides = answer.unwrap_or_default();
                    self.answered = true;
                    self.load = None;
                    fx.invalidate(Provenance::Landing(MachineId::Session));
                }
                Err(TryRecvError::Disconnected) => {
                    self.answered = true;
                    self.load = None;
                    fx.invalidate(Provenance::Landing(MachineId::Session));
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        match self.drawn_style() {
            ScreensaverStyle::Backdrop => {
                let n = self.slides.len();
                if let Some(i) = self.show.wanted(n) {
                    let s = &self.slides[i];
                    crate::ui::tex::warm_on(s.sid, &s.art, 1920, 1080, false);
                }
                let slides = &self.slides;
                if self.show.step(now, n, |i| art(&slides[i])) {
                    fx.invalidate(Provenance::Resource(nj_machine::present::ResourceKind::Texture));
                }
                if self.show.since.is_some() && self.show.fade(now) < 1.0 {
                    fx.note(PresentEvent::Motion);
                }
            }
            ScreensaverStyle::Logo if (now.wrapping_sub(began) % BEAT_MS) < SWELL_MS => fx.note(PresentEvent::Motion),
            ScreensaverStyle::Logo | ScreensaverStyle::Black => {}
        }
    }

    fn draw_slide(&self, p: Painter, i: usize, alpha: f32) {
        let s = &self.slides[i];
        let (tex, w, h) = crate::ui::widgets::resolve_tex_wh_on(s.sid, &s.art, 1920, 1080, 0);
        if tex != 0 {
            p.tex_uv(tex, nj_gfx::gfx::UV_FULL, Rect::FULL.cover(w, h), 0.0, theme::with_a(theme::TINT_WHITE, alpha));
        }
    }

    /// The title block of slide `i` at the bottom left: its logo (or name) over its catchphrase.
    fn draw_title(&self, p: Painter, i: usize, measure: &dyn nj_machine::machine::Measure) {
        use crate::ui::consts::SCR_H;
        let s = &self.slides[i];
        let (x, w) = (40.0, crate::ui::consts::SCR_W - 80.0);
        let mut bottom = SCR_H - 40.0;
        if !s.tagline.is_empty() {
            let sz = theme::size::lf::S20;
            let line = measure.fit_line(&s.tagline, w, sz, false);
            let lh = 28.0;
            p.text(line.as_ptr(), x, nj_gfx::text::text_vcenter_y(sz, 0, bottom - lh * 0.5), sz,
                theme::with_a(theme::TINT_WHITE, 0.8), 0, 0);
            bottom -= lh + 5.0;
        }
        bottom -= 8.0;
        let logo = (self.use_logo && !s.logo_rk.is_empty()).then(|| crate::ui::tex::logo_src(s.sid, &s.logo_rk)).flatten();
        match logo {
            Some((tex, lw, lh)) if lw > 0.0 && lh > 0.0 => {
                let k = (500.0 / lw).min(180.0 / lh);
                let (dw, dh) = (lw * k, lh * k);
                p.tex(tex, Rect::new(x, bottom - dh, dw, dh), 0.0, theme::TINT_WHITE);
            }
            _ => {
                let sz = theme::size::TITLE;
                let line = measure.fit_line(&s.name, w, sz, true);
                p.text(line.as_ptr(), x, nj_gfx::text::text_vcenter_y(sz, 1, bottom - 24.0), sz, theme::TINT_WHITE, 0, 1);
            }
        }
    }

    fn icon_tex(&self) -> u32 {
        if self.icon.get() == 0 {
            // JellyRust's own app icon, as the rail draws it
            const ICON: &[u8] = include_bytes!("../../../pkg/icon.png");
            if let Some((w, h, px)) = nj_gfx::img::img_decode_owned(ICON) {
                self.icon.set(nj_gfx::gfx::upload_rgba(0, w as i32, h as i32, px.as_ptr()));
            }
        }
        self.icon.get()
    }
}

impl Drop for ScreensaverScreen {
    fn drop(&mut self) {
        if self.icon.get() != 0 {
            nj_gfx::gfx::delete_tex(self.icon.get());
        }
    }
}

impl<H: AppLike> Machine<H> for ScreensaverScreen {
    type Ev = ScreenEvent<H>;
    fn step(&mut self, ev: &Self::Ev, _cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        match ev {
            ScreenEvent::Mount => {
                if self.style == ScreensaverStyle::Backdrop && self.load.is_none() && !self.answered {
                    let (reply, receipt) = std::sync::mpsc::channel();
                    self.load = Some(receipt);
                    fx.push(Fx::App(AppFx::Screensaver { reply }));
                }
                Handled::Yes
            }
            ScreenEvent::Tick(t) => {
                self.tick(t.ms, fx);
                Handled::Yes
            }
            // Every key and click is the loop's (`app::screensaver` dismisses the page on it before
            // it reaches here); anything that still arrives is eaten, never acted on.
            ScreenEvent::Input(_) | ScreenEvent::Activate(_) | ScreenEvent::PressCommit(_) | ScreenEvent::PressHold(_) => Handled::Yes,
            _ => Handled::No,
        }
    }
}

/// No focusable element: the page has nothing to choose.
impl<H: AppLike> Focusable<H> for ScreensaverScreen {
    fn groups(&self, _cx: &Cx<'_, H>, _out: &mut Vec<GroupSpec>) {}
    fn group_of(&self, _key: &u32, _cx: &Cx<'_, H>) -> Option<GroupId> {
        None
    }
    fn neighbour(&self, _key: FocusKey<u32>, _dir: Dir, _cx: &Cx<'_, H>) -> Step<u32> {
        Step::Edge
    }
    fn place(&self, _key: &u32, _cx: &Cx<'_, H>, _at: At) -> Option<Placed> {
        None
    }
    fn reconcile(&self, want: FocusKey<u32>, _cx: &Cx<'_, H>) -> FocusKey<u32> {
        want
    }
    fn seat(&self, _g: GroupId, _from: Placed, _cx: &Cx<'_, H>) -> FocusKey<u32> {
        FocusKey { entry: self.entry, elem: 0 }
    }
}

impl LogicalState for ScreensaverScreen {
    fn write(&self, c: &mut Canon) {
        c.u8(self.style as u8).u32(self.slides.len() as u32).u32(self.show.at as u32).bool(self.show.since.is_some());
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("screensaver style={:?} slides={} at={}", self.drawn_style(), self.slides.len(), self.show.at));
    }
}

impl<H: AppLike> Screen<H> for ScreensaverScreen {
    fn name(&self) -> &'static str { NAME }
    fn state(&self) -> &dyn LogicalState { self }
    fn crumb(&self, _cx: &Cx<'_, H>) -> Option<Cow<'_, str>> { None }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, H>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        let p = f.painter.alpha(f.page_alpha);
        let now = f.cx.tick.ms;
        p.rect(Rect::FULL, 0.0, theme::scrim_black(1.0), theme::scrim_black(1.0), 0.0);
        match self.drawn_style() {
            ScreensaverStyle::Black => {}
            ScreensaverStyle::Logo => {
                let tex = self.icon_tex();
                if tex != 0 {
                    let s = 80.0 * swell(now.wrapping_sub(self.began.unwrap_or(now)));
                    let c = (crate::ui::consts::SCR_W * 0.5, crate::ui::consts::SCR_H * 0.5);
                    p.tex(tex, Rect::new(c.0 - s * 0.5, c.1 - s * 0.5, s, s), theme::radius::base(), theme::TINT_WHITE);
                }
            }
            ScreensaverStyle::Backdrop => {
                if self.show.since.is_none() {
                    return;
                }
                let t = self.show.fade(now);
                if let Some(from) = self.show.from.filter(|_| t < 1.0) {
                    self.draw_slide(p, from, 1.0);
                }
                self.draw_slide(p, self.show.at, t);
                if self.dim > 0.0 {
                    p.rect(Rect::FULL, 0.0, theme::scrim_black(self.dim), theme::scrim_black(self.dim), 0.0);
                }
                let half = crate::ui::consts::SCR_H * 0.5;
                p.rect(Rect::new(0.0, half, crate::ui::consts::SCR_W, half), 0.0, theme::scrim_black(0.0), theme::scrim_black(0.8), 0.0);
                if !self.hide_text {
                    self.draw_title(p.alpha(t), self.show.at, f.measure);
                }
            }
        }
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn as_any(&self) -> Option<&dyn std::any::Any> { Some(self) }
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> { Some(self) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first slide comes up once its picture is resident, holds for 10 s, and gives way to the
    /// next only once that one is resident too, crossfading over 1.5 s; between crossfades the
    /// show does not move.
    #[test]
    fn the_slides_crossfade_every_ten_seconds_once_the_next_is_resident() {
        let ready = |_| Art::Ready;
        let mut show = Show::default();
        assert!(!show.step(0, 3, |_| Art::Coming), "nothing up before the first picture");
        assert_eq!(show.wanted(3), Some(0));
        assert!(show.step(100, 3, ready));
        assert_eq!((show.at, show.since, show.from), (0, Some(100), None));
        assert_eq!(show.wanted(3), Some(1), "the next one warms while this one shows");
        assert_eq!(show.fade(100 + FADE_MS / 2), 0.5);
        assert_eq!(show.fade(100 + FADE_MS), 1.0);
        assert!(!show.step(100 + SLIDE_MS - 1, 3, ready), "a slide holds 10 s");
        assert!(!show.step(100 + SLIDE_MS, 3, |i| if i == 1 { Art::Coming } else { Art::Ready }), "the next waits for its picture");
        assert!(show.step(100 + SLIDE_MS + 500, 3, ready));
        assert_eq!((show.at, show.from), (1, Some(0)));
        for at in [2, 0] {
            let since = show.since.unwrap();
            assert!(show.step(since + SLIDE_MS, 3, ready));
            assert_eq!(show.at, at, "round the list");
        }
        let mut one = Show::default();
        assert!(one.step(0, 1, ready));
        assert!(!one.step(SLIDE_MS * 3, 1, ready), "one slide stays");
        assert!(!Show::default().step(0, 0, ready));
    }

    /// A picture that never comes does not hold the show: a failed one is passed over at once, the
    /// first slide's as much as a later one's, and one still not there a slide's time after it was
    /// due is passed over too, as Litefin's show moves on every interval. With every other one
    /// failed, the slide up now comes round again.
    #[test]
    fn a_picture_that_never_comes_is_passed_over() {
        let mut show = Show::default();
        let first_fails = |i| if i == 0 { Art::Failed } else { Art::Ready };
        assert!(!show.step(0, 3, first_fails), "the first fails");
        assert_eq!(show.wanted(3), Some(1), "and the next is asked for");
        assert!(show.step(16, 3, first_fails));
        assert_eq!(show.at, 1);
        let t = show.since.unwrap();
        let two_fails = |i| if i == 2 { Art::Failed } else { Art::Ready };
        assert!(!show.step(t + SLIDE_MS, 3, two_fails), "the next one fails");
        assert_eq!(show.wanted(3), Some(0), "the one after it is asked for");
        assert!(show.step(t + SLIDE_MS + 16, 3, two_fails));
        assert_eq!((show.at, show.from, show.skip), (0, Some(1), 0), "and comes up");
        let t = show.since.unwrap();
        let stuck = |i| if i == 1 { Art::Coming } else { Art::Ready };
        assert!(!show.step(t + 2 * SLIDE_MS - 1, 3, stuck), "a slow one gets one more slide's time");
        assert!(!show.step(t + 2 * SLIDE_MS, 3, stuck), "then it is passed over");
        assert!(show.step(t + 2 * SLIDE_MS + 16, 3, stuck));
        assert_eq!(show.at, 2);
        let t = show.since.unwrap();
        let only_this = |i| if i == 2 { Art::Ready } else { Art::Failed };
        assert!(!show.step(t + SLIDE_MS, 3, only_this) && !show.step(t + SLIDE_MS + 16, 3, only_this));
        assert!(show.step(t + SLIDE_MS + 32, 3, only_this), "every other failed: this one again");
        assert_eq!((show.at, show.skip), (2, 0));
    }

    /// The page asks for frames only while something moves: the logo through its 900 ms each beat
    /// and never between, Black never, a backdrop show through each 1.5 s crossfade and never for
    /// the rest of its 10 s, and with nothing resident not at all.
    #[test]
    fn the_page_is_quiet_between_its_animations() {
        use crate::screens::registry::{AppMsg, PageMemory};
        use nj_machine::machine::Host;
        use nj_machine::present::Present;
        #[derive(Clone)]
        struct Arg;
        impl LogicalState for Arg {
            fn write(&self, _: &mut Canon) {}
            fn probe(&self, _: &mut String) {}
        }
        impl crate::ui::screen::ScreenArg for Arg {
            fn chrome(&self) -> nj_machine::machine::Chrome { nj_machine::machine::Chrome::None }
            fn id(&self) -> nj_machine::machine::ScreenId { nj_machine::machine::ScreenId(1) }
            fn title(&self) -> Option<&str> { None }
            fn same_instance(&self, _: &Self) -> bool { true }
        }
        struct Fixture;
        impl Host for Fixture {
            type Arg = Arg;
            type Fx = AppFx;
            type Msg = AppMsg;
            type Elem = u32;
            type Views<'a> = ();
            type Init = Arg;
            type Memory = PageMemory;
        }
        let moved_with = |s: &mut ScreensaverScreen, now: u32, art: fn(&Slide) -> Art| {
            let (mut out, mut present) = (Vec::new(), Present::new());
            present.take(now);
            s.tick_with::<Fixture>(now, &mut Effects::new(&mut out, MachineId::Instance(nj_machine::machine::InstanceId(1)), &mut present), art);
            present.take(now)
        };
        let moved = |s: &mut ScreensaverScreen, now: u32| moved_with(s, now, |_| Art::Coming);
        let mut logo = ScreensaverScreen::new(EntryId(1));
        logo.style = ScreensaverStyle::Logo;
        assert!(moved(&mut logo, 10_000), "the first beat");
        assert!(moved(&mut logo, 10_000 + SWELL_MS - 1));
        assert!(!moved(&mut logo, 10_000 + SWELL_MS), "still after it");
        assert!(!moved(&mut logo, 10_000 + BEAT_MS - 1));
        assert!(moved(&mut logo, 10_000 + BEAT_MS), "the next beat");
        let mut black = ScreensaverScreen::new(EntryId(1));
        black.style = ScreensaverStyle::Black;
        assert!((0..20).all(|i| !moved(&mut black, i * 700)), "black never moves");
        let slide = |art: &str| Slide { sid: 0, art: art.into(), logo_rk: String::new(), name: "A".into(), tagline: String::new() };
        let mut backdrop = ScreensaverScreen::new(EntryId(1));
        backdrop.style = ScreensaverStyle::Backdrop;
        backdrop.answered = true;
        backdrop.slides = vec![slide("/library/metadata/1/art/x"), slide("/library/metadata/2/art/y")];
        assert!((0..20).all(|i| !moved(&mut backdrop, i * 700)), "no picture, no crossfade");
        let ready = |_: &Slide| Art::Ready;
        let t = 20_000;
        assert!(moved_with(&mut backdrop, t, ready), "the first slide fades in");
        assert!(moved_with(&mut backdrop, t + FADE_MS - 1, ready));
        assert!((FADE_MS..SLIDE_MS).step_by(250).all(|ms| !moved_with(&mut backdrop, t + ms, ready)),
            "quiet once it is in, for the rest of its 10 s");
        assert!(moved_with(&mut backdrop, t + SLIDE_MS, ready), "the crossfade to the next");
        assert_eq!(backdrop.show.at, 1);
        assert!(moved_with(&mut backdrop, t + SLIDE_MS + FADE_MS - 1, ready));
        assert!(!moved_with(&mut backdrop, t + SLIDE_MS + FADE_MS, ready), "and quiet again after it");
        let mut empty = ScreensaverScreen::new(EntryId(1));
        empty.answered = true;
        assert_eq!(empty.drawn_style(), ScreensaverStyle::Logo, "no backdrops: the logo, as Litefin's falls back");
    }

    /// The logo swells for 900 ms at the start of every 3 s (Litefin's tada scale: .9, 1.1, back
    /// to 1) and is still between beats.
    #[test]
    fn the_logo_swells_once_a_beat_and_rests_between() {
        assert_eq!(swell(0), 1.0);
        assert!((swell(SWELL_MS * 15 / 100) - 0.9).abs() < 1e-6);
        assert!((swell(SWELL_MS / 2) - 1.1).abs() < 1e-6);
        assert!((swell(SWELL_MS - 1) - 1.0).abs() < 0.01);
        for ms in [SWELL_MS, BEAT_MS / 2, BEAT_MS - 1] {
            assert_eq!(swell(ms), 1.0, "still at {ms}");
        }
        assert_eq!(swell(BEAT_MS + SWELL_MS / 2), swell(SWELL_MS / 2), "every beat alike");
    }
}
