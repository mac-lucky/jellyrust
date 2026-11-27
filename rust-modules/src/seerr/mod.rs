//! **Seerr**: the household's own request server (the Jellyseerr/Overseerr successor,
//! github.com/seerr-team/seerr), reached directly with an API key the person types into Settings
//! > Plugins > Seerr. `docs/seerr.md` says what is sent and what is kept.
//!
//! * [`client`]: the typed calls (status, who the key is, the viewer, the Discover lists, movie
//!   and series details, request create and request status) and image URLs.
//! * [`models`]: the DTOs, from the server's `seerr-api.yml`.
//! * [`store`]: the connection Settings keeps, beside the Jellyfin sign-in in the protected half
//!   of the session record.
//!
//! Nothing here is dialled while Seerr is off or has no address and key ([`store::connection`]).
#![allow(dead_code)]

pub mod client;
pub mod models;
pub mod store;

pub use client::{Client, ImageSource, SeerrError, Summary};
