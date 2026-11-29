//! Root mounting, the category list, a category page's switches, BACK/focus restore, and the
//! surface's own logical-state hash across its inner stack.

use super::*;
#[allow(unused_imports)]
use super::test_support::*;
use crate::ui::form::Activation;
use nj_machine::machine::{Edge, InputEvent, InputKind, Source};
use nj_machine::present::Present;
use crate::ui::screen::By;

/// Mounting the surface at its `Root` page runs the inner stack's own lifecycle (spec 3.4) and
/// names the root - the heartbeat's `overlay=` before anything has been pressed.
#[test]
fn mounting_the_surface_names_its_root_page() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("surface-mount");
    let s = surface_at(SettingsPage::Root);
    assert_eq!(name(&s), word::SETTINGS);
    assert_eq!(s.inner.depth(), 1);
    assert_eq!(s.kind, Family::Settings);
}

/// Signed out there is no Account to show: the root does not list it, and About opens its
/// documents as before.
#[test]
fn signed_out_the_root_hides_account_and_about_opens_its_documents() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("root-signed-out-account");
    let page = RootPage::new(EntryId(0), cx(None).views);
    assert!(page.form.index_of(&SettingsCategory::Account).is_none());
    let mut s = surface_at(SettingsPage::Root);
    press(&mut s, cat_key(SettingsCategory::About));
    assert_eq!(s.inner.top().unwrap().arg, SettingsPage::Category(SettingsCategory::About));
    assert_eq!(name(&s), word::CATEGORY);
    press(&mut s, row_key(RowId::About));
    assert_eq!(s.inner.depth(), 3, "root, About, the About document");
    assert_eq!(name(&s), word::LEGAL);
    assert!(!crate::catalog::session::peek().auto_sign_in());
}

#[test]
fn a_multi_user_account_page_toggles_automatically_sign_in_in_place() {
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("account-auto-toggle");
    let mut s = surface_at(SettingsPage::Category(SettingsCategory::Account));
    press(&mut s, row_key(RowId::AutoSignIn));
    nj_base::storage_worker::drain_for_test();
    assert_eq!(name(&s), word::CATEGORY, "OK on the switch must not push a page");
    assert_eq!(s.inner.depth(), 2);
    assert!(crate::catalog::session::peek().auto_sign_in(), "the queued switch is durable after the worker completes");
    press(&mut s, row_key(RowId::AutoSignIn));
    nj_base::storage_worker::drain_for_test();
    assert!(!crate::catalog::session::peek().auto_sign_in());
    assert_eq!(s.inner.depth(), 2);
}

#[test]
fn right_on_automatically_sign_in_does_not_push() {
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("account-auto-right");
    let mut s = surface_at(SettingsPage::Category(SettingsCategory::Account));
    let row = FocusKey { entry: EntryId(0), elem: row_key(RowId::AutoSignIn) };
    step(&mut s, ScreenEvent::FocusMoved { from: None, to: row, by: By::Dir }, Some(row));
    let right: ScreenEvent<InnerHost> = ScreenEvent::Input(InputEvent {
        at: Tick::default(),
        source: Source::Sdl,
        kind: InputKind::Key { key: Key::Right, sym: 0, wcode: 0, edge: Edge::Down, at_edge: true },
    });
    let _ = step(&mut s, right, Some(row));
    assert_eq!(s.inner.depth(), 2, "RIGHT on a switch is not rule 8");
    assert!(!crate::catalog::session::peek().auto_sign_in());
    assert_eq!(name(&s), word::CATEGORY);
}

/// **BACK at the surface's own root does not touch the inner stack, and it is not swallowed
/// either** - `Handled::No` is exactly what tells the CONTAINER (the outer `ModalStack`) it
/// may dismiss the surface.
#[test]
fn back_at_the_surface_s_own_root_is_not_handled() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("surface-back-root");
    let mut s = surface_at(SettingsPage::Root);
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
    let handled = <RouteSurface as Machine<InnerHost>>::step(&mut s, &back_key(), &cx(None), &mut fx);
    assert_eq!(handled, Handled::No, "the surface's own stack has nothing to pop at depth 1");
    assert_eq!(s.inner.depth(), 1, "...and nothing about the stack moved while deciding that");
}

/// **Entering a category and BACK returns to that category on the root** (spec 7.3 step 4): the
/// engine seats focus on the category, OK pushes its page, and BACK hands focus back to THAT
/// category - not the list's first row.
#[test]
fn back_from_a_category_restores_focus_to_its_row_on_the_root() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("surface-pop-focus");
    let mut s = surface_at(SettingsPage::Root);
    let about = FocusKey { entry: EntryId(0), elem: cat_key(SettingsCategory::About) };
    press(&mut s, about.elem);
    assert_eq!(s.inner.top().unwrap().arg, SettingsPage::Category(SettingsCategory::About));
    let out = step(&mut s, back_key(), None);
    assert_eq!(name(&s), word::SETTINGS, "BACK popped the inner stack, not the surface");
    assert_eq!(s.inner.depth(), 1);
    assert_eq!(reseat_elem(&out), Some(about),
        "BACK from a category must re-seat its own row on the list, not the first row");
}

/// One level down the same: BACK from a page a category opened re-seats the category page's row.
#[test]
fn back_from_legal_restores_the_legal_row_on_the_about_page() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("surface-pop-legal");
    let mut s = surface_at(SettingsPage::Category(SettingsCategory::About));
    let legal = FocusKey { entry: EntryId(0), elem: row_key(RowId::Legal) };
    press(&mut s, legal.elem);
    assert_eq!(name(&s), word::LEGAL, "OK on Legal notices pushed the index");
    let out = step(&mut s, back_key(), None);
    assert_eq!(s.inner.top().unwrap().arg, SettingsPage::Category(SettingsCategory::About));
    assert_eq!(reseat_elem(&out), Some(legal));
}

/// The complementary case: a PUSH always asks for a fresh seat on the new page's own first
/// group, never the remembered list - a remembered entry belongs to the page being LEFT, and
/// reusing it for the page being ENTERED would seat the category on whatever numeric row happened
/// to be focused on the root. Asserted by name: `ContainerGroup` would request the same group and
/// then read the outgoing page's row back through `Seat::Remembered` one step later.
#[test]
fn a_push_seats_the_new_page_fresh_rather_than_from_the_remembered_list() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("surface-push-seat");
    let mut s = surface_at(SettingsPage::Root);
    let out = press(&mut s, cat_key(SettingsCategory::About));
    assert!(matches!(reseat_of(&out), Some(FocusTarget::FirstInGroup(GroupId(0)))),
        "a push seats the destination's own group 0 FIRST-in-group: {:?}", reseat_of(&out));
}

/// **`remembered` must not grow for the whole life of a Settings session.** Every push and every
/// pop records one entry; a popped page's `EntryId` is never minted again.
#[test]
fn remembered_does_not_grow_across_repeated_visits_to_the_same_page() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("surface-remembered");
    let mut s = surface_at(SettingsPage::Root);
    for _ in 0..5 {
        press(&mut s, cat_key(SettingsCategory::About));
        assert_eq!(name(&s), word::CATEGORY);
        step(&mut s, back_key(), None);
        assert_eq!(name(&s), word::SETTINGS);
    }
    assert!(s.remembered.len() <= 1,
        "five open/close cycles left {} remembered entries, want at most the live root", s.remembered.len());
}

/// **A pop that has finished leaves the surface AT REST below its top** - root -> About -> Legal
/// notices -> BACK: once the reverse push lands, the ONE page on screen is the About page, even
/// though `below()` still answers the root. The predicate `draw` keys its branch on.
#[test]
fn a_settled_pop_leaves_the_surface_at_rest_at_depth_two() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("surface-at-rest");
    let mut s = surface_at(SettingsPage::Root);
    assert!(s.at_rest(), "a freshly mounted surface has no push in flight");
    press(&mut s, cat_key(SettingsCategory::About));
    assert!(!s.at_rest(), "the push is in flight the frame it is requested");
    settle(&mut s);
    press(&mut s, row_key(RowId::Legal));
    settle(&mut s);
    assert_eq!(s.inner.depth(), 3, "root -> About -> Legal notices");
    step(&mut s, back_key(), None);
    assert_eq!(s.inner.depth(), 2, "BACK popped the index");
    assert!(!s.at_rest(), "...and the reverse push is carrying it out");
    settle(&mut s);
    assert!(s.at_rest(), "with the spring settled and nothing leaving, the About page is the only page on screen");
    assert!(s.push.leaving.is_none(), "the outgoing body is released when the spring lands");
}

/// **The surface's logical state covers its inner stack.** Opening a page moves the hash, and the
/// probe names the path the surface is standing on.
#[test]
fn the_logical_state_follows_the_inner_stack() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("surface-state-hash");
    let mut s = surface_at(SettingsPage::Root);
    let at_root = <RouteSurface as Screen<InnerHost>>::state(&s).hash();
    press(&mut s, cat_key(SettingsCategory::About));
    let at_about = <RouteSurface as Screen<InnerHost>>::state(&s).hash();
    assert_ne!(at_root, at_about, "pushing a category must move the surface's logical state");
    let mut probe = String::new();
    <RouteSurface as Screen<InnerHost>>::state(&s).probe(&mut probe);
    assert!(probe.starts_with("settings/root:") && probe.contains("/category[about]:category about"),
        "the probe names the path the surface is standing on, got {probe:?}");
}

#[test]
fn session_refresh_rebuilds_the_account_page_without_navigation() {
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("account-session-refresh");
    let saved = crate::catalog::session::peek();
    crate::catalog::session::install_transient_for_test(true);
    let mut page = CategoryPage::new(EntryId(0), SettingsCategory::Account, cx(None).views);
    assert!(page.form.index_of(&RowId::AutoSignIn).is_none());
    crate::catalog::session::save(&saved.with_auto_sign_in(true));
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Session, &mut present);
    page.step(&ScreenEvent::Tick(Tick::default()), &cx(None), &mut fx);
    assert!(page.state.auto_sign_in, "a landed session must rebuild cached toggle values");
    assert!(page.form.index_of(&RowId::AutoSignIn).is_some(), "a landed roster must restore the multi-user row");
}

#[test]
fn session_refresh_keeps_optimistic_setting_through_transient_completion() {
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("account-pending-refresh");
    let saved = crate::catalog::session::peek();
    let mut page = CategoryPage::new(EntryId(0), SettingsCategory::Account, cx(None).views);
    let ticket = nj_base::storage_worker::submit_retained(|| false);
    nj_base::storage_worker::drain_for_test();
    page.pending.auto_sign_in = Some((true, ticket));
    page.rebuild(cx(None).views);
    crate::catalog::session::install_transient_for_test(false);
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Session, &mut present);
    page.step(&ScreenEvent::Tick(Tick::default()), &cx(None), &mut fx);
    assert!(page.state.auto_sign_in, "transient completion must not erase the optimistic value");
    assert!(page.form.index_of(&RowId::AutoSignIn).is_some(), "transient storage must not remove the pending toggle");
    crate::catalog::session::save(&saved);
    page.step(&ScreenEvent::Tick(Tick::default()), &cx(None), &mut fx);
    assert!(!page.state.auto_sign_in, "settled authority resolves the refused write");
    assert!(page.pending.auto_sign_in.is_none());
}

/// **Unencrypted connections, on the Account page** (PLX-NATIVE-10): a server the person allowed
/// shows a switch, its detail stating what it means and that a grant carries it now; turning the
/// switch off withdraws the grant AT ONCE - before the preferences write lands - and records the
/// revocation, so the next discovery keeps the server tokenless.
#[test]
fn the_unencrypted_connection_switch_shows_the_grant_and_revokes_it_at_once() {
    use crate::catalog::session::PlaintextChoice;
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("account-plaintext-switch");
    crate::catalog::reset_servers_for_test();
    crate::catalog::grant::reset_for_test();
    let account = crate::catalog::grant::account_key(&crate::catalog::session::peek().account_token);
    assert!(!account.is_empty(), "the fixture session is signed in");
    let mut saved = crate::catalog::session::peek().with_plaintext_choice(&account, "lan-machine", PlaintextChoice::Allowed);
    saved.sources.push(crate::catalog::session::SourceRef {
        machine_id: "lan-machine".into(),
        name: "Basement".into(),
        ..Default::default()
    });
    crate::catalog::session::save(&saved);
    let lan = crate::catalog::Origin::http("192.168.0.10", 32400);
    crate::catalog::grant::mint(crate::catalog::grant::scope(), "lan-machine", &lan,
        &crate::catalog::grant::eligible_evidence_for_test()).unwrap();

    let mut page = CategoryPage::new(EntryId(0), SettingsCategory::Account, cx(None).views);
    let row = page.form.index_of(&RowId::Plaintext(ServerMachineId("lan-machine".into())))
        .expect("an allowed server has its switch");
    let drawn = page.form.table.sections.iter().flat_map(|s| &s.rows).nth(row).unwrap();
    assert_eq!(drawn.label, "Basement");
    assert_eq!(drawn.toggle, Some(true));
    assert_eq!(drawn.detail, "Allowed on this network. Connected without encryption.");
    assert_eq!(page.state.plaintext, vec![true]);

    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Session, &mut present);
    page.activate(page.form.key_at(row).unwrap().0, 0, cx(None).views, &mut fx);
    assert_eq!(crate::catalog::grant::granted_origin("lan-machine"), None, "revoked before the write lands");
    assert!(!crate::catalog::grant::allowed_under(crate::catalog::CredentialPolicy::HttpsOnly, &lan));
    assert_eq!(page.state.plaintext, vec![false], "the switch shows the answer optimistically");
    let drawn = page.form.table.sections.iter().flat_map(|s| &s.rows).nth(row).unwrap();
    assert_eq!(drawn.toggle, Some(false));
    assert_eq!(drawn.detail, "Not allowed. Only encrypted connections.");
    nj_base::storage_worker::drain_for_test();
    assert_eq!(crate::catalog::session::peek().plaintext_choice(&account, "lan-machine"), PlaintextChoice::Revoked);
    crate::catalog::grant::reset_for_test();
    crate::catalog::reset_servers_for_test();
}

/// Nobody was ever asked, so there is nothing to turn off: no section at all.
#[test]
fn no_unencrypted_connection_section_without_an_answer() {
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("account-plaintext-none");
    let page = CategoryPage::new(EntryId(0), SettingsCategory::Account, cx(None).views);
    assert!(page.form.index_of_key(RowKey(PLAINTEXT_KEY_BASE)).is_none());
    assert!(page.state.plaintext.is_empty());
}

/// **Turning a switch ON asks first, and a never-asked server is listed** (PLX-NATIVE-10). A
/// server discovery offers "Connect without encryption?" for and nobody has answered shows its
/// switch OFF; turning it on records nothing - it opens the SAME question the read-outs ask
/// (`screens::plaintext_question`), seated on *Not now* - and only its *Connect* sends the answer.
#[test]
fn turning_an_unencrypted_connection_on_asks_the_shared_question_first() {
    use crate::catalog::session::PlaintextChoice;
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("account-plaintext-ask");
    crate::catalog::reset_servers_for_test();
    crate::catalog::grant::reset_for_test();
    crate::catalog::grant::offered(crate::catalog::grant::scope(), crate::catalog::grant::PlaintextVerdict {
        machine_id: "lan-machine".into(), name: "Basement".into(), shared_by: String::new(),
        eligibility: crate::catalog::probe::PlaintextEligibility::Eligible, choice: PlaintextChoice::Undecided,
    });
    let mut page = CategoryPage::new(EntryId(0), SettingsCategory::Account, cx(None).views);
    let row = page.form.index_of(&RowId::Plaintext(ServerMachineId("lan-machine".into())))
        .expect("an offered, never-asked server has its switch");
    let drawn = page.form.table.sections.iter().flat_map(|s| &s.rows).nth(row).unwrap();
    assert_eq!(drawn.label, "Basement", "an offered server is named from its discovery, not the session file");
    assert_eq!(drawn.toggle, Some(false));
    assert_eq!(drawn.detail, "Not allowed. Only encrypted connections.");

    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Session, &mut present);
    page.activate(page.form.key_at(row).unwrap().0, 0, cx(None).views, &mut fx);
    assert!(page.alert.is_open(), "ON asks before anything is recorded");
    assert_eq!(page.state.plaintext, vec![false]);
    assert!(crate::catalog::grant::choices(&[], &crate::catalog::session::peek().account_token).is_empty(),
        "nothing is recorded yet");
    let mut groups = Vec::new();
    Focusable::<InnerHost>::groups(&page, &cx(None), &mut groups);
    assert_eq!(groups.iter().map(|g| g.id).collect::<Vec<_>>(), [ALERT_GROUP], "the question traps focus");
    let from = Placed { rect: Rect::FULL, rest_rect: Rect::FULL, clip: Rect::FULL, index: None };
    assert_eq!(Focusable::<InnerHost>::seat(&page, ALERT_GROUP, from, &cx(None)).elem, super::super::registry::ALERT,
        "seated on Not now");

    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Session, &mut present);
    let connect = FocusKey { entry: EntryId(0), elem: super::super::registry::ALERT + 1 };
    page.step(&ScreenEvent::PressCommit(nj_machine::machine::PressId(1)), &cx(Some(connect)), &mut fx);
    let answers: Vec<_> = out.iter().filter_map(|st| match &st.fx {
        Fx::App(super::super::registry::AppFx::Session(crate::auth::SessionCmd::AnswerPlaintext { machine_id, choice, .. }))
            if machine_id == "lan-machine" => Some(*choice),
        _ => None,
    }).collect();
    assert_eq!(answers, [PlaintextChoice::Allowed]);
    assert!(!page.alert.is_open());
    assert_eq!(page.state.plaintext, vec![true], "the switch shows the answer optimistically");
    crate::catalog::grant::reset_for_test();
    crate::catalog::reset_servers_for_test();
}

/// Category inputs as a test builds them: signed in or not, every other fact at its plain value.
pub(super) fn inputs_for(signed_in: bool) -> CategoryInputs {
    CategoryInputs {
        signed_in, multi_user: true, library_count: 3, auto_sign_in: false, trailer_autoplay: true,
        language: nj_platform::i18n::Preference::System, plaintext: Vec::new(),
        ui_rows: UI_PREF_ROWS, ui: vec![Default::default(); UI_PREF_ROWS.len()],
        account: Vec::new(), account_retry: false, seerr: Default::default(), mdblist: Default::default(),
        pin: signed_in.then_some(true),
    }
}

/// **Reordering the root moves no identity.** A list declaring the same categories in a different
/// order answers every Id-addressed question exactly as `root_form` does: the same key, the same
/// activation. Positions DO differ - that is what makes this a test of identity, not of layout.
#[test]
fn reordering_the_root_form_changes_no_id_addressed_behaviour() {
    use SettingsCategory as C;
    let order = [C::Display, C::Player, C::Controls, C::About];
    let natural = { let mut t = FormTable::new(super::super::registry::BAND); t.set(root_form(&order), None); t };
    let mut reversed = order;
    reversed.reverse();
    let shuffled = { let mut t = FormTable::new(super::super::registry::BAND); t.set(root_form(&reversed), None); t };
    let mut moved = 0;
    for c in order {
        let (a, b) = (natural.index_of(&c).unwrap(), shuffled.index_of(&c).unwrap());
        moved += usize::from(a != b);
        assert_eq!(natural.key_at(a), shuffled.key_at(b), "{c:?}: the key does not follow the layout");
        assert_eq!(natural.key_at(a), Some(c.key()));
        assert_eq!(natural.activate(a), Some(Activation::Push(SettingsPage::Category(c))));
        assert_eq!(shuffled.activate(b), Some(Activation::Push(SettingsPage::Category(c))), "{c:?}: OK pushes the same page");
    }
    assert!(moved > 0, "the two orders must actually differ");
    // and every category page's keys are unique and below the band
    for signed_in in [false, true] {
        for c in C::ALL {
            let mut real = FormTable::<RowId, Action, SettingsPage>::new(super::super::registry::BAND);
            real.set(category_form(c, &inputs_for(signed_in)), None);
            let keys: Vec<u32> = (0..real.table.n_rows() as usize).filter_map(|i| real.key_at(i)).map(|k| k.0).collect();
            assert!(keys.iter().all(|&k| k < super::super::registry::BAND));
            let mut unique = keys.clone();
            unique.sort_unstable();
            unique.dedup();
            assert_eq!(unique.len(), keys.len(), "{c:?}: keys are unique: {keys:?}");
        }
    }
}

/// **BACK from each door re-seats focus on the same row** - through the real surface: focus the
/// door by its identity, OK pushes its page, and the pop's `Enter` seats `FocusTarget::Elem` of
/// that same row key, which the surface also holds in `remembered`. Every category on the root,
/// and every door of a category page.
#[test]
fn back_from_each_door_reseats_focus_on_the_same_row() {
    use SettingsCategory as C;
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("root-back-reseat");
    let root = RootPage::new(EntryId(0), cx(None).views);
    let mut doors: Vec<(SettingsPage, u32, SettingsPage)> = (0..root.form.table.n_rows() as usize).map(|i| {
        let c = *root.form.id_at(i).unwrap();
        (SettingsPage::Root, cat_key(c), SettingsPage::Category(c))
    }).collect();
    assert_eq!(doors.len(), 14, "signed in to a multi-user account, fourteen categories are listed (Debug: controls-debug slice)");
    for (category, id, dest) in [
        (C::Display, RowId::Language, SettingsPage::Language),
        (C::Home, RowId::Favourites, SettingsPage::Favourites),
        (C::Controls, RowId::RootBack, SettingsPage::RootBack),
        (C::Plugins, RowId::Seerr, SettingsPage::Seerr),
        (C::Plugins, RowId::MdbList, SettingsPage::MdbList),
        (C::About, RowId::Privacy, SettingsPage::Privacy),
        (C::About, RowId::Legal, SettingsPage::Legal),
        (C::About, RowId::About, SettingsPage::About),
        (C::About, RowId::DeviceInfo, SettingsPage::DeviceInfo), // controls-debug slice
    ] {
        doors.push((SettingsPage::Category(category), row_key(id), dest));
    }
    for (from, elem, dest) in doors {
        let mut s = surface_at(from);
        let depth = s.inner.depth();
        let remembered = s.remembered.len();
        press(&mut s, elem);
        assert_eq!(s.inner.top().unwrap().arg, dest, "OK on {elem} of {from:?} pushes {dest:?}");
        assert_eq!(s.remembered.len(), remembered + 1);
        assert_eq!(s.remembered.last().map(|(_, k)| *k), Some(elem), "the seat is the row's key");
        settle(&mut s);
        let out = step(&mut s, back_key(), None);
        assert_eq!((s.inner.depth(), s.inner.top().unwrap().arg), (depth, from));
        assert_eq!(reseat_elem(&out), Some(FocusKey { entry: EntryId(0), elem }),
            "BACK re-seats {elem} on {from:?}");
    }
}

/// A rebuild keeps the root's focus on its category by identity; a category that leaves the list
/// (sign-out hides Account; Home and Details keep their local rows) lands on its NEXT surviving
/// neighbour in the old order, and the page's own state follows.
#[test]
fn a_rebuild_keeps_the_category_by_id_and_a_hidden_one_falls_to_its_neighbour() {
    use SettingsCategory as C;
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("root-rebuild-identity");
    let signed_in = listed_categories(&inputs_for(true), false);
    let signed_out = listed_categories(&inputs_for(false), false);
    for (from, lands) in [(C::Home, C::Home), (C::Details, C::Details), (C::Account, C::About), (C::Controls, C::Controls)] {
        let mut t = FormTable::<SettingsCategory, (), SettingsPage>::new(super::super::registry::BAND);
        t.set(root_form(&signed_in), Some(&from));
        assert_eq!(t.selected_id(), Some(&from));
        let keep = t.selected_id().copied();
        t.set(root_form(&signed_out), keep.as_ref());
        assert_eq!(t.selected_id(), Some(&lands), "{from:?} left: focus falls to {lands:?}");
    }
}

/// A Toggle UI preference row flips in place on its category page: the page emits the one write,
/// shows the new value at once, and reads the stored value back when the receipt lands.
#[test]
fn a_ui_preference_toggle_flips_in_place_on_its_category_page() {
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("category-ui-toggle");
    let rows = super::super::ui_pref_rows::tests::TEST_ROWS;
    let mut page = CategoryPage::with_ui_rows(EntryId(0), SettingsCategory::Details, cx(None).views, rows);
    let key = UI_KEY_BASE + 1;
    let index = page.form.index_of_key(RowKey(key)).expect("the Details page lists its Toggle");
    assert_eq!(page.form.table.sections.iter().flat_map(|s| &s.rows).nth(index).unwrap().toggle, Some(false));
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Session, &mut present);
    page.activate(key, 0, cx(None).views, &mut fx);
    let reply = out.into_iter().find_map(|st| match st.fx {
        Fx::App(AppFx::Preferences(super::super::registry::PreferenceCmd::Ui { key: "test_clock_hidden", value: 1, reply })) => Some(reply),
        _ => None,
    }).expect("one Ui write, the flipped value");
    assert_eq!(page.toggle_at(index), Some(true), "shown on at once");
    assert_eq!(page.state.ui, vec![1]);
    reply.send(false).unwrap();
    let mut out = Vec::new();
    let mut fx = Effects::new(&mut out, MachineId::Session, &mut present);
    page.step(&ScreenEvent::Tick(Tick::default()), &cx(None), &mut fx);
    assert_eq!(page.toggle_at(index), Some(false), "a refused write shows the stored value again");
}

/// seerr-client slice: a connection check that lands after the Seerr page closed updates the
/// Plugins card on the next Tick, without leaving and re-entering the page.
#[test]
fn a_seerr_check_landing_later_updates_the_plugins_card() {
    use crate::seerr::store::{self, Stored};
    let _g = nj_base::testlock::serial();
    let _sess = scratch_session("plugins-card-landing");
    store::set(Stored { enabled: true, url: "https://seerr.example.org".into(), api_key: "sample-seerr-key".into(), ..Default::default() });
    let mut page = CategoryPage::new(EntryId(0), SettingsCategory::Plugins, cx(None).views);
    let detail = |page: &CategoryPage| page.form.table.sections.iter().flat_map(|s| &s.rows)
        .nth(page.form.index_of(&RowId::Seerr).unwrap()).unwrap().detail.to_string();
    assert_eq!(detail(&page), nj_platform::i18n::msg::settings_seerr_card_untested());
    let ok = crate::seerr::Summary { version: "2.7.3".into(), viewer: None, images: crate::seerr::ImageSource::Seerr };
    store::record(&store::connection().unwrap(), store::viewer_id().as_deref(), Ok(ok));
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Session, &mut present);
    page.step(&ScreenEvent::Tick(Tick::default()), &cx(None), &mut fx);
    assert!(detail(&page).contains("2.7.3"), "{}", detail(&page));
    store::set(Stored::default());
}

/// profiles-library slice: **Require PIN for this profile** on the Account page, Litefin's
/// Profile PIN rows: listed with a Jellyfin user signed in, off; switching it on opens the PIN pad
/// for a new PIN, which (entered twice) the user keeps as its verifier and Change PIN appears;
/// switching it off asks for the PIN first, and the right one takes it away; the pad traps focus
/// and keeps its keys out of the log while it is up.
#[test]
fn require_pin_sets_changes_and_removes_the_profiles_pin() {
    let _g = nj_base::testlock::serial();
    let _sess = multi_user_session("account-profile-pin");
    crate::jf::store::forget_everything();
    let alex = crate::jf::store::Stored { server: "https://jf.example.org:443".into(), token: "t".into(),
        user_id: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa".into(), user_name: "Alex".into(), ..Default::default() };
    crate::jf::store::set_live(Some(alex.clone()));
    let mut page = CategoryPage::new(EntryId(0), SettingsCategory::Account, cx(None).views);
    let require = page.form.index_of(&RowId::RequirePin).expect("Require PIN is listed");
    assert_eq!(require, 0, "it leads the page, as Litefin's Profile PIN section");
    assert_eq!(page.toggle_at(require), Some(false));
    assert!(page.form.index_of(&RowId::ChangePin).is_none(), "Change PIN only while one is set");
    let press = |page: &mut CategoryPage, id: RowId| {
        let mut out = Vec::new();
        let mut present = Present::new();
        let mut fx = Effects::new(&mut out, MachineId::Session, &mut present);
        let key = page.form.key_at(page.form.index_of(&id).unwrap()).unwrap().0;
        page.activate(key, 0, cx(None).views, &mut fx);
    };
    let finish = |page: &mut CategoryPage| {
        let done = page.pin.settle_for_test(0).expect("the pad finished");
        let mut out = Vec::new();
        let mut present = Present::new();
        let mut fx = Effects::new(&mut out, MachineId::Session, &mut present);
        page.pin_done(done, cx(None).views, &mut fx);
    };
    press(&mut page, RowId::RequirePin);
    assert!(page.pin.is_open() && <CategoryPage as Screen<InnerHost>>::secret_entry(&page));
    let mut groups = Vec::new();
    Focusable::<InnerHost>::groups(&page, &cx(None), &mut groups);
    assert_eq!(groups.iter().map(|g| g.id).collect::<Vec<_>>(), [PIN_GROUP], "the pad traps focus");
    assert_eq!(page.pin.subtitle_for_test(), nj_platform::i18n::msg::settings_profiles_library_pin_new());
    page.pin.type_for_test("2468", 0);
    page.pin.type_for_test("2468", 0);
    finish(&mut page);
    let kept = crate::jf::store::current().and_then(|u| u.pin).expect("the PIN is kept");
    assert!(kept.verify("2468"));
    assert!(!crate::jf::store::profile_locked(), "whoever set it goes on without being asked it");
    assert_eq!(page.toggle_at(require), Some(true));
    assert!(page.form.index_of(&RowId::ChangePin).is_some(), "Change PIN while one is set");
    // Change PIN: the current one, then a new one twice
    press(&mut page, RowId::ChangePin);
    page.pin.type_for_test("2468", 0);
    assert_eq!(page.pin.settle_for_test(0), None, "on to the new PIN");
    page.pin.type_for_test("1357", 0);
    page.pin.type_for_test("1357", 0);
    finish(&mut page);
    assert!(crate::jf::store::current().and_then(|u| u.pin).is_some_and(|p| p.verify("1357") && !p.verify("2468")));
    // off: the PIN first
    press(&mut page, RowId::RequirePin);
    page.pin.type_for_test("0000", 0);
    assert_eq!(page.pin.settle_for_test(0), None, "a wrong PIN keeps it");
    assert!(crate::jf::store::current().and_then(|u| u.pin).is_some());
    page.pin.type_for_test("1357", 0);
    finish(&mut page);
    assert!(crate::jf::store::current().and_then(|u| u.pin).is_none(), "the right PIN takes it away");
    assert_eq!(page.toggle_at(require), Some(false));
    assert!(!page.pin.is_open() && !<CategoryPage as Screen<InnerHost>>::secret_entry(&page));
    crate::jf::store::pin_passed(&alex.profile_key());
    crate::jf::store::forget_everything();
    nj_base::storage_worker::drain_for_test();
}

impl CategoryPage {
    /// The switch drawn on row `index`.
    fn toggle_at(&self, index: usize) -> Option<bool> {
        self.form.table.sections.iter().flat_map(|s| &s.rows).nth(index).and_then(|r| r.toggle)
    }
}
