# ui/: the shared UI system (read before touching any screen)

Screens (`../screens/CLAUDE.md`) are compositions of the tokens and components here. `mod.rs` maps the modules and each file's
`//!` doc is the authority on it: read it before a change, write one for a new module, keep no per-file table. JellyRust's own
text; to merge upstream's, `docs/litefin-fork.md`. `docs/litefin-look.md` is the look. Read `docs/litefin-viewer-look.md`
before using or adding a colour, corner, button style, icon, text size or page left edge: the viewer's settings change them.

## The four rules

1. **Never write a raw colour literal.** Use a role from `theme.rs`. None fits: add one with a doc line saying what it is for,
   resolving to an existing palette stop or to a new exact 8-bit code (`rgb8`). Two roles on one stop stay two, so retuning
   the focus fill does not restyle titles. An overlay is a weight, `with_a(WHITE, a)`, never a new hue.
2. **Never write a raw text size.** Pass a `theme::size` rung; a new role gets a documented one in
   `rust-modules/gfx/src/gfx/tokens.rs`. `CAPTION` 24 is the couch legibility floor for content. `MICRO` 22 is only for
   one-line de-emphasized labels, `DIAGNOSTIC` 20 only for `app::diagnostics` and the debug overlay. A hero blurb is `LABEL`
   26 (`ui::hero_synopsis`). Add no third carve-out beside `HUD_TITLE_SZ` and the subtitle caption.
3. **Never hand-place text with a magic y** (`y - sz*0.58`): a descender mis-centers it. Use `Label` (one run), `TextView`
   (wrapped), or derive y from `text::text_vcenter_y` / `text::text_cap_band`.
4. **Improve a component before forking one** (a builder method, a style variant). When nothing here is close, build the
   missing piece here as a finished, reusable `View`, not as a `draw_*` in one screen.

## The layer rule

- `ui/` names `nj_gfx::{gfx,text}`, `nj_platform::i18n`, `nj_base::{paths,task,tile}` and `nj_machine`, never an application
  type. `appkit/`, the widgets several screens share, may also name `stores/`, catalog types, `player/` and `route/`, never
  `screens/` or `app/`. `stores/` never names `screens/`.
- `ci/check-deps.sh` and `ci/check-module-layers.py` gate this (`docs/module-layers.md`). A green `module-cycle: ok` is no
  permission: it passes a new `ui` -> `screens`/`app` reference between modules already on the cycle.
- Code here that wants `crate::catalog` or `crate::browse` belongs in `screens/`. A widget takes facts about a row as plain
  values the caller fills (`ui::tile::TileFacts`, a server as its raw `u16`). Never `impl ui::Trait for <catalog type>` in a
  third layer: the orphan rule forbids it once the crates split.

## State and frames

- State has one owner in `App`'s tree; machines talk through typed events and never write each other's state. Focus lives in
  `Input`'s `FocusEngine` alone, screens keep no copy. `mod.rs` cites the design record, `docs/ui-restructure-spec-v4.md`.
- One navigation commit per frame, with `MAX_STEPS_POST` (64) reserved so a key that opens a page mounts it in the same frame.
  An overrun is carried over (`carried=` in the heartbeat), never dropped.
- `fx.invalidate(provenance)` notes damage at once; a worker's only door is `present::wake_from_worker()`. Take time from
  `Tick` and text widths from the injected `Measure`, never from a free function: recordings must replay.
- **A frame never waits on storage or a synchronous LS2 call.** Read a cache, queue work on `storage_worker`, observe it land
  on the frame thread, and call `idle::invalidate()` only when visible content changed. An exception goes through
  `task::allow_blocking` with its reason, never in a tick. Tests panic on a violation; `threadcheck` builds abort, also on a
  main-thread stall of 2000 ms, unless `/tmp/nativejelly-guard` holds `log` at launch (`docs/agent-reference.md`).

## Localization and shared reading layout

- App text comes from typed `i18n::msg` accessors; leave protocol identifiers and server metadata untouched. **App-owned text
  never elides** in any language in `i18n::SHIPPED` (en, es, pl, be, ru); server and user text may, and is marked with the
  `server_*` builders. Text that does not fit gets a `*.short` key (a trailing value) or a shorter translation, never a
  smaller size or kerning. A screen with a `TableView` tests its real builder with `TableView::app_fit_failures`. Read
  `docs/litefin-text-fit.md` before fixing or testing a fit.
- A tile's label belongs to its card, not the safe area: `card_row::place_label` keeps it no wider than the card and judges it
  where the tile will REST (`CardRow::settle_lag`), so a glide does not re-elide it each frame.

## Product idiom

Owner verdicts: do not reopen them in a design pass. The reference clients list capabilities, they are not mockups.

1. **Menus are popovers, never full-screen sheets**: a `popover.rs` container with a `TableView`, anchored near its trigger. A
   menu never opens focused on a destructive action: tag it `Row::destructive(true)`, open with `TableView::open_sections`.
2. **Clickable text marks are ALL CAPS**, against sentence case elsewhere: caps say "pressable". Use `text_view::more_mark()`,
   never a literal. A tab pill reading "More" is a pill, not a mark.
3. **Transport must work from the remote keys**, whatever the OSD shows (ours has Rewind, Play and Forward). Previous/Next
   episode are queue navigation, independent of automatic Up Next, never FF/REW.
4. **Failure read-outs are never red**: bold `size::TITLE` in `theme::text_secondary()`. Every page shares the placement of
   `StatusOverlay::page` (verdict at `FULL_ANCHOR_TOP`, reason and actions under it, a 112 px glyph above).
5. **Focus, hover and selected states come from `docs/litefin-look.md`**, never from your own judgement or a new primitive.

- **A crumb says where BACK goes.** Every Settings-family route draws it above the title (`RouteLayout::draw_narrative`);
  `None` means BACK leads nowhere inside the app. No route or `DocumentReader` draws "Press BACK": a `KeyHint` is for a
  read-only alert panel, or for a key the page gives no other sign of (the trailer's "Full screen").
- **Card marks are one vocabulary, `PosterMark`**: a check is finished, a resume bar is progress wherever there is some,
  never-started wears nothing. None wears a play mark. Only a Continue Watching card plays on OK, any other opens its page.

## Gotchas that bite

- **`Label` and `Button` hold a non-owning `*const c_char`.** Bind the `CString` to a `let` that outlives the draw, or you
  draw freed memory. `TextView` borrows a `&str` and is safe.
- **Glass, dims, dither, shaders**: read `docs/litefin-glass-rules.md` first. A panel stands on `widgets::panel_ground` and
  never blurs, a dim is drawn, not multiplied into the source, and shader coordinates are `highp` (Mali).
- Card focus is `widgets::focus_ring` plus the pop, and the focused tile draws last, over its neighbours. The shader's own
  ring and glow answer only to the `focus: f32` scalar: they have no colour to tokenize.
- Below the detail hero, change a section's `block_h` or `section_gap`, never a Y. A shelf already reserves its label band:
  `consts::UNDER_LABEL_AIR` follows it, not `SECTION_GAP`.
- Home's `Backdrop` fades each layer by its own alpha, never through the cascade `p.alpha()`, or art and wash fade as one
  object. Do not wrap `appkit::player_hud` or the subtitle renderer in a `View` (`docs/ui-system-migration.md` section D).
- **Cull a long scrolling document, clip only a bounded panel.** `Painter::clip`/`clip_clear` is global GL state, paired
  inside the frame. A `DrawFrame`'s `f.clip(p, rect)` restores itself and clips the pointer stops too.

## When you're done

1. `make check`. A change to focus navigation, hit-testing or shelf motion gets a host test.
2. A test that touches the server registry, a global store or the frame gate (anything that animates) takes
   `testlock::serial()`. A new global store calls `testlock::assert_held`; never add a retry. A bare `std::thread::spawn` in a
   test calls `testlock::adopt_current_thread()` first, or the damage it raises is dropped.
3. **Anything that ANIMATES owes two tests**; neither gate sees the other's failure. Host: it reports while it runs and goes
   quiet at rest (pattern: `machine/src/idle.rs`, `ui/xfade.rs`). Device: an `fps_floor` scene, plus an `fps_ceiling` if its
   screen settles: an over-reporting animator passes every floor and costs ~38 points of a core.
4. `make` (ARM) stays green. No host test draws a pixel: look at `tools/capture-screen.sh out.png DISPLAY|GRAPHIC`.
