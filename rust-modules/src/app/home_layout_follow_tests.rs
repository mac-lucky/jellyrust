//! home-layouts slice: Home follows the profile's Home Screen Layout wherever it was written
//! (`Bridge::follow_home_layout`), not only while the editor that wrote it is open.
use super::*;
use super::test_support::{directory_policy_fixture, DirectoryPolicyCleanup};
use crate::catalog::session::{self, HomeLayoutRow};

/// A layout that reaches the session with no editor open (the page closed before its write was
/// durable) is laid out on the bridge's next frame, and once: reading it again does nothing.
#[test]
fn home_follows_a_layout_written_while_no_page_is_open() {
    let _guard = nj_base::testlock::serial();
    let _session = session::TempSession::new("bridge-home-layout");
    session::set_jellyfin_profile(Some("anna"));
    crate::catalog::reset_servers_for_test();
    let sid = crate::catalog::register_for_test("bridge-home-layout", "127.0.0.1", 9, "synthetic", "fixture");
    let _cleanup = DirectoryPolicyCleanup;
    let mut rig = Bridge::for_test(|| 0);
    rig.directory = directory_policy_fixture(sid, sid);
    let directory_view = rig.directory.view();
    rig.stores.hubs.seed_two_library_home_for_test(sid, directory_view);
    let rows = |rig: &Bridge| rig.stores.hubs.snapshot().view().hub_count();
    assert_eq!(rows(&rig), 1, "premise: one row");
    let unchanged = rig.hubs_catalog_gen_for_test();
    rig.follow_home_layout();
    assert_eq!(rig.hubs_catalog_gen_for_test(), unchanged, "no layout, nothing laid out");
    let hide = HomeLayoutRow { id: "home.movies.recent".into(), hidden: true, ..Default::default() };
    assert!(session::save_layout(&session::current_profile_key(), vec![hide]));
    rig.follow_home_layout();
    assert_eq!(rows(&rig), 0, "the hidden row leaves Home");
    let laid = rig.hubs_catalog_gen_for_test();
    rig.follow_home_layout();
    assert_eq!(rig.hubs_catalog_gen_for_test(), laid, "the same layout is laid out once");
    let show = HomeLayoutRow { id: "home.movies.recent".into(), hidden: false, ..Default::default() };
    assert!(session::save_layout(&session::current_profile_key(), vec![show]));
    rig.follow_home_layout();
    assert_eq!(rows(&rig), 1, "and comes back when shown");
    session::set_jellyfin_profile(None);
}
