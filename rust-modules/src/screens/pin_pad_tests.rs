//! The PIN pad's entry, its checks and back-off, its keys, its canon and its fit.
use super::*;
use super::super::family::InnerHost;
use crate::ui::fixture::FixtureMeasure;
use nj_machine::machine::{FocusRead, InputOwner, InstanceId, PressRead, Source, Tick};
use nj_machine::present::Present;

static MEASURE: FixtureMeasure = FixtureMeasure;
const GROUP: GroupId = GroupId(7);
const BASE: u32 = 500;
/// Test digits, no one's PIN.
const PIN: &str = "7395";

/// Run `f` with a Cx at frame time `now` and an Effects sink.
fn run<T>(now: u32, f: impl FnOnce(&Cx<'_, InnerHost>, &mut Effects<'_, InnerHost>) -> T) -> T {
    let mut out = Vec::new();
    let mut present = Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(0)), &mut present);
    let cx: Cx<'_, InnerHost> = Cx {
        views: crate::stores::browse::DirectoryView::empty_for_test(),
        tick: Tick { ms: now, dt_us: 16_000 },
        measure: &MEASURE,
        press: PressRead::default(),
        focus: FocusRead::default(),
        owner: InputOwner::Entry(EntryId(0)),
    };
    f(&cx, &mut fx)
}

fn opened(task: PinTask, against: Option<ProfilePin>, profile: &str) -> PinPad {
    let mut pad = PinPad::new(GROUP, BASE);
    run(0, |_, fx| pad.open(task, against, profile, 0, MachineId::Instance(InstanceId(0)), fx));
    pad
}

/// Type `digits` with the remote's number keys at frame time `now`, as the loop delivers them.
fn type_keys(pad: &mut PinPad, digits: &str, now: u32) -> Option<PinDone> {
    let mut done = None;
    for b in digits.bytes() {
        let ev = ScreenEvent::Input(InputEvent { at: Tick { ms: now, dt_us: 0 }, source: Source::Script,
            kind: InputKind::Key { key: Key::Other, sym: u32::from(b), wcode: 0, edge: Edge::Down, at_edge: false } });
        if let PinStep::Finished(d) = run(now, |cx, _| pad.step(&ev, cx)) {
            done = Some(d);
        }
    }
    done
}

/// Wait for the pad's worker, polling at `now`.
fn settle(pad: &mut PinPad, now: u32) -> Option<PinDone> {
    for _ in 0..2000 {
        if pad.working.is_none() {
            return None;
        }
        if let (Some(done), _) = pad.poll(now) {
            return Some(done);
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the PIN worker never answered");
}

fn canon(pad: &PinPad) -> u64 {
    let mut c = Canon::new();
    pad.write(&mut c);
    c.finish()
}

/// **Set**: a new PIN entered twice is kept as its verifier, never the digits: the same PIN again
/// passes it and any other fails; a second entry that differs starts the PIN over.
#[test]
fn a_new_pin_is_entered_twice_and_kept_as_a_verifier() {
    let mut pad = opened(PinTask::Set, None, "jf:set");
    assert_eq!(pad.subtitle(), msg::settings_profiles_library_pin_new());
    assert_eq!(type_keys(&mut pad, PIN, 0), None);
    assert_eq!(pad.phase, Phase::Confirm, "the first entry asks for the second");
    assert_eq!(pad.subtitle(), msg::settings_profiles_library_pin_confirm());
    assert_eq!(type_keys(&mut pad, "1111", 0), None);
    assert_eq!((pad.phase, pad.note), (Phase::New, Note::Mismatch), "a different second entry starts over");
    assert_eq!(pad.subtitle(), msg::settings_profiles_library_pin_mismatch());
    type_keys(&mut pad, PIN, 0);
    type_keys(&mut pad, PIN, 0);
    let Some(PinDone::Set(pin)) = settle(&mut pad, 0) else { panic!("the PIN was kept") };
    assert!(!pad.is_open(), "the pad closed with it");
    assert!(pin.verify(PIN) && !pin.verify("7396"), "the verifier answers for these digits alone");
    let text = serde_json::to_string(&pin).unwrap();
    assert!(!text.contains(PIN) && text.contains("salt") && text.contains("hash"), "the digits are not in it: {text}");
    assert_eq!(format!("{pin:?}"), "ProfilePin(..)", "nor in its Debug");
}

/// **Verify**: the right PIN lets the pad through; a wrong one is refused with the calm line and
/// the pad stays open with its digits cleared.
#[test]
fn the_right_pin_passes_and_a_wrong_one_is_refused() {
    let _serial = nj_base::testlock::serial();
    let pin = ProfilePin::new(PIN);
    let mut pad = opened(PinTask::Verify, Some(pin.clone()), "jf:verify");
    assert_eq!(pad.title(), msg::settings_profiles_library_pin_enter());
    assert_eq!(pad.subtitle(), "", "Litefin's verify asks with the title alone");
    type_keys(&mut pad, "0000", 0);
    assert_eq!(settle(&mut pad, 0), None);
    assert!(pad.is_open() && pad.entered.is_empty());
    assert_eq!(pad.note, Note::Wrong);
    assert_eq!(pad.subtitle(), msg::settings_profiles_library_pin_wrong());
    type_keys(&mut pad, PIN, 0);
    assert_eq!(settle(&mut pad, 0), Some(PinDone::Verified));
    assert!(!pad.is_open());
    crate::jf::store::pin_passed("jf:verify");
}

/// **Back-off**: the fifth wrong PIN in a row makes the pad wait, counting down; it takes no digit
/// meanwhile, a pad opened again still waits, and the right PIN passes once the wait is over.
#[test]
fn several_wrong_pins_make_the_pad_wait() {
    let _serial = nj_base::testlock::serial();
    let key = "jf:backoff";
    crate::jf::store::pin_passed(key);
    let pin = ProfilePin::new(PIN);
    let mut pad = opened(PinTask::Verify, Some(pin.clone()), key);
    for i in 1..crate::jf::store::PIN_TRIES {
        type_keys(&mut pad, "0000", 100);
        settle(&mut pad, 100);
        assert_eq!(pad.note, Note::Wrong, "try {i} is only wrong");
    }
    type_keys(&mut pad, "0000", 100);
    settle(&mut pad, 100);
    assert_eq!(pad.note, Note::Wait);
    assert_eq!(pad.subtitle(), msg::settings_profiles_library_pin_wait(30));
    assert_eq!(type_keys(&mut pad, PIN, 1_100), None);
    assert!(pad.entered.is_empty() && pad.working.is_none(), "a waiting pad takes no digit");
    let (_, changed) = pad.poll(2_100);
    assert!(changed, "the count moved a second");
    assert_eq!(pad.subtitle(), msg::settings_profiles_library_pin_wait(28));
    let again = opened(PinTask::Verify, Some(pin.clone()), key);
    assert_eq!(again.note, Note::Wait, "closing the pad does not end the wait");
    let after = 100 + crate::jf::store::PIN_WAIT_MS;
    let (_, changed) = pad.poll(after);
    assert!(changed && pad.note == Note::None, "the wait is over");
    type_keys(&mut pad, PIN, after);
    assert_eq!(settle(&mut pad, after), Some(PinDone::Verified));
    assert_eq!(crate::jf::store::pin_wait(key, after), 0, "the right PIN starts the count again");
}

/// **Change**: the current PIN first, then a new one twice.
#[test]
fn change_asks_for_the_current_pin_then_a_new_one_twice() {
    let _serial = nj_base::testlock::serial();
    let mut pad = opened(PinTask::Change, Some(ProfilePin::new(PIN)), "jf:change");
    type_keys(&mut pad, PIN, 0);
    assert_eq!(settle(&mut pad, 0), None, "the right current PIN goes on to the new one");
    assert!(pad.is_open());
    assert_eq!((pad.phase, pad.title()), (Phase::New, msg::settings_profiles_library_pin_change()));
    type_keys(&mut pad, "2468", 0);
    type_keys(&mut pad, "2468", 0);
    let Some(PinDone::Set(new)) = settle(&mut pad, 0) else { panic!("a new PIN") };
    assert!(new.verify("2468") && !new.verify(PIN));
}

/// The on-screen keys type as the number keys do; delete takes the last digit back; BACK closes
/// the pad with nothing decided; a key on the keyboard's text road types nothing.
#[test]
fn the_keys_delete_and_back() {
    let mut pad = opened(PinTask::Set, None, "jf:keys");
    for k in [0, 1, 2] {
        pad.press(BASE + k);
    }
    assert_eq!(pad.entered, "123");
    pad.press(BASE + DELETE_KEY as u32);
    pad.press(BASE + ZERO_KEY as u32);
    assert_eq!(pad.entered, "120");
    assert_eq!(pad.press(BASE + GAP_KEY as u32), None, "the gap is no key");
    let text = ScreenEvent::Input(InputEvent { at: Tick::default(), source: Source::Script,
        kind: InputKind::Text(nj_machine::machine::TextEdit::Commit("9".into())) });
    assert!(matches!(run(0, |cx, _| pad.step(&text, cx)), PinStep::Done(Handled::Yes)));
    assert_eq!(pad.entered, "120", "committed text is not a PIN");
    let back = ScreenEvent::Input(InputEvent { at: Tick::default(), source: Source::Script,
        kind: InputKind::Key { key: Key::Back, sym: 0, wcode: 0, edge: Edge::Down, at_edge: false } });
    assert!(matches!(run(0, |cx, _| pad.step(&back, cx)), PinStep::Finished(PinDone::Cancelled)));
    assert!(!pad.is_open() && pad.entered.is_empty(), "closing forgets the digits");
}

/// The keypad is a 3 x 4 grid whose arrows stop at its edges and at the gap left of 0; while it is
/// open it is the host's only group.
#[test]
fn the_keypad_walks_its_grid_and_traps_focus() {
    let pad = opened(PinTask::Set, None, "jf:grid");
    let key = |k: usize| FocusKey { entry: EntryId(0), elem: BASE + k as u32 };
    // the key an arrow moves to, `None` at an edge
    let step = |k: usize, dir| match pad.neighbour(key(k), dir).unwrap() {
        Step::Move(to) => Some((to.elem - BASE) as usize),
        Step::Edge => None,
    };
    assert_eq!(step(0, Dir::Right), Some(1));
    assert_eq!(step(0, Dir::Down), Some(3));
    assert_eq!(step(7, Dir::Down), Some(ZERO_KEY), "8 down is 0");
    assert_eq!(step(6, Dir::Down), None, "7 down is the gap");
    assert_eq!(step(ZERO_KEY, Dir::Left), None, "0 left is the gap");
    assert_eq!(step(ZERO_KEY, Dir::Right), Some(DELETE_KEY));
    assert_eq!(step(2, Dir::Right), None);
    assert_eq!(step(1, Dir::Up), None);
    let mut groups = Vec::new();
    assert!(pad.groups(&mut groups) && groups.len() == 1 && groups[0].edge == [EdgeRule::Stop; 4]);
    assert_eq!(pad.reconcile(FocusKey { entry: EntryId(0), elem: 3 }), Some(key(0)), "a stray key bounces to 1");
    let closed = PinPad::new(GROUP, BASE);
    assert!(!closed.groups(&mut groups) && closed.neighbour(key(0), Dir::Up).is_none());
    // every key inside the panel, the panel inside the safe area
    let panel = pad.panel();
    assert!(crate::ui::consts::inside_safe(panel), "{panel:?}");
    for k in (0..KEYS).filter(|&k| k != GAP_KEY) {
        let r = pad.key_rect(k).scaled(KEY_POP);
        assert!(r.x >= panel.x && r.x + r.w <= panel.x + panel.w && r.y + r.h <= panel.y + panel.h, "key {k}: {r:?}");
    }
}

/// The digits never reach the canon: two entries of one length hash alike, and the count moves it.
#[test]
fn the_canon_carries_the_count_never_the_digits() {
    let mut a = opened(PinTask::Set, None, "jf:canon");
    let mut b = opened(PinTask::Set, None, "jf:canon");
    type_keys(&mut a, "12", 0);
    type_keys(&mut b, "98", 0);
    assert_eq!(canon(&a), canon(&b));
    type_keys(&mut b, "7", 0);
    assert_ne!(canon(&a), canon(&b));
}

/// App text never elides (`ui/CLAUDE.md`): every line the pad draws fits its line in every shipped
/// language, at the device's whole-pixel advances.
#[test]
fn every_pad_line_fits_in_every_shipped_language() {
    use nj_platform::i18n::{language_on_this_thread_for_test, SHIPPED};
    let measure = nj_base::fontcov::advances::ShippedMeasure;
    let mut out = Vec::new();
    for language in SHIPPED {
        let _language = language_on_this_thread_for_test(language);
        for (line, title) in PinPad::all_lines() {
            let view = crate::ui::text_view::TextView::new(&line, PinPad::line_size(title), theme::text_primary())
                .bold().max_lines(1).with_measure(&measure);
            if view.truncates(PinPad::line_w(title)) {
                out.push(format!("{} {line:?}", language.tag()));
            }
        }
    }
    assert!(out.is_empty(), "{out:#?}");
}
