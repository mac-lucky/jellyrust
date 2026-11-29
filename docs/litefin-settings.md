# Litefin settings against JellyRust

Every user setting Litefin's Settings page renders, in Litefin's category order, with what
JellyRust does with it today. It is the work list for making JellyRust's Settings cover what the
household can change in Litefin.

Source: `MoazSalem/litefin`, branch `development` at `b8532be8` (committed 2026-11-26), fetched
2026-11-26. Files read in full: `src/pages/settings/SettingsPage.js` (category order),
`src/pages/settings/tabs/*.js` (all sixteen tabs), `controllers/SettingsDropdownConfig.js`,
`modals/ThemeColorModal.js`, `AudioFallbackModal.js`, `FavoriteLanguagesModal.js`,
`LoaderStyleModal.js`, `CustomCollectionsModal.js`, `src/utils/PlayerSettings.js` (`DEFAULTS`),
`src/ui/LayoutManager.js`, `src/utils/{HomeLayoutManager,SidebarLayoutManager,TasteRecommendations,
HomeRowPrefetch,LanguageManager,ImageService,CardRenderer,WatchProviders}.js`, the five plugins
under `src/plugins/installed/` and `src/plugins/PluginManager.js`. Labels a tab renders without an
English fallback were resolved through `src/locales/en-us.json`. No file was unreachable. Litefin
is MPL-2.0: this file copies setting names, values and defaults, not code.

How to read the columns:

- **Key** is the browser storage key. `player:*` keys are `PlayerSettings` fields (stored under
  that prefix); `plugin:enabled:<id>` is a plugin toggle.
- **Litefin default** is what Litefin does with the key unset: `PlayerSettings` `DEFAULTS` for
  `player:*`, the `LayoutManager` getter for `litefin:*`, the card renderer for card badges. Where
  the tab's own fallback disagrees, the effective value is given and the list at the end of the
  intro names the disagreement.
- **Household** is the value in the household's Litefin export (kept outside this repo), `-` when
  the export does not set the key, so the Litefin default is in effect.
- **JellyRust** is exactly one status. Paths are relative to `rust-modules/src` (or `rust-modules/`
  for `gfx/`).
  - `exists: <where>` a JellyRust setting already does this.
  - `fixed: <value> (<file>)` JellyRust hard-codes the behaviour and the catalogue proposes to keep
    it: the setting only restyles a variant JellyRust draws one way (colour, shape, size, motion),
    the TV fixes it, or JellyRust lacks the thing and the household runs it off.
  - `new: S1` time format. `new: S2` a Jellyfin server-side `UserConfiguration` field.
    `new: S3` a Display, Layout, Home, Details or Sidebar choice over code JellyRust has (it
    changes what is shown, how much, in which order, or how focus behaves). `new: S4` the same for
    OSD, Player, Subtitles, Performance and Controls. `new: S5` Seerr, `new: S6` MDBList, `new: S7`
    the admin Libraries tab, `new: S8` the Details page's Seerr rows (the seerr-discover slice,
    over S5's client), `new: S9` accent colour and rounded corners (the theme-accent slice;
    both exist now), `new: S10` theme modes and the signature accent that only they carry (the
    theme-modes slice; its dark modes exist now), `new: S10b` the light theme modes (the
    theme-light slice; they exist now). `(today: ...)` after an S tag says what JellyRust does now.
  - `feature: <name>` the setting needs drawing or behaviour JellyRust does not have; settings of
    one feature share the name (see Feature groups). A setting whose other values need new
    drawing is a feature even when JellyRust already draws the household's value.
  - `out: owner` excluded by the owner: Backup & restore, the Litefin server plugin's merged
    rows and its batch Home endpoint, anime markers (filler/canon and subbed/dubbed badges), the
    Home Screen Sections plugin.
    Litefin at this commit renders no Trakt setting.
  - `none: <reason>` the setting has no meaning in JellyRust.

Where Litefin's tab and its runtime disagree on a default (the table gives the runtime value):
Skip forward length (tab 30 s, `DEFAULTS` 10 s); Hide Favorite / Info / Back Button (tab off,
`DEFAULTS` on for a TV); Swap Episode Title & Subtitle (tab on, card renderer off); Loading
Indicator Style (tab Pulsing Dots, `LayoutManager` Rotating Ring); Buffer Gate (tab 0.3 s,
`DEFAULTS` 10, which is not one of the tab's choices); Shadow Opacity (slider 100, `DEFAULTS` 20);
PGS HDR Opacity (slider 70, `DEFAULTS` 80); Outline and Shadow Thickness (sliders 0.4 and 0.3,
`DEFAULTS` 1.0); Max Streaming Bitrate (tab Auto, `DEFAULTS` 120 Mbps).

Keys in the household export that are not settings rows: `litefin:serverUrl`,
`litefin:serverNames`, `jellyfin-player-volume`, `serverPlugin:available:intro-skipper` (a probe
cache). JellyRust settings with no Litefin counterpart: Back on Home, Unencrypted connections,
Default audio track, Dubbing and voice-over, Previous/Next buttons, Play trailers automatically.

## 1. Display

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| App Language | `app_language` | Litefin's UI languages | `en-us` | `pl` | exists: Settings > System > Language (be, en, es, pl, ru) |
| Favorite Languages (modal) | `pref:favoriteLanguages` | any set of languages | all languages | - | exists: Settings > Display > Favorite languages, leading the page (a switch per language of the server's culture list, saved on this TV in pick order, `screens/preferences/favorite_languages.rs`; the row reads the count or All languages). While it is not empty, Litefin's favourites view (`metadata::favorites_view`): the account and fallback language pickers list No preference, the favourites and the checked language, and the player's Audio tab and Secondary subtitles page their tracks and the playing one, each in the list's own order, with a last Show all (N) row that lists every entry and turns into Favorite languages only (`screens/preferences/picker.rs`, `appkit/track_menu.rs`). The Subtitles root adds them to the languages it lists on the root (after the play's preference and the audio and current subtitle languages), every other language staying behind its Other languages row, JellyRust's own Show all |
| Display Scale | `pref:displayScale` | auto, 0.67, 0.75, 0.8, 0.85, 0.9, 0.95, 1, 1.05, 1.1, 1.15, 1.2 | auto (1.0 on a TV) | - | none: JellyRust draws a fixed 1920x1080 native surface |
| Fullscreen Mode (Android only) | - | on, off | - | - | none: Android only |
| Text scale | `litefin:textScale` | 0.8 to 1.4 in 0.05 steps | 1.0 | - | exists: Settings > Display > Text scale (80% to 140% in Litefin's 0.05 steps, Normal (100%) the default and every build before it: every app text rung is drawn and measured at the scaled size, rounded to a whole pixel, with the line heights the text stack reports, and the faces, glyph textures and measure memos key on it, `gfx/src/text.rs` `scaled`, published with the look, `ui/theme.rs` `publish_look`; Litefin's rem scaling also grows paddings, icons and boxes, JellyRust scales type alone, so a band a layout fixes keeps its height; the subtitle caption, which its own size settings set, and the diagnostics overlay keep their sizes) |
| Layout Direction | `layout_direction` | auto, ltr, rtl | auto | - | none: no right-to-left locale ships and the text stack has no RTL |
| App Font | `litefin:uiFont` | poppins, system, fallback-font, noto-arabic, roboto, google, typewriter, print, console, cursive, casual, smallcaps, silkscreen, space-grotesk, retrotech, kitty, inter, proxima, baloo, poiret-one, zen-kaku-gothic-new, opendyslexic, atkinson, manrope | default (Poppins) | - | fixed: Poppins (`pkg/appfont.ttf`, `gfx/src/text.rs`) |
| Jellyfin Fallback Font File | `pref:jellyfinFallbackFont` | the server's fallback font files | none | - | exists: Settings > Display > Jellyfin fallback font file (a page: None, then the server's fallback font files by name, `/FallbackFont/Fonts`, `screens/fallback_font.rs`; the pick is downloaded once, off the frame thread, into a persistent folder per server beside the image cache's, not the RAM-backed runtime directory, so it outlives a reboot, and picking another drops it; it joins the text chain after the bundled faces and before the TV's DroidSansFallback, `jf/fallback_font.rs`, `gfx/src/text.rs` `Link::Server`; a file the server does not have, whose cmap does not parse, a WOFF2 among them, or that FreeType cannot open is refused with the reason logged) |
| Icon Style | `pref:iconStyle` | default, material3 | default | - | exists: Settings > Display > Icon style (Default, JellyRust's own set and every build before it; Material 3, Material Symbols Rounded for the rail's items, the Settings categories and the detail and player controls, `ui/icons.rs` `material`, `assets/icons/material/`; a mark with no Material counterpart keeps its own; Litefin's material3 set mixes in Remix, Streamline and Siemens marks, JellyRust's is Material Symbols throughout) |
| Icon Variant Preference | `pref:iconVariant` | dynamic, outlined, filled | dynamic | - | exists: Settings > Display > Icon variant (Dynamic, the default and every build before it: the outline at rest and the filled cut when current or focused; Always outlined and Always filled pin one face of every pair, `ui/icons.rs` `face`, on the rail and its Libraries popover, the Settings categories and the player controls; a favourite's filled heart says it is a favourite, not a face, and stays) |
| Image Quality | `pref:imageQuality` | low, medium-low, medium, medium-high, high, very-high, ultra, original | medium | - | exists: Settings > Display > Image quality (Medium, Litefin's default, is every build's rule: each image asked at the box it fills, quality 90; the others scale the box by Litefin's map, 0.75 to 2.0, at its quality, 80 to 99, and Original, Litefin's untouched source, asks with no quality; every preset stops at 1.5 times the box and covers it, so Ultra and Original are 1.5 here and Home's on-screen art stays inside the 44 MiB texture pool, about 33 MiB at the cap, `catalog/session/ui_prefs/display_misc.rs` `ImageQuality::ask`; the poster store keys each preset apart, `app/adapters/poster.rs` `request_preset`; Home's hero logo is sized by the logo map, as Litefin sizes `hero-logo`) |
| Details Image Quality | `pref:detailsImageQuality` | default, then the eight presets | very-high | - | exists: Settings > Display > Details image quality (Default, which follows Image quality, as every build drew, where Litefin's default is Very High; a details page's backdrop, poster, logo and episode stills, `ui/tex.rs` `Surface::Details`) |
| Theme Mode | `litefin:themeMode` | black, ambient, ember, sunset, nocturne, abyss, cyberpunk, tinted, tinted-light, classic-dark, frost, paper, classic-light | black | - | exists: Settings > Display > Theme mode (Litefin's thirteen modes in its picker's order, Black (OLED) the default and every build before it; each mode's page, alternate shade, surface, card, panel, inks, divider and control films from `LM _applyDynamicTheme` and its stylesheet, `ui/theme_modes.rs`, a colour Litefin states translucent composited over the mode's page where the JellyRust role was opaque, Tinted derived from the accent by `getTintedColors` and Light Tinted by `getTintedLightColors`; Frost, Paper and Light Classic flip the chrome to dark ink as `frost.css` / `paper.css` restate it for a light canvas (the white overlay ramp, the idle rail icons, the idle buttons, the hero's pale wash and copy, the modal dim, the focus border), while what stands on artwork and the player over video keep their dark chrome; Light Tinted keeps Tinted's button and input plates, where Litefin's dynamic block hands it `#eeeeee` under cream labels; Light Classic, which restates no hero vignette, stands its hero's copy in the ink on its own page at Frost's alphas at every Text Vignette Contrast level; Frost's and Paper's hero clearLogo casts `.hero-logo`'s drop shadow in their ink at .4; on the light canvases the focused rich-metadata table is the accent at .07 and a season's episode row the mode's card, where Litefin's accent-dark panel would sit under dark inks; Settings' category column is `--sidebar-bg`, the alternate shade in Tinted, Light Tinted, Dark Classic and Light Classic; the details backdrop gradient is the page colour; not drawn: the atmosphere layers some modes paint under the page) |
| Theme Color (modal) | `litefin:themeColor` | the 50 swatches listed below | `#6b6ede` | - | exists: Settings > Display > Theme color (Litefin's 50 swatches in its picker's ten-a-row grid, the one under focus named in a pill on the title line and the current one marked, `screens/preferences/swatches.rs`; every accent role and the shades Litefin derives from it follow the pick, `ui/theme.rs` `Palette::of`, by Litefin's own formulas, except that a swatch whose Litefin ink would read under Litefin's own default pair's 2.99:1 takes Litefin's ink of the other polarity on the accent, while what stands on the page, such as the selected plate and the OSD's Theme Inverted marks, keeps Litefin's pick) |
| Lighter Background (tinted, tinted-light, classic-dark, classic-light only) | `litefin:lighterBackground` | on, off | off | - | exists: Settings > Display > Lighter background (listed only in Tinted, Light Tinted, Dark Classic and Light Classic, where it swaps the page with its alternate shade, `ui/theme_modes.rs`) |
| Override Theme Color (ember, sunset, frost, paper, nocturne, abyss, cyberpunk only) | `litefin:signatureAccent` | on, off | off | - | exists: Settings > Display > Override theme color (listed only in Ember, Sunset, Frost, Paper, Nocturne, Abyss and Cyberpunk; every accent role and the shades derived from it take the mode's signature colour in place of the Theme color, `ui/theme.rs` `Palette::themed`) |
| Loading Indicator Style (modal) | `litefin:loaderStyle` | dots, ring, dual-ring, orbit, satellite, triple-ring, dotted-ring, eclipse-sweep, sonar-ring, push-pulse, horizontal-dots, pulsing-grid | ring | - | exists: Settings > Display > Loading indicator style (JellyRust's ring of fading dots first and the default, as every build drew it, since Litefin's default Rotating Ring is a new look; then Litefin's twelve in its order, each its `base.css` shape and keyframes in the accent and the spinner's ink, `ui/loader.rs`, through `ui/widgets.rs` `Spinner`, scaled to the spinner's extent; a list, where Litefin's picker is a modal of previews; the Fading Trio is centred on the spinner where Litefin's sits off its box) |
| Button Style | `litefin:buttonStyle` | theme-default, theme-inverted, monochrome-bw, monochrome-wb, white-accent, black-accent, accent-white, accent-black | theme-default | - | exists: Settings > Display > Button style (Litefin's eight, Theme accent the default and every build before it: the primary buttons' fill and label at rest and focused by Litefin's `base.css` table over the Theme color in every Theme Mode, `ui/theme.rs` `primary_button`: the focused action controls (the detail, person and Seerr title rows, the episode rows' button, Show more), a switch that is on, a focused track-menu option, the Library toolbar's focused tabs and controls, the alphabet bar's focused letter and a focused metadata chip; the shared Button (a decision alert's answers, a read-out's Retry, the consent and onboarding bands, Search's Clear) rests on the Theme Mode's plate and, under any style but Theme accent, takes the focused primary pair, as Litefin's `.modal-action-btn` and `.empty-state-btn` do, with a destructive answer kept red; Player OSD's Follow global follows it, and its Theme accent and Theme inverted seek bar inks are the primary fill and focused fill) |
| Hide Unfocused Borders | `litefin:hideUnfocusedBorders` | on, off | off | - | exists: Settings > Display > Hide unfocused borders (off, the default and every build before it; on, the idle border of a switch, a metadata chip, the Library toolbar's tabs and controls, the detail page's Play (not its Resume pill, Litefin's `.btn-secondary`), the Seerr title page's View in Jellyfin (drawn with the play glyph as Litefin's `.btn-primary seerr-play-btn`, `screens/seerr_title.rs` `draw_controls`; its other controls keep theirs) and the shared Button (a decision alert's answers, Retry, Search's Clear) is transparent and their plates stay, as Litefin's rule draws it, `ui/theme.rs` `rest_border`) |
| Focus Border Style | `litefin:focusBorderStyle` | hidden, follow-theme, inverted, white, black | hidden | - | exists: Settings > Display > Focus border style (Hidden, Litefin's default and every build before it; Follow theme, Inverted, White and Black draw Litefin's `--jf-btn-primary-focus-border` round a focused switch, track-menu option, Library toolbar control, alphabet bar letter, metadata chip and shared Button (as the edge of a decision alert's answer, Retry, Search's Clear, Litefin's `.modal-action-btn` and `.empty-state-btn`), `ui/theme.rs` `ButtonFace::focus_border`, where a focused switch keeps its ring while Hidden as JellyRust drew it; text inputs, episode cards and the action buttons keep `--jf-button-border-focus` (`focus_border`) in every style, as Litefin's stylesheets do; Player OSD's Follow global follows it) |
| Hover Border Style | `litefin:hoverBorderStyle` | white, follow-theme, inverted, black, hidden | white | - | none: a pointer hover is focus in JellyRust's one focus engine |
| Rounded Corners | `litefin:roundedCorners` | on, off | on | - | exists: Settings > Display > Rounded corners (on, 12 and 16 as every build drew; off, square: both rungs, a card image and its 3px ring are 0, as are the menus, alerts and chapter stills that keep their own corner while it is on, `ui/theme.rs` `radius`, `card_ring_rad`, where Litefin's own off is `base.css` 4 until a details page loads its `:root` 8 and 12, and 0 on its legacy tier; circles by shape and the corners Litefin writes in pixels, such as the rail's squircle, the alphabet bar and the toggle, stay) |
| Time Format | `player:timeFormat` | 12h, 24h, none | 12h | `24h` | new: S1 (today 24h, `ui/widgets.rs` `clock_text`, `appkit/player_hud.rs` `clock_24h`) |
| Time Source | `player:timeSource` | browser, os, server | browser | - | exists: Settings > Display > Time source (Device OS, the TV's clock and every build's, or Jellyfin server: the server's UTC time from `/GetUTCTime`, measured NTP-style at sign-in and every 15 minutes as Litefin's, `jf/server_time.rs`; a native app has no browser clock, so Litefin's Browser and Device OS are one clock here, the picker offers the two that differ, and a stored `browser` reads as Device OS; the rail clock, the OSD clock and both Ends at follow it, `UiPrefs::clock_now`) |
| Timezone Offset (server time only) | `player:timeZoneOffset` | auto, UTC-12:00 to UTC+14:00 (38 offsets) | auto | - | exists: Settings > Display > Timezone offset (listed under the Jellyfin server source, as Litefin's; Automatic is the TV's own zone, the rest Litefin's 38 offsets under its labels) |
| Display time (screensaver delay) | `pref:screensaverDelay` | never, 1, 5, 10, 30 minutes | never | - | exists: Settings > Display > Display time (Never, Litefin's default and every build's; after the delay with no key or pointer move the screensaver page comes up over any page but the player and a trailer promoted to full screen, never under a surface such as Settings or a menu, `app/screensaver.rs`; the delay starts again when a film or trailer ends and on a return to the app, as Litefin's restarts on `player:stopped`; the next key or pointer move takes it away and does nothing else, its whole press included) |
| Screensaver style | `pref:screensaverType` | backdrop, logo, black | backdrop | - | exists: Settings > Display > Screensaver style (Backdrop: up to 50 random films and series with a backdrop, 10 s each with a 1.5 s crossfade once the next is resident, one whose picture fails or is not there a slide later passed over, as Litefin's moves on every interval; Logo: the app's mark in the middle of black, swelling every 3 s, the scale half of Litefin's `tada`, where Litefin picks one of seven animations; Black; signed out, or with no backdrops, the logo, as Litefin's falls back, `screens/screensaver.rs`) |
| Backdrop dim level | `pref:backdropDimmer` | off, 10% to 90% | 30% | - | exists: Settings > Display > Backdrop dim level (30%, Litefin's; listed in the Backdrop style, as Litefin's) |
| Hide title and catchphrase | `pref:backdropHideText` | on, off | off | - | exists: Settings > Display > Hide title and catchphrase (off; listed in the Backdrop style) |
| Use Logo for Title | `pref:backdropUseLogo` | on, off | on | - | exists: Settings > Display > Use logo for title (on; the clear logo at most 500x180, else the name; listed in the Backdrop style) |
| Include music library | `pref:backdropIncludeMusic` | on, off | off | - | none: JellyRust does not browse music libraries (`jf/convert.rs` `section`) |
| Prevent screensaver during playback (webOS) | `pref:suppressScreensaverOnPlayback` | on, off | off | - | exists: Settings > Display > Prevent screensaver during playback (off, Litefin's; the screensaver never comes over the player, whose page owns the video plane, nor over a trailer promoted to full screen, which Litefin plays in its player, so neither gets one either way; on, it also waits while a details page's background trailer plays; Litefin's switch blocks the TV's own screensaver, which never blanks a foreground native app, `app/boot.rs`) |
| Play Theme Songs | `pref:playThemeSongs` | on, off | off | - | none: JellyRust has no way to play audio outside the video player. SDL is started for video alone (`app/boot.rs` `SDL_Init(SDL_INIT_VIDEO)`), and every sound the app makes is the Starfish pipeline's, which the player Loads with a video codec for the one hardware video plane (`player/engine.rs` `PAYLOAD_*`, `adaptiveStreaming.audioOnly` false; `player/CLAUDE.md`: audio is owned by the pipeline) and which refuses a stream with no video (`player::FailureKind`'s audio-only read-out). An audio-only Starfish Load beside the details page's trailer preview (Kodi's retired `AESinkStarfish`, `docs/kodi-parity-42-plan.md`) is unproven on these firmwares, and SDL audio would be new FFI; the simulator's sound is a host-only ffmpeg child (`player/sim_audio.rs`) |
| Play Theme Songs Once | `pref:playThemeSongsOnce` | on, off | on | - | none: Play Theme Songs' (above) |
| Theme Song Volume | `pref:themeSongVolume` | 10% to 100% | 30% | - | none: Play Theme Songs' (above) |
| Wake-on-LAN on Startup | `pref:enableWolOnStartup` | on, off | off | - | exists: Settings > Display > Wake-on-LAN on Startup (`jf/wol.rs`; the packet goes before the first request to the kept server, where Litefin probes first and sends after a failed probe) |
| Wake-on-LAN on Request Timeout | `pref:enableWolOnTimeout` | on, off | off | - | exists: Settings > Display > Wake-on-LAN on Request Timeout (`jf/wol.rs`, `jf/api.rs` `Jf::send`) |
| Wake-on-LAN on Server Discovery | `pref:enableWolOnServerScan` | on, off | off | - | exists: Settings > Display > Wake-on-LAN on Server Discovery (`jf/wol.rs`; JellyRust's discovery is the sign-in page's lookup of a typed or recent address, `jf/auth.rs` `probe_first`) |
| Extended Wake-on-LAN Wait Time | `pref:enableWolExtendedWait` | on, off | off | - | exists: Settings > Display > Extended Wake-on-LAN Wait Time (`jf/wol.rs` `Trigger::attempts`: 25 probes where there were 6 or 5, 3 s after the one before, each waiter counting its own, as Litefin's loops do) |
| Server MAC Address (any Wake-on-LAN on) | `pref:wolMacAddress` | text | empty | - | exists: Settings > Display > Server MAC Address, listed whatever the switches say (`screens/connection.rs`) |

## 2. Layout

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| Media Rows Layout | `pref:mediaRowsLayout` | classic, modern, expanded (Modern Cards), modern-posters, expanding | modern | `classic` | exists: Settings > Layout > Media rows layout (Classic, the household's value and every build's Home; Modern, Modern cards, Modern posters and Expanding posters as Litefin's modern rows draw Home's rows: its literal radius-24 card with the 4px focus ring inside the picture, the label block 14 under it at 22.4 and 18.4 px (0.9 and 0.5 white), the cards 31 apart from the rows' 60 of padding and the rows 18 into the hero; Modern a 254 x 382 poster and a 475 x 267 card on the landscape rows (My Media, Continue Watching, Next Up), Modern cards 16:9 on every row (the item's 16:9 thumb, then its backdrop), Modern posters posters on every row but My Media, the three popping 1.05; Expanding posters a 176 x 263 poster that grows by 292 into its 16:9 picture when focused, the cards after it moving along, the picture rising 8 under a 0.38 dim (0.25 focused) with its title inside it over a shade, the landscape rows 468 x 263 with their titles inside; `ui/card_row.rs` `CardFace`, `CardRow::expansion`, `screens/home/mod.rs` `cards`; Home's rows only, as Litefin's Details, Library, Favorites and Discover rows are their own pages' work; the modern layouts draw at Litefin's default size for each, as Card Size Scale and Card Label Scale reach the classic rows, and the row headings keep the classic 32 px where Litefin's modern rows set 38.4 px at 800) |
| Use Backdrops Instead of Thumbs (expanding, expanded) | `pref:preferBackdropsOverThumbs` | on, off | off | - | exists: Settings > Layout > Backdrops instead of thumbs (listed under Modern cards and Expanding posters, as Litefin's tab lists it; a wide card's picture is the item's 16:9 Thumb image, else its parent's, then its backdrop, then its poster, and on, the backdrop first; `screens/home/mod.rs` `wide_key`, `jf/images.rs` `wide`) |
| Force Expandable Posters (expanding) | `pref:homeForceExpandablePosters` | on, off | off | - | exists: Settings > Layout > Force expandable posters (listed under Expanding posters, as Litefin's tab lists it: Continue Watching and Next Up draw expanding posters, My Media keeps its 16:9 tiles; Litefin's Home code applies the switch under Modern, where those rows draw plain posters, and so does JellyRust, `screens/home/mod.rs` `cards`) |
| Login Page Layout | `pref:loginPageLayout` | classic, modern | modern | `modern` | exists: Settings > Layout > Login page layout (`screens/jf_login.rs`, read when the page opens, so it holds on the sign-in page after a sign-out and on Add user; a fresh install's first sign-in reads the default). Modern, the household's and Litefin's default, is the sign-in every build drew; Classic is Litefin's classic page: no brand pane, the mark and the name over the tagline in the accent, the form in one column centred on the screen under light 1.5rem step titles, intro copy only on Quick Connect and the unencrypted connection's warning, the same fields, focus routes and Quick Connect. Where a step's form needs the whole height (the warning, a long list of people) the head yields to it |
| Default Library View Mode | `pref:defaultLibraryViewMode` | poster, small-poster, thumb, banner, list | poster | - | exists: Settings > Layout > Default library view mode (Poster, Litefin's default, is the grid every build drew; Small, Thumbs, Banner and List, `screens/library/layout.rs` `LibraryView`, `parts.rs` `view_art`, `ui/list_card.rs`). Each view lays its cards across the same content box at Litefin's 20 box gap, and the focus walk, the page window, the scroll and the pointer hits read its columns: Small is the 2:3 poster eight to twelve a row; Thumbs a 16:9 still, an episode's own, else the title's Thumb image, else its backdrop; Banner a 155 box drawing the title's Banner image, else its backdrop, else its Thumb image, with no label under it; List one 110 row a title, its poster at the left, its name on the 24 rung and its rating pill, score, year and runtime at the right, the row brightening from white .04 to .15 and popping under focus, with no ring. The alphabet bar or column and the letter filter work in every view; one genre's grid is always the poster grid, as Litefin resets a sub-view to poster. The Library's View Mode menu lists the five views under its listing types and, as Litefin's page does, keeps the one picked for that library's listing alone (a listing type without a pick takes its library's, a library without one this setting, `UiPrefs::library_view_picks`), leaving this setting as it was; an Episodes listing draws the thumb view, as Litefin's landscape tabs, and its menu has no picker. A listing asks for Banner images from its first page while one of its library's views is the banner view, and a listing held without them is read again with them once the page draws the banner view (`browse` `SecState::banner`); the View Mode menu checks the view the page draws |
| Default Items Per Row | `pref:defaultLibraryGridColumns` (and `:<mode>`) | poster 4-7, small 8/9/10/12, thumb 3-6, banner 2-3, list 1 | poster 7, small 9, thumb 4, banner 3 | - | exists: Settings > Layout > Items per row (the Default library view mode's own options, Litefin's: 4 to 7 posters, 8, 9, 10 or 12 small posters, 3 to 6 thumbs, 2 or 3 banners, and no row for the list; each view keeps its own count, read with the view when the Library opens (a view picked in its View Mode menu redraws it at once), `screens/library/layout.rs` `cols`, `ui_pref_rows.rs` `library_modes_offers`; a poster wider than the classic card asks the transcoder for its own size, `ui/widgets.rs` `poster_res`, and a thumb or banner more than a quarter wider than the shared still box, three thumbs a row and every banner, its own picture's, `screens/library/layout.rs` `still_box`; a view whose cards on screen outnumber what the poster source keeps from its at-rest lookahead, small posters and six thumbs a row, asks for no lookahead, `screens/library/parts.rs` `prepare_ahead`) |
| Alphabet Selector Position | `pref:alphaPickerPosition` | top, right | top | - | exists: Settings > Layout > Alphabet selector position (`screens/library/rail.rs`, `layout.rs`, read when the Library opens). Top is today's pill; Right is the 27 letters down a column fixed at the screen's right and vertically centred, at the overscan frame (`consts::SAFE`) rather than Litefin's 20 px from the edge: UP and DOWN walk it, LEFT goes back to the grid where it was, UP from # reaches the controls, RIGHT from the grid's last column or the controls enters it, on the focused title's letter. The grid's content box narrows to end 24 before it and loses the bar's band above it. Its letters are on the 16 rung (Litefin's 13 px is under the ladder's floor), popped 1.35 toward the grid in the primary button's focused pair |
| Card Size Scale | `pref:classicCardSizeScale` (also `expanded`, `modernPosters`, `modern`, `expanding` variants) | 100% to 150% | 100% classic, 120% others | - | exists: Settings > Layout > Card size (Home's rows, 100% to 150%: the card box and its margin grow as Litefin's classic row, `ui/card_row.rs` `RowStyle::card_sized`, `screens/home/mod.rs` `style`, and a grown card asks the transcoder for art its own size, `ui/widgets.rs` `poster_res`, `still_res`; the Library's grid has Items per row; the Details page's rows, the Library's shelves, Favorites and Discover keep 100%, waiting on the `card-size-scale` group; the classic rows' scale only: Media Rows Layout's other layouts draw at Litefin's default for each, 120% and Expanding posters' 100%) |
| Card Label Scale | `pref:cardLabelScale` | 80% to 150% | 100% | - | exists: Settings > Layout > Card label scale (Home's rows, 100% to 150%: the title and subtitle on the rungs nearest Litefin's 19.2 and 16 px times the step, their line boxes and the 38 under them growing with it, `ui/card_row.rs` `label_type`, `screens/home/mod.rs` `label_h`, `row_foot`; the other screens' cards keep 100%, as their pitches are built from the 100% block; 80% to 95% wait on the `card-label-scale` group) |
| Swap Episode Title & Subtitle | `pref:swapEpisodeTitles` | on, off | off | - | exists: Settings > Layout > Swap episode title and subtitle (`ui/card_row.rs` `tile_label`) |
| Card Labels | `pref:cardLabelStyle` | default (title and subtitle), titleOnly, titleOnly2Lines, hidden | default | - | exists: Settings > Layout > Card labels (every card: a catalog row's through `ui/card_row.rs` `tile_label`, a person's, a tag's and an extra's through `TileLabel::dressed`; rows keep their pitch, so Hidden leaves the label band empty) |
| Card Label Alignment | `pref:cardLabelAlign` | center, start, end | start | - | exists: Settings > Layout > Card label alignment (every card's label, `ui/card_row.rs` `draw_label_block`; a focused title that overflows still marquees from the start) |
| Loop Overflowing Text | `pref:loopOverflowingText` | on, off | on | - | exists: Settings > Layout > Loop overflowing text (on, a focused title that overflows loops as every build did; off, it elides like a resting one, on every card; `ui/card_row.rs` `TileLabel::dressed`, `draw_label_block`) |
| Badge Style | `litefin:badgeStyle` | auto, tinted, dark | auto (tinted in classic) | - | exists: Settings > Layout > Badge style (Auto, Accent, Dark: Auto is the accent on JellyRust's classic rows; Dark is black .65 under white ink inside a white .15 edge, the heart red; `ui/widgets.rs` `BadgeSkin`) |
| Show Rating Badges on Cards | `pref:cardRatingsEnabled` | on, off | off | - | exists: Settings > Layout > Rating badges on cards (top left, beside the episode code; not on a person's card; Details > Score visibility holds here as on the detail page, so Mystery shows none and Watched only a watched card's; `ui/widgets.rs` `card_rating`) |
| Card Rating Source (ratings on) | `pref:cardRatingSource` | community, critic | community | - | exists: Settings > Layout > Card rating source (the community score to one decimal or the critic score as a percent, the row's `CommunityRating` and `CriticRating`) |
| Card Rating Icon (ratings on) | `pref:cardRatingIcon` | star, source, none | star | - | exists: Settings > Layout > Card rating icon (Source draws the tomato before a critic score and the star before a community one) |
| Hide Episode Counts | `pref:hideEpisodeCounts` | on, off | off | - | exists: Settings > Layout > Hide episode counts (`ui/widgets.rs` `card_badges`) |
| Hide Progress Bar | `pref:hideProgressBar` | on, off | off | - | exists: Settings > Layout > Hide progress bar (catalog cards, `ui/card_row.rs` `draw_cell`, and the detail page's episode list) |
| Show Version Counts | `pref:showMediaSourceCounts` | on, off | on | - | exists: Settings > Layout > Show version counts (on, Litefin's default: a card whose item has more than one version counts them bottom left in Badge Style's skin, 40 tall and at least 40 wide, the favourite heart 8 after it, 18 up over a progress bar; `ui/widgets.rs` `card_badges`. List reads ask `MediaSourceCount` as Litefin's do while it is on, its default, and a played row counts the `MediaSources` it lists, `catalog_fetch/jf_row.rs`) |
| Show Quality Badges | `pref:showQualityBadges` | on, off | off | `false` | exists: Settings > Layout > Quality badges (top right, left of the unplayed count: `4K`, `1080p`, `720p` or `SD`, then `DV`, `HDR10+` or `HDR` when the row carries its media; a listed item's size comes from `Fields=Width,Height`, which the Favorites page's film and episode lists ask for too; `catalog_fetch.rs` `quality_label`) |
| Show Episode Badges | `pref:useEpisodeBadges` | on, off | on | - | exists: Settings > Layout > Show episode badges (off, the code joins the label: `S01E05 - name`, or a poster's subtitle; `ui/card_row.rs` `tile_label`) |
| Show Filler & Canon Badges | `pref:showAnimeContentBadges` | on, off | off | - | out: owner |
| Show Subbed & Dubbed Badges | `pref:showAudioBadges` | on, off | off | - | out: owner |
| Show Season Badges | `pref:useSeasonBadges` | on, off | off | - | exists: Settings > Layout > Season badges (a season's `Season N` top left, where an episode wears its code) |
| Show Favorite Badges | `pref:showFavoriteBadges` | on, off | off | - | exists: Settings > Layout > Favorite badges (the heart bottom left, 18 up over a progress bar; `UserData.IsFavorite`, and a favourite pressed on a detail or person page flips the heart on every card of the item at once, `viewstate.rs` `edit_local_with_owners`) |

## 3. Home

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| Initial Focus (hero on) | `pref:homeInitialFocus` | first-row, carousel | first-row | - | exists: Settings > Home > Initial focus (`screens/home/mod.rs` `entry_group`; defaults to the hero, not Litefin's first row: Litefin keeps the hero on screen above a focused first row, this Home rises to the rows and folds it away) |
| Home Rows Limit | `pref:homeRowsLimit` | 8, 10, 12, 15, 20, 25, 30, 50, 100, 200 | 12 | - | exists: Settings > Home > Home rows limit (`catalog_fetch.rs` `HomeFetch`, `catalog_budget`; a row draws 24 cards at most, so 25 to 200 ask for 24) |
| Merge Continue Watching & Next Up | `pref:mergeResumeNextUp` | on, off | on when the Litefin server plugin is present, else off | - | out: owner |
| Enable Recommendation Rows | `pref:enableRecommendationRows` | on, off | off | - | exists: Settings > Home > Recommendation rows (the master switch of the five rows under it; on with none of them on turns Because you watched rows on, as Litefin's does; `jf/home_rows.rs` `HomeRows::of`) |
| Because You Watched Rows | `pref:becauseYouWatched` | on, off | off | - | exists: Settings > Home > Because you watched rows (Home rows after Next Up, each from the next recently played title whose `/Items/{id}/Similar` keeps 3 unwatched titles no earlier row showed, headed "Because you watched <title>"; a row tries 5 titles at most where Litefin scans 60, `jf/home_rows.rs` `because_rows`) |
| Actor Recommendation Row | `pref:recoActors` | on, off | off | - | exists: Settings > Home > Actor recommendation row (after the Because you watched rows: the top billed actor of at least two of the recently played titles and favourites, by Litefin's recency weights, and unwatched titles with them, "More with <name>"; `jf/home_rows.rs` `taste_profile`, `taste_rows`) |
| Director Recommendation Row | `pref:recoDirectors` | on, off | off | - | exists: Settings > Home > Director recommendation row (as the actor row, by director, "Directed by <name>") |
| Studio Recommendation Row | `pref:recoStudios` | on, off | off | - | exists: Settings > Home > Studio recommendation row (as the actor row, by studio id, "More from <name>") |
| Genre Recommendation Row | `pref:recoGenres` | on, off | off | - | exists: Settings > Home > Genre recommendation row (as the actor row, by genre name, "Because you like <name>") |
| Recommendation Rows Per Type | `pref:recommendationRowCount` | 1, 2, 3 | 1 | - | exists: Settings > Home > Recommendation rows per type (1 to 3 rows of each kind turned on, each keeping its own row identity, `home.because.<n>`, `home.reco.<kind>.<n>`) |
| Enable Collection Rows in Home Screen | `pref:enableCollectionRows` | on, off | off | - | exists: Settings > Home > Collection rows (the master switch of the four rows under it; off clears both Trending choices, as Litefin's does) |
| Trending Movies Collection | `pref:trendingMoviesCollection` | none, auto, top-rated, a collection | none | - | exists: Settings > Home > Trending movies collection (a page: None, Auto, Top rated, then the server's collections and playlists by name, `screens/home_rows.rs`; the row follows Continue Watching: a collection's or playlist's items in its order, Auto's collection named like Litefin's patterns, else the best rated films; `jf/home_rows.rs` `trending`) |
| Trending Series Collection | `pref:trendingSeriesCollection` | none, auto, top-rated, a collection | none | - | exists: Settings > Home > Trending series collection (as Trending movies collection, for series) |
| Use Collection Name as Header | `pref:useTrendingCollectionName` | on, off | off | - | exists: Settings > Home > Use collection name as header (a Trending row fed by a collection takes its name) |
| Additional Collections on Home Screen (modal) | `pref:customCollectionRows` | collections and playlists | none | - | exists: Settings > Home > Additional collections (a page of one switch per collection and playlist, stored as their ids with their names, `screens/home_rows.rs`; each picked one is a Home row after the Trending rows, in pick order, headed with its name) |
| Prefer Episode Images | `pref:preferEpisodeImagesLocal` | on, off | off | - | exists: Settings > Home > Prefer episode images (`catalog_fetch.rs` `project_jf`; off, Continue Watching and Next Up episodes wear the series backdrop, as Litefin's spoiler-free cards do) |
| Max days in Next Up | `pref:nextUpMaxDays` | unlimited, 1-7, 14, 21, 28, 30, 60, 90, 180, 365 days | 365 | - | exists: Settings > Home > Max days in Next Up (`jf/api.rs` `next_up_query`) |
| Hide played from Recently Added | `pref:hidePlayedInLatest` (writes the server's `HidePlayedInLatest`) | on, off | the server value | - | exists: Settings > Home > Hide watched in Recently Added (server `HidePlayedInLatest`, `jf/preferences.rs`) |
| Library Thumbnails | `pref:libraryThumbMode` | off (from Jellyfin), static, dynamic (random backdrop) | off | - | exists: Settings > Home > Library thumbnails (From Jellyfin, the default, is the tile every build drew; Random backdrop (static) and (dynamic), `jf/library_tiles.rs`): a My Media tile wears the backdrop of one of its library's titles, drawn from up to 24 of its titles that have one, read at random once per library and profile, as that profile, and kept for the session (the libraries that need one read side by side; a read, never a write). Static keeps the one it picked with the settings (written on the storage worker, behind Home's rows), as Litefin's `libThumb:<id>`, so it holds across visits and restarts until Regenerate Thumbnails; dynamic draws again each time Home loads its rows, never the one it showed last (a Home shown from its cache keeps what it drew, as Litefin's page cache does). Either way the library's name stands on the picture over a black .35 tint (.25 focused), Litefin's overlay label, in place of the label under it |
| Regenerate Thumbnails (static only) | - (action) | - | - | - | exists: Settings > Home > Regenerate thumbnails (listed with static thumbnails; a press forgets the kept picks and moves the count they are drawn by, so every library picks again on Home's next load, `ui_pref_rows.rs` `regenerate_thumbs`) |
| Hide Library Labels | `pref:hideLibraryLabels` | on, off | off | - | exists: Settings > Home > Hide library labels (`screens/home/mod.rs` `label_h`) |
| Hide Live TV from My Media | `pref:hideLiveTvInMyMedia` | on, off | off | `true` | feature: live-tv |
| Default Live TV Tab | `pref:defaultLiveTvTab` | suggestions, guide, channels | suggestions | - | none: JellyRust has no Live TV |
| Hero Carousel | `pref:heroCarousel` | on, off | on | - | exists: Settings > Home > Hero carousel (`screens/home/mod.rs` `hero_on`; off, Home opens on its rows and asks for no pool) |
| Hero Style | `pref:heroCarouselStyle` | banner, semi-immersive, immersive, immersive-performance | immersive-performance | - | exists: Settings > Home > Hero style (Immersive (performance), Litefin's default, is the hero every build drew; Immersive the full-width picture, 15% down, under the same mask with the rows over its foot; Semi-immersive a 756 tall full-width picture faded into the page, the rows under it; Banner a 1662 x 648 card 90 down and 75 in beside the rail inside a 4px border that takes the accent when focused, with an inner rim, its picture zooming inside it, the rows 30 under it; each with Litefin's content block, pager and rows' top for it; Text Vignette Contrast's shade reaches the other three, as Litefin's; BlurHash color fill stays immersive-performance's, as Litefin's tab lists it; `ui/landing_hero.rs` `Geom`, `ui/widgets.rs` `hero_backdrop_styled`) |
| Compact Mode | `pref:heroCarouselCompact` | on, off | on | `false` | exists: Settings > Home > Compact mode (off, the household's value and every build's hero; on, Litefin's compact hero: the immersive styles' rows overlap 550 of it with the block 570 up, a 110 logo and a two-line 18.4 px synopsis; Semi-immersive 540 tall; Banner 432 tall) |
| Hero Background Quality | `pref:heroImageQuality` | default, then the eight image presets | default | - | exists: Settings > Home > Hero background quality (Default, which follows Image quality, Litefin's; a preset scales the hero's 1280x720 backdrop and its logo by Litefin's `hero-immersive-performance` widths, 450 to 2560 of its Medium 1150, to the same 1.5 stop, `ui/tex.rs` `Surface::Hero`) |
| Carousel Switch Timer | `pref:heroCarouselInterval` | 2, 4, 5, 8, 10, 15, 20, 25, 30, 40, 60 s | 8 s | - | exists: Settings > Home > Carousel switch timer (`screens/home/mod.rs` `auto_s`) |
| Carousel Item Count | `pref:heroCarouselCount` | 1-10, 12, 15, 20, 25, 30 | 5 | - | exists: Settings > Home > Carousel item count (`catalog_fetch.rs` `HomeFetch`, `OWN_HERO_MAX`; the whole carousel, however many servers feed it) |
| Show MDB Ratings & Awards (MDBList plugin on) | `pref:heroCarouselMdbList` | on, off | on | - | exists: Settings > Plugins > MDBList > Show MDB ratings in the hero (`screens/home/mod.rs` `hero_mdb_marks`; the ratings only, as MDBList's API reports no awards: see Show Awards Badges) |
| Ignore Watched Content | `pref:heroCarouselIgnoreWatched` | on, off | off | - | exists: Settings > Home > Ignore watched content (`jf/api.rs` `hero_query`, `Filters=IsUnplayed`) |
| Use Text Titles | `pref:heroCarouselTextTitle` | on, off | off | - | exists: Settings > Home > Use text titles (`ui/hero_logo.rs` `text_only`) |
| Text Vignette Contrast | `pref:heroCarouselVignette` | transparent, 10% to 90% | 70% | - | exists: Settings > Home > Text vignette contrast (Transparent by default, not Litefin's 70: the household's immersive-performance hero draws no vignette at any level, so Transparent is the look it sees; a level draws Litefin's shade over the slide's left 65%, `ui/widgets.rs` `hero_vignette`) |
| Enable Zoom Effect | `pref:heroCarouselZoom` | on, off | off | `true` | exists: Settings > Home > Zoom effect (on, the household's value and the look every build drew; off holds the backdrop at 1.0, `screens/home/mod.rs` `zooms`) |
| BlurHash Color Fill | `pref:heroCarouselBlurhashFill` | on, off | off | - | exists: Settings > Home > BlurHash color fill (off, Litefin's default: Home's hero ground was always the black page, the BlurHash corners keying only the Settings and sign-in grounds over it, `screens/family.rs` `pre_home_ground`; on, the slide's corners fill the hero, feathered and shaded as Litefin's `.hero-blurhash-fill-*`, `ui/widgets.rs` `hero_backdrop_dressed`) |
| Indicator Style | `pref:heroCarouselIndicatorStyle` | dots, lines, progress | dots | - | exists: Settings > Home > Indicator style (Dots, Lines, Progress pill; Lines share a 280 row and keep Litefin's 24 px floor, the row growing leftward from the pager's edge past nine slides; `ui/widgets.rs` `PageDots`) |
| Indicator Animation | `pref:heroCarouselIndicatorAnimation` | on, off | on | - | exists: Settings > Home > Indicator animation (off, not Litefin's on: the dots JellyRust draws never moved; on, the Progress pill fills over the switch timer, the one style Litefin animates; `screens/home/mod.rs` `dot_style`) |
| Home Screen Layout (order and visibility of every row) | `pref:homeLayout` | per row: up, down, hide | the server's view order | - | exists: Settings > Home > Home screen layout (a page that lists every Home row under its name with Litefin's three controls, Move up, Move down and its eye as Shown on Home; the order and visibility are kept on this TV per Jellyfin user, beside the library sorts, `catalog/session.rs` `home_layouts`, and are the server's order until the profile moves or hides a row; a row the profile never placed, a new library's or one switched on later, follows its server neighbour, `catalog_fetch/home_layout.rs`; a placed row Home lacks while the page edits (an empty Continue Watching, an offline server's) keeps its place and visibility, `catalog/session.rs` `save_layout`; Home follows a write once it lands, open page or not, `app/bridge.rs` `follow_home_layout`; a hidden row is still read and not drawn, and spends none of Home's card budget, which the rows shown share in the layout's order, and the page lists every row the server offers, one the budget leaves out included, `catalog_fetch.rs` `merge_within`; a hidden row no longer feeds the hero either where a source has no hero pool of its own (a Plex-shaped source, an empty random read) and the hero falls back to Continue Watching and Recently Added, where Litefin's hero reads its own items whatever the rows show; Favorite libraries still chooses which libraries feed Home, `screens/home_layout.rs`) |
| Home Screen Sections rows in the layout editor | `pref:homeLayout` | per row: up, down, hide | - | - | out: owner |

## 4. Details Page

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| Movies & Series Details Layout | `pref:detailsLayout` | posterLeft, posterRight, backdropMinimal, backdropLeft | posterLeft | - | exists: Settings > Details page > Movies & series layout (Poster left aligned, Litefin's default, is the page every build drew; Poster right aligned mirrors the poster and the column, the poster's right edge on the safe area; the two Cinematic backdrop layouts draw no poster and set the column over the backdrop from 16vh across the page, centred or left aligned, the clear logo as the title in a 540 x 220 box, else the text title at 4rem in 90% of the column, with Litefin's 12 above the actions, its 24 before the overview and 20 under the split; `ui/detail_layout.rs` `Layout`, `screens/detail/mod.rs` `draw_hero`) |
| Seasons & Episodes Details Layout | `pref:seasonEpisodeDetailsLayout` | same four | the movies layout | - | exists: Settings > Details page > Seasons & episodes layout (follows the movies layout until it is picked, as Litefin's unset key; an episode page wears it. JellyRust has no season page: a season opens its series' page on that season's tab, which wears the movies layout) |
| Episode Layout | `pref:episodeLayout` | grid, list | list | - | exists: Settings > Details page > Episode layout (List with details, Litefin's default, is the list every build drew; Grid draws a series' episodes as Litefin's still grid, three a row 225 tall over their card labels, OK opening the episode's page as Litefin's grid does, `screens/detail/episodes.rs` `grid_rect`; a series page's Next Up is then a one-card row of More from Season's landscape stills, as Litefin's grid form draws it) |
| Score Visibility | `pref:scoreVisibility` | all, mystery (hide all), watched | all | - | exists: Settings > Details page > Score visibility (`screens/detail/hero.rs` `meta_runs`) |
| Title and Icon Style (poster layouts) | `pref:detailsTitleStyle` | both, logo-only, text-only | both | - | exists: Settings > Details page > Title and icon style (Text title and icon, Litefin's both, is the page every build drew; Only icon as title sets the clear logo in the title's place, `contain`ed at the bottom of a 360 x 140 box, and the episode line names the episode, while an item with no logo keeps its text title; Only text title draws no logo and lets the title span the column; listed unless both layouts are cinematic backdrops, which always set the logo as the title, as Litefin's tab hides it; the box is the whole band where Litefin sizes it to the logo once it loads, so a landing moves nothing) |
| Overview Max Lines | `pref:detailsOverviewMaxLines` | 2-8, 10, 12, unlimited | 6 | - | exists: Settings > Details page > Overview max lines (`screens/detail/mod.rs` `overview_lines`) |
| Always Show Detailed View Button | `pref:detailsAlwaysShowSeeMore` | on, off | off | - | exists: Settings > Details page > Always show Show more (the pill is there only for a clamped overview by default, `screens/detail/mod.rs` `compute_hero_chain`) |
| Hide Ghost Mode Button | `pref:hideGhostMode` | on, off | off | - | exists: Settings > Details page > Hide Ghost Mode button (off, Litefin's, so the Ghost Mode disc is on the actions row by default, after the restart disc and before the trailer, `screens/detail/hero.rs` `HeroCtl::Ghost`, for whatever Play plays; it plays that from its start and the session tells the server nothing: no `/Sessions/Playing`, `/Progress` or `Stopped` report and no watched mark, `route::reports_withheld`, while a Ghost Mode badge stays in the player, `appkit/player_hud.rs` `draw_ghost_badge`; the player's own next episodes, Up Next and the episode controls, stay ghosts, as Litefin's player page keeps its flag) |
| Show Button Names Tooltip | `pref:showActionTooltips` | hidden, floating, cards | floating | - | exists: Settings > Details page > Show button names (Floating, the default and every build before it, floats the focused control's name 18 under it; Cards puts that name on a card 12 under it, padding 6x14, the badge ground white .14 inside a 1px .22 edge, radius 8, as Litefin's one tooltip bar wears it in `cards` mode; Hidden names nothing: Play (and Resume) says its word on Litefin's plain 32-a-side pill, `.tooltips-disabled .play-btn`, every Seerr title control says its own on one, as `.seerr-details-page.tooltips-disabled` keeps the buttons' labels, and the text under the row rises 24, the row's foot 20 rather than 44; the Details, Seerr title and Person pages' rows, the three Litefin pages that read it, `ui/widgets.rs` `draw_action_name`) |
| Hide Original Language Title | `pref:hideOriginalTitle` | on, off | off | - | exists: Settings > Details page > Hide original language title (`screens/detail/hero.rs` `original_title`) |
| Use Secondary Color for Episode Info | `pref:secondaryTitleSecondaryColor` | on, off | on | - | exists: Settings > Details page > Use secondary color for episode info (`screens/detail/hero.rs` `episode_ink`; on is the accent JellyRust drew) |
| Show Awards Badges (MDBList plugin on) | `pref:showMdbAwards` | on, off | on | - | feature: mdblist-awards |
| Show Dates | `pref:showDates` (older `pref:showAddedDate`, `pref:showDateAired`) | none, both, added, aired | none | both (`pref:showAddedDate=true`, `pref:showDateAired=true`) | exists: Settings > Details page > Show dates (`screens/detail/hero.rs` `meta_runs`) |
| Include Year in Dates | `pref:showDatesIncludeYear` | on, off | off | - | exists: Settings > Details page > Include year in dates (`ui/fmt.rs` `short_date`; off by default, so the dates lose the year they had) |
| Show Technical Details | `pref:showTechnicalDetails` | on, off | on | - | exists: Settings > Details page > Show technical details (`screens/detail/mod.rs` `tech_pills`) |
| Show Filler & Canon Badges | `pref:detailsShowAnimeContentBadges` | on, off | off | - | out: owner |
| Show Subbed & Dubbed Badges | `pref:detailsShowAudioBadges` | on, off | off | - | out: owner |
| Rich Metadata Display | `pref:richMetadataStyle` | all, genres-studios-writers, genres-writers, genres-only, none | genres-studios-writers | - | exists: Settings > Details page > Rich metadata display (`screens/detail/about.rs` `rows_of`; JellyRust has genres, directors, writers and studios rows and no Tags row, so all reads as genres-studios-writers) |
| Include Current Episode in More From Season | `pref:includeCurrentEpisodeInMoreFromSeason` | on, off | off | - | exists: Settings > Details page > Current episode in More from Season (off: an episode page's More from Season N row, above its cast, lists its season's other episodes as a shelf of stills, read with the page in one `/Shows/{series}/Episodes?SeasonId=` read as Litefin's, beside `/related` and without the media sources Litefin also asks (the row plays nothing); on, the open one too, the row opening with it in the middle of the screen as Litefin's `VirtualCardRow` centres it, `season_rows::seat_more`; OK opens the episode's page, `screens/detail/season_rows.rs`) |
| Hide Next Up | `pref:hideNextUpSection` | on, off | off | - | exists: Settings > Details page > Hide Next Up (off: a series page lists Next Up above its seasons, the episode the server says is next, from the `/Shows/NextUp` read the page makes for its hero, as one card in the Episode Layout's form; OK opens the episode's page; Litefin also lists it on a season page, which JellyRust does not have) |
| Hide Cast & Guest Stars | `pref:hideCastSection` | on, off | off | - | exists: Settings > Details page > Hide cast and guest stars (`screens/detail/mod.rs` `sections`) |
| Hide More Like This | `pref:hideSimilarSection` | on, off | off | - | exists: Settings > Details page > Hide More Like This (`screens/detail/mod.rs` `sections`) |
| Show streaming services | `pref:showWatchProviders` | on, off | off | - | exists: Settings > Details page > Show streaming services, listed while Seerr is connected (`screens/detail/seerr.rs` `watch_rows`: Stream and Buy rows of the metadata table, the chosen country only) |
| Seerr Recommendations | `pref:SeerrRecommendations` | on, off | on | - | exists: Settings > Details page > Seerr recommendations, listed while Seerr is connected (`screens/detail/seerr.rs`: a shelf of Discover's cards at the end of the page) |
| Streaming availability country | `pref:watchProviderRegion` | two-letter country codes | `IT` | - | exists: Settings > Details page > Streaming availability country, listed while Seerr is connected (`catalog/session/ui_prefs.rs` `watch_region`: 36 codes; the default is the TV's locale's country, else US, not Litefin's fixed `IT`, which would be wrong for most households) |

## 5. Sidebar

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| Sidebar Layout | `pref:sidebarLayoutMode` | classic, modern, modern-collapsed, floating-buttons, floating-island | modern-collapsed | - | exists: Settings > Sidebar > Sidebar layout (Modern collapsed is the rail every build drew; Classic and Modern open the 350 sidebar over the page while focus is on it, the icons standing still and each name 22.4px beside its icon, Classic with an accent bar sliding to the focused row and the libraries listed under My Media, Modern morphing each 56 capsule into a row capsule and opening Libraries inline; Floating buttons puts each icon on its own action plate, Floating island the nav icons in one 64 wide capsule with the logo and account on round plates and focus growing an icon 1.22 into the accent; every layout's geometry is `ui/widgets_rail_layouts.rs` `RailColumn`, which the focus targets and the draw share) |
| Sidebar Mode | `pref:sidebarMode` | shown, collapsed, hidden, mixed (hidden in details) | shown | - | feature: content-edge (the row is Settings > Sidebar > Sidebar mode: Always shown, today's; Always collapsed keeps Classic and Modern shut and unnamed, and is Always shown for the other three, as Litefin's `_expand` never opens them; Always hidden rests the rail off screen until LEFT moves focus into it, then slides it in on Expanded Sidebar Color's ground, a sidebar that opens coming in open; Hidden in details does that on a detail or collection page, Litefin's `/details` route, and not beside Settings opened over one; what waits on the group is the pages widening into the hidden rail's column) |
| Sidebar Items Alignment | `pref:sidebarItemsAlign` | top, center, bottom | center | - | exists: Settings > Sidebar > Sidebar items alignment (`ui/widgets.rs` `rail_item_rect_in`) |
| Initial Sidebar Focus | `pref:sidebarLayout` (`defaultFocus`) | any visible item | home | - | exists: Settings > Sidebar > Initial sidebar focus (Current page, Home, Favorites, Search, Random, Settings; defaults to Current page, the current page's own item, which this rail has always entered on, where Litefin enters on Home; an item Sidebar Order hides falls back to it; `app/bridge.rs` `capture_chrome`) |
| Sidebar Selected Color | `litefin:sidebarSelectedColor` | white, accent, grey, black | white | - | exists: Settings > Sidebar > Sidebar selected color (Grey is the secondary text ink, `--jf-text-secondary`; `ui/widgets.rs` `RailLook`) |
| Sidebar Unselected Color | `litefin:sidebarUnselectedColor` | grey, white, black, accent | grey | - | exists: Settings > Sidebar > Sidebar unselected color (`ui/widgets.rs` `RailLook`) |
| Collapsed Sidebar Color | `pref:collapsedSidebarColor` | theme, black, semi, tinted-semi, transparent | transparent | - | exists: Settings > Sidebar > Collapsed sidebar color (a plate behind the 100px rail: Theme `#121212`, the nearest stop to Litefin's `#101010`, Black, Semi-transparent at .4, Tinted the accent's dark shade at .85 (the accent panel role `brand_panel_focus`, so it follows the accent), Transparent; `ui/widgets.rs` `draw_rail_plate`) |
| Expanded Sidebar Color | `pref:expandedSidebarColor` | theme, black, semi, tinted-semi, transparent | theme | - | exists: Settings > Sidebar > Expanded sidebar color (the ground of a Classic or Modern sidebar while it is open, and of a hidden rail while it shows, as Litefin's `_updateTransparentCollapsed` picks it; the same five plates as Collapsed Sidebar Color, Theme the Theme Mode's sidebar ground) |
| Bottom Nav Bar Color (mobile) | `pref:bottomNavBarColor` | same five | theme | - | none: the mobile bottom bar only |
| Litefin Logo | `pref:logoSettings` | visible, settings, home, hidden | visible | - | exists: Settings > Sidebar > Logo (Visible, today's picture; Visible as Settings and Visible as Home make the logo the column's first control, focused on the layout's squircle, plate or capsule and named in the pill, doing what that item does and standing in for it as the current item and Initial Sidebar Focus's; Hidden drops the logo header and the band starts under the padding; `app/chrome.rs` `logo_dest`) |
| Keep Dedicated Sidebar Button (logo mapped) | `pref:keepSidebarNavButton` | on, off | off | - | exists: Settings > Sidebar > Keep dedicated sidebar button (off, the item the logo stands for leaves the rail; on, it stays beside the logo; `app/chrome.rs` `rail_order`) |
| Sidebar Back Button | `pref:sidebarBackButton` | auto (desktop and web only), all, disabled | auto | - | exists: Settings > Sidebar > Sidebar back button (All platforms puts a back control, a 36 circle in a 52 row, under the logo whenever there is a page or Settings to go back from, with its own key, doing what BACK does; Desktop and web only, the default, and Disabled put none on a television, Litefin's `_updateBackButtonState`) |
| Sidebar Icon Shadows | `pref:sidebarIconShadows` | none, shadow | none | - | exists: Settings > Sidebar > Sidebar icon shadows (the icons' own masks in soft offset copies, a plate shadow under the logo and the account picture; `ui/widgets.rs` `draw_rail_icon_shadow`) |
| Sidebar Logo Color | `litefin:sidebarLogoColor` | icon-colors, follow-theme, white, black | icon-colors | - | exists: Settings > Sidebar > Sidebar logo color (Icon colors, today's full-colour tile; Follow theme, White and Black draw JellyRust's one-colour mark, the tile's silhouette `assets/icons/brand-mark.svg` that the sign-in pane already tints, in the accent, white or black, and in the accent's ink while it is a focused control) |
| Disable Sidebar Animation | `pref:disableSidebarAnimation` | on, off | off | - | exists: Settings > Sidebar > Disable sidebar animation (on, the 1.08 pop, the inks, the label pill and the popover land in the frame focus moves, as Litefin's `.no-animation` drops every transition; `ui/widgets.rs` `RailRender::set_instant`) |
| Show Collapsed Library Icons | `pref:showCollapsedLibraryIcons` | on, off | off | - | exists: Settings > Sidebar > Show collapsed library icons (each library becomes a column item of its own in Libraries' place, its own icon, key and name pill, walked by UP and DOWN and opening its library, in place of the popover or the inline list; a column taller than its band scrolls to keep focus centred; `app/chrome.rs` `refresh_libraries`) |
| Hide Sidebar Library Header | `pref:hideSidebarLibraryHeader` | on, off | off | - | exists: Settings > Sidebar > Hide sidebar library header (the My Media caps over the Classic sidebar's library list while it is open are left out; the other layouts draw no header, as Litefin's) |
| Sidebar Order | `pref:sidebarLayout` (`items`) | per item: up, down, hide | user, home, discover, favorites, search, random, syncplay, livetv (hidden), settings, libraries | - | exists: Settings > Sidebar > Home position to Settings position (each item's place, 1 at the top, or Hidden; Home and Settings cannot be hidden, Litefin's modern-layout lock, though the Logo row may stand in for either; the default is Litefin's modern order, Home, Favorites, Search, Random, Libraries, Settings; `app/chrome.rs` `rail_order`) |
| My Media Order | `pref:sidebarLayout` (`libraryItems`) | per library: up, down, hide | the server's view order | - | exists: Settings > Home > Library order and Show in My Media (the account's `OrderedViews` and `MyMediaExcludes` order and filter `/UserViews`, which the Libraries popover lists, `jf/api.rs` `sections`; unlike Litefin's local list they also order Home's My Media row) |

## 6. Player OSD

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| OSD Layout | `player:osdLayout` | left, centered, hidden (stealth, hold Down) | left | - | exists: Player OSD > OSD layout, Left aligned and Centered (`appkit/player_hud.rs` `left_group_x`); hidden is `osd-stealth`, a layout that keeps the OSD away until Down is held |
| OSD Buttons Location | `player:osdButtonsLocation` | above, below | above | - | exists: Player OSD > OSD buttons location (`appkit/player_hud.rs` `seek_y`, `row_y`): below puts the seek row 16 over the controls row, whose foot sits on the safe frame; the `...` menu, the Skip and Up Next stand-ins and the captions' ceiling drop with the bottom area's top (`below_shift`; a stand-in stays over the seek row, so UP and DOWN walk it as above, `input::walk`), the seek tooltip rises from the seek row clear of the buttons, and the track menu, centred on the screen, stays |
| OSD Background Gradient Opacity | `player:osdGradientOpacity` | 0 to 100, step 5 | 75 | - | exists: Player OSD > Gradient opacity (the header's and the bottom area's ramp, `ui/theme.rs` `osd::gradient_from`) |
| Hide Favorite Button | `player:osdHideFavorite` | on, off | on | - | exists: Player OSD > Hide favorite button (on; off adds a heart before Settings that flips the item's favourite through the detail page's heart's write, refusal flipped back, `app/playback.rs` `favorite_request`, its face the loaded page's state for the film or its episode and dimmed while no page says it, `player_hud::playing_favorite`) |
| Hide Info Button | `player:osdHideInfo` | on, off | on | - | exists: Player OSD > Hide info button (on; off adds a button before Settings that opens the Info card, `appkit/info_panel.rs`) |
| Hide Back Button | `player:osdHideBackButton` | on, off | on (TV) | - | exists: Player OSD > Hide back button (on; off adds a back arrow before the header's title, a focus stop over the top row that leaves the player as BACK does, `player_hud::back_rect`) |
| Combine Navigation Buttons | `player:osdCombineSkipButtons` | on, off | off | - | exists: Player OSD > Combine navigation buttons (off; on drops the chapter and item buttons, rewind and forward wear the chapter marks and count their presses inside Litefin's 350 ms window: one skips, two jump a chapter, three an item, `player_hud::combined_target`, `screens/player/input.rs` `PressCount`; only the row's buttons count: the remote's FF and REW keys and the seek bar's LEFT/RIGHT, which Litefin also counts, stay the scrub and its skips) |
| OSD Focus Restore | `player:osdFocusRestoreMode` | always, timeout, remember, seekbar | always | - | exists: Player OSD > OSD focus restore (the ring a hidden transport comes back with; Left/Right still seek from the seek bar) |
| OK Shows OSD Only | `player:okShowOsdOnly` | on, off | off | - | exists: Player OSD > OK shows OSD only |
| Colored Buttons Reveal OSD | `player:osdColorButtonsReveal` | on, off | on | - | exists: Player OSD > Colored buttons reveal OSD (`app/colour_keys.rs`); JellyRust has no stealth layout to reveal from, so on, a colour button's action in the player also brings the transport up, and a button set to None stays inert there (LG checklist item 40) |
| Hide Progress and Time on Seekbar | `player:osdHideUnfocusedProgress` | on, off | off | - | exists: Player OSD > Hide progress and time on seek bar |
| Hide Ends At | `player:osdHideEndsAt` | on, off | off | - | exists: Player OSD > Hide Ends at |
| Enable Player Cursor | `player:enableMagicCursor` | on, off | on | - | exists: Player OSD > Enable player cursor (pointer motion; a click always acts) |
| Playback Screen Lock | `player:enableScreenLock` | on, off | off | - | exists: Player OSD > Playback screen lock (off; on, a lock disc leads the OSD's right group in OSD Button Style like its neighbours, `appkit/player_hud.rs` `BTN_LOCK`; locked, the transport goes and every key but EXIT (which ends the app from every screen, LG's checklist, and which a web app never sees) and every pointer event is taken, `app/run.rs` `screen_lock_swallow`, until OK is pressed five times with no gap over 3 s, a held OK's repeats and a pointer press counting, Litefin's `_handleUnlockPress`, `screens/player/input.rs` `ScreenLock`; Litefin's lock badge, the gesture's ring round the padlock beside Locked and its hint, shows for 3 s after the lock and after each input, without Litefin's 0.25 s fade) |
| Hover Trickplay | `player:enableHoverTrickplay` | on, off | off | - | exists: Player OSD > Hover trickplay (off; on, a pointer resting on the seek bar shows the seek tooltip and its still at its time and seeks nothing, `screens/player/mod.rs` `hover`) |
| OSD HDR Darker White | `player:osdHdrDarkerWhite` | on, off | on | - | exists: Player OSD > OSD HDR darker white (on, Litefin's: while the picture the demuxer opened is HDR (a PQ or HLG transfer, a mastering display's luminance, or a Dolby Vision record over a base layer that is not SDR, `player/vp9_hdr.rs` `picture_is_hdr`; an HLS rung is an SDR H.264 encode; Litefin reads the server's `VideoRange` of the source, JellyRust the stream it plays, so a server tone-map reads SDR, and so does an HEVC file whose HDR is in its bitstream alone, with no container colour, as the bundled FFmpeg has no HEVC decoder to read it), the OSD's white and light-grey inks are Litefin's `#a9a9a9` at their own alpha: the header's title, episode line and clock, both times, Ends at and the time left, the seek tooltip's time, the idle controls' icons, the thumb and the unfilled track (`ui/theme.rs` `osd::ink`, worn by `appkit/player_hud.rs` `draw_hud`); the played part and a focused control's colours stay, as in Litefin; the track menus keep their inks, where Litefin's darker white reaches their idle rows too; an SDR picture is untouched) |
| Show Logo in OSD | `player:osdShowLogo` | on, off | off | - | exists: Player OSD > Show logo in OSD (the clear logo once resident, else the name) |
| OSD Logo Size (logo on) | `player:osdLogoSize` | small, medium, large, extralarge, xxl | medium | - | exists: Player OSD > OSD logo size |
| Hide Year in OSD | `player:osdHideYear` | on, off | off | - | exists: Player OSD > Hide year in OSD |
| Hide Show Name | `player:osdHideShowName` | on, off | off | - | exists: Player OSD > Hide show name |
| Time Display Mode | `player:osdTimeDisplayMode` | total, remaining, both | total | - | exists: Player OSD > Time display mode |
| OSD Track Menu Opacity | `player:osdTrackMenuBgOpacity` | 0 to 100, step 5 | 85 | - | exists: Player OSD > Track menu opacity (the Audio and Subtitles menus' dim, `screens/player/overlay.rs` `scrim`) |
| OSD Button Style | `litefin:osdButtonStyle` | follow-global, then the eight button styles | follow-global | - | exists: Player OSD > OSD button style (`ui/theme.rs` `osd::ButtonPalette`); Follow global is Settings > Display's Button style (`appkit/player_hud.rs` `transport_look`), the theme accent by default, as before; under it a focused control fills with that style's primary fill, Litefin's follow-global `--jf-btn-primary-bg`, rather than the style's focused shade |
| OSD Focus Border Style | `litefin:osdFocusBorderStyle` | follow-global, hidden, follow-theme, inverted, white, black | follow-global | - | exists: Player OSD > OSD focus border (`appkit/player_hud.rs` `transport_look`); Follow global is Settings > Display's Focus border style over the global button style while the OSD button style follows too, the household's hidden border by default, and the OSD button style's own border while it does not |
| OSD Button Shape | `litefin:osdButtonShape` | circle, rounded-square, squircle, organic-leaf, hexagon, outline, icon-only | circle | - | exists: Player OSD > OSD button shape, every shape but organic leaf and hexagon (`osd-button-shapes`: corner radii per corner and a polygon fill, which the renderer lacks) |
| OSD Unfocused Button Style | `litefin:osdUnfocusedButtonStyle` | icon-only, outline, semi-transparent | icon-only | - | exists: Player OSD > Unfocused button style (`ui/widgets.rs` `TransportButton`) |
| OSD Seek Bar Thumb Color | `litefin:osdSeekBarThumbColor` | white, black, theme-accent, theme-inverted | white | - | exists: Player OSD > Seek bar thumb color (theme accent is Settings > Display's primary button fill and theme inverted its focused fill, `ui/theme.rs` `osd::seek_ink_accent`; both the accent under the household's Theme Accent button style) |
| OSD Seek Bar Progress Color | `litefin:osdSeekBarProgressColor` | theme-accent, white, black, theme-inverted | theme-accent | - | exists: Player OSD > Seek bar progress color |
| Up Next Style | `player:nextUpDialogStyle` | normal, no_image, compact, button | normal | - | exists: Player OSD > Up Next style, Normal and No image (`appkit/up_next.rs` `Look`); compact and button are `up-next-styles`, other cards with their own layout and countdown |
| Up Next Scale | `player:nextUpDialogScale` | 0.5, 0.75, 1.0, 1.25, 1.5 | 1.0 | - | exists: Player OSD > Up Next scale, 1.0, 1.25 and 1.5 (`appkit/up_next.rs` `layout_at`; a button pair wider than the 42 % cap, Polish at 1.5, widens the card); 0.5 and 0.75 are `up-next-small-scales` |

## 7. Playback

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| Player Backend | `player:playerBackend` | auto, webos (LG Native), html5 on webOS | auto (webos) | - | none: JellyRust has one player, the native Starfish/ACB video plane (`player/`, the repository's `src/starfish.c`), which is Litefin's auto and LG Native; html5 is a web media element a native app does not have |
| Instant Playback (Prewarm) | `player:enablePrewarm` | on, off | on | - | exists: Playback > Instant playback (`route/prewarm.rs`): on, as in Litefin, a details page negotiates its Play's PlaybackInfo once, ahead of the press, and Play starts from that answer while the item, version, tracks, start, quality, force states and every local setting it was asked under hold, for Litefin's 3 minutes; never while a playback or trailer preview runs, in the background, or for nothing to play; a remote Auto quality is prewarmed only while its bitrate test is fresh |
| Await Tracks Before Playback | `player:awaitTracksBeforePlayback` | on, off | off (on for Tizen) | - | none: the demuxer opens every track before the first Feed (`ff.rs`) and the loading read-out holds until the first picture |
| Prefer Direct Play Audio | `player:preferDirectPlayAudio` | on, off | on | - | exists: Playback > Prefer direct play audio (`route/plan.rs` `playable_sibling`, `ranked_dp_pick`): on, as in Litefin, a conversion carries a same-language track the TV plays as it is in place of one the server would encode (of several, the one Litefin's `pickBestTrack` scores best; untagged tracks are one language), and direct play keeps JellyRust's smart direct play (which, unlike Litefin, also takes a playable track in another language before converting the preferred one); off, the language ranking's own track plays, direct only when the TV plays it as it is |
| Tunneled Video Playback (Android) | `player:enableTunneling` | on, off | off | - | none: Android only |
| Audio Offload (Android) | `player:enableAudioOffload` | on, off | on | - | none: Android only |
| Match Display Refresh Rate (Android) | `player:autoRefreshRate` | on, off | off | - | none: Android only |
| Auto-Switch for Interlaced Content (Tizen) | `player:interlacedBackendFallback` | on, off | on | - | none: Tizen only |
| Confirm before exiting player | `player:confirmExitPlayer` | on, off | off | - | exists: Playback > Confirm before exiting player (BACK and STOP on the player ask first, `screens/player/mod.rs` `exit_prompt`, and BACK on the question cancels); off by default, as before |
| Confirm seeking with OK | `player:confirmSeekWithOK` | on, off | off | - | exists: Playback > Confirm seeking with OK (off; on, a scrub's preview waits across presses for OK, and BACK, the transport hiding or the ring leaving the seek bar (a key or a click on a control) cancel it, `screens/player/input.rs` `Scrub::await_ok`; while the scrub's own pause holds the film the transport stays up, as Litefin's OSD does while a seek waits; a pointer's drag and the dedicated FF/REW keys' bare jumps commit as before) |
| Pause playback while scrubbing | `player:pausePlaybackOnScrub` | on, off | on | - | exists: Playback > Pause playback while scrubbing (on, as in Litefin, which changes today's scrub: a playing film pauses on the scrub's first frame and plays again with the seek that commits it, and a scrub that seeks nothing gives the Play back; a pause the viewer holds, a play or pause they press during the scrub (it pauses nothing again until it ends, `PlayerScreen::viewer_transport`), and a track change's claim hold stay theirs, `screens/player/mod.rs` `step_osd_features`) |
| Accelerate seek speed | `player:enableSeekAcceleration` | on, off | on | - | exists: Playback > Accelerate seek speed (`appkit/player_hud.rs` `scrub_speed`) |
| Reset seek speed on direction change | `player:resetSeekSpeedOnDirectionChange` | on, off | off | - | exists: Playback > Reset seek speed on direction change (off, Litefin's default: a hold that reverses inside a scrub waiting for OK carries on at the speed the last hold reached; on restarts it at the base rate, as every other hold starts, a hold the same way included, where Litefin's confirm mode restarts too; outside such a scrub a hold commits on its release, `Scrub::carried_ramp_ms`) |
| Preferred audio language (modal) | `pref:audioLang` | none, the server's languages | none | `pol` | exists: Audio & subtitles > Preferred audio language (server `AudioLanguagePreference`, `jf/preferences.rs`) |
| Audio fallback languages 1 to 3 (same modal) | `pref:audioLangFallback1`, `2`, `3` | none, the server's languages | none | - | exists: Playback > Fallback language 1 to 3, under the account's rows, over the server's culture list (`UiPrefs::audio_fallbacks`, `route/plan.rs` `with_fallback_pick`): with no track in the account's language, the first fallback with a track picks it, ahead of the file's default even with Default audio track on (Litefin's chain never reads that setting; Jellyfin's rule still ranks the file's default over the account's language); a remembered pick outranks them |
| Skip forward length | `player:skipForwardLength` | 5, 10, 15, 20, 30, 60 s | 10 s | - | exists: Playback > Skip forward length (`catalog/session.rs` `SkipInterval`) |
| Skip back length | `player:skipBackLength` | 5, 10, 15, 20, 30, 60 s | 10 s | - | exists: Playback > Skip back length (`UiPrefs::skip_back`, the forward length until either is moved) |
| Resume rewind | `player:resumeRewindLength` | none, 5, 10, 15, 20, 30 s | none | - | exists: Playback > Resume rewind (`metadata.rs` `resume_ns`; the 5 s after an OS suspend stays, `player/lifecycle.rs` `RESUME_REWIND_NS`) |
| Play next episode automatically | `player:enableNextEpisodeAutoPlay` | on, off | on | - | exists: Settings > Playback > Next episode (Up Next countdown, After credits, Off; signed in, Off is the server's `EnableNextEpisodeAutoPlay`) |
| Mark as Watched Threshold | `player:watchedThreshold` | server (MaxResumePct), 80, 85, 90, 95, 100 | 80 | - | exists: Playback > Mark as watched threshold (`route/decision.rs` `scrobble_stop`) |
| Show Up Next dialog | `player:enableNextUpDialog` | on, off | on | - | exists: Video & playback > Next episode (Up Next countdown or After credits) |
| Up Next Trigger Point | `player:nextUpTriggerMode` | default (chapters, else time), time_fallback, seconds_20, seconds_30 | default | - | exists: Playback > Up Next trigger point (`appkit/player_hud.rs` `row_slot`) |
| Thumbnail Preview | `player:enableTrickplay` | on, off | on | - | exists: Playback > Thumbnail preview (`appkit/player_hud.rs` `tooltip_still`) |
| Seek with Arrows | `player:seekWithArrows` | on, off | on | - | exists: Video & playback > Instant D-pad seeking |
| Pin Subtitle Offset | `player:keepFocusOnSubtitleOffset` | on, off | on | - | exists: Playback > Pin subtitle offset (`screens/player/overlay.rs` `close_unpinned_capsule`); on, as before, the Timing capsule keeps focus until BACK and nothing auto-hides it; off closes it once it has seen no key for the transport's linger |
| Maximum Allowed Video Transcoding Resolution | `player:maxResolution` | auto, 8K, 4K, 1080p, 720p | auto | - | exists: Video & playback > Default quality (`catalog/session.rs` `PlaybackQuality`) |
| Max Streaming Bitrate | `player:maxBitrateInternet` | auto, 120, 80, 60, 40, 30, 20, 15, 10, 8, 6, 4, 3, 2, 1.5, 1 Mbps, 750, 500 kbps | 120 Mbps | - | exists: Video & playback > Default quality (one ladder of resolution and bitrate) |
| Maximum Audio Channels | `player:allowedAudioChannels` | auto, 7.1, 5.1, 2.0, 1.0 | auto | - | exists: Playback > Maximum audio channels (`jf/playback.rs` `apply_audio_prefs`, under the probed count) |
| Transcoding Max Audio Channels | `player:transcodeMaxAudioChannels` | auto, 7.1, 5.1, 2.0, 1.0 | auto | - | exists: Playback > Transcoding max audio channels (`jf/playback.rs` `apply_audio_prefs`) |
| Disable VBR audio encoding (not on the Tizen backend) | `player:disableVbrAudio` | on, off | off | - | exists: Playback > Disable VBR audio encoding (`jf/playback.rs` `apply_audio_prefs`, on every transcoding profile) |
| Audio Normalization (not on the Tizen backend) | `player:audioNormalization` | Off, TrackGain, AlbumGain | TrackGain | - | exists: player Audio menu > Normalize loudness (`catalog/params.rs` `AudioEnhancements`) |
| Segment Data Source | `player:skipSegmentSource` | both (server plugin and chapters), server, chapters | both | - | exists: Playback > Segment data source (`jf/convert.rs` `chapter_segments`, `segments_from`): both adds the intro, credits and recap segments chapter names mark (Litefin's English name rules) of each kind the server has no segment of, never beside or over one it has (Litefin also adds one elsewhere in the file); server is MediaSegments alone, as before; chapters skips the server; episodes only, as Litefin's skip-intro plugin, so a film or other video reads the server's segments whatever the row says |
| Intro Segment | `player:skipActionIntro` | None, AskToSkip, Skip | AskToSkip | - | exists: Playback > Intro segment (`appkit/player_hud.rs` `row_slot`, `auto_skips`) |
| Credits Segment | `player:skipActionOutro` | None, AskToSkip, Skip | AskToSkip | - | exists: Playback > Credits segment (Disabled keeps the Up Next card; Auto-Skip skips only a Skip button) |
| Recap Segment | `player:skipActionRecap` | None, AskToSkip, Skip | None | - | exists: Playback > Recap segment (`jf/convert.rs` `markers` now keeps recaps) |
| Preview Segment | `player:skipActionPreview` | None, AskToSkip, Skip | None | - | exists: Playback > Preview segment (`jf/convert.rs` `markers` now keeps previews) |
| HEVC (H.265) Force State | `player:enableHEVC` | auto, enable, disable | auto | - | exists: Playback > HEVC (H.265) force state (`catalog/capabilities.rs` `with_forces`, applied to the attempt's capabilities, so the local gates, the Load and the DeviceProfile agree); Auto is the device codec table, as before; a forced codec the TV cannot decode fails to play; Force Direct Play offers HEVC under Disable too, taking the file as it is, as Litefin's strict direct play declares every codec |
| HDR Force State | `player:enableHDR` | auto, enable, disable | auto | - | exists: Playback > HDR force state (`catalog/capabilities.rs` `forced_hdr`: the DeviceProfile's dynamic ranges); Auto is the panel's `supportHDR`, as before; Disable offers SDR alone, so the server tone-maps |
| Dolby Vision Force State | `player:enableDolbyVision` | auto, enable, disable | auto | - | exists: Playback > Dolby Vision force state (`catalog/capabilities.rs` `dv_capability`, which the route's Dolby Vision decision and the DeviceProfile read); Auto is the webOS probe, as before; Enable declares Dolby Vision to a panel the probe did not confirm, while the dual-layer ranges still need HDR10; Disable plays a file's HDR10 or SDR base layer and has Profile 5 converted |
| AV1 Decode Force State | `player:enableAV1` | auto, enable, disable | auto | - | exists: Playback > AV1 decode force state (`catalog/capabilities.rs` `with_forces`, applied to the attempt's capabilities, so the local gates, the Load and the DeviceProfile agree); Auto is the table's AV1 row, as before; a forced codec the TV cannot decode fails to play |
| VP9 Decode Force State | `player:enableVP9` | auto, enable, disable | auto | - | exists: Playback > VP9 decode force state (`catalog/capabilities.rs` `with_forces`, applied to the attempt's capabilities, so the local gates, the Load and the DeviceProfile agree); Auto is the table's VP9 row, as before; a forced codec the TV cannot decode fails to play |
| DTS Passthrough Force State | `player:enableDts` | auto, enable, disable | auto | - | exists: Playback > DTS passthrough force state (`catalog/capabilities.rs` `with_forces`, applied to the attempt's capabilities, so the local gates, the Load and the DeviceProfile agree); Auto is the table's DTS row, as before; a forced codec the TV cannot decode fails to play; Enable states 7.1, as Litefin's forced passthrough does |
| TrueHD Passthrough Force State | `player:enableTrueHd` | auto, enable, disable | auto | - | exists: Playback > TrueHD passthrough force state, Auto and Disable (`catalog/capabilities.rs` `with_forces`); Auto converts TrueHD to AC-3 on the TV, as before; Disable leaves the conversion to the server; enable is `truehd-passthrough` |
| Transcode Audio Codec | `player:transcodeAudioCodec` | auto (prefer E-AC3), prefer_ac3, prefer_aac, force_eac3, force_ac3, force_aac, force_mp3 | auto | - | exists: Playback > Transcode audio codec, every option but Only MP3, which the Load cannot declare (`player/engine.rs` `audio_payload_codec`) |
| EAC3 (Dolby Digital Plus) Force State | `player:enableEac3` | auto, enable, disable | auto | - | exists: Playback > EAC3 (Dolby Digital Plus) force state (`catalog/capabilities.rs` `with_forces`, applied to the attempt's capabilities, so the local gates, the Load and the DeviceProfile agree); Auto is the table's E-AC3 row, as before; a forced codec the TV cannot decode fails to play |
| MP2 Audio Force State | `player:enableMp2` | auto, enable, disable | auto | - | exists: Playback > MP2 audio force state (`catalog/capabilities.rs` `with_forces`, `devcaps::Caps::converts_mp2`): Auto, as before, and Disable leave MP2 to the server, which converts its audio, as Litefin's webOS backend does under both (the Starfish Load names no MP2 codec, `player/engine.rs` `audio_payload_codec`, and no firmware evidence in the repository says the pipeline decodes it); Enable direct-plays an MP2 track and converts it to AC-3 on the TV, as TrueHD and FLAC are, with the bundled FFmpeg's MP2 decoder and mpegaudio parser (`ff_audio_convert.rs`, `ci/build-ffmpeg.sh`), so the local gates, the Load (AC-3) and the DeviceProfile agree; MPEG-2's half rates have no AC-3 rate and go to the server's conversion; the parser and decoder are in the build at every setting, so a direct-played file's other MPEG audio tracks are framed and decoded while its streams are probed, where before they were probed without either (in MPEG-TS the parser is what tells an MP2 track from MP3: the demuxer names both stream types MP3); not yet measured on the TV |
| FLAC in Video Passthrough (Tizen) | `player:enableFlacInVideo` | on, off | off | - | none: Tizen only |
| PCM in Video Passthrough (Tizen) | `player:enablePcmInVideo` | on, off | off | - | none: Tizen only |
| Prefer fMP4 HLS Container | `player:enableFmp4HlsContainer` | on, off | off | - | exists: Playback > Prefer fMP4 HLS container (off, Litefin's: on webOS 6 and later, Litefin's gate, the Auto quality's adaptive ladder asks for fMP4 segments, `Container: mp4` on its HLS profile, `jf/playback.rs` `apply_hls_prefs`; the player reads the playlist's `#EXT-X-MAP` initialization section once per map, after the map's first segment (Jellyfin writes it per encode: asked for first, it starts an encode at 0:00 that the segment's request restarts), and demuxes each `.mp4` segment after it with the bundled mov demuxer, its H.264 rewritten from avcC to Annex-B, `hls.rs` `parse_media`, `ff.rs` `hls_init_section`, `hls_body_then_section`, `hls_demux_segment`; that first segment is held whole to a 32 MiB cap, past which it fails as a segment does before its section is asked for, and the fMP4 profile asks for H.264 alone, since the segment demux reads no other video and an fMP4 conversion could carry the set's HEVC encode, `apply_hls_prefs`; Litefin lists fMP4 as a second profile behind MPEG-TS, which Jellyfin takes only to copy a video the TS profile cannot carry, and JellyRust's HLS rungs always re-encode, so Prefer puts fMP4 first under the gate; not yet measured against a server or on the TV) |
| Force fMP4 HLS Container | `player:forceFmp4HlsContainer` | on, off | off | - | exists: Playback > Force fMP4 HLS container (off: the adaptive ladder asks for fMP4 segments on every set, Prefer's request without its gate; Litefin ignores it while Prefer is off, JellyRust's stands alone) |
| Force Transcode | `player:forceTranscode` | on, off | off | - | exists: Video & playback > Direct Play: Disabled |
| Remux MKV to MP4 | `player:remuxMkvToMp4` | on, off | off | - | none: JellyRust demuxes MKV itself with its bundled FFmpeg |
| Force Direct Play | `player:forceDirectPlay` | off, video, audio, all | off | - | exists: Video & playback > Direct Play: Force Direct Play (all only) |
| Auto-Fallback to Transcode | `player:autoTranscodeOnError` | on, off | on | - | exists: Video & playback > Direct Play (Auto falls back, Force does not) |
| Trailer Playback | `player:trailerPlaybackMode` | internal_proxy, internal_iframe, external | internal_proxy (webOS) | - | none: JellyRust plays the server's local trailers on the native plane (`screens/detail/trailer.rs`, `jf/api.rs`), which is Litefin's internal proxy; the iframe and external options play online trailers, which would dial a peer other than the Jellyfin server |
| Auto-play local, then online | `player:trailerAutoChain` | on, off | off | - | none: online trailers would dial a peer other than the Jellyfin server |
| Enable Background Service | `player:enableBackgroundService` | on, off | on | - | none: a webOS JS service for Litefin's proxy playback |
| Buffer Gate (webOS backend) | `player:webosBufferGate` | 0.05, 0.1, 0.3, 0.5, 1, 2, 3, 5 s | 10 | - | none: tunes Litefin's web media element; JellyRust feeds its own buffer (`player/`) |
| Stall Recovery Timeout (webOS backend) | `player:webosStallRecovery` | 250, 500, 1000, 2000, 3000, 5000, 8000, 10000 ms | 8000 ms | - | none: tunes Litefin's web media element |
| Segment Length (webOS backend, transcodes only) | `player:webosSegmentLength` | 1-6, 8, 10, 12, 15 s | 6 s | - | none: JellyRust's HLS is only the Auto quality's adaptive ladder, cut in 2 s segments, and its controller's two reserve levels are written for them (the emergency floor 2 s, the refill target 2.5 s, `abr/mod.rs` `AbrPolicy::measured`). Scaled to any other length Litefin offers (the floor one segment, the target one and a quarter), the two production readers stop agreeing: from 3 s the refill target the queues can hold at the top rungs (`abr/plant.rs` `buffer_target_at_ms`: half of the under 6 s the queues hold at Uhd) falls under the floor at which `abr/viability.rs` `candidate_risk` flags a buffer risk, so a reserve the refill filter calls healthy is already a risk on every segment; at 1 s the floor sits under the 1.4 s a downshift takes (`abr/segment_length_tests.rs`). Keeping the 2 s levels under longer segments, or raising the target, puts the refill horizon and reserve fraction to work, neither measured on the TV; so every build's 2 s stays and no row is offered. A fixed quality is one progressive Matroska stream with no segments |
| Initial Buffer, Resume Buffer, Segment Length (Tizen backend) | `player:tizenInitialBuffer`, `player:tizenResumeBuffer`, `player:tizenSegmentLength` | 1-15 s | 6, 4, 6 s | - | none: Tizen only |
| Max Buffer Length, Max Max Buffer Length, Segment Length (HTML5 backend) | `player:html5MaxBufferLength`, `player:html5MaxMaxBufferLength`, `player:html5SegmentLength` | seconds | 60, 120, 2 s | - | none: the HTML5 backend only |

## 8. Subtitles

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| Preferred Subtitle Language | `pref:subtitleLang` | none, the server's languages | none | `pol` | exists: Audio & subtitles > Subtitle language (server `SubtitleLanguagePreference`) |
| Subtitle Playback Mode | `player:subtitleMode` | Default, Smart, OnlyForced, Always, None | Default | - | exists: Audio & subtitles > Subtitles (server `SubtitleMode`) |
| Subtitle Delivery | `player:subtitleBurnIn` | client, allcomplex, all | client | - | exists: Subtitles > Subtitle delivery (`jf/playback.rs` `apply_subtitle_prefs`: a burned format is offered as `Encode` alone, the server's own burn); Client renders by default, as before; a track switched on during a direct play is still drawn by the client until the next negotiation, and Force Direct Play, which has no conversion to burn with, draws every track itself |
| Remember Tracks for Session | `player:rememberTracksForSession` | on, off | on | - | exists: Audio & subtitles > Remember audio choice, Remember subtitle choice (server, per item) |
| Prefer External Subtitles | `player:preferExternalSubtitles` | on, off | off | - | exists: Subtitles > Prefer external subtitles (the automatic Always pick; the server's own pick still comes first, and other modes rank external tracks first as the server does) |
| Disable ASS Styling | `player:disableAssStyling` | on, off | off | - | exists: Subtitles > Disable ASS styling (ASS/SSA read as text in the caption style; drawings dropped) |
| ASS Subtitle Renderer | `player:assRenderer` | libass-wasm, libjass, assjs | libass-wasm | `libass-wasm` | none: JellyRust renders every text track with native libass (`player/ass.rs`) |
| Drop ASS Animations | `player:subtitleAssDropAnimations` | on, off | off | - | none: a workaround for the WASM/JS engines |
| Subtitle Canvas Scale (libass-wasm) | `player:subtitleAssPrescaleFactor` | 0.5 to 1.0 | 0.8 | - | none: the WASM engine's canvas buffer |
| PGS Subtitle Engine | `player:pgsPlaybackMode` | client, burn, disable | client | - | exists: Subtitles > PGS subtitle engine; Client rendering by default, as before; Server burn-in burns PGS, VobSub and DVB as Litefin's burn does (`jf/playback.rs` `apply_subtitle_prefs`), except under Force Direct Play, which draws them itself; Disable and hide leaves PGS tracks out of every pick, the Details page's Audio & Subtitles chooser (which drops its pill when PGS is the only subtitle) and the track menu (`route/plan.rs` `pick_dp_subtitle_pref`, `screens/track_choice.rs` `rows`, `appkit/track_menu.rs` `visible_subs`), and a PGS track chosen before the row changed plays no subtitle (`route/plan.rs` `build_stream`) |
| Subtitle Font | `player:subtitleFont` | default, fallback-font, poppins, roboto, google, inter, proxima, noto-arabic, typewriter, print, console, cursive, casual, smallcaps, silkscreen, space-grotesk, retrotech, kitty, baloo, poiret-one, zen-kaku-gothic-new, opendyslexic, atkinson, manrope | default (system sans) | - | feature: subtitle-fonts |
| Text Size | `player:subtitleSize` | small, medium, mediumlarge, large, larger, extralarge, custom | medium | - | exists: Video & playback > Subtitle size (Small, Medium, Large, Extra Large) |
| Custom Size (custom only) | `player:subtitleSizeCustomValue` | 1 to 20 vh | 5 | - | exists: Subtitles > Custom size (Off stands for a Text size other than Custom, which the size picker lacks; 1 vh steps) |
| Vertical Position | `player:subtitleVerticalPosition` | bottom low, bottom standard, bottom high, top, top low, custom | bottom standard | - | exists: Video & playback > Subtitle position (Low, Middle, High) |
| Absolute Position (custom only) | `player:subtitleVerticalPositionCustom` | 0 to 100 | 10 | - | exists: Subtitles > Absolute position (Off stands for a Vertical position other than Custom; steps of 5) |
| Subtitle OSD Dodging | `player:subtitleOsdDodging` | on, off | on | - | exists: Subtitles > Shift subtitles above controls (`screens/player/mod.rs` `draw`) |
| Overlapping Subtitles & Signs | `player:subtitleOverlappingCues` | on, off | on | - | exists: Subtitles > Overlapping subtitles & signs (`player/text_ass/features.rs` `CueRules`); on by default, today's view. Off shows one cue at a time by Litefin's rule (the cue on screen stays until it ends, then the earliest-starting one still running) and draws a sign at the bottom, in the sidecar converter and the embedded text feed alike; as in Litefin, whose rule is its text renderer's, authored ASS keeps its layout. A change reaches an embedded track at its next cue and a sidecar at its next download |
| Font Weight | `player:subtitleWeight` | normal, bold | normal | - | exists: Subtitles > Font weight (`player/text_ass.rs` `header`); bold by default, as JellyRust has always drawn captions; Normal reaches the scripts Inter covers (Latin, Greek, Cyrillic), while the per-script Noto faces ship as Bold cuts only, so Thai, Arabic, Hebrew, Devanagari and the other fallback scripts stay bold |
| SDR Text Color | `player:subtitleTextColor` | white, light grey, dark grey, black, yellow, cyan, blue | white | - | exists: player Subtitles menu > Style > Color (white and five greys, `catalog/session.rs` `SubtitleTone`): a tint over every subtitle, text and image tracks, over SDR and HDR pictures alike; over an HDR picture HDR Text Color is the text's own colour beneath it) |
| HDR Text Color | `player:subtitleTextColorHdr` | same seven | white | - | exists: Subtitles > HDR text color (Litefin's seven, white by default, the colour every build's text had: while an HDR picture plays, as Player OSD's darker white reads it, the text of text subtitles takes it as its own colour, the style's PrimaryColour, the secondary subtitle's too (`player/text_style.rs` `TextStyle::at_hdr`, `player/text_ass.rs` `header`); the box, edge and shadow keep their colours; the player menu's Style > Color tone still tints the result, as it tints every subtitle; authored ASS keeps its own colours; a change of picture restyles the track as any style change does) |
| Override Colors | `player:subtitleOverrideColors` | on, off | on | - | exists: Subtitles > Override colors (text tracks: a SubRip font colour) |
| SDR Text Opacity | `player:subtitleTextOpacity` | 0 to 100 | 100 | - | exists: Subtitles > Text opacity (text tracks; over an HDR picture too until HDR Text Opacity is picked) |
| HDR Text Opacity | `player:subtitleTextOpacityHdr` | 0 to 100 | 100 | - | exists: Subtitles > HDR text opacity (text subtitles' opacity while an HDR picture plays, the secondary subtitle's too, `player/text_style.rs` `TextStyle::at_hdr`; it follows Text opacity until it is picked, so an HDR picture keeps the opacity every build drew it with where Litefin's default is 100; a change of picture restyles the track as any style change does) |
| PGS SDR Opacity | `player:subtitlePgsOpacity` | 0 to 100 | 100 | - | exists: Subtitles > PGS opacity (PGS and VobSub; over an HDR picture too until PGS HDR Opacity is picked) |
| PGS HDR Opacity | `player:subtitlePgsOpacityHdr` | 0 to 100 | 80 | - | exists: Subtitles > PGS HDR opacity (image subtitles' opacity while an HDR picture plays, `appkit/player_hud.rs` `paint_bitmaps`; it follows PGS opacity until it is picked, so an HDR picture keeps the opacity every build drew it with where Litefin's runtime default is 80) |
| Background Color | `player:subtitleTextBackground` | none, then the seven colours | none | - | exists: Subtitles > Background color (text tracks: a libass box in place of the outline) |
| Background Opacity | `player:subtitleBackgroundOpacity` | 0 to 100 | 100 | - | exists: Subtitles > Background opacity |
| Shadow Style | `player:subtitleDropShadow` | none, uniform, border, uniform_border, dropshadow, raised, depressed | uniform | - | exists: Subtitles > Text shadow style, all seven in Litefin's order (`player/text_ass.rs` `header`, `player/text_ass/features.rs` `ShadowLook`); Border by default, as before. The five shadows are libass style fields and per-event tags on text tracks: Litefin's 6 px blur as `\blur3`, Uniform a blurred 1 px edge, Drop shadow a blurred 0.5 px one, Raised and Depressed a blurred dark shadow on the event and a light one on a copy a layer below, Uniform + borders the border over a blurred copy; under a Background color the box stays the edge |
| Border Width (border styles) | `player:subtitleBorderWidth` | 1 to 20 | 3 | - | exists: Subtitles > Border width (the ASS outline in script pixels; 2 by default, as before) |
| Border Opacity | `player:subtitleBorderOpacity` | 0 to 100 | 100 | - | exists: Subtitles > Border opacity (85 % by default, as before) |
| Shadow Color | `player:subtitleDropShadowColor` | the seven colours, red, green, magenta, grey | black | - | exists: Subtitles > Shadow color (the border's colour, as Litefin's border takes it) |
| Shadow Opacity | `player:subtitleDropShadowOpacity` | 0 to 100 | 20 | - | exists: Subtitles > Shadow opacity (steps of 5; Litefin's 20 by default): the alpha of the five shadows, the copies Litefin stacks counted in (eight for Uniform, three a side for Raised and Depressed); None and Border do not read it |
| Secondary Text Size | `player:secondarySubtitleSize` | smaller, small, medium, mediumlarge, large, larger, extralarge | medium | - | exists: Subtitles > Secondary text size (`player/text_style.rs` `TextStyle::secondary`), sized against the caption's Medium as Litefin's 3 to 8 vh are against its 5, so a Medium secondary matches a Medium caption. The secondary subtitle is picked in the player's Subtitles menu > Secondary subtitles (text tracks only, as Litefin's), fetched as SubRip from the server beside the stream (`player/sidecar.rs` `select_secondary`; a failed fetch or an empty file is said in its own place, clear of the subtitle; a retry of the same item keeps it picked) and drawn by a libass worker of its own with the caption's look, at the movie's clock: the Timing offset is the subtitle's alone, as Litefin's secondary offset is never set |
| Secondary Subtitle Position | `player:secondarySubtitleVerticalPositionCustom` | 0 to 100 | 80 | - | exists: Subtitles > Secondary subtitle position (steps of 5; Litefin's 80 by default): its foot that percent of the screen above the bottom, every cue at the bottom of that place. Below 50 it dodges the transport as the captions do (Litefin's hemisphere rule), and it moves clear of the subtitle when they would overlap (`screens/player/ass_subtitles.rs` `clear_of`): its text regions, its image (PGS, VobSub) rects and its notices. A subtitle the server burns into the picture has no place the client knows, so that one it cannot avoid |
| Enable ASS Style Overrides | `player:enableAssStyleModifications` | on, off | off | - | exists: Subtitles > Enable ASS style overrides (style lines rewritten before libass, `player/ass_style.rs`; an event's own override still wins) |
| Override ASS Fonts (overrides on) | `player:subtitleOverrideAssFonts` | on, off | off | - | exists: Subtitles > Override ASS fonts (the bundled Inter) |
| ASS Font Family (font override on) | `player:subtitleFontAss` | default, the subtitle font list | default | - | feature: subtitle-fonts |
| Font Scale (overrides on) | `player:subtitleFontScale` | 0.5 to 3.0 | 1.0 | - | exists: Subtitles > Font scale (steps of 0.1) |
| Vertical Offset (overrides on) | `player:subtitleBottomOffset` | -100 to 750 px | 0 | - | exists: Subtitles > Vertical offset (bottom styles, steps of 25 px) |
| Override Outline & Shadow (overrides on) | `player:subtitleOverrideAssOutlineShadow` | on, off | off | - | exists: Subtitles > Override outline and shadow |
| Outline Thickness | `player:subtitleOutlineThickness` | 0 to 5 px | 1.0 | - | exists: Subtitles > Outline thickness (steps of 0.5) |
| Shadow Thickness | `player:subtitleShadowThickness` | 0 to 5 px | 1.0 | - | exists: Subtitles > Shadow thickness (steps of 0.5) |
| Line Height (overrides on) | `player:subtitleLineHeight` | -50 to 50 px | 0 | - | exists: Subtitles > Line height (libass line spacing, steps of 5 px) |
| Letter Spacing (overrides on) | `player:subtitleLetterSpacing` | -20 to 40 px | 0 | - | exists: Subtitles > Letter spacing (steps of 2 px) |

## 9. Performance

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| AVPlay Boot Warmup (Tizen) | `pref:avplayBootWarmup` | on, off | off | - | none: Tizen only |
| Reload Page on Resume | `pref:reloadOnResume` | on, off | on (TV) | - | none: a web-app recovery; JellyRust resumes in place (`player/lifecycle.rs`) |
| Use Plugin for Home Libraries | `pref:useBatchLatestPlugin` | on, off | on | - | out: owner, it needs the Litefin server plugin's batch endpoint; JellyRust asks one `/Items/Latest` per library, together (`jf/api.rs` `home_shelves`) |
| Use Items API for Search | `pref:useItemsForSearch` | on, off | off | - | exists: Performance > Use Items API for search (`jf/api.rs` `search_results`). On by default, not Litefin's off: `/Items`, one read per type, is the search every build before it asked. Off asks `/Search/Hints` per type, as Litefin does by default; a hint carries no user data, so its card shows no watched state |
| Vertical Scroll Animation | `pref:verticalScrollMode` | current, native, gpu, instant | native | `native` | exists: Performance > Vertical scroll animation (`ui/scroll_motion.rs`: Home's rows, the Library grid). Smooth and Instant only: current, native and gpu are three ways a browser animates one scroll and one animation in a GL app, so a stored current or gpu reads as Smooth |
| Horizontal Scroll Animation | `pref:horizontalScrollMode` | native, gpu, instant | native | - | exists: Performance > Horizontal scroll animation (`ui/scroll_motion.rs`: every shelf, `ui/card_row.rs`). Smooth and Instant only, as for the vertical row |
| Scroll Smoothing (Duration) | `pref:scrollSmoothingDuration` | instant, current, smooth, slower | smooth | - | exists: Performance > Scroll smoothing (`ui/scroll_motion.rs`): Smooth is today's `K_SCROLL`; Fast and Slower scale its time by Litefin's TV durations; Instant jumps on both axes |
| Scroll Physics Engine | `pref:scrollPhysics` | easing, spring, chase, rail, fling | spring | - | exists: Performance > Scroll physics engine (`ui/scroll_motion.rs`): Spring is today's; easing, chase, rail and fling follow Litefin's curves in the same time |
| Scroll Focus Alignment | `pref:verticalScrollAlignment` | bottom, middle, top | bottom | - | exists: Performance > Scroll focus alignment (`screens/home/mod.rs` `row_scroll`). Default Top (Litefin's Classic: the row 40 px below the top), not Litefin's Bottom, because it is the Home every build before it drew |
| Items per page (Library) | `pref:libraryPageSize` | 25, 50, 75, 100, 150, unlimited | 50 | - | exists: Performance > Items per page (Library) (`browse/mod.rs` `next_page_start`): 60, today's, besides Litefin's 25 to 150. Unlimited is Litefin's infinite scroll at 100 a request, which is how this grid always loads, so it is not offered apart from 100 |
| Episode Queue Window Size | `player:playQueueEpisodeLimit` | 25, 50, 75, 100, 150 | 50 | - | none: the player queue is the episodes before and after the playing one (`jf/playback.rs` `create_play_queue`) and nothing lists a longer window |
| Alphabet Quick-Jump Action (unlimited pages only) | `pref:alphaPickerScrollMode` | on, off | on | - | exists: Performance > Alphabet quick-jump (`screens/library/mod.rs`, `browse/mod.rs` `query_filters`). On is today's jump to the letter; off, a letter filters the grid to its titles (Litefin's `NameStartsWith`, `NameLessThan=A` for #), the same letter again lifts the filter, and the bar marks the letter applied and is entered on it; the letter counts it is drawn from stay the whole listing's, and the bar stays up over a letter with no titles so it can be lifted; a letter applied there is lifted when a Library whose letters jump opens or enters that library. JellyRust's grid always loads as Litefin's unlimited one, so the row applies at every page size |
| Only Use BlurHash for Details Backdrop | `litefin:onlyBlurHashBackdrop` | on, off | off | - | exists: Performance > Only use BlurHash for details backdrop (`screens/detail/mod.rs` `draw_backdrop`: the BlurHash's four colours; the picture is not fetched) |
| Light Music Player | `pref:lightMusicPlayer` | on, off | off | - | none: JellyRust plays no music |
| Low VRAM Mode | `litefin:lowVramMode` | on, off | off | - | none: a CSS GPU-layer switch |
| Disable Card Scaling | `litefin:disableCardScaling` | on, off | off | - | exists: Performance > Disable card scaling (off; on, no focused card pops on Home, the Library, a details page, a person, a collection or Search, and each keeps its place and its ring: every card surface reads one focus-scale input, `ui/card_row.rs` `card_pop` and `RowStyle::focus_scale`; the episode list's focused plate still brightens) |
| Reduce Motion (Large Scrolls) | `pref:snapLargeScrolls` | on, off | off | - | exists: Performance > Reduce motion (large scrolls) (off, today's; on, a scroll whose target is more than Litefin's 45% of the screen away along its axis jumps there instead of gliding: Home's rows and its dive from the hero, the shelves, the Library grid and the details page, `ui/scroll_motion.rs` `LARGE_SCROLL`; Litefin applies it to its page scrolls, and a shelf takes the same share of the screen's width; the distance is measured from the destination still in flight, as Litefin's `activeTarget`, so quick hops that each fall short of it glide; Home's classic rows are more than 45% of the screen apart, so on it every row move jumps) |
| Disable BlurHash | `litefin:disableBlurhash` | on, off | off | - | exists: Performance > Disable BlurHash (`jf/images.rs` `ultra_blur`): no colours from BlurHashes, from the next fetch of each page, nor from the hero recorded for the screens before Home (`screens/family.rs` `stored_hero`) |
| Disable BlurHash in Library | `pref:disableLibraryBlurhash` | on, off | on | - | exists: Performance > Disable BlurHash in Library (on, Litefin's default, is every build's Library: no placeholder; off, a loading Library card in any view wears its picture's BlurHash, decoded on a worker to a 20 x 20 texture, at most 128 of them (200 KiB), and its picture fades in over it in 250 ms once it lands, `ui/blur_card.rs`, `jf/blurhash.rs` `pixels`; a listing read while it is off carries the hashes, so it applies from the next fetch of each page; Disable BlurHash takes them away too) |
| Disable Focus Restoration | `pref:disableFocusRestore` | on, off | off | - | exists: Performance > Disable focus restoration (`ui/dispatch.rs` `push_lifecycle` on `WillLeave(Deeper)`; the Library's bookmark and scroll in `screens/library`): a page the viewer navigates off and back to opens at its first control and its top. Closing a modal still hands focus back to the control that opened it, as Litefin's `popTrap` does |
| Disable Home Screen Caching | `pref:homeScreenCache` (`false` disables) | on, off | caching on | - | exists: Performance > Disable Home screen caching (`screens/home/mod.rs` `shown_again`): Home asks for its rows again, once, each time the viewer comes back to it from a page; a modal closing over it asks nothing |
| Disable Library Cache | `pref:disableLibraryCache` | on, off | off | - | exists: Performance > Disable Library cache (`screens/library/mod.rs`, `BrowseCmd::ForgetListings`): a Library closed for good forgets its loaded pages |

## 10. Controls

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| Confirm on Exit | `pref:confirmExit` | on, off | off | - | exists: Controls > Confirm on exit (off; on, BACK at Home's root asks Exit JellyRust? with its focus on Cancel before BACK at a root does what Controls > BACK at a root says, `screens/home/mod.rs` `exit_prompt`; the sign-in, profile and first-run roots do not ask: the sign-in and profile roots leave the app only while nobody is signed in, where the settings read their defaults (`catalog/session/ui_prefs.rs` module doc), and first-run Onboard's BACK goes to the profiles) |
| Show profiles when returning to the app | `pref:showProfilesOnResume` | on, off | off | - | exists: Controls > Show profiles when returning to the app (`app/run.rs` foreground, `bridge::profiles_on_resume`; Who's watching over the page, with several Jellyfin users kept or a signed-in profile with a PIN, which it then asks for); a film parked in the background is stopped at the parked position, as closing the app from there stops it, rather than reloaded behind an in-player picker |
| Scroll Navigation (wheel) | `pref:hoverScrollNavigation` | on, off | off | `true` | exists: Controls > Scroll navigation (`bridge::wheel_tick`); on, the household value, is what every build did: a notch is one focus step; off, a page that scrolls itself (`Screen::glides`: Home, Library, Detail) takes the notch as a row of scroll; Search scrolls its page under the wheel either way, and the row's description says so |
| Focus first item in Library | `pref:focusFirstItemLibrary` | on, off | on | - | exists: Controls > Focus first item in Library (`screens/library/mod.rs` `focus_first_item`) |
| Red Button Action | `pref:remoteRedAction` | none, home, playPause, screensaver, sleepTimer, playerSubtitles, playerAudio, playerSettings, playerSubtitleOffset, playerQueue, playerChapters, playerPlaybackInfo, playerShowOsd, playerToggleOsdLayout, playerPreviousChapter, playerNextChapter, sendWol, randomItem | none | - | exists: Controls > Red button action (`app/colour_keys.rs`, `wcode` 486); Return to Home and Open a random item act on every signed-in page but the player, over Settings or another panel too, which they close first as BACK would, as Litefin's `router.reset('/home')` and `randomItem`; the sign-in, Who's watching and first-run pages, where nobody is signed in yet, leave the key inert; Toggle Screensaver (the screensaver comes up on Display time alone, `app/screensaver.rs`), Sleep Timer (no sleep timer), Player: Open Queue Menu (no queue panel) and Player: Toggle Stealth Mode (OSD Layout has no stealth mode) are left out of the picker |
| Green Button Action | `pref:remoteGreenAction` | same list | none | - | exists: Controls > Green button action (`wcode` 487), the Red row's list |
| Yellow Button Action | `pref:remoteYellowAction` | same list | none | - | exists: Controls > Yellow button action (`wcode` 488), the Red row's list |
| Blue Button Action | `pref:remoteBlueAction` | same list | none | - | exists: Controls > Blue button action (`wcode` 489), the Red row's list |

## 11. Plugins

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| Open Jellyfin Dashboard | - (action) | - | - | - | none: opens the server's web dashboard in a browser |
| Litefin Plugin & Seerr State | - (status card) | - | - | - | exists: Settings > Plugins > Seerr (`screens/seerr.rs` `Card`: on or off and the last Test connection; Seerr is reached directly, so there is no Litefin plugin state) |
| Home Screen Sections | `plugin:enabled:home-screen-sections` | on, off | off | - | out: owner |
| Local Intros | `plugin:enabled:local-intros` | on, off | off | - | exists: Settings > Plugins > Local intros (off; on, a film or an episode played from its start, no trailer or extra, first plays the server's intros for it, `GET /Items/{id}/Intros`, in the server's order and in the same player visit, each with Skip Intro for as long as it plays, which no Intro Segment setting skips on its own, and none reporting or marking anything, an intro that cannot play going on to what follows it, then the film from its start, `route/decision.rs` `Preroll`; no intros, straight to the film. The Jellyfin plugin that serves them, Local Intros, is the server's; the row stands after the Seerr and MDBList cards) |
| MDBList Ratings | `plugin:enabled:mdblist-ratings` | on, off | off | - | exists: Settings > Plugins > MDBList (`screens/mdblist.rs`; MDBList's API with the person's own key, `docs/mdblist.md`) |
| Skip Intro & Outro | `plugin:enabled:skip-intro` | on, off | on | - | exists: Plugins > Skip Intro & Outro (`appkit/skip_pill.rs` `action`: off, no Skip pill and no auto-skip; Up Next stays the Next episode setting's) |
| SyncPlay | `plugin:enabled:syncplay` | on, off | off | - | none: needs the server WebSocket; the TVs' libcurl 7.61 has none (`stores/library_poll.rs`) |

## 12. Account

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| Require PIN for this profile | per-user PIN (`pinManager`) | on, off | off | - | exists: Settings > Account > Require PIN for this profile (`screens/pin_pad.rs`, `jf/store.rs` `ProfilePin`), per Jellyfin user kept on this TV. A 4-digit PIN from the remote's number keys or the pad's own keys, entered twice, kept only as a salted PBKDF2 verifier on the user's entry beside their token (the session record's protected half), never the digits; the pad's key presses reach no log. Who's watching asks for it before picking that user, and the app started or come back into a profile with one (Show profiles when returning to the app on) opens on Who's watching, where BACK into it asks for it too, as Litefin's startup does; every other way into a kept profile (the sign-in page's BACK and its "On this TV" people) goes through the same check (`app/jf_login.rs` `pick_user`, `jf::store::profile_open`), and a fresh sign-in as that user on the sign-in page installs the server and opens Who's watching, as Litefin's add-user sign-in goes to its profiles page (`app/bridge.rs` `follow_auth_landing`). A wrong PIN is refused with a calm line; five in a row make the pad wait 30 s, a back-off Litefin's pad does not have, kept only while the app runs (a relaunch starts the count afresh). Off asks for the PIN first; signing the user out or Delete all local data removes it, a sign-in the server refused keeps it for the next one |
| Change PIN (PIN on) | - (action) | - | - | - | exists: Settings > Account > Change PIN, while a PIN is set: the current PIN, then a new one twice |
| Remember Last Active User | `pref:rememberLastActiveUser` | on, off | off | - | exists: Settings > System > Automatically Sign In (`catalog/session.rs` `auto_sign_in`); a profile with a PIN still opens on Who's watching, as Litefin's startup gate |
| Reverse Proxy Headers (Configure Headers) | per-server header list | name and value pairs | none | - | exists: Settings > Account > Reverse Proxy Headers, for the server signed in to, and the sign-in page's Proxy Headers beside Connect for the typed address before anyone signs in to it, as Litefin's server step: that page stands alone, with no rail, and the sign-in's lookup sends them to every address it tries for what was typed (an https address's never to a plain-http one), keeping them with the one that answers, as Litefin finds them by the typed address whatever its scheme (`screens/connection.rs`, `screens/jf_login.rs`, `jf/store.rs` `ServerHeaders`, sent by `net/src/net/proxy_headers.rs`); kept as each change is made, where Litefin's dialog has Save and Cancel |
| Switch Users | - (action) | - | - | - | exists: rail avatar > Switch user (`screens/account_menu.rs`) |
| Sign Out | - (action) | - | - | - | exists: rail avatar > Sign out (`screens/account_menu.rs`) |

## 13. Libraries (administrators only, placed before Backup)

JellyRust has no Backup, so the category sits after Account and before About, listed only while
the signed-in user's `/Users/Me` says `Policy.IsAdministrator` (`jf/seat.rs` `administrator`; a
401 or 403 answer hides it again).

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| Scan All Libraries | - (action) | - | - | - | exists: Settings > Libraries > Scan All Libraries (`screens/admin_libraries.rs`, `POST /Library/Refresh` through `jf/admin.rs`; JellyRust asks first, opened on Cancel, where Litefin scans on the press) |
| Refresh a library | - (action) | scan for new and updated files, search for missing metadata, replace all metadata | scan for new and updated files | - | exists: Settings > Libraries > a library > its refresh modes (`screens/admin_libraries.rs` `RefreshPage`, `POST /Items/{id}/Refresh` with Litefin's query per mode, `jf/admin.rs` `RefreshMode`) |

## 14. Backup & Restore

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| Settings Per User | `litefin:settings_per_user` | on, off | off | - | out: owner |
| Selected Backup | - (picker) | server backups, Create New Backup | - | - | out: owner |
| Backup Name (Optional) | - (text) | text | empty | - | out: owner |
| Back Up App Settings | - (action) | - | - | - | out: owner |
| Restore App Settings, Overwrite | - (action) | - | - | - | out: owner |
| Delete Backup | - (action) | - | - | - | out: owner |
| Reset Profile Settings to Global | - (action) | - | - | - | out: owner |
| Reset All Settings | - (action) | - | - | - | out: owner |

## 15. About

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| About Litefin (version) | - | - | - | - | exists: Settings > About |
| Device Specifications | - (action) | - | - | - | exists: About > Device specifications (`screens/device_info.rs`: model, webOS, platform, panel, HDR, the video and audio codecs the route planner reads, and whether they come from the TV's table) |
| GitHub Repository, Quick Issue Reporter, Companion Plugins, Discord Community, Support & Donations | - (links) | - | - | - | none: web links; JellyRust's Legal page carries its source |
| Check for updates automatically | `pref:checkForUpdates` | on, off | on | - | none: updates come through the Homebrew Channel; the app dials no update server (its peers are the household's Jellyfin and Seerr servers, `docs/seerr.md`) |
| Check for updates | - (action) | - | - | - | none: as above |

## 16. Debug

| Setting (Litefin label) | Key | Values | Litefin default | Household | JellyRust |
|---|---|---|---|---|---|
| Enable Debug Logs | `debug_logs_enabled` | on, off | off | - | exists: Debug > Enable debug logs (`nj_base::eventlog::set_enabled`: off, the app's own lines stop from the session's first read, the lab ring and the overlay included; the boot lines logged before that read and the C writers' lines (`src/main.c` boot shim, `src/starfish.c` player seam, `src/crashtrace.c`) still reach the file, and `src/main.c` truncates it at every launch whatever the switch says, so off keeps this launch's lines, not an earlier launch's) |
| Show Debug Overlay (logs on) | `debug_overlay_enabled` | on, off | off | - | exists: Debug > Show debug overlay (`app/debug_overlay.rs`: the event log's newest redacted lines, over the page and the player, while Enable debug logs is on; it steps aside while a surface is up (Settings, a menu, a player panel), so even Full by Full never covers the page that turns it off) |
| Upload Logs | - (action) | - | - | - | none: JellyRust uploads nothing (telemetry removed) |
| Enable Movi Engine Logs | `debug_movi_logs` | on, off | off | - | none: the Movi player is desktop and web only |
| Enable ExoPlayer Debug Logs | `debug_exoplayer_logs` | on, off | off | - | none: Android only |
| Overlay Width | `debug_width` | small, medium, large, full | small | - | exists: Debug > Overlay width (`app/debug_overlay.rs` `geometry`) |
| Overlay Height | `debug_height` | small, medium, large, full | small | - | exists: Debug > Overlay height |
| Overlay Position | `debug_position` | top-left, top-right, bottom-left, bottom-right | bottom-right | - | exists: Debug > Overlay position |
| Performance Diagnostics HUD | (performance launcher) | on, off | off | - | exists: player More menu > Stats for nerds (`appkit/more_menu.rs`, `app/diagnostics.rs`), player only |
| HUD Display Mode | `debug_perf_mode` | full, compact | full | - | exists: Debug > HUD display mode (`app/diagnostics.rs`; Compact is the panel's head: title, identity and verdict) |
| HUD Screen Position | `debug_perf_position` | top-right, top-left, bottom-right, bottom-left | top-right | - | exists: Debug > HUD screen position (`app/diagnostics.rs`; the default is the top left, where the panel always stood, not Litefin's top right) |
| Performance Profiling Collector | (performance launcher) | on, off | off | - | none: a developer profiler; JellyRust is profiled from the Mac |
| Upload Performance Report | - (action) | - | - | - | none: JellyRust uploads nothing |
| localStorage Usage | - (read-out) | - | - | - | exists: Settings > Privacy & data (what is stored on the TV) |
| Clear Image Cache | - (action) | - | - | - | exists: Settings > Privacy & data > Delete all local data (all of it, not images alone) |
| Clear Debug Filter History | - (action) | - | - | - | none: JellyRust has no log filters |
| Clear All Caches | - (action) | - | - | - | exists: Settings > Privacy & data > Delete all local data |
| Module Filters, Enable All Filters, Disable All Filters | `debug_filter_*` | per Litefin module | all on | - | none: filters for Litefin's JS modules |

Server-side `UserConfiguration` fields with no Litefin row, and where JellyRust edits them (all
saved to the account, `jf/preferences.rs`): `OrderedViews` (exists: Settings > Home > Library
order), `MyMediaExcludes` (exists: Settings > Home > Show in My Media), `LatestItemsExcludes`
(exists: Settings > Home > Show in Recently Added; `jf/api.rs` `home_shelves` skips the hidden
libraries, since the server applies it only to an unscoped Latest), `GroupedFolders` (exists:
Settings > Home > Grouped folders), `DisplayMissingEpisodes` (exists: Settings > Details page >
Show missing episodes; a missing episode is marked Missing, or Unaired while its air date is still
to come, on its season card and its own page, and does not play: its card, its menu's Play from Start, its own page and a
show's first-episode Play pass it over) and
`EnableNextEpisodeAutoPlay` (exists: Settings > Playback > Next episode's Off, while signed in;
Litefin keeps its own `player:enableNextEpisodeAutoPlay`). `DisplayCollectionsView` has no row:
the server stores it and reads it nowhere, jellyfin-web dropped its switch, and the only meaning
it could take, a Collections library in My Media, needs a box-set library page JellyRust does not
have (My Media lists only the libraries it opens, `jf/convert.rs` `view_item_types`).

## Feature groups

- `mdblist-awards`: Show Awards Badges. Needs a source of awards: MDBList's API reports none
  (api.mdblist.com docs); Litefin's badges come from the MDBList Ratings Jellyfin server plugin's
  own award datasets (`/Plugins/MdbListRatings/AwardsByImdb`) and its icons, which JellyRust,
  asking MDBList directly (`docs/mdblist.md`), does not read. An owner decision: read that plugin
  when the server has it, or another awards source.
- `subtitle-fonts`: Subtitle Font, ASS Font Family. The package ships one Latin subtitle face,
  Inter (today's, Litefin's `inter`), and per-script Noto Bold faces cut without Latin that answer
  to Inter's family (`player/ass/fonts.rs`), so a picker would hold Inter alone. Every other face
  needs its font files bundled, which costs package size and a licence review; Poppins ships as
  the UI face, but as a subtitle face it would lose the per-script fallbacks, which are cut against
  Inter.
- Options of rows that exist (no row of their own in the counts): `osd-stealth`, OSD Layout's
  hidden, an OSD that stays away until Down is held; `osd-button-shapes`, OSD Button Shape's
  organic leaf and hexagon, corner radii per corner and a polygon fill the renderer lacks;
  `up-next-styles`, Up Next Style's compact and button cards, each with its own layout and
  countdown; `up-next-small-scales`, Up Next Scale's 0.5 and 0.75, whose 7 to 15 px card type is
  under the 16 px rung Litefin's type sizes stop at (`theme::size::lf`); `truehd-passthrough`,
  TrueHD Passthrough Force State's enable, the TrueHD bitstream handed to the TV, which the Starfish
  Load cannot name (`player/engine.rs` `audio_payload_codec`), so JellyRust converts it to AC-3.
- `card-label-scale`: Card Label Scale's 80% to 95%, and the scale off Home. Type sits on
  `theme::size` rungs, and those steps want a subtitle of 12.8 to 15.2 px, below the ladder's 16;
  the Library, Search, Person and Details build their pitches from the 100% block
  (`ui/card_row.rs` `UNDER_LABEL_H`), so scaling their labels means making each pitch follow the
  step as Home's does.
- `card-size-scale`: Card Size Scale off Home. Litefin grows every classic row with it
  (`VirtualCardRow`, which its Details, Library, Favorites and Discover pages share); JellyRust's
  Details rows, Library shelves, Favorites and Discover build their rows and page pitches from the
  100% box (`RowStyle::HOME`, `RowStyle::EPISODE`), so each needs both to follow the step as
  Home's do (`screens/home/mod.rs` `style`).
- `content-edge`: Sidebar Mode's Always hidden and Hidden in details, whose rail exists: Litefin's
  `#page-container` then starts at x 0 and the page widens into the rail's column, where
  JellyRust's pages keep their 100px edge. Every page's layout constants are built from
  `ui/consts.rs` `CONTENT_LEFT` (the rows' `RowStyle::HOME`, the poster grid, the details split,
  the hero copy, the Settings menu), most of them `const`, so each would have to follow a
  published content edge instead.
- `live-tv`: Hide Live TV from My Media. JellyRust has no Live TV page for the tile to open, so My
  Media lists only the libraries it opens (`jf/api.rs` `home_shelves`); showing it needs that page.

## Accent swatches (ThemeColorModal)

| Name | Hex |
|---|---|
| Litefin Purple Blue | `#6b6ede` |
| Jellyfin Blue | `#00a4dc` |
| Litefin Blue | `#007aff` |
| Royal Blue | `#2962ff` |
| Deep Purple | `#6200ea` |
| Lavender | `#af52de` |
| Purple Haze | `#9d50bb` |
| Magenta | `#d500f9` |
| Pink | `#ff2d55` |
| Rose | `#ff007f` |
| Red | `#f44336` |
| Orange | `#ff9800` |
| Amber | `#ffc107` |
| Yellow | `#ffeb3b` |
| Lime | `#c6ff00` |
| Green | `#4caf50` |
| Emerald | `#00c853` |
| Mint | `#00c7be` |
| Teal | `#009688` |
| Cyan | `#00bcd4` |
| Sky | `#03a9f4` |
| Ocean | `#0077be` |
| Slate | `#607d8b` |
| Graphite | `#3a3a3c` |
| Silver | `#9e9e9e` |
| Coffee | `#795548` |
| Brown | `#a2845e` |
| Copper | `#b87333` |
| Gold | `#d4af37` |
| White | `#ffffff` |
| Periwinkle | `#8F9FFF` |
| Emerald Green | `#00A86B` |
| Turquoise | `#40E0D0` |
| Warm Amber | `#FFBF00` |
| Rose Gold | `#B76E79` |
| Midnight Indigo | `#4B0082` |
| Coral | `#FF6F61` |
| Aqua Marine | `#7FFFD4` |
| Fresh Mint | `#3EB489` |
| Electric Lime | `#7FFF00` |
| Indigo | `#5856d6` |
| Sea Green | `#2E8B57` |
| Cadet Blue | `#5F9EA0` |
| Burnt Orange | `#CC5500` |
| Dark Turquoise | `#00CED1` |
| Firebrick | `#B22222` |
| Olive | `#708238` |
| Plum | `#8E4585` |
| Deep Sky | `#00BFFF` |
| Royal Purple | `#7851A9` |

The modal has no free-form colour entry. A colour not in the list shows as its hex.

## Theme modes (LayoutManager)

Background and background-alt, surface, card and primary text as `LayoutManager` sets them.
"Signature" is the mode's own accent, applied when the mode is picked unless the user chose a
colour, and the colour Override Theme Color switches to. Lighter Background swaps background and
background-alt in the four modes that offer it.

| Mode (label) | Background | Background-alt | Surface | Card | Text | Signature |
|---|---|---|---|---|---|---|
| `black` (Black (OLED)), the default | `#000000` | `#000000` | `#0a0a0a` | `#080808` | `#ffffff` | - |
| `ambient` (Ambient Glow) | `#0a0b0c` | `#070809` | white .035 | white .045 | `#ffffff` | - |
| `ember` (Ember) | `#0d0906` | `#150d07` | rgba(255,158,84,.05) | rgba(255,158,84,.08) | `#fff4ea` | `#e8853c` |
| `sunset` (Sunset) | `#1c142e` | `#241938` | rgba(255,148,108,.06) | rgba(255,148,108,.09) | `#ffffff` | `#ff7a54` |
| `nocturne` (Nocturne) | `#0c0e13` | `#12151d` | rgba(214,224,240,.045) | rgba(214,224,240,.07) | `#f6f2ea` | `#d8b25c` |
| `abyss` (Abyss) | `#06111c` | `#03101a` | rgba(140,220,215,.04) | rgba(140,220,215,.07) | `#eff7f6` | `#35d0cc` |
| `cyberpunk` (Cyberpunk) | `#0a0713` | `#100b1e` | rgba(150,120,255,.045) | rgba(150,120,255,.07) | `#f2f4ff` | `#ff2d78` |
| `tinted` (Tinted) | derived from the accent | derived | derived | derived | derived | - |
| `tinted-light` (Light Tinted) | derived from the accent | derived | derived | derived | derived | - |
| `classic-dark` (Dark Classic) | `#101010` | `#151515` | `#1a1a1a` | `#151515` | `#ffffff` | - |
| `frost` (Frost) | `#e8f1f6` | `#dde9f1` | white .72 | `#ffffff` | `#1b2c38` | `#3d9be9` |
| `paper` (Paper) | `#f2ead9` | `#e9dfca` | `#faf5ea` | `#f9f3e6` | `#332a1f` | `#8a5a33` |
| `classic-light` (Light Classic) | `#fdfdfd` | `#f5f5f5` | `#ffffff` | `#ffffff` | `#101010` | - |

The tinted modes derive every surface from the accent. Tinted (`themeUtils.getTintedColors`): the
accent's hue at 45 % of its saturation, kept within 20 to 45, at lightness 7 (background), 11
(background-alt), 15 (surface), 19 (card), 26 (card hover) and 22 (divider), with `tinted.css`' white,
white .7 and white .5 text. Light Tinted (`getTintedLightColors`): 55 % of the saturation within 18 to
40, at lightness 26, 20, 22, 31, 38 and 35, its primary text the hue at lightness 93 (saturation at
most 20), its secondary and tertiary `rgba(242,237,230,.75)` and `.5`.

## Counts

Rows per status, across all sixteen tables (361 rows):

| Status | Rows |
|---|---|
| `exists` | 291 |
| `fixed` | 1 |
| `new: S1` | 1 |
| `feature` | 5 |
| `out` | 16 |
| `none` | 47 |

Per category:

| Category | Rows | exists | fixed | new | feature | out | none |
|---|---|---|---|---|---|---|---|
| 1. Display | 40 | 30 | 1 | 1 | 0 | 0 | 8 |
| 2. Layout | 26 | 24 | 0 | 0 | 0 | 2 | 0 |
| 3. Home | 39 | 35 | 0 | 0 | 1 | 2 | 1 |
| 4. Details Page | 25 | 22 | 0 | 0 | 1 | 2 | 0 |
| 5. Sidebar | 19 | 17 | 0 | 0 | 1 | 0 | 1 |
| 6. Player OSD | 30 | 30 | 0 | 0 | 0 | 0 | 0 |
| 7. Playback | 62 | 45 | 0 | 0 | 0 | 0 | 17 |
| 8. Subtitles | 44 | 39 | 0 | 0 | 2 | 0 | 3 |
| 9. Performance | 22 | 16 | 0 | 0 | 0 | 1 | 5 |
| 10. Controls | 8 | 8 | 0 | 0 | 0 | 0 | 0 |
| 11. Plugins | 7 | 4 | 0 | 0 | 0 | 1 | 2 |
| 12. Account | 6 | 6 | 0 | 0 | 0 | 0 | 0 |
| 13. Libraries (administrators only, placed before Backup) | 2 | 2 | 0 | 0 | 0 | 0 | 0 |
| 14. Backup & Restore | 8 | 0 | 0 | 0 | 0 | 8 | 0 |
| 15. About | 5 | 2 | 0 | 0 | 0 | 0 | 3 |
| 16. Debug | 18 | 11 | 0 | 0 | 0 | 0 | 7 |

Rows per feature group:

| Feature | Rows |
|---|---|
| `content-edge` | 1 |
| `live-tv` | 1 |
| `mdblist-awards` | 1 |
| `subtitle-fonts` | 2 |
