//! Theme color's swatch grid: Litefin's ten-a-row walk, the current swatch seated and marked,
//! a pick written through the row and popped on its receipt, and every name fitting its pill in
//! every shipped language.
use super::*;
use super::super::tests::{context, drive, popped, preference_commands, tick};
use crate::ui::draw_census::{capture_prims, Prim};
use crate::ui::screen::{Dir, Focusable, Step};

fn page_at(index: usize) -> (SwatchPage, crate::catalog::session::TempSession) {
    let session = crate::catalog::session::TempSession::new("swatch-grid");
    assert!(crate::catalog::session::ui_prefs::save(|p| super::super::super::ui_pref_rows::row(THEME_COLOR).map_or((), |r| (r.set)(p, index as u8))));
    (SwatchPage::new(EntryId(0)), session)
}

fn f(v: u64) -> f32 {
    f32::from_bits(v as u32)
}
/// A recorded rounded rect's frame and fill.
fn rrects(prims: &[Prim]) -> Vec<(Rect, [f32; 4])> {
    prims.iter().filter(|p| p.tag == 2).map(|p| (p.at, [3, 4, 5, 6].map(|i| f(p.values[i])))).collect()
}

fn step(page: &SwatchPage, from: usize, dir: Dir) -> Option<usize> {
    let cx = context(from as u32);
    match Focusable::<InnerHost>::neighbour(page, FocusKey { entry: EntryId(0), elem: from as u32 }, dir, &cx) {
        Step::Move(to) => Some(to.elem as usize),
        Step::Edge => None,
    }
}

/// Ten a row, five rows, in Litefin's order: every arrow moves one swatch or stops at the edge,
/// LEFT off the first column is the crumb's BACK, and the grid opens on the current swatch.
#[test]
fn the_grid_walks_ten_a_row_and_opens_on_the_current_swatch() {
    let _serial = nj_base::testlock::serial();
    let (page, _session) = page_at(13);
    assert_eq!(SWATCHES.len(), 50);
    for i in 0..50 {
        let (row, col) = (i / 10, i % 10);
        assert_eq!(step(&page, i, Dir::Right), (col < 9).then_some(i + 1), "{i} right");
        assert_eq!(step(&page, i, Dir::Left), (col > 0).then(|| i - 1), "{i} left");
        assert_eq!(step(&page, i, Dir::Down), (row < 4).then_some(i + 10), "{i} down");
        assert_eq!(step(&page, i, Dir::Up), (row > 0).then(|| i - 10), "{i} up");
    }
    let cx = context(13);
    let mut groups = Vec::new();
    Focusable::<InnerHost>::groups(&page, &cx, &mut groups);
    assert_eq!(groups.len(), 1);
    assert!(matches!(groups[0].edge[2], EdgeRule::Nav(nj_machine::machine::NavOpKind::Back)), "LEFT off the grid is BACK");
    assert!(matches!(groups[0].kind, GroupKind::Grid { cols: 10, .. }));
    let from = Placed { rect: Rect::FULL, rest_rect: Rect::FULL, clip: Rect::FULL, index: None };
    assert_eq!(Focusable::<InnerHost>::seat(&page, GRID, from, &cx).elem, 13, "Litefin opens on the current swatch");
    assert_eq!((page.state.selected, page.state.checked), (13, 13));
}

/// Litefin's geometry: 44px circles on a 77.6 x 60 pitch inside the content panel, a focused one's
/// 1.22 pop clear of its neighbours, and `place` is the drawn cell.
#[test]
fn the_swatches_stand_on_litefins_pitch_inside_the_panel() {
    let content = RouteLayout::panel().content;
    let cx = context(0);
    let (_serial, (page, _session)) = (nj_base::testlock::serial(), page_at(0));
    for i in 0..50 {
        let r = SwatchPage::cell(i);
        assert_eq!((r.w, r.h), (44.0, 44.0));
        assert!(r.x >= content.x && r.x + r.w <= content.x + content.w && r.y >= content.y && r.y + r.h <= content.y + content.h,
            "{i} inside the panel: {r:?} in {content:?}");
        let placed = Focusable::<InnerHost>::place(&page, &(i as u32), &cx, At::SpringTarget).unwrap();
        assert_eq!(placed.rest_rect, r, "{i}: place is the drawn cell");
        if i % 10 < 9 {
            let next = SwatchPage::cell(i + 1);
            assert!((next.x - r.x - 77.6).abs() < 1e-3, "{i}: Litefin's column pitch");
            assert!(r.scaled(1.22).x + r.scaled(1.22).w < next.x, "{i}: a popped swatch clears its neighbour");
        }
        if i < 40 {
            assert!((SwatchPage::cell(i + 10).y - r.y - 60.0).abs() < 1e-3, "{i}: Litefin's row pitch");
        }
    }
}

/// The current swatch is drawn with the white rim and dot, the focused one popped; every swatch is
/// drawn in its own code.
#[test]
fn the_grid_draws_every_swatch_in_its_code_and_marks_the_current_one() {
    let _serial = nj_base::testlock::serial();
    let (mut page, _session) = page_at(29);
    let cx = context(29);
    let prims = capture_prims(|| {
        let mut f = DrawFrame::new(&cx, crate::ui::Painter::recording());
        Screen::<InnerHost>::draw(&mut page, &mut f);
    });
    let rrects = rrects(&prims);
    for (i, &code) in SWATCHES.iter().enumerate() {
        let s = if i == 29 { theme::swatches::FOCUS_SCALE } else { 1.0 };
        let fill = SwatchPage::cell(i).scaled(s).inset((theme::swatches::RIM_W + theme::swatches::INSET) * s);
        assert!(rrects.iter().any(|(r, col)| (r.x - fill.x).abs() < 0.01 && (r.w - fill.w).abs() < 0.01 && *col == theme::swatch(code)),
            "swatch {i} drawn in its code");
    }
    let marks = rrects.iter().filter(|(r, col)| r.w == theme::swatches::MARK_D && *col == theme::swatches::MARK).count();
    assert_eq!(marks, 1, "one current swatch");
    let rims: Vec<_> = prims.iter().filter(|p| p.tag == 3).map(|p| [3, 4, 5, 6].map(|i| f(p.values[i]))).collect();
    assert_eq!(rims.iter().filter(|c| **c == theme::swatches::rim_current()).count(), 1, "the current swatch alone has the white rim");
    assert_eq!(rims.iter().filter(|c| **c == theme::swatches::rim()).count(), 49, "every other one the faint rim");
}

/// OK on the current swatch pops with no write; OK on another writes it through the Theme color
/// row and pops on the durable receipt.
#[test]
fn a_pick_writes_through_the_row_and_pops_on_its_receipt() {
    let _serial = nj_base::testlock::serial();
    let (mut page, _session) = page_at(0);
    let emitted = drive(&mut page, ScreenEvent::Activate(0), 0);
    assert!(popped(&emitted), "the current swatch is no change");
    assert_eq!(preference_commands(&emitted), 0);
    let emitted = drive(&mut page, ScreenEvent::Activate(13), 13);
    let Some(Fx::App(AppFx::Preferences(PreferenceCmd::Ui { key, value, reply }))) = emitted.into_iter().map(|e| e.fx)
        .find(|fx| matches!(fx, Fx::App(AppFx::Preferences(_)))) else { panic!("expected the Theme color write") };
    assert_eq!((key, value), (THEME_COLOR, 13));
    assert!(page.state.io.busy);
    assert!(!popped(&drive(&mut page, tick(), 13)), "the page waits for the receipt");
    reply.send(true).unwrap();
    assert!(popped(&drive(&mut page, tick(), 13)), "a durable receipt pops the grid");
}

/// The pill on the title line names the focused swatch: in every shipped language, every name fits
/// whole beside the page's title, its right edge on the grid's.
#[test]
fn every_swatch_name_fits_its_pill_beside_the_title_in_every_language() {
    use nj_machine::machine::Measure;
    let measure = nj_base::fontcov::advances::ShippedMeasure;
    let header = RouteLayout::panel().narrative;
    let mut out = Vec::new();
    for language in nj_platform::i18n::SHIPPED {
        let _guard = nj_platform::i18n::language_on_this_thread_for_test(language);
        let title_w = measure.width_str(FIELD.title(), crate::ui::route_screen::panel::TITLE_SZ, false) / crate::ui::fit::HEADROOM;
        for i in 0..SWATCHES.len() {
            let (pill, name, text_w) = SwatchPage::preview(i, &measure);
            assert!(!name.is_empty(), "{} swatch {i} has a name", language.tag());
            let natural = measure.width_str(name, PREVIEW_SZ, false);
            let grid_right = RouteLayout::panel().content.x + theme::swatches::GRID_W;
            if (text_w - natural).abs() > 0.01 || pill.x < header.x + title_w + theme::space::MD || pill.x + pill.w > header.x + header.w
                || (pill.x + pill.w - grid_right).abs() > 0.01 {
                out.push(format!("{} {name}: pill {pill:?} beside a {title_w} title in {header:?}", language.tag()));
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}
