# Offline screenshots of the Jellyfin path

Read this before comparing a screen slice against `docs/litefin-ref/`. `tools/litefin-shot.sh`
takes one 1920x1080 simulator screenshot against `tests/mock_jf.py --demo`, a Jellyfin mock that
serves the openly licensed demo library behind `make screenshots`, with its posters, backdrops,
logos, episode stills and the Sintel film. No household server, no real sign-in, no watch state
written anywhere, no television.

## Once per machine

```sh
make demo-library   # ~450 MB into ~/.cache/nativejelly-demo ($NJ_DEMO_CACHE); needs ffmpeg and Pillow
```

The cache is shared by every lane. Wikimedia answers a burst of downloads with 429 or the odd 404;
rerunning picks up where it stopped. When a file there is gone for good, pin the Wayback Machine's copy
(`https://web.archive.org/web/2026id_/<old url>`) in `assets.json`: the sha256 stays the check.

## The published screenshots

`docs/screenshots/jellyrust/` (the README's and the Homebrew Channel listing's) is rendered in GitHub
Actions, not here: `gh workflow run screenshots.yml` renders and commits the set to `main`, and
`release.yml` does the same before it tags. `tools/jellyrust-shots.sh` lists the shots; a new one goes
there, with the event-log lines that prove its screen (`SHOT_EXPECT`), and into the README and
`docs/webosbrew-package.yml`. Nobody looks before a release is tagged, so those lines are the check.

## One shot

```sh
tools/litefin-shot.sh <out.png> [trigger[=value] ...]
tools/litefin-shot.sh /tmp/shots/home.png heropin=0          # hero slot 0, seated and held
tools/litefin-shot.sh /tmp/shots/library.png library=0          # 1 = TV Shows
tools/litefin-shot.sh /tmp/shots/detail.png detail=105          # Tears of Steel
tools/litefin-shot.sh /tmp/shots/series.png detail=201          # Caminandes
tools/litefin-shot.sh /tmp/shots/person.png detail=105 detailsec=2 detailok   # Vanja Rukavina
tools/litefin-shot.sh /tmp/shots/settings.png settings=root
tools/litefin-shot.sh /tmp/shots/no-hero.png uiprefs=hero_carousel=0   # any UI_PREF_ROWS key=option
MOCK_JF_ARGS=--card-badges tools/litefin-shot.sh /tmp/shots/badges.png library=0 uiprefs=card_ratings=1,quality_badges=1,favorite_badges=1
tools/litefin-shot.sh /tmp/shots/home-settings.png settings=cat-home      # the account rows, from the mock
tools/litefin-shot.sh /tmp/shots/order.png settings=libraries-order       # my-media, latest, grouped
tools/litefin-shot.sh /tmp/shots/place.png settings=picker-library-position   # the first view's place
tools/litefin-shot.sh /tmp/shots/admin.png settings=cat-libraries       # an administrator's Libraries page
tools/litefin-shot.sh /tmp/shots/refresh.png settings=admin-refresh     # the first library's refresh modes
MOCK_JF_ARGS=--no-admin tools/litefin-shot.sh /tmp/shots/plain.png settings=root   # not an administrator: no Libraries
tools/litefin-shot.sh /tmp/shots/player.png play=102 simvideo clocksink autopause=at=446020
tools/litefin-shot.sh /tmp/shots/menu.png play=102 simvideo clocksink autopause=at=446020 menu=0   # 1 = Subtitles
tools/litefin-shot.sh /tmp/shots/skip.png play=2011002 simvideo clocksink autopause=at=10000
tools/litefin-shot.sh /tmp/shots/upnext.png play=2011002 simvideo clocksink marker=credits autopause=at=156000
tools/litefin-shot.sh /tmp/shots/account.png acct=1500
tools/litefin-shot.sh /tmp/shots/favorites.png favorites=0     # remote on the first film
tools/litefin-shot.sh /tmp/shots/rail.png rail=1               # Favorites' label pill
tools/litefin-shot.sh /tmp/shots/popover.png library=0 rail=libraries
tools/litefin-shot.sh /tmp/shots/rail-settings.png settings=root rail=libraries
tools/litefin-shot.sh /tmp/shots/random.png random
SHOT_KEYS=right tools/litefin-shot.sh /tmp/shots/scrub.png play=102 simvideo clocksink autopause=at=446020 uiprefs=confirm_seek_ok=1
SHOT_KEYS=back tools/litefin-shot.sh /tmp/shots/exit.png heropin=0 uiprefs=confirm_exit=1   # Exit JellyRust?
tools/litefin-shot.sh /tmp/shots/backdrop.png detail=102 uiprefs=details_layout=2   # 1 right, 2 centred, 3 left backdrop
tools/litefin-shot.sh /tmp/shots/grid.png detail=201 uiprefs=episode_layout=0      # the episode grid; Next Up above it
tools/litefin-shot.sh /tmp/shots/more.png detail=2011002                          # More from Season 1
MOCK_JF_ARGS=--versions tools/litefin-shot.sh /tmp/shots/versions.png heropin=0     # Charge counts two versions
```

`SHOT_KEYS` presses remote-FIFO tokens (`right`, `ok`, `back`, `up` and the rest of
`app::events::remote_token_key`'s names, space-separated) once the screen first rests, 0.7 s apart,
then waits for it to rest again before the frame: a scrub preview waiting for OK, Home's exit
question.

Rail triggers:

- `rail=<slot>[,<rest ms>]` waits until 2 s after boot and until the page has been at rest for
  `<rest ms>` (1500 by default), then puts the remote on rail slot `<slot>`. Slots count the items
  shown, in Litefin's order: Home 0, Favorites 1, Search 2, Random 3, Libraries 4 (only while the
  server lists a library), Settings 5, and the account at the item count (6). While Seerr is
  connected Discover is the slot under Home and every later item moves one down (Settings 6, the
  account 7); a `uiprefs=` that moves or hides items (`sidebar_<item>=<place>`, 6 Hidden) renumbers
  them in its order. `rail=libraries`
  opens the Libraries popover as its OK does, on the library on screen (else the first), or, on
  the Modern sidebar, opens Libraries inline and puts the remote on it. `rail=logo` and
  `rail=back` put the remote on the logo control (Logo Visible as Settings or Home) and the back
  control (Sidebar back button All platforms, with a page to go back from); the slot numbers count
  only the items, so neither moves them, and with Show collapsed library icons each library is an
  item in Libraries' place. It gives up after 20 s.
- Over Settings: with `settings=<page>` the rail belongs to the Settings page, so the same `rail`
  values shoot it beside Settings (Settings is the current item there, and the popover still
  opens on the library under it).
- `favorites` opens the Favorites page from Home as its rail item does; `favorites=<row>` also
  puts the remote on the first card of row `<row>` once that row has landed (rows in Litefin's
  order, empty lists skipped: on the demo 0 films, 1 series, 2 seasons, 3 episodes, 4 people).
- `random` waits for Home to rest, then picks a film or series as the rail's Random item does;
  its detail page opens when the pick lands. The mock's `SortBy=Random` is a fixed order, so the
  demo opens the same title every run.
- `library` with no value opens the server's preferred Movies library (else the first), which is
  what the fps manifest's `"nativejelly-library": true` writes; `library=<n>` opens the `n`th
  library of the popover. Both wait up to 20 s for the directory to list it.

The cast row sits two DOWNs below the hero (the metadata table comes first; the Show more pill,
there only under a clamped overview or with Always show Show more, would add one), and the
full-width table seats the DOWN on the card under its centre: Vanja Rukavina, the fourth. Skip and Up Next ride Caminandes S1E2 (2011002), the one demo episode that plays
from a file and has a successor: its intro is 4-20 s, its credits 150-180 s (`SEGMENTS` in
`tests/mock_jf.py`). `marker=intro|credits` seeks 5 s before the segment once playback runs;
`autopause=at=<ms>` then holds the frame inside it, which is what lets the harness call the
screen still. `MOCK_JF_ARGS=--chapter-segments` serves that episode with no MediaSegments and
chapters named "Opening" (4 s) and "Credits" (150 s) instead, for Segment data source's chapter
rules (`jf/convert.rs` `chapter_segments`).

player-extras slice: the mock logs every playback report it takes as `mock_jf: report POST
/Sessions/Playing... ItemId=... PositionTicks=... PlaySessionId=...` and every watched mark as
`mock_jf: watched mark POST ...` (`KEEP=1` keeps `mock.log` in the instance root), which is how a
run shows what the server was told. `MOCK_JF_ARGS="--intros 102"` makes Sintel the intro the mock's
Local Intros plugin gives every film and episode (`GET /Items/{id}/Intros`; none for a series), so
`play=2011002 simvideo clocksink autopause=at=5000 uiprefs=local_intros=1` holds Sintel paused as the
intro before Caminandes S1E2, its Skip Intro up. On the details page Ghost Mode is the disc after the
restart disc: `SHOT_KEYS="right right ok"` on `detail=102` plays Sintel as a ghost, and its mock log
has no report. Playback Screen Lock (`uiprefs=screen_lock=1`) puts the lock first in the OSD's right
group, at 1515,920 on the paused Sintel: press it with `SHOT_KEYS="pd:1515,920 pu:1515,920"`, a press
held between two FIFO tokens. A control row press needs its button to come up in a later frame
than it went down, so `ok` (its down and up in one frame) and `ck:` arm the press and lose it now and
then; the keys after the lock (`back left red ok ok`) are taken by it and turn its ring.

Two subtitles at once: `MOCK_JF_ARGS=--two-subs` gives every film that plays a file (Sintel, 102)
two external SubRip tracks, English and Polski, each with a cue every 4 s, an overlapping second
line every 8 s and a top sign every 12 s (`TWO_SUB_TRACKS` in `tests/mock_jf.py`).
`menupick=1,track:N` picks the subtitle and `secondarysub=<n>` makes the item's subtitle `n` (its
place in the item's list) the secondary one, as the Subtitles menu's Secondary subtitles page does:

```sh
MOCK_JF_ARGS=--two-subs tools/litefin-shot.sh /tmp/shots/two-subs.png play=102 simvideo clocksink autopause=at=446020 menupick=1,track:0 secondarysub=1
```

`MOCK_JF_ARGS="--two-subs --two-subs-missing"` lists the Polski track but answers its file with a
404, so picking it as the secondary subtitle shows the secondary's failure notice (6 s) in its own
place beside the English subtitle.

It builds `make sim-macos` in the worktree it lives in (so every lane uses its own build tree),
starts the mock on a free port, makes a fresh instance root, arms `jf`, `token` (the mock's
placeholder `mock-jf-token`), `jfaccount`, `pms-origin`, `plextv` (loopback) and
`stillclock=4000`, then the triggers given (each `name=value` becomes `nativejelly-<name>`; the list is in
`docs/agent-reference.md`). It runs `make sim-macos-shot SIM_W=1920 SIM_H=1080` and, once the mock
has answered no new GET for 2 s and the heartbeat shows a still screen (1 fps keepalive at most, or
a paused player), sends `shot` down the remote FIFO, writes the PNG and stops the simulator and the
mock. It prints the mock's 404s (an image an item lacks is a 404 on Jellyfin too, e.g. the logo of
a film without one) and any refused trigger. A cold lane builds for ~15 min first.

Signed in: `jfaccount` makes the injected token the signed-in Jellyfin account the way a real
sign-in records it (`dev::scenarios::record_jf_account`: the seat and the active roster entry,
for the user the mock's `/Users/Me` names, in memory only: that run writes no roster, so the
sign-ins kept on the machine stay as they were), so Settings shows the signed-in rows
(Favorite libraries, the trailer switch) and the rows saved to the
account, loaded from and written to the mock's configuration. A shot that writes one (a picker's
OK) changes the mock's `CONFIG` for that run only. Without `jfaccount` (a hand-armed instance
root) the session reads as signed out to Settings.

Administrator: the trigger also keeps what that `/Users/Me` says of `Policy.IsAdministrator`, and
the mock's user administers the server by default (a server's first user, the one its setup
wizard creates, is its administrator), so Settings lists Libraries before About. `MOCK_JF_ARGS=--no-admin`
starts the mock with a plain user: no Libraries, and `settings=cat-libraries` leaves the page at
once having asked nothing. Every `POST /Library/Refresh` and `POST /Items/{id}/Refresh` the mock
receives is kept in `REFRESHED` (path, raw query, status; a plain user's is refused with 403, as
Jellyfin does) and logged as `mock_jf: library refresh: POST <path>?<query> -> <status>`, which
`KEEP=1` leaves in the instance root's `mock.log`.

Seerr: Settings > Plugins > Seerr (`settings=seerr`; `settings=cat-plugins` is its category)
talks to `tests/mock_seerr.py`, which the harness does not start. Start it on a free port and arm
its address and placeholder key; the page tests the connection on opening, and the mock links its
second-page user to the Jellyfin mock's user, so the status line names a mapped user:

```sh
python3 tests/mock_seerr.py --port 0 &   # prints its port; --bad-key or --no-imageproxy for the other states
tools/litefin-shot.sh /tmp/shots/seerr.png settings=seerr seerr=http://127.0.0.1:<port> seerrkey=mock-seerr-key
```

`seerr=` and `seerrkey=` hold the connection in memory for that run only (`dev::scenarios::arm_seerr`).
The app checks the connection by itself once the Jellyfin account is up, so the rail shows Discover.
With the mock started as `--demo` the cards wear the demo library's artwork; the Seerr triggers
(`dev::scenarios::seerr_arm`) wait for that check:

```sh
python3 tests/mock_seerr.py --port 0 --demo &
S="seerr=http://127.0.0.1:<port> seerrkey=mock-seerr-key"
tools/litefin-shot.sh /tmp/shots/rail-discover.png $S heropin=0 rail=1   # Discover's label pill
tools/litefin-shot.sh /tmp/shots/discover.png $S discover=0       # the remote on the first card
tools/litefin-shot.sh /tmp/shots/in-library.png $S discover=0 seerrok      # OK on Sintel: its Jellyfin page
tools/litefin-shot.sh /tmp/shots/seerr-movie.png $S seerrtitle=movie:900103
tools/litefin-shot.sh /tmp/shots/request.png $S seerrtitle=movie:900104 seerrok   # files a request on the mock
tools/litefin-shot.sh /tmp/shots/seasons.png $S seerrtitle=tv:900202 seerrok      # the season picker
tools/litefin-shot.sh /tmp/shots/deleted.png $S seerrtitle=movie:900105   # deleted, its request completed: Request again
tools/litefin-shot.sh /tmp/shots/services.png $S detail=105 detailsec=1 uiprefs=watch_providers=1
tools/litefin-shot.sh /tmp/shots/recs.png $S detail=105 detailsec=4 uiprefs=watch_providers=1
```

Home with its hero carousel turning never comes to rest, so a rail shot over Home pins the hero
(`heropin=0`). The mock serves each image at the TMDB size its path names (`w342` posters), as
TMDB does; a larger image would push the simulator's texture set past its debug ceiling.

- `discover[=<row>]` opens Discover from Home as its rail item does; with a row, the remote goes to
  that row's first card once it has landed (rows in Litefin's order, empty ones skipped), and
  `seerrok` then presses OK on that card.
- `seerrtitle=movie:<id>|tv:<id>` opens that title's Seerr detail page from Home; `seerrok` then
  presses OK on its request control once the page is at rest (a film's Request files a request on
  the mock, a series' Request seasons opens the picker). The demo's TMDB ids are 900000 plus the
  ratingKey (900102 Sintel is in the library, 900103 Sprite Fright is not, 900105 Tears of Steel
  was and is deleted; 900201 Caminandes is partly available).
- On a detail page the Seerr recommendations are the last row: `detailsec=<n>` walks down to them,
  and `uiprefs=watch_providers=1` adds the Stream and Buy rows to the metadata table (the country is
  the locale's, `uiprefs=watch_region=<n>` picks one).

MDBList: Settings > Plugins > MDBList (`settings=mdblist`), the detail page's ratings row and the
Home hero's pills talk to `tests/mock_mdblist.py`, which the harness does not start either, and
need the demo library's provider ids, which `tests/mock_jf.py` hands out only with
`--provider-ids` (`MOCK_JF_ARGS`):

```sh
python3 tests/mock_mdblist.py --port 0 &   # prints its port; --bad-key or --rate-limit for the failures
MOCK_JF_ARGS=--provider-ids tools/litefin-shot.sh /tmp/shots/mdb-detail.png detail=105 \
  mdblist=http://127.0.0.1:<port> mdblistkey=mock-mdblist-key
```

`mdblist=` and `mdblistkey=` hold the connection in memory for that run only
(`dev::scenarios::arm_mdblist`); without `mdblist=` the run would dial MDBList itself.

Litefin's extra Home rows (`jf/home_rows.rs`) are off by default. `uiprefs=` turns the
recommendation rows on (`reco_rows=1,because_you_watched=1,reco_actors=1,reco_directors=1,reco_studios=1,reco_genres=1`,
`reco_row_count=<0-2>` for 1 to 3 per kind) and the collection rows (`collection_rows=1`, then
`trending_movies=<n>` / `trending_series=<n>`: 0 None, 1 Auto, 2 Top rated; a collection is picked on
its page). `homecollections=<id>:<name>[,...]` presets the Additional collections
(`dev::scenarios::arm_home_collections`), e.g. `homecollections=000000000c3510000000000000000000:Blender Open Movies`
(50001, the key in 13 hex digits plus 19 zeros). `MOCK_JF_ARGS=--home-rows` adds a playlist named
"Trending Movies" (the first six films) that Trending Auto finds. The pickers boot with
`settings=home-rows-trending-movies`, `home-rows-trending-series` and `home-rows-collections`.

Litefin's connection features (`jf/wol.rs`, `screens/connection.rs`) are off by default.
`uiprefs=wol_on_startup=1,wol_on_timeout=1,wol_on_discovery=1,wol_extended_wait=1` turns the
Wake-on-LAN switches on and `wolmac=<mac>` presets the Server MAC Address
(`dev::scenarios::arm_wol_mac`); use a locally administered address such as `02:00:00:00:00:01`,
which no device answers, since a switch that acts sends a real broadcast on the Mac's network.
`settings=wol-mac` boots its page. `wolwaking=<seconds>` holds the loading states' waking line up
without sending anything; with `pms-origin=http://127.0.0.1:9` (nothing answers there) Home stays
loading under it. `proxyheaders=<name>:<value>|<name>:<value>` gives the mock server reverse proxy
headers for that run (`!` before a name keeps one switched off), `settings=proxy-headers` boots
their page, and `MOCK_JF_ARGS='--expect-header <name>'` makes the mock log, per request, which of
them arrived (`mock_jf: proxy headers GET /path carried=... missing=...`, names only). `login`
boots the sign-in page, whose Proxy Headers beside Connect opens the same page alone (no category
list, no rail) for the typed address.

Who's watching, the profile PIN and the alphabet's two options (`screens/pin_pad.rs`,
`screens/library/rail.rs`) are off or at today's behaviour by default. `jfusers=<name>,<name>`
keeps more users of the mock server beside the `jfaccount` one for that run (memory only, the
injected token for each), and `jfpin=<4 digits>` gives the signed-in profile that PIN, so the app
opens on Who's watching waiting for it (the PIN itself is never logged); `SHOT_KEYS=ok` then opens
its pad, and `SHOT_KEYS="ok k:49,0"` types a 1 on it (`k:<sym>,<wcode>`, the digit's ASCII code).
`settings=cat-account` shows Require PIN for this profile and, with `jfpin=`, Change PIN.
`login uiprefs=login_layout=0` boots the Classic sign-in page. `library uiprefs=alpha_position=1`
puts the alphabet in its right-hand column, and `uiprefs=alpha_quick_jump=0` makes a letter filter
the grid (`rail=` does not reach a letter: `SHOT_KEYS` walks to one, e.g. `right right right` from
the grid's last column into the column, then `down ok`).

The Library's views, Library Thumbnails and the BlurHash placeholder (`screens/library/layout.rs`,
`jf/library_tiles.rs`, `ui/blur_card.rs`) draw today's Library and My Media by default.
`library uiprefs=library_view=<n>` opens the Library in view `n` (0 Poster, 1 Small, 2 Thumbs, 3
Banner, 4 List; `small_poster_columns`, `thumb_columns` and `banner_columns` pick each view's
Items per row), and `libgrid=<row>,<col>` focuses a card in it. `heropin=0
uiprefs=library_thumbs=<1 static, 2 dynamic>` gives My Media's tiles their random backdrops; the
mock's films and series all have one. `MOCK_JF_ARGS="--slow-images 60000" tools/litefin-shot.sh
<png> library uiprefs=disable_library_blurhash=0` holds every image a minute, so the Library is
shot still loading, each card wearing its BlurHash (the mock's 2x2 hashes, four soft corners).

Litefin's Controls and Debug rows (`app/colour_keys.rs`, `app/debug_overlay.rs`) are off or at
today's behaviour by default. `settings=cat-debug` boots the Debug page and `settings=device-info`
About > Device specifications. A colour button is a remote FIFO token, `red`, `green`, `yellow` or
`blue` (`wcode` 486 to 489); `SHOT_KEYS` sends tokens once the screen is still and shoots after it
is still again, so `uiprefs=remote_red=3 SHOT_KEYS=red` with `play=102 simvideo clocksink
autopause=at=446020` opens the subtitles menu with the red button (options in Litefin's order: 0
None, 1 Home, 2 Play / Pause, 3 subtitles, 4 audio, 5 More, 6 subtitle timing, 7 chapters, 8 Stats
for nerds, 9 show controls, 10 previous chapter, 11 next chapter, 12 Wake-on-LAN, 13 random item).
`uiprefs=debug_overlay=1,debug_overlay_width=<0-3>,debug_overlay_height=<0-3>,debug_overlay_position=<0-3>`
shows the debug overlay (positions: top left, top right, bottom left, bottom right), and `stats`
with `uiprefs=hud_mode=1,hud_position=<0-3>` Stats for nerds compact in a corner (top right, top
left, bottom right, bottom left).

Litefin's Image Quality, Time Source, screensaver and fallback font rows are at today's behaviour
by default. `uiprefs=image_quality=<0-7>` picks a preset (0 Low, 2 Medium, 7 Original), and
`details_image_quality=<0-8>` / `hero_image_quality=<0-8>` the two overrides (0 Default, then the
presets); the mock scales each image to the size asked, so Low reads soft on Home's hero and
`detail=105` (`heropin=0` keeps Home's hero still for the capture). Very High and above trip the
render set's 64 MiB ceiling in a Retina capture, whose 3840x2160 drawable makes the frame cache
33 MB where the TV's is 8 MB (a debug assert, and no frame at rest); a 1:1 drawable
(`SIM_W=960 SIM_H=540` in a copy of this script) measures Original at about 44 MB on Home and
`detail=105`, texture pool 35 MB of 44 MiB. `uiprefs=time_source=1` reads the clock from the server and
`MOCK_JF_ARGS='--utc-offset 5400'` sets the mock's clock 90 minutes ahead, so the rail clock moves
off the Mac's; `timezone_offset=<n>` picks a zone (0 Automatic, 16 UTC+01:00). The screensaver's
shortest Display time is a minute: `uiprefs=screensaver_delay=1,screensaver_style=<0-2>` (Backdrop,
Logo, Black) with `screensaverms=<ms>` puts it up that long after the last input instead
(`app::screensaver`, a dev trigger), and `SHOT_KEYS` takes it away again.
`MOCK_JF_ARGS='--fallback-font pkg/fonts/subs/NotoSansThai-Bold.ttf --retitle 105=<Thai text>'`
serves a fallback font and gives `detail=105` a title the bundled faces lack; `settings=fallback-font`
boots the font's page, and `fallbackfont=<file name>` picks one (`dev::scenarios::arm_fallback_font`).

Knobs: `SHOT_QUIET_S` (2), `SHOT_AFTER_S` (4, earliest capture), `SHOT_TIMEOUT_S` (180),
`KEEP=1` keeps the instance root (events log, `mock.log`, `sim.out`), `SHOT_KEYS` (remote FIFO
tokens sent before the shot), `SHOT_MAX_FPS` (1; 3 for a shot of Stats for nerds or the debug
overlay, which repaint at up to 2 Hz), `MOCK_JF_ARGS` adds options to
the mock (`--no-admin`, `--provider-ids`, `--card-badges`, `--versions`, `--home-rows`, `--expect-header <name>`, `--utc-offset <s>`,
`--fallback-font <path>`, `--retitle <rk>=<name>`). `NJ_LOCALE` passes through. `SHOT_STRICT=1` fails a run
whose trigger was refused or gave up, `SHOT_EXPECT` one whose event log lacks a line given, and
`SHOT_SIM=<binary>` runs a simulator already built, such as `make screenshots-sim`'s, which has no fps
counter.

Traps:

- The digit in the top-right corner is the `sim-macos` build's fps counter (the `devtools`
  feature), not UI. `NJ_RENDER_SCALE` would hide it, but a 2x readback on a loaded machine trips the
  main-thread hang watchdog and aborts, so the harness renders at 1x.
- The app's own settled capture (`NJ_SHOT_SETTLE`) is not used: it counts only screen work, so on
  a loaded machine a page still waiting for the mock reads as at rest and comes out empty.
- On a loaded machine the capture's readback can pass the 2 s main-thread hang watchdog, which
  aborts the simulator and leaves an empty frame: add `guard=log` (it downgrades the watchdog to a
  log line) to any shot that comes back empty with `main-thread hang fatal` in the events log.
- Simulator shots are layout and focus evidence; text rasterization and the video plane are TV
  questions.

## ratingKeys

The mock mints each GUID as the key in 13 hex digits plus 19 zeros, and the app interns a GUID to
its first 13 hex digits, so the keys are mock_pms's and `tests/screenshots/scenes.json`'s.

| What | Keys |
|---|---|
| Movies (catalog order) | 101 Spring, 102 Sintel (the real film, resume 49 %, the hero), 103 Sprite Fright, 104 Charge, 105 Tears of Steel (cast with portraits), 106 Cosmos Laundromat, 107 Big Buck Bunny, 108 Elephants Dream, 109 Nosferatu, 110 Metropolis, 112 The General, 113 Sherlock Jr., ..., 127 Seder-Masochism |
| Series | 201 Caminandes (3 episodes, Next Up S1E3), 202 Sherlock Holmes (cast), 203 Hubblecast |
| Season, episode | season = series * 10 + n (2011); episode = season * 1000 + n (2011003 Llamigos) |
| Collections | 50001 Blender Open Movies, 50002 Silent Classics, 50003 Empty Collection, 50004.. name-fitting cases; open one with `collection=50001` |
| People | 70000 + id: 70008 Derek de Lint (first actor of 105), 70032 Buster Keaton; search them with `/Persons` |
| Libraries | 1 Movies, 2 TV Shows |

Clear logos: 101, 102, 103 only. Films without a backdrop (110, 112, 113 and others) fall back to
their poster's BlurHash for the ambient wash.

Scores and favourites: the demo catalog states no scores and marks no favourite, so the card
rating and favourite badges have nothing to show until `MOCK_JF_ARGS=--card-badges`: every title
then carries `CommunityRating` and `CriticRating` (fixed ones from its ratingKey), and the Favorites
page's pinned set (`FAVOURITE_RKS` in `tests/mock_jf.py`) wears `UserData.IsFavorite`.

Versions: the demo lists one version of everything, so the cards' version count (Show Version
Counts) has nothing to show until `MOCK_JF_ARGS=--versions`: every film and episode then lists its
`MediaSourceCount`, and 104 Charge two versions.

## What the demo serves

`/UserViews`, `/Items` (ParentId of a view, series, season or BoxSet; Ids, PersonIds, StudioIds,
searchTerm, GenreIds/Genres, NameStartsWith, Filters, SortBy/SortOrder, StartIndex/Limit), `/Items/{id}`,
`/Items/Latest`, `/Items/Filters2`, `/Items/{id}/Similar`, `/UserItems/Resume`, `/Shows/NextUp`,
`/Shows/{id}/Seasons|Episodes` (a missing Caminandes S1E4, `LocationType: Virtual`, while
`DisplayMissingEpisodes` is on), `/Persons`, `/Genres` (ParentId), `/Playlists/{id}/Items` (the
`--home-rows` playlist), `/MediaSegments` (intro and
credits for 2011002 only), PlaybackInfo, and `/Items/{id}/Images/{Primary|Backdrop|Logo|Thumb}[/{index}]`
fitted inside `maxWidth`/`maxHeight` (never upscaled; `format=Png` honoured), person portraits,
BoxSet composites, and library and genre tiles (a library's newest arrival's backdrop, a genre's
first film's). `/Videos/{id}/stream`
serves the Sintel file and the stand-in episodes with Range support. Sign-in, `/Users/Me` (user
"Demo", an administrator unless `--no-admin`), configuration, cultures and playback reports are the synthetic mock's. The configuration
applies as the server applies it: `/UserViews` follows `OrderedViews` and leaves out
`MyMediaExcludes` (unless `includeHidden=true`), `/UserViews/GroupingOptions` lists the groupable
libraries (grouping itself is not emulated), `/Items/Latest` follows `IsPlayed`, else
`HidePlayedInLatest`, and an unscoped one leaves out `LatestItemsExcludes`; every POSTed
configuration is kept in order (`POSTED`) beside the live one, and the log names the keys each one
changed (`mock_jf: configuration changed: ...`). `--config '<json>'` starts the mock from another
configuration (`'{"DisplayMissingEpisodes": true}'` lists the missing episode). Writes (watched,
resume point, favourite) are acknowledged and forgotten, so every run starts from the catalog's
pinned state. The app requests no user image, so none is served. Without `--demo` the synthetic
library is unchanged.

Stand-ins: the demo library has no portraits, so each actor wears a Blender film poster (computer
drawn, so no real person's likeness carries another's name), dealt round by person id; directors
and writers have none. A person's biography only lists their credits in the demo library, and only
Derek de Lint and Buster Keaton carry a (public-record) birth date. Nosferatu (109) and The Cabinet
of Dr. Caligari carry their original-language titles. Hubblecast's first episode is watched on
this mock alone, so Next Up has an unstarted episode. BlurHashes are 2x2 hashes of each image's
corner averages.

## Licences

Everything served comes from `tests/demo_library/assets.json`, which pins each source's URL,
sha256, licence and attribution: 62 CC BY 4.0, 17 public domain, 8 CC BY 3.0, 3 CC0 1.0 (the
Blender Studio films and artwork, ESA/Hubble, public-domain silent films and posters). The credits
table is `docs/screenshots/CREDITS.md` (`python3 tools/demo_library.py credits` rewrites it).
The stand-in portraits, BoxSet composites and BlurHashes are derived from those same files under their licences. Screenshots
made here show real titles: keep them out of committed fixtures.

## Reference shots

| `docs/litefin-ref/` | Command |
|---|---|
| `home.png`, `readme-hero.jpg`, `sidebar.png` | `heropin=0` |
| `details.png` | `detail=105` (film), `detail=109` (original title, studio, added date), `detail=201` (series) |
| `library.png`, `genres.png` | `library=0` (shelves), `library=0 libgrid=0,2` (the All grid) |
| `player-osd.png` | `play=102 simvideo clocksink autopause=at=446020`, `menu=0` for the audio menu |
