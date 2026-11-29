//! subtitle-features slice: the single-cue view, the secondary placement and Litefin's shadows.
use super::*;
use crate::catalog::session::{SubtitleEdge, SubtitlePosition, SubtitleShadowColor, SubtitleSize, UiPrefs};
use crate::catalog::session::ui_prefs::{SecondarySubtitlePosition, SecondarySubtitleSize, SubtitleShadowOpacity};
use crate::player::text_style::{TextShadow, TextStyle};

const S: i64 = 1_000_000_000;

fn cue(start: i64, end: i64, class: AlignClass, seq: u32) -> ClipCue {
    ClipCue { start, end, class, seq }
}

fn style_of(prefs: UiPrefs) -> TextStyle {
    TextStyle::of(SubtitleSize::Medium, SubtitlePosition::Low, &prefs)
}

fn fields(header: &str, style: &str) -> Vec<String> {
    header.lines().find(|l| l.starts_with(&format!("Style: {style},"))).unwrap()
        .trim_start_matches("Style: ").split(',').map(str::to_string).collect()
}

/// Litefin's off: the cue on screen stays until it ends, and only then does the earliest-starting
/// cue still running show; a top sign waits its turn like dialogue, and a cue that never gets a
/// turn is never drawn.
#[test]
fn single_cue_keeps_the_cue_on_screen_until_it_ends() {
    let cues = [cue(0, 5 * S, AlignClass::Bottom, 0), cue(2 * S, 8 * S, AlignClass::Top, 1), cue(3 * S, 4 * S, AlignClass::Bottom, 2)];
    assert_eq!(single_cue_spans(&cues), [(0, 0, 5 * S), (1, 5 * S, 8 * S)], "the sign shows once the dialogue ends; the short cue never");
    assert_eq!(newest_wins_spans(&cues).len(), 4, "today's view shows both classes at once and clips by start");
    // two cues starting together: the first in file order is the earlier
    let same = [cue(0, 2 * S, AlignClass::Bottom, 0), cue(0, 3 * S, AlignClass::Bottom, 1)];
    assert_eq!(single_cue_spans(&same), [(0, 0, 2 * S), (1, 2 * S, 3 * S)]);
    // never two at one time
    let spans = single_cue_spans(&cues);
    assert!(spans.windows(2).all(|w| w[0].2 <= w[1].1), "{spans:?}");
}

/// Off moves a sign to the bottom and shows one cue at a time in a converted file; on is today's.
#[test]
fn overlapping_off_converts_a_file_to_one_bottom_cue_at_a_time() {
    let srt = "1\n00:00:01,000 --> 00:00:05,000\nDialogue\n\n2\n00:00:02,000 --> 00:00:08,000\n{\\an8}SIGN\n";
    let on = script_from_text(srt, TextDialect::Srt, CueRules::default());
    assert_eq!(on, script_from_srt(srt), "on is today's conversion");
    assert!(on.events.contains(",An8,,") && on.events.lines().count() == 2, "{}", on.events);
    let off = script_from_text(srt, TextDialect::Srt, CueRules { single: true, bottom: false });
    assert_eq!(off.events, "Dialogue: 0,0:00:01.00,0:00:05.00,Default,,0,0,0,,Dialogue\n\
        Dialogue: 0,0:00:05.00,0:00:08.00,Default,,0,0,0,,SIGN\n");
    assert_eq!(CueRules::of(&UiPrefs { subtitle_overlapping_off: true, ..UiPrefs::default() }), CueRules { single: true, bottom: false });
    assert_eq!(CueRules::of(&UiPrefs::default()), CueRules::default(), "Litefin's default is on");
    // the secondary track keeps both cues, both at the bottom, which libass stacks
    let secondary = script_from_text(srt, TextDialect::Srt, CueRules { single: false, bottom: true });
    assert!(!secondary.events.contains(",An8,") && secondary.events.lines().count() == 2, "{}", secondary.events);
}

/// The secondary style: Litefin's seven sizes against the caption's Medium, its foot the picked
/// percent of the screen above the bottom, everything else the caption's look.
#[test]
fn the_secondary_style_takes_its_size_and_place() {
    let at = |size, pos| {
        let prefs = UiPrefs { secondary_subtitle_size: size, secondary_subtitle_position: SecondarySubtitlePosition(pos), ..UiPrefs::default() };
        TextStyle::secondary_of(&prefs)
    };
    let medium = at(SecondarySubtitleSize::Medium, 80);
    assert_eq!(medium.scale(), TextStyle::default().scale(), "a Medium secondary is as large as a Medium caption, as in Litefin");
    assert_eq!(medium.bottom_margin_v(), 864, "80 % of 1080 above the bottom edge");
    assert_eq!(UiPrefs::default().secondary_subtitle_position.0, 80, "Litefin's 80 by default");
    for (size, pct) in SecondarySubtitleSize::LADDER.into_iter().zip([60, 80, 100, 110, 120, 140, 160]) {
        let style = at(size, 10);
        assert_eq!(style.scale_pct, pct);
        assert!((style.scale() - f32::from(pct) / 100.0).abs() < 1e-6, "{size:?}");
        assert_eq!(fields(&header(&style), "Default")[2], number(text_style::font_size(style.scale())), "{size:?}");
        assert_eq!(style.bottom_margin_v(), 108);
    }
    for pos in [0, 25, 50, 100] {
        assert_eq!(fields(&header(&at(SecondarySubtitleSize::Medium, pos)), "Default")[21], (u32::from(pos) * 1080 / 100).to_string());
    }
    let looked = TextStyle::secondary_of(&UiPrefs { subtitle_edge: SubtitleEdge::Raised, ..UiPrefs::default() });
    assert_eq!(looked.shadow, style_of(UiPrefs { subtitle_edge: SubtitleEdge::Raised, ..UiPrefs::default() }).shadow, "the caption's look");
    assert!(SecondarySubtitlePosition(49).bottom_half() && !SecondarySubtitlePosition(50).bottom_half());
}

/// Today's two edges and the defaults draw exactly as before: no shadow tags, the same styles.
#[test]
fn todays_shadow_styles_are_unchanged() {
    assert_eq!(style_of(UiPrefs::default()), TextStyle::default());
    assert_eq!(UiPrefs::default().subtitle_edge, SubtitleEdge::Border, "Border by default, as before");
    for edge in [SubtitleEdge::None, SubtitleEdge::Border] {
        let style = style_of(UiPrefs { subtitle_edge: edge, subtitle_shadow_opacity: SubtitleShadowOpacity(75), ..UiPrefs::default() });
        assert_eq!(style.shadow, None, "{edge:?}");
        assert_eq!(ShadowLook::of(&style), None);
        assert_eq!(header(&style), header(&style_of(UiPrefs { subtitle_edge: edge, ..UiPrefs::default() })), "Shadow Opacity reaches no edge");
    }
}

/// Each of Litefin's shadows: its style fields and its tags, with Shadow Opacity in the alpha (the
/// copies Litefin stacks counted in) and Shadow Color in the colour.
#[test]
fn each_shadow_style_writes_litefins_override_set() {
    let look = |edge, opacity| {
        let style = style_of(UiPrefs { subtitle_edge: edge, subtitle_shadow_opacity: SubtitleShadowOpacity(opacity),
            subtitle_shadow_color: SubtitleShadowColor::Blue, ..UiPrefs::default() });
        (ShadowLook::of(&style).unwrap(), fields(&header(&style), "Default"))
    };
    // Uniform: a 1 px blurred edge, eight copies of 20 % stacking to 83 % (alpha 0x2B)
    let (uniform, f) = look(SubtitleEdge::Uniform, 20);
    assert_eq!((uniform.main.as_str(), uniform.under.as_deref()), ("{\\blur3}", None));
    assert_eq!([&f[5], &f[6], &f[16], &f[17]], ["&H2BFF0000", "&HFF000000", "1", "0"]);
    // Drop shadow: one copy at the opacity itself
    let (drop, f) = look(SubtitleEdge::DropShadow, 20);
    assert_eq!(drop.main, "{\\blur3}");
    assert_eq!([&f[5], &f[16], &f[17]], ["&HCCFF0000", "0.5", "0"]);
    let (opaque, _) = look(SubtitleEdge::DropShadow, 100);
    assert_eq!(opaque.outline_colour, "&H00FF0000", "full opacity is alpha 00");
    let (clear, _) = look(SubtitleEdge::DropShadow, 0);
    assert_eq!(clear.outline_colour, "&HFFFF0000", "none is alpha FF");
    // Uniform + borders: the border stays (2 px, black at 85 %) and the halo is an under-layer
    let (both, f) = look(SubtitleEdge::UniformBorder, 20);
    assert_eq!([&f[5], &f[16], &f[17]], ["&H26FF0000", "2", "0"], "the border as Border draws it, in the shadow colour");
    assert_eq!((both.main.as_str(), both.under.as_deref()), ("", Some("{\\blur3\\bord3\\3c&HFF0000&\\3a&H2B&\\1a&HFF&}")));
    // Raised: an invisible 1 px edge takes the blur; the dark copy is the style's shadow down-right,
    // the white one the under-layer's up-left; three copies of 20 % stack to 49 % (alpha 0x82)
    let (raised, f) = look(SubtitleEdge::Raised, 20);
    assert_eq!([&f[5], &f[6], &f[16], &f[17]], ["&HFF000000", "&H82FF0000", "1", "1"]);
    assert_eq!(raised.main, "{\\blur3}");
    assert_eq!(raised.under.as_deref(), Some("{\\blur3\\1a&HFF&\\xshad-1\\yshad-1\\4c&HFFFFFF&\\4a&H82&}"));
    let (depressed, _) = look(SubtitleEdge::Depressed, 20);
    assert_eq!(depressed.main, "{\\blur3\\xshad-1\\yshad-1}");
    assert_eq!(depressed.under.as_deref(), Some("{\\blur3\\1a&HFF&\\xshad1\\yshad1\\4c&HFFFFFF&\\4a&H82&}"));
    assert_eq!(style_of(UiPrefs { subtitle_edge: SubtitleEdge::Depressed, ..UiPrefs::default() }).shadow,
        Some((TextShadow::Depressed, 0, 20)), "black at Litefin's 20 % by default");
    // a Background Color box stays the edge
    let boxed = style_of(UiPrefs { subtitle_edge: SubtitleEdge::Raised,
        subtitle_background: crate::catalog::session::SubtitleBackground::Black, ..UiPrefs::default() });
    assert_eq!(ShadowLook::of(&boxed), None);
}

/// The tags reach libass's input: an embedded packet and a whole script, the two-tone styles one
/// layer over a copy whose ReadOrder no event of the renderer has.
#[test]
fn the_shadow_tags_reach_the_events() {
    let raised = ShadowLook::of(&style_of(UiPrefs { subtitle_edge: SubtitleEdge::Raised, ..UiPrefs::default() })).unwrap();
    let packet = event_payload(7, 8, "{\\i1}Hi");
    let (main, under) = decorate_packet(packet.as_bytes(), &raised, true);
    assert_eq!(String::from_utf8(main).unwrap(), "7,1,An8,,0,0,0,,{\\blur3}{\\i1}Hi");
    assert_eq!(String::from_utf8(under.unwrap()).unwrap(),
        format!("20007,0,An8,,0,0,0,,{}{{\\i1}}Hi", raised.under.as_deref().unwrap()));
    let (alone, none) = decorate_packet(packet.as_bytes(), &raised, false);
    assert_eq!((String::from_utf8(alone).unwrap().as_str(), none), ("7,0,An8,,0,0,0,,{\\blur3}{\\i1}Hi", None));
    let uniform = ShadowLook::of(&style_of(UiPrefs { subtitle_edge: SubtitleEdge::Uniform, ..UiPrefs::default() })).unwrap();
    let script = format!("{}Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,One\nDialogue: 0,0:00:03.00,0:00:04.00,An8,,0,0,0,,Two",
        header(&TextStyle::default()));
    let out = String::from_utf8(decorate_script(script.as_bytes(), &uniform).unwrap()).unwrap();
    assert!(out.starts_with(&header(&TextStyle::default())), "the header is the styles' business");
    assert!(out.ends_with("Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\\blur3}One\n\
        Dialogue: 0,0:00:03.00,0:00:04.00,An8,,0,0,0,,{\\blur3}Two"), "{out}");
    let two_tone = String::from_utf8(decorate_script(script.as_bytes(), &raised).unwrap()).unwrap();
    assert_eq!(two_tone.lines().filter(|l| l.starts_with("Dialogue: 0,")).count(), 2, "an under-layer per event");
    assert_eq!(two_tone.lines().filter(|l| l.starts_with("Dialogue: 1,")).count(), 2, "the events over them");
}

// ---- playback-tech slice

/// HDR Text Color colours the text alone: over a white Background Color box, black HDR text is a
/// black fill on the white box, never a box tinted black with the text inside it; the edge and
/// shadow keep theirs too. White, the default, writes the header an SDR picture gets.
#[test]
fn the_hdr_text_color_is_the_primary_colour_and_leaves_the_box_alone() {
    use crate::catalog::session::ui_prefs::HdrTextColor;
    use crate::catalog::session::SubtitleBackground;
    let boxed = UiPrefs { subtitle_background: SubtitleBackground::White, subtitle_text_color_hdr: HdrTextColor::Black,
        ..UiPrefs::default() };
    let sdr = fields(&header(&style_of(boxed.clone())), "Default");
    let hdr = fields(&header(&style_of(boxed.clone()).at_hdr(true, &boxed)), "Default");
    assert_eq!((sdr[3].as_str(), sdr[5].as_str(), sdr[15].as_str()), ("&H00FFFFFF", "&H00FFFFFF", "3"), "white text on a white box");
    assert_eq!((hdr[3].as_str(), hdr[5].as_str()), ("&H00000000", "&H00FFFFFF"), "black text, the box still white");
    assert_eq!(hdr[4..], sdr[4..], "nothing but the text's colour moves");
    let blue = UiPrefs { subtitle_text_color_hdr: HdrTextColor::Blue, ..UiPrefs::default() };
    let edged = fields(&header(&style_of(blue.clone()).at_hdr(true, &blue)), "Default");
    assert_eq!((edged[3].as_str(), edged[5].as_str()), ("&H00FF0000", "&H26000000"), "blue text, its black edge kept");
    let plain = UiPrefs::default();
    assert_eq!(header(&style_of(plain.clone()).at_hdr(true, &plain)), header(&style_of(plain)), "the default is today's header");
}
