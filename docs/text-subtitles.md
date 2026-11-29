# Shared text subtitles

Embedded SRT/SubRip, WebVTT and mov_text, and external SRT/WebVTT, now use the same
`player::text_ass` converter and pinned libass worker as authored ASS/SSA. Basic italics,
bold, underline, SRT colours, line breaks and alignment survive conversion (the colours only with
Settings > Subtitles > Override colors off; on, Litefin's default, drops them); WebVTT
entities are decoded, metadata blocks are skipped, and `line:0` places a sign at the top.
Other WebVTT positioning and CSS are not implemented. Authored ASS/SSA remains intact unless
Settings > Subtitles reads it as text (Disable ASS styling: each event's Text in the caption
style, drawings dropped) or rewrites its styles (Enable ASS style overrides, `player/ass_style.rs`).

The existing track, forced-caption and delivery decisions are unchanged. An external
Jellyfin subtitle is downloaded once; server-burned selections suppress every client
subtitle path. External scripts survive backward seeks and Off/On. Embedded tracks
retain a bounded read-ahead/history window and raw packet identities across seeks and
same-media demux reopens. Late producers cannot publish into a different media generation.

For each vertical alignment class, the newest active cue wins. A longer older cue resumes
when its shorter replacement expires; top signs and bottom dialogue can coexist. External
timestamps are quantized down to libass centiseconds, at most 9.999 ms early. Settings >
Subtitles > Overlapping subtitles & signs switched off (`text_ass::CueRules`) shows one cue at a
time instead, by Litefin's rule: the cue on screen stays until it ends, then the earliest-starting
cue still running; a sign is drawn at the bottom. An embedded track takes a change at its next
cue, a sidecar at its next download.

Text shadow style's five shadows (uniform, uniform + borders, drop shadow, raised, depressed) and
Shadow opacity are libass style fields plus per-event `\blur`, shadow-offset and colour tags, with
a copy of each event one layer below for the two-tone and bordered ones; the worker adds the tags
as it loads a text-origin source (`text_ass::features`), so None and Border draw as before.

The secondary subtitle (the player's Subtitles menu > Secondary subtitles, text tracks only) is a
second sidecar fetched from the server as SubRip, embedded tracks included, and drawn by a libass
worker of its own in the caption's look at Secondary text size and position, every cue at the
bottom of its place, at the movie's clock (the Timing offset is the subtitle's alone). It never
changes the stream the route asked for. Below half the screen it lifts with the transport like the
captions, and it is drawn last, moved clear of whatever of the subtitle's would overlap it: its
libass regions, its image rects and its notices. A failed fetch, an empty file or a renderer fault
of its own is said in its own place and size, moved clear of the subtitle the same way. A retry of
the same item (Retry, Switch to Auto and play, a re-resolve of the playing item) keeps it picked; a new item
starts it Off.

Size and position update synthesized headers; tone and timing offset retain their existing
controls. Settings > Subtitles' Custom size, Absolute position, Text opacity and Background
color (`player/text_style.rs` `TextStyle::of`), and over an HDR picture HDR text color and HDR text
opacity (`TextStyle::at_hdr`), go into the same header, read when it is built. Embedded restyles share event/font allocations. Conversion and expanded-view payload copies
run without holding the source-store lock; publication rechecks the media generation and
keeps the latest header if a style pick changes during the build. Large external scripts are
rejoined on a worker; the old look remains until the new revision publishes. Text captions
use the UI canvas while authored ASS uses the video viewport. With the transport open,
bottom text moves up; top/middle cues stay. A compositor region merging top and bottom
content conservatively stays still. Native parsing, font loading and rasterization stay off
the UI thread, and unchanged native regions retain their texture uploads.

Charset order is BOM (including UTF-16), valid UTF-8, then pure-Rust `chardetng` and
`encoding_rs`. BOM decisions persist across embedded packets. Other embedded decisions
settle after 160 non-ASCII bytes; language tags supply hints, while unqualified Chinese
leaves GBK versus Big5 to the bytes. Whole sidecars are detected in one pass. Detection is
probabilistic, especially for short untagged cues; it is not a promise to identify every file.

Bounds remain explicit: external downloads are 4 MiB, synthesized scripts fit the native
8 MiB / 20,000-event limits, and one embedded packet is at most 256 KiB. Embedded raw text
and its expanded ASS view share the per-track budget derived from a 16 MiB global event
allowance; each holds at most half its share, with at most 512 raw cues per text track.
Under expansion pressure, the view favours the subtitle clock before distant cues. Fonts,
image subtitles and native pixel caches retain their existing separate bounds. Oversized
external conversions show the existing subtitle failure notice.

Adapted from upstream [charset detection #708](https://github.com/GLinnik21/plx-native/pull/708)
and [shared sidecars #734](https://github.com/GLinnik21/plx-native/pull/734), with the text
converter from the related libass series. This port retains the existing longer-cue resume
semantics and native size limits; it does not import upstream's long-script windowing.
