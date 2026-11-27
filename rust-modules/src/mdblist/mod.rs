//! **MDBList**: ratings from many sources (IMDb, TMDb, Rotten Tomatoes and its audience, Metacritic,
//! Trakt, Letterboxd and MDBList's own score) for a title, fetched from MDBList's API
//! (api.mdblist.com) with the API key the person types into Settings > Plugins > MDBList.
//! `docs/mdblist.md` says what is sent and what is kept.
//!
//! * [`client`]: the two calls (the key's account, a title's ratings) and their errors.
//! * [`models`]: the answers, read leniently, and Litefin's rules for showing them
//!   (`plugins/installed/mdblist-ratings/ratingsFormatter.js`).
//! * [`cache`]: the ratings this session has asked for, one entry per title, bounded, with a
//!   back-off after a failure.
//! * [`store`]: the connection Settings keeps, beside the Jellyfin sign-in in the protected half
//!   of the session record.
//!
//! Nothing here is dialled while MDBList is off or has no key ([`store::connection`]), and a title
//! is only asked for by a page that shows its ratings.

pub mod cache;
pub mod client;
pub mod models;
pub mod store;

pub use cache::Subject;
pub use client::{Client, MdbError};
pub use models::{Account, Mark, Score};
