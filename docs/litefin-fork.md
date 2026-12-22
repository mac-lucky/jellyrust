# JellyRust: rules for this fork

JellyRust is our fork of sostk/native-jelly (Native Jelly, itself a fork of PlxNative),
rebranded and reskinned to look like Litefin as the household runs it. This file holds our rules.
CLAUDE.md, AGENTS.md, `.agents/` and `.claude/` are upstream's: leave them alone beyond the app id
and name they spell, so rebases stay small. The nested guides (`rust-modules/src/*/CLAUDE.md`) carry
one JellyRust pointer line each and nothing else of ours: a rule of this fork goes here or in a
`docs/litefin-*.md` file. Upstream's agent rules still apply to the code: no raw
colour literals, theme::size rungs only, one focus engine, layer gates, and two tests for anything
that animates. Their "owner verdicts" (ALL CAPS marks, no transport buttons, amber marks, nothing
filled by rank) give way where Litefin's look says otherwise.

- Identity: app id `com.macluckylab.jellyrust` (stable), `.debug` and `.nightly` flavours, vendor
  `macluckylab`, title `JellyRust`. The ids live in `ci/install-identities.json` and
  `APPID_STABLE`/`paths::STABLE_APP_ID` (`ci/flavor.py --selftest` checks they agree). The storage
  helper is `<app id>.storage` with DB8 kind `<app id>.storage:1`. DB8 object ids are global on a
  TV, so ours are `jrstate.*`, never upstream's `njstate.*`/`plxstate.*`
  (`build_support/install_identities.rs` refuses those).
- Kept from upstream on purpose, because no user sees them: the `nativejelly` binary and
  `nativejelly-storage` helper names, crate names, `/tmp/nativejelly-*` trigger files, `NJ_*` env
  vars and `tools/nativejelly-*`. `site/` is upstream's nativejelly.com website and is not
  published from here.
- Remotes: `origin` is GitHub `mac-lucky/jellyrust` (public). `upstream` is sostk, fetch only.
  Actions runs upstream's `ci.yml` and `simulators.yml` on every push and PR, and `release.yml`
  on dispatch (it bumps the version, pushes the bump and tag to `main`, builds and publishes;
  it needs `docs/release-notes/vX.Y.Z.md` and
  `docs/release-audits/vX.Y.Z.md` for the new version first). `nightly.yml`, `pages.yml` and
  `ci-metrics.yml` are disabled in the repo settings, not deleted, so upstream merges stay small.
  The simulator job does not replay upstream's recordings in `tests/fixtures/replay/`: they walk
  screens the Litefin look replaced. The files stay, as unit-test inputs.
- Homebrew Channel listing: `docs/webosbrew-package.yml`, submitted as
  `packages/com.macluckylab.jellyrust.yml` on `main` of the `mac-lucky/apps-repo` fork (that
  branch is the head of webosbrew/apps-repo#280, beside the IPTV app). Change both together;
  its screenshots are `docs/screenshots/jellyrust/`, pinned to the release tag.
- Branch `main` carries everything and is public: never rewrite or force-push it. Sync upstream with
  `git fetch upstream && git merge upstream/main`, then `make check` and fresh sim screenshots.
  Expect conflicts where upstream touches the id or name, and modify/delete conflicts wherever it
  touches the telemetry code this fork deleted (`rust-modules/src/telemetry/`,
  `rust-modules/src/diag/`, the consent screens, `src/sentry_context.c`, Sentry Native's build):
  keep the deletion (`git rm`), and port by hand only a change that also matters outside
  telemetry. `player/report.rs` stays, cut down to the playback attempt counter.
- Credits: `CONTRIBUTORS.md` and the About page (`settings.about.body`, all five locales) list the
  maintainer, the upstream authors (from `git shortlog -sn upstream/main`, names only) and the
  Litefin design credit; keep the two in step. The GPL notices of Native Jelly and PlxNative stay.
- Look spec: `docs/litefin-look.md`. Reference shots: `docs/litefin-ref/`, downscaled to
  1920x1080, so the spec's "halve the coordinates" note no longer applies. UI map and slice
  ownership: `docs/litefin-map.md`.
- No telemetry: this fork deleted upstream's crash reporting (Sentry, including the Sentry Native
  `sentry-crash` handler), product analytics (PostHog), the report queue and the consent screens.
  Never bring any of it back in a merge. The local crash log (`src/crashtrace.c`,
  `nativejelly-crash.log`, `tools/crash-report.sh`) and the event log stay (Settings > Debug > Enable
  debug logs, on by default, stops the app's own lines; the C writers and the boot lines before the
  session is read still write, and every launch starts the file afresh). plex.tv and Plex's
  metadata provider are never dialled (`catalog/account.rs` loopback guard, `catalog/discover.rs`).
  The network peers are the household's Jellyfin server and, once someone sets it up in Settings >
  Plugins > Seerr, their Seerr server, plus TMDB's image host when that server does not proxy
  images (`docs/seerr.md`), and, once someone turns it on in Settings > Plugins > MDBList,
  MDBList's API (`api.mdblist.com`, `docs/mdblist.md`). Seerr and MDBList are reached directly, not
  through Litefin's or the MDBList Ratings Jellyfin server plugin. With a Wake-on-LAN switch on
  (Settings > Display) the app also broadcasts a magic packet on the local network (`jf/wol.rs`);
  a server's reverse proxy headers (Settings > Account) go to that server's origin alone, and
  over plain http only once its unencrypted connection is allowed (`net/src/net/proxy_headers.rs`).
- Gate: `make check` (machine-wide lock, ~10 min cold). Inner loop: `make test-fast T=<filter>`.
  ARM build: `make`.
- Parallel work runs in lanes, i.e. git worktrees under `~/.cache/nativejelly/lanes/<slice>`, one
  branch per slice; the lead merges them into `main`. Never `make disk-watch` (it installs a
  LaunchAgent).
- Install (debug flavour, its own app beside any other): `make ipk`, then install the ipk with the
  owner's Homebrew Channel installer, which lives outside this repo. Stable,
  once the owner approves: `make FLAVOR=stable RELEASE=1 ipk`. A new id is a new app: it does not
  inherit the sign-in or data of any `com.sostk.nativejelly*` install.
- Never type a password into the app from a harness or a script: sign in with Quick Connect. The
  sign-in page keeps its typed text and keys out of the event log, the debug overlay and the
  recorder (`app::bridge::secret_text_entry`), but the app logs keys and typed text to `/tmp` on
  every other page, and a script's own command line and transcript are not the app's to scrub.
- Sim screenshots against the household server: the owner signs in once through Quick Connect.
  Never press OK on Continue Watching against the live server (it writes watch state). Never read
  or print the `nativejelly-token` file or any stored session.

## Where upstream's nested guides do not hold here

`ui/CLAUDE.md`, and `screens/CLAUDE.md` behind it:

- Colours, corners, text sizes and the page's left edge follow the viewer's settings:
  `docs/litefin-viewer-look.md`.
- The player OSD has Rewind, Play and Forward (`appkit/player_hud.rs`), against "no transport row".
- No card wears a play mark and the resume bar is the accent, not amber. The press rule stands: a
  Continue Watching card plays on OK, any other card opens its page.
- Five languages ship, Polish included (`i18n::SHIPPED`). The consent screens and the `Consent` owner are
  gone with the telemetry.
- In a test, a thread started with a bare `std::thread::spawn` calls `testlock::adopt_current_thread()`
  first, or the damage it raises is dropped while a test holds `testlock::serial()`
  (`machine/src/idle.rs`, "Under `cargo test`").

`player/CLAUDE.md`:

- fMP4 HLS (Settings > Playback): ask for a map's `#EXT-X-MAP` section only AFTER its first segment's
  body (`ff::hls_body_then_section`). Jellyfin writes it per encode, so asking first starts a second
  encode at 0:00. That profile asks for H.264 alone; no HEVC is demuxed there. Segments stay 2 s: the
  reserve budgets in `abr/` are written for that.
- Previews, Ghost Mode and Local Intros report nothing to the server, their stops included. The one gate
  is `route::reports_withheld` (`docs/jellyfin-playback.md`).
- Whether a Dolby Vision node is emitted is `catalog::capabilities::dv_capability`'s answer, which a force
  state in Settings > Playback overrides. Never read the boot probe directly.
- A retry of the same item calls `reset_subtitle_keeping_secondary`, a new item `reset_subtitle`
  (`docs/text-subtitles.md`).
- A film open at an app switch plays on return, even one paused just before (the owner's rule); a
  television switched off meanwhile brings it back paused ("App-switch lifecycle" in
  `docs/agent-reference.md`).

`catalog/CLAUDE.md`:

- There is no `PUT /library/parts`: a track pick goes in the PlaybackInfo ask, and the server remembers
  what the progress reports name. Send subtitle index -1 only for an Off somebody chose, or the server
  serves Off for that film on every client (`docs/jellyfin-playback.md`, "Remembered tracks").
- A conversion can be made to burn subtitles: Subtitle delivery and PGS subtitle engine in Settings >
  Subtitles (same document, "Subtitles").
- Seerr's stored key is the one credential decided outside `catalog::grant`
  (`seerr::store::asks_consent`); it still mints through `grant::mint_seerr`. A new credential path asks
  `grant`, never the policy.
