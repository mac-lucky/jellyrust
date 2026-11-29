use super::*;
use crate::ui::table::TableView;
use nj_machine::machine::Stamped;
use nj_machine::present::Present;
use nj_platform::i18n::{language_on_this_thread_for_test, Preference, SHIPPED};

fn entry(id: &str, title: &str, hidden: bool) -> LayoutEntry {
    LayoutEntry { id: id.into(), title: title.into(), hidden }
}

fn home() -> Vec<LayoutEntry> {
    vec![entry("home.mymedia", "My Media", false), entry("home.continue", "Continue watching", false),
        entry("home.nextup", "Next Up", false), entry("movie.recentlyadded.7", "Recently added in Films", false)]
}

/// A page with `entries` landed, as the bridge answers its ask.
fn page_with(entries: Vec<LayoutEntry>) -> HomeLayoutPage {
    let mut page = HomeLayoutPage::new(EntryId(1));
    let (reply, receipt) = std::sync::mpsc::channel();
    reply.send(entries).unwrap();
    page.load = Some(receipt);
    assert!(page.poll_load());
    page.rebuild();
    page
}

fn effects(page: &mut HomeLayoutPage, key: u32) -> Vec<Stamped<InnerHost>> {
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
    page.activate(key, &mut fx);
    out
}

fn written(out: Vec<Stamped<InnerHost>>) -> Vec<Vec<(String, bool)>> {
    out.into_iter().filter_map(|e| match e.fx {
        Fx::App(AppFx::Preferences(PreferenceCmd::HomeLayout { rows, .. })) =>
            Some(rows.into_iter().map(|r| (r.id, r.hidden)).collect()),
        _ => None,
    }).collect()
}

/// The key of `act` under the Home row `id`, wherever the row stands now.
fn key_of(page: &HomeLayoutPage, id: &str, act: Act) -> u32 {
    let i = page.form.index_of(&(id.to_string(), act)).unwrap();
    page.form.key_at(i).unwrap().0
}

fn order(page: &HomeLayoutPage) -> Vec<&str> {
    page.state.entries.iter().map(|e| e.id.as_str()).collect()
}

/// Every Home row is a section under its own name with Litefin's three controls; the top row's
/// Move up and the last row's Move down do nothing, and a hidden row's switch is off.
#[test]
fn every_home_row_lists_move_up_move_down_and_its_switch() {
    let _language = language_on_this_thread_for_test(Preference::En);
    let mut rows = home();
    rows[2].hidden = true;
    let page = page_with(rows);
    let t = &page.form.table;
    assert_eq!(t.sections.len(), 4);
    assert_eq!(t.sections[1].header, "Continue watching");
    let labels: Vec<_> = t.sections[0].rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(labels, ["Move up", "Move down", "Shown on Home"]);
    assert!(t.sections[0].rows[0].dim && !t.sections[0].rows[1].dim, "the top row cannot move up");
    assert!(t.sections[3].rows[1].dim, "the last row cannot move down");
    assert_eq!(t.sections[2].rows[2].toggle, Some(false), "Next Up is hidden");
    assert_eq!(t.sections[1].rows[2].toggle, Some(true));
}

/// A move writes the whole list, top first, and the moved row keeps the control that moved it:
/// its key is the row's, wherever the row now stands. Hiding writes the row hidden.
#[test]
fn a_move_writes_the_whole_list_and_focus_stays_on_the_moved_row() {
    let _language = language_on_this_thread_for_test(Preference::En);
    let mut page = page_with(home());
    let up = key_of(&page, "home.nextup", Act::Up);
    let at = page.form.index_of_key(RowKey(up)).unwrap();
    let out = effects(&mut page, up);
    assert_eq!(order(&page), ["home.mymedia", "home.nextup", "home.continue", "movie.recentlyadded.7"]);
    assert_eq!(written(out), [vec![("home.mymedia".into(), false), ("home.nextup".into(), false),
        ("home.continue".into(), false), ("movie.recentlyadded.7".into(), false)]]);
    assert_eq!(key_of(&page, "home.nextup", Act::Up), up, "the control keeps its key");
    assert!(page.form.index_of_key(RowKey(up)).unwrap() < at, "and its row moved up the page");
    let down = key_of(&page, "home.mymedia", Act::Down);
    let _ = effects(&mut page, down);
    assert_eq!(order(&page)[..2], ["home.nextup", "home.mymedia"]);
    let first_up = key_of(&page, "home.nextup", Act::Up);
    assert!(written(effects(&mut page, first_up)).is_empty(), "the top row's Move up writes nothing");
    let hide = key_of(&page, "home.continue", Act::Shown);
    let out = effects(&mut page, hide);
    assert!(written(out)[0].contains(&("home.continue".to_string(), true)));
    assert_eq!(page.form.table.sections[2].rows[2].toggle, Some(false), "the switch shows its flip at once");
}

/// A durable write changes nothing on the page (Home follows the session itself); a failed one
/// says so.
#[test]
fn a_failed_write_says_so() {
    let mut page = page_with(home());
    let (reply, receipt) = std::sync::mpsc::channel();
    page.save = Some(receipt);
    reply.send(true).unwrap();
    assert!(!page.poll_save(), "a durable write leaves the page as it is");
    assert_eq!(page.state.status, Status::Ready);
    let (reply, receipt) = std::sync::mpsc::channel();
    page.save = Some(receipt);
    reply.send(false).unwrap();
    assert!(page.poll_save());
    assert_eq!(page.state.status, Status::SaveFailed);
}

/// While Home has no rows the page keeps asking, but an answer it already shows invalidates
/// nothing: after the first landing the page is quiet however long it stays open (ui/CLAUDE.md's
/// quiet-at-rest half); rows that land later invalidate it once.
#[test]
fn an_empty_answer_asked_again_repaints_nothing() {
    let _g = nj_base::testlock::serial();
    let _language = language_on_this_thread_for_test(Preference::En);
    let mut page = HomeLayoutPage::new(EntryId(1));
    static MEASURE: crate::ui::fixture::FixtureMeasure = crate::ui::fixture::FixtureMeasure;
    let context: Cx<'_, InnerHost> = Cx {
        views: crate::stores::browse::DirectoryView::empty_for_test(),
        tick: nj_machine::machine::Tick::default(),
        measure: &MEASURE,
        press: nj_machine::machine::PressRead::default(),
        focus: nj_machine::machine::FocusRead::default(),
        owner: nj_machine::machine::InputOwner::Entry(EntryId(1)),
    };
    let mut present = Present::new();
    present.take(0);
    let mut run = |page: &mut HomeLayoutPage, frames: u32, answer: &dyn Fn() -> Vec<LayoutEntry>| {
        let (mut asks, mut repaints) = (0, 0);
        for frame in 1..=frames {
            let mut out = Vec::new();
            {
                let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
                page.step(&ScreenEvent::Tick(nj_machine::machine::Tick { ms: frame * 16, dt_us: 16_000 }), &context, &mut fx);
            }
            for e in out {
                if let Fx::App(AppFx::Preferences(PreferenceCmd::HomeLayoutRows { reply })) = e.fx {
                    asks += 1;
                    reply.send(answer()).unwrap();
                }
            }
            // the page's own invalidations (a moving table's frames are motion, not these)
            repaints += u32::from(present.why().is_some());
            present.take(0);
        }
        (asks, repaints)
    };
    let (asks, repaints) = run(&mut page, 180, &Vec::new);
    assert!(asks >= 5, "it keeps asking while Home has none ({asks})");
    assert_eq!(repaints, 1, "and repaints only when the first answer lands");
    let (_, repaints) = run(&mut page, 60, &home);
    assert_eq!(repaints, 1, "rows that land later repaint it once");
    assert_eq!(page.state.entries.len(), 4);
}

/// The page's app-owned text fits in every shipped language: its controls, its statuses, and the
/// Home page's read-outs of the layout.
#[test]
fn the_home_layout_page_fits_in_every_language() {
    let _g = nj_base::testlock::serial();
    let mut out = Vec::new();
    let w = RouteLayout::panel().sectioned_table().w;
    for language in SHIPPED {
        let _language = language_on_this_thread_for_test(language);
        let tag = language.tag();
        let mut rows = home();
        rows[1].hidden = true;
        out.extend(page_with(rows).form.table.app_fit_failures(w, &format!("{tag} layout")));
        for (status, empty) in [(Status::Loading, true), (Status::Ready, false), (Status::Ready, true), (Status::SaveFailed, false)] {
            let line = copy(status, empty);
            if RouteLayout::panel_subtitle(line).with_measure(&nj_base::fontcov::advances::ShippedMeasure)
                .truncates(RouteLayout::panel().narrative.w) {
                out.push(format!("{tag} {status:?}: {line:?} is cut"));
            }
        }
        let readouts = [msg::settings_home_layouts_layout_default().to_string(), msg::settings_home_layouts_layout_custom().to_string(),
            msg::settings_home_layouts_layout_hidden(1), msg::settings_home_layouts_layout_hidden(12)];
        let section = readouts.iter().fold(Section::new(""), |s, v| s.row(Row::new(msg::settings_home_layouts_layout()).value(v.clone())));
        let mut table = TableView::new();
        super::super::family::style_page_table(&mut table);
        table.set_sections(vec![section], 0, false);
        out.extend(table.app_fit_failures(w, &format!("{tag} Home read-outs")));
    }
    crate::ui::table::assert_no_fit_failures(&out);
}
