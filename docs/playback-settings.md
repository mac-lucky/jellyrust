# Playback settings

Settings has **Playback** and **Subtitles** categories (`docs/settings-form.md`, "Categories").
Playback lists Quality, Direct Play, Next episode, Skip forward length, Skip back length, Instant
D-pad seeking, Episode navigation and Dubbing and voice-over, then Litefin's other player rows
(below), then the
account's audio rows, then the fallback audio languages (below); Subtitles lists Subtitle
size and position, then the account's subtitle rows. The local rows are saved on this
television; the account rows are saved to the signed-in Jellyfin user on the server and are
shared with that user's other Jellyfin clients, under a header that says so (Home and the Details
page list theirs the same way: `jf/preferences.rs`'s module doc). The account rows appear once the
account loads; while it loads or saves only they wait, and the local rows stay usable.

**Next episode** is one row with both halves while signed in: its Off is the account's
`EnableNextEpisodeAutoPlay` false (and an account with it off reads as Off), and the other options
are that switch on plus the local Up Next style; picking one while the switch is off writes the
switch, then the style. Up Next follows the same (`route::playing_next_episode_mode`, with the
switch read from `/Users/Me` at every play start). Signed out the row is the local style alone. The
picker loads nothing itself: it takes the account the Playback page loaded once that lands, and
until then answers as the local style.

## Quality and Direct Play

Default quality uses the same ladder and saved preference as the player's More menu. Settings
changes apply to the next playback; the player menu retains its existing current-playback behavior.

Direct Play defaults to **Auto**, which uses device capabilities and normal routing.
**Disabled** excludes original-file playback while allowing a remux or transcode.
**Force Direct Play (advanced)** attempts original playback through supported engine paths,
overrides the saved quality and disables automatic remux/transcode fallback. It does not add
codec implementations of its own: TrueHD and the other formats the app converts to AC-3 play under
Force exactly as under Auto. It cannot guarantee that the TV accepts a stream.

Entering Force requires an explicit acknowledgement, initially focused on Cancel. The warning
names missing sound, incorrect pictures, freezes, crashes and the possibility that the app
cannot recover gracefully. It instructs the user to enable Force only if they know how to
restart the app and return to Auto. An enabled-state warning remains visible in Settings;
the quality controls explain that the saved quality is overridden. Returning to Auto or
Disabled needs no confirmation.

Audio passthrough remains the television's Digital Sound Output setting.

## Litefin's player rows

Litefin's Playback tab, in its order, as `UiPrefs` fields on this television
(`catalog/session/ui_prefs.rs`, rows in `screens/ui_pref_rows.rs`; status per Litefin row in
`docs/litefin-settings.md`). A row read at play start says "From the next playback" in its detail.

| Row | Options (default first unless marked) | What it changes |
|---|---|---|
| Instant playback | On, Off | on, a details page negotiates its Play's PlaybackInfo once, ahead of the press, and Play starts from that answer (`route/prewarm.rs`, below) |
| Prefer direct play audio | On, Off | on, a conversion carries a same-language track the TV plays as it is in place of the one the server would encode, so the audio is copied (of several, the most channels, then the better codec, as Litefin scores them; untagged tracks count as one language); off, the language ranking's own track plays whatever its codec, direct only when the TV plays it as it is (`route/plan.rs` `playable_sibling`, `ranked_dp_pick`) |
| Confirm before exiting player | Off, On | on, BACK and STOP on the player ask "Exit playback?" first, Cancel focused, and BACK on the question cancels it (`screens/player/mod.rs` `exit_prompt`) |
| Accelerate seek speed | On, Off | a held Left/Right ramps 10x to 140x, or stays at 10x (`appkit/player_hud.rs` `scrub_speed`) |
| Skip back length | 5, 10, 15, 20, 30, 60 s; the Skip forward length until either is moved | one Left press (`scrub_step_ns`); moving the forward length first pins the old value as the back one, so an install with one saved Skip interval reads it for both |
| Resume rewind | None, 5, 10, 15, 20, 30 s | a resume starts that much earlier, never before 0 (`metadata::resume_ns`); the resume point the details page reads (`resume_point_ns`) and the 5 s after an OS suspend stay |
| Mark as watched threshold | Server setting, 80% (default), 85, 90, 95, 100% | a stop at or past the share also marks the item played, once the playback showed a picture (`route::scrobble_stop`), so a resume that never started keeps its point; Server setting leaves it to `MaxResumePct` as every build before did |
| Up Next trigger point | Credits else time, Time-based only, Last 20 s, Last 30 s | what puts the Up Next card up (`appkit/player_hud.rs` `row_slot`); the time-based tail is the last 30 s, and before it final credits are an ordinary Skip Credits, which still finishes the item; under After credits or Off, and with no next episode, it changes nothing |
| Thumbnail preview | On, Off | the seek tooltip's trickplay still, and its tile requests |
| Pin subtitle offset | On, Off | off, the Timing capsule closes once it has seen no key for the transport's linger (`screens/player/overlay.rs` `close_unpinned_capsule`); on, it stays until OK or BACK |
| Maximum audio channels | Auto, 7.1, 5.1, 2.0, 1.0 | the request's `MaxAudioChannels` under the probed count, and a channel bound on every direct-play codec except under Force Direct Play (`jf/playback.rs` `apply_audio_prefs`) |
| Transcoding max audio channels | Match maximum, 7.1, 5.1, 2.0, 1.0 | the transcoding profiles' `MaxAudioChannels` |
| Disable VBR audio encoding | Off, On | `EnableAudioVbrEncoding: false` on every transcoding profile, which the server copies into the TranscodingUrl (`apply_audio_prefs`) |
| Segment data source | Server and chapters, Server only, Chapters only | where the segments below come from: the server's MediaSegments, the segments chapter names mark (`jf/convert.rs` `chapter_segments`: "intro", "opening" or the word OP up to the next chapter, unless that is 3 minutes or more; "credit", "ending" or the word ED to the end; "recap" up to the next chapter; English names in any case, as Litefin reads them), or both, where a chapter segment joins only when the server has none of its kind; an episode's only, as Litefin's skip-intro plugin reads them, so a film or other video keeps the server's segments whatever the row says |
| Intro, Credits segment | Show skip button (default), Disabled, Auto-skip | whether the segment offers its Skip button, or skips itself on its first offer; Credits disabled keeps the Up Next card |
| Recap, Preview segment | Disabled (default), Show skip button, Auto-skip | the same for Jellyfin's Recap and Preview MediaSegments, which no build before offered |
| HEVC (H.265), AV1 decode, VP9 decode, DTS passthrough force state | Auto, Enable, Disable | the attempt's capabilities (`catalog::capabilities::with_forces`), so the local direct-play gates, the Load and the DeviceProfile agree: Enable claims a decoder the device table does not list (DTS as 7.1), Disable withdraws one it lists, except that Force Direct Play, which takes the file as it is, still offers HEVC; a forced codec the TV cannot decode fails to play |
| HDR force state | Auto, Enable, Disable | the DeviceProfile's dynamic ranges (`forced_hdr`): Disable offers SDR alone, so the server tone-maps |
| Dolby Vision force state | Auto, Enable, Disable | the Dolby Vision answer the route declares from and the DeviceProfile reads (`dv_capability`): Enable declares Dolby Vision to a panel the probe did not confirm, Disable plays a file's base layer (`docs/dolby-vision.md`) |
| TrueHD passthrough force state | Auto, Disable | Disable stops the conversion to AC-3 on the TV, so the server converts TrueHD; Litefin's Enable is absent: the Load cannot name TrueHD |
| Transcode audio codec | Auto, Prefer AC3, Prefer AAC, Only E-AC3, Only AC3, Only AAC | the transcoding profiles' `AudioCodec`; a codec the TV cannot take falls back to Auto. Litefin's Only MP3 is absent: the Load cannot declare MP3 |
| EAC3 (Dolby Digital Plus) force state | Auto, Enable, Disable | as the video force states, for E-AC3 |
| MP2 audio force state | Auto, Enable, Disable | Enable direct-plays an MP2 track and converts it to AC-3 on the TV with the bundled FFmpeg (`devcaps::Caps::converts_mp2`, through the same gates, Load and DeviceProfile as TrueHD); Auto and Disable leave MP2 to the server, as before: the Load names no MP2 codec |
| Prefer fMP4 HLS container | Off, On | on webOS 6 and later, Litefin's gate, the Auto quality's HLS rungs ask for fMP4 segments (`Container: mp4`, `jf/playback.rs` `apply_hls_prefs`), which the player demuxes after the playlist's `#EXT-X-MAP` initialization section; off, MPEG-TS |
| Force fMP4 HLS container | Off, On | the same request on every set |

A force state applies from the next playback; Opus stays withheld whatever they say (`docs/opus.md`).

**Instant playback** (Litefin's prewarm) changes what a details visit costs: one more PlaybackInfo
(and a `/Users/Me` read) per details page, issued when the page knows what its Play button starts
(a show's episode once its season is in, a refetched item once the refetch has landed); on a
show's page also the episode's own `/Items` and `/MediaSegments` reads, which the page has not
made and Play makes again; and none while a playback or trailer preview runs or
resolves, while the app is in the background, for an item with nothing to play, or for a remote
Auto quality whose bitrate test is no longer fresh (the prewarm runs none of its own). Play is
handed the answer at the press and uses it only when the ask it would make is the one the answer
was negotiated under (item, version, audio and subtitle tracks, start, quality and direct play
flags, the TV's capabilities and every local setting) and the answer is under 3 minutes old;
otherwise it negotiates as before. The event log says which: `prewarm: Play starts from the
PlaybackInfo the details page negotiated N ms ago` or `prewarm: not used (<why>)`. An unused answer
is dropped when the page is left or the app goes to the background, and a conversion's encoder
the server was asked for is ended (`DELETE /Videos/ActiveEncodings`; the server starts no job
before the stream is opened).

Subtitles lists Litefin's Subtitle delivery (Client renders, Burn complex formats, Always burn in)
and PGS subtitle engine (Client rendering, Server burn-in, Disable and hide) among its rows: a
burned format is offered to the server as `Encode` alone (`jf/playback.rs` `apply_subtitle_prefs`),
and Disable and hide leaves PGS tracks out of every pick, the Details page's Audio & Subtitles
chooser and the track menu (a PGS track chosen there before the row changed plays no subtitle). A track switched on
during a direct play is still drawn by the client until the playback's next negotiation, and
Force Direct Play, which has no conversion to burn with, draws every track itself.

Controls lists Focus first item in Library (On, Off): off, a library opened fresh seats on its
tabs instead of its first title (`screens/library/mod.rs` `focus_first_item`).

## Jellyfin user preferences

The account rows here edit the six playback fields of the signed-in user's Jellyfin
`UserConfiguration` (`jf/preferences.rs`, issue #41): the three audio rows on **Playback**, the
three subtitle rows on **Subtitles**. Each page lists them under its local rows once the account
answers, and only while a Jellyfin user is signed in:

| Row | Field | Options |
|---|---|---|
| Preferred audio language | `AudioLanguagePreference` | No preference, or one of the server's languages |
| Subtitles | `SubtitleMode` | As the file marks them (`Default`), When audio isn't in the subtitle language (`Smart`), Always, Only forced subtitles (`OnlyForced`), Off (`None`) |
| Subtitle language | `SubtitleLanguagePreference` | No preference, or one of the server's languages |
| Default audio track | `PlayDefaultAudioTrack` | Play the file's default track, or Prefer my audio language |
| Remember audio choice | `RememberAudioSelections` | On (the server's default), Off |
| Remember subtitle choice | `RememberSubtitleSelections` | On (the server's default), Off |

With a Remember field on, the server keeps the track each progress report names for that film and
serves it back as the source's `DefaultAudioStreamIndex`/`DefaultSubtitleStreamIndex` (subtitles
Off as -1), which playback starts on (`docs/jellyfin-playback.md`, "Remembered tracks").

The values live on the server, per user, so every Jellyfin client of that user shares them, and
nothing of them is stored on the television. Playback reads them from `/Users/Me` at each start
(`Jf::language_prefs`), so a save applies from the next playback.

**Fallback audio languages 1 to 3** (Litefin's), on Playback under the account's rows, are saved on
this television (`UiPrefs::audio_fallbacks`) and pick from the same server language list. Jellyfin
stores one audio language; when a film has no track in it, the track is the first fallback
language's that has one, ranked within it as Jellyfin's own `MediaStreamSelector` ranks (the
file's default first), in place of the server's pick (`route::plan::with_fallback_pick`). A pick
that Jellyfin's ranking of the account's language alone would not make is the film's remembered
track and stands. A fallback outranks the file's default track even with Default audio track on,
as Litefin's chain (account language, then fallbacks 1 to 3) never reads that setting; the file's
default still outranks the account's language under it, which is Jellyfin's own rule. A
remembered track that is also the one the ranking makes cannot be told apart and gives way to the
fallback. A track that Dubbing and voice-over (below) excludes counts as absent throughout: a film
whose only Polish track is a skipped voice-over plays the fallback language.

**Dubbing and voice-over**, on Playback beside the audio rows, is not a Jellyfin field: it is
saved on this television (`Session::voice_preference`, captured into `ResolveEnv` at each play),
and the page lists it with its local rows from the moment it opens, whether or not the account
preferences load. It ranks audio tracks by what their title names (`route::voice_kind`: "lektor
ai"/"ai lektor" is an AI voice-over, "lektor"/"voice-over" a voice-over, "dubbing" or the word
"dub" a dub):

| Option | Effect on the automatic pick |
|---|---|
| No preference (default) | none: the ladder as before |
| Dubbing first | within the chosen language: dubbing, an unnamed track, a voice-over, an AI voice-over |
| Dubbing, never voice-over | voice-over and AI voice-over tracks are never picked; dubbing first in its language |
| No AI voice-over | AI voice-over tracks are never picked |

An excluded track is skipped by every rung of the audio ladder (the server's pick, the languages,
the file's default, the any-playable fallback) on both direct play and conversion, and a
conversion names an allowed track rather than leaving the choice to the server. When every track
would be excluded, none is; under Force Direct Play, which cannot convert, neither is one when the
exclusion leaves nothing it can force-play. A track picked by hand (the player's menu, the Detail
page's chooser) plays as picked for that playback; a pick the server remembers comes back as its
pick next time, and the preference skips it again if it excludes it. The Smart subtitle mode
judges by the audio that plays: the direct-play pick, or the track a conversion carries. The
Detail page's facts row walks the same ladder under the same preference.

An external audio track (Jellyfin's `IsExternal`: a sidecar file beside the video, such as
`ai-lektor`'s `<video>.pl.lektor.mka`) is never direct-played, because the file direct play reads
does not hold it: an automatic pick that lands on one is a conversion (the server remuxes it in),
unless a better-ranked track in its language direct-plays; Force Direct Play passes over it; a
hand pick of one in the player asks the server for it instead of switching natively; and a retry or
quality change while one plays converts it in again rather than swapping it for an embedded track.

A load reads `GET /Users/Me` (its `Id` must be the signed-in user, or the answer is refused as
stale) and `GET /Localization/Cultures`. The languages are the server's list, keyed by
`ThreeLetterISOLanguageName` (`eng`, `fre`): the codes the server stores and reports on a stream,
and the list jellyfin-web's settings page offers. A stored code the server no longer lists stays
visible and selected.

`POST /Users/Configuration?userId=` replaces the WHOLE configuration, so a save reads
`/Users/Me` again, writes only the field picked, and sends every other field back as the server
gave it. If a field the save writes no longer matches what the page showed (another client changed
it), the save is refused as stale and the page reloads instead of overwriting a change nobody saw;
the six playback fields count as one there, so a change to any of them refuses a save of any of
them, while a Home field changed elsewhere refuses only a save of that field and is otherwise kept.
These two pages load the configuration and the languages alone: the library lists are Home's. A
pick of the value already checked sends nothing. Confirmed values stay authoritative if a save
fails; the page offers Retry. A request captured under one sign-in cannot be saved under another.

Jellyfin has no forced-subtitle preference beside the mode, so the Plex-era *Forced subtitles*
row is gone; `OnlyForced` is a Subtitles mode.

## Verification boundary

Host tests drive the load and save against a fake server (`jf/preferences_tests.rs`). A real
user's preferences must not be changed as part of verification: use a throwaway user on a test
server.

Host tests cannot establish DTS sound, synchronization, resource allocation or DTS-HD core
acceptance. Those require the synthetic DTS fixture and server-backed playback on the television.
A muted device run proves pipeline behavior, not audible output.

Auto keeps the measured DTS channel ceiling: DTS-HD sources reporting more channels than that
ceiling (including 7.1 on the six-channel dev set), or no usable channel count, still convert on
the server. Stripping an HD extension alone does not prove the remaining core fits the decoder;
this change does not advertise all DTS-HD streams as directly playable.

### Implementation verification — 2026-09-27

- `make check` passed: default and hostsim Rust suites, feature checks, native helpers and the
  Python harness. After the final initial-load focus correction, all ten composed Settings
  tests passed, including load/retry focus, save focus, and Force confirmation/cancellation.
- Shipping-feature check (`--no-default-features`, `CARGO_INCREMENTAL=0`), ARM cross-build,
  ELF assertions, and the supported firmware loader matrix passed. No new FFI was introduced.
- All three committed replay anchors were freshly recorded after the state-shape change and
  passed both Targets and Resolve: six runs, every difference counter zero. The alphabet adds
  only source-backed Direct Play enum values and fixed Settings copy.
- Simulator: full account language picker, initial focus, regional-code save to the mock,
  warning with Cancel selected, and persistent Force/quality-override presentation inspected.
- LG webOS 4.10.2 debug install: Force warning and persistent enabled-state copy captured and
  inspected. A server-backed H.264/AC3 case passed while Force was persisted, using the managed
  Guest test identity. Direct Play was then returned to Auto.
- Native H.264/DTS 5.1 synthetic playback passed all pipeline assertions, including declaration,
  video binding, clock progress, displayed frames and in-place seeking.
- DTS-HD MA 5.1 core playback passed the same assertions using a temporary interoperability
  fixture. The public source sample's truncated tail was removed before looping its valid first
  3.4 seconds; every one of the resulting 5,532 audio packets contained a complete core. The
  malformed packet guard remains intact. The sample media is not distributed in this repository.

The television remained muted with its panel off. These results do not claim audible output
verification, and no real Plex account language preferences were written. The throwaway-account
PMS propagation measurement was never made, and is moot since #41: the page no longer writes plex.tv.
