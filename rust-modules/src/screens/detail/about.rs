//! The Detail page's rich-metadata table and the overview's Show more pill (Litefin's
//! `.details-rich-meta`, `docs/litefin-look.md` 5).
//!
//! Two stops. The Show more pill under the hero's overview ([`CARD_ELEM`]) opens the About panel
//! with the whole record; it is there only when the overview was clamped, or always with Always
//! Show Detailed View Button (`detail_layout::HeroChain::more`). The table directly below the split ([`LANGUAGES_ELEM`]) holds Genres,
//! Directors and Writers as chips plus the Audio and Subtitles languages, and opens the Track
//! information panel, so it is a stop only while the item has its own file to inspect. The
//! focused table takes Litefin's accent outline and accent-dark fill (on a light canvas the
//! accent's light wash, `theme::details_lf::table_focus`).

use std::ffi::CString;

use crate::catalog::session::RichMetadata;
use crate::metadata::Detail;
use crate::ui::widgets::LfPlate;
use crate::ui::{theme, Painter, Rect};
use nj_machine::machine::{GroupId, Measure};

pub(crate) const ABOUT_ELEM_RANGE_START: u32 = 1664;
pub(crate) const ABOUT_ELEM_RANGE_END: u32 = 1728;
pub(crate) const ABOUT_GROUP: GroupId = GroupId(5);
/// The Show more pill.
pub(crate) const CARD_ELEM: u32 = ABOUT_ELEM_RANGE_START;
/// The rich-metadata table.
pub(crate) const LANGUAGES_ELEM: u32 = ABOUT_ELEM_RANGE_START + 1;

/// The table's box: margin 10 above, padding 20 at the sides, its rows 6 above and below the
/// chips with a 1px divider between, the label column 120 wide, the chips 4 apart (5).
const MARGIN_TOP: f32 = 10.0;
const PAD_X: f32 = 20.0;
const ROW_PAD: f32 = 6.0;
const LABEL_W: f32 = 120.0;
const CHIP_GAP: f32 = 4.0;
const LABEL_SZ: i32 = theme::size::lf::S19;
/// The focused table's outline (5: "its outline turns accent").
const FOCUS_RING_W: f32 = 2.0;
/// The air under the table before the rows (5: margin 50 below).
pub(crate) const GAP_BELOW: f32 = 50.0;

fn row_h() -> f32 {
    LfPlate::Chip { focused: false }.h() + 2.0 * ROW_PAD
}

fn table_x() -> f32 {
    crate::ui::detail_layout::split_x()
}
fn table_w() -> f32 {
    crate::ui::detail_layout::INFO_R - table_x()
}

pub(crate) fn locate(key: u32, tracks_available: bool) -> Option<usize> {
    match key {
        CARD_ELEM => Some(0),
        LANGUAGES_ELEM if tracks_available => Some(1),
        _ => None,
    }
}

/// One row of the table: its app-owned label and the server's chips.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MetaRow {
    pub(crate) label: &'static str,
    pub(crate) chips: Vec<String>,
}

/// The rows `d` fills: genres, directors, writers and studios as Litefin's Rich Metadata Display
/// `style` keeps them (`genres-studios-writers` by default; JellyRust has no Tags row for `all` to
/// add), then the audio and subtitle languages, each language once, whatever the style: they are
/// the Track information stop's, not Litefin's metadata. A row with nothing in it is not drawn.
pub(crate) fn rows_of(d: &Detail, style: RichMetadata) -> Vec<MetaRow> {
    use nj_platform::i18n::msg;
    fn langs(streams: &[crate::metadata::Stream]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for s in streams {
            let name = if s.lang.is_empty() { msg::browse_detail_unknown() } else { s.lang.as_str() };
            if !out.iter().any(|l| l == name) {
                out.push(name.to_string());
            }
        }
        out
    }
    let writers = d.crew.iter().filter(|c| c.role.contains("Writer")).map(|c| c.tag.clone()).collect();
    let kept = |on: bool, chips: Vec<String>| if on { chips } else { Vec::new() };
    [
        MetaRow { label: msg::details_genres(), chips: kept(style.genres(), d.genres.clone()) },
        MetaRow { label: msg::details_directors(), chips: kept(style.crew(), d.directors.clone()) },
        MetaRow { label: msg::details_writers(), chips: kept(style.crew(), writers) },
        MetaRow { label: msg::details_studios(), chips: kept(style.studios(), d.studios.clone()) },
        MetaRow { label: msg::details_audio(), chips: langs(&d.audio) },
        MetaRow { label: msg::details_subtitles(), chips: langs(&d.subs) },
    ]
    .into_iter()
    .filter(|r| !r.chips.is_empty())
    .collect()
}

/// The table's settled height in the flow, its top margin included; 0 without a row. `extra` is the
/// rows that follow the item's own (the Seerr streaming services, `super::seerr`).
pub(crate) fn block_h(d: &Detail, style: RichMetadata, extra: usize) -> f32 {
    let n = rows_of(d, style).len() + extra;
    if n == 0 { 0.0 } else { MARGIN_TOP + n as f32 * row_h() }
}

/// The table's rows, rebuilt once per item and on a same-identity landing ([`Rows::invalidate`]).
pub(crate) struct Rows {
    dirty: bool,
    identity: Option<(crate::catalog::ServerId, String)>,
    rows: Vec<MetaRow>,
    /// Rows after the item's own: its streaming services from Seerr.
    extra: Vec<MetaRow>,
}

impl Rows {
    pub(crate) fn new() -> Self {
        Self { dirty: true, identity: None, rows: Vec::new(), extra: Vec::new() }
    }

    /// The rows that follow the item's own; a change rebuilds the table.
    pub(crate) fn set_extra(&mut self, extra: Vec<MetaRow>) {
        if extra != self.extra {
            self.extra = extra;
            self.dirty = true;
        }
    }

    pub(crate) fn extra_len(&self) -> usize {
        self.extra.len()
    }

    pub(crate) fn update(&mut self, d: &Detail, style: RichMetadata) {
        if !self.dirty && self.identity.as_ref().is_some_and(|(sid, rk)| *sid == d.sid && rk == &d.rk) {
            return;
        }
        self.dirty = false;
        self.identity = Some((d.sid, d.rk.clone()));
        self.rows = rows_of(d, style);
        self.rows.extend(self.extra.iter().cloned());
    }

    pub(crate) fn invalidate(&mut self) {
        self.dirty = true;
    }

    /// The table's frame below a section top `top` (its margin is above it).
    pub(crate) fn languages_rect(&self, top: f32) -> Rect {
        Rect::new(table_x(), top + MARGIN_TOP, table_w(), self.rows.len() as f32 * row_h())
    }

    /// Draw the table at section top `top`; `focus` is its focus progress (0 idle, 1 focused).
    pub(crate) fn draw(&self, p: Painter, top: f32, focus: f32, measure: &dyn Measure) {
        if self.rows.is_empty() {
            return;
        }
        let frame = self.languages_rect(top);
        if focus > 0.01 {
            let rad = theme::radius::base();
            let panel = theme::details_lf::table_focus();
            p.rrect(frame, rad, rad, theme::with_a(panel, panel[3] * focus));
            p.rring(frame, rad, FOCUS_RING_W, theme::with_a(theme::focus_ring(), focus));
        }
        let rh = row_h();
        let right = frame.x + frame.w - PAD_X;
        for (i, row) in self.rows.iter().enumerate() {
            let y = frame.y + i as f32 * rh;
            if i > 0 {
                let rule = theme::details_lf::divider();
                p.rect(Rect::new(frame.x + PAD_X, y, frame.w - 2.0 * PAD_X, 1.0), 0.0, rule, rule, 0.0);
            }
            let cy = y + rh * 0.5;
            if let Ok(c) = CString::new(row.label) {
                let ty = nj_gfx::text::text_vcenter_y(LABEL_SZ, 0, cy);
                p.text(c.as_ptr(), frame.x + PAD_X, ty, LABEL_SZ, theme::text_secondary(), 0, 0);
            }
            // display-look slice: the label column grows with the Text scale
            let mut x = frame.x + PAD_X + theme::grown(LABEL_W, LABEL_SZ);
            for chip in &row.chips {
                let plate = LfPlate::Chip { focused: false };
                if x + plate.w(chip, measure) > right {
                    break;
                }
                x += plate.draw(p, x, cy, chip, measure) + CHIP_GAP;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn movie() -> Detail {
        Detail {
            rk: "m".into(),
            genres: vec!["Drama".into(), "Sci-Fi".into()],
            directors: vec!["Ian Hubert".into()],
            crew: vec![crate::metadata::Cast {
                tag: "Ian Hubert".into(),
                role: "Writer".into(),
                thumb: String::new(),
                id: 0,
                tag_key: String::new(),
            }],
            audio: vec![
                crate::metadata::Stream { lang: "English".into(), ..Default::default() },
                crate::metadata::Stream { lang: "English".into(), ..Default::default() },
            ],
            studios: vec!["Blender Studio".into()],
            ..Default::default()
        }
    }

    #[test]
    fn only_the_pill_and_an_inspectable_table_are_focusable() {
        assert_eq!(locate(CARD_ELEM, false), Some(0));
        assert_eq!(locate(LANGUAGES_ELEM, false), None);
        assert_eq!(locate(LANGUAGES_ELEM, true), Some(1));
        assert_eq!(locate(ABOUT_ELEM_RANGE_START + 2, true), None);
    }

    /// The table lists what the item has, in order, each language once, and drops empty rows.
    #[test]
    fn the_table_rows_are_the_items_own_and_empty_rows_take_no_room() {
        use nj_platform::i18n::msg;
        let rows = rows_of(&movie(), RichMetadata::default());
        let labels: Vec<_> = rows.iter().map(|r| r.label).collect();
        assert_eq!(labels, [msg::details_genres(), msg::details_directors(), msg::details_writers(), msg::details_studios(), msg::details_audio()]);
        assert_eq!(rows[3].chips, ["Blender Studio"]);
        assert_eq!(rows[4].chips, ["English"]);
        assert_eq!(block_h(&movie(), RichMetadata::default(), 0), MARGIN_TOP + 5.0 * row_h());
        assert_eq!(block_h(&Detail::default(), RichMetadata::default(), 0), 0.0);
        assert_eq!(block_h(&Detail::default(), RichMetadata::default(), 2), MARGIN_TOP + 2.0 * row_h(), "Seerr's rows alone");
    }

    /// A same-identity landing that changes what the item says reaches the table once invalidated.
    #[test]
    fn a_same_identity_landing_rebuilds_the_rows_once_invalidated() {
        let mut rows = Rows::new();
        let mut d = movie();
        rows.update(&d, RichMetadata::default());
        d.genres = vec!["Action".into()];
        rows.update(&d, RichMetadata::default());
        assert_eq!(rows.rows[0].chips, ["Drama", "Sci-Fi"], "same identity, not invalidated");
        rows.invalidate();
        rows.update(&d, RichMetadata::default());
        assert_eq!(rows.rows[0].chips, ["Action"]);
    }

    /// theme-light slice: **the focused table reads on a light canvas.** Recorded at full focus under
    /// Frost, Paper and Light Classic, its panel is the accent's light wash
    /// (`theme::details_lf::table_focus`) and every label and chip drawn on it holds 4.5:1 there;
    /// under Black it is still the accent-dark panel.
    #[test]
    fn the_focused_table_reads_on_a_light_canvas() {
        use crate::ui::draw_census::{capture_prims, capture_runs, contrast, declares};
        use crate::ui::theme::Mode;
        let measure = crate::ui::fixture::FixtureMeasure;
        let mut rows = Rows::new();
        rows.update(&movie(), RichMetadata::default());
        let record = || {
            let mut runs = Vec::new();
            let prims = capture_prims(|| runs = capture_runs(|| rows.draw(Painter::recording(), 0.0, 1.0, &measure)));
            (prims, runs)
        };
        assert!(declares(&record().0, theme::brand_panel()), "Black: the accent-dark panel");
        for mode in [Mode::Frost, Mode::Paper, Mode::ClassicLight] {
            let _worn = theme::wear_mode_for_test(theme::DEFAULT_ACCENT, true, mode, false, false);
            let (prims, runs) = record();
            let panel = theme::details_lf::table_focus();
            assert!(declares(&prims, panel) && !declares(&prims, theme::brand_panel()), "{mode:?}: the light wash");
            let ground = theme::mix(theme::surface_app(), panel, panel[3]);
            assert!(runs.iter().any(|r| r.text == "Drama"), "{mode:?}: the chips are drawn");
            for r in &runs {
                let c = contrast(r.ink, ground);
                assert!(c >= 4.5, "{mode:?}: {:?} inked {:?} reads {c:.2}:1 on the focused table", r.text, r.ink);
            }
        }
    }

    /// Every row label is app text and fits its 120px column in every shipped language, at the
    /// device's own advances.
    #[test]
    fn every_row_label_fits_its_column_in_every_language() {
        use nj_platform::i18n::msg;
        let measure = nj_base::fontcov::advances::ShippedMeasure;
        for lang in nj_platform::i18n::SHIPPED {
            let _locale = nj_platform::i18n::language_on_this_thread_for_test(lang);
            for label in [
                msg::details_genres(),
                msg::details_directors(),
                msg::details_writers(),
                msg::details_studios(),
                msg::details_audio(),
                msg::details_subtitles(),
                msg::details_watch_stream(),
                msg::details_watch_buy(),
            ] {
                let w = measure.width_str(label, LABEL_SZ, false);
                assert!(w <= LABEL_W, "{lang:?}: '{label}' is {w}px in a {LABEL_W}px column");
            }
        }
    }
}
