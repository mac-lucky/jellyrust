//! **Seerr**: the household's own request server (the Jellyseerr/Overseerr successor,
//! github.com/seerr-team/seerr), reached directly with an API key the person types into Settings
//! > Plugins > Seerr. `docs/seerr.md` says what is sent and what is kept.
//!
//! * [`client`]: the typed calls (status, who the key is, the viewer, the Discover lists, movie
//!   and series details, request create and request status) and image URLs.
//! * [`models`]: the DTOs, from the server's `seerr-api.yml`.
//! * [`store`]: the connection Settings keeps, beside the Jellyfin sign-in in the protected half
//!   of the session record.
//! * [`live`]: the opened client the workers share for the signed-in viewer, and whether Seerr
//!   is connected for them (the rail's Discover item, the Details page's Seerr rows).
//!
//! Nothing here is dialled while Seerr is off or has no address and key ([`store::connection`]).
#![allow(dead_code)]

pub mod client;
pub mod live;
pub mod models;
pub mod store;

pub use client::{Client, ImageSource, SeerrError, Summary};

/// The raw server id Seerr's artwork rides in the poster source under (`app/adapters/poster.rs`):
/// its paths are the absolute image URLs [`Client::image_url`] built, fetched with no credential.
/// Outside the Jellyfin registry's slots, which never reach it.
pub const ART_SRV: u16 = u16::MAX - 1;
