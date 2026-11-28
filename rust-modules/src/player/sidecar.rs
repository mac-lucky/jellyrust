//! External subtitles are fetched once on a worker. ASS/SSA stays authored; SRT
//! and WebVTT are charset-decoded and converted to bounded ASS scripts, using the
//! same converter and native renderer as embedded text. The whole external file
//! survives backward seeks and Off/On, independently of the embedded packet window.
//!
//! File timestamps use the movie clock on direct and external transcode delivery.
//! The renderer applies the viewer's subtitle offset. A server burn suppresses both
//! native output and failure notices. Selection generations fence late downloads and
//! restyles; one latest-pick fetch worker and one restyle worker bound concurrent work.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[cfg(test)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cue {
    pub(crate) start_ns: i64,
    pub(crate) end_ns: i64,
    pub(crate) text: String,
}

/// Why nothing is being drawn for a selected sidecar — said ON SCREEN for a few seconds, in the
/// caption's own place, because a picked subtitle that silently shows nothing is
/// indistinguishable from a film with a quiet first minute.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Failure {
    Fetch,
    Empty,
}

impl Failure {
    fn message(self) -> &'static str {
        match self {
            Failure::Fetch => nj_platform::i18n::msg::widgets_sidecar_fetch_failed(),
            Failure::Empty => nj_platform::i18n::msg::widgets_sidecar_empty(),
        }
    }
}

/// Stream ids belong to a server; the codec controls how that server is asked for the file.
/// Keep all of that identity beside the cache so identical ids on two servers cannot alias.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Selection {
    server: crate::catalog::ServerId,
    stream_id: i64,
    key: String,
    codec: String,
}

enum Content {
    Ass { source: Arc<super::ass::Source>, font_generation: Option<u64>, text_header: Option<usize> },
}

struct State {
    want: Option<Selection>,
    generation: u64,
    pending: Option<(u64, Selection)>,
    running: bool,
    restyling: bool,
    /// The complete selected file, kept across Off→On so re-picking is instant.
    loaded: Option<(Selection, Content)>,
    failed: Option<(Selection, Failure, Instant)>,
}

impl State {
    const IDLE: State = State {
        want: None,
        generation: 0,
        pending: None,
        running: false,
        restyling: false,
        loaded: None,
        failed: None,
    };
}

static STATE: Mutex<State> = Mutex::new(State::IDLE);

/// How long a [`Failure`] stays on screen.
const FAILURE_SHOWN: Duration = Duration::from_secs(6);
/// A sanity bound on one file; a feature film's SRT is a couple of thousand cues.
#[cfg(test)]
const MAX_CUES: usize = 20_000;

fn state() -> std::sync::MutexGuard<'static, State> {
    lock(Slot::Primary)
}

// ---- subtitle-features slice: the secondary subtitle is a second sidecar of its own, in the
// renderer slot of the same name (Litefin's, always text, in its own size and place)
use super::ass::Slot;

static SECONDARY: Mutex<State> = Mutex::new(State::IDLE);

fn lock(slot: Slot) -> std::sync::MutexGuard<'static, State> {
    match slot { Slot::Primary => &STATE, Slot::Secondary => &SECONDARY }.lock().unwrap_or_else(|e| e.into_inner())
}

fn style(slot: Slot) -> super::text_style::TextStyle {
    match slot {
        Slot::Primary => super::text_style::TextStyle::current(),
        Slot::Secondary => super::text_style::TextStyle::secondary(),
    }
}

/// Select `stream_id` as the secondary subtitle, fetching `key` from `server` as SubRip text
/// whatever the track's format (the server extracts and converts it, as Litefin asks). MAIN THREAD.
pub(crate) fn select_secondary(server: crate::catalog::ServerId, stream_id: i64, key: String) {
    select_with_fetch(Slot::Secondary, server, stream_id, key, "srt".into(), |server, key, codec| {
        crate::catalog::client_for(server).and_then(|c| c.sidecar_subtitle(key, codec))
    });
}

/// Turn the secondary subtitle off. MAIN THREAD.
pub(crate) fn deselect_secondary() {
    deselect_in(Slot::Secondary);
}

/// The secondary subtitle's stream id, while one is selected.
pub(crate) fn secondary_stream() -> Option<i64> {
    lock(Slot::Secondary).want.as_ref().map(|w| w.stream_id)
}

/// The secondary subtitle's script, once its file has arrived.
pub(crate) fn secondary_source() -> Option<Arc<super::ass::Source>> {
    ass_source_in(Slot::Secondary, false)
}

#[cfg(test)]
fn select_secondary_with_fetch(stream_id: i64, fetch: impl Fn(crate::catalog::ServerId, &str, &str) -> Option<Vec<u8>> + Send + 'static) {
    select_with_fetch(Slot::Secondary, crate::catalog::ServerId::from_raw(0), stream_id, format!("/Videos/a/b/Subtitles/{stream_id}/0/Stream.srt"),
        "srt".into(), fetch);
}

/// Mark `stream_id` as the secondary subtitle without fetching anything, for tests of what reads
/// the pick (the track menu), which must leave no worker behind to take a later test's request.
#[cfg(test)]
pub(crate) fn select_secondary_without_fetch_for_test(stream_id: i64) {
    let mut st = lock(Slot::Secondary);
    st.generation = st.generation.wrapping_add(1);
    st.pending = None;
    st.want = Some(Selection { server: crate::catalog::ServerId::UNSET, stream_id, key: String::new(), codec: String::new() });
    st.failed = None;
}

/// The secondary subtitle's selected stream and the key it is fetched from.
#[cfg(test)]
pub(crate) fn secondary_want_for_test() -> Option<(i64, String)> {
    lock(Slot::Secondary).want.as_ref().map(|w| (w.stream_id, w.key.clone()))
}

/// Wait for the secondary subtitle's fetch worker to finish, failing the test if it does not.
#[cfg(test)]
pub(crate) fn finish_secondary_for_test() {
    let until = Instant::now() + Duration::from_secs(20);
    while lock(Slot::Secondary).running && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!lock(Slot::Secondary).running, "secondary sidecar worker finished");
}
// ---- end subtitle-features slice

/// Select the sidecar `stream_id`, fetching `key` from `server` unless that file is already
/// loaded. MAIN THREAD.
pub(crate) fn select(server: crate::catalog::ServerId, stream_id: i64, key: String, codec: String) {
    select_with_fetch(Slot::Primary, server, stream_id, key, codec, |server, key, codec| {
        crate::catalog::client_for(server).and_then(|c| c.sidecar_subtitle(key, codec))
    });
}

fn select_with_fetch(
    slot: Slot, server: crate::catalog::ServerId, stream_id: i64, key: String, codec: String,
    fetch: impl Fn(crate::catalog::ServerId, &str, &str) -> Option<Vec<u8>> + Send + 'static,
) {
    if stream_id <= 0 || key.is_empty() {
        deselect_in(slot);
        return;
    }
    let selection = Selection { server, stream_id, key, codec: codec.to_ascii_lowercase() };
    {
        let mut st = lock(slot);
        st.generation = st.generation.wrapping_add(1);
        st.want = Some(selection.clone());
        st.failed = None;
        st.pending = None;
        if matches!(&st.loaded, Some((source, _)) if *source == selection) {
            return;
        }
        st.loaded = None;
        st.pending = Some((st.generation, selection.clone()));
        if st.running { return; }
        st.running = true;
    }
    let spawned = nj_base::task::spawn_small("sidecar", move || loop {
        let (gen, selection) = {
            let mut st = lock(slot);
            let Some(request) = st.pending.take() else {
                st.running = false;
                return;
            };
            request
        };
        let stream_id = selection.stream_id;
        super::log(&format!("sidecar: fetching stream {stream_id}{}", if slot == Slot::Secondary { " (secondary)" } else { "" }));
        let body = fetch(selection.server, &selection.key, &selection.codec);
        let outcome = match body {
            None => Err(Failure::Fetch),
            Some(bytes) => decode(bytes, &selection.codec, slot),
        };
        let mut st = lock(slot);
        if st.generation != gen {
            continue; // check and publication share the selection/reset lock
        }
        match outcome {
            Ok(content) => {
                super::log(&format!("sidecar: stream {stream_id} ready, native text renderer"));
                st.loaded = Some((selection, content));
            }
            Err(why) => {
                super::log(&format!("sidecar: stream {stream_id} FAILED ({why:?})"));
                st.failed = Some((selection, why, Instant::now()));
            }
        }
        nj_machine::present::wake_from_worker();
    });
    if !spawned {
        let mut st = lock(slot);
        st.running = false;
        st.pending = None;
        st.failed = Some((selection, Failure::Fetch, Instant::now()));
    }
}

/// Stop drawing a sidecar (Off, or an embedded track was picked). The loaded file is KEPT, so
/// turning the same one back on is instant. MAIN THREAD.
pub(crate) fn deselect() {
    deselect_in(Slot::Primary);
}

fn deselect_in(slot: Slot) {
    let mut st = lock(slot);
    st.generation = st.generation.wrapping_add(1);
    st.pending = None;
    st.want = None;
    st.failed = None;
}

/// Is a sidecar the selected subtitle? True from the pick, before its file has arrived — the
/// question is which KIND of track the viewer chose (it decides the timing offset's range,
/// `player::subtitle_offset_range_ms`), not whether a cue is ready.
pub(crate) fn selected() -> bool {
    state().want.is_some()
}

/// Mark `stream_id` as the selected sidecar without fetching anything — for tests of what the
/// selection KIND decides (the timing offset's range), which never draw a cue.
#[cfg(test)]
pub(crate) fn select_without_fetch_for_test(stream_id: i64) {
    let mut st = state();
    st.generation = st.generation.wrapping_add(1);
    st.pending = None;
    st.want = Some(Selection {
        server: crate::catalog::ServerId::UNSET, stream_id, key: String::new(), codec: String::new(),
    });
    st.failed = None;
}

/// A new item is starting: nothing of the previous one's may survive, the secondary subtitle's
/// included. MAIN THREAD.
pub(crate) fn reset() {
    reset_in(Slot::Primary);
    reset_in(Slot::Secondary);
}

/// subtitle-features slice: [`reset`] of one slot; a retry of the same item resets the subtitle's
/// alone (`player::reset_subtitle_keeping_secondary`). MAIN THREAD.
pub(crate) fn reset_in(slot: Slot) {
    let mut st = lock(slot);
    st.generation = st.generation.wrapping_add(1);
    st.pending = None;
    st.want = None;
    st.loaded = None;
    st.failed = None;
}

/// **Honour a sidecar the SERVER already has selected for this part** — picked here in an earlier
/// session, or on another client. The embedded twin is `route::pick_dp_subtitle`, which
/// leaves an external selection off because nothing could render it; now something can.
/// Direct play only (the caller's gate): a conversion asks for that sidecar in its negotiation
/// and is pointed at the server's delivery instead (`route::adopt_subtitle_delivery`).
pub(crate) fn restore_server_selection(server: crate::catalog::ServerId, meta: crate::metadata::MetadataView<'_>) -> Option<i64> {
    let item = meta.playing()?;
    if let Some(s) = crate::metadata::server_selected_sidecar(item) {
        super::log(&format!("server-selected sidecar subtitle: sid={}", s.id));
        select(server, s.id, s.key.clone(), s.codec.clone());
        return Some(s.id);
    }
    None
}

/// A temporary failure notice if a sidecar is selected and the playing route has not burned
/// the selection into the picture (`suppressed`).
pub(crate) fn active(_now_ns: i64, suppressed: bool) -> Option<String> {
    // the conversion BURNS the selection; drawing it too would double the line
    if suppressed { None } else { failure_in(Slot::Primary) }
}

/// subtitle-features slice: the secondary subtitle's failure notice, which no route burns; it is
/// said in the secondary subtitle's own place (`player_hud::draw_secondary_message`).
pub(crate) fn secondary_failure() -> Option<String> {
    failure_in(Slot::Secondary)
}

fn failure_in(slot: Slot) -> Option<String> {
    let st = lock(slot);
    let want = st.want.as_ref()?;
    match &st.failed {
        Some((source, why, at)) if source == want && at.elapsed() < FAILURE_SHOWN => Some(why.message().to_string()),
        _ => None,
    }
}

/// The selected styled script, unless the playing route burned it (`suppressed`). It is the same
/// immutable source through seeks and Off→On; render requests carry the current clock, so no cue
/// is lost on a backward seek.
pub(crate) fn ass_source(suppressed: bool) -> Option<Arc<super::ass::Source>> {
    ass_source_in(Slot::Primary, suppressed)
}

fn ass_source_in(slot: Slot, suppressed: bool) -> Option<Arc<super::ass::Source>> {
    if suppressed { return None; }
    restyle_if_needed(slot);
    let mut st = lock(slot);
    let State { want, loaded, .. } = &mut *st;
    let want = want.as_ref()?;
    match loaded {
        Some((selection, Content::Ass { source, font_generation, .. })) if selection == want => {
            // The file can arrive before its movie's demuxer discovers attachments. Preserve
            // both buffers by Arc and revise only when that immutable font publication changes.
            // The font store never acquires the sidecar lock, so this short snapshot has one
            // lock order; no native work runs under either lock.
            let (generation, fonts) = super::ass_source::font_snapshot();
            if *font_generation != Some(generation) {
                let super::ass::Content::Script { bytes, .. } = &source.content else { return None; };
                *source = Arc::new(super::ass::Source {
                    id: source.id, revision: source.revision.wrapping_add(1), origin: source.origin,
                    content: super::ass::Content::Script { bytes: bytes.clone(), fonts },
                });
                *font_generation = Some(generation);
            }
            Some(source.clone())
        }
        _ => None,
    }
}

/// Joining a multi-megabyte sidecar is worker work. Keep the previous look until
/// publication; a generation and selection check fence Off, repicks and new items.
fn restyle_if_needed(slot: Slot) {
    let style = style(slot);
    let mut st = lock(slot);
    if st.restyling { return; }
    let Some((selection, Content::Ass {source, text_header: Some(header_len), ..})) = &st.loaded else { return };
    if st.want.as_ref() != Some(selection) || source.origin == super::ass::Origin::Text(style) { return; }
    let super::ass::Content::Script {bytes, ..} = &source.content else { return };
    let bytes = bytes.clone(); let old_header = *header_len;
    let selection = selection.clone(); let generation = st.generation;
    st.restyling = true;
    drop(st);
    if nj_base::task::spawn("subtitle restyle", move || {
        let mut next = super::text_ass::header(&style).into_bytes();
        let header_len = next.len();
        next.extend_from_slice(&bytes[old_header..]);
        let next: Arc<[u8]> = next.into();
        let mut st = lock(slot);
        st.restyling = false;
        if st.generation != generation || st.want.as_ref() != Some(&selection) { return; }
        let Some((loaded, Content::Ass {source, text_header, ..})) = &mut st.loaded else { return };
        if loaded != &selection { return; }
        let super::ass::Content::Script {fonts, ..} = &source.content else { return };
        *source = Arc::new(super::ass::Source {id:source.id, revision:source.revision.wrapping_add(1),
            origin:super::ass::Origin::Text(style), content:super::ass::Content::Script {bytes:next, fonts:fonts.clone()}});
        *text_header = Some(header_len);
        drop(st);
        nj_machine::present::wake_from_worker();
    }).is_none() { lock(slot).restyling = false; }
}

fn is_ass_script(text: &str) -> bool {
    text.lines().any(|line| line.trim().eq_ignore_ascii_case("[Events]"))
        && text.lines().any(|line| line.trim_start().get(..9)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("Dialogue:")))
}

fn decode(bytes: Vec<u8>, codec: &str, slot: Slot) -> Result<Content, Failure> {
    if bytes.len() > crate::catalog::SIDECAR_MAX_BYTES { return Err(Failure::Empty); }
    let text = super::sub_charset::subtitle_text_whole(&bytes, &super::sub_charset::TrackCharset::unknown());
    let session = crate::catalog::session::peek();
    let prefs = &session.ui_prefs;
    let ass = is_ass_script(&text);
    // subtitle-features slice: the secondary subtitle is always text, at the bottom of its place
    let secondary = slot == Slot::Secondary;
    let plain_ass = (prefs.disable_ass_styling || secondary) && ass;
    let rules = super::text_ass::CueRules { bottom: secondary, ..super::text_ass::CueRules::of(prefs) };
    if ass && !plain_ass {
        // Validate only the presence of events. libass owns the script grammar, including
        // style/format declarations, overlapping dialogue and vector drawing events.
        return Ok(Content::Ass {
            source: Arc::new(super::ass::Source {
                id: super::ass::next_source_id(), revision: 1, origin: super::ass::Origin::Authored,
                content: super::ass::Content::Script { bytes: text.as_bytes().into(), fonts: Arc::from([]) },
            }),
            font_generation: None, text_header: None,
        });
    }
    // A server conversion or error must not silently turn an ASS selection into plain text.
    if !plain_ass && (codec.eq_ignore_ascii_case("ass") || codec.eq_ignore_ascii_case("ssa")) {
        return Err(Failure::Empty);
    }
    let clean = if text.contains('\0') { std::borrow::Cow::Owned(text.replace('\0', "")) }
        else { std::borrow::Cow::Borrowed(text.as_ref()) };
    use super::text_ass::TextDialect;
    let dialect = if plain_ass {
        TextDialect::Ass
    } else if codec.eq_ignore_ascii_case("webvtt") || codec.eq_ignore_ascii_case("vtt")
        || clean.trim_start_matches('\u{feff}').starts_with("WEBVTT") {
        TextDialect::WebVtt
    } else { TextDialect::Srt };
    let mut converted = super::text_ass::script_from_text(&clean, dialect, rules);
    if converted.cues == 0 { return Err(Failure::Empty); }
    // Override Colors: every `{` of the events is an override block of their Text fields.
    if !prefs.subtitle_keep_colors {
        converted.events = super::text_ass::without_colors(&converted.events);
    }
    let style = style(slot);
    let header = super::text_ass::header(&style);
    let header_len = header.len();
    // Download buffers are no longer needed when allocating the final shared script.
    drop(clean); drop(text); drop(bytes);
    let mut script = header;
    script.push_str(&converted.events);
    Ok(Content::Ass {
        source: Arc::new(super::ass::Source { id: super::ass::next_source_id(), revision: 1,
            origin: super::ass::Origin::Text(style), content: super::ass::Content::Script {
                bytes: script.into_bytes().into(), fonts: Arc::from([]),
            }}),
        font_generation: None, text_header: Some(header_len),
    })
}

/// The newest-starting cue covering `now_ns` in a list sorted by start — the same "newest wins"
/// rule `active_subtitle` applies to the embedded store. Search the bounded whole-file store:
/// a long-running sign may outlive any number of shorter dialogue cues.
#[cfg(test)]
fn cue_at(cues: &[Cue], now_ns: i64) -> Option<&Cue> {
    let after = cues.partition_point(|c| c.start_ns <= now_ns);
    cues[..after]
        .iter()
        .rev()
        .find(|c| now_ns < c.end_ns)
}

// ---- parsing (pure) ---------------------------------------------------------------------------

/// Parse a whole subtitle file into sorted cues. SubRip and WebVTT share one reader (a timing
/// line containing `-->`, text until the next blank line; `,` or `.` before the milliseconds,
/// hours optional). ASS/SSA belongs to the native renderer and is never flattened here.
#[cfg(test)]
pub(crate) fn parse(bytes: &[u8]) -> Vec<Cue> {
    if bytes.len() > crate::catalog::SIDECAR_MAX_BYTES { return Vec::new(); }
    let text = super::sub_charset::subtitle_text_whole(bytes, &super::sub_charset::TrackCharset::unknown());
    let text = text.trim_start_matches('\u{feff}');
    if is_ass_script(text) { return Vec::new(); }
    let mut cues = parse_srt(text);
    cues.retain(|c| c.end_ns > c.start_ns && !c.text.is_empty());
    for cue in &mut cues {
        if let Some((end, _)) = cue.text.char_indices().nth(4096) {
            cue.text.truncate(end);
        }
    }
    cues.sort_by_key(|c| c.start_ns);
    cues.truncate(MAX_CUES);
    cues
}

#[cfg(test)]
fn parse_srt(text: &str) -> Vec<Cue> {
    fn flush(cur: &mut Option<(i64, i64, String)>, out: &mut Vec<Cue>) {
        if let Some((start_ns, end_ns, raw)) = cur.take() {
            out.push(Cue {
                start_ns,
                end_ns,
                text: super::sub_text(raw.as_bytes()),
            });
        }
    }
    let mut out = Vec::new();
    let mut cur: Option<(i64, i64, String)> = None;
    for line in text.lines() {
        let line = line.trim_end_matches('\r');
        if let Some((start, end)) = timing_line(line) {
            flush(&mut cur, &mut out);
            cur = Some((start, end, String::new()));
        } else if line.trim().is_empty() {
            flush(&mut cur, &mut out);
        } else if let Some((_, _, raw)) = cur.as_mut() {
            if !raw.is_empty() {
                raw.push('\n');
            }
            raw.push_str(line);
        }
        // anything else is outside a cue: the counter line, `WEBVTT`, a NOTE — not text
    }
    flush(&mut cur, &mut out);
    out
}

/// `00:01:02,500 --> 00:01:05,000` (SubRip), `01:02.500 --> 01:05.000 line:0` (WebVTT).
#[cfg(test)]
fn timing_line(line: &str) -> Option<(i64, i64)> {
    let (a, b) = line.split_once("-->")?;
    let start = timestamp(a.trim())?;
    let end = timestamp(b.split_whitespace().next()?)?;
    Some((start, end))
}

/// `[H+:]MM:SS[,.]fff` → ns. The fraction is read as written (`.5` is half a second, `.50` too).
#[cfg(test)]
fn timestamp(s: &str) -> Option<i64> {
    let (clock, frac) = match s.rsplit_once([',', '.']) {
        Some((c, f)) => (c, f),
        None => (s, ""),
    };
    let mut secs: i64 = 0;
    let mut fields = 0;
    for part in clock.split(':') {
        let v: i64 = part.trim().parse().ok().filter(|v| *v >= 0)?;
        secs = secs.checked_mul(60)?.checked_add(v)?;
        fields += 1;
    }
    if !(2..=3).contains(&fields) {
        return None;
    }
    let mut frac_ns: i64 = 0;
    let mut scale: i64 = 100_000_000;
    for ch in frac.chars().take(9) {
        frac_ns += ch.to_digit(10)? as i64 * scale;
        scale /= 10;
    }
    secs.checked_mul(1_000_000_000)?.checked_add(frac_ns)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering::Relaxed;

    #[test]
    fn srt_and_vtt_publish_native_sources_and_restyle_without_fetching_again() {
        let _g = nj_base::testlock::serial();
        reset(); finish_download();
        let old = crate::route::subtitle_size();
        crate::route::restore_subtitle_size(crate::catalog::session::SubtitleSize::Medium);
        let server = crate::catalog::ServerId::from_raw(0);
        select_with_fetch(Slot::Primary, server,42,"fixture.vtt".into(),"webvtt".into(),|_,_,_|
            Some(b"WEBVTT\n\n00:01.000 --> 00:03.000 line:0\nTop &amp; <i>sign</i>\n".to_vec()));
        finish_download();
        let before = ass_source(false).unwrap();
        assert_eq!(active(2_000_000_000,false),None,"no duplicate plain caption");
        assert!(script_text().contains(",An8,,0,0,0,,Top & {\\i1}sign"));
        crate::route::restore_subtitle_size(crate::catalog::session::SubtitleSize::Large);
        let until = Instant::now()+Duration::from_secs(2);
        let after = loop {
            let source=ass_source(false).unwrap();
            if source.origin != before.origin {break source;}
            assert!(Instant::now()<until,"restyle published");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(before.id,after.id); assert!(after.revision>before.revision);
        deselect();
        select_with_fetch(Slot::Primary, server,42,"fixture.vtt".into(),"webvtt".into(),|_,_,_|panic!("Off/On must reuse"));
        assert_eq!(ass_source(false).unwrap().id,before.id);
        crate::route::restore_subtitle_size(old);
        reset();
    }

    fn script_text() -> String {
        let Some(source) = ass_source(false) else { return String::new() };
        let super::super::ass::Content::Script {bytes, ..} = &source.content else { panic!() };
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    fn finish_download() {
        let until = Instant::now() + Duration::from_secs(2);
        while state().running && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!state().running, "sidecar worker finished");
    }

    const STYLED_SCRIPT: &[u8] = b"[Script Info]\nScriptType: v4.00+\n[Events]\n\
        Dialogue: 0,0:00:01.00,0:00:03.00,Default,,0,0,0,,{\\pos(300,100)\\c&H0000FF&}SIGN\n";

    #[test]
    fn styled_sidecar_source_survives_seek_and_off_on_but_not_new_items() {
        let _guard = nj_base::testlock::serial();
        reset();
        finish_download();
        let server = crate::catalog::ServerId::from_raw(0);
        select_with_fetch(Slot::Primary, server, 42, "/library/streams/42".into(), "ass".into(),
            |_, _, _| Some(STYLED_SCRIPT.to_vec()));
        finish_download();
        let first = ass_source(false).expect("native script available");
        assert!(ass_source(true).is_none(), "a server burn silences the native script");
        for clock in [2_000_000_000, 80_000_000_000, 1_000_000_000] {
            assert_eq!(active(clock, false), None, "ASS never enters the plain renderer");
            assert_eq!(ass_source(false).unwrap().id, first.id, "seek keeps the whole script");
        }
        deselect();
        assert!(!selected());
        assert!(ass_source(false).is_none());
        select_with_fetch(Slot::Primary, server, 42, "/library/streams/42".into(), "ASS".into(),
            |_, _, _| panic!("the same cached script must not be downloaded again"));
        assert!(Arc::ptr_eq(&ass_source(false).unwrap(), &first));
        reset();
        assert!(ass_source(false).is_none(), "new item drops the old source");
    }

    #[test]
    fn styled_sidecar_adopts_font_attachments_that_arrive_after_its_download() {
        let _guard = nj_base::testlock::serial();
        reset();
        finish_download();
        super::super::ass_source::reset();
        select_with_fetch(Slot::Primary, crate::catalog::ServerId::from_raw(0), 42,
            "/library/streams/42".into(), "ass".into(), |_, _, _| Some(STYLED_SCRIPT.to_vec()));
        finish_download();
        let before = ass_source(false).unwrap();
        let font = super::super::ass::Font { name: "sign.ttf".into(), data: Arc::from(&b"font"[..]) };
        // Fonts belong to the media even when it has no embedded ASS track.
        super::super::ass_source::begin("fixture", Vec::new(), vec![font]);
        let after = ass_source(false).unwrap();
        assert_eq!(after.id, before.id, "the script's identity is stable");
        assert!(after.revision > before.revision, "new fonts invalidate native rasterization");
        let super::super::ass::Content::Script { bytes: old_bytes, fonts: old_fonts } = &before.content else { panic!() };
        let super::super::ass::Content::Script { bytes, fonts } = &after.content else { panic!() };
        assert!(old_fonts.is_empty());
        assert_eq!(fonts.len(), 1);
        assert_eq!(fonts[0].name, "sign.ttf");
        assert!(Arc::ptr_eq(bytes, old_bytes), "script bytes must not be recopied per font update");
        assert!(Arc::ptr_eq(fonts, &super::super::ass_source::font_snapshot().1));
        assert!(Arc::ptr_eq(&ass_source(false).unwrap(), &after), "unchanged frames reuse the source");
        reset();
        super::super::ass_source::reset();
    }

    #[test]
    fn identical_stream_ids_on_different_servers_do_not_reuse_the_sidecar() {
        let _guard = nj_base::testlock::serial();
        reset();
        finish_download();
        let key = "/library/streams/42";
        for server in [0, 1] {
            select_with_fetch(Slot::Primary, crate::catalog::ServerId::from_raw(server), 42, key.into(), "srt".into(),
                move |_, _, _| Some(format!("00:00:01 --> 00:00:03\nserver {server}\n").into_bytes()));
            finish_download();
            assert!(script_text().contains(&format!("server {server}")));
        }
        reset();
    }

    #[test]
    fn styled_sidecars_never_draw_a_flattened_second_caption() {
        let _guard = nj_base::testlock::serial();
        reset();
        let until = Instant::now() + Duration::from_secs(2);
        while state().running && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!state().running);
        let script = b"[Script Info]\nScriptType: v4.00+\n[Events]\n\
            Dialogue: 0,0:00:01.00,0:00:03.00,Default,,0,0,0,,{\\pos(300,100)\\c&H0000FF&}SIGN\n";
        select_with_fetch(Slot::Primary, crate::catalog::ServerId::from_raw(0), 42,
            "/library/streams/42.ass".into(), "ass".into(), move |_, _, _| Some(script.to_vec()));
        let until = Instant::now() + Duration::from_secs(2);
        while state().running && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        let plain_caption = active(2_000_000_000, false);
        reset();
        assert_eq!(plain_caption, None, "styled ASS belongs to its native renderer");
    }

    #[test]
    fn sidecar_picks_share_one_worker_and_drop_abandoned_answers() {
        let _guard = nj_base::testlock::serial();
        reset();
        // A prior route test may have left its now-abandoned worker finishing a no-client
        // result. Let that worker retire before installing this test's controlled transport.
        let until = Instant::now() + Duration::from_secs(2);
        while state().running && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!state().running);
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let release_rx = std::sync::Arc::new(Mutex::new(release_rx));
        let fetch = {
            let calls = calls.clone();
            move |_: crate::catalog::ServerId, key: &str, _: &str| {
                let n = calls.fetch_add(1, Relaxed);
                started_tx.send(()).unwrap();
                if n == 0 { release_rx.lock().unwrap().recv().unwrap(); }
                Some(format!("00:00:01 --> 00:00:03\n{key}\n").into_bytes())
            }
        };
        let sid = crate::catalog::ServerId::from_raw(0);
        select_with_fetch(Slot::Primary, sid, 1, "old".into(), "srt".into(), fetch.clone());
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        reset();
        select_with_fetch(Slot::Primary, sid, 1, "new".into(), "srt".into(), fetch);
        let parallel = started_rx.recv_timeout(Duration::from_millis(100)).is_ok();
        release_tx.send(()).unwrap();
        let until = Instant::now() + Duration::from_secs(2);
        while !script_text().contains(",,new\n") && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(script_text().contains(",,new\n"));
        reset();
        assert!(!parallel, "an abandoned fetch must finish before another worker is started");
    }

    #[test]
    fn sidecar_download_refuses_an_oversized_body() {
        let mut body = b"00:00:01 --> 00:00:03\n".to_vec();
        body.resize(4 * 1024 * 1024 + 1, b'x');
        assert!(parse(&body).is_empty(), "oversized sidecars must not allocate a parsed copy");
        assert!(decode(body, "ass", Slot::Primary).is_err(), "native scripts obey the same download bound");
    }

    #[test]
    fn sidecar_cue_text_is_bounded_before_reaching_the_ui() {
        let body = format!("00:00:01 --> 00:00:03\n{}", "é".repeat(8192));
        let cues = parse(body.as_bytes());
        assert!(cues[0].text.chars().count() <= 4096);
    }

    #[test]
    fn sidecar_long_cue_survives_many_short_overlaps() {
        let mut cues = vec![Cue { start_ns: 0, end_ns: 1000, text: "sign".into() }];
        cues.extend((1..40).map(|n| Cue { start_ns: n, end_ns: n + 1, text: "dialogue".into() }));
        assert_eq!(cue_at(&cues, 100).map(|c| c.text.as_str()), Some("sign"));
    }

    const S: i64 = 1_000_000_000;

#[test] fn utf16_sidecar_keeps_its_cue() {
 let s="1\n00:00:01,000 --> 00:00:03,000\nCafé\n";
 let mut bytes=vec![0xff,0xfe]; bytes.extend(s.encode_utf16().flat_map(u16::to_le_bytes));
 let cues=parse(&bytes); assert_eq!(cues.len(),1); assert_eq!(cues[0].text,"Café");
}
#[test] fn windows1252_sidecar_keeps_its_letters() {
 let cues=parse(b"1\n00:00:01,000 --> 00:00:03,000\nO\xf9 est-ce qu'on d\xeene ce soir ? J'ai tr\xe8s faim.\n");
 assert_eq!(cues[0].text,"Où est-ce qu'on dîne ce soir ? J'ai très faim.");
}

    /// The ordinary file: counters, CRLF, a BOM, italics, a two-line cue — and the counter line
    /// must never leak into the text of the cue before it.
    #[test]
    fn a_subrip_file_becomes_clean_sorted_cues() {
        let srt = "\u{feff}1\r\n00:00:01,000 --> 00:00:03,500\r\n<i>Hello</i>\r\nthere\r\n\r\n\
                   2\r\n00:01:00,250 --> 00:01:02,000\r\n{\\an8}Second line\r\n";
        let cues = parse(srt.as_bytes());
        assert_eq!(
            cues,
            vec![
                Cue { start_ns: S, end_ns: 3 * S + S / 2, text: "Hello\nthere".into() },
                Cue { start_ns: 60 * S + S / 4, end_ns: 62 * S, text: "Second line".into() },
            ]
        );
    }

    /// PMS is asked for SubRip but may answer in whatever it has. WebVTT differs in three ways
    /// that matter — a header, `.` before the milliseconds with the hours optional, and cue
    /// settings after the end time — and none of them may cost a cue or reach the text.
    #[test]
    fn a_webvtt_file_parses_through_the_same_reader() {
        let vtt = "WEBVTT\n\nNOTE made by hand\n\n01:02.500 --> 01:05.000 line:0 position:50%\nHi\n\n\
                   1:00:00.000 --> 1:00:01.000\nAn hour in\n";
        let cues = parse(vtt.as_bytes());
        assert_eq!(cues.len(), 2);
        assert_eq!((cues[0].start_ns, cues[0].end_ns), (62 * S + S / 2, 65 * S));
        assert_eq!(cues[0].text, "Hi");
        assert_eq!(cues[1].start_ns, 3600 * S);
    }

    #[test]
    fn styled_script_keeps_headers_overrides_and_overlapping_events() {
        // `decode` reads Disable ASS Styling, which the subtitle settings tests write
        let _guard = nj_base::testlock::serial();
        let script = b"[Script Info]\nScriptType: v4.00+\n[V4+ Styles]\nStyle: Sign,Example\n[Events]\n\
            Dialogue: 0,0:00:01.00,0:00:03.00,Sign,,0,0,0,,{\\pos(300,100)}SIGN\n\
            Dialogue: 1,0:00:01.00,0:00:03.00,Default,,0,0,0,,{\\k20}Dialogue\n";
        for codec in ["ass", "SSA"] {
            let Content::Ass { source, .. } = decode(script.to_vec(), codec, Slot::Primary).unwrap();
            let super::super::ass::Content::Script { bytes, .. } = &source.content else { panic!() };
            assert_eq!(bytes.as_ref(), script);
        }
        assert!(parse(script).is_empty(), "the plain parser must not flatten a styled script");
        assert!(decode(b"1\n00:00:01,000 --> 00:00:03,000\nSIGN\n".to_vec(), "ass", Slot::Primary).is_err(),
            "a converted response must not silently discard styling");
    }

    /// Out-of-order files exist (merged fan subs); lookup is a binary search, so order is owed.
    /// A cue that ends before it starts, or says nothing, is dropped rather than drawn.
    #[test]
    fn cues_are_sorted_and_the_unusable_ones_dropped() {
        let srt = "2\n00:00:10,000 --> 00:00:11,000\nlater\n\n1\n00:00:01,000 --> 00:00:02,000\nsooner\n\n\
                   3\n00:00:05,000 --> 00:00:04,000\nbackwards\n\n4\n00:00:20,000 --> 00:00:21,000\n<i></i>\n";
        let cues = parse(srt.as_bytes());
        let texts: Vec<&str> = cues.iter().map(|c| c.text.as_str()).collect();
        assert_eq!(texts, ["sooner", "later"]);
    }

    /// Garbage in, nothing out — an HTML error page or an image subtitle must not panic and must
    /// not produce cues, because "no cues" is what turns into the on-screen explanation.
    #[test]
    fn a_body_that_is_not_a_subtitle_yields_no_cues() {
        assert!(parse(b"<html><body>501 Not Implemented</body></html>").is_empty());
        assert!(parse(&[0xff, 0xfe, 0x00, 0x01, 0x02]).is_empty());
        assert!(parse(b"").is_empty());
        assert!(parse(b"1\n99:99:99,999 --> nonsense\ntext\n").is_empty());
    }

    /// The lookup is what a SEEK depends on: any position, in any order, answers from the whole
    /// file — the property the windowed embedded store cannot give a sidecar.
    #[test]
    fn a_position_finds_its_cue_wherever_the_playhead_came_from() {
        let cues = parse(
            b"1\n00:00:01,000 --> 00:00:03,000\na\n\n2\n00:00:02,000 --> 00:00:04,000\nb\n\n\
              3\n00:10:00,000 --> 00:10:02,000\nc\n",
        );
        let at = |ns: i64| cue_at(&cues, ns).map(|c| c.text.as_str());
        assert_eq!(at(0), None);
        assert_eq!(at(S + S / 2), Some("a"));
        assert_eq!(at(2 * S + S / 2), Some("b"), "where two overlap, the newer one wins");
        assert_eq!(at(3 * S + S / 2), Some("b"));
        assert_eq!(at(5 * S), None, "a gap is silence");
        assert_eq!(at(601 * S), Some("c"));
        assert_eq!(at(S + S / 2), Some("a"), "…and back again after a backward seek");
        assert_eq!(at(3 * S), Some("b"), "an end time is exclusive");
    }

    #[test]
    fn timestamps_accept_both_separators_and_refuse_nonsense() {
        assert_eq!(timestamp("00:00:01,000"), Some(S));
        assert_eq!(timestamp("00:01.5"), Some(S + S / 2));
        assert_eq!(timestamp("1:02:03.250"), Some(3723 * S + S / 4));
        assert_eq!(timestamp("12"), None, "a bare counter line is not a time");
        assert_eq!(timestamp("a:b:c"), None);
        assert_eq!(timestamp("1:2:3:4"), None);
        assert_eq!(timestamp("-1:00:00,000"), None);
    }

    /// Issue #266 I6: the route withholds the audio enhancement exactly when this restore would
    /// put a sidecar on screen, so the two must read ONE predicate
    /// (`metadata::server_selected_sidecar`). Graded against every shape the predicate splits on:
    /// a drawable selected sidecar is restored and is the shared answer; an unselected one, a
    /// keyless one, a bitmap one and a selected EMBEDDED track are all nothing to both.
    #[test]
    fn restore_uses_shared_server_selected_sidecar() {
        let _guard = nj_base::testlock::serial();
        let sidecar = |id: i64, codec: &str, key: &str, selected: bool, external: bool| crate::metadata::Stream {
            id,
            codec: codec.into(),
            key: key.into(),
            selected,
            external,
            ..Default::default()
        };
        let cases: [(Vec<crate::metadata::Stream>, Option<i64>); 5] = [
            (vec![sidecar(1, "srt", "/library/streams/1", false, true), sidecar(2, "srt", "/library/streams/2", true, true)], Some(2)),
            (vec![sidecar(3, "srt", "/library/streams/3", false, true)], None),
            (vec![sidecar(4, "srt", "", true, true)], None),
            (vec![sidecar(5, "pgs", "/library/streams/5", true, true)], None),
            (vec![sidecar(6, "srt", "", true, false)], None),
        ];
        for (subs, want) in cases {
            let ids: Vec<i64> = subs.iter().map(|s| s.id).collect();
            let item = crate::metadata::PlayingItem::with_subs(subs);
            assert_eq!(crate::metadata::server_selected_sidecar(&item).map(|s| s.id), want, "{ids:?}");
            let mut store = crate::stores::metadata::MetadataStore::default();
            assert!(store.run(crate::stores::metadata::MetadataCmd::InstallPlaying(Some(item))));
            assert_eq!(restore_server_selection(crate::catalog::ServerId::UNSET, store.view()), want, "{ids:?}");
            finish_download();
            deselect();
        }
    }

    // ---- subtitle-features slice

    fn secondary_text() -> String {
        finish_secondary_for_test();
        let Some(source) = secondary_source() else { return String::new() };
        let super::super::ass::Content::Script { bytes, .. } = &source.content else { panic!() };
        String::from_utf8(bytes.to_vec()).unwrap()
    }

    /// The secondary subtitle is a second sidecar beside the first: fetched as SubRip whatever its
    /// track's format, its cues at the bottom of its own place and size, an ASS reply read as text;
    /// the first subtitle's selection is untouched, and a new item drops both.
    #[test]
    fn the_secondary_subtitle_is_a_sidecar_of_its_own() {
        let _guard = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("secondary-sidecar");
        reset();
        finish_download();
        let server = crate::catalog::ServerId::from_raw(0);
        select_with_fetch(Slot::Primary, server, 41, "/Videos/a/b/Subtitles/3/0/Stream.srt".into(), "srt".into(),
            |_, _, _| Some(b"1\n00:00:01,000 --> 00:00:03,000\nFirst\n".to_vec()));
        finish_download();
        let asked = std::sync::Arc::new(Mutex::new(Vec::new()));
        let log = asked.clone();
        select_secondary_with_fetch(42, move |_, key, codec| {
            log.lock().unwrap().push((key.to_string(), codec.to_string()));
            Some(b"1\n00:00:01,000 --> 00:00:03,000\n{\\an8}Second\n".to_vec())
        });
        let secondary = secondary_text();
        assert_eq!(*asked.lock().unwrap(), [("/Videos/a/b/Subtitles/42/0/Stream.srt".to_string(), "srt".to_string())]);
        assert_eq!(secondary_stream(), Some(42));
        assert!(secondary.ends_with(",Default,,0,0,0,,Second\n"), "a sign at the bottom of its place: {secondary}");
        let style = super::super::text_style::TextStyle::secondary();
        assert!(secondary.starts_with(&super::super::text_ass::header(&style)), "the secondary style's header");
        assert_eq!(secondary_source().unwrap().origin, super::super::ass::Origin::Text(style));
        assert!(script_text().ends_with(",,First\n") && selected(), "the first subtitle is untouched");
        deselect_secondary();
        assert!(secondary_source().is_none() && secondary_stream().is_none() && selected(), "Off leaves the first one on");
        select_secondary_with_fetch(43, |_, _, _| Some(b"[Script Info]\nScriptType: v4.00+\n[Events]\n\
            Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\\pos(10,10)}Styled\n".to_vec()));
        assert!(secondary_text().ends_with(",Default,,0,0,0,,Styled\n"), "an ASS reply is read as text");
        reset();
        assert!(secondary_source().is_none() && ass_source(false).is_none(), "a new item drops both");
    }

    /// A secondary subtitle that cannot be fetched, or holds nothing, says so as a picked subtitle
    /// does, whatever the route does with the subtitle; the subtitle's own notice is its own, both
    /// said at once, and Off ends each.
    #[test]
    fn a_failed_secondary_subtitle_says_so() {
        let _guard = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("secondary-failure");
        reset();
        finish_download();
        select_secondary_with_fetch(44, |_, _, _| None);
        finish_secondary_for_test();
        let fetch = Some(Failure::Fetch.message().to_string());
        assert_eq!(secondary_failure(), fetch, "a failed fetch is said");
        assert_eq!(active(0, false), None, "not as the subtitle's");
        select_secondary_with_fetch(45, |_, _, _| Some(b"not a subtitle".to_vec()));
        finish_secondary_for_test();
        let empty = Some(Failure::Empty.message().to_string());
        assert_eq!(secondary_failure(), empty, "an empty file is said");
        select_with_fetch(Slot::Primary, crate::catalog::ServerId::from_raw(0), 41, "/Videos/a/b/Subtitles/3/0/Stream.srt".into(),
            "srt".into(), |_, _, _| None);
        finish_download();
        assert_eq!((active(0, false), secondary_failure()), (fetch, empty.clone()), "each its own");
        assert_eq!((active(0, true), secondary_failure()), (None, empty), "no route burns the secondary subtitle");
        deselect();
        deselect_secondary();
        assert_eq!((active(0, false), secondary_failure()), (None, None), "Off ends each");
        reset();
    }

    /// Overlapping Subtitles & Signs off reaches a downloaded text sidecar: one cue at a time (the
    /// one on screen stays until it ends, then the next still running), a sign at the bottom; on,
    /// today's script.
    #[test]
    fn overlapping_off_shapes_a_decoded_sidecar() {
        let _guard = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("overlapping-off-sidecar");
        let srt = b"1\n00:00:01,000 --> 00:00:04,000\nFirst\n\n2\n00:00:02,000 --> 00:00:06,000\n{\\an8}Sign\n";
        let events = |script: String| script.lines().filter(|l| l.starts_with("Dialogue:")).map(str::to_string).collect::<Vec<_>>();
        let on = events(decoded(srt, "srt").1);
        assert_eq!(on.len(), 2, "on: both at once, {on:?}");
        assert!(on.iter().any(|l| l.contains(",An8,") && l.contains("0:00:02.00")), "on: the sign keeps its place, {on:?}");
        assert!(crate::catalog::session::ui_prefs::save(|p| p.subtitle_overlapping_off = true));
        let off = events(decoded(srt, "srt").1);
        assert_eq!(off.len(), 2, "{off:?}");
        assert!(off[0].contains("0:00:01.00,0:00:04.00,Default,") && off[0].ends_with(",First"), "{off:?}");
        assert!(off[1].contains("0:00:04.00,0:00:06.00,Default,") && off[1].ends_with(",Sign"),
            "the sign after the first cue ends, at the bottom: {off:?}");
    }

    // ---- subtitles-osd slice

    fn decoded(bytes: &[u8], codec: &str) -> (super::super::ass::Origin, String) {
        let Ok(Content::Ass { source, .. }) = decode(bytes.to_vec(), codec, Slot::Primary) else { panic!("decoded") };
        let super::super::ass::Content::Script { bytes, .. } = &source.content else { panic!() };
        (source.origin, String::from_utf8(bytes.to_vec()).unwrap())
    }

    /// Disable ASS Styling: an ASS sidecar becomes a text script, each Dialogue's Text in the
    /// caption style; off, it loads as authored. Override Colors (on by default) drops a SubRip
    /// sidecar's colours; off, they survive.
    #[test]
    fn the_subtitle_settings_shape_a_decoded_sidecar() {
        let _guard = nj_base::testlock::serial();
        let _session = crate::catalog::session::TempSession::new("subtitles-osd-sidecar");
        let (origin, script) = decoded(STYLED_SCRIPT, "ass");
        assert_eq!(origin, super::super::ass::Origin::Authored);
        assert!(script.contains("\\pos(300,100)"));
        let srt = b"1\n00:00:01,000 --> 00:00:02,000\n<font color=\"red\">red</font>\n";
        assert!(decoded(srt, "srt").1.ends_with(",,red\n"), "Override Colors on drops the colour");

        assert!(crate::catalog::session::ui_prefs::save(|p| { p.disable_ass_styling = true; p.subtitle_keep_colors = true; }));
        let (origin, script) = decoded(STYLED_SCRIPT, "ass");
        assert!(matches!(origin, super::super::ass::Origin::Text(_)), "a text script");
        assert!(script.contains("Style: Default,Inter,") && script.ends_with(",Default,,0,0,0,,SIGN\n"), "{script}");
        assert!(decoded(srt, "srt").1.ends_with(",,{\\c&H0000FF&}red\n"), "Override Colors off keeps it");
    }
}
