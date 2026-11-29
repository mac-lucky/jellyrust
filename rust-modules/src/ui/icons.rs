//! Vector icon assets (SVG) rasterized at runtime into tinted GL textures — the iOS-style
//! "ship the vector, render at runtime" approach. Each icon lives as an SVG file under
//! assets/icons/ (authored as a white #ffffff mask), embedded via include_str!. On first use
//! at a given pixel size we rasterize it (nj_gfx::svg → nanosvg), upload it once as a GL texture
//! (cached), and draw it through the Painter with a per-state tint. Main/GL-thread only.
//!
//! ## Authoring contract (what an asset may contain)
//!
//! The result is a **mask**: only alpha survives, so gradients and multi-colour fills are wasted
//! and the tint is the whole colour story. Beyond that, two rules that are not obvious until a
//! mark looks wrong on the panel — both verified by rasterizing through `src/svg.c` itself:
//!
//! 1. **A mark is ONE `<path>`; a composite mark is that path's overlapping SUBPATHS.** Subpaths
//!    of one path are winding-unioned by the rasterizer, so the joins carry no seam. Separate
//!    `<circle>`/`<path>` ELEMENTS are alpha-composited instead — `a1 + a2(1-a1)` — so wherever
//!    two antialiased edges run together the union lands at ~0.75 alpha and the mark wears a
//!    visible crease. The pre-redraw `popcorn-spilled.svg` did exactly that (140/255 at 34px,
//!    16/255 at 136px — a composite seam gets WORSE with resolution, which is how it tells itself
//!    apart from a real notch).
//! 2. **Every subpath winds the same way** (these are all clockwise). Nonzero fill turns a
//!    counter-clockwise subpath into a HOLE punched through whatever it overlaps, which looks
//!    like a rasterizer bug and is not one.
//!
//! Grade a new mark by rasterizing it at its real draw size and at 4×: full opacity reached, no
//! sub-255 pixel more than 2px inside the ink except where the geometry really is notched (it
//! resolves to a clean gap at 4×), and no ink on the border.
#![allow(dead_code)]
use nj_gfx::gfx::upload_rgba;
use crate::ui::{Painter, Rect};
use std::os::raw::c_uint;
use std::ptr::addr_of_mut;

// `Debug` so a host test can name the glyph it expected: `widgets`' play-indicator table grades
// an Option<Icon> per cell and an assertion that cannot print the two sides is one nobody reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    /// Two people joined by one agreement line. A one-colour stroked mask that NanoSVG can
    /// rasterize at icon and artwork sizes without unsupported filters.
    Agreement,
    Audio,
    Check,
    Chevron, // points RIGHT; the directional variants below are separate masks (the
    // rasterizer draws untransformed, so direction is per-asset, not a rotation)
    ChevronDown,
    ChevronUp,
    /// Points LEFT — the route crumb's mark, and the mirror of [`Icon::Chevron`] rather than a
    /// second drawing: same viewBox, same stroke, the path reflected about x=12, so the two share
    /// one [`ink_x`] entry and a row's drill-in chevron and a crumb's return chevron are visibly
    /// the same object pointing two ways.
    ChevronLeft,
    /// The watch-state ACTIONS, as **filled** discs: a check knocked out of one for "Mark as
    /// Watched", a minus knocked out of one for "Mark as Unwatched" (`screens::item_menu::state_rows`).
    /// Filled is the rule, not a preference: it is what stops an ACTION being read as a STATE. The
    /// leading column carries a picker's bare tick or an action's glyph and nothing else — a switch
    /// states itself as a word at the row's trailing edge (`Row::toggle`), so a hollow circle here
    /// would be a third grammar for the same column. (There was one, briefly, on 2026-08-13: a
    /// ring/ticked-ring pair. The design system deleted both assets the same evening.)
    ///
    /// Both are one `<path>` with **`fill-rule="evenodd"`**, which is how the mark is knocked out of
    /// the disc — the one place this set departs from the all-subpaths-wind-the-same-way rule above,
    /// and it is load-bearing: under nonzero the knockout fills solid and the mark disappears.
    /// Verified through `src/svg.c` itself at 26px and 4×, where the gap resolves clean.
    CheckCircleFill,
    /// See [`Icon::CheckCircleFill`].
    MinusCircleFill,
    /// A bare horizontal stroke — the "remove" half of the bare [`Icon::Check`], for a control that
    /// is ALREADY a circle (a hero or detail disc button), where a filled disc inside a disc would
    /// be two circles saying one thing. Its user is the detail hero's *mark unwatched* disc, beside
    /// a `Check` on the same ground: the pair `detail::hero_ctls` draws for a part-watched item.
    Minus,
    Play,
    /// Counter-clockwise circular arrow (↺) — **the detail hero's restart disc, and only that**.
    ///
    /// It is the same ACTION as [`Icon::PlayStart`], which is normally how a second mark gets
    /// deleted, and this one was — on 2026-08-21, on exactly that reasoning. It came back the next
    /// day because the argument had the wrong scope. Cross-surface consistency is worth having,
    /// but it loses to DISCRIMINABILITY WITHIN A ROW, and the hero is the only place these two
    /// facts collide: the disc sits ~20px from the Play/Resume pill, it is icon-ONLY at rest (the
    /// verb is behind the unfurl, so it exists for a fraction of a second on focus and never for
    /// the control beside it), and `play-start` is a play triangle with a bar — at three metres,
    /// the pill's ▶ with a tick of extra ink. Two controls that start playback, distinguished by
    /// a 3px stem.
    ///
    /// The menu ROW has neither problem: its glyph is 20px from the words *Play from Start*, and
    /// nothing beside it is a play triangle. So the row keeps `PlayStart` and the disc takes this,
    /// and the divergence is the point rather than drift — see [`Icon::PlayStart`].
    Restart,
    /// A play triangle knocked out of a landscape frame — the detail hero's Trailer disc and
    /// the item menu's Play Trailer row. One path, evenodd knockout, same construction as
    /// [`Icon::CheckCircleFill`].
    Trailer,
    Info,
    /// Warning triangle — `info.svg`'s sibling (same 24 viewBox, 2.2 stroke, round caps/joins,
    /// dot-and-bar inverted). From `Plex Pass Awareness.dc.html`: the facts row's HDR chip at
    /// ~24px and the playback-failed read-out at 96px. Outline, not filled — a solid triangle
    /// reads as an error state where this marks a warning or a verdict already worded in text.
    Alert,
    User,
    Backspace,
    /// A screen with a play triangle — the item menu's "Go to Episode" leading glyph.
    Episode,
    /// A stack of layers — the item menu's "Go to Show" leading glyph (a series of episodes).
    Show,
    /// A portrait card with a second one behind it — a COLLECTION, drawn by the neutral tile of a
    /// collection that has no artwork of its own (`ui::collection_tile`). Two stroked elements
    /// that never touch (a unit of air between them), so rule 1's crease cannot form.
    Collection,
    /// A play triangle behind a leading bar — **"Play from Start"** (restart, not resume), worn by
    /// the card menu's row of that name and by nothing else.
    ///
    /// It is the better mark of the two, and that is why it has the surface where a mark is only
    /// reinforcement: it says *from the beginning*, where [`Icon::Restart`]'s `↺` says *again*,
    /// which is a different promise from the one the press keeps. What it cannot do is be the sole
    /// carrier of "this is not the Play button" while standing next to the Play button — a
    /// triangle-plus-bar against a triangle, both icon-only, at three metres. That is the hero
    /// disc's whole job, so the hero takes `Restart` instead.
    ///
    /// **The two are one action deliberately drawn twice, and the split is by SURFACE, not by
    /// accident**: wherever the verb is written out beside the glyph, this is the mark. Read
    /// [`Icon::Restart`] before reconciling them — they were reconciled once, on 2026-08-21, and it
    /// was wrong.
    PlayStart,
    /// An X — "remove this" (the item menu's Remove from Continue Watching row).
    Close,
    /// The magnifier — the only pill in the shared top strip that is a MARK instead of a word
    /// (`ui_kits/tv-app/SearchScreen.jsx`). Drawn at 1.15× the strip's own type rung, inked exactly as a
    /// label would be, so it reads as one of the row rather than as an ornament on it.
    ///
    /// ONE `<path>`, two subpaths (the ring as a pair of half-arcs, then the handle), both STROKED
    /// — `info.svg`'s construction, and the reason it is one element rather than a `<circle>` plus
    /// a `<line>`: separate elements alpha-composite, and where the handle meets the ring their two
    /// antialiased edges would land at ~0.75 and wear a visible crease (see the module doc). The
    /// handle also starts just outside the ring, so the round caps close the joint without the two
    /// strokes overlapping at all.
    Search,
    // ---- review-score marks (the detail hero's ratings row) ----
    //
    // These are OUR OWN drawings, not reproductions. Rotten Tomatoes' marks — the fruit, the
    // Certified Fresh seal, the popcorn tub — were shipped here until 2026-08-02 and removed:
    // there is no licensing route for them (RT's developer programme is closed to unofficial
    // projects and `developer.fandango.com` does not resolve), and redrawing a mark is the
    // standard infringement pattern rather than a defence. The provider is now NAMED in text
    // instead, which is referential use and needs no licence — so the glyph no longer has to say
    // *whose* score this is. It only has to carry the VERDICT, which is what these four do.
    //
    // Two layers per mark for the same reason as before: the rasterizer renders a MASK and the
    // colour is the tint (`theme::RATING_*`), so a two-tone mark needs two masks at one rect.
    // Both critic layers share one 26×26 viewBox and register exactly.
    /// The tomato's body. Tinted [`theme::RATING_FRESH`] for a ripe score and
    /// [`theme::RATING_CERTIFIED`] for the rarer Certified bar — the SAME fruit struck in gold,
    /// not a seal, which is the one substantive simplification against the retired art.
    Tomato,
    /// The stem-and-sepals over [`Icon::Tomato`]. Painted [`theme::RATING_LEAF`] on a fresh or
    /// certified body and [`theme::RATING_MUTED`] on a hollow one. Its base sits INSIDE the body's
    /// silhouette, so the two masks overlap solidly instead of meeting at a seam.
    TomatoCalyx,
    /// A rotten score: the same fruit drained to an outline. A stroked ring rather than a splat —
    /// the negation is "the colour has gone out of it", which needs no second device.
    TomatoHollow,
    /// The audience mark: a CROWD — two figures under one shoulder line, so it reads as "many
    /// people" rather than "a person". One layer, and the only mark here with four elements in it:
    /// permitted because none of them touch (heads clear their bodies by ~2.5 units and the two
    /// figures do not overlap in x), so there is no antialiased seam for them to composite across.
    /// It negates by DRAINING to [`theme::RATING_MUTED`] rather than going hollow: a single fruit
    /// can carry an outline, but outlining every shape in a crowd is a tangle of strokes at 30px.
    Crowd,
    // ---- read-out glyphs (the 112px mark `StatusOverlay::page` draws above a page-filling
    // `Failed` verdict — spec "1A") ----
    //
    // Twelve marks, one family: a BASE says what is involved (a server, plex.tv, an account, a
    // sign-in's stored key, a profile roster, a wait's clock), a BADGE knocked out of it says what
    // went wrong (a plus/minus/x/question/alert), and `auth::incident::IncidentContext::
    // readout_glyph` is the ONE place that reads an `IncidentKind` and picks which. `WifiSlash`
    // stands alone — there is no server to blame when the TV itself has no link. Drawn by
    // `tools/readout-glyphs.py` (`shapely` polygon booleans, not hand-authored paths) because the
    // badge's knockout is `fill-rule="evenodd"` — see [`Icon::CheckCircleFill`]'s doc for why that
    // is the one place this module's "every subpath winds the same way" rule does not hold — and a
    // hand-drawn badge-on-base composite would recreate exactly the seam that doc warns about.
    /// A clock, alert badge — a wait that ran out (`IncidentKind::PinExpired`/`LinkStalled`).
    ClockBadgeAlert,
    /// A cloud, alert badge — plex.tv answered but with an error, or the app's own machinery
    /// failed (an `Internal` cause, the closest honest read among these twelve).
    CloudBadgeAlert,
    /// A globe, minus badge — plex.tv did not answer and the failure is not DNS or TLS.
    GlobeBadgeMinus,
    /// A globe, question badge — plex.tv could not be found (DNS).
    GlobeBadgeQuestion,
    /// A key, alert badge — the sign-in could not be saved or read back
    /// (`IncidentKind::SaveFailed`/`StoredLocked`).
    KeyBadgeAlert,
    /// A lock, alert badge — plex.tv could not be reached securely (TLS).
    LockBadgeAlert,
    /// Two people, alert badge — a profile switch failed (`IncidentKind::ProfileSwitch`).
    PeopleBadgeAlert,
    /// One person, X badge — plex.tv refused the account token (`IncidentKind::Authorization`).
    PersonBadgeXmark,
    /// A server, minus badge — a known server did not answer (Home's and the Library's own
    /// "can't reach" verdict, and `Discovery(Silent)` targeting `Servers`).
    ServerBadgeMinus,
    /// A server, plus badge — the account has no server at all (`DiscoveryClass::NoServers`).
    ServerBadgePlus,
    /// A server, X badge — a server answered and refused (`DiscoveryClass::Refused`).
    ServerBadgeXmark,
    /// A crossed-out wifi arc — no internet to even reach plex.tv (`IncidentKind::PinCreate`).
    WifiSlash,
    /// A server, no badge — the server a sign-in is talking to (`screens::jf_login`'s server card
    /// and its Recent row).
    Server,
    /// A phone — Quick Connect, approved from a phone or computer (`screens::jf_login`).
    Phone,
    /// A plus — the who's-watching screen's *Add user* tile (`screens::jf_users`).
    Plus,
    /// An open padlock — a server reached without encryption (`screens::jf_login`).
    LockOpen,
    /// Remix Icon `shuffle-line` (Apache-2.0): the Library's Shuffle control (Litefin 6).
    Shuffle,
    /// Remix Icon `filter-3-line`, three falling bars: the Library's Sort control (Litefin 6).
    Sort,
    /// Remix Icon `filter-line`, a funnel: the Library's Filter control (Litefin 6).
    Filter,
    /// Remix Icon `layout-grid-line`: the Library's View Mode control (Litefin 6).
    ViewMode,
    /// Litefin's rail marks (`docs/litefin-look.md` 3), Remix Icon paths as its sidebar draws
    /// them: the OUTLINE variant idle, the `*Fill` variant on the current page or under focus.
    /// Outlines punch their counters with opposite-winding subpaths, which is the hole the
    /// nonzero rule is meant to make here.
    Home,
    HomeFill,
    SearchLine,
    SearchFill,
    Libraries,
    LibrariesFill,
    Settings,
    SettingsFill,
    /// …and the Libraries popover's row marks, by library type.
    LibraryMovies,
    LibraryMoviesFill,
    LibraryTv,
    LibraryTvFill,
    /// The rail's account item when the user has no picture.
    Account,
    AccountFill,
    /// A filled five-point star (Remix Icon `star-fill`) — the detail meta row's community rating
    /// mark, tinted [`crate::ui::theme::RATING_STAR`].
    Star,
    /// The player OSD's previous-item button at rest; [`Icon::SkipBackFill`] while focused. Remix Icon, as Litefin draws them (`docs/litefin-look.md` 10): every OSD button shows the outline at rest and the filled cut on focus.
    SkipBack,
    SkipBackFill,
    /// The OSD's next-item button (outline / [`Icon::SkipForwardFill`]).
    SkipForward,
    SkipForwardFill,
    /// The OSD's previous-chapter button (outline / [`Icon::RewindStartFill`]).
    RewindStart,
    RewindStartFill,
    /// The OSD's next-chapter button (outline / [`Icon::SpeedEndFill`]).
    SpeedEnd,
    SpeedEndFill,
    /// The OSD's rewind button: back the Skip interval (Litefin has one cut, worn focused and not).
    Replay10,
    /// The OSD's forward button (one cut, as [`Icon::Replay10`]).
    Forward10,
    /// The OSD's play/pause circle while paused (outline / [`Icon::PlayFill`]).
    PlayLine,
    PlayFill,
    /// The OSD's play/pause circle while playing (one cut).
    PauseLine,
    /// The OSD's subtitles button (outline / [`Icon::ClosedCaptioningFill`]).
    ClosedCaptioning,
    ClosedCaptioningFill,
    /// The OSD's audio button (outline / [`Icon::SpeakerFill`]).
    Speaker,
    SpeakerFill,
    /// The OSD's chapters button (outline / [`Icon::BookOpenFill`]).
    BookOpen,
    BookOpenFill,
    /// The app's own mark, the jellyfish of `assets/logo.svg` with its play knocked out, as a mask:
    /// the sign-in brand pane's logo (`widgets::draw_login_brand`).
    BrandMark,
    /// A closed padlock, outlined — the password input's mark (`screens::jf_login`).
    Lock,
    /// Remix Icon's heart, outline and filled — the detail page's Favorite action, as Litefin's
    /// details draw it (`docs/litefin-look.md` 5 Actions row).
    Heart,
    HeartFill,
    /// The rail's Favorites (a heart) and Random (a die with pips) items, outline and filled, as
    /// Litefin's other rail marks ([`Icon::Home`]).
    Favorites,
    FavoritesFill,
    Random,
    RandomFill,
    /// The Settings categories' marks (`screens::family::SettingsCategory::icon`), outline and
    /// filled, as Litefin's settings list draws them (`docs/litefin-look.md` 9). Libraries reuses
    /// the rail's [`Icon::Libraries`] pair, the same glyph.
    Display,
    DisplayFill,
    Layout,
    LayoutFill,
    Home2,
    Home2Fill,
    Details,
    DetailsFill,
    Sidebar,
    SidebarFill,
    Osd,
    OsdFill,
    PlayCircle,
    PlayCircleFill,
    Subtitles,
    SubtitlesFill,
    Performance,
    PerformanceFill,
    Controls,
    ControlsFill,
    Plugins,
    PluginsFill,
    AccountCircle,
    AccountCircleFill,
    About,
    AboutFill,
    // ---- seerr-discover slice: the rail's Discover item and a Seerr card's requested mark
    Discover,
    DiscoverFill,
    Clock,
    // ---- controls-debug slice: the Settings Debug category's mark
    Debug,
    DebugFill,
    // ---- player-extras slice: Litefin's Ghost Mode mark (Majesticons `ghost-line`), the details
    // page's Ghost Mode disc and the player's Ghost Mode badge
    Ghost,
}

/// **Where a mark's INK sits inside its 24-unit viewBox**, as `(left, right)` fractions.
///
/// Here rather than in the screens because it is a property of the ASSET. Two screens had already
/// transcribed it independently and in two different shapes — `player_hud`'s transport slot carried
/// an `(l, r)` tuple per glyph so the gap after the elapsed clock is measured to ink rather than to
/// box, and `home`'s hero pager carried a single leading bearing for `chevron.svg` — with nothing in
/// either file pointing back at the `.svg` whose numbers they are. `assets/icons/*.svg` is exactly
/// the kind of file that gets re-drawn (this module's own doc invites it), and a re-draw moved both
/// of those silently: no compile error, no test.
///
/// Default `(0.0, 1.0)` is "ink fills the box", which is what an unmeasured mark is assumed to do
/// and what every caller wanted before any of this existed.
pub(crate) const fn ink_x(id: Icon) -> (f32, f32) {
    match id {
        Icon::Play => (6.0 / 24.0, 20.0 / 24.0),
        // One entry for the mirrored pair: the reflected path has the same ink bounds.
        Icon::Chevron | Icon::ChevronLeft => (7.5 / 24.0, 16.5 / 24.0),
        _ => (0.0, 1.0),
    }
}

fn src(id: Icon) -> &'static str {
    match id {
        Icon::Agreement => include_str!("../../../assets/icons/agreement.svg"),
        Icon::Audio => include_str!("../../../assets/icons/audio.svg"),
        Icon::Check => include_str!("../../../assets/icons/check.svg"),
        Icon::Chevron => include_str!("../../../assets/icons/chevron.svg"),
        Icon::ChevronLeft => include_str!("../../../assets/icons/chevron-left.svg"),
        Icon::ChevronDown => include_str!("../../../assets/icons/chevron-down.svg"),
        Icon::ChevronUp => include_str!("../../../assets/icons/chevron-up.svg"),
        Icon::CheckCircleFill => include_str!("../../../assets/icons/check-circle-fill.svg"),
        Icon::MinusCircleFill => include_str!("../../../assets/icons/minus-circle-fill.svg"),
        Icon::Minus => include_str!("../../../assets/icons/minus.svg"),
        Icon::Play => include_str!("../../../assets/icons/play.svg"),
        Icon::Restart => include_str!("../../../assets/icons/restart.svg"),
        Icon::Trailer => include_str!("../../../assets/icons/trailer.svg"),
        Icon::Info => include_str!("../../../assets/icons/info.svg"),
        Icon::Alert => include_str!("../../../assets/icons/alert.svg"),
        Icon::User => include_str!("../../../assets/icons/user.svg"),
        Icon::Backspace => include_str!("../../../assets/icons/backspace.svg"),
        Icon::Episode => include_str!("../../../assets/icons/episode.svg"),
        Icon::Show => include_str!("../../../assets/icons/show.svg"),
        Icon::Collection => include_str!("../../../assets/icons/collection.svg"),
        Icon::PlayStart => include_str!("../../../assets/icons/play-start.svg"),
        Icon::Close => include_str!("../../../assets/icons/close.svg"),
        Icon::Search => include_str!("../../../assets/icons/search.svg"),
        Icon::Tomato => include_str!("../../../assets/icons/tomato.svg"),
        Icon::TomatoCalyx => include_str!("../../../assets/icons/tomato-calyx.svg"),
        Icon::TomatoHollow => include_str!("../../../assets/icons/tomato-hollow.svg"),
        Icon::Crowd => include_str!("../../../assets/icons/crowd.svg"),
        Icon::ClockBadgeAlert => include_str!("../../../assets/icons/clock-badge-alert.svg"),
        Icon::CloudBadgeAlert => include_str!("../../../assets/icons/cloud-badge-alert.svg"),
        Icon::GlobeBadgeMinus => include_str!("../../../assets/icons/globe-badge-minus.svg"),
        Icon::GlobeBadgeQuestion => include_str!("../../../assets/icons/globe-badge-question.svg"),
        Icon::KeyBadgeAlert => include_str!("../../../assets/icons/key-badge-alert.svg"),
        Icon::LockBadgeAlert => include_str!("../../../assets/icons/lock-badge-alert.svg"),
        Icon::PeopleBadgeAlert => include_str!("../../../assets/icons/people-badge-alert.svg"),
        Icon::PersonBadgeXmark => include_str!("../../../assets/icons/person-badge-xmark.svg"),
        Icon::ServerBadgeMinus => include_str!("../../../assets/icons/server-badge-minus.svg"),
        Icon::ServerBadgePlus => include_str!("../../../assets/icons/server-badge-plus.svg"),
        Icon::ServerBadgeXmark => include_str!("../../../assets/icons/server-badge-xmark.svg"),
        Icon::WifiSlash => include_str!("../../../assets/icons/wifi-slash.svg"),
        Icon::Server => include_str!("../../../assets/icons/server.svg"),
        Icon::Phone => include_str!("../../../assets/icons/phone.svg"),
        Icon::Plus => include_str!("../../../assets/icons/plus.svg"),
        Icon::Star => include_str!("../../../assets/icons/star-fill.svg"),
        Icon::LockOpen => include_str!("../../../assets/icons/lock-open.svg"),
        Icon::Shuffle => include_str!("../../../assets/icons/shuffle.svg"),
        Icon::Sort => include_str!("../../../assets/icons/sort.svg"),
        Icon::Filter => include_str!("../../../assets/icons/filter.svg"),
        Icon::ViewMode => include_str!("../../../assets/icons/view-mode.svg"),
        Icon::Home => include_str!("../../../assets/icons/home-line.svg"),
        Icon::HomeFill => include_str!("../../../assets/icons/home-fill.svg"),
        Icon::SearchLine => include_str!("../../../assets/icons/search-line.svg"),
        Icon::SearchFill => include_str!("../../../assets/icons/search-fill.svg"),
        Icon::Libraries => include_str!("../../../assets/icons/libraries-line.svg"),
        Icon::LibrariesFill => include_str!("../../../assets/icons/libraries-fill.svg"),
        Icon::Settings => include_str!("../../../assets/icons/settings-line.svg"),
        Icon::SettingsFill => include_str!("../../../assets/icons/settings-fill.svg"),
        Icon::LibraryMovies => include_str!("../../../assets/icons/library-movies-line.svg"),
        Icon::LibraryMoviesFill => include_str!("../../../assets/icons/library-movies-fill.svg"),
        Icon::LibraryTv => include_str!("../../../assets/icons/library-tv-line.svg"),
        Icon::LibraryTvFill => include_str!("../../../assets/icons/library-tv-fill.svg"),
        Icon::Account => include_str!("../../../assets/icons/account-line.svg"),
        Icon::AccountFill => include_str!("../../../assets/icons/account-fill.svg"),
        Icon::SkipBack => include_str!("../../../assets/icons/skip-back-line.svg"),
        Icon::SkipBackFill => include_str!("../../../assets/icons/skip-back-fill.svg"),
        Icon::SkipForward => include_str!("../../../assets/icons/skip-forward-line.svg"),
        Icon::SkipForwardFill => include_str!("../../../assets/icons/skip-forward-fill.svg"),
        Icon::RewindStart => include_str!("../../../assets/icons/rewind-start-line.svg"),
        Icon::RewindStartFill => include_str!("../../../assets/icons/rewind-start-fill.svg"),
        Icon::SpeedEnd => include_str!("../../../assets/icons/speed-end-line.svg"),
        Icon::SpeedEndFill => include_str!("../../../assets/icons/speed-end-fill.svg"),
        Icon::Replay10 => include_str!("../../../assets/icons/replay-10-line.svg"),
        Icon::Forward10 => include_str!("../../../assets/icons/forward-10-line.svg"),
        Icon::PlayLine => include_str!("../../../assets/icons/play-line.svg"),
        Icon::PlayFill => include_str!("../../../assets/icons/play-fill.svg"),
        Icon::PauseLine => include_str!("../../../assets/icons/pause-line.svg"),
        Icon::ClosedCaptioning => include_str!("../../../assets/icons/closed-captioning-line.svg"),
        Icon::ClosedCaptioningFill => include_str!("../../../assets/icons/closed-captioning-fill.svg"),
        Icon::Speaker => include_str!("../../../assets/icons/speaker-line.svg"),
        Icon::SpeakerFill => include_str!("../../../assets/icons/speaker-fill.svg"),
        Icon::BookOpen => include_str!("../../../assets/icons/book-open-line.svg"),
        Icon::BookOpenFill => include_str!("../../../assets/icons/book-open-fill.svg"),
        Icon::BrandMark => include_str!("../../../assets/icons/brand-mark.svg"),
        Icon::Lock => include_str!("../../../assets/icons/lock.svg"),
        Icon::Heart => include_str!("../../../assets/icons/heart-line.svg"),
        Icon::HeartFill => include_str!("../../../assets/icons/heart-fill.svg"),
        Icon::Favorites => include_str!("../../../assets/icons/favorites-line.svg"),
        Icon::FavoritesFill => include_str!("../../../assets/icons/favorites-fill.svg"),
        Icon::Random => include_str!("../../../assets/icons/random-line.svg"),
        Icon::RandomFill => include_str!("../../../assets/icons/random-fill.svg"),
        Icon::Display => include_str!("../../../assets/icons/display-line.svg"),
        Icon::DisplayFill => include_str!("../../../assets/icons/display-fill.svg"),
        Icon::Layout => include_str!("../../../assets/icons/layout-line.svg"),
        Icon::LayoutFill => include_str!("../../../assets/icons/layout-fill.svg"),
        Icon::Home2 => include_str!("../../../assets/icons/home-2-line.svg"),
        Icon::Home2Fill => include_str!("../../../assets/icons/home-2-fill.svg"),
        Icon::Details => include_str!("../../../assets/icons/details-line.svg"),
        Icon::DetailsFill => include_str!("../../../assets/icons/details-fill.svg"),
        Icon::Sidebar => include_str!("../../../assets/icons/sidebar-line.svg"),
        Icon::SidebarFill => include_str!("../../../assets/icons/sidebar-fill.svg"),
        Icon::Osd => include_str!("../../../assets/icons/osd-line.svg"),
        Icon::OsdFill => include_str!("../../../assets/icons/osd-fill.svg"),
        Icon::PlayCircle => include_str!("../../../assets/icons/play-circle-line.svg"),
        Icon::PlayCircleFill => include_str!("../../../assets/icons/play-circle-fill.svg"),
        Icon::Subtitles => include_str!("../../../assets/icons/subtitles-line.svg"),
        Icon::SubtitlesFill => include_str!("../../../assets/icons/subtitles-fill.svg"),
        Icon::Performance => include_str!("../../../assets/icons/performance-line.svg"),
        Icon::PerformanceFill => include_str!("../../../assets/icons/performance-fill.svg"),
        Icon::Controls => include_str!("../../../assets/icons/controls-line.svg"),
        Icon::ControlsFill => include_str!("../../../assets/icons/controls-fill.svg"),
        Icon::Plugins => include_str!("../../../assets/icons/plugins-line.svg"),
        Icon::PluginsFill => include_str!("../../../assets/icons/plugins-fill.svg"),
        Icon::AccountCircle => include_str!("../../../assets/icons/account-circle-line.svg"),
        Icon::AccountCircleFill => include_str!("../../../assets/icons/account-circle-fill.svg"),
        Icon::About => include_str!("../../../assets/icons/about-line.svg"),
        Icon::AboutFill => include_str!("../../../assets/icons/about-fill.svg"),
        Icon::Discover => include_str!("../../../assets/icons/discover-line.svg"),
        Icon::DiscoverFill => include_str!("../../../assets/icons/discover-fill.svg"),
        Icon::Clock => include_str!("../../../assets/icons/clock-fill.svg"),
        Icon::Debug => include_str!("../../../assets/icons/debug-line.svg"),
        Icon::Ghost => include_str!("../../../assets/icons/ghost.svg"), // player-extras slice
        Icon::DebugFill => include_str!("../../../assets/icons/debug-fill.svg"),
    }
}

// (icon, px) → GL texture. The UI is fixed 1080p so only a handful of (icon,size) pairs ever
// appear; a flat Vec is plenty. Rasterize+upload once, then reuse.
struct Entry {
    id: Icon,
    px: i32,
    /// display-look slice: rasterised from the Material Symbols mark ([`material`]).
    material: bool,
    tex: c_uint,
}
static mut CACHE: Vec<Entry> = Vec::new();

// Antialias the way text does — rasterise the vector at the *exact* draw size and keep nanosvg's own
// coverage-AA edge (SS = 1: no supersample). The old path rasterised SS× larger and let GL minify it
// down, but GL_LINEAR only samples 2×2 texels for an SS×SS footprint, so it under-filtered and
// re-aliased the edge (and GLES2 can't mipmap these NPOT masks). Drawing 1:1 keeps the edge crisp.
// `downsample_alpha` then just normalises rgb → white so straight-alpha edges never fringe dark.
// (Bump SS to supersample + box-downsample here if a size ever looks jaggy.)
const SS: i32 = 1;

/// The largest square any icon is ever rasterized at — the page read-out's 112px glyph
/// (`ui::widgets::StatusOverlay::GLYPH_SIZE`), the largest consumer today. `icon_raster_px`
/// clamps to this so a runaway caller cannot blow the texture cache open-ended — `tex_for` keys
/// `CACHE` on the CLAMPED size, not the caller's raw `px` (each distinct `(Icon, clamped px)`
/// pair keeps its own GL texture for the process lifetime — `CACHE` never evicts), so every
/// runaway `px` above this cap collapses onto the same one entry rather than minting a new
/// texture per distinct oversized value — while staying wide enough that every size this
/// codebase actually draws — including the page glyph's shrink toward
/// `StatusOverlay::GLYPH_MIN_SIZE` when `glyph_ceiling` is tight — rasterizes 1:1 rather than
/// being upscaled from a smaller raster and going soft. Raise this, not the clamp's magic number,
/// if a future icon needs to draw larger still.
const MAX_ICON_PX: i32 = 112;
/// The pixel size `tex_for` actually rasterizes a draw of `px` at, before `render_scale`'s
/// multiply. Split out so a host test can assert a real draw size survives the clamp instead of
/// a bypassed `rasterize()` call at a hand-picked size — which is how the clamp sitting at 96
/// silently downscaled the 112px page glyph (soft on a real panel) with every existing icon test
/// still green, since none of them rasterized through this function at all.
pub(crate) fn icon_raster_px(px: i32) -> i32 {
    px.clamp(8, MAX_ICON_PX)
}

fn tex_for(id: Icon, px: i32, material: Option<&'static str>) -> c_uint {
    unsafe {
        let cache = &mut *addr_of_mut!(CACHE);
        // Keyed on the CLAMPED size, not the caller's raw `px` — two different `px` values that
        // land on the same `icon_raster_px` result rasterize identically, so they share one
        // texture instead of minting a duplicate. This is also what makes `MAX_ICON_PX`'s own
        // doc claim ("a runaway caller cannot blow the cache open-ended") actually true: keyed on
        // the raw `px`, a caller sweeping through distinct oversized values still minted one
        // entry per value, unbounded, the clamp having capped only the RASTER, not the cache.
        let raster_px = icon_raster_px(px);
        if let Some(e) = cache.iter().find(|e| e.id == id && e.px == raster_px && e.material == material.is_some()) {
            return e.tex;
        }
        // `render_scale` is the simulator's supersampling (1 on a television): the mask is
        // rasterised at physical size and still drawn into the same logical rect.
        let target = raster_px * nj_base::surface::render_scale();
        let hi = target * SS;
        let tex = match nj_gfx::svg::rasterize(material.unwrap_or_else(|| src(id)), hi, hi) {
            Some(rgba) => {
                let small = downsample_alpha(&rgba, hi, SS);
                upload_rgba(0, target, target, small.as_ptr())
            }
            None => 0,
        };
        cache.push(Entry { id, px: raster_px, material: material.is_some(), tex });
        tex
    }
}

/// Box-average each `ss`×`ss` block of the supersampled mask into one output texel. The alpha is the
/// mean coverage (the clean AA edge); rgb is forced white so bilinear/compositing never darkens the
/// edge — the icon's colour comes entirely from the draw tint (`FS_IMG`: `c.rgb*tint.rgb`, coverage
/// `c.a`), so straight-alpha edge pixels would otherwise fringe dark.
fn downsample_alpha(src: &[u8], sw: i32, ss: i32) -> Vec<u8> {
    let dw = sw / ss;
    let mut out = vec![255u8; (dw * dw * 4) as usize];
    let n = (ss * ss) as u32;
    for y in 0..dw {
        for x in 0..dw {
            let mut a = 0u32;
            for jy in 0..ss {
                for jx in 0..ss {
                    a += src[(((y * ss + jy) * sw + (x * ss + jx)) * 4 + 3) as usize] as u32;
                }
            }
            out[((y * dw + x) * 4 + 3) as usize] = (a / n) as u8;
        }
    }
    out
}

/// Draw icon `id` filling `r` (rasterized+cached at r's pixel size), tinted `tint` (a white mask
/// times the tint = a solid-colour icon; tint alpha fades it). No-op if rasterization failed.
pub(crate) fn draw(p: Painter, id: Icon, r: Rect, tint: [f32; 4]) {
    let px = r.w.max(r.h).round() as i32;
    // the census still sees which glyph went where, in which ink
    #[cfg(test)]
    if p.is_recording() {
        crate::ui::draw_census::note_values(200, p.place(r), p.opacity(), |d| {
            d.push(id as u64);
            d.extend(tint.map(|c| u64::from(c.to_bits())));
        });
        crate::ui::draw_census::note_icon(id, r, tint);
    }
    // A text-recording painter submits no primitive; rasterising the mask for it would only
    // spend the transition's prewarm budget on something it then does not draw.
    if px <= 0 || p.is_recording() {
        return;
    }
    let tex = tex_for(id, px, styled(id));
    if tex != 0 {
        // 1:1 mask — snap the COMPOSITED origin (fold the painter translate, snap, unfold),
        // same contract as text; see gfx::snap.
        let r = Rect::new(
            nj_gfx::gfx::snap(r.x + p.dx) - p.dx,
            nj_gfx::gfx::snap(r.y + p.dy) - p.dy,
            r.w,
            r.h,
        );
        p.tex(tex, r, 0.0, tint);
    }
}

// ---- display-look slice: Settings > Display's Icon Variant Preference and Icon Style

/// The face of an outline/filled pair to draw: `lit_face` while `lit` (current or focused) and
/// `rest` otherwise under Dynamic, what every build drew; Outlined and Filled pin one face.
#[inline]
pub(crate) fn face(rest: Icon, lit_face: Icon, lit: bool) -> Icon {
    use crate::ui::theme::IconVariant;
    match crate::ui::theme::look().icon_variant {
        IconVariant::Dynamic => if lit { lit_face } else { rest },
        IconVariant::Outlined => rest,
        IconVariant::Filled => lit_face,
    }
}

/// The mark `id` draws from under the worn Icon Style: its Material Symbols equivalent while
/// Material 3 is worn and it has one, else `None` (its own [`src`]).
fn styled(id: Icon) -> Option<&'static str> {
    (crate::ui::theme::look().icon_style == crate::ui::theme::IconStyle::Material3).then(|| material(id)).flatten()
}

/// **Material Symbols Rounded** (Apache-2.0, `assets/icons/material/`, `THIRD-PARTY-NOTICES.md`)
/// for the rail's items, the Settings categories and the detail and player controls; every other
/// mark has none and keeps its own. A pair's two faces map to the symbol's outline and fill.
pub(crate) fn material(id: Icon) -> Option<&'static str> {
    macro_rules! m {
        ($f:literal) => {
            Some(include_str!(concat!("../../../assets/icons/material/", $f, ".svg")))
        };
    }
    match id {
        Icon::Home | Icon::Home2 => m!("home"),
        Icon::HomeFill | Icon::Home2Fill => m!("home-fill"),
        Icon::SearchLine | Icon::SearchFill => m!("search"),
        Icon::Libraries => m!("video-library"),
        Icon::LibrariesFill => m!("video-library-fill"),
        Icon::Settings => m!("settings"),
        Icon::SettingsFill => m!("settings-fill"),
        Icon::LibraryMovies => m!("movie"),
        Icon::LibraryMoviesFill => m!("movie-fill"),
        Icon::LibraryTv => m!("tv"),
        Icon::LibraryTvFill => m!("tv-fill"),
        Icon::Account | Icon::AccountCircle => m!("account-circle"),
        Icon::AccountFill | Icon::AccountCircleFill => m!("account-circle-fill"),
        Icon::Favorites | Icon::Heart => m!("favorite"),
        Icon::FavoritesFill | Icon::HeartFill => m!("favorite-fill"),
        Icon::Random => m!("casino"),
        Icon::RandomFill => m!("casino-fill"),
        Icon::Discover => m!("explore"),
        Icon::DiscoverFill => m!("explore-fill"),
        Icon::Display => m!("desktop-windows"),
        Icon::DisplayFill => m!("desktop-windows-fill"),
        Icon::Layout => m!("dashboard"),
        Icon::LayoutFill => m!("dashboard-fill"),
        Icon::Details => m!("article"),
        Icon::DetailsFill => m!("article-fill"),
        Icon::Sidebar => m!("view-sidebar"),
        Icon::SidebarFill => m!("view-sidebar-fill"),
        Icon::Osd => m!("smart-display"),
        Icon::OsdFill => m!("smart-display-fill"),
        Icon::PlayCircle => m!("play-circle"),
        Icon::PlayCircleFill => m!("play-circle-fill"),
        Icon::Subtitles => m!("subtitles"),
        Icon::SubtitlesFill => m!("subtitles-fill"),
        Icon::Performance => m!("speed"),
        Icon::PerformanceFill => m!("speed-fill"),
        Icon::Controls => m!("tv-remote"),
        Icon::ControlsFill => m!("tv-remote-fill"),
        Icon::Plugins => m!("extension"),
        Icon::PluginsFill => m!("extension-fill"),
        Icon::About | Icon::Info => m!("info"),
        Icon::AboutFill => m!("info-fill"),
        Icon::Play | Icon::PlayFill => m!("play-arrow-fill"),
        Icon::PlayLine => m!("play-arrow"),
        Icon::PauseLine => m!("pause"),
        Icon::Restart => m!("replay"),
        Icon::Trailer => m!("theaters"),
        Icon::Check => m!("check"),
        Icon::Minus => m!("remove"),
        Icon::Shuffle => m!("shuffle"),
        Icon::Speaker => m!("speaker"),
        Icon::SpeakerFill => m!("speaker-fill"),
        Icon::SkipBack => m!("skip-previous"),
        Icon::SkipBackFill => m!("skip-previous-fill"),
        Icon::SkipForward => m!("skip-next"),
        Icon::SkipForwardFill => m!("skip-next-fill"),
        Icon::RewindStart => m!("fast-rewind"),
        Icon::RewindStartFill => m!("fast-rewind-fill"),
        Icon::SpeedEnd => m!("fast-forward"),
        Icon::SpeedEndFill => m!("fast-forward-fill"),
        Icon::Replay10 => m!("replay-10"),
        Icon::Forward10 => m!("forward-10"),
        Icon::ClosedCaptioning => m!("closed-caption"),
        Icon::ClosedCaptioningFill => m!("closed-caption-fill"),
        Icon::BookOpen => m!("menu-book"),
        Icon::BookOpenFill => m!("menu-book-fill"),
        _ => None,
    }
}

/// The mark a draw of `id` rasterises under the worn Icon Style, for a test that asks which one.
#[cfg(test)]
pub(crate) fn drawn_src(id: Icon) -> &'static str {
    styled(id).unwrap_or_else(|| src(id))
}
#[cfg(test)]
mod display_look_tests {
    use super::*;
    use crate::ui::theme::{wear_look_for_test, IconStyle, IconVariant, Look};

    fn wear(f: impl FnOnce(&mut Look)) -> impl Drop {
        let mut l = Look::DEFAULT;
        f(&mut l);
        wear_look_for_test(l)
    }

    /// Dynamic is the outline at rest and the filled cut when lit, as every build drew; Outlined
    /// and Filled pin one face whatever the state, here and in a control that draws a pair.
    #[test]
    fn the_icon_variant_picks_the_face_of_a_pair() {
        use crate::ui::draw_census::capture_icons;
        use crate::ui::widgets::TransportButton;
        use crate::ui::View;
        let play = |focused: bool| capture_icons(|| {
            TransportButton::new(7, Rect::new(0.0, 0.0, 58.0, 58.0)).focused(focused)
                .draw(&crate::ui::Env::inert(), Painter::recording());
        })[0].0;
        for (variant, rest, lit) in [(IconVariant::Dynamic, Icon::Home, Icon::HomeFill), (IconVariant::Outlined, Icon::Home, Icon::Home),
            (IconVariant::Filled, Icon::HomeFill, Icon::HomeFill)] {
            let _look = wear(|l| l.icon_variant = variant);
            assert_eq!((face(Icon::Home, Icon::HomeFill, false), face(Icon::Home, Icon::HomeFill, true)), (rest, lit), "{variant:?}");
            let (want_rest, want_lit) = match variant {
                IconVariant::Dynamic => (Icon::PlayLine, Icon::PlayFill),
                IconVariant::Outlined => (Icon::PlayLine, Icon::PlayLine),
                IconVariant::Filled => (Icon::PlayFill, Icon::PlayFill),
            };
            assert_eq!((play(false), play(true)), (want_rest, want_lit), "{variant:?}: the transport's play circle");
        }
    }

    /// Material 3 swaps the rail's, the Settings categories' and the controls' marks for Material
    /// Symbols and leaves every mark without an equivalent as it was; Default draws them all as
    /// before. Every Material mark rasterises with solid ink and none on its border.
    #[test]
    fn material_3_swaps_the_named_marks_and_keeps_the_rest() {
        let swapped = [Icon::Home, Icon::HomeFill, Icon::SearchLine, Icon::Libraries, Icon::Settings, Icon::SettingsFill,
            Icon::Favorites, Icon::Random, Icon::Discover, Icon::Display, Icon::Layout, Icon::Home2, Icon::Details, Icon::Sidebar,
            Icon::Osd, Icon::PlayCircle, Icon::Subtitles, Icon::Performance, Icon::Controls, Icon::Plugins, Icon::AccountCircle,
            Icon::About, Icon::Play, Icon::Restart, Icon::Trailer, Icon::Check, Icon::Heart, Icon::Shuffle, Icon::PlayLine,
            Icon::PauseLine, Icon::SkipBack, Icon::SkipForward, Icon::Replay10, Icon::Forward10, Icon::ClosedCaptioning,
            Icon::Speaker, Icon::BookOpen];
        let kept = [Icon::Close, Icon::Star, Icon::CheckCircleFill, Icon::Chevron, Icon::ChevronLeft, Icon::ClockBadgeAlert,
            Icon::BrandMark, Icon::Audio, Icon::Collection, Icon::Clock];
        for id in swapped.iter().chain(&kept) {
            assert_eq!(drawn_src(*id), src(*id), "{id:?}: Default draws its own mark");
        }
        let _look = wear(|l| l.icon_style = IconStyle::Material3);
        for id in swapped {
            assert_ne!(drawn_src(id), src(id), "{id:?}: Material 3 draws a Material Symbol");
            assert!(drawn_src(id).contains("Material Symbols"), "{id:?}: from the Material Symbols set");
        }
        for id in kept {
            assert_eq!(drawn_src(id), src(id), "{id:?}: no Material equivalent, so its own mark");
        }
        let px = 28;
        let mut bad = Vec::new();
        for id in swapped {
            let rgba = nj_gfx::svg::rasterize(drawn_src(id), px, px).unwrap_or_else(|| panic!("{id:?} failed at {px}px"));
            let alpha = |x: i32, y: i32| rgba[((y * px + x) * 4 + 3) as usize];
            if (0..px * px).map(|i| alpha(i % px, i / px)).max() < Some(192) {
                bad.push(format!("{id:?}: no solid ink at {px}px"));
            }
            let edge = (0..px).flat_map(|i| [(i, 0), (i, px - 1), (0, i), (px - 1, i)]).find(|&(x, y)| alpha(x, y) >= 64);
            if let Some((x, y)) = edge {
                bad.push(format!("{id:?}: ink on the border at ({x},{y})"));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}
// ---- end display-look slice

#[cfg(test)]
mod ink_tests {
    use super::*;

    /// Ink bounds are ordered and inside the viewBox — the shape every caller assumes.
    #[test]
    fn ink_bounds_are_sane() {
        for id in [
            Icon::Play,
            Icon::Chevron,
            Icon::ChevronLeft,
            Icon::Check,
        ] {
            let (l, r) = ink_x(id);
            assert!(
                (0.0..1.0).contains(&l) && r > l && r <= 1.0,
                "ink_x {l}..{r} out of shape"
            );
        }
    }

    /// **The crumb's chevron is the row chevron reflected, not a second drawing.** They share an
    /// [`ink_x`] entry, so the day somebody re-draws either asset to different bounds the shared
    /// entry becomes a lie for one of them with nothing to notice — the exact failure `ink_x`'s
    /// own doc was written about. Reflection about x=12 is checkable from the sources themselves.
    #[test]
    fn the_crumb_chevron_is_the_row_chevron_mirrored() {
        assert_eq!(ink_x(Icon::ChevronLeft), ink_x(Icon::Chevron));
        assert!(src(Icon::Chevron).contains(r#"d="M9 6l6 6-6 6""#));
        assert!(src(Icon::ChevronLeft).contains(r#"d="M15 6l-6 6 6 6""#));
    }

    #[test]
    fn agreement_art_stays_inside_the_nanosvg_subset() {
        let svg = src(Icon::Agreement);
        assert!(svg.contains("<path"));
        for unsupported in ["<filter", "feDropShadow", "<image", "<foreignObject"] {
            assert!(
                !svg.contains(unsupported),
                "agreement asset uses unsupported {unsupported}"
            );
        }
    }

    /// Every one of the twelve read-out marks (spec "1A") rasterizes at the size
    /// `StatusOverlay::page`'s glyph actually draws them at (112px, this family's only draw
    /// size) — `nj_gfx::svg::rasterize` returns `Some`, reaches full opacity somewhere inside the
    /// mask (nanosvg did not silently fail to fill the shape), and leaves the outermost ring of
    /// pixels untouched (no ink on the border), the same two checks the module doc's own
    /// authoring contract asks a human to grade by eye.
    #[test]
    fn every_readout_glyph_rasterizes_clean_at_its_draw_size() {
        // Routed through `icon_raster_px`, the SAME clamp `tex_for` applies to a real draw —
        // not a bypassed `rasterize()` call at a hand-picked size. This is what catches a clamp
        // sitting below the page glyph's natural size again: `icon_raster_px(112)` would come
        // back 96 under the old cap, and every assertion below would then be grading a 96px
        // raster while believing it was 112.
        let px = icon_raster_px(112);
        assert_eq!(px, 112, "the page glyph's 112px draw size must survive the production clamp");
        for id in [
            Icon::ClockBadgeAlert,
            Icon::CloudBadgeAlert,
            Icon::GlobeBadgeMinus,
            Icon::GlobeBadgeQuestion,
            Icon::KeyBadgeAlert,
            Icon::LockBadgeAlert,
            Icon::PeopleBadgeAlert,
            Icon::PersonBadgeXmark,
            Icon::ServerBadgeMinus,
            Icon::ServerBadgePlus,
            Icon::ServerBadgeXmark,
            Icon::WifiSlash,
        ] {
            let rgba = nj_gfx::svg::rasterize(src(id), px, px)
                .unwrap_or_else(|| panic!("{id:?} failed to rasterize at {px}px"));
            assert_eq!(rgba.len(), (px * px * 4) as usize, "{id:?} wrong buffer size");
            let alpha = |x: i32, y: i32| rgba[((y * px + x) * 4 + 3) as usize];
            let max_alpha = (0..px).flat_map(|y| (0..px).map(move |x| alpha(x, y))).max().unwrap();
            assert_eq!(max_alpha, 255, "{id:?} never reaches full opacity at {px}px");
            for x in 0..px {
                assert_eq!(alpha(x, 0), 0, "{id:?} has ink on the top border");
                assert_eq!(alpha(x, px - 1), 0, "{id:?} has ink on the bottom border");
            }
            for y in 0..px {
                assert_eq!(alpha(0, y), 0, "{id:?} has ink on the left border");
                assert_eq!(alpha(px - 1, y), 0, "{id:?} has ink on the right border");
            }
        }
    }

    /// The collection mark at the sizes its tile draws it (`collection_tile::glyph_px` across a
    /// grid poster's rest and pop, and a shelf's): full opacity inside, nothing on the border.
    #[test]
    fn the_collection_mark_rasterizes_clean_at_its_tile_sizes() {
        for px in [64, 72, 76, 80, 84] {
            let rgba = nj_gfx::svg::rasterize(src(Icon::Collection), px, px)
                .unwrap_or_else(|| panic!("Collection failed to rasterize at {px}px"));
            let alpha = |x: i32, y: i32| rgba[((y * px + x) * 4 + 3) as usize];
            let max_alpha = (0..px).flat_map(|y| (0..px).map(move |x| alpha(x, y))).max().unwrap();
            assert_eq!(max_alpha, 255, "Collection never reaches full opacity at {px}px");
            for i in 0..px {
                for (x, y) in [(i, 0), (i, px - 1), (0, i), (px - 1, i)] {
                    assert_eq!(alpha(x, y), 0, "Collection has ink on the border at {px}px ({x},{y})");
                }
            }
        }
    }

    /// **Every size a `glyph_ceiling` shrink (the Collection header's) can actually land the page glyph at
    /// rasterizes 1:1 too**, not just the natural 112px — `StatusOverlay::glyph_rect` scales
    /// continuously between `GLYPH_MIN_SIZE` (56, below which it draws nothing) and `GLYPH_SIZE`
    /// (112), and every value in that range must clear `MAX_ICON_PX` unclamped or a shrunk glyph
    /// goes soft exactly where the ceiling put it. One representative mark (rasterizing all
    /// twelve at every size would be redundant with the test above, which already grades all
    /// twelve at 112) is enough to catch a clamp regression at the sizes that matter.
    #[test]
    fn the_glyph_shrink_range_rasterizes_1to1_through_the_production_clamp() {
        for size in [56, 64, 76, 88, 96, 104, 112] {
            assert_eq!(
                icon_raster_px(size),
                size,
                "size {size}px (inside the glyph's shrink range) was clamped — MAX_ICON_PX must cover it"
            );
            let rgba = nj_gfx::svg::rasterize(src(Icon::WifiSlash), size, size)
                .unwrap_or_else(|| panic!("WifiSlash failed to rasterize at {size}px"));
            let alpha = |x: i32, y: i32| rgba[((y * size + x) * 4 + 3) as usize];
            let max_alpha = (0..size).flat_map(|y| (0..size).map(move |x| alpha(x, y))).max().unwrap();
            assert_eq!(max_alpha, 255, "WifiSlash never reaches full opacity at {size}px");
        }
    }

    /// Every Settings category mark rasterizes at the list's 26px (Litefin's paths unchanged, so
    /// some reach the viewBox edge): each draws solid ink somewhere.
    #[test]
    fn the_settings_category_marks_rasterize_at_their_list_size() {
        let px = 26;
        for id in [
            Icon::Display, Icon::DisplayFill, Icon::Layout, Icon::LayoutFill, Icon::Home2, Icon::Home2Fill,
            Icon::Details, Icon::DetailsFill, Icon::Sidebar, Icon::SidebarFill, Icon::Osd, Icon::OsdFill,
            Icon::PlayCircle, Icon::PlayCircleFill, Icon::Subtitles, Icon::SubtitlesFill,
            Icon::Performance, Icon::PerformanceFill, Icon::Controls, Icon::ControlsFill,
            Icon::Plugins, Icon::PluginsFill, Icon::AccountCircle, Icon::AccountCircleFill,
            Icon::About, Icon::AboutFill, Icon::Libraries, Icon::LibrariesFill, Icon::Debug, Icon::DebugFill,
        ] {
            let rgba = nj_gfx::svg::rasterize(src(id), px, px).unwrap_or_else(|| panic!("{id:?} failed at {px}px"));
            let max = (0..px * px).map(|i| rgba[(i * 4 + 3) as usize]).max();
            assert!(max >= Some(192), "{id:?} draws solid ink at {px}px: {max:?}");
        }
    }

    /// player-extras slice: the ghost rasterizes at the details row's and the badge's sizes, its
    /// body hollow and its eyes solid (the even-odd fill).
    #[test]
    fn the_ghost_mark_rasterizes_hollow_with_its_eyes() {
        for px in [22, 36, 48] {
            let rgba = nj_gfx::svg::rasterize(src(Icon::Ghost), px, px).unwrap_or_else(|| panic!("ghost failed at {px}px"));
            let alpha = |x: i32, y: i32| rgba[((y * px + x) * 4 + 3) as usize];
            assert_eq!((0..px * px).map(|i| alpha(i % px, i / px)).max(), Some(255), "ink at {px}px");
            assert!(alpha(px * 9 / 24, px * 10 / 24) > 192, "an eye at {px}px");
            assert!(alpha(px / 2, px * 15 / 24) < 64, "the body's counter is open at {px}px");
        }
    }

    /// seerr-discover slice: the rail's Discover marks at the rail's 28px and its pop, and a Seerr
    /// card's requested clock at its 19px, each drawing solid ink.
    #[test]
    fn the_discover_and_clock_marks_rasterize() {
        for (id, px) in [(Icon::Discover, 28), (Icon::DiscoverFill, 30), (Icon::Clock, 19)] {
            let rgba = nj_gfx::svg::rasterize(src(id), px, px).unwrap_or_else(|| panic!("{id:?} failed at {px}px"));
            let max = (0..px * px).map(|i| rgba[(i * 4 + 3) as usize]).max();
            assert!(max >= Some(192), "{id:?} draws solid ink at {px}px: {max:?}");
        }
    }

    /// The rail's Favorites and Random marks rasterize at the rail's 28px and its 1.08 pop: ink
    /// somewhere, and the outline's counter left open (the heart's and the die's middles are clear).
    #[test]
    fn the_favorites_and_random_marks_rasterize_with_their_counters_open() {
        for px in [28, 30] {
            for (id, hollow) in [(Icon::Favorites, true), (Icon::FavoritesFill, false), (Icon::Random, true), (Icon::RandomFill, false)] {
                let rgba = nj_gfx::svg::rasterize(src(id), px, px).unwrap_or_else(|| panic!("{id:?} failed at {px}px"));
                let alpha = |x: i32, y: i32| rgba[((y * px + x) * 4 + 3) as usize];
                assert_eq!((0..px * px).map(|i| alpha(i % px, i / px)).max(), Some(255), "{id:?} draws ink at {px}px");
                // a point between the die's pips / inside the heart's outline
                let (x, y) = if matches!(id, Icon::Random | Icon::RandomFill) { (px * 8 / 24, px * 12 / 24) } else { (px / 2, px * 10 / 24) };
                assert_eq!(alpha(x, y) < 64, hollow, "{id:?} at ({x},{y}): outline open, fill solid");
            }
        }
    }
}
