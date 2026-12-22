# Glass, dim, dither and shader precision: the rules

Read before touching a popover's ground, a modal dim or scrim, a page frozen under a popover, a backdrop blur, a
dither or a fragment shader. Each rule was measured on the TV and has a cheaper-looking wrong answer that was tried
first. The measurements are in `liquid-glass.md` and `glass-hardware-budget.md`.

- **No product surface blurs a live backdrop.** Litefin's rail and clock are flat, and source-grep tests
  (`ui/widgets_glass_budget_tests.rs`) keep the blur path out of the rail and every panel. If a surface ever needs one,
  call `Glass::DYNAMIC_BACKDROP.backdrop` from its normal `Painter` draw and do not prepare, invalidate, check for
  modals or skip a source pass around it: `ui::frame::backdrop` owns layer order, occlusion and damage.
- **A popover panel stands on `widgets::panel_ground`**: the 15x8 underlay field the modal dim latched, windowed to the
  panel's rect and held under `PANEL_LUMA_MAX`. It never frosts a blur of its own.
- **A modal's dim is drawn, never multiplied into the source.** Dimming the source destroys the modulation the frost
  is layered over, so the panel arrives flat however dense the material is.
- **The scrim is part of the page**, paired by the container (`Screen::scrim`, `ModalStack::draw_scrims`). Drawn with
  the panel it reaches the frame but not the snapshot, and the panel's ground comes out brighter than the screen
  around it.
- **A dim's ink is the page's own light, not black.** A surface names a role (`theme::underlay::DIM_COMPACT`,
  `DIM_PANEL`, ...); a test greps for a literal.
- **Freezing the host page is a separate opt-in**: `Popover::caching_host()`, or an owned surface's `Style`. The page's
  draw still runs, so layout, hit rects and texture uploads are untouched; only the fill is refused, at
  `gfx::culled`. Never freeze a page over the video plane: GL cannot read it back.
- **There is one dither, and only slow fields take it.** An 8-bit framebuffer turned a 700-row column of Settings over
  Home into four levels. A program whose ramp is a blur or a whole-screen wash is built with `gfx::glsl_dithered!`
  (`shaders/dither.glsl`). The per-rect `fs_src` and `fs_shadow` must not be: that cost the hero paging scene
  57 -> 50 fps for a branch that answered "no" on every draw.
- **`gfx::dither_for_field` tests area only.** A field dithers whenever it is drawn, moving or not. Every attempt to
  switch it off during motion showed bands while something moved.
- **Arithmetic on pixel or texture coordinates is `highp`, colour stays `mediump`.** The TV's Mali interpolates `mediump`
  varyings in fp16, which dashes 1 px edges and shifts texels on wide quads. The full reason is the PRECISION note in
  `rust-modules/gfx/src/shaders/fs_src.frag`.
