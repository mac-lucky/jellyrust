//! Litefin's ASS style overrides (Settings > Subtitles, `docs/litefin-settings.md` 8): an
//! authored ASS/SSA script's `Style:` lines rewritten before libass reads them, plus the line
//! spacing the renderer is opened with. Pure text work, no libass: `ass::Native::open` applies it
//! to the header or script it loads, so a change applies from the next renderer, the next playback.
//!
//! Like Litefin's own preprocessing, only the styles are rewritten; an event's inline override
//! (`\fn`, `\fs`, `\bord`, `\shad`) still wins over them.

use crate::catalog::session::UiPrefs;
use crate::player::text_ass::number;

/// What the overrides change, in the units the script is rewritten in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Overrides {
    /// Every style's face becomes the bundled Inter (with its per-script Noto faces).
    pub font: bool,
    /// Multiplies every style's `Fontsize`.
    pub scale: f64,
    /// Lifts every bottom-aligned style, in pixels of the 1080-line screen.
    pub lift_px: f64,
    /// Replaces every style's `Outline` and `Shadow`, in script pixels.
    pub outline: Option<f64>,
    pub shadow: Option<f64>,
    /// Adds to every style's `Spacing`, in pixels of the 1920-wide screen.
    pub spacing_px: f64,
    /// libass line spacing, output pixels.
    pub line_px: f64,
}

impl Overrides {
    /// The overrides `prefs` asks for; `None` while their master switch is off.
    pub(crate) fn of(prefs: &UiPrefs) -> Option<Self> {
        if !prefs.ass_overrides {
            return None;
        }
        let outline_shadow = prefs.ass_override_outline_shadow;
        Some(Self {
            font: prefs.ass_override_fonts,
            scale: f64::from(prefs.ass_font_scale.0) / 10.0,
            lift_px: f64::from(prefs.ass_bottom_offset.0),
            outline: outline_shadow.then(|| f64::from(prefs.ass_outline.0) / 10.0),
            shadow: outline_shadow.then(|| f64::from(prefs.ass_shadow.0) / 10.0),
            spacing_px: f64::from(prefs.ass_letter_spacing.0),
            line_px: f64::from(prefs.ass_line_height.0),
        })
    }

    pub(crate) fn current() -> Option<Self> {
        Self::of(&crate::catalog::session::peek().ui_prefs)
    }
}

/// `script` (an embedded track's header or a whole sidecar) with its styles rewritten; `None`
/// when nothing changes or it is not UTF-8, so the authored bytes load as they are.
pub(crate) fn restyle(script: &[u8], o: &Overrides) -> Option<Vec<u8>> {
    let text = std::str::from_utf8(script).ok()?;
    let (res_x, res_y) = play_res(text);
    let mut out = String::with_capacity(text.len() + 256);
    let mut in_styles = false;
    let mut format: Vec<String> = Vec::new();
    let mut changed = false;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        let end = &line[body.len()..];
        let trimmed = body.trim_start();
        if trimmed.starts_with('[') {
            in_styles = trimmed.to_ascii_lowercase().contains("styles]");
        } else if in_styles {
            if let Some(rest) = trimmed.strip_prefix("Format:") {
                format = rest.split(',').map(|f| f.trim().to_ascii_lowercase()).collect();
            } else if let Some(rest) = trimmed.strip_prefix("Style:") {
                if let Some(styled) = style_line(rest, &format, o, res_x, res_y) {
                    changed |= styled != rest.trim_start();
                    out.push_str("Style: ");
                    out.push_str(&styled);
                    out.push_str(end);
                    continue;
                }
            }
        }
        out.push_str(line);
    }
    changed.then(|| out.into_bytes())
}

/// The script's `PlayResX`/`PlayResY`, with libass's defaults for an absent one
/// (`ass_lazy_track_init`: 384x288, 1280 with 1024, else the other scaled 4:3 in whole pixels).
fn play_res(text: &str) -> (f64, f64) {
    let field = |key: &str| text.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(key).then(|| v.trim().parse::<f64>().ok()).flatten().filter(|v| *v > 0.0)
    });
    match (field("PlayResX"), field("PlayResY")) {
        (Some(x), Some(y)) => (x, y),
        (Some(x), None) if x == 1280.0 => (x, 1024.0),
        (Some(x), None) => (x, ((x - 1.0) - ((x - 1.0) / 4.0).floor()).max(1.0)),
        (None, Some(y)) if y == 1024.0 => (1280.0, y),
        (None, Some(y)) => (y + (y / 3.0).floor(), y),
        (None, None) => (384.0, 288.0),
    }
}

/// One `Style:` line's fields (after the colon), rewritten; `None` when it does not match the
/// section's `Format:`.
fn style_line(rest: &str, format: &[String], o: &Overrides, res_x: f64, res_y: f64) -> Option<String> {
    let mut fields: Vec<String> = rest.trim_start().split(',').map(str::to_string).collect();
    if format.is_empty() || fields.len() != format.len() {
        return None;
    }
    let at = |name: &str| format.iter().position(|f| f == name);
    let num = |fields: &[String], i: usize| fields[i].trim().parse::<f64>().ok();
    if let (true, Some(i)) = (o.font, at("fontname")) {
        fields[i] = crate::player::text_ass::STYLE_FONT.to_string();
    }
    if let Some(i) = at("fontsize") {
        if let Some(size) = num(&fields, i) {
            fields[i] = number(size * o.scale);
        }
    }
    for (name, value) in [("outline", o.outline), ("shadow", o.shadow)] {
        if let (Some(i), Some(v)) = (at(name), value) {
            fields[i] = number(v);
        }
    }
    if let Some(i) = at("spacing") {
        if let Some(spacing) = num(&fields, i) {
            fields[i] = number(spacing + o.spacing_px * res_x / 1920.0);
        }
    }
    // Bottom alignment is 1-3 in both the numpad (V4+) and the legacy SSA numbering.
    let bottom = at("alignment").and_then(|i| fields[i].trim().parse::<u8>().ok()).is_some_and(|a| (1..=3).contains(&a));
    if let (true, Some(i)) = (bottom, at("marginv")) {
        if let Some(margin) = num(&fields, i) {
            fields[i] = number((margin + o.lift_px * res_y / 1080.0).max(0.0).round());
        }
    }
    Some(fields.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "[Script Info]\r\nScriptType: v4.00+\r\nPlayResX: 640\r\nPlayResY: 360\r\n\r\n[V4+ Styles]\r\n\
        Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, \
        Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, \
        MarginV, Encoding\r\n\
        Style: Default,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,1,2,10,10,10,1\r\n\
        Style: Sign,Comic Sans,30,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,1,0,1,3,0,8,10,10,20,1\r\n\
        \r\n[Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\n\
        Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Style: not a style\r\n";

    fn styles(bytes: &[u8]) -> Vec<Vec<String>> {
        String::from_utf8(bytes.to_vec()).unwrap().lines().filter_map(|l| l.strip_prefix("Style: "))
            .map(|l| l.split(',').map(str::to_string).collect()).collect()
    }

    fn prefs() -> UiPrefs {
        UiPrefs { ass_overrides: true, ..UiPrefs::default() }
    }

    #[test]
    fn the_overrides_wait_for_their_master_switch_and_default_to_no_change() {
        assert_eq!(Overrides::of(&UiPrefs { ass_override_fonts: true, ..UiPrefs::default() }), None);
        let o = Overrides::of(&prefs()).unwrap();
        assert_eq!((o.font, o.scale, o.lift_px, o.outline, o.shadow, o.spacing_px, o.line_px),
            (false, 1.0, 0.0, None, None, 0.0, 0.0));
        assert_eq!(restyle(SCRIPT.as_bytes(), &o), None, "the defaults load the authored bytes");
    }

    /// Each value lands in its own field, scaled from the screen to the script's PlayRes; an event
    /// that happens to read like a style line, and the line endings, are left alone.
    #[test]
    fn each_override_rewrites_its_style_field() {
        let mut p = prefs();
        p.ass_override_fonts = true;
        p.ass_font_scale = crate::catalog::session::AssFontScale(15);
        p.ass_bottom_offset = crate::catalog::session::AssBottomOffset(150);
        p.ass_override_outline_shadow = true;
        p.ass_outline = crate::catalog::session::AssThickness(25);
        p.ass_shadow = crate::catalog::session::AssThickness(0);
        p.ass_letter_spacing = crate::catalog::session::AssLetterSpacing(6);
        let out = restyle(SCRIPT.as_bytes(), &Overrides::of(&p).unwrap()).unwrap();
        let s = styles(&out);
        assert_eq!((s[0][1].as_str(), s[0][2].as_str()), ("Inter", "30"), "font, 20 x 1.5");
        assert_eq!((s[1][1].as_str(), s[1][2].as_str()), ("Inter", "45"));
        assert_eq!((s[0][16].as_str(), s[0][17].as_str()), ("2.5", "0"), "outline and shadow replaced");
        assert_eq!(s[0][13], "2", "6 px of 1920 is 2 of 640");
        assert_eq!(s[1][13], "3", "added to the authored spacing");
        assert_eq!(s[0][21], "60", "a bottom style rises 150 px of 1080, 50 of 360");
        assert_eq!(s[1][21], "20", "a top sign keeps its margin");
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains(",,Style: not a style\r\n") && text.matches("\r\n").count() == SCRIPT.matches("\r\n").count());
    }

    #[test]
    fn outline_and_shadow_follow_their_own_switch() {
        let mut p = prefs();
        p.ass_outline = crate::catalog::session::AssThickness(40);
        let o = Overrides::of(&p).unwrap();
        assert_eq!((o.outline, o.shadow), (None, None), "the authored outline stays");
        p.ass_override_outline_shadow = true;
        let o = Overrides::of(&p).unwrap();
        assert_eq!((o.outline, o.shadow), (Some(4.0), Some(1.0)));
        p.ass_line_height = crate::catalog::session::AssLineHeight(-15);
        assert_eq!(Overrides::of(&p).unwrap().line_px, -15.0, "the renderer's line spacing");
    }

    #[test]
    fn a_script_without_play_res_or_a_matching_format_is_read_as_libass_would() {
        assert_eq!(play_res("[Script Info]\n"), (384.0, 288.0));
        assert_eq!(play_res("PlayResX: 1280\n"), (1280.0, 1024.0), "libass's one SXGA special case");
        assert_eq!(play_res("PlayResY: 1024\n"), (1280.0, 1024.0));
        assert_eq!(play_res("PlayResX: 640\n"), (640.0, 480.0));
        assert_eq!(play_res("PlayResY: 720\n"), (960.0, 720.0));
        let bad = SCRIPT.replace(",1,2,1,2,10,10,10,1\r\n", ",1,2\r\n");
        let mut p = prefs();
        p.ass_font_scale = crate::catalog::session::AssFontScale(20);
        let out = styles(&restyle(bad.as_bytes(), &Overrides::of(&p).unwrap()).unwrap());
        assert_eq!(out[0][2], "20", "a short style line is left as authored");
        assert_eq!(out[1][2], "60");
        assert_eq!(restyle(&[0xff, 0xfe, 0x00], &Overrides::of(&p).unwrap()), None, "not UTF-8: as authored");
    }
}
