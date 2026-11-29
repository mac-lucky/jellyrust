//! The Discover page against a fake client: the page's `SeerrCall`s are answered by the test.
use super::*;
use crate::screens::registry::{AppMsg, ContentArg, PageMemory};
use crate::seerr::models::{MediaKind, MediaStatus};
use crate::seerr::SeerrError;
use crate::ui::fixture::FixtureMeasure;
use nj_machine::machine::{By, FocusRead, Host, InputOwner, PressRead, Stamped};
use nj_machine::present::Present;

#[derive(Clone)]
struct Arg;
impl LogicalState for Arg {
    fn write(&self, _: &mut Canon) {}
    fn probe(&self, _: &mut String) {}
}
impl crate::ui::screen::ScreenArg for Arg {
    fn chrome(&self) -> nj_machine::machine::Chrome { nj_machine::machine::Chrome::TabBar }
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

const ENTRY: EntryId = EntryId(50);
const INSTANCE: InstanceId = InstanceId(51);

fn cx(focus: Option<u32>) -> Cx<'static, Fixture> {
    Cx { views: (), tick: Tick::default(), measure: &FixtureMeasure,
        focus: FocusRead { current: focus.map(|elem| FocusKey { entry: ENTRY, elem }), ..Default::default() },
        press: PressRead::default(), owner: InputOwner::Entry(ENTRY) }
}

fn deliver(s: &mut DiscoverScreen, focus: Option<u32>, ev: ScreenEvent<Fixture>) -> (Vec<Stamped<Fixture>>, bool) {
    let mut out = Vec::new();
    let mut present = Present::new();
    present.take(0);
    {
        let mut fx = Effects::new(&mut out, MachineId::Instance(INSTANCE), &mut present);
        Machine::<Fixture>::step(s, &ev, &cx(focus), &mut fx);
    }
    (out, present.take(1))
}

fn tick(i: u32) -> Tick { Tick { ms: i * 16, dt_us: 16_667 } }

/// The Discover calls a step made, with their reply channels.
fn calls(out: Vec<Stamped<Fixture>>) -> Vec<(DiscoverList, u32, mpsc::Sender<SeerrReply>)> {
    out.into_iter().filter_map(|st| match st.fx {
        Fx::App(AppFx::SeerrCall { call: SeerrCall::Discover { list, page }, reply }) => Some((list, page, reply)),
        _ => None,
    }).collect()
}

fn card(kind: MediaKind, id: i64) -> Card {
    Card { kind, tmdb_id: id, title: format!("stitle{id}"), year: "2026".into(), poster: Some(format!("https://image.tmdb.org/t/p/w342/p{id}.jpg")),
        status: MediaStatus::Unknown, jellyfin_id: None }
}

fn page(list: DiscoverList, page: u32, n: i64) -> SeerrReply {
    let kind = if matches!(list, DiscoverList::PopularSeries | DiscoverList::UpcomingSeries) { MediaKind::Series } else { MediaKind::Movie };
    let base = list as i64 * 10_000 + page as i64 * 100;
    SeerrReply::Page(Ok((page, 3, (0..n).map(|i| card(kind, base + i)).collect())))
}

/// Mount and answer every row's first page with `n` cards.
fn mounted(n: i64) -> DiscoverScreen {
    let mut s = DiscoverScreen::new(ENTRY, INSTANCE);
    let (out, _) = deliver(&mut s, None, ScreenEvent::Mount);
    for (list, p, reply) in calls(out) { reply.send(page(list, p, n)).unwrap(); }
    deliver(&mut s, None, ScreenEvent::Tick(tick(1)));
    s
}

fn reseat(out: &[Stamped<Fixture>]) -> Option<GroupId> {
    out.iter().find_map(|st| match &st.fx {
        Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(g) }))) => Some(*g),
        _ => None,
    })
}

/// Litefin's built-in rows in its order, each asked for page 1, under Litefin's titles; the rows
/// stand on Litefin's Home grid: the first line box at 40, the heading at x=160 with its cap 13
/// into the box, the first picture at x=178, 92 below the row top, one shelf pitch apart.
#[test]
fn the_rows_are_litefins_in_its_order_and_place() {
    let _serial = nj_base::testlock::serial();
    let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    let mut s = DiscoverScreen::new(ENTRY, INSTANCE);
    let (out, _) = deliver(&mut s, None, ScreenEvent::Mount);
    let asked: Vec<_> = calls(out).into_iter().map(|(list, p, _)| (list, p)).collect();
    assert_eq!(asked, DiscoverList::ROWS.map(|l| (l, 1)));
    assert_eq!(DiscoverList::ROWS, [DiscoverList::Trending, DiscoverList::PopularMovies, DiscoverList::UpcomingMovies,
        DiscoverList::PopularSeries, DiscoverList::UpcomingSeries]);
    assert_eq!(DiscoverList::ROWS.map(|l| title(l).to_str().unwrap()),
        ["Trending", "Popular movies", "Upcoming movies", "Popular series", "Upcoming series"]);
    let s = mounted(4);
    assert_eq!((heading_x(), s.row_top(0) + HEADING_CAP), (160.0, 53.0));
    let first = s.tile_rect(0, 0, At::SpringTarget);
    assert_eq!((first.x, first.y), (178.0, 132.0));
    assert_eq!(s.tile_rect(0, 1, At::SpringTarget).x, 178.0 + 264.0, "the classic 264 pitch");
    assert_eq!(s.row_top(1) - s.row_top(0), ROW_PITCH);
}

/// The first landing seats focus on the first row; a row with no titles is left out and the
/// rows close up; UP/DOWN link only the rows shown.
#[test]
fn the_first_row_takes_focus_and_an_empty_row_leaves_the_page() {
    let _serial = nj_base::testlock::serial();
    let mut s = DiscoverScreen::new(ENTRY, INSTANCE);
    let (out, _) = deliver(&mut s, None, ScreenEvent::Mount);
    for (list, p, reply) in calls(out) {
        let n = if list == DiscoverList::PopularMovies { 0 } else { 3 };
        reply.send(page(list, p, n)).unwrap();
    }
    let (out, _) = deliver(&mut s, None, ScreenEvent::Tick(tick(1)));
    assert_eq!(reseat(&out), Some(group(0)));
    let shown: Vec<_> = s.shown().collect();
    assert_eq!(shown, [0, 2, 3, 4], "Popular movies is empty and absent");
    assert_eq!(s.row_top(2), TOP + ROW_PITCH, "the rows close up");
    let mut links = Vec::new();
    Screen::<Fixture>::links(&s, &mut links);
    assert_eq!(links[0], Link { from: group(0), dir: Dir::Down, to: group(2) });
    let (out, _) = deliver(&mut s, Some(elem(0, 0)), ScreenEvent::Tick(tick(2)));
    assert_eq!(reseat(&out), None, "a later landing does not re-seat");
}

/// Rows answer in any order but appear top-down: a row waits for every row above it, so nothing
/// already drawn is pushed down by a landing, and focus seats on the first row once it is there.
#[test]
fn a_row_that_answers_early_waits_for_the_rows_above_it() {
    let _serial = nj_base::testlock::serial();
    let mut s = DiscoverScreen::new(ENTRY, INSTANCE);
    let (out, _) = deliver(&mut s, None, ScreenEvent::Mount);
    let mut replies: Vec<_> = calls(out).into_iter().map(|(l, p, r)| (l, p, Some(r))).collect();
    let mut answer = |i: usize, s: &mut DiscoverScreen| {
        let (list, p, reply) = &mut replies[i];
        reply.take().unwrap().send(page(*list, *p, 3)).unwrap();
        deliver(s, None, ScreenEvent::Tick(tick(i as u32 + 1))).0
    };
    let out = answer(2, &mut s);
    assert_eq!(s.shown().count(), 0, "Upcoming movies waits for the rows above it");
    assert_eq!(reseat(&out), None);
    let out = answer(0, &mut s);
    assert_eq!(s.shown().collect::<Vec<_>>(), [0]);
    assert_eq!(reseat(&out), Some(group(0)), "the first row seats focus");
    let top = s.tile_rect(0, 0, At::SpringTarget);
    answer(1, &mut s);
    assert_eq!(s.shown().collect::<Vec<_>>(), [0, 1, 2], "the rows below join, in order");
    assert_eq!(s.tile_rect(0, 0, At::SpringTarget).y, top.y, "the first row did not move");
}

/// **Paging**: focus within `AHEAD` cards of a row's end asks for its next page, once; the page
/// lands at the row's end, and nothing on screen moves: every card keeps its element and its
/// rect, the focused card included, even where the row's scroll was held at its end.
#[test]
fn a_page_lands_at_the_rows_end_and_moves_nothing_on_screen() {
    let _serial = nj_base::testlock::serial();
    let mut s = mounted(20);
    let near_end = elem(0, 20 - AHEAD);
    deliver(&mut s, None, ScreenEvent::FocusMoved { from: None, to: FocusKey { entry: ENTRY, elem: near_end }, by: By::Dir });
    let (out, _) = deliver(&mut s, Some(near_end), ScreenEvent::Tick(tick(2)));
    let asked = calls(out);
    assert_eq!(asked.iter().map(|(l, p, _)| (*l, *p)).collect::<Vec<_>>(), [(DiscoverList::Trending, 2)]);
    let (_, _, reply) = asked.into_iter().next().unwrap();
    let (out, _) = deliver(&mut s, Some(near_end), ScreenEvent::Tick(tick(3)));
    assert!(calls(out).is_empty(), "one page in flight at a time");
    // The very last card, where the scroll is held at the row's end, is the hard case.
    let last = elem(0, 19);
    deliver(&mut s, Some(near_end), ScreenEvent::FocusMoved { from: None, to: FocusKey { entry: ENTRY, elem: last }, by: By::Dir });
    for i in 4..200 { deliver(&mut s, Some(last), ScreenEvent::Tick(tick(i))); }
    let before: Vec<Rect> = (0..20).map(|c| s.tile_rect(0, c, At::Drawn)).collect();
    let scroll = s.rows[0].motion.scroll_x();
    reply.send(page(DiscoverList::Trending, 2, 20)).unwrap();
    for i in 200..400 { deliver(&mut s, Some(last), ScreenEvent::Tick(tick(i))); }
    assert_eq!(s.rows[0].cards.len(), 40, "page 2 appended");
    assert_eq!(s.rows[0].page, 2);
    assert_eq!(s.rows[0].motion.scroll_x(), scroll, "the focused row did not slide");
    let after: Vec<Rect> = (0..20).map(|c| s.tile_rect(0, c, At::Drawn)).collect();
    assert_eq!(before.iter().map(|r| (r.x, r.y)).collect::<Vec<_>>(), after.iter().map(|r| (r.x, r.y)).collect::<Vec<_>>());
    assert_eq!(s.index(last), Some((0, 19)), "the card keeps its element");
    // The next move re-reads the row's length: RIGHT walks on into page 2.
    assert!(matches!(Focusable::<Fixture>::neighbour(&s, FocusKey { entry: ENTRY, elem: last }, Dir::Right, &cx(None)),
        Step::Move(k) if k.elem == elem(0, 20)));
}

/// A row stops paging at its last page, and a failed page keeps the cards it has.
#[test]
fn paging_stops_at_the_last_page_and_a_failure_keeps_the_row() {
    let _serial = nj_base::testlock::serial();
    let mut s = mounted(5);
    s.rows[0].pages = 1;
    let (out, _) = deliver(&mut s, Some(elem(0, 4)), ScreenEvent::Tick(tick(2)));
    assert!(calls(out).is_empty(), "page 1 of 1: nothing more to ask");
    let (out, _) = deliver(&mut s, Some(elem(1, 4)), ScreenEvent::Tick(tick(3)));
    let (_, _, reply) = calls(out).into_iter().next().expect("row 1 has three pages");
    reply.send(SeerrReply::Page(Err(SeerrError::Unreachable))).unwrap();
    deliver(&mut s, Some(elem(1, 4)), ScreenEvent::Tick(tick(4)));
    assert_eq!(s.rows[1].cards.len(), 5, "the row keeps what it had");
    let (out, _) = deliver(&mut s, Some(elem(1, 4)), ScreenEvent::Tick(tick(5)));
    assert!(calls(out).is_empty(), "and stops asking");
}

/// OK on a card Seerr has in the library (with its Jellyfin id) opens the Jellyfin detail page;
/// any other card, the Seerr detail page.
#[test]
fn ok_opens_the_library_title_on_jellyfin_and_any_other_on_seerr() {
    let _serial = nj_base::testlock::serial();
    let mut s = mounted(3);
    let jf = "0000000000066".to_owned() + &"0".repeat(19);
    s.rows[0].cards[0].status = MediaStatus::Available;
    s.rows[0].cards[0].jellyfin_id = Some(jf.clone());
    s.rows[0].cards[1].status = MediaStatus::PartiallyAvailable;
    s.rows[0].cards[2].status = MediaStatus::Pending;
    s.rows[0].cards[2].jellyfin_id = Some(jf.clone());
    let push = |s: &mut DiscoverScreen, c: usize| {
        let (out, _) = deliver(s, None, ScreenEvent::Activate(elem(0, c)));
        out.into_iter().find_map(|st| match st.fx { Fx::App(AppFx::Content(ContentReq::Push(arg))) => Some(arg), _ => None })
    };
    assert_eq!(push(&mut s, 0), Some(ContentArg::Detail { sid: crate::catalog::current_server(), rk: crate::jf::ids::rating_key(&jf) }));
    let id1 = s.rows[0].cards[1].tmdb_id;
    assert_eq!(push(&mut s, 1), Some(ContentArg::Seerr { kind: MediaKind::Movie, tmdb_id: id1 }), "no Jellyfin id");
    let id2 = s.rows[0].cards[2].tmdb_id;
    assert_eq!(push(&mut s, 2), Some(ContentArg::Seerr { kind: MediaKind::Movie, tmdb_id: id2 }), "pending: not in the library");
    assert_eq!(crate::screens::registry::seerr_card::mark(MediaStatus::Processing), Some(crate::ui::widgets::SeerrMark::Requested));
    assert_eq!(crate::screens::registry::seerr_card::mark(MediaStatus::Unknown), None);
}

/// Until a row lands the page reads Loading; every row failing reads Failed and every row empty
/// reads Empty, and either hands focus to the rail.
#[test]
fn nothing_to_show_reads_failed_or_empty_and_the_rail_takes_focus() {
    let _serial = nj_base::testlock::serial();
    let rail = Some(crate::ui::containers::tabs::STRIP);
    let mut s = DiscoverScreen::new(ENTRY, INSTANCE);
    let (out, _) = deliver(&mut s, None, ScreenEvent::Mount);
    assert_eq!(s.overlay(0).map(|o| o.kind), Some(StatusKind::Working));
    for (_, _, reply) in calls(out) { reply.send(SeerrReply::Page(Err(SeerrError::NotConfigured))).unwrap(); }
    let (out, _) = deliver(&mut s, None, ScreenEvent::Tick(tick(1)));
    assert_eq!((s.overlay(0).map(|o| o.kind), reseat(&out)), (Some(StatusKind::Failed), rail));
    let mut s = DiscoverScreen::new(ENTRY, INSTANCE);
    let (out, _) = deliver(&mut s, None, ScreenEvent::Mount);
    for (list, p, reply) in calls(out) { reply.send(page(list, p, 0)).unwrap(); }
    let (out, _) = deliver(&mut s, None, ScreenEvent::Tick(tick(1)));
    assert_eq!((s.overlay(0).map(|o| o.kind), reseat(&out)), (Some(StatusKind::Empty), rail));
}

/// Every row title fits from x=160 to the safe edge, the read-outs inside their measure, and the
/// type pills inside a card, in every shipped language at the device's advances.
#[test]
fn the_discover_pages_text_fits_in_every_language() {
    let _serial = nj_base::testlock::serial();
    use crate::ui::fit::HEADROOM;
    use nj_base::fontcov::advances::ShippedMeasure;
    use nj_machine::machine::Measure;
    use nj_platform::i18n::{language_on_this_thread_for_test, msg, SHIPPED};
    let m = ShippedMeasure;
    let heading_room = (SCR_W - crate::ui::consts::MARGIN_X - heading_x()) * HEADROOM;
    let mut out = Vec::new();
    for language in SHIPPED {
        let _guard = language_on_this_thread_for_test(language);
        for list in DiscoverList::ROWS {
            let t = title(list).to_str().unwrap();
            let w = m.width_str(t, crate::ui::theme::size::HEADLINE, true);
            if w > heading_room { out.push(format!("{}: {t:?} is {w:.0}px", language.tag())); }
        }
        for t in [msg::discover_loading(), msg::discover_failed(), msg::discover_empty()] {
            let w = m.width_str(t, crate::ui::theme::size::TITLE, true);
            if w > StatusOverlay::REASON_W * HEADROOM { out.push(format!("{}: {t:?} is {w:.0}px", language.tag())); }
        }
        if StatusOverlay::failed_reason_truncates(msg::discover_failed_reason_c(), &m, HEADROOM) {
            out.push(format!("{}: the failure's reason does not fit its two lines", language.tag()));
        }
        // The pill and the 25px disc share the picture's top, 10 in from each side.
        for t in [msg::discover_badge_movie(), msg::discover_badge_series()] {
            let w = m.width_str(t, crate::ui::theme::size::lf::S16, true) + 20.0;
            if w > style().w - 3.0 * 10.0 - 25.0 { out.push(format!("{}: {t:?} pill is {w:.0}px", language.tag())); }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}

/// The page's own motion, the scroll to a focused row, keeps the gate awake while it travels and
/// asks for nothing once it has arrived.
#[test]
fn the_scroll_reports_while_it_runs_and_goes_quiet_at_rest() {
    let _serial = nj_base::testlock::serial();
    let mut s = mounted(3);
    let first = elem(0, 0);
    for i in 2..200 { deliver(&mut s, Some(first), ScreenEvent::Tick(tick(i))); }
    assert!(!deliver(&mut s, Some(first), ScreenEvent::Tick(tick(200))).1, "a settled page asks for nothing");
    let down = elem(3, 0);
    deliver(&mut s, Some(down), ScreenEvent::FocusMoved { from: None, to: FocusKey { entry: ENTRY, elem: down }, by: By::Dir });
    assert!(deliver(&mut s, Some(down), ScreenEvent::Tick(tick(201))).1, "the scroll keeps the panel awake");
    let mut frames = 0;
    while deliver(&mut s, Some(down), ScreenEvent::Tick(tick(202 + frames))).1 && frames < 600 { frames += 1; }
    assert!(frames < 600, "the scroll arrives");
    assert!((s.scroll.pos - s.scroll_target).abs() < 0.25);
    assert!(!deliver(&mut s, Some(down), ScreenEvent::Tick(tick(900))).1, "...and the page goes quiet");
}

/// **Back from a card's page reads its title again**: a request filed on the Seerr detail page
/// shows on the card it was opened from, in place, and nothing else is asked for or moves.
#[test]
fn back_from_a_card_shows_what_its_page_did() {
    let _serial = nj_base::testlock::serial();
    let mut s = mounted(4);
    let opened = elem(1, 2);
    deliver(&mut s, Some(opened), ScreenEvent::Activate(opened));
    deliver(&mut s, Some(opened), ScreenEvent::Tick(tick(2)));
    let place = s.tile_rect(1, 2, At::SpringTarget);
    let (out, _) = deliver(&mut s, Some(opened), ScreenEvent::Uncover);
    let asked: Vec<_> = out.into_iter().filter_map(|st| match st.fx {
        Fx::App(AppFx::SeerrCall { call, reply }) => Some((call, reply)),
        _ => None,
    }).collect();
    let tmdb_id = s.rows[1].cards[2].tmdb_id;
    assert_eq!(asked.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(), [SeerrCall::Title { kind: MediaKind::Movie, tmdb_id }],
        "only the opened title is read again");
    let mut t = crate::seerr::models::Title { tmdb_id, ..Default::default() };
    t.media.status = MediaStatus::Pending;
    asked.into_iter().next().unwrap().1.send(SeerrReply::Title(Ok(t))).unwrap();
    deliver(&mut s, Some(opened), ScreenEvent::Tick(tick(3)));
    assert_eq!(s.rows[1].cards[2].status, MediaStatus::Pending, "the card wears the request");
    assert_eq!(s.tile_rect(1, 2, At::SpringTarget), place, "in place");
    let (out, _) = deliver(&mut s, Some(opened), ScreenEvent::Uncover);
    assert!(out.iter().all(|st| !matches!(st.fx, Fx::App(AppFx::SeerrCall { .. }))), "a second Uncover with nothing opened reads nothing");
}
