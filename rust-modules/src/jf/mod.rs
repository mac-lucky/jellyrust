//! The Jellyfin backend.
//!
//! A server registered as a Jellyfin [`seat`] is reached through [`Jf`]. The list stores (Home,
//! Library, Search, Person, Collection, Related) ask it for Jellyfin results directly — shelves,
//! pages and `BaseItemDto` rows — and build their screen rows from those. The detail page, the
//! player and the route planner still read the full item record [`convert`] assembles.
//!
//! * [`ids`] — Jellyfin GUIDs interned to the integer keys the app's types carry.
//! * [`ticks`] — 100 ns ticks ⇄ milliseconds.
//! * [`url`] — the `Authorization: MediaBrowser …` header, the per-user DeviceId and the
//!   `ApiKey=` query credential media URLs carry.
//! * [`models`] — the Jellyfin DTOs.
//! * [`images`] — artwork paths and the image request each resolves to.
//! * [`convert`] — DTO → the full item record the detail page and player read, markers.
//! * `api` / `playback` — the operations; [`person`] — a person's own record (the biography).
//! * [`favorites`] — the Favorites page's lists and the rail's Random pick.
//! * [`address`] / [`store`] — what a typed server address can mean, and the kept sign-in.
//! * [`admin`]: a server administrator's library scan and refreshes (Settings > Libraries).
//! * [`wol`]: Wake-on-LAN, the magic packet and the waits around it.
#![allow(dead_code)]

pub mod address;
pub(crate) mod admin;
mod api;
pub mod auth;
pub mod blurhash;
pub mod convert;
pub(crate) mod favorites;
// home-rows slice: Litefin's extra Home rows
pub(crate) mod home_rows;
pub(crate) mod library_tiles; // library-modes slice
pub mod ids;
pub mod images;
pub mod models;
pub(crate) mod person;
pub(crate) mod playback;
pub mod plaintext;
pub(crate) mod preferences;
pub mod seat;
pub mod store;
pub mod ticks;
pub(crate) mod trickplay;
pub(crate) mod url;
// connection-features slice: Litefin's Wake-on-LAN
pub mod wol;
// display-misc slice: the server's clock (Time Source) and its fallback fonts
pub(crate) mod server_time;
pub(crate) mod fallback_font;
mod screensaver;

pub use api::{Jf, JfPage, JfSearch, JfShelf, SEARCH_GROUPS};
/// mdblist slice: an item's type and provider ids, what MDBList is asked by (`mdblist::cache`).
pub(crate) use api::ItemIds;
#[cfg(test)]
pub(crate) use api::{fake_page, Fake};

#[cfg(test)]
pub(crate) mod live_tests;
// connection-features slice
#[cfg(test)]
mod connection_tests;
