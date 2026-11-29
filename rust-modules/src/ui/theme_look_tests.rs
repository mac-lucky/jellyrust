//! display-look slice: Button Style, Focus Border Style and Hide Unfocused Borders. The defaults
//! are what every build before them drew, bit for bit, in every Theme Mode; each Button Style is
//! Litefin's table over the worn accent with a legible label, on a primary button (the focused
//! Action face) and a secondary one (the Accent face: the mode's plate at rest, the style's
//! focused pair under focus as Litefin's dialog and empty-state buttons); each Focus Border
//! Style is Litefin's table on a primary button, while inputs and episode cards keep the generic
//! focus border; Hide Unfocused Borders takes the idle border away and nothing else.
use super::look::{button_face, ButtonFace};
use super::*;
use crate::ui::widgets::{ControlGround, ControlStyle};

fn bits(c: [f32; 4]) -> [u32; 4] {
    c.map(f32::to_bits)
}

fn look_with(f: impl FnOnce(&mut Look)) -> Look {
    let mut l = Look::DEFAULT;
    f(&mut l);
    l
}

/// The default look is today's primary button in every mode, and wearing it changes nothing.
#[test]
fn the_default_button_look_is_the_accent_under_its_ink_in_every_mode() {
    assert_eq!(look(), Look::DEFAULT, "a thread wears the default until the app publishes");
    for mode in Mode::ALL {
        let _mode = wear_mode_for_test(DEFAULT_ACCENT, true, mode, false, false);
        let face = primary_button();
        assert_eq!([face.fill, face.ink, face.focus_fill, face.focus_ink].map(bits),
            [brand_fill(), brand_ink(), brand_fill(), brand_ink()].map(bits), "{mode:?}");
        assert_eq!(face.focus_border, None, "{mode:?}: Hidden, Litefin's default and every build's");
        assert_eq!(rest_border(action_border()).map(bits), Some(bits(action_border())), "{mode:?}");
        let (fill, ink) = ControlStyle::Action { active: false }.colors(true, ControlGround::Keyed);
        assert_eq!((bits(fill), bits(ink)), (bits(brand_fill()), bits(brand_ink())), "{mode:?}: the focused Action face");
    }
    let _same = wear_look_for_test(Look::DEFAULT);
    assert!(!publish_look(Look::DEFAULT), "the default again changes nothing");
}

/// Litefin's `base.css` table for each style over the default accent, in Black, a dark mode and a
/// light mode: the primary button's fill and label at rest and focused, the focused Action face
/// that draws them, a label that reads at least as well as Litefin's own default pair (2.98:1),
/// and a secondary button that rests on the mode's plate and takes the style's focused pair.
#[test]
fn each_button_style_fills_and_labels_the_primary_buttons_as_litefin_does() {
    let white = swatch([0xff; 3]);
    let black = swatch([0; 3]);
    let off_white = swatch([0xf5, 0xf5, 0xf7]);
    let off_black = swatch([0x1c, 0x1c, 0x1e]);
    // Litefin's own default pair, `#d4d5f7` on `#6b6ede`
    let floor = contrast_over(brand_ink(), brand_fill()) - 1e-3;
    for mode in [Mode::Black, Mode::Ember, Mode::Frost] {
        let _mode = wear_mode_for_test(DEFAULT_ACCENT, true, mode, false, false);
        let p = palette();
        let secondary = [false, true].map(|f| ControlStyle::Accent.colors(f, ControlGround::Keyed));
        let idle_action = ControlStyle::Action { active: false }.colors(false, ControlGround::Keyed);
        for (style, want) in [
            (ButtonStyle::ThemeDefault, (p.accent, p.ink, p.accent)),
            (ButtonStyle::ThemeInverted, (p.content, p.content_ink, p.content)),
            (ButtonStyle::MonochromeBw, (white, black, off_white)),
            (ButtonStyle::MonochromeWb, (black, white, off_black)),
            (ButtonStyle::WhiteAccent, (white, p.accent, off_white)),
            (ButtonStyle::BlackAccent, (black, p.accent, off_black)),
            (ButtonStyle::AccentWhite, (p.accent, white, p.accent)),
            (ButtonStyle::AccentBlack, (p.accent, black, p.accent)),
        ] {
            let _look = wear_look_for_test(look_with(|l| l.buttons = style));
            let face = primary_button();
            let tag = format!("{mode:?} {style:?}");
            assert_eq!([face.fill, face.ink, face.focus_fill, face.focus_ink].map(bits),
                [want.0, want.1, want.2, want.1].map(bits), "{tag}");
            let (fill, ink) = ControlStyle::Action { active: false }.colors(true, ControlGround::Keyed);
            assert_eq!((bits(fill), bits(ink)), (bits(face.fill), bits(face.ink)), "{tag}: a focused primary button");
            for (ground, what) in [(face.fill, "at rest"), (face.focus_fill, "focused")] {
                let c = contrast_over(face.ink, ground);
                assert!(c >= floor, "{tag}: the label {what} reads at {c:.2}:1");
            }
            let (idle_fill, idle_ink) = ControlStyle::Action { active: false }.colors(false, ControlGround::Keyed);
            assert_eq!((bits(idle_fill), bits(idle_ink)), (bits(idle_action.0), bits(idle_action.1)),
                "{tag}: the idle Action film is the mode's, in every style");
            let [idle, focused] = [false, true].map(|f| ControlStyle::Accent.colors(f, ControlGround::Keyed));
            assert_eq!((bits(idle.0), bits(idle.1)), (bits(secondary[0].0), bits(secondary[0].1)),
                "{tag}: a secondary button rests on the mode's plate in every style");
            // Litefin's `.modal-action-btn:focus` / `.empty-state-btn:focus`: the style's focused
            // pair, and Theme accent the keyed face every build drew
            let want_focused = match style {
                ButtonStyle::ThemeDefault => secondary[1],
                _ => (face.focus_fill, face.focus_ink),
            };
            assert_eq!((bits(focused.0), bits(focused.1)), (bits(want_focused.0), bits(want_focused.1)),
                "{tag}: a focused secondary button");
            let c = contrast_over(focused.1, focused.0);
            assert!(c >= floor, "{tag}: the focused secondary label reads at {c:.2}:1");
        }
    }
}

/// Litefin's Focus Border Style table on a primary button for every Button Style, and the
/// generic focus border (inputs, episode cards, the sign-in controls) left as it was.
#[test]
fn each_focus_border_style_rings_the_primary_buttons_and_leaves_inputs_and_episode_cards() {
    let white = swatch([0xff; 3]);
    let black = swatch([0; 3]);
    let generic = [focus_border(), browse_lf::search_border_focus(), settings_lf::login_ring()].map(bits);
    let p = palette();
    for style in ButtonStyle::ALL {
        // (Follow Theme, Inverted) per Litefin's `base.css`
        let (follow, inverted) = match style {
            ButtonStyle::ThemeDefault => (p.ink, p.accent),
            ButtonStyle::ThemeInverted => (p.accent, p.content),
            ButtonStyle::MonochromeBw => (black, white),
            ButtonStyle::MonochromeWb => (white, black),
            ButtonStyle::WhiteAccent => (p.accent, white),
            ButtonStyle::BlackAccent => (p.accent, black),
            ButtonStyle::AccentWhite => (white, p.accent),
            ButtonStyle::AccentBlack => (black, p.accent),
        };
        for (border, want) in [(FocusBorder::Hidden, None), (FocusBorder::FollowTheme, Some(follow)),
            (FocusBorder::Inverted, Some(inverted)), (FocusBorder::White, Some(white)), (FocusBorder::Black, Some(black))] {
            let ButtonFace { focus_border: ring, .. } = button_face(style, border);
            assert_eq!(ring.map(bits), want.map(bits), "{style:?} {border:?}");
            let _look = wear_look_for_test(look_with(|l| {
                l.buttons = style;
                l.focus_border = border;
            }));
            assert_eq!(primary_button().focus_border.map(bits), want.map(bits), "{style:?} {border:?}: worn");
            assert_eq!([focus_border(), browse_lf::search_border_focus(), settings_lf::login_ring()].map(bits), generic,
                "{style:?} {border:?}: an input's and an episode card's border are `--jf-button-border-focus`");
        }
    }
}

/// A focused metadata chip wears the primary pair and the style's border; at rest its border
/// goes with Hide Unfocused Borders while its plate stays.
#[test]
fn a_chip_draws_the_primary_focus_and_hides_its_idle_border_on_request() {
    use crate::ui::draw_census::{capture_prims, declares, Prim};
    use crate::ui::fixture::FixtureMeasure as M;
    use crate::ui::widgets::LfPlate;
    let rings = |prims: &[Prim]| prims.iter().filter(|p| p.tag == 3).count();
    let draw = |focused: bool| capture_prims(|| {
        LfPlate::Chip { focused }.draw(crate::ui::Painter::recording(), 100.0, 100.0, "Drama", &M);
    });
    assert_eq!((rings(&draw(true)), rings(&draw(false))), (0, 1), "today: no ring focused, the chip border at rest");
    {
        let _look = wear_look_for_test(look_with(|l| l.hide_unfocused_borders = true));
        let idle = draw(false);
        assert_eq!(rings(&idle), 0, "Hide Unfocused Borders: no idle border");
        assert!(declares(&idle, details_lf::chip_fill()), "the plate stays");
    }
    let _look = wear_look_for_test(look_with(|l| {
        l.buttons = ButtonStyle::MonochromeBw;
        l.focus_border = FocusBorder::Black;
    }));
    let focused = draw(true);
    assert_eq!(rings(&focused), 1, "the style's focus border");
    assert!(declares(&focused, swatch([0xf5, 0xf5, 0xf7])), "the focused fill is #f5f5f7");
}

/// Hide Unfocused Borders hands an idle border back only while it is off.
#[test]
fn hide_unfocused_borders_takes_the_idle_border_away() {
    let c = action_border();
    assert_eq!(rest_border(c).map(bits), Some(bits(c)));
    let _look = wear_look_for_test(look_with(|l| l.hide_unfocused_borders = true));
    assert_eq!(rest_border(c), None);
}

/// The ring a drawn primitive declares: its colour's rgb and its stroke width (`rring` records
/// its radius, its width, then its colour).
fn ring_of(p: &crate::ui::draw_census::Prim) -> ([u32; 3], f32) {
    let v = &p.values;
    ([v[3] as u32, v[4] as u32, v[5] as u32], f32::from_bits(v[1] as u32))
}
fn rgb_bits(c: [f32; 4]) -> [u32; 3] {
    [c[0].to_bits(), c[1].to_bits(), c[2].to_bits()]
}

/// A switch as drawn: focused it wears the style's focus border, or the action border it always
/// wore while Hidden; at rest its ring goes with Hide Unfocused Borders; on, its track and knob
/// are the primary button's fill and label.
#[test]
fn a_switch_draws_the_focus_border_and_the_idle_ring_by_the_look() {
    use crate::ui::draw_census::{capture_prims, declares};
    let rings = |on: bool, focused: bool| -> Vec<([u32; 3], f32)> {
        capture_prims(|| crate::ui::table::draw_switch(crate::ui::Painter::recording(), 900.0, 300.0, on, focused))
            .iter().filter(|p| p.tag == 3).map(ring_of).collect()
    };
    let action = (rgb_bits(action_border()), 2.0);
    assert_eq!((rings(false, true), rings(false, false)), (vec![action], vec![action]), "today: the action ring, focused or not");
    for (border, ring) in [(FocusBorder::White, swatch([0xff; 3])), (FocusBorder::Black, swatch([0; 3]))] {
        let _look = wear_look_for_test(look_with(|l| l.focus_border = border));
        assert_eq!(rings(true, true), vec![(rgb_bits(ring), 2.0)], "{border:?}: the focus border");
        assert_eq!(rings(true, false), vec![action], "{border:?}: at rest the idle ring");
    }
    {
        let _look = wear_look_for_test(look_with(|l| l.hide_unfocused_borders = true));
        assert!(rings(false, false).is_empty(), "Hide Unfocused Borders: no idle ring");
        assert_eq!(rings(false, true), vec![action], "focused keeps the ring it wore while Hidden");
    }
    let _look = wear_look_for_test(look_with(|l| l.buttons = ButtonStyle::MonochromeBw));
    let on = capture_prims(|| crate::ui::table::draw_switch(crate::ui::Painter::recording(), 900.0, 300.0, true, false));
    assert!(declares(&on, swatch([0xff; 3])) && declares(&on, swatch([0; 3])), "on: a white track under a black knob");
}

/// A track menu's focused option wears the style's focus border and nothing else does: not a
/// Classic table's focused row, not a track menu that does not hold focus.
#[test]
fn only_a_focused_track_option_wears_the_focus_border() {
    use crate::ui::draw_census::capture_prims;
    use crate::ui::table::{Row, Section, TableStyle, TableView};
    let black = rgb_bits(swatch([0; 3]));
    let black_rings = |style: TableStyle, focused: bool| -> Vec<f32> {
        let mut t = TableView::new();
        t.set_style(style);
        t.set_sections(vec![Section::new("Audio").row(Row::new("English")).row(Row::new("Deutsch"))], 0, false);
        t.list_focused = focused;
        capture_prims(|| t.draw(crate::ui::Painter::recording(), crate::ui::Rect::new(0.0, 0.0, 800.0, 600.0), &crate::ui::fixture::FixtureMeasure))
            .iter().filter(|p| p.tag == 3).map(ring_of).filter(|(c, _)| *c == black).map(|(_, w)| w).collect()
    };
    assert!(black_rings(TableStyle::Track, true).is_empty(), "Hidden: no focus border, as today");
    let _look = wear_look_for_test(look_with(|l| l.focus_border = FocusBorder::Black));
    assert_eq!(black_rings(TableStyle::Track, true), vec![PRIMARY_FOCUS_BORDER_W], "the focused option");
    assert!(black_rings(TableStyle::Track, false).is_empty(), "a track menu without focus");
    assert!(black_rings(TableStyle::Classic, true).is_empty(), "a Classic settings row");
}

/// A decision alert's focused answers (the exit and sign-out questions, Litefin's
/// `.modal-action-btn`) wear the style's focused pair in Black and in Frost; under Theme accent
/// they draw the keyed face they always did, and a destructive answer keeps its red.
#[test]
fn a_decision_alerts_focused_answer_wears_the_button_style() {
    use crate::ui::decision_alert::{Answers, Choice, DecisionAlert, Tone};
    use crate::ui::draw_census::{capture_prims, declares};
    let _serial = nj_base::testlock::serial();
    let off_black = swatch([0x1c, 0x1c, 0x1e]);
    let drawn = |tone: Tone, choice: Choice| {
        let mut alert = DecisionAlert::new();
        alert.set_tone(tone);
        alert.open_card(c"Exit JellyRust?", Vec::new(), Answers::Two);
        alert.set_choice(choice);
        for _ in 0..60 {
            alert.update(1.0 / 60.0);
        }
        capture_prims(|| crate::ui::record_walk(|| alert.draw(c"Cancel", c"Exit", &nj_machine::machine::BareMeasure)))
    };
    for mode in [Mode::Black, Mode::Frost] {
        let _mode = wear_mode_for_test(DEFAULT_ACCENT, true, mode, false, false);
        for choice in [Choice::Cancel, Choice::Destructive] {
            assert!(!declares(&drawn(Tone::Neutral, choice), off_black), "{mode:?} {choice:?}: Theme accent, the keyed face");
        }
        let _look = wear_look_for_test(look_with(|l| l.buttons = ButtonStyle::MonochromeWb));
        for choice in [Choice::Cancel, Choice::Destructive] {
            assert!(declares(&drawn(Tone::Neutral, choice), off_black), "{mode:?} {choice:?}: Black & White's focused fill");
        }
        let exit = drawn(Tone::Destructive, Choice::Destructive);
        assert!(declares(&exit, DANGER) && !declares(&exit, off_black), "{mode:?}: the focused destructive answer stays red");
    }
}

/// The shared Button as drawn (Litefin's `.modal-action-btn` and `.empty-state-btn`), in Black and
/// in Frost, under Theme accent and Black & White: focused, each Focus Border Style's border is a
/// hollow ring on the face's outline over the face it wore while Hidden (a face's rim is light added
/// to its fill, so only a hollow ring shows a dark border over a light face), and Hidden draws that
/// face alone; at rest Hide Unfocused Borders takes its edge away and keeps its plate. A
/// destructive answer and a button over the video keep their rims.
#[test]
fn the_shared_buttons_edge_is_the_focus_border_and_goes_at_rest_on_request() {
    use crate::ui::draw_census::capture_prims;
    use crate::ui::widgets::Button;
    use crate::ui::View as _;
    let _serial = nj_base::testlock::serial();
    let faces = |style: ControlStyle, ground: ControlGround, focused: bool| -> Vec<Vec<u64>> {
        capture_prims(|| {
            Button::new(c"Exit".as_ptr(), size::BODY, crate::ui::Rect::new(100.0, 100.0, 260.0, 60.0))
                .style(style).ground(ground).focused(focused)
                .draw(&crate::ui::Env::inert(), crate::ui::Painter::recording());
        })
        .into_iter().filter(|p| p.tag == 10).map(|p| p.values).collect()
    };
    // a face records its outline, its top and bottom fills (a length, then 4 channels each), its
    // rim (the same), the rim's top weight, its width, then its glow: none on a keyed ground
    let fills = |v: &[u64]| {
        let n = v.len();
        assert_eq!(v[n - 1], 0, "no glow");
        (v[n - 17..n - 13].to_vec(), v[n - 12..n - 8].to_vec())
    };
    let edge = |v: &[u64]| {
        let n = v.len();
        ([v[n - 7] as u32, v[n - 6] as u32, v[n - 5] as u32], f32::from_bits(v[n - 2] as u32))
    };
    let outline = |v: &[u64]| v[..v.len() - 18].to_vec();
    let plate = |v: &[u64]| v[..v.len() - 8].to_vec();
    let kept = [(ControlStyle::Danger, ControlGround::Keyed), (ControlStyle::Accent, ControlGround::Unkeyed)];
    let others = || kept.iter().flat_map(|&(s, g)| [false, true].map(|f| faces(s, g, f))).collect::<Vec<_>>();
    for mode in [Mode::Black, Mode::Frost] {
        let _mode = wear_mode_for_test(DEFAULT_ACCENT, true, mode, false, false);
        let [idle, focused] = [false, true].map(|f| faces(ControlStyle::Accent, ControlGround::Keyed, f));
        assert_eq!((idle.len(), focused.len()), (1, 1), "{mode:?}: one face each");
        let rims = others();
        for style in [ButtonStyle::ThemeDefault, ButtonStyle::MonochromeWb] {
            let hidden = {
                let _look = wear_look_for_test(look_with(|l| l.buttons = style));
                faces(ControlStyle::Accent, ControlGround::Keyed, true)
            };
            if style == ButtonStyle::ThemeDefault {
                assert_eq!(hidden, focused, "{mode:?}: the default look draws the face it always did");
            }
            for border in FocusBorder::ALL {
                let _look = wear_look_for_test(look_with(|l| {
                    l.buttons = style;
                    l.focus_border = border;
                }));
                let worn = faces(ControlStyle::Accent, ControlGround::Keyed, true);
                let at = format!("{mode:?} {style:?} {border:?}");
                match primary_button().focus_border {
                    None => assert_eq!(worn, hidden, "{at}: the face it wore"),
                    Some(ring) => {
                        assert_eq!(worn.len(), 2, "{at}: the face, then the border");
                        assert_eq!(worn[0], hidden[0], "{at}: the face it wore while Hidden");
                        assert_eq!(fills(&worn[1]), (vec![0; 4], vec![0; 4]), "{at}: a hollow ring");
                        assert_eq!(edge(&worn[1]), (rgb_bits(ring), PRIMARY_FOCUS_BORDER_W), "{at}: the border");
                        assert_eq!(outline(&worn[1]), outline(&worn[0]), "{at}: on the face's outline");
                    }
                }
                assert_eq!(faces(ControlStyle::Accent, ControlGround::Keyed, false), idle, "{at}: at rest no border");
                assert_eq!(others(), rims, "{at}: a danger or video button keeps its rim");
            }
        }
        let _look = wear_look_for_test(look_with(|l| l.hide_unfocused_borders = true));
        let bare = faces(ControlStyle::Accent, ControlGround::Keyed, false);
        assert_eq!(bare.len(), 1, "{mode:?}: one face");
        assert_eq!(edge(&bare[0]), ([0; 3], 0.0), "{mode:?}: Hide Unfocused Borders, no idle edge");
        assert_eq!(plate(&bare[0]), plate(&idle[0]), "{mode:?}: the plate stays");
        assert_eq!(faces(ControlStyle::Accent, ControlGround::Keyed, true), focused, "{mode:?}: focused keeps its rim");
        assert_eq!(others(), rims, "{mode:?}: a danger or video button keeps its rim");
    }
}
