use super::*;
use nj_machine::machine::PosterKey;
use crate::ui::tex::{Source, Warm};
use std::cell::RefCell;

thread_local! {
    static ART_REQUESTS: RefCell<(Vec<String>, Vec<String>)> = const { RefCell::new((Vec::new(), Vec::new())) };
}

struct ArtSpy;
impl Source for ArtSpy {
    fn probe(&self, _: u16, path: &str, _: i32, _: i32, _: bool) -> Option<PosterKey> {
        ART_REQUESTS.with(|calls| calls.borrow_mut().0.push(path.into()));
        None
    }
    fn warm(&self, _: u16, path: &str, _: i32, _: i32, _: bool) -> Warm {
        ART_REQUESTS.with(|calls| calls.borrow_mut().1.push(path.into()));
        Warm::Claimed
    }
    fn logo(&self, _: u16, _: &str) -> Option<PosterKey> { None }
    fn logo_warm(&self, _: u16, _: &str) -> Warm { Warm::Known }
    fn unresident(&self, _: PosterKey, _: bool) {}
    fn idle(&self) -> bool { true }
}

/// A scrolled Library keeps buffered rows for data/focus geometry, but those rows must not
/// continuously enqueue artwork. In a full source cache, two such warms alternated eviction
/// of the same cold slot and kept an otherwise settled screen decoding/uploading forever.
#[test]
fn scrolled_grid_admits_only_visible_art_and_never_rewarms_hidden_rows() {
    let _guard = nj_base::testlock::serial();
    // Source installation and observations are thread-local to this test. A descriptive draw
    // traverses the actual Part implementation while its primitive declarations avoid GL.
    crate::ui::tex::install(&ArtSpy);
    let painter = crate::ui::Painter::root();
    for episodes in [false, true] {
        let sid = crate::catalog::ServerId::from_raw(0);
        let mut fixture = Fixture::new();
        fixture.listing = crate::browse::view::ListingSnapshot::fixture(sid,
            (0..1200).map(|i| Some(crate::catalog_fetch::PmsMovie {
                sid, rk: i.to_string(), kind: if episodes { 3 } else { 0 },
                thumb: format!("/poster/{i}"), still: format!("/still/{i}"),
                ..Default::default()
            })).collect(), Vec::new()).with_library_type(if episodes {
                crate::browse::LibraryType::Episodes
            } else { crate::browse::LibraryType::Primary });
        let mut page = fixture.screen();
        let layout = page.layout;
        // Between two row snaps, so the window's buffered rows lie wholly off the panel.
        let scroll = layout.row_reveal(20) + layout.grid_pitch() * 0.6;
        page.pair.detail.set_geometry(layout, scroll, layout, scroll);
        let (lo, hi) = page.pair.detail.visible_window();
        let visible: Vec<_> = (lo..hi).filter(|&i| crate::ui::card_row::paint_visible(
            painter, page.pair.detail.rect_at(i, false, 1.0), 1.0, false)).collect();
        assert!(lo > 0 && !visible.is_empty() && visible.len() < hi - lo,
            "the fixture needs both actually visible cards and culled buffered cards: {lo}..{hi} visible {visible:?}");
        // The focused card can also be outside the viewport (e.g. while a retained page is
        // translated). Exercise its separate paint path, as well as the ordinary grid loop.
        let hidden_focus = page.key(page.pair.detail.elem_at(0).unwrap());
        for focus in [None, Some(hidden_focus)] {
            ART_REQUESTS.with(|calls| *calls.borrow_mut() = Default::default());
            let cx = fixture.cx(focus);
            {
                let _discovery = crate::ui::frame::backdrop::discover(
                    std::rc::Rc::new(RefCell::new(Default::default())));
                for _ in 0..12 {
                    let mut frame = DrawFrame::new(&cx, painter);
                    page.pair.detail.draw(&mut frame, Rect::FULL);
                }
            }
            ART_REQUESTS.with(|calls| {
                let calls = calls.borrow();
                assert!(calls.1.is_empty(), "hidden tiles must enqueue no warm requests; got {}", calls.1.len());
                let prefix = if episodes { "/still/" } else { "/poster/" };
                let expected: Vec<_> = visible.iter().map(|i| format!("{prefix}{i}")).collect();
                assert_eq!(calls.0.len(), expected.len() * 12, "visible tiles continue resolving artwork");
                for frame in calls.0.chunks_exact(expected.len()) {
                    assert_eq!(frame, expected, "hidden artwork must not enter the source by any path");
                }
            });
            ART_REQUESTS.with(|calls| *calls.borrow_mut() = Default::default());
            // The normal paint pass admits warm requests (discovery/source replay does not).
            // Translate the retained page outside the canvas so the production cull keeps all
            // primitives away from GL, but both hidden-card paths still execute normally.
            assert!(!nj_gfx::gfx::blur_source_pass());
            for _ in 0..12 {
                let mut frame = DrawFrame::new(&cx, painter.translate(2.0 * SCR_W, 0.0));
                page.pair.detail.draw(&mut frame, Rect::FULL);
            }
            ART_REQUESTS.with(|calls| {
                let calls = calls.borrow();
                assert!(calls.1.is_empty(), "hidden tiles must enqueue no warm requests; got {}", calls.1.len());
                assert!(calls.0.is_empty(), "culled tiles must not resolve artwork either");
            });
        }
    }
}

/// library-modes slice: each view's cards draw their own picture through the grid: the poster in
/// the poster, small and list views; the Thumb image, else the backdrop, in the thumb view; the
/// Banner image, else the backdrop, else the Thumb image, in the banner view.
#[test]
fn each_view_draws_its_own_picture() {
    use crate::catalog::session::ui_prefs::LibraryView;
    let _guard = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("library-modes-view-art");
    crate::ui::tex::install(&ArtSpy);
    let painter = crate::ui::Painter::root();
    let sid = crate::catalog::ServerId::from_raw(0);
    // every third title lacks the first choice of the landscape views
    let item = |i: usize| crate::catalog_fetch::PmsMovie {
        sid, rk: i.to_string(), thumb: format!("/poster/{i}"), art: format!("/art/{i}"),
        thumb_land: if i % 3 == 0 { String::new() } else { format!("/land/{i}") },
        banner: if i % 3 == 0 { String::new() } else { format!("/banner/{i}") },
        ..Default::default()
    };
    for (view, want) in [(LibraryView::Poster, ["/poster/", "/poster/"]), (LibraryView::SmallPoster, ["/poster/", "/poster/"]),
        (LibraryView::List, ["/poster/", "/poster/"]), (LibraryView::Thumb, ["/land/", "/art/"]), (LibraryView::Banner, ["/banner/", "/art/"])] {
        assert!(crate::catalog::session::ui_prefs::save(|p| p.library_view = view));
        let mut fixture = Fixture::new();
        fixture.listing = crate::browse::view::ListingSnapshot::fixture(sid, (0..36).map(|i| Some(item(i))).collect(), Vec::new());
        let mut page = fixture.screen();
        assert_eq!(page.layout.view(), view);
        ART_REQUESTS.with(|calls| *calls.borrow_mut() = Default::default());
        let cx = fixture.cx(None);
        {
            let _discovery = crate::ui::frame::backdrop::discover(std::rc::Rc::new(RefCell::new(Default::default())));
            let mut frame = DrawFrame::new(&cx, painter);
            page.pair.detail.draw(&mut frame, Rect::FULL);
        }
        ART_REQUESTS.with(|calls| {
            let calls = calls.borrow();
            assert!(!calls.0.is_empty(), "{view:?}: cards drew");
            for path in &calls.0 {
                let i: usize = path.rsplit('/').next().unwrap().parse().unwrap();
                let want = want[usize::from(i % 3 == 0)];
                assert!(path.starts_with(want), "{view:?}: card {i} asked for {path}, not {want}");
            }
        });
    }
}

