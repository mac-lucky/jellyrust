//! Player-owned ASS texture cache. Native parsing/rasterization is the worker's job;
//! the frame thread submits its clock and uploads only a changed completed image.
//! Authored placement is retained even while the transport HUD is visible.
use crate::player::{ass, ass_source, sidecar, text_ass, text_style};
use crate::ui::{
    consts::{SCR_H, SCR_W},
    Painter, Rect,
};
use std::sync::Arc;

#[derive(Default)]
pub(crate) struct AssSubtitles {
    frame: Option<Arc<ass::Frame>>,
    source: u64,
    clock: ass_source::Clock,
    textures: Vec<CachedTexture>,
    uploaded: u64,
    spans: Vec<(i32,i32)>,
    dys: Vec<f32>,
    viewport: crate::player::video_geometry::Viewport,
    // ---- subtitle-features slice
    /// Which renderer this cache draws: the subtitle's, or the secondary subtitle's.
    slot: ass::Slot,
    /// Where the last draw put each region, for the secondary subtitle to keep clear of.
    drawn: Vec<Rect>,
}

/// subtitle-features slice: the secondary subtitle's cache, the same machinery over its own
/// renderer (`ass::Slot::Secondary`) and its own sidecar.
pub(crate) struct SecondarySubtitles(pub(crate) AssSubtitles);

impl Default for SecondarySubtitles {
    fn default() -> Self {
        Self(AssSubtitles { slot: ass::Slot::Secondary, ..AssSubtitles::default() })
    }
}

impl AssSubtitles {
    pub(crate) fn update(&mut self, ps: &crate::route::PlaybackSession, now: u32) {
        let secondary = self.slot == ass::Slot::Secondary;
        // the secondary subtitle is a sidecar of its own, drawn whatever the route does with the first
        let renderable = secondary || crate::route::client_renders_subtitle(ps);
        if renderable && crate::player::loading(ps) {
            if self.source != 0 {
                ass::suspend_in(self.slot);
            }
            self.source = 0;
            self.frame = None;
            return;
        }
        let source = if !renderable {
            None
        } else if secondary {
            sidecar::secondary_source()
        } else {
            sidecar::ass_source(false)
                .or_else(|| ass_source::selected(crate::player::desired_sub_idx()))
        };
        let Some(source) = source else {
            // A preceding busy interval may already have cleared self.source while keeping
            // native resources. A real Off/no-source transition must release those too.
            ass::clear_in(self.slot);
            self.source = 0;
            self.frame = None;
            return;
        };
        if self.source != source.id {
            self.source = source.id;
            self.clock = ass_source::Clock::default();
            self.frame = None;
        }
        let clock = self.clock.sample(
            crate::player::playpos_ns(),
            now,
            crate::player::is_playing(ps),
        );
        let clock = slot_clock(self.slot, clock);
        let (coded_w, coded_h, viewport) = if matches!(source.origin, ass::Origin::Text(_)) {
            (SCR_W as i32, SCR_H as i32, crate::player::video_geometry::Viewport {
                x:0, y:0, width:SCR_W as i32, height:SCR_H as i32,
            })
        } else {
            let (w,h) = crate::player::video_raster();
            (w,h,crate::player::video_viewport(SCR_W as i32, SCR_H as i32))
        };
        if self.viewport != viewport {
            self.viewport = viewport;
            self.frame = None;
        }
        if let Some(frame) =
            ass::request_in(self.slot, source, clock, viewport.width, viewport.height, coded_w, coded_h)
        {
            self.frame = Some(frame);
        }
    }

    pub(crate) fn fingerprint(&self) -> u64 {
        self.frame.as_ref().map_or(0, |f| f.serial)
    }

    pub(crate) fn draw(&mut self, lift: bool) {
        self.draw_clear_of(lift, &[], true);
    }

    /// subtitle-features slice: where the last draw put each region.
    pub(crate) fn drawn(&self) -> &[Rect] {
        &self.drawn
    }

    /// [`Self::draw`], the regions then moved clear of `avoid` (the subtitle's own, for the
    /// secondary): up when `up`, else down.
    pub(crate) fn draw_clear_of(&mut self, lift: bool, avoid: &[Rect], up: bool) {
        self.drawn.clear();
        let Some(frame) = &self.frame else {
            if self.source == 0 {
                clear_textures(&mut self.textures);
                self.uploaded = 0;
            }
            return;
        };
        if self.uploaded != frame.serial {
            // Reserve all unchanged regions first. A changing region must not steal
            // a texture that a later static sign still needs in this same frame.
            let matches = retained_regions(&self.textures, &frame.rects);
            let mut old: Vec<_> = std::mem::take(&mut self.textures)
                .into_iter()
                .map(Some)
                .collect();
            let mut next: Vec<_> = matches
                .into_iter()
                .map(|index| index.and_then(|i| old[i].take()))
                .collect();
            for (slot, rect) in next.iter_mut().zip(&frame.rects) {
                if slot.is_none() {
                    let previous = old.iter_mut().find_map(Option::take);
                    let id = nj_base::diag::spans::span("assup", || nj_gfx::gfx::upload_rgba(
                        previous.as_ref().map_or(0, |t| t.id),
                        rect.width,
                        rect.height,
                        rect.rgba.as_ptr(),
                    ));
                    if id != 0 {
                        crate::player::ass_perf::note_upload(rect.rgba.len());
                    }
                    *slot = Some(CachedTexture {
                        id,
                        width: rect.width,
                        height: rect.height,
                        pixels: rect.rgba.clone(),
                    });
                }
            }
            for unused in old.into_iter().flatten() {
                nj_gfx::gfx::delete_tex(unused.id);
            }
            self.textures = next.into_iter().flatten().collect();
            self.uploaded = frame.serial;
        }
        self.spans.clear();
        self.spans.extend(frame.rects.iter().map(|r| (r.y,r.height)));
        lift_dys(frame.origin, lift, &self.spans, frame.aligns, &mut self.dys);
        let (vx, vy) = (self.viewport.x as f32, self.viewport.y as f32);
        self.drawn.extend(frame.rects.iter().zip(&self.dys)
            .map(|(r, dy)| Rect::new(vx + r.x as f32, vy + r.y as f32 + dy, r.width as f32, r.height as f32)));
        let clear = clear_of(&self.drawn, avoid, up);
        let ink = crate::appkit::player_hud::subtitle_ink();
        for (texture, rect) in self.textures.iter().zip(self.drawn.iter_mut()) {
            rect.y += clear;
            Painter::root().tex(texture.id, *rect, 0.0, ink);
        }
    }

    pub(crate) fn error(&self) -> Option<&'static str> {
        self.frame.as_ref().and_then(|f| f.error).map(crate::player::ass::Fault::message)
    }

    pub(crate) fn release(&mut self) {
        clear_textures(&mut self.textures);
        self.uploaded = 0;
        self.frame = None;
        self.source = 0;
        self.drawn.clear();
        ass::clear_in(self.slot);
    }

    pub(crate) fn render_report(&self) -> crate::ui::frame::RenderReport {
        crate::ui::frame::RenderReport {
            textures: self.textures.iter().filter(|t| t.id != 0).count() as u32,
            bytes: self.textures.iter().map(|t| t.pixels.len()).sum(),
        }
    }
}

fn lift_dys(
    origin: ass::Origin,
    lift: bool,
    regions: &[(i32, i32)],
    aligns: text_ass::AlignSet,
    dys: &mut Vec<f32>,
) {
    dys.clear();
    dys.resize(regions.len(), 0.0);
    let ass::Origin::Text(style) = origin else { return };
    if !lift || !aligns.bottom {
        return;
    }
    let pitch = text_style::CAPTION_LINE_PITCH * style.scale();
    // `dys` doubles as the "moves" mark (-1) until the lift is known.
    if aligns.middle || aligns.top {
        let band = style.bottom_anchor_y() - pitch / 2.0;
        let mut merged = false;
        for (dy, &(y, h)) in dys.iter_mut().zip(regions) {
            if (y + h) as f32 >= band {
                *dy = -1.0;
                merged |= (y as f32) < text_style::SCR_H / 2.0;
            }
        }
        if merged {
            dys.fill(0.0);
            return;
        }
        // A block whose lines are separate regions rises as one: a region sitting right above
        // the moving group (a gap under half a pitch) joins it, up to a fixed point.
        while let Some(top) = moving_top(regions, dys) {
            let mut grew = false;
            for (dy, &(y, h)) in dys.iter_mut().zip(regions) {
                if *dy == 0.0 && y < top && ((y + h) as f32) >= top as f32 - pitch / 2.0 {
                    *dy = -1.0;
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
    } else {
        dys.fill(-1.0);
    }
    let Some(top) = moving_top(regions, dys) else { return };
    // osd-features slice: the ceiling drops with the bottom area under OSD Buttons Location Below
    let lift = (text_style::HUD_LIFT - crate::appkit::player_hud::below_shift()).min(top.max(0) as f32);
    for dy in dys.iter_mut().filter(|d| **d != 0.0) {
        *dy = -lift;
    }
}

/// subtitle-features slice: the subtitle clock `slot`'s renderer is asked at. The viewer's Timing
/// offset is the subtitle's; the secondary subtitle plays at offset 0, as Litefin's does (its
/// secondary offset is never set).
fn slot_clock(slot: ass::Slot, clock: i64) -> i64 {
    match slot {
        ass::Slot::Primary => clock.saturating_sub(crate::player::subtitle_offset_ms()),
        ass::Slot::Secondary => clock,
    }
}

/// subtitle-features slice: how far `regions` move so that none overlaps `avoid` (Litefin keeps
/// its two subtitles apart): above the highest region they meet when `up`, else below the lowest,
/// `CLEAR_GAP` apart, again until nothing overlaps (at most once per region of `avoid`).
pub(super) fn clear_of(regions: &[Rect], avoid: &[Rect], up: bool) -> f32 {
    /// The gap between the two subtitles once moved apart: Litefin's 6 px between stacked cues.
    const CLEAR_GAP: f32 = 6.0;
    let overlaps = |a: &Rect, b: &Rect, dy: f32| a.x < b.x + b.w && b.x < a.x + a.w && a.y + dy < b.y + b.h && b.y < a.y + dy + a.h;
    let top = regions.iter().map(|r| r.y).fold(f32::INFINITY, f32::min);
    let bottom = regions.iter().map(|r| r.y + r.h).fold(f32::NEG_INFINITY, f32::max);
    let mut dy = 0.0;
    for _ in 0..avoid.len() {
        let hit = avoid.iter().filter(|b| regions.iter().any(|a| overlaps(a, b, dy)));
        dy = if up {
            match hit.map(|b| b.y).reduce(f32::min) { Some(y) => dy.min(y - CLEAR_GAP - bottom), None => break }
        } else {
            match hit.map(|b| b.y + b.h).reduce(f32::max) { Some(y) => dy.max(y + CLEAR_GAP - top), None => break }
        };
    }
    dy
}

/// The top edge of the regions marked as moving (`dys` entry non-zero).
fn moving_top(regions: &[(i32, i32)], dys: &[f32]) -> Option<i32> {
    regions.iter().zip(dys).filter(|(_, &d)| d != 0.0).map(|(r, _)| r.0).min()
}


struct CachedTexture {
    id: u32,
    width: i32,
    height: i32,
    pixels: Arc<[u8]>,
}

fn clear_textures(textures: &mut Vec<CachedTexture>) {
    for texture in textures.drain(..) {
        nj_gfx::gfx::delete_tex(texture.id);
    }
}

/// The worker interns unchanged RGBA. Pixel identity can therefore retain an
/// upload even if a sign moved or libass reordered its disjoint output regions.
fn retained_regions(textures: &[CachedTexture], rects: &[ass::Rect]) -> Vec<Option<usize>> {
    let mut used = vec![false; textures.len()];
    rects
        .iter()
        .map(|rect| {
            let found = textures.iter().enumerate().position(|(i, texture)| {
                !used[i]
                    && texture.width == rect.width
                    && texture.height == rect.height
                    && Arc::ptr_eq(&texture.pixels, &rect.rgba)
            });
            if let Some(i) = found {
                used[i] = true;
            }
            found
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_lifts_bottom_text_without_moving_authored_or_top_cues() {
        let style=text_style::TextStyle::default();
        let mixed=text_ass::AlignSet {top:true,bottom:true,middle:false};
        let mut dys=Vec::new();
        let regions=[(100,40),(940,40)];
        lift_dys(ass::Origin::Text(style),true,&regions,mixed,&mut dys);
        assert_eq!(dys,[0.0,-200.0]);
        lift_dys(ass::Origin::Authored,true,&regions,mixed,&mut dys);
        assert_eq!(dys,[0.0,0.0]);
        lift_dys(ass::Origin::Text(style),true,&[(100,880)],mixed,&mut dys);
        assert_eq!(dys,[0.0],"a merged top/bottom region conservatively stays still");
        lift_dys(ass::Origin::Text(style),false,&regions,mixed,&mut dys);
        assert_eq!(dys,[0.0,0.0]);
    }

    /// subtitle-features slice: the secondary subtitle never overlaps the subtitle: a region it
    /// meets moves it above (in the bottom half) or below (in the top half) by Litefin's 6 px gap,
    /// again past each region it then meets; apart, it stays.
    #[test]
    fn the_secondary_clears_the_subtitle() {
        let r = |y: f32, h: f32| Rect::new(600.0, y, 700.0, h);
        let primary = [r(900.0, 60.0), r(840.0, 60.0)];
        assert_eq!(clear_of(&[r(1000.0, 50.0)], &primary, true), 0.0, "apart: no move");
        assert_eq!(clear_of(&[r(930.0, 50.0)], &primary, true), 840.0 - 6.0 - 980.0, "above the highest line it meets");
        assert_eq!(clear_of(&[r(800.0, 50.0)], &primary, false), 960.0 + 6.0 - 800.0, "below the lowest");
        assert_eq!(clear_of(&[r(930.0, 50.0)], &[], true), 0.0, "no subtitle: no move");
        let beside = [Rect::new(0.0, 900.0, 100.0, 60.0)];
        assert_eq!(clear_of(&[r(930.0, 50.0)], &beside, true), 0.0, "side by side is no overlap");
        let moved = 930.0 + clear_of(&[r(930.0, 50.0)], &primary, true);
        assert!(primary.iter().all(|p| moved + 50.0 <= p.y || moved >= p.y + p.h), "clear after the move");
    }

    /// subtitle-features slice: the Timing offset moves the subtitle alone; the secondary subtitle
    /// keeps the movie's clock.
    #[test]
    fn the_timing_offset_is_the_subtitles_alone() {
        let _g = nj_base::testlock::serial();
        let offset = crate::player::subtitle_offset_ms();
        crate::player::restore_subtitle_offset(2000);
        let (primary, secondary) = (slot_clock(ass::Slot::Primary, 10_000), slot_clock(ass::Slot::Secondary, 10_000));
        crate::player::restore_subtitle_offset(offset);
        assert_eq!((primary, secondary), (8000, 10_000));
    }

    #[test]
    fn moving_and_reordered_regions_retain_uploads_before_recycling_changed_ones() {
        let a: Arc<[u8]> = Arc::from([255, 0, 0, 255]);
        let b: Arc<[u8]> = Arc::from([0, 0, 255, 255]);
        let old = vec![
            CachedTexture {
                id: 11,
                width: 1,
                height: 1,
                pixels: a.clone(),
            },
            CachedTexture {
                id: 12,
                width: 1,
                height: 1,
                pixels: b.clone(),
            },
        ];
        let rect = |x, rgba| ass::Rect {
            x,
            y: 0,
            width: 1,
            height: 1,
            rgba,
        };
        let changed: Arc<[u8]> = Arc::from([0, 255, 0, 255]);
        let next = vec![rect(40, b), rect(90, changed), rect(120, a.clone())];
        assert_eq!(retained_regions(&old, &next), [Some(1), None, Some(0)]);
        assert_eq!(
            retained_regions(&old, &[rect(0, a.clone()), rect(20, a)]),
            [Some(0), None]
        );
        assert!(retained_regions(&old, &[]).is_empty());
    }
}
