//! subtitle-features slice, the pure half: Litefin's Overlapping Subtitles & Signs switched off
//! (one cue at a time, signs at the bottom), the secondary track's bottom placement, and Litefin's
//! blurred and two-tone shadows as libass override tags (Litefin's `SubtitleStyles.getTextStyles`
//! draws them as CSS text shadows; its names, values and rules are copied, never its code).
//!
//! The cue rules shape what a converter emits ([`CueRules`]). A shadow is half style fields, which
//! [`super::header`] writes, and half per-event tags, which the renderer adds as it hands a
//! text-origin source to libass ([`decorate_packet`], [`decorate_script`]), so the source keeps
//! its events and a Shadow Style change reopens the renderer through the source's origin.
use super::{newest_wins_spans, Align, ClipCue, DEFAULT_ALIGN};
use crate::player::text_style::{TextShadow, TextStyle};

/// How a text track's concurrent cues are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct CueRules {
    /// Overlapping Subtitles & Signs switched off: one cue at a time ([`single_cue_spans`]), a sign
    /// drawn at the bottom like the dialogue.
    pub single: bool,
    /// Every cue at the bottom styles: the secondary track, which its position places.
    pub bottom: bool,
}

impl CueRules {
    pub(crate) fn of(prefs: &crate::catalog::session::UiPrefs) -> Self {
        Self { single: prefs.subtitle_overlapping_off, bottom: false }
    }

    /// The visible spans of `cues`: today's newest-wins view per alignment class, or one cue at a time.
    pub(crate) fn spans(self, cues: &[ClipCue]) -> Vec<(usize, i64, i64)> {
        if self.single { single_cue_spans(cues) } else { newest_wins_spans(cues) }
    }

    /// The alignment a cue asking for `align` is drawn with: Litefin's single-cue view and its
    /// secondary overlay put every cue at the bottom, centred.
    pub(crate) fn align(self, align: Align) -> Align {
        if self.single || self.bottom { DEFAULT_ALIGN } else { align }
    }
}

/// Litefin's single-cue view (`SubtitleManager` with `subtitleOverlappingCues` off): one cue at a
/// time across every alignment; the cue on screen stays until it ends, and then the earliest-starting
/// cue still running takes its place. Disjoint `(cue, start, end)` spans in start order, a cue
/// interrupted by nothing being one span.
pub(crate) fn single_cue_spans(cues: &[ClipCue]) -> Vec<(usize, i64, i64)> {
    use std::collections::{BTreeMap, BTreeSet};
    let mut edges: BTreeMap<i64, Vec<(usize, bool)>> = BTreeMap::new();
    for (i, cue) in cues.iter().enumerate().filter(|(_, c)| c.end > c.start) {
        edges.entry(cue.start).or_default().push((i, true));
        edges.entry(cue.end).or_default().push((i, false));
    }
    let key = |i: usize| (cues[i].start, cues[i].seq, i);
    let mut active = BTreeSet::new();
    let mut out: Vec<(usize, i64, i64)> = Vec::new();
    let (mut shown, mut previous) = (None::<usize>, None::<i64>);
    for (time, changes) in edges {
        if let (Some(start), Some(i)) = (previous, shown) {
            match out.last_mut() {
                Some((last, _, end)) if *last == i && *end == start => *end = time,
                _ => out.push((i, start, time)),
            }
        }
        for (i, starts) in changes {
            if starts { active.insert(key(i)); } else { active.remove(&key(i)); }
        }
        if !shown.is_some_and(|i| active.contains(&key(i))) {
            shown = active.first().map(|&(_, _, i)| i);
        }
        previous = Some(time);
    }
    out
}

// ---- shadows -------------------------------------------------------------------------------------

/// Litefin's shadow blur (`subtitleDropShadowBlur`, 6 CSS px on its 1920x1080 page): a Gaussian of
/// sigma 3 px, libass's `\blur3` at PlayRes 1080 with ScaledBorderAndShadow.
const BLUR: u32 = 3;
/// The ReadOrder an under-layer event takes above its event's. A renderer holds at most
/// `ass::MAX_EVENTS` events, so no event's own ReadOrder reaches it.
const UNDER_READ_ORDER: u64 = 20_000;
/// libass's bounds on one renderer (`src/ass.c`): an under-layer that would pass them is left out.
const MAX_EVENTS: usize = 20_000;
const MAX_SCRIPT_BYTES: usize = 8 * 1024 * 1024;

/// What a blurred or two-tone Shadow Style puts in the synthesized styles and around each event.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ShadowLook {
    /// The style's `Outline` and `OutlineColour` (left to the border under Uniform + borders).
    pub outline: f64,
    pub outline_colour: String,
    /// The style's `BackColour` and `Shadow` depth.
    pub back_colour: String,
    pub depth: u32,
    /// The tags opening each event's Text.
    pub main: String,
    /// The tags of the event's copy one layer below it, where Litefin paints two looks: the light
    /// half of Raised and Depressed, the blurred halo of Uniform + borders.
    pub under: Option<String>,
}

/// ASS alpha counts transparency: 00 opaque, FF clear.
fn ass_alpha(percent: u8) -> u8 {
    ((u32::from(100 - percent.min(100)) * 255 + 50) / 100) as u8
}

/// The opacity `copies` overlapping shadows of `percent` each add up to: Litefin's Uniform paints
/// eight 1 px copies and Raised and Depressed three a side, libass one.
fn stacked(percent: u8, copies: u32) -> u8 {
    let clear = 1.0 - f64::from(percent.min(100)) / 100.0;
    ((1.0 - (0..copies).fold(1.0, |left, _| left * clear)) * 100.0).round() as u8
}

/// `0xRRGGBB` as an override colour, `&HBBGGRR&`.
fn tag_colour(rgb: u32) -> String {
    format!("&H{:02X}{:02X}{:02X}&", rgb & 0xFF, (rgb >> 8) & 0xFF, (rgb >> 16) & 0xFF)
}

/// `0xRRGGBB` at `alpha` as a style colour, `&HAABBGGRR`.
fn style_colour(alpha: u8, rgb: u32) -> String {
    format!("&H{alpha:02X}{:02X}{:02X}{:02X}", rgb & 0xFF, (rgb >> 8) & 0xFF, (rgb >> 16) & 0xFF)
}

impl ShadowLook {
    /// The look of `style`'s shadow; `None` for None and Border, which the header alone draws, and
    /// under a Background Color box, which stays the edge.
    pub(crate) fn of(style: &TextStyle) -> Option<Self> {
        if style.background.is_some() {
            return None;
        }
        let (kind, rgb, opacity) = style.shadow?;
        let blur = format!("{{\\blur{BLUR}}}");
        Some(match (kind, style.border) {
            // the border stays sharp in the style; its halo is the blurred copy beneath
            (TextShadow::Uniform, Some((width, _, _))) => Self {
                outline: f64::from(width),
                outline_colour: String::new(),
                back_colour: "&HFF000000".into(),
                depth: 0,
                main: String::new(),
                under: Some(format!("{{\\blur{BLUR}\\bord{}\\3c{}\\3a&H{:02X}&\\1a&HFF&}}", u32::from(width) + 1,
                    tag_colour(rgb), ass_alpha(stacked(opacity, 8)))),
            },
            // libass blurs the outline and leaves the fill sharp: a 1 px blurred edge is the halo
            (TextShadow::Uniform, None) => Self {
                outline: 1.0,
                outline_colour: style_colour(ass_alpha(stacked(opacity, 8)), rgb),
                back_colour: "&HFF000000".into(),
                depth: 0,
                main: blur,
                under: None,
            },
            (TextShadow::Drop, _) => Self {
                outline: 0.5,
                outline_colour: style_colour(ass_alpha(opacity), rgb),
                back_colour: "&HFF000000".into(),
                depth: 0,
                main: blur,
                under: None,
            },
            // An invisible 1 px edge takes the blur, so the fill stays sharp and the shadow, copied
            // from the blurred edge, is soft: the dark copy is the event's own shadow, the light
            // copy a shadow of the layer beneath, whose fill is clear.
            (TextShadow::Raised | TextShadow::Depressed, _) => {
                let (dark, light) = if kind == TextShadow::Raised { (1, -1) } else { (-1, 1) };
                let a = ass_alpha(stacked(opacity, 3));
                Self {
                    outline: 1.0,
                    outline_colour: "&HFF000000".into(),
                    back_colour: style_colour(a, rgb),
                    depth: 1,
                    main: if dark == 1 { blur } else { format!("{{\\blur{BLUR}\\xshad{dark}\\yshad{dark}}}") },
                    under: Some(format!("{{\\blur{BLUR}\\1a&HFF&\\xshad{light}\\yshad{light}\\4c&HFFFFFF&\\4a&H{a:02X}&}}")),
                }
            }
        })
    }
}

/// The Matroska packet of a text-origin event (`ReadOrder,Layer,Style,...,Text`) as `look` draws
/// it: the event with its tags (on layer 1 over an under-layer), and the under-layer's own packet.
/// `with_under: false` leaves the under-layer out (a renderer that would pass its bounds).
pub(crate) fn decorate_packet(payload: &[u8], look: &ShadowLook, with_under: bool) -> (Vec<u8>, Option<Vec<u8>>) {
    let Ok(text) = std::str::from_utf8(payload) else { return (payload.to_vec(), None) };
    let fields: Vec<&str> = text.splitn(9, ',').collect();
    let [order, layer, middle @ .., body] = fields.as_slice() else { return (payload.to_vec(), None) };
    if fields.len() != 9 {
        return (payload.to_vec(), None);
    }
    let middle = middle.join(",");
    let under = look.under.as_ref().filter(|_| with_under).and_then(|tags| {
        let order = order.trim().parse::<u64>().ok()? + UNDER_READ_ORDER;
        Some(format!("{order},0,{middle},{tags}{body}").into_bytes())
    });
    let layer = if under.is_some() { "1" } else { layer };
    (format!("{order},{layer},{middle},{}{body}", look.main).into_bytes(), under)
}

/// A text-origin script (a converted sidecar) as `look` draws it: every `Dialogue:` with its tags,
/// on layer 1 over its under-layer copy when the look has one and libass's bounds allow it.
/// `None` when nothing could change (not UTF-8, or past the script bound).
pub(crate) fn decorate_script(script: &[u8], look: &ShadowLook) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(script).ok()?;
    let lines = text.lines().filter(|l| l.starts_with("Dialogue:")).count();
    let tags = look.main.len() + look.under.as_ref().map_or(0, String::len);
    let with_under = look.under.is_some() && lines * 2 <= MAX_EVENTS && script.len() * 2 + lines * tags < MAX_SCRIPT_BYTES;
    let mut out = String::with_capacity(script.len() * if with_under { 2 } else { 1 } + lines * tags);
    for line in text.split_inclusive('\n') {
        let fields: Vec<&str> = line.strip_prefix("Dialogue:").map(|l| l.splitn(10, ',').collect()).unwrap_or_default();
        let [layer, middle @ .., body] = fields.as_slice() else {
            out.push_str(line);
            continue;
        };
        if fields.len() != 10 {
            out.push_str(line);
            continue;
        }
        let middle = middle.join(",");
        if let Some(under) = look.under.as_ref().filter(|_| with_under) {
            out.push_str(&format!("Dialogue: 0,{middle},{under}{body}"));
            if !body.ends_with('\n') {
                out.push('\n');
            }
        }
        let layer = if with_under { "1" } else { layer.trim() };
        out.push_str(&format!("Dialogue: {layer},{middle},{}{body}", look.main));
    }
    (out.len() < MAX_SCRIPT_BYTES).then(|| out.into_bytes())
}
