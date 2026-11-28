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
    /// The box behind the text, `0xRRGGBB`, and its opacity in percent; `None` for no box.
    pub background: Option<u32>,
    pub background_opacity: u8,
    // osd-look slice: Font Weight and Shadow Style's border
    pub bold: bool,
    /// The edge around the text: its width in script pixels, its colour `0xRRGGBB` and its opacity
    /// in percent; `None` for none.
    pub border: Option<(u8, u32, u8)>,
}
impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: SubtitleSize::Medium,
            position: SubtitlePosition::Low,
            custom_vh: 0,
            custom_pos: None,
            text_opacity: 100,
            background: None,
            background_opacity: 100,
            bold: true,
            border: Some((2, 0x00_00_00, 85)),
        }
    }
}
impl TextStyle {
    pub(crate) fn current() -> Self {
        Self::of(crate::route::subtitle_size(), crate::route::subtitle_position(), &crate::catalog::session::peek().ui_prefs)
    }
    /// The style for the two picks and the local subtitle settings in `prefs`.
    pub(crate) fn of(size: SubtitleSize, position: SubtitlePosition, prefs: &crate::catalog::session::UiPrefs) -> Self {
        Self {
            size,
            position,
            custom_vh: prefs.subtitle_custom_size.0,
            custom_pos: prefs.subtitle_custom_position.0,
            text_opacity: prefs.subtitle_text_opacity.0,
            background: prefs.subtitle_background.rgb(),
            background_opacity: prefs.subtitle_background_opacity.0,
            bold: prefs.subtitle_weight == crate::catalog::session::SubtitleWeight::Bold,
            border: (prefs.subtitle_edge == crate::catalog::session::SubtitleEdge::Border)
                .then(|| (prefs.subtitle_border_width.0, prefs.subtitle_shadow_color.rgb(), prefs.subtitle_border_opacity.0)),
        }
    }
    pub(crate) fn scale(&self) -> f32 {
        match self.custom_vh {
            0 => size_scale(self.size),
            vh => f32::from(vh) * SCR_H / 100.0 / CAPTION_FACE,
        }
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
