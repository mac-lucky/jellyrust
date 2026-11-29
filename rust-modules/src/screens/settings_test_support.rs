//! Shared fixtures and helpers for the `screens::settings` test modules split out below.
//!
//! **No SDL, no GL, no `Dispatcher`.** `RouteSurface` is generic over any `H: AppLike`
//! (`registry::AppLike`'s blanket impl), and `family::InnerHost` already satisfies that bound
//! — the exact fact that lets the Settings family mount its own pages a second time inside
//! the surface (§6.2). So a test here drives `RouteSurface` as `Machine<InnerHost>` directly,
//! with a hand-built `Cx`/`Effects` standing in for the outer dispatcher, and reads the
//! effects it emits — the same shape `ui/fixture.rs` and `containers/tests.rs` use, minus the
//! `Dispatcher` itself, which only `app/bridge.rs`'s `AppHost` can stand up (its `Arg` carries
//! the legacy `Route`, which this layer may not name). What this style CANNOT see is
//! anything the real focus ENGINE would do — a raw `Key::Down` here moves nothing, because
//! there is no engine in this harness to turn it into a `FocusMoved`; the tests below drive
//! the engine's own primitives (`FocusMoved`, `Activate`) directly instead, which is what
//! `bridge.rs`'s own `the_settings_surface_owns_input_and_walks_its_own_stack` cannot do from
//! outside `app/`, since it drives real keys through the real engine and never inspects a
//! `FocusKey` at all.

use super::*;
use crate::ui::fixture::FixtureMeasure;
// `By` is the odd one out and the split is deliberate rather than untidy: the other seven
// names really are `nj_machine::machine`'s, but `By` — how a focus move was CAUSED (a direction key,
// a pointer, a restore) — belongs to `ui::screen` beside `ScreenEvent::FocusMoved`, the only
// thing that carries one. Writing it as `nj_machine::machine::By` compiles nowhere and is invisible
// to every non-test gate, since this module is `cfg(test)`.
use nj_machine::machine::{Edge, FocusRead, InputEvent, InputKind, InputOwner, PressRead, Source};
use nj_machine::present::Present;

// A `static`, not a `const`: `Cx::measure` needs a genuine `&'static dyn Measure`, and a
// `static` gives one outright rather than leaning on constant-promotion rules at the borrow
// site inside `cx` below.
pub(super) static MEASURE: FixtureMeasure = FixtureMeasure;

pub(super) fn cx_with<'a>(
    focus: Option<FocusKey<u32>>,
    directory: crate::stores::browse::DirectoryView<'a>,
) -> Cx<'a, InnerHost> {
    Cx {
        views: directory,
        tick: Tick::default(),
        measure: &MEASURE,
        press: PressRead::default(),
        focus: FocusRead { current: focus , ..Default::default() },
        owner: InputOwner::Entry(EntryId(0)),
    }
}

pub(super) fn cx(focus: Option<FocusKey<u32>>) -> Cx<'static, InnerHost> {
    cx_with(focus, crate::stores::browse::DirectoryView::empty_for_test())
}

/// Step the surface once and return what it emitted, the way `RouteSurface::forward` would
/// hand effects up to whatever mounted it.
pub(super) fn step(
    s: &mut RouteSurface,
    ev: ScreenEvent<InnerHost>,
    focus: Option<FocusKey<u32>>,
) -> Vec<Stamped<InnerHost>> {
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
    let c = cx(focus);
    let _ = <RouteSurface as Machine<InnerHost>>::step(s, &ev, &c, &mut fx);
    out
}

pub(super) fn name(s: &RouteSurface) -> &'static str {
    <RouteSurface as Screen<InnerHost>>::name(s)
}

pub(super) struct DrawProbe {
    pub(super) id: u32,
    pub(super) seen: std::rc::Rc<std::cell::RefCell<Vec<(u32, crate::ui::screen::NavPresentation)>>>,
}

impl Machine<InnerHost> for DrawProbe {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, _: &Self::Ev, _: &Cx<'_, InnerHost>, _: &mut Effects<'_, InnerHost>) -> Handled {
        Handled::No
    }
}

impl Focusable<InnerHost> for DrawProbe {
    fn groups(&self, _: &Cx<'_, InnerHost>, _: &mut Vec<GroupSpec>) {}
    fn group_of(&self, _: &u32, _: &Cx<'_, InnerHost>) -> Option<GroupId> { None }
    fn neighbour(&self, _: FocusKey<u32>, _: Dir, _: &Cx<'_, InnerHost>) -> Step<u32> { Step::Edge }
    fn place(&self, _: &u32, _: &Cx<'_, InnerHost>, _: At) -> Option<Placed> { None }
    fn reconcile(&self, want: FocusKey<u32>, _: &Cx<'_, InnerHost>) -> FocusKey<u32> { want }
    fn seat(&self, _: GroupId, _: Placed, _: &Cx<'_, InnerHost>) -> FocusKey<u32> {
        panic!("draw-only probe cannot be seated")
    }
}

impl Screen<InnerHost> for DrawProbe {
    fn name(&self) -> &'static str { "draw-probe" }
    fn state(&self) -> &dyn LogicalState { &() }
    fn crumb(&self, _: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> { None }
    fn prepare(&mut self, _: &mut Budget, _: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        self.seen.borrow_mut().push((self.id, crate::ui::screen::NavPresentation {
            page_alpha: f.page_alpha,
            chrome_alpha: f.chrome_alpha,
            view_tab: f.view_tab,
            blur_amount: f.blur_amount,
        }));
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
}

/// **Tests mounting a real root or category page need a scratch session, because `rebuild` asks
/// whether this television is signed in and the row set DEPENDS ON THE ANSWER** - signed in, the
/// root lists Home, Details and Account, so the second category stops being Playback. Without the redirect that question is answered by whatever
/// `auth.json` happens to be on the machine running `make check`, so the two tests below that
/// press row 1 passed on a runner and failed on the maintainer's own Mac — a real signal that
/// reads exactly like flakiness. `session::TempSession` writes a file with no account token
/// and no dialable server, i.e. deterministically SIGNED OUT, which is the state the row
/// comments here already assume. The caller must hold `testlock::serial()` for its whole body
/// (the redirected path is a crate global); every test below takes it first.
pub(super) fn scratch_session(tag: &str) -> crate::catalog::session::TempSession {
    crate::catalog::session::TempSession::new(tag)
}

pub(super) fn multi_user_session(tag: &str) -> crate::catalog::session::TempSession {
    let t = crate::catalog::session::TempSession::new(tag);
    crate::catalog::session::save(&crate::catalog::session::Session {
        client_id: "cid-test".into(),
        account_token: "acct".into(),
        server: crate::catalog::session::ServerRef {
            address: "192.168.0.10".into(),
            port: 32400,
            token: "t".into(),
            ..Default::default()
        },
        user: crate::catalog::session::UserRef {
            uuid: "u-0".into(),
            token: "ut".into(),
            title: "Admin".into(),
            ..Default::default()
        },
        home_users: vec![
            crate::catalog::session::HomeUserRef {
                uuid: "u-0".into(),
                title: "Admin".into(),
                admin: true,
                ..Default::default()
            },
            crate::catalog::session::HomeUserRef {
                uuid: "u-1".into(),
                title: "Kid".into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    });
    t.watching("u-0");
    t
}

/// The focus element (the `RowKey` number) of a category's row on the root: rows are addressed by
/// identity, never by their position in the table.
pub(super) fn cat_key(c: SettingsCategory) -> u32 {
    c.key().0
}

/// The focus element of a category page's row. Not for `RowId::Plaintext` or `RowId::Ui`, whose
/// key is a base plus a position.
pub(super) fn row_key(id: RowId) -> u32 {
    id.key().0
}

/// A surface booted at `page` (its trail: root, then the category, then the page) and mounted.
pub(super) fn surface_at(page: SettingsPage) -> RouteSurface {
    let mut s = RouteSurface::new(EntryId(0), InstanceId(0), Family::Settings, page,
        crate::catalog_fetch::HubsSnapshot::empty_for_test().view());
    step(&mut s, ScreenEvent::Mount, None);
    s
}

/// `page` at rest, recorded: its primitives and text runs. With `row` (a UI preference row's
/// key) that row is focused and scrolled on screen first, drawing a frame after every tick as the
/// dispatcher does, since a table settles its scroll as it draws.
pub(super) fn recorded_page(page: SettingsPage, row: Option<&str>)
    -> (Vec<crate::ui::draw_census::Prim>, Vec<crate::ui::draw_census::TextRun>)
{
    let mut s = surface_at(page);
    settle(&mut s);
    let focus = row.map(|key| {
        let at = crate::screens::ui_pref_rows::UI_PREF_ROWS.iter().position(|r| r.key == key).expect("a UI preference row");
        FocusKey { entry: s.entry, elem: UI_KEY_BASE + at as u32 }
    });
    let c = cx(focus);
    if let Some(to) = focus {
        step(&mut s, ScreenEvent::FocusMoved { from: None, to, by: crate::ui::screen::By::Dir }, Some(to));
        for i in 1..120u32 {
            step(&mut s, ScreenEvent::Tick(Tick { ms: 20_000 + i * 16, dt_us: 16_000 }), Some(to));
            let mut f = DrawFrame::new(&c, Painter::recording());
            crate::ui::record_walk(|| <RouteSurface as Screen<InnerHost>>::draw(&mut s, &mut f));
        }
    }
    let mut runs = Vec::new();
    let prims = crate::ui::draw_census::capture_prims(|| {
        runs = crate::ui::draw_census::capture_runs(|| {
            let mut f = DrawFrame::new(&c, Painter::recording());
            crate::ui::record_walk(|| <RouteSurface as Screen<InnerHost>>::draw(&mut s, &mut f));
        });
    });
    (prims, runs)
}

/// Focus `elem` on the surface's top page and press OK on it, as the engine would.
pub(super) fn press(s: &mut RouteSurface, elem: u32) -> Vec<Stamped<InnerHost>> {
    let entry = s.entry;
    let to = FocusKey { entry, elem };
    step(s, ScreenEvent::FocusMoved { from: None, to, by: crate::ui::screen::By::Dir }, Some(to));
    step(s, ScreenEvent::Activate(elem), Some(to))
}

/// The focus target the surface's last re-seat asked for, among `out`.
pub(super) fn reseat_of(out: &[Stamped<InnerHost>]) -> Option<FocusTarget<u32>> {
    out.iter().find_map(|st| match &st.fx {
        Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus }))) => Some(*focus),
        _ => None,
    })
}

/// The element the surface's last re-seat named, when it named one.
pub(super) fn reseat_elem(out: &[Stamped<InnerHost>]) -> Option<FocusKey<u32>> {
    match reseat_of(out) {
        Some(FocusTarget::Elem(k)) => Some(k),
        _ => None,
    }
}

/// Run the push spring to rest on 16 ms frames — bounded, so a spring that never settles
/// fails the test rather than hanging the suite.
pub(super) fn settle(s: &mut RouteSurface) {
    for i in 1..600u32 {
        step(
            s,
            ScreenEvent::Tick(Tick {
                ms: i * 16,
                dt_us: 16_000,
            }),
            None,
        );
        if s.at_rest() {
            return;
        }
    }
    panic!("the push spring never settled");
}

/// A BACK press as the dispatcher delivers one. `at_edge` is `false` because this harness
/// has no engine to have produced an edge rule; the surface's arm is deliberately blind to
/// the flag (see its comment), so the two roads are one event here.
pub(super) fn back_key() -> ScreenEvent<InnerHost> {
    ScreenEvent::Input(InputEvent {
        at: Tick::default(),
        source: Source::Sdl,
        kind: InputKind::Key {
            key: Key::Back,
            sym: 0,
            wcode: 0,
            edge: Edge::Down,
            at_edge: false,
        },
    })
}

/// Hand the surface an effect the way an inner page's own `step` does — through `forward`,
/// the one seam every page emission crosses on its way up — and return what the surface
/// emitted outward. Driving `request` directly would test the guard and skip the road, and
/// the road is half the claim: the fix has to hold for a Pop that arrives from a page, not
/// only for one this file spells out.
pub(super) fn forwarded(s: &mut RouteSurface, fx: Fx<InnerHost>) -> Vec<Stamped<InnerHost>> {
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut sink = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
    let c = cx(None);
    s.forward(
        vec![Stamped {
            from: MachineId::Instance(InstanceId(1)),
            fx,
        }],
        &c,
        &mut sink,
    );
    out
}
