//! controls-debug slice: **Device Specifications** (Litefin's About > Device Specifications), a page
//! of the Settings stack reached from About: what this television says it is and what it plays, as
//! read-only rows. The values are the boot probes' cached answers (`tv::device`, `devcaps`, the
//! surface's panel query), so the page reads nothing on open. On the simulator they are what the
//! host reports: no webOS identity, the host's own system and the size its window draws at.
use std::borrow::Cow;

use crate::ui::form::{Form, FormId, FormSection, FormTable, RowKey, RowKind};
use crate::ui::frame::Budget;
use crate::ui::route_screen::RouteLayout;
use crate::ui::screen::{DrawFrame, Enter, FocusSource, FocusTarget, HitSource, RenderStrategy, Screen, ScreenEvent};
use crate::ui::table::Row;
use crate::ui::table_screen::{Header, TableScreen};
use crate::ui::Rect;
use nj_machine::machine::{Canon, Cx, Delivery, Effects, EntryId, FocusKey, Fx, GroupId, Handled, InstanceId, LogicalState,
    Machine, MachineId};
use nj_platform::i18n::msg;
use super::family::{form_focus, InnerHost, SettingsCategory, SettingsPage};
use super::registry::BAND;

/// The page's heartbeat word.
pub(crate) const NAME: &str = "device-info";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum RowId { Model, Webos, Platform, Panel, Hdr, Video, Audio, Table }

impl FormId for RowId {
    fn key(&self) -> RowKey {
        RowKey(*self as u32)
    }
}

/// What the page shows, read once when it opens. Empty text is a fact nobody reported.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Facts {
    pub(crate) model: String,
    pub(crate) webos: String,
    pub(crate) platform: String,
    pub(crate) panel: Option<(i32, i32)>,
    pub(crate) hdr10: Option<bool>,
    pub(crate) dolby_vision: Option<bool>,
    pub(crate) video: String,
    pub(crate) audio: String,
    /// The codec rows came from the television's own table rather than the assumed profile.
    pub(crate) measured: bool,
}

impl Facts {
    /// The boot probes' cached answers; on the simulator, the host's.
    pub(crate) fn now() -> Facts {
        use nj_platform::devcaps::{dv::DvCapability, hdr::HdrCapability};
        let hw = nj_platform::tv::device::device();
        let info = nj_platform::tv::device::info();
        let webos = match (info.name.as_str(), info.release.as_str()) {
            (_, "") => String::new(),
            ("", release) => format!("webOS {release}"),
            (name, release) => format!("{name} {release}"),
        };
        let webos = if info.codename.is_empty() || webos.is_empty() { webos } else { format!("{webos} \u{b7} {}", info.codename) };
        let platform = if cfg!(feature = "hostsim") {
            format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
        } else {
            [hw.board.as_str(), hw.hw_revision.as_str()].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
        };
        // on a host, the size its window draws the canvas at
        let host = || { let (_, _, w, h) = nj_base::surface::viewport(); (w, h) };
        let panel = nj_base::surface::panel().or_else(|| cfg!(feature = "hostsim").then(host));
        let caps = nj_platform::devcaps::caps();
        Facts {
            model: hw.model.clone(),
            webos,
            platform,
            panel,
            hdr10: match nj_platform::devcaps::hdr::capability() {
                HdrCapability::Supported => Some(true),
                HdrCapability::Unsupported => Some(false),
                HdrCapability::Unknown => None,
            },
            dolby_vision: match nj_platform::devcaps::dv::capability() {
                DvCapability::Supported => Some(true),
                DvCapability::Unsupported => Some(false),
                DvCapability::Unknown => None,
            },
            video: video_line(caps),
            audio: caps.audio.split(',').filter(|c| !c.is_empty()).map(str::to_ascii_uppercase).collect::<Vec<_>>().join(" \u{b7} "),
            measured: nj_platform::devcaps::measured(),
        }
    }
}

/// The video decoders the route planner direct-plays to: H.264 always, HEVC and its raster bound,
/// VP9 and AV1 where the table lists them.
pub(crate) fn video_line(c: &nj_platform::devcaps::Caps) -> String {
    let mut parts = vec!["H.264".to_string()];
    if c.hevc {
        parts.push(format!("HEVC {}x{}", c.hevc_max.0, c.hevc_max.1));
    }
    if c.vp9 {
        parts.push("VP9".into());
    }
    if c.av1 {
        parts.push("AV1".into());
    }
    parts.join(" \u{b7} ")
}

/// `w`x`h` and its tier, as Litefin writes the resolution.
fn panel_line((w, h): (i32, i32)) -> String {
    let tier = if w >= 7680 { "8K" } else if w >= 3840 { "UHD" } else if w >= 1920 { "FHD" } else { "HD" };
    format!("{w}x{h} \u{b7} {tier}")
}

/// The HDR formats the panel reports, SDR only when it reports neither, unknown when it said nothing.
fn hdr_line(f: &Facts) -> Option<String> {
    let formats: Vec<&str> = [(f.hdr10, "HDR10"), (f.dolby_vision, "Dolby Vision")].into_iter()
        .filter_map(|(on, name)| on.filter(|on| *on).map(|_| name)).collect();
    match (formats.is_empty(), f.hdr10.is_none() && f.dolby_vision.is_none()) {
        (false, _) => Some(formats.join(", ")),
        (true, true) => None,
        (true, false) => Some(msg::settings_controls_debug_device_sdr().to_string()),
    }
}

/// The page's rows from plain facts: each label is the app's, each value the device's (exempt from
/// the fit rule, as server text is), except the app's own words for an unknown or a table source.
fn device_form(f: &Facts) -> Form<RowId, (), SettingsPage> {
    let unknown = || msg::settings_controls_debug_device_unknown().to_string();
    let reported = |label: &str, value: Option<String>| match value.filter(|v| !v.is_empty()) {
        Some(v) => Row::new(label).value(v).server_value(),
        None => Row::new(label).value(unknown()),
    };
    let table = if f.measured { msg::settings_controls_debug_device_table() } else { msg::settings_controls_debug_device_assumed() };
    let rows = [
        (RowId::Model, reported(msg::settings_controls_debug_device_model(), Some(f.model.clone()))),
        (RowId::Webos, reported(msg::settings_controls_debug_device_webos(), Some(f.webos.clone()))),
        (RowId::Platform, reported(msg::settings_controls_debug_device_platform(), Some(f.platform.clone()))),
        (RowId::Panel, reported(msg::settings_controls_debug_device_panel(), f.panel.map(panel_line))),
        (RowId::Hdr, reported(msg::settings_controls_debug_device_hdr(), hdr_line(f))),
        (RowId::Video, reported(msg::settings_controls_debug_device_video(), Some(f.video.clone()))),
        (RowId::Audio, reported(msg::settings_controls_debug_device_audio(), Some(f.audio.clone()))),
        (RowId::Table, Row::new(msg::settings_controls_debug_device_source()).value(table)),
    ];
    let section = rows.into_iter().fold(FormSection::new(""), |s, (id, row)| s.item(id, RowKind::Button, (), row));
    Form::new().section(section)
}

struct State {
    sel: RowKey,
}

impl LogicalState for State {
    fn write(&self, w: &mut Canon) {
        w.u32(self.sel.0);
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("device-info sel={}", self.sel.0));
    }
}

pub(crate) struct DeviceInfoPage {
    entry: EntryId,
    form: FormTable<RowId, (), SettingsPage>,
    state: State,
}

impl DeviceInfoPage {
    pub(crate) fn new(entry: EntryId) -> Self {
        Self::with(entry, &Facts::now())
    }

    fn with(entry: EntryId, facts: &Facts) -> Self {
        let mut form = FormTable::new(BAND);
        super::family::style_page_table(&mut form.table);
        form.set(device_form(facts), None);
        form.table.list_focused = true;
        Self { entry, form, state: State { sel: RowId::Model.key() } }
    }

    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(Header::new(RouteLayout::panel(), Some(SettingsCategory::About.title()),
            msg::settings_controls_debug_device_title(), msg::settings_controls_debug_device_copy()), &self.form.table, GroupId(0),
            self.entry).keyed(&self.form)
    }
}

impl Machine<InnerHost> for DeviceInfoPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, _cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match ev {
            ScreenEvent::Mount => {
                fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Screen(ScreenEvent::Enter(Enter::Fresh {
                    focus: FocusTarget::Elem(FocusKey { entry: self.entry, elem: self.state.sel.0 }),
                }))));
                Handled::Yes
            }
            ScreenEvent::Tick(t) => {
                self.form.table.update(t.dt(), RouteLayout::panel().sectioned_table().h);
                Handled::Yes
            }
            ScreenEvent::FocusMoved { to, .. } => {
                form_focus(&mut self.form, to.elem);
                if let Some(key) = self.form.key_at(self.form.table.sel.max(0) as usize) { self.state.sel = key; }
                Handled::Yes
            }
            // read-only: OK on a row does nothing
            ScreenEvent::Activate(_) => Handled::Yes,
            _ => Handled::No,
        }
    }
}

crate::focusable_via_view!(DeviceInfoPage, InnerHost, view);

impl Screen<InnerHost> for DeviceInfoPage {
    fn name(&self) -> &'static str { NAME }
    fn state(&self) -> &dyn LogicalState { &self.state }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> { Some(Cow::Borrowed(SettingsCategory::About.title())) }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        crate::ui::screen::Part::<InnerHost>::draw(&mut self.view(), f, Rect::FULL);
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nj_platform::i18n::{language_on_this_thread_for_test, SHIPPED};

    fn tv() -> Facts {
        Facts { model: "OLED55C16LA".into(), webos: "webOS TV 6.5.3 \u{b7} kisscurl".into(), platform: "O20N".into(),
            panel: Some((3840, 2160)), hdr10: Some(true), dolby_vision: Some(true), video: "H.264 \u{b7} HEVC 4096x2176 \u{b7} VP9".into(),
            audio: "AAC \u{b7} AC3 \u{b7} EAC3".into(), measured: true }
    }

    fn shown(f: &Facts) -> Vec<(String, String)> {
        let _lang = language_on_this_thread_for_test(nj_platform::i18n::Preference::En);
        let page = DeviceInfoPage::with(EntryId(0), f);
        page.form.table.sections.iter().flat_map(|s| s.rows.iter())
            .map(|r| (r.label.clone(), r.value.clone().unwrap_or_default())).collect()
    }

    /// Every row a television reports, in Litefin's order, and the app's words where it reports
    /// nothing (the simulator: no model, no webOS, no HDR answer, the assumed codec profile).
    #[test]
    fn the_rows_read_what_the_set_reports_and_unknown_where_it_says_nothing() {
        let rows = shown(&tv());
        assert_eq!(rows, [("Model", "OLED55C16LA"), ("webOS", "webOS TV 6.5.3 \u{b7} kisscurl"), ("Platform", "O20N"),
            ("Panel", "3840x2160 \u{b7} UHD"), ("HDR", "HDR10, Dolby Vision"), ("Video", "H.264 \u{b7} HEVC 4096x2176 \u{b7} VP9"),
            ("Audio", "AAC \u{b7} AC3 \u{b7} EAC3"), ("Codec table", "This TV's table")]
            .map(|(a, b)| (a.to_string(), b.to_string())));
        let host = Facts { panel: Some((1920, 1080)), video: "H.264".into(), ..Default::default() };
        let rows = shown(&host);
        let value = |label: &str| rows.iter().find(|(l, _)| l == label).unwrap().1.clone();
        assert_eq!((value("Model"), value("webOS"), value("HDR")), ("Unknown".into(), "Unknown".into(), "Unknown".into()));
        assert_eq!(value("Panel"), "1920x1080 \u{b7} FHD");
        assert_eq!(value("Codec table"), "Assumed profile");
        let sdr = Facts { hdr10: Some(false), dolby_vision: Some(false), ..tv() };
        assert_eq!(shown(&sdr)[4].1, "SDR only");
    }

    #[test]
    fn the_video_line_names_what_the_planner_direct_plays() {
        let mut c = nj_platform::devcaps::Caps { hevc: false, vp9: false, av1: false, ..Default::default() };
        assert_eq!(video_line(&c), "H.264");
        c.hevc = true;
        c.hevc_max = (3840, 2160);
        c.av1 = true;
        assert_eq!(video_line(&c), "H.264 \u{b7} HEVC 3840x2160 \u{b7} AV1");
    }

    /// The page's app-owned text fits in every shipped language, for a set that reports everything
    /// and for one that reports nothing.
    #[test]
    fn every_row_fits_in_every_language() {
        let mut out = Vec::new();
        for language in SHIPPED {
            let _lang = language_on_this_thread_for_test(language);
            for (what, facts) in [("tv", tv()), ("host", Facts::default())] {
                let page = DeviceInfoPage::with(EntryId(0), &facts);
                out.extend(page.form.table.app_fit_failures(RouteLayout::panel().sectioned_table().w,
                    &format!("{} {what}", language.tag())));
            }
        }
        crate::ui::table::assert_no_fit_failures(&out);
    }
}
