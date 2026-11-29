//! Shared caption geometry for synthesized ASS and the HUD's subtitle notices.
//! Values preserve the existing size/position ladder on the 1920x1080 UI canvas.
use crate::catalog::session::{SubtitlePosition, SubtitleSize};

pub(crate) const SCR_W: f32 = nj_base::surface::LOGICAL_W;
pub(crate) const SCR_H: f32 = nj_base::surface::LOGICAL_H;
pub(crate) const CAPTION_FACE: f32 = 36.0;
pub(crate) const CAPTION_LINE_PITCH: f32 = 48.0;
const CAPTION_WRAP_W: f32 = 760.0;
const CAPTION_MAX_W: f32 = SCR_W * 0.75;
pub(crate) const SUB_BASE_Y: f32 = SCR_H - 100.0;
pub(crate) const SUB_CEIL_Y: f32 = SCR_H - 300.0;
pub(crate) const HUD_LIFT: f32 = SUB_BASE_Y - SUB_CEIL_Y;
pub(crate) const TOP_MARGIN_V: f32 = 100.0;
// libass measures Inter Bold through its OS/2 win metrics (2929 / 2048),
// while the old caption face used em pixels. Keep that conversion explicit.
const INTER_BOLD_WIN_EM: f64 = 2929.0 / 2048.0;

pub(crate) fn size_scale(size: SubtitleSize) -> f32 {
    match size {
        SubtitleSize::Small => 0.78,
        SubtitleSize::Medium => 1.0,
        SubtitleSize::Large => 1.25,
        SubtitleSize::ExtraLarge => 1.5,
    }
}
pub(crate) fn position_lift(position: SubtitlePosition) -> f32 {
    match position {
        SubtitlePosition::Low => 0.0,
        SubtitlePosition::Middle => 160.0,
        SubtitlePosition::High => 320.0,
    }
}
pub(crate) fn side_margin(scale: f32) -> u32 {
    ((SCR_W - (CAPTION_WRAP_W * scale).min(CAPTION_MAX_W)) / 2.0).round() as u32
}
pub(crate) fn bottom_margin_v(position: SubtitlePosition) -> u32 {
    (97.0 + position_lift(position)).round() as u32
}
pub(crate) fn font_size(scale: f32) -> f64 {
    CAPTION_FACE as f64 * scale as f64 * INTER_BOLD_WIN_EM
}
pub(crate) fn line_spacing(scale: f32) -> f64 {
    CAPTION_LINE_PITCH as f64 * scale as f64 - font_size(scale)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TextStyle {
    pub size: SubtitleSize,
    pub position: SubtitlePosition,
    // subtitles-osd slice: Litefin's caption settings over the two picks above
    /// Custom Size: the face as this percent of the screen height; 0 leaves `size` in charge.
    pub custom_vh: u8,
    /// Absolute Position: the bottom line's foot this percent of the screen above its bottom edge;
    /// `None` leaves `position` in charge.
    pub custom_pos: Option<u8>,
    /// Text opacity, percent.
    pub text_opacity: u8,
    /// playback-tech slice: the text's own colour, `0xRRGGBB` (the style's PrimaryColour): white,
    /// or HDR Text Color over an HDR picture ([`TextStyle::at_hdr`]).
    pub text_rgb: u32,
    /// The box behind the text, `0xRRGGBB`, and its opacity in percent; `None` for no box.
    pub background: Option<u32>,
    pub background_opacity: u8,
    // osd-look slice: Font Weight and Shadow Style's border
    pub bold: bool,
    /// The edge around the text: its width in script pixels, its colour `0xRRGGBB` and its opacity
    /// in percent; `None` for none.
    pub border: Option<(u8, u32, u8)>,
    // ---- subtitle-features slice
    /// Litefin's blurred or two-tone shadow (Shadow Style), its colour `0xRRGGBB` and Shadow
    /// Opacity in percent; `None` for the two edges every build before it drew.
    pub shadow: Option<(TextShadow, u32, u8)>,
    /// The face against the size pick's, in percent: Secondary Text Size.
    pub scale_pct: u8,
}

/// subtitle-features slice: the shadows of Shadow Style past None and Border.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextShadow {
    /// Uniform (and the shadow of Uniform + borders): eight 1 px copies, blurred.
    Uniform,
    /// Drop shadow: one copy under the text, blurred.
    Drop,
    /// Raised: a light copy up-left, a dark one down-right, both blurred.
    Raised,
    /// Depressed: Raised's two copies swapped.
    Depressed,
}
impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: SubtitleSize::Medium,
            position: SubtitlePosition::Low,
            custom_vh: 0,
            custom_pos: None,
            text_opacity: 100,
            text_rgb: 0xFF_FF_FF,
            background: None,
            background_opacity: 100,
            bold: true,
            border: Some((2, 0x00_00_00, 85)),
            shadow: None,
            scale_pct: 100,
        }
    }
}
impl TextStyle {
    pub(crate) fn current() -> Self {
        let prefs = &crate::catalog::session::peek().ui_prefs;
        Self::of(crate::route::subtitle_size(), crate::route::subtitle_position(), prefs).at_hdr(super::picture_hdr(), prefs)
    }
    /// playback-tech slice: the style over an HDR picture when `hdr`: HDR Text Color and HDR Text
    /// Opacity in place of white and the SDR opacity (Litefin's `getTextStyles(isHdr)`), on the
    /// text alone: the box, edge and shadow keep their own colours. A change of picture restyles
    /// the track, as any style change does (`sidecar::restyle_if_needed`, `ass_source::text`).
    pub(crate) fn at_hdr(self, hdr: bool, prefs: &crate::catalog::session::UiPrefs) -> Self {
        let text_rgb = if hdr { prefs.subtitle_text_color_hdr.rgb() } else { self.text_rgb };
        Self { text_opacity: prefs.subtitle_text_opacity_at(hdr), text_rgb, ..self }
    }
    /// The style for the two picks and the local subtitle settings in `prefs`.
    pub(crate) fn of(size: SubtitleSize, position: SubtitlePosition, prefs: &crate::catalog::session::UiPrefs) -> Self {
        use crate::catalog::session::SubtitleEdge as E;
        let shadow = match prefs.subtitle_edge {
            E::Uniform | E::UniformBorder => Some(TextShadow::Uniform),
            E::DropShadow => Some(TextShadow::Drop),
            E::Raised => Some(TextShadow::Raised),
            E::Depressed => Some(TextShadow::Depressed),
            E::None | E::Border => None,
        };
        Self {
            size,
            position,
            custom_vh: prefs.subtitle_custom_size.0,
            custom_pos: prefs.subtitle_custom_position.0,
            text_opacity: prefs.subtitle_text_opacity.0,
            text_rgb: 0xFF_FF_FF,
            background: prefs.subtitle_background.rgb(),
            background_opacity: prefs.subtitle_background_opacity.0,
            bold: prefs.subtitle_weight == crate::catalog::session::SubtitleWeight::Bold,
            border: matches!(prefs.subtitle_edge, E::Border | E::UniformBorder)
                .then(|| (prefs.subtitle_border_width.0, prefs.subtitle_shadow_color.rgb(), prefs.subtitle_border_opacity.0)),
            shadow: shadow.map(|kind| (kind, prefs.subtitle_shadow_color.rgb(), prefs.subtitle_shadow_opacity.0)),
            scale_pct: 100,
        }
    }
    /// subtitle-features slice: the secondary track's style, the caption's look at Secondary Text
    /// Size and Secondary Subtitle Position (Litefin's `getSecondaryTextStyles`: every look of the
    /// caption but its size and place). Its cues all take the bottom styles (`sidecar`).
    pub(crate) fn secondary() -> Self {
        let prefs = &crate::catalog::session::peek().ui_prefs;
        Self::secondary_of(prefs).at_hdr(super::picture_hdr(), prefs)
    }
    pub(crate) fn secondary_of(prefs: &crate::catalog::session::UiPrefs) -> Self {
        Self {
            custom_vh: 0,
            custom_pos: Some(prefs.secondary_subtitle_position.0),
            scale_pct: prefs.secondary_subtitle_size.percent(),
            ..Self::of(SubtitleSize::Medium, SubtitlePosition::Low, prefs)
        }
    }
    pub(crate) fn scale(&self) -> f32 {
        let base = match self.custom_vh {
            0 => size_scale(self.size),
            vh => f32::from(vh) * SCR_H / 100.0 / CAPTION_FACE,
        };
        base * f32::from(self.scale_pct) / 100.0
    }
    /// The bottom styles' `MarginV`: the distance from the screen's bottom edge to the text's foot.
    pub(crate) fn bottom_margin_v(&self) -> u32 {
        match self.custom_pos {
            None => bottom_margin_v(self.position),
            Some(pct) => (f32::from(pct.min(100)) * SCR_H / 100.0).round() as u32,
        }
    }
    pub(crate) fn bottom_anchor_y(&self) -> f32 {
        SCR_H - self.bottom_margin_v() as f32
    }
}

#[cfg(test)]
mod playback_tech_tests {
    use super::*;
    use crate::catalog::session::{Percent, UiPrefs};

    /// playback-tech slice: HDR Text Color and HDR Text Opacity replace white and the SDR opacity
    /// only over an HDR picture, and change nothing else about the style (a change restyles the
    /// track, as any style change does).
    #[test]
    fn hdr_text_color_and_opacity_apply_only_over_an_hdr_picture() {
        use crate::catalog::session::ui_prefs::HdrTextColor;
        let prefs = UiPrefs { subtitle_text_opacity: Percent(90), subtitle_text_opacity_hdr: Some(Percent(35)),
            subtitle_text_color_hdr: HdrTextColor::Yellow, ..UiPrefs::default() };
        let sdr = TextStyle::of(SubtitleSize::Medium, SubtitlePosition::Low, &prefs);
        assert_eq!(sdr.at_hdr(false, &prefs), sdr);
        let hdr = sdr.at_hdr(true, &prefs);
        assert_eq!((hdr.text_opacity, hdr.text_rgb), (35, 0xFF_FF_00));
        assert_eq!(TextStyle { text_opacity: 90, text_rgb: 0xFF_FF_FF, ..hdr }, sdr, "only the text's colour and opacity move");
        let secondary = TextStyle::secondary_of(&prefs).at_hdr(true, &prefs);
        assert_eq!((secondary.text_opacity, secondary.text_rgb), (35, 0xFF_FF_00),
            "the secondary subtitle too (Litefin's getSecondaryTextStyles(isHdr))");
        let d = UiPrefs::default();
        let at_default = TextStyle::of(SubtitleSize::Medium, SubtitlePosition::Low, &d);
        assert_eq!(at_default.at_hdr(true, &d), at_default, "white, and the SDR opacity until HDR Text Opacity is picked");
    }
}
