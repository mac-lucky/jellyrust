//! The Seerr detail page and its season picker against a fake client: the pages' `SeerrCall`s
//! are answered by the test.
use super::*;
use crate::seerr::models::{MediaInfo, MediaRequest, RequestStatus, SeasonRow};
use crate::ui::fixture::FixtureMeasure;
use nj_machine::machine::{FocusRead, Host, InputOwner, PressRead, Stamped};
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

const ENTRY: EntryId = EntryId(60);
const INSTANCE: InstanceId = InstanceId(61);

fn cx(focus: Option<u32>) -> Cx<'static, Fixture> {
    Cx { views: (), tick: Tick::default(), measure: &FixtureMeasure,
        focus: FocusRead { current: focus.map(|elem| FocusKey { entry: ENTRY, elem }), ..Default::default() },
        press: PressRead::default(), owner: InputOwner::Entry(ENTRY) }
}

fn step<S: Machine<Fixture, Ev = ScreenEvent<Fixture>>>(s: &mut S, focus: Option<u32>, ev: ScreenEvent<Fixture>) -> (Vec<Stamped<Fixture>>, bool) {
    let mut out = Vec::new();
    let mut present = Present::new();
    present.take(0);
    {
        let mut fx = Effects::new(&mut out, MachineId::Instance(INSTANCE), &mut present);
        s.step(&ev, &cx(focus), &mut fx);
    }
    (out, present.take(1))
}

fn tick(i: u32) -> Tick { Tick { ms: i * 16, dt_us: 16_667 } }

fn seerr_calls(out: Vec<Stamped<Fixture>>) -> Vec<(SeerrCall, mpsc::Sender<SeerrReply>)> {
    out.into_iter().filter_map(|st| match st.fx { Fx::App(AppFx::SeerrCall { call, reply }) => Some((call, reply)), _ => None }).collect()
}

fn season(number: i64, status: MediaStatus) -> SeasonRow {
    SeasonRow { number, name: format!("Season {number}"), episodes: 8, status }
}

fn movie(status: MediaStatus) -> Title {
    Title { tmdb_id: 603, title: "stitle".into(), year: "2026".into(), runtime: Some(101), genres: vec!["sgenre".into()],
        media: MediaInfo { status, ..Default::default() }, ..Default::default() }
}

fn series(seasons: Vec<SeasonRow>, status: MediaStatus) -> Title {
    Title { tmdb_id: 1399, title: "sshow".into(), year: "2011".into(), seasons, media: MediaInfo { status, ..Default::default() },
        ..Default::default() }
}

/// A page mounted on `title` for a viewer Seerr knows (or not).
fn page(kind: MediaKind, title: Title, viewer: bool) -> SeerrTitleScreen {
    let mut s = SeerrTitleScreen::new(ENTRY, INSTANCE, kind, title.tmdb_id);
    let (out, _) = step(&mut s, None, ScreenEvent::Mount);
    let (call, reply) = seerr_calls(out).into_iter().next().expect("the page reads its title");
    assert_eq!(call, SeerrCall::Title { kind, tmdb_id: title.tmdb_id });
    reply.send(SeerrReply::Title(Ok(title))).unwrap();
    step(&mut s, None, ScreenEvent::Tick(tick(1)));
    s.viewer = viewer;
    s
}

/// What the actions row offers for each state Seerr can be in, and that without a linked Seerr
/// user it offers no request at all.
#[test]
fn the_actions_row_follows_seerrs_status_and_the_viewer() {
    let _serial = nj_base::testlock::serial();
    use MediaStatus as S;
    let jf = Some("abcd".to_owned());
    assert_eq!(controls(MediaKind::Movie, &movie(S::Unknown), true), [Ctl::Request]);
    assert_eq!(controls(MediaKind::Movie, &movie(S::Pending), true), [Ctl::Requested]);
    assert_eq!(controls(MediaKind::Movie, &movie(S::Processing), true), [Ctl::Requested]);
    let mut asked = movie(S::Unknown);
    asked.media.requests = vec![MediaRequest::default()];
    assert_eq!(controls(MediaKind::Movie, &asked, true), [Ctl::Requested], "a live request");
    assert_eq!(controls(MediaKind::Movie, &movie(S::Available), true), [Ctl::Available], "no Jellyfin id to open");
    let mut owned = movie(S::Available);
    owned.media.jellyfin_media_id = jf.clone();
    assert_eq!(controls(MediaKind::Movie, &owned, true), [Ctl::Open]);
    assert_eq!(controls(MediaKind::Movie, &owned, false), [Ctl::Open], "opening needs no Seerr user");
    assert_eq!(controls(MediaKind::Movie, &movie(S::Unknown), false), [], "no viewer: no Request");
    let mut partial = series(vec![season(1, S::Available), season(2, S::Unknown)], S::PartiallyAvailable);
    assert_eq!(controls(MediaKind::Series, &partial, true), [Ctl::RequestSeasons]);
    partial.media.jellyfin_media_id = jf;
    assert_eq!(controls(MediaKind::Series, &partial, true), [Ctl::Open, Ctl::RequestSeasons]);
    let asked_all = series(vec![season(1, S::Pending), season(2, S::Processing)], S::Pending);
    assert_eq!(controls(MediaKind::Series, &asked_all, true), [Ctl::Requested]);
    assert_eq!(requestable(&partial), [2]);
    // Nothing left to ask for is not the same as asked for.
    assert_eq!(controls(MediaKind::Series, &series(Vec::new(), S::Unknown), true), [],
        "a series Seerr lists no season of yet: no request, and no Requested beside 'Not requested'");
    let owned_all = series(vec![season(1, S::Available), season(2, S::PartiallyAvailable)], S::PartiallyAvailable);
    assert_eq!(controls(MediaKind::Series, &owned_all, true), [Ctl::Available], "every season in the library, none on its way");
    let mut on_its_way = owned_all.clone();
    on_its_way.media.requests = vec![MediaRequest { status: RequestStatus::Approved, ..Default::default() }];
    assert_eq!(controls(MediaKind::Series, &on_its_way, true), [Ctl::Requested], "a request still on its way");
    let mut done = owned_all;
    done.media.requests = vec![MediaRequest { status: RequestStatus::Completed, ..Default::default() }];
    assert_eq!(controls(MediaKind::Series, &done, true), [Ctl::Available], "a request Seerr completed is not one on its way");
    // Delivered, then deleted from the library: Seerr keeps the COMPLETED request and files a new one.
    let mut gone = movie(S::Deleted);
    gone.media.requests = done.media.requests.clone();
    assert_eq!(gone.status(), S::Deleted, "a completed request does not read as pending");
    assert_eq!(controls(MediaKind::Movie, &gone, true), [Ctl::Request], "a deleted movie can be requested again");
    let mut gone_series = series(vec![season(1, S::Deleted)], S::Deleted);
    gone_series.media.requests = done.media.requests.clone();
    assert_eq!(gone_series.status(), S::Deleted);
    assert_eq!(controls(MediaKind::Series, &gone_series, true), [Ctl::RequestSeasons]);
    let mut declined = movie(S::Unknown);
    declined.media.requests = vec![MediaRequest { status: RequestStatus::Declined, ..Default::default() }];
    assert_eq!(controls(MediaKind::Movie, &declined, true), [Ctl::Request], "a declined request is not live");
}

/// A movie: OK on Request files `{movie, tmdb id}` once, the answer is the line under the row, and
/// the title is read again so its status follows.
#[test]
fn a_movie_request_files_once_shows_the_result_and_reads_the_title_again() {
    let _serial = nj_base::testlock::serial();
    crate::seerr::store::set(Default::default());
    let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    let mut s = page(MediaKind::Movie, movie(MediaStatus::Unknown), true);
    assert_eq!(s.controls(), [Ctl::Request]);
    let (out, _) = step(&mut s, Some(FIRST_CTL), ScreenEvent::Activate(FIRST_CTL));
    let mut calls = seerr_calls(out);
    assert_eq!(calls.iter().map(|(c, _)| c.clone()).collect::<Vec<_>>(), [SeerrCall::Request(NewRequest::Movie { tmdb_id: 603 })]);
    let (_, reply) = calls.remove(0);
    let (out, _) = step(&mut s, Some(FIRST_CTL), ScreenEvent::Activate(FIRST_CTL));
    assert!(seerr_calls(out).is_empty(), "one request at a time");
    reply.send(SeerrReply::Requested(Ok(()))).unwrap();
    let (out, _) = step(&mut s, Some(FIRST_CTL), ScreenEvent::Tick(tick(2)));
    assert_eq!(outcome_line(s.outcome, s.viewer), Some("Request sent."));
    let (call, reply) = seerr_calls(out).into_iter().next().expect("the title is read again");
    assert_eq!(call, SeerrCall::Title { kind: MediaKind::Movie, tmdb_id: 603 });
    assert_eq!(s.controls(), [Ctl::Request], "the old row is still drawn while the title is read again");
    let (out, _) = step(&mut s, Some(FIRST_CTL), ScreenEvent::Activate(FIRST_CTL));
    assert!(seerr_calls(out).is_empty(), "...and files nothing a second time");
    assert_eq!(outcome_line(s.outcome, s.viewer), Some("Request sent."), "the first request's answer stays");
    reply.send(SeerrReply::Title(Ok(movie(MediaStatus::Pending)))).unwrap();
    step(&mut s, Some(FIRST_CTL), ScreenEvent::Tick(tick(3)));
    assert_eq!(s.controls(), [Ctl::Requested], "the page follows Seerr's status");
    assert_eq!(s.title().unwrap().status(), MediaStatus::Pending);
}

/// A series: Request seasons opens the picker anchored to it; the seasons the picker reports are
/// the request's.
#[test]
fn a_series_request_asks_for_the_seasons_the_picker_chose() {
    let _serial = nj_base::testlock::serial();
    crate::seerr::store::set(Default::default());
    let mut s = page(MediaKind::Series, series(vec![season(1, MediaStatus::Available), season(2, MediaStatus::Unknown),
        season(3, MediaStatus::Unknown)], MediaStatus::PartiallyAvailable), true);
    let (out, _) = step(&mut s, Some(FIRST_CTL), ScreenEvent::Activate(FIRST_CTL));
    assert!(out.iter().any(|st| matches!(&st.fx, Fx::App(AppFx::Content(ContentReq::Panel(ContentPanel::SeerrSeasons { tmdb_id: 1399, .. }))))),
        "the picker opens");
    let chosen = ScreenEvent::App(AppMsg::SeerrSeasonsChosen { tmdb_id: 1399, seasons: vec![2, 3] });
    let (out, _) = step(&mut s, Some(FIRST_CTL), chosen);
    assert_eq!(seerr_calls(out).into_iter().map(|(c, _)| c).collect::<Vec<_>>(),
        [SeerrCall::Request(NewRequest::Series { tmdb_id: 1399, seasons: vec![2, 3] })]);
    let other = ScreenEvent::App(AppMsg::SeerrSeasonsChosen { tmdb_id: 7, seasons: vec![1] });
    let (out, _) = step(&mut s, Some(FIRST_CTL), other);
    assert!(seerr_calls(out).is_empty(), "another series' choice is not this page's");
}

/// Every refusal the client types is a clear line under the row: already requested, nothing left
/// to request, no linked user, a refusal (forbidden) and a transport failure.
#[test]
fn each_typed_refusal_is_a_clear_line() {
    let _serial = nj_base::testlock::serial();
    crate::seerr::store::set(Default::default());
    let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    use nj_platform::i18n::msg;
    let errors = [SeerrError::AlreadyRequested, SeerrError::NothingToRequest, SeerrError::NoViewer, SeerrError::Refused,
        SeerrError::Unreachable, SeerrError::NotFound, SeerrError::Status(500), SeerrError::InvalidResponse];
    for e in errors {
        let mut s = page(MediaKind::Movie, movie(MediaStatus::Unknown), true);
        let (out, _) = step(&mut s, Some(FIRST_CTL), ScreenEvent::Activate(FIRST_CTL));
        let (_, reply) = seerr_calls(out).into_iter().next().unwrap();
        reply.send(SeerrReply::Requested(Err(e))).unwrap();
        step(&mut s, Some(FIRST_CTL), ScreenEvent::Tick(tick(2)));
        let want = match e {
            SeerrError::NoViewer => msg::seerr_requests_off(),
            SeerrError::NotFound => msg::seerr_error_not_found(),
            SeerrError::Status(_) | SeerrError::InvalidResponse => msg::seerr_error_server(),
            e => e.message(),
        };
        assert_eq!(outcome_line(s.outcome, true), Some(want), "{e:?}");
        assert!(!want.is_empty());
    }
    // A Seerr that just served the page never reads as "not Seerr" here.
    for e in [SeerrError::NotFound, SeerrError::Status(500), SeerrError::InvalidResponse] {
        assert_ne!(reason(e), msg::settings_seerr_error_not_seerr(), "{e:?}");
    }
    assert_eq!(outcome_line(None, false), Some(nj_platform::i18n::msg::seerr_requests_off()), "without a Seerr user the page says why");
    assert_eq!(outcome_line(None, true), None);
    // A worker that went away is a transport failure too.
    let mut s = page(MediaKind::Movie, movie(MediaStatus::Unknown), true);
    let (out, _) = step(&mut s, Some(FIRST_CTL), ScreenEvent::Activate(FIRST_CTL));
    drop(seerr_calls(out));
    step(&mut s, Some(FIRST_CTL), ScreenEvent::Tick(tick(2)));
    assert_eq!(s.outcome, Some(Err(SeerrError::Unreachable)));
}

/// Who requests go out as comes from the connection check, never from the page: a check that
/// mapped a Seerr user lets the page request, one that mapped none shows why not, and a check the
/// title's own read made (the worker's open) counts once the title lands.
#[test]
fn requests_follow_the_checks_mapped_viewer() {
    let _serial = nj_base::testlock::serial();
    use crate::seerr::store::{self, Stored};
    crate::jf::store::forget_everything();
    crate::jf::store::remember(crate::jf::store::Stored { server: "https://jf.example.org:443".into(), token: "t".into(),
        user_id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(), ..Default::default() });
    let on = Stored { enabled: true, url: "https://seerr.example.org".into(), api_key: "sample-seerr-key".into(), ..Default::default() };
    store::set(on.clone());
    let record = |viewer: Option<&str>| store::record(&store::connection().unwrap(), store::viewer_id().as_deref(),
        Ok(crate::seerr::Summary { version: "2.7.3".into(), viewer: viewer.map(str::to_owned), images: crate::seerr::ImageSource::Seerr }));
    record(Some("alex"));
    assert!(SeerrTitleScreen::new(ENTRY, INSTANCE, MediaKind::Movie, 603).viewer, "a mapped Seerr user");
    record(None);
    assert!(!SeerrTitleScreen::new(ENTRY, INSTANCE, MediaKind::Movie, 603).viewer, "no Seerr user for this Jellyfin user");
    store::set(Stored::default());
    store::set(on);
    let mut s = SeerrTitleScreen::new(ENTRY, INSTANCE, MediaKind::Movie, 603);
    assert!(!s.viewer, "nothing checked yet");
    let (out, _) = step(&mut s, None, ScreenEvent::Mount);
    let (_, reply) = seerr_calls(out).into_iter().next().unwrap();
    record(Some("alex"));
    reply.send(SeerrReply::Title(Ok(movie(MediaStatus::Unknown)))).unwrap();
    step(&mut s, None, ScreenEvent::Tick(tick(1)));
    assert!(s.viewer, "the read's own check mapped the viewer");
    assert_eq!(s.controls(), [Ctl::Request]);
    store::set(Stored::default());
    crate::jf::store::forget_everything();
}

/// The title landing seats focus on the actions row; with nothing to press (no Seerr user, so no
/// Request) the rail takes it; a title that cannot be read is the failed read-out.
#[test]
fn the_landing_seats_the_actions_row_or_the_rail() {
    let _serial = nj_base::testlock::serial();
    crate::seerr::store::set(Default::default());
    let seat = |title: Title| {
        let mut s = SeerrTitleScreen::new(ENTRY, INSTANCE, MediaKind::Movie, title.tmdb_id);
        let (out, _) = step(&mut s, None, ScreenEvent::Mount);
        seerr_calls(out).into_iter().next().unwrap().1.send(SeerrReply::Title(Ok(title))).unwrap();
        let (out, _) = step(&mut s, None, ScreenEvent::Tick(tick(1)));
        out.iter().find_map(|st| match &st.fx {
            Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(g) }))) => Some(*g),
            _ => None,
        })
    };
    let mut owned = movie(MediaStatus::Available);
    owned.media.jellyfin_media_id = Some("abcd".into());
    assert_eq!(seat(owned), Some(GROUP));
    assert_eq!(seat(movie(MediaStatus::Unknown)), Some(crate::ui::containers::tabs::STRIP), "nothing to press");
    let mut failed = SeerrTitleScreen::new(ENTRY, INSTANCE, MediaKind::Movie, 603);
    let (out, _) = step(&mut failed, None, ScreenEvent::Mount);
    seerr_calls(out).into_iter().next().unwrap().1.send(SeerrReply::Title(Err(SeerrError::NotFound))).unwrap();
    step(&mut failed, None, ScreenEvent::Tick(tick(1)));
    assert!(matches!(failed.load, Load::Failed(SeerrError::NotFound)));
    assert!(failed.controls().is_empty());
}

/// The meta line: a movie's year and runtime, a series' year and season count.
#[test]
fn the_meta_line_is_the_year_then_the_runtime_or_the_seasons() {
    let _serial = nj_base::testlock::serial();
    let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    assert_eq!(meta_runs(MediaKind::Movie, &movie(MediaStatus::Unknown)), ["2026", "1h 41m"]);
    let s = series(vec![season(1, MediaStatus::Unknown), season(2, MediaStatus::Unknown)], MediaStatus::Unknown);
    assert_eq!(meta_runs(MediaKind::Series, &s), ["2011", "2 seasons"]);
    assert_eq!(status_word(MediaStatus::PartiallyAvailable), "Partly available");
}

/// The actions row's pop keeps the gate awake while it grows and asks for nothing at rest.
#[test]
fn the_controls_pop_reports_while_it_runs_and_goes_quiet_at_rest() {
    let _serial = nj_base::testlock::serial();
    crate::seerr::store::set(Default::default());
    let mut s = page(MediaKind::Movie, movie(MediaStatus::Unknown), true);
    for i in 2..120 { step(&mut s, None, ScreenEvent::Tick(tick(i))); }
    assert!(!step(&mut s, None, ScreenEvent::Tick(tick(120))).1, "unfocused and at rest: nothing");
    assert!(step(&mut s, Some(FIRST_CTL), ScreenEvent::Tick(tick(121))).1, "the pop runs");
    let mut frames = 0;
    while step(&mut s, Some(FIRST_CTL), ScreenEvent::Tick(tick(122 + frames))).1 && frames < 600 { frames += 1; }
    assert!(frames < 600, "the pop arrives");
    assert!((s.pop[0].pos - crate::ui::widgets::ACTION_FOCUS_SCALE).abs() < 0.01);
    assert!(!step(&mut s, Some(FIRST_CTL), ScreenEvent::Tick(tick(800))).1, "...and goes quiet");
}

// ---- the season picker

fn picker(seasons: Vec<SeasonRow>) -> SeerrSeasonsScreen {
    let arg = SeerrSeasonsArg { host: InstanceId(9), tmdb_id: 1399, anchor: [600.0f32, 500.0, 72.0, 72.0].map(f32::to_bits) };
    let mut p = SeerrSeasonsScreen::new(ENTRY, arg);
    let (out, _) = step(&mut p, None, ScreenEvent::Mount);
    let (call, reply) = seerr_calls(out).into_iter().next().expect("the picker reads the seasons");
    assert_eq!(call, SeerrCall::Title { kind: MediaKind::Series, tmdb_id: 1399 });
    reply.send(SeerrReply::Title(Ok(series(seasons, MediaStatus::PartiallyAvailable)))).unwrap();
    step(&mut p, None, ScreenEvent::Tick(tick(1)));
    p
}

/// The picker lists every season with its status, opens with the ones still to ask for chosen,
/// OK toggles a season (never one already requested or in the library), and the last row reports
/// the chosen seasons to the page and closes.
#[test]
fn the_picker_chooses_seasons_and_reports_them_to_the_page() {
    let _serial = nj_base::testlock::serial();
    let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    let mut p = picker(vec![season(1, MediaStatus::Available), season(2, MediaStatus::Unknown), season(3, MediaStatus::Unknown)]);
    assert_eq!(p.chosen, [2, 3], "Litefin opens with every open season chosen");
    let (out, _) = step(&mut p, Some(1), ScreenEvent::Activate(1));
    assert!(out.is_empty() || !out.iter().any(|st| matches!(st.fx, Fx::Deliver(..))), "season 1 is in the library");
    assert_eq!(p.chosen, [2, 3]);
    step(&mut p, Some(3), ScreenEvent::Activate(3));
    assert_eq!(p.chosen, [2], "OK unticks a chosen season");
    let (out, _) = step(&mut p, Some(0), ScreenEvent::Activate(0));
    assert!(out.iter().any(|st| matches!(st.fx, Fx::Nav(NavOp::Dismiss(_)))));
    assert!(out.iter().any(|st| matches!(&st.fx, Fx::Deliver(MachineId::Instance(InstanceId(9)),
        Delivery::Screen(ScreenEvent::App(AppMsg::SeerrSeasonsChosen { tmdb_id: 1399, seasons }))) if *seasons == [2])));
    step(&mut p, Some(2), ScreenEvent::Activate(2));
    assert!(p.chosen.is_empty());
    let (out, _) = step(&mut p, Some(0), ScreenEvent::Activate(0));
    assert!(!out.iter().any(|st| matches!(st.fx, Fx::Deliver(..))), "with nothing chosen the last row does nothing");
}

/// A read of the seasons that fails is a note saying why, not a list with nothing in it: the
/// panel has nothing to press, and Back closes it.
#[test]
fn a_failed_season_read_says_why() {
    let _serial = nj_base::testlock::serial();
    let _language = nj_platform::i18n::language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
    for (answer, want) in [(Some(SeerrReply::Title(Err(SeerrError::NotFound))), SeerrError::NotFound),
        (Some(SeerrReply::Cards(Ok(Vec::new()))), SeerrError::Unreachable), (None, SeerrError::Unreachable)] {
        let arg = SeerrSeasonsArg { host: InstanceId(9), tmdb_id: 1399, anchor: [600.0f32, 500.0, 72.0, 72.0].map(f32::to_bits) };
        let mut p = SeerrSeasonsScreen::new(ENTRY, arg);
        let (out, _) = step(&mut p, None, ScreenEvent::Mount);
        let (_, reply) = seerr_calls(out).into_iter().next().unwrap();
        match answer { Some(a) => reply.send(a).unwrap(), None => drop(reply) }
        step(&mut p, None, ScreenEvent::Tick(tick(1)));
        assert_eq!(p.failed, Some(want));
        assert_eq!(p.form.focusable_len(), 0, "nothing to press");
        let labels: Vec<&str> = p.form.table.sections.iter().flat_map(|s| s.rows.iter().map(|r| r.label.as_str())).collect();
        assert_eq!(labels, [reason(want)], "the note says why");
        let back = ScreenEvent::Input(nj_machine::machine::InputEvent { at: Tick::default(), source: nj_machine::machine::Source::Script,
            kind: InputKind::Key { key: Key::Back, sym: 0, wcode: 0, edge: Edge::Down, at_edge: false } });
        let (out, _) = step(&mut p, None, back);
        assert!(out.iter().any(|st| matches!(st.fx, Fx::Nav(NavOp::Dismiss(_)))), "Back closes it");
    }
}

/// The picker's table fits in every shipped language at its panel width: its app text (the
/// heading, the statuses, the episode counts and the confirm row) never elides.
#[test]
fn the_picker_fits_in_every_language() {
    let _serial = nj_base::testlock::serial();
    use nj_platform::i18n::{language_on_this_thread_for_test, SHIPPED};
    let seasons: Vec<SeasonRow> = [MediaStatus::Available, MediaStatus::PartiallyAvailable, MediaStatus::Pending,
        MediaStatus::Processing, MediaStatus::Unknown].iter().enumerate()
        .map(|(i, s)| SeasonRow { number: i as i64 + 1, name: format!("Season {}", i + 1), episodes: 12, status: *s }).collect();
    let mut out = Vec::new();
    for lang in SHIPPED {
        let _guard = language_on_this_thread_for_test(lang);
        for chosen in [vec![], vec![5], vec![4, 5]] {
            let mut form: FormTable<u32, Pick, Infallible> = FormTable::new(crate::ui::table_screen::BAND_BASE);
            form.set(picker_form(&seasons, &chosen, None), None);
            let w = form.table.measured_width(&nj_base::fontcov::advances::ShippedMeasure)
                .clamp(crate::ui::table::MENU_MIN_W, crate::ui::table::MENU_MAX_W);
            out.extend(form.table.app_fit_failures(w, &format!("seerr seasons {}", lang.tag())));
        }
        for e in [SeerrError::Unreachable, SeerrError::NotFound, SeerrError::Status(500), SeerrError::Refused] {
            let mut form: FormTable<u32, Pick, Infallible> = FormTable::new(crate::ui::table_screen::BAND_BASE);
            form.set(picker_form(&seasons, &[], Some(e)), None);
            let w = form.table.measured_width(&nj_base::fontcov::advances::ShippedMeasure)
                .clamp(crate::ui::table::MENU_MIN_W, crate::ui::table::MENU_MAX_W);
            out.extend(form.table.app_fit_failures(w, &format!("seerr seasons failed {e:?} {}", lang.tag())));
        }
    }
    crate::ui::table::assert_no_fit_failures(&out);
}

/// The page's own strings fit: the control names under the row, the status chips, and the line
/// under the row within the info column.
#[test]
fn the_pages_text_fits_in_every_language() {
    let _serial = nj_base::testlock::serial();
    use nj_base::fontcov::advances::ShippedMeasure;
    use nj_machine::machine::Measure;
    use nj_platform::i18n::{language_on_this_thread_for_test, msg, SHIPPED};
    let m = ShippedMeasure;
    let mut out = Vec::new();
    for lang in SHIPPED {
        let _guard = language_on_this_thread_for_test(lang);
        for ctl in [Ctl::Open, Ctl::Request, Ctl::RequestSeasons, Ctl::Requested, Ctl::Available] {
            let w = m.width(ctl.name(), NAME_SZ, true);
            if w > 400.0 { out.push(format!("{}: {:?} is {w:.0}px", lang.tag(), ctl.name())); }
        }
        let lines = [msg::seerr_request_sent(), msg::seerr_requests_off(), SeerrError::AlreadyRequested.message(),
            SeerrError::NothingToRequest.message(), SeerrError::Refused.message(), SeerrError::Unreachable.message(),
            msg::seerr_error_not_found(), msg::seerr_error_server()];
        for t in lines {
            let w = m.width_str(t, NOTE_SZ, false);
            if w > lay::info_w() { out.push(format!("{}: {t:?} is {w:.0}px", lang.tag())); }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}

// ---- sidebar-features slice
/// **Show Button Names Tooltip Hidden**: no name floats under the row, so each control says its
/// word on its own pill, 16 apart, as Litefin's `.seerr-details-page.tooltips-disabled` buttons
/// keep their labels; the focus targets are the drawn pills, the text under the row rises 24, and
/// the widest row fits the info column in every language. Floating keeps today's circles.
#[test]
fn hidden_button_names_say_each_controls_word_on_its_pill() {
    use crate::catalog::session::ui_prefs::{self, ActionTooltips};
    use crate::ui::widgets::{action_word_pill_w, ACTION_D, ACTION_GAP};
    use nj_machine::machine::Measure;
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("seerr-unnamed-controls");
    crate::seerr::store::set(Default::default());
    let mut owned = series(vec![season(1, MediaStatus::Available), season(2, MediaStatus::Unknown)], MediaStatus::PartiallyAvailable);
    owned.media.jellyfin_media_id = Some("abcd".to_owned());
    let s = page(MediaKind::Series, owned, true);
    assert_eq!(s.controls(), [Ctl::Open, Ctl::RequestSeasons]);
    let m = FixtureMeasure;
    let drawn = |s: &SeerrTitleScreen| {
        let c = cx(Some(FIRST_CTL));
        let mut f = DrawFrame::new(&c, crate::ui::Painter::recording());
        let p = f.painter;
        crate::ui::draw_census::capture_runs(|| s.draw_controls(&mut f, p)).into_iter().map(|r| r.text).filter(|t| !t.is_empty()).collect::<Vec<_>>()
    };
    let open = Ctl::Open.name().to_str().unwrap().to_owned();
    let seasons = Ctl::RequestSeasons.name().to_str().unwrap().to_owned();
    assert_eq!((s.ctl_rect(0, &m).w, s.ctl_rect(1, &m).w), (ACTION_D, ACTION_D), "Floating: circles");
    assert_eq!(drawn(&s), [open.clone()], "Floating: the focused control's name alone");
    let named = s.chain(&m);
    assert!(ui_prefs::save(|p| p.action_tooltips = ActionTooltips::Hidden));
    let (a, b) = (s.ctl_rect(0, &m), s.ctl_rect(1, &m));
    assert_eq!(a.w, action_word_pill_w(m.width(Ctl::Open.name(), PILL_SZ, true)));
    assert_eq!(b.w, action_word_pill_w(m.width(Ctl::RequestSeasons.name(), PILL_SZ, true)));
    assert_eq!((a.x, b.x), (lay::info_x(), a.x + a.w + ACTION_GAP), "16 apart from the column's edge");
    let at = Focusable::<Fixture>::place(&s, &(FIRST_CTL + 1), &cx(None), At::SpringTarget).unwrap();
    assert_eq!(at.rest_rect, b, "focus lands on the drawn pill");
    assert_eq!(drawn(&s), [open, seasons], "each control says its word, and none floats under it");
    let unnamed = s.chain(&m);
    assert_eq!((unnamed.btn_y, named.overview_y - unnamed.overview_y), (named.btn_y, 24.0));
    use nj_base::fontcov::advances::ShippedMeasure;
    for lang in nj_platform::i18n::SHIPPED {
        let _guard = nj_platform::i18n::language_on_this_thread_for_test(lang);
        let w = s.ctl_rect(1, &ShippedMeasure).x + s.ctl_rect(1, &ShippedMeasure).w - lay::info_x();
        assert!(w <= lay::info_w(), "{}: the row is {w:.0} of {}", lang.tag(), lay::info_w());
    }
}
// ---- end sidebar-features slice

/// followups slice: Open wears Litefin's Play (`.btn-primary seerr-play-btn`, the play glyph),
/// which `base.css` lists under Hide Unfocused Borders, so at rest its ring goes with the setting
/// as the detail page's Play's does; Request seasons keeps its own.
#[test]
fn hide_unfocused_borders_takes_the_idle_ring_off_open_alone() {
    use crate::ui::draw_census::capture_prims;
    use crate::ui::theme::{wear_look_for_test, Look};
    let _serial = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("seerr-hide-borders");
    crate::seerr::store::set(Default::default());
    let mut owned = series(vec![season(1, MediaStatus::Available), season(2, MediaStatus::Unknown)], MediaStatus::PartiallyAvailable);
    owned.media.jellyfin_media_id = Some("abcd".to_owned());
    let s = page(MediaKind::Series, owned, true);
    assert_eq!(s.controls(), [Ctl::Open, Ctl::RequestSeasons]);
    let open = s.ctl_rect(0, &FixtureMeasure);
    let rings = || {
        let c = cx(None);
        let mut f = DrawFrame::new(&c, crate::ui::Painter::recording());
        let p = f.painter;
        let prims = capture_prims(|| s.draw_controls(&mut f, p));
        let idle: Vec<_> = prims.iter().filter(|p| p.tag == 3 && f32::from_bits(p.values[1] as u32) == theme::ACTION_BORDER_W)
            .map(|p| p.at).collect();
        (idle.len(), idle.iter().any(|r| r.x < open.x + open.w))
    };
    assert_eq!(rings(), (2, true), "by default both controls rest in their rings");
    let _look = wear_look_for_test(Look { hide_unfocused_borders: true, ..Look::DEFAULT });
    assert_eq!(rings(), (1, false), "Open rests without its ring, Request seasons keeps its own");
}
