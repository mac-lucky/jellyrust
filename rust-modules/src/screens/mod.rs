//! **The application's OWNED screens** (restructure spec §2.1 `screens/`, phase 5b): the Settings
//! family — the surface with its own stack, the root, Legal and its documents, Privacy & data
//! (consent, in both its modes) and Favourite libraries (onboard, in both its modes) — as
//! `Screen` impls the dispatcher mounts, steps, focuses through the engine, hit-tests through the
//! map and draws. No `static mut` here: every screen's state is a field of the instance the
//! container owns (§6.1), and the family's shared visual grammar is `ui/table_screen.rs`'s
//! components (5a) plus `ui/route_screen.rs`'s layout, which stays a library concern.
//!
//! Layer rule (§2.1): a screen names `ui/`, `stores/`, the data crates and this directory's
//! `registry`; never `app/` and never a sibling screen module — a rule `ci/check-deps.sh`'s
//! `layer` and `sibling` gates hold from phase 10. The `Arg` enum, the page alphabet and the
//! mounter's one match are `registry`'s since that phase; what is left in `app/bridge.rs` is the
//! concrete host and the rig it lends the dispatcher.

pub(crate) mod about_panel;
pub(crate) mod account_menu;
pub(crate) mod alt_sources;
pub(crate) mod tracks_panel;
pub(crate) mod versions;
pub(crate) mod track_choice;
pub(crate) mod privacy;
pub(crate) mod collection;
pub(crate) mod detail;
pub(crate) mod favorites;
pub(crate) mod person;
pub(crate) mod person_bio;
pub(crate) mod filmography;
pub(crate) mod home;
pub(crate) mod item_menu;
pub(crate) mod library;
pub(crate) mod search;
pub(crate) mod family;
pub(crate) mod legal;
pub(crate) mod jf_login;
pub(crate) mod jf_users;
pub(crate) mod onboard;
pub(crate) mod clock_readout;
pub(crate) mod plaintext_question;
pub(crate) mod player;
pub(crate) mod registry;
pub(crate) mod settings;
pub(crate) mod preferences;
pub(crate) mod root_back;
/// Settings > Plugins > Seerr: the connection to the household's Seerr server.
pub(crate) mod seerr;
/// mdblist slice: Settings > Plugins > MDBList, the ratings connection.
pub(crate) mod mdblist;
/// Settings > Libraries: a server administrator's library scan and refreshes (admin-libraries slice).
pub(crate) mod admin_libraries;
// ---- seerr-discover slice
/// The Discover page: Seerr's lists, from the rail while Seerr is connected.
pub(crate) mod discover;
/// The Seerr detail page of a title outside the library, and its season picker.
pub(crate) mod seerr_title;
/// The local UI preferences as Settings rows (`catalog::session::ui_prefs` has the recipe).
pub(crate) mod ui_pref_rows;
/// home-rows slice: Settings > Home's collection pickers (the Trending rows' sources and the
/// additional collections).
pub(crate) mod home_rows;
/// connection-features slice: Settings > Display > Server MAC Address and Settings > Account >
/// Reverse Proxy Headers.
pub(crate) mod connection;
/// controls-debug slice: Settings > About > Device Specifications.
pub(crate) mod device_info;
/// display-misc slice: Settings > Display > Jellyfin fallback font file, the server's font list.
pub(crate) mod fallback_font;
/// display-misc slice: the idle screensaver (Settings > Display > Display time).
pub(crate) mod screensaver;
/// profiles-library slice: the profile PIN pad Who's watching and Settings > Account host.
pub(crate) mod pin_pad;
/// home-layouts slice: Settings > Home > Home Screen Layout, the order and visibility of Home's rows.
pub(crate) mod home_layout;
