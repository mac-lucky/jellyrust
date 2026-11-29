//! home-layouts slice: **Home Screen Layout applied to Home's rows** (Litefin's
//! `HomeLayoutManager`): a profile's saved order and visibility (`Session::home_layouts`) over the
//! rows the merge built in the server's order. Pure, so the rule is graded on the host.
//!
//! A row the profile placed takes its saved place; a row it never placed (a library created since,
//! a row switched on in Settings) keeps its server neighbour: it lands right after the nearest row
//! above it in the server's order, or first. That is Litefin's own placement of a new Trending row
//! (after Continue Watching) and a new recommendation row (after Next Up) as one rule; where Litefin
//! appends a new library's row at the end, it follows the row above it here. A row the profile
//! placed that Home no longer has is skipped.
use crate::catalog::session::HomeLayoutRow;

/// One Home row as the layout editor lists it: its identifier, its heading and whether the profile
/// hid it.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LayoutEntry {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) hidden: bool,
}

/// The order `ids` (Home's rows in the server's order) take under `saved`: each row's position in
/// `ids` and whether it is hidden, top first. Rows sharing an identifier (one hub on two servers)
/// move together and keep their own order.
pub(crate) fn arrange(ids: &[&str], saved: &[HomeLayoutRow]) -> Vec<(usize, bool)> {
    let place = |id: &str| saved.iter().position(|r| r.id == id);
    let mut out: Vec<usize> = (0..ids.len()).filter(|&i| place(ids[i]).is_some()).collect();
    out.sort_by_key(|&i| place(ids[i])); // stable: a shared identifier keeps its rows' order
    for i in (0..ids.len()).filter(|&i| place(ids[i]).is_none()) {
        let at = (0..i).rev().find_map(|j| out.iter().position(|&k| k == j)).map_or(0, |p| p + 1);
        out.insert(at, i);
    }
    out.into_iter().map(|i| (i, place(ids[i]).is_some_and(|p| saved[p].hidden))).collect()
}

/// `rows` (Home's rows in the server's order, each named by `id` and headed by `title`) laid out
/// by `saved`: the rows Home draws, and every row in the editor's order with its visibility. With
/// nothing saved the rows are returned untouched and the list is empty (the editor then lists
/// Home's rows as they stand), so a profile that never edited its layout publishes what every
/// build before the setting did.
pub(crate) fn lay_out<T>(rows: Vec<T>, saved: &[HomeLayoutRow], id: impl Fn(&T) -> &str, title: impl Fn(&T) -> &str)
    -> (Vec<T>, Vec<LayoutEntry>) {
    if saved.is_empty() {
        return (rows, Vec::new());
    }
    let ids: Vec<&str> = rows.iter().map(&id).collect();
    let order = arrange(&ids, saved);
    let mut entries: Vec<LayoutEntry> = Vec::with_capacity(order.len());
    for &(i, hidden) in &order {
        if !entries.iter().any(|e| e.id == ids[i]) {
            entries.push(LayoutEntry { id: ids[i].to_string(), title: title(&rows[i]).to_string(), hidden });
        }
    }
    let mut slots: Vec<Option<T>> = rows.into_iter().map(Some).collect();
    let shown = order.into_iter().filter(|&(_, hidden)| !hidden).filter_map(|(i, _)| slots[i].take()).collect();
    (shown, entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved(rows: &[(&str, bool)]) -> Vec<HomeLayoutRow> {
        rows.iter().map(|&(id, hidden)| HomeLayoutRow { id: id.into(), hidden, ..Default::default() }).collect()
    }

    const HOME: [&str; 5] = ["home.mymedia", "home.continue", "home.nextup", "movie.recentlyadded.1", "tv.recentlyadded.2"];

    #[test]
    fn nothing_saved_is_the_servers_order_untouched() {
        let (rows, entries) = lay_out(HOME.to_vec(), &[], |r: &&str| *r, |r: &&str| *r);
        assert_eq!(rows, HOME);
        assert!(entries.is_empty(), "the editor lists Home's rows as they stand");
    }

    #[test]
    fn a_saved_order_and_a_hidden_row_are_what_home_draws() {
        let s = saved(&[("home.continue", false), ("home.mymedia", false), ("tv.recentlyadded.2", false),
            ("home.nextup", true), ("movie.recentlyadded.1", false)]);
        let (rows, entries) = lay_out(HOME.to_vec(), &s, |r: &&str| *r, |r: &&str| *r);
        assert_eq!(rows, ["home.continue", "home.mymedia", "tv.recentlyadded.2", "movie.recentlyadded.1"]);
        assert_eq!(entries.iter().map(|e| (e.id.as_str(), e.hidden)).collect::<Vec<_>>(), [("home.continue", false),
            ("home.mymedia", false), ("tv.recentlyadded.2", false), ("home.nextup", true), ("movie.recentlyadded.1", false)]);
    }

    /// A row the profile never placed keeps its server neighbour; one Home lost is skipped.
    #[test]
    fn an_unplaced_row_lands_beside_its_server_neighbour() {
        let s = saved(&[("home.nextup", false), ("home.continue", false), ("gone.row", false), ("home.mymedia", false)]);
        let ids = ["home.mymedia", "home.continue", "home.trending.movies", "home.nextup", "movie.recentlyadded.1"];
        let order: Vec<&str> = arrange(&ids, &s).into_iter().map(|(i, _)| ids[i]).collect();
        assert_eq!(order, ["home.nextup", "movie.recentlyadded.1", "home.continue", "home.trending.movies", "home.mymedia"]);
        let first = ["home.new", "home.continue"];
        let order: Vec<&str> = arrange(&first, &saved(&[("home.continue", false)])).into_iter().map(|(i, _)| first[i]).collect();
        assert_eq!(order, ["home.new", "home.continue"], "a row with nothing above it stays first");
    }

    #[test]
    fn rows_sharing_an_identifier_move_together() {
        let ids = ["home.nextup", "movie.recentlyadded.1", "home.nextup"];
        let order = arrange(&ids, &saved(&[("movie.recentlyadded.1", false), ("home.nextup", false)]));
        assert_eq!(order, [(1, false), (0, false), (2, false)]);
        let (_, entries) = lay_out(ids.to_vec(), &saved(&[("home.nextup", true)]), |r: &&str| *r, |r: &&str| *r);
        assert_eq!(entries.len(), 2, "the editor lists a shared identifier once");
    }
}

/// The layout as the Hubs store publishes it: Home draws the profile's order and the editor lists
/// the rows it hid, and a changed layout is laid out again without asking the server.
#[cfg(test)]
mod store_tests {
    use super::super::{commit, hubs_snapshot, merge_with_scope, run_with_scope, BrowseScope, PmsAdapter, PmsMovie, PmsState, Shelf,
        SourceBuild, Src};
    use crate::catalog::session::{self, HomeLayoutRow};
    use crate::catalog::ServerId;
    use std::sync::Arc;

    fn shelf(id: &str, title: &str, first: usize) -> Shelf {
        Shelf { title: title.into(), hub_id: id.into(), key: String::new(), total: 2,
            items: (first..first + 2).map(|i| PmsMovie { rk: i.to_string(), title: format!("t{i}"), ..PmsMovie::default() }).collect() }
    }

    fn titles(state: &PmsState) -> Vec<String> {
        let snap = hubs_snapshot(state);
        let view = snap.view();
        (0..view.hub_count()).map(|i| view.hub(i).unwrap().title.to_string()).collect()
    }

    #[test]
    fn home_draws_the_profiles_layout_and_the_editor_lists_what_it_hid() {
        let _g = nj_base::testlock::serial();
        let _session = session::TempSession::new("home-layout-store");
        session::set_jellyfin_profile(Some("anna"));
        let mut state = PmsState::default();
        let adapter = Arc::new(PmsAdapter::default());
        let mut src = Src::new(ServerId::UNSET, String::new());
        src.last = Some(SourceBuild { cw: Vec::new(), shelves: vec![shelf("home.nextup", "Next Up", 1),
            shelf("movie.recentlyadded.1", "Films", 10), shelf("tv.recentlyadded.2", "Shows", 20)] });
        state.srcs = vec![src];
        let scope = BrowseScope::standalone();
        let build = merge_with_scope(&state.srcs, &scope);
        commit(&mut state, build);
        assert_eq!(titles(&state), ["Next Up", "Films", "Shows"], "the server's order by default");
        let ids = |entries: Vec<super::LayoutEntry>| entries.into_iter().map(|e| (e.id, e.hidden)).collect::<Vec<_>>();
        assert_eq!(ids(hubs_snapshot(&state).view().layout_entries()), [("home.nextup".into(), false),
            ("movie.recentlyadded.1".into(), false), ("tv.recentlyadded.2".into(), false)]);
        let row = |id: &str, hidden| HomeLayoutRow { id: id.into(), hidden, ..Default::default() };
        assert!(session::save_layout(&session::current_profile_key(),
            vec![row("tv.recentlyadded.2", false), row("home.nextup", true), row("movie.recentlyadded.1", false)]));
        let _ = run_with_scope(&mut state, &adapter, crate::stores::hubs::HubsCmd::Relayout, &scope);
        assert_eq!(titles(&state), ["Shows", "Films"], "moved and hidden, from the rows the store holds");
        assert_eq!(ids(hubs_snapshot(&state).view().layout_entries()), [("tv.recentlyadded.2".into(), false),
            ("home.nextup".into(), true), ("movie.recentlyadded.1".into(), false)], "the editor still lists the hidden row");
        session::set_jellyfin_profile(Some("ben"));
        let _ = run_with_scope(&mut state, &adapter, crate::stores::hubs::HubsCmd::Relayout, &scope);
        assert_eq!(titles(&state), ["Next Up", "Films", "Shows"], "another profile keeps the server's order");
        session::set_jellyfin_profile(None);
    }

    /// A row the profile hid that Home lacks while the editor writes (Next Up caught up, a server
    /// offline) is still hidden, in its place, once it is back.
    #[test]
    fn a_hidden_row_absent_during_an_edit_stays_hidden() {
        let _g = nj_base::testlock::serial();
        let _session = session::TempSession::new("home-layout-absent");
        session::set_jellyfin_profile(Some("anna"));
        let mut state = PmsState::default();
        let scope = BrowseScope::standalone();
        let land = |state: &mut PmsState, shelves: Vec<Shelf>| {
            let mut src = Src::new(ServerId::UNSET, String::new());
            src.last = Some(SourceBuild { cw: Vec::new(), shelves });
            state.srcs = vec![src];
            let build = merge_with_scope(&state.srcs, &scope);
            commit(state, build);
        };
        let row = |id: &str, hidden| HomeLayoutRow { id: id.into(), hidden, ..Default::default() };
        assert!(session::save_layout(&session::current_profile_key(),
            vec![row("home.nextup", true), row("movie.recentlyadded.1", false), row("tv.recentlyadded.2", false)]));
        land(&mut state, vec![shelf("movie.recentlyadded.1", "Films", 10), shelf("tv.recentlyadded.2", "Shows", 20)]);
        assert!(hubs_snapshot(&state).view().layout_entries().iter().all(|e| e.id != "home.nextup"),
            "premise: the editor lists the rows Home has");
        // the editor moves Shows up and writes the list it shows
        assert!(session::save_layout(&session::current_profile_key(),
            vec![row("tv.recentlyadded.2", false), row("movie.recentlyadded.1", false)]));
        land(&mut state, vec![shelf("home.nextup", "Next Up", 1), shelf("movie.recentlyadded.1", "Films", 10),
            shelf("tv.recentlyadded.2", "Shows", 20)]);
        assert_eq!(titles(&state), ["Shows", "Films"], "Next Up is back, and still hidden");
        session::set_jellyfin_profile(None);
    }
}
