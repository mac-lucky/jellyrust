// home-layouts slice: Media Rows Layout's rows and Hero Style's heroes on Home. Classic rows under
// the default hero are every build's Home; each other layout and style reaches the geometry the
// page draws, focuses and hit-tests with.
use super::*;
use crate::catalog::session::ui_prefs::{HeroStyle, MediaRowsLayout};

struct Fixture {
    state: crate::catalog_fetch::PmsState,
}

impl Fixture {
    /// `rows` poster rows of `items` cards each.
    fn grid(rows: usize, items: usize) -> Self {
        let mut state = crate::catalog_fetch::PmsState::default();
        let adapter = std::sync::Arc::new(crate::catalog_fetch::PmsAdapter::default());
        crate::catalog_fetch::seed_grid_for_test(&mut state, &adapter, rows, items);
        Self { state }
    }
    /// One Continue Watching row (a landscape row) of `items` cards.
    fn deck(items: usize) -> Self {
        let mut state = crate::catalog_fetch::PmsState::default();
        let adapter = std::sync::Arc::new(crate::catalog_fetch::PmsAdapter::default());
        crate::catalog_fetch::seed_for_test(&mut state, &adapter, items, crate::catalog_fetch::HubState::Ready);
        Self { state }
    }
    /// My Media, Next Up and a poster row of `items` cards each.
    fn mixed(items: usize) -> Self {
        let mut state = crate::catalog_fetch::PmsState::default();
        let adapter = std::sync::Arc::new(crate::catalog_fetch::PmsAdapter::default());
        crate::catalog_fetch::seed_named_hubs_for_test(&mut state, &adapter, items,
            &[(HUB_MY_MEDIA, "", "My Media"), (HUB_NEXT_UP, "", "Next Up"), ("test.row", "", "Picks")]);
        Self { state }
    }
    fn snapshot(&self) -> crate::catalog_fetch::HubsSnapshot {
        crate::catalog_fetch::hubs_snapshot(&self.state)
    }
}

/// [`Fixture::mixed`]'s rows as Home lays them out: My Media, Next Up and the poster row.
fn mixed_rows(s: &HomeScreen) -> (usize, usize, usize) {
    let find = |f: &dyn Fn(usize) -> bool| (0..s.rows.len()).find(|&r| f(r)).expect("the fixture's row");
    (find(&|r| s.my_media(r)), find(&|r| s.rows[r].landscape && !s.my_media(r)), find(&|r| !s.rows[r].landscape))
}

/// Home on its rows with the hero's own motion done (its zoom whole, its countdown held), so what
/// moves is the rows'.
fn on_rows(view: HubsView<'_>, edit: impl FnOnce(&mut crate::catalog::session::UiPrefs)) -> HomeScreen {
    let mut s = screen_with(view, edit);
    s.snap.jump(1.0);
    s.snap_target = 1.0;
    s.hero_zoom = crate::ui::landing_hero::ZOOM_S;
    s.hero_pinned = true;
    s.layout_grid();
    s
}

fn card(s: &HomeScreen, row: usize, col: usize) -> Option<FocusKey<u32>> {
    Some(FocusKey { entry: s.entry, elem: s.rows[row].elems[col] })
}

/// Each layout's cards are Litefin's at its default size: the classic rows exactly every build's,
/// the modern posters 254 x 382 and 16:9 cards 475 x 267 31 apart from x 160, Modern Cards 16:9
/// on every row, Modern Posters posters on every row but My Media, Expanding Posters' 176 x 263
/// posters growing by 292 and its 468-wide 16:9 rows; each row's pitch is its cards, its label
/// block and the 38 + 28 under it.
#[test]
fn every_rows_layout_draws_litefins_cards_and_classic_is_todays_rows() {
    let _g = nj_base::testlock::serial();
    let (posters, deck) = (Fixture::grid(2, 12), Fixture::deck(12));
    let (posters, deck) = (posters.snapshot(), deck.snapshot());
    let classic = screen(posters.view());
    // every field: the classic row wears the poster row's style whole
    let fields = |s: crate::ui::card_row::RowStyle| (s.w, s.h, s.gap, s.margin_x, s.pop, s.k_scale, s.k_scroll, s.circular,
        s.right_reserve, s.centre_x, s.face, s.expand);
    assert_eq!(fields(classic.style(0)), fields(style(false, Default::default())), "classic is today's poster row");
    assert_eq!(classic.cards_dy(0), ROW_CARDS_DY);
    assert_eq!(classic.pitch(0), ROW_CARDS_DY + classic.style(0).h + classic.label_h(0) + row_foot(100));
    let dims = |view: HubsView<'_>, layout| {
        let s = screen_with(view, |p| p.media_rows_layout = layout);
        let sty = &s.style(0);
        (sty.w, sty.h, sty.expand, s.cards(0))
    };
    use MediaRowsLayout as L;
    assert_eq!(dims(posters.view(), L::Modern), (254.0, 382.0, 0.0, Cards::Poster));
    assert_eq!(dims(posters.view(), L::Expanded), (475.0, 267.0, 0.0, Cards::Wide));
    assert_eq!(dims(posters.view(), L::ModernPosters), (254.0, 382.0, 0.0, Cards::Poster));
    assert_eq!(dims(posters.view(), L::Expanding), (176.0, 263.0, 292.0, Cards::Poster));
    assert_eq!(dims(deck.view(), L::Modern), (475.0, 267.0, 0.0, Cards::Landscape));
    assert_eq!(dims(deck.view(), L::Expanded), (475.0, 267.0, 0.0, Cards::Landscape));
    assert_eq!(dims(deck.view(), L::ModernPosters), (254.0, 382.0, 0.0, Cards::Poster), "Continue Watching as posters");
    assert_eq!(dims(deck.view(), L::Expanding), (468.0, 263.0, 0.0, Cards::Landscape));
    for layout in [L::Modern, L::Expanded, L::ModernPosters, L::Expanding] {
        let s = screen_with(posters.view(), |p| p.media_rows_layout = layout);
        let sty = &s.style(0);
        let (a, b) = (s.card_box(0, 0, 0.0), s.card_box(0, 1, 0.0));
        assert_eq!((a.x, b.x - a.x), (content_left() + 60.0, sty.w + 31.0), "{layout:?}: from the row's padding, 31 apart");
        let label = if layout == L::Expanding { 0.0 } else { card_row::modern_label_h(true) };
        assert_eq!(s.label_h(0), label, "{layout:?}: the label block under the picture, or inside it");
        assert_eq!(s.pitch(0), ROW_TITLE_LH + 14.0 + 24.0 + sty.h + label + 38.0 + ROW_GAP, "{layout:?}");
        assert_eq!(s.rows_top(), ROWS_OVERLAP_TOP + 18.0, "{layout:?}: the modern rows pad 18 into the hero");
    }
}

/// **The expand motion** (ui/CLAUDE.md's host half of the two-tests rule): a focused Expanding
/// Posters card grows over frames, reporting while it does, the cards after it moving along by its
/// growth and the pointer's hit box the drawn one; once open it is 468 wide and Home rests. Moving
/// on closes it as the next one opens; Disable Card Scaling leaves the growth, which is no scale.
#[test]
fn an_expanding_poster_grows_moves_its_neighbours_and_rests() {
    let _g = nj_base::testlock::serial();
    nj_machine::idle::reset_for_test();
    let fixture = Fixture::grid(2, 12);
    let snapshot = fixture.snapshot();
    let view = snapshot.view();
    let _no_scaling = card_row::no_card_scaling_for_test();
    let mut s = on_rows(view, |p| p.media_rows_layout = MediaRowsLayout::Expanding);
    let rest = s.card_box(0, 3, s.grid.shelves[0].base_y);
    let focus = card(&s, 0, 2);
    assert!(presents(&mut s, view, focus, 1) > 0, "the growth reports");
    let shelf = s.grid.shelf(0);
    let e = shelf.expansion(2, &s.style(0));
    assert!(e > 0.0 && e < 1.0, "mid-growth after one frame ({e})");
    let (grown, _) = s.drawn_card_geometry(0, 2, 1.0);
    assert!((grown.w - (176.0 + e * 292.0)).abs() < 1e-3);
    let next = s.card_box(0, 3, s.grid.shelves[0].base_y);
    assert!((next.x - (rest.x + e * 292.0)).abs() < 1e-3, "the next card moves along by the growth");
    let placed = Focusable::<TestHost>::place(&s, &s.rows[0].elems[2], &cx(view, focus), At::Drawn).unwrap();
    assert_eq!(placed.rect, grown, "the pointer hits the card that is drawn");
    presents(&mut s, view, focus, 120);
    let open = s.drawn_card_geometry(0, 2, 1.0).0;
    assert!((open.w - 468.0).abs() < 0.5, "open at 468 ({})", open.w);
    assert!((s.card_box(0, 3, s.grid.shelves[0].base_y).x - (rest.x + 292.0)).abs() < 0.5);
    assert_eq!(presents(&mut s, view, focus, 30), 0, "and Home rests");
    let target = Focusable::<TestHost>::place(&s, &s.rows[0].elems[3], &cx(view, focus), At::SpringTarget).unwrap();
    assert!((target.rect.x - (rest.x + 292.0)).abs() < 0.5, "the engine sees the next card where it rests");
    let after = card(&s, 0, 3);
    presents(&mut s, view, after, 1);
    let (closing, opening) = (s.grid.shelf(0).expansion(2, &s.style(0)), s.grid.shelf(0).expansion(3, &s.style(0)));
    assert!(closing < 1.0 && opening > 0.0, "one closes as the next opens ({closing}, {opening})");
    presents(&mut s, view, after, 120);
    assert_eq!(s.grid.shelf(0).expansion(2, &s.style(0)), 0.0, "the old card is a poster again");
    assert_eq!(presents(&mut s, view, after, 30), 0);
}

/// Expanding Posters' 16:9 rows lift the focused picture 8 over frames (`translateY(-8px)` over
/// 0.25 s), reporting while it rises, and rest; the card focus left settles back the same way.
#[test]
fn an_expanding_16_9_card_rises_over_frames_and_rests() {
    let _g = nj_base::testlock::serial();
    nj_machine::idle::reset_for_test();
    let fixture = Fixture::deck(6);
    let snapshot = fixture.snapshot();
    let view = snapshot.view();
    let mut s = on_rows(view, |p| p.media_rows_layout = MediaRowsLayout::Expanding);
    assert_eq!((s.style(0).face, s.style(0).expand), (CardFace::Inside, 0.0), "premise: an Expanding Posters 16:9 row");
    let top = |s: &HomeScreen| s.card_box(0, 1, s.grid.shelves[0].base_y).y - s.grid.shelves[0].base_y;
    let rest = top(&s);
    let focus = card(&s, 0, 1);
    assert!(presents(&mut s, view, focus, 1) > 0, "the rise reports");
    let rise = rest - top(&s);
    assert!(rise > 0.0 && rise < EXPANDING_LIFT, "mid-rise after one frame ({rise})");
    presents(&mut s, view, focus, 120);
    assert!((rest - top(&s) - EXPANDING_LIFT).abs() < 0.05, "risen 8 ({})", rest - top(&s));
    assert_eq!(presents(&mut s, view, focus, 30), 0, "and Home rests");
    let next = card(&s, 0, 2);
    presents(&mut s, view, next, 1);
    let back = rest - top(&s);
    assert!(back > 0.0 && back < EXPANDING_LIFT, "the card focus left settles back over frames ({back})");
}

/// A restored Home opens each row at its saved scroll as its Media Rows Layout draws it: a row saved
/// at its modern end is not held to the classic row's end, and the card the page restores focus to
/// rests where its modern row centres it before the first frame, with nothing left to glide.
#[test]
fn a_restored_modern_home_opens_its_rows_where_they_were() {
    let _g = nj_base::testlock::serial();
    let fixture = Fixture::grid(2, 12);
    let snapshot = fixture.snapshot();
    let view = snapshot.view();
    let modern = |p: &mut crate::catalog::session::UiPrefs| p.media_rows_layout = MediaRowsLayout::Modern;
    let mut a = on_rows(view, modern);
    let end = a.grid.shelves[0].scroll_target(11, 12, &a.style(0));
    assert!(end > CardRow::new().scroll_target(11, 12, &style(false, Default::default())),
        "premise: a modern row scrolls farther than a classic one ({end})");
    let sty = a.style(0);
    a.grid.shelves[0].restore_scroll(end, 12, &sty);
    let memory = match <HomeScreen as Screen<TestHost>>::memory(&a) {
        PageMemory::Home(m) => m,
        _ => unreachable!(),
    };
    let mut b = HomeScreen::new(EntryId(7), InstanceId(10));
    modern(&mut b.prefs);
    b.restore(&memory);
    b.sync_catalog(&cx(view, None));
    assert_eq!(b.grid.shelves[0].scroll_x(), end, "the row reopens at its modern end");
    let focus = FocusKey { entry: b.entry, elem: b.rows[1].elems[6] };
    step(&mut b, view, Some(focus), &ScreenEvent::FocusMoved { from: None, to: focus, by: By::Restore });
    let want = b.grid.shelves[1].scroll_target(6, 12, &b.style(1));
    assert!(want != CardRow::new().scroll_target(6, 12, &style(false, Default::default())), "premise: the classic row rests it elsewhere");
    assert_eq!(b.grid.shelves[1].scroll_x(), want, "the restored card rests where its row centres it");
    presents(&mut b, view, Some(focus), 1);
    assert_eq!(b.grid.shelves[1].scroll_x(), want, "with nothing to glide");
}

/// Media Rows Layout switched while Home stays mounted keeps every row inside the cards the new
/// layout draws: a row scrolled to its classic end is not left past the new layout's end.
#[test]
fn a_layout_switch_keeps_every_row_inside_its_new_end() {
    let _g = nj_base::testlock::serial();
    let _session = crate::catalog::session::TempSession::new("home-layout-switch-clamp");
    let fixture = Fixture::grid(2, 24);
    let snapshot = fixture.snapshot();
    let view = snapshot.view();
    let mut s = on_rows(view, |_| {});
    let classic_end = s.grid.shelves[0].scroll_target(23, 24, &s.style(0));
    let sty = &s.style(0);
    s.grid.shelves[0].restore_scroll(classic_end, 24, sty);
    assert!(crate::catalog::session::ui_prefs::save(|p| p.media_rows_layout = MediaRowsLayout::Expanding));
    step(&mut s, view, None, &ScreenEvent::Uncover);
    let new_end = s.grid.shelves[0].scroll_target(23, 24, &s.style(0));
    assert!(new_end < classic_end, "premise: Expanding's row ends sooner ({new_end} vs {classic_end})");
    assert!(s.grid.shelves[0].scroll_x() <= new_end + 0.01, "the row is pulled inside its new end: {}", s.grid.shelves[0].scroll_x());
}

/// A wide card's picture is the item's 16:9 thumb, then its backdrop, then its poster; Use
/// Backdrops Instead of Thumbs puts the backdrop first. Modern Cards' poster rows draw it.
#[test]
fn the_wide_picture_is_the_thumb_or_with_backdrops_first_the_backdrop() {
    let _g = nj_base::testlock::serial();
    let film = PmsMovie { thumb: "/poster".into(), art: "/backdrop".into(), wide: "/thumb".into(), ..Default::default() };
    assert_eq!(wide_key(&film, false), "/thumb");
    assert_eq!(wide_key(&film, true), "/backdrop");
    let bare = PmsMovie { thumb: "/poster".into(), ..Default::default() };
    assert_eq!((wide_key(&bare, false), wide_key(&bare, true)), ("/poster", "/poster"), "the poster at the last");
    let fixture = Fixture::grid(1, 4);
    let snapshot = fixture.snapshot();
    for backdrops in [false, true] {
        let s = screen_with(snapshot.view(), |p| {
            p.media_rows_layout = MediaRowsLayout::Expanded;
            p.backdrops_over_thumbs = backdrops;
        });
        match s.art(0, &film) {
            Art::Still(Some(facts)) => assert_eq!(facts.still, wide_key(&film, backdrops)),
            _ => panic!("Modern Cards draw a poster row's items 16:9"),
        }
    }
}

/// Force Expandable Posters: in Expanding Posters and Modern, Continue Watching and Next Up draw
/// posters (expanding ones in Expanding Posters); My Media keeps its 16:9 library tiles.
#[test]
fn force_expandable_posters_makes_posters_of_every_row_but_my_media() {
    let _g = nj_base::testlock::serial();
    let fixture = Fixture::deck(6);
    let snapshot = fixture.snapshot();
    for layout in [MediaRowsLayout::Expanding, MediaRowsLayout::Modern] {
        let s = screen_with(snapshot.view(), |p| {
            p.media_rows_layout = layout;
            p.force_expandable_posters = true;
        });
        assert_eq!(s.cards(0), Cards::Poster, "{layout:?}");
        assert_eq!(s.style(0).expand > 0.0, layout == MediaRowsLayout::Expanding);
    }
    let classic = screen_with(snapshot.view(), |p| p.force_expandable_posters = true);
    assert_eq!(classic.cards(0), Cards::Landscape, "classic rows keep their shape");
}

/// Force Expandable Posters and Modern Posters make posters of Next Up and leave My Media's 16:9
/// library tiles alone: a library has no poster, and its tile never expands.
#[test]
fn my_media_keeps_its_library_tiles_under_every_poster_rule() {
    let _g = nj_base::testlock::serial();
    let fixture = Fixture::mixed(4);
    let snapshot = fixture.snapshot();
    use MediaRowsLayout as L;
    for (layout, force) in [(L::Expanding, true), (L::Modern, true), (L::ModernPosters, false), (L::ModernPosters, true)] {
        let s = screen_with(snapshot.view(), |p| {
            p.media_rows_layout = layout;
            p.force_expandable_posters = force;
        });
        let (my_media, next_up, picks) = mixed_rows(&s);
        assert_eq!(s.cards(my_media), Cards::Landscape, "{layout:?} {force}: My Media's tiles stay 16:9");
        assert_eq!(s.style(my_media).expand, 0.0, "{layout:?} {force}: and never expand");
        assert_eq!((s.cards(next_up), s.cards(picks)), (Cards::Poster, Cards::Poster), "{layout:?} {force}");
    }
}

/// Each other layout walks its poster row card by card both ways, and once the walk rests the
/// engine sees the focused card where it is drawn (an Expanding Posters card open, the cards after
/// it moved along by its growth). Down from Next Up lands on the poster whose drawn centre is
/// nearest the focused card's, wherever the two rows' pitches put it, and Up comes back.
#[test]
fn every_modern_layout_walks_its_rows_and_moves_between_them_by_drawn_centre() {
    let _g = nj_base::testlock::serial();
    let fixture = Fixture::mixed(8);
    let snapshot = fixture.snapshot();
    let view = snapshot.view();
    let rect = |s: &HomeScreen, key: FocusKey<u32>, at| Focusable::<TestHost>::place(s, &key.elem, &cx(view, Some(key)), at).unwrap().rect;
    use MediaRowsLayout as L;
    for layout in [L::Expanded, L::ModernPosters, L::Expanding] {
        let mut s = on_rows(view, |p| p.media_rows_layout = layout);
        let (_, next_up, picks) = mixed_rows(&s);
        assert_eq!(picks, next_up + 1, "premise: the poster row is under Next Up");
        let n = s.rows[picks].elems.len();
        let mut focus = card(&s, picks, 0).unwrap();
        for (dir, cols) in [(Dir::Right, (1..n).collect::<Vec<_>>()), (Dir::Left, (0..n - 1).rev().collect())] {
            for col in cols {
                presents(&mut s, view, Some(focus), 60);
                match Focusable::<TestHost>::neighbour(&s, focus, dir, &cx(view, Some(focus))) {
                    Step::Move(next) => focus = next,
                    _ => panic!("{layout:?}: {dir:?} walks to card {col}"),
                }
                assert_eq!(s.locate(focus.elem), Some(Located::Item(picks, col)), "{layout:?} {dir:?}");
            }
            presents(&mut s, view, Some(focus), 240);
            let (drawn, target) = (rect(&s, focus, At::Drawn), rect(&s, focus, At::SpringTarget));
            assert!((drawn.x - target.x).abs() < 0.5 && (drawn.w - target.w).abs() < 0.5,
                "{layout:?} {dir:?}: the engine sees the focused card where it is drawn ({drawn:?} {target:?})");
            let Some(Located::Item(_, at)) = s.locate(focus.elem) else { unreachable!() };
            if layout == L::Expanding && at + 1 < n {
                let next = rect(&s, card(&s, picks, at + 1).unwrap(), At::Drawn);
                assert!((drawn.w - 468.0).abs() < 0.5 && (next.x - (drawn.x + drawn.w + 31.0)).abs() < 0.5,
                    "{dir:?}: the focused card open, the next one moved along by its growth ({drawn:?} {next:?})");
            }
        }
        let source = card(&s, next_up, 1).unwrap();
        let owner = InputOwner::Entry(s.entry);
        let mut engine = FocusEngine::new();
        engine.set(owner, source, Some(s.rows[next_up].group), By::Dir);
        presents(&mut s, view, Some(source), 240);
        let from = rect(&s, source, At::Drawn).cx();
        let base_y = s.grid.shelves[picks].base_y;
        let want = (0..n).min_by(|&a, &b| (s.card_box(picks, a, base_y).cx() - from).abs()
            .total_cmp(&(s.card_box(picks, b, base_y).cx() - from).abs())).unwrap();
        let Outcome::Moved { to, .. } = move_from(&s, view, &mut engine, Dir::Down) else { panic!("{layout:?}: Down moves") };
        assert_eq!(s.locate(to.elem), Some(Located::Item(picks, want)), "{layout:?}: the poster under the card");
        if layout == L::Expanding {
            assert_ne!(want, 1, "premise: the rows' pitches differ, so the index is not carried");
        }
        presents(&mut s, view, Some(to), 240);
        let Outcome::Moved { to, .. } = move_from(&s, view, &mut engine, Dir::Up) else { panic!("{layout:?}: Up moves") };
        assert_eq!(to, source, "{layout:?}: and Up comes back");
    }
}

/// A modern row walks right card by card and its scroll rests the focused card's centre on the
/// rows' centre, clamped at the row's ends, as the classic row does.
#[test]
fn a_modern_row_walks_right_and_centres_its_focus() {
    let _g = nj_base::testlock::serial();
    let fixture = Fixture::grid(2, 12);
    let snapshot = fixture.snapshot();
    let view = snapshot.view();
    let mut s = on_rows(view, |p| p.media_rows_layout = MediaRowsLayout::Modern);
    let mut focus = card(&s, 0, 0).unwrap();
    for col in 1..12 {
        match Focusable::<TestHost>::neighbour(&s, focus, Dir::Right, &cx(view, Some(focus))) {
            Step::Move(next) => focus = next,
            _ => panic!("Right walks to card {col}"),
        }
        assert_eq!(s.locate(focus.elem), Some(Located::Item(0, col)));
    }
    let middle = card(&s, 0, 6);
    presents(&mut s, view, middle, 240);
    let at = s.drawn_card_geometry(0, 6, 1.0).0;
    assert!((at.cx() - row_centre_x()).abs() < 0.5, "the focused card rests on the rows' centre ({})", at.cx());
}

/// Each Hero Style seats Home's rows under the hero it draws, 24 into them (18 on modern rows):
/// the default exactly where every build did; the focus rect of the hero sits on its slide.
#[test]
fn each_hero_style_seats_homes_rows_under_it() {
    let _g = nj_base::testlock::serial();
    let fixture = Fixture::grid(3, 6);
    let snapshot = fixture.snapshot();
    let view = snapshot.view();
    let default = screen(view);
    assert_eq!((default.rows_top(), default.page_lift(), default.hero_seat()), (ROWS_TOP, PAGE_LIFT, hero_seat_rect()));
    assert_eq!(default.grid.shelves[0].base_y, ROWS_TOP);
    for (style, compact, top) in [(HeroStyle::Banner, false, 776.0), (HeroStyle::Banner, true, 550.0),
        (HeroStyle::SemiImmersive, false, 756.0), (HeroStyle::SemiImmersive, true, 540.0), (HeroStyle::Immersive, false, 522.0),
        (HeroStyle::Immersive, true, 422.0), (HeroStyle::ImmersivePerformance, true, 422.0)] {
        let s = screen_with(view, |p| {
            p.hero_style = style;
            p.hero_compact = compact;
        });
        assert_eq!(s.grid.shelves[0].base_y, top + 24.0, "{style:?} {compact}: the first row under the hero");
        assert_eq!(s.page_lift(), top + 24.0 - ROW_FOCUS_TOP);
        let seat = s.hero_seat();
        assert!(seat.y >= s.hero.slide.y && seat.y + seat.h <= s.hero.text_bottom, "{style:?} {compact}: the hero's seat");
        let modern = screen_with(view, |p| {
            p.hero_style = style;
            p.hero_compact = compact;
            p.media_rows_layout = MediaRowsLayout::Modern;
        });
        assert_eq!(modern.grid.shelves[0].base_y, top + 18.0);
    }
}

/// Reduce Motion (Large Scrolls) on Home's rows under fast key repeat: Expanding Posters' rows are
/// nearer than the threshold, so two quick Downs each glide, the second measured from the first's
/// destination still in flight rather than from where the page lags behind it.
#[test]
fn reduce_motion_glides_two_quick_row_hops() {
    use crate::ui::scroll_motion::{tests::wear, ScrollMotion, LARGE_SCROLL};
    let _g = nj_base::testlock::serial();
    let _m = wear(ScrollMotion { snap_large: true, ..Default::default() });
    let fixture = Fixture::grid(4, 6);
    let snapshot = fixture.snapshot();
    let view = snapshot.view();
    let mut s = on_rows(view, |p| p.media_rows_layout = MediaRowsLayout::Expanding);
    let (one, two) = (s.row_scroll(1), s.row_scroll(2));
    assert!(one - s.grid.scroll_y.pos < LARGE_SCROLL * SCR_H && two - one < LARGE_SCROLL * SCR_H, "premise: each hop is short");
    let (first, second) = (card(&s, 1, 0), card(&s, 2, 0));
    presents(&mut s, view, first, 1);
    assert!(s.grid.scroll_y.pos < one, "the first hop glides ({})", s.grid.scroll_y.pos);
    assert!(two - s.grid.scroll_y.pos > LARGE_SCROLL * SCR_H, "premise: the page lags past the threshold");
    presents(&mut s, view, second, 1);
    assert!(s.grid.scroll_y.pos < one, "and so does the second ({} of {two})", s.grid.scroll_y.pos);
}

// ---- content-edge slice
/// With the rail hidden Home starts at the screen's edge plus its padding: the headings at 60, the
/// classic rows' first picture at 78 on the 264 pitch, every other Media Rows Layout's first card
/// at the row's 60, the hero copy at 80; the pointer hits each card where it is drawn.
#[test]
fn home_lays_its_rows_and_hero_at_the_hidden_edge() {
    use crate::ui::hit::{HitMap, PointerKind};
    let _g = nj_base::testlock::serial();
    let _edge = crate::ui::consts::wear_edge_for_test(true);
    let fixture = Fixture::grid(2, 12);
    let snapshot = fixture.snapshot();
    let view = snapshot.view();
    let mut s = on_rows(view, |_| {});
    assert_eq!(row_title_x(), 60.0);
    assert_eq!((s.card_box(0, 0, 0.0).x, s.card_box(0, 1, 0.0).x - s.card_box(0, 0, 0.0).x), (78.0, 264.0));
    assert_eq!((s.hero.text_x, s.hero_seat().x), (80.0, 80.0), "the hero's copy");
    use MediaRowsLayout as L;
    for layout in [L::Modern, L::Expanded, L::ModernPosters, L::Expanding] {
        assert_eq!(on_rows(view, |p| p.media_rows_layout = layout).card_box(0, 0, 0.0).x, 60.0, "{layout:?}");
    }
    let focus = card(&s, 0, 2);
    presents(&mut s, view, focus, 120);
    let context = cx(view, focus);
    let mut frame = DrawFrame::new(&context, Painter::root());
    s.record_stops(&mut frame, view);
    let mut map = HitMap::new();
    map.fill(frame.into_stops());
    map.swap();
    for col in [0, 2, 4] {
        let key = card(&s, 0, col).unwrap();
        let (drawn, _) = s.drawn_card_geometry(0, col, 1.0);
        assert!(drawn.x < 1920.0, "card {col} is on screen");
        assert_eq!(map.resolve(Some(key.entry), PointerKind::Click, drawn.cx(), drawn.cy(), focus).hit, Some(key), "card {col}");
    }
}

/// Moving the content edge under Home keeps its focus where it was (the page reseats nothing) and
/// rests the focused card on the rows' new centre at once, the middle of the page beside the rail
/// or of the screen without it, and back.
#[test]
fn an_edge_change_rests_home_s_focused_card_on_the_new_centre_at_once() {
    let _g = nj_base::testlock::serial();
    let _shown = crate::ui::consts::wear_edge_for_test(false);
    let fixture = Fixture::grid(2, 12);
    let snapshot = fixture.snapshot();
    let view = snapshot.view();
    let mut s = on_rows(view, |_| {});
    let focus = card(&s, 0, 5);
    presents(&mut s, view, focus, 120);
    let centre = |s: &HomeScreen| s.drawn_card_geometry(0, 5, 1.0).0.cx();
    assert!((centre(&s) - 1010.0).abs() < 0.5, "beside the rail ({})", centre(&s));
    let hidden = crate::ui::consts::wear_edge_for_test(true);
    let (_, out, _) = step(&mut s, view, focus, &ScreenEvent::Tick(Tick { ms: 5000, dt_us: 16_000 }));
    assert!(!out.iter().any(|e| matches!(&e.fx, Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(_))))), "nothing reseats");
    assert!((centre(&s) - 960.0).abs() < 0.5, "the screen's middle, at once ({})", centre(&s));
    let placed = Focusable::<TestHost>::place(&s, &focus.unwrap().elem, &cx(view, focus), At::Drawn).unwrap();
    assert_eq!(placed.rect, s.drawn_card_geometry(0, 5, 1.0).0, "the engine's card is the drawn one");
    drop(hidden);
    step(&mut s, view, focus, &ScreenEvent::Tick(Tick { ms: 5016, dt_us: 16_000 }));
    assert!((centre(&s) - 1010.0).abs() < 0.5, "and back ({})", centre(&s));
}
// ---- end content-edge slice
