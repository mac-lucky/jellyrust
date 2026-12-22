# catalog/: the catalog facade (Plex-shaped DTOs over Jellyfin)

`catalog::Client` is the typed data layer that screens, stores and the player speak. Its field names (`ratingKey`,
`MediaContainer`, `Metadata`, hub ids such as `home.continue`) are the screenshot and replay contract, not a live Plex
protocol. **Product traffic is Jellyfin**, implemented in `crate::jf`. Never add plex.tv, `X-Plex-Token` or PMS REST callers
to the product path.

This text is JellyRust's own; to merge upstream's, `docs/litefin-fork.md`. Playback on the server side (PlaybackInfo, tracks,
subtitles, session reports) is `docs/jellyfin-playback.md`: read it before touching `transcoder.rs`, `timeline.rs` or
`jf/playback.rs`. The byte stream after that is `../player/CLAUDE.md`.

## Where a change goes

- A Jellyfin endpoint goes in `jf/`. A `Client` operation asks `self.jf()` first; the PMS request under it answers only a
  server without a Jellyfin seat (`tests/mock_pms.py`, replays). A PMS-only operation says so in its doc.
- Every server path and query is built in this layer. `route/` holds playback state (`decision.rs`) and policy (`plan.rs`),
  never a query string.
- **Prefer direct play**, whenever the TV can decode the file. When a conversion is unavoidable, ask for a stream the existing
  demuxer already handles, never a new container or codec path.
- **A quality ceiling is answered by the flavour first, then by a number.** `route::quality_policy` denies direct play AND the
  remux; a bitrate alone binds nothing, because the flavours it should bind run no encoder. The remux is easy to miss: it
  copies the codecs at full rate. `transcoder::link_policy` does the same for a Plex relay (never measured on one).
- A track pick goes in the PlaybackInfo ask, and the server remembers what the progress reports name. Send subtitle index -1
  only for an Off somebody chose, or the server serves Off for that film on every client.
- The client renders subtitles; a conversion burns only what it must, or what Settings > Subtitles forces.

## Servers: the registry (`servers.rs`)

- **Another server is another authority**, not a second address: its own id, token, `ratingKey` space and watch state.
  `client()` and `client_opt()` mean the CURRENT server, `client_for(id)` a given one.
- **Capture the server at the spawn site.** Pass a `ServerId` (or the `&'static Client`) in with the job. A worker that asks
  which server is current after the user switched files its answer under the other server's keys.
- Slots are keyed on the machine id, the only identity that survives an address change. A registration that learned an id
  adopts the address-only slot. A slot number is never reused, sign-out included.
- `client()` is a hot path (three calls per art key, per visible tile, per frame): keep the atomic-pointer table, no lock and
  no `Arc`.
- Each slot's `Client` is leaked on purpose, so a worker's `&'static Client` survives a re-point. Re-point only on sign-in,
  profile switch or server switch, never per frame.
- `token_gen` values come from one process-wide sequence, so no two clients share one. The poster memo compares that number
  alone, so a shared value would serve one server's cards with another's token.
- `ConnectionFacts` go into the registration itself, never into a later setter. `None` there means "leave unchanged", not
  "unknown".
- **An address is an `Origin`, parsed from a URL, never assembled from an IP** (`net/src/net/origin.rs`): a TLS certificate is
  issued for the name. `Origin::host()` is always unbracketed (for the resolver), `Origin::authority()` always brackets IPv6
  (for URLs); mixed up, URLs look right and name resolution silently stops. `Origin::http` and `register(id, host, port,
  token)` assume cleartext.

## Credentials

- **"May a credential go to this origin" has one answer, `grant`.** Ask `grant::credential_allowed`, `grant::allowed_under` in
  a pure function that is given the policy, `grant::allowed_for(policy, machine_id, origin)` for a particular server's token,
  `grant::remembered_allowed` for a cached origin. Never ask `CredentialPolicy::may_carry_credential` or `Origin::is_tls` for
  that decision. The one exception is Seerr's stored key (`seerr::store::asks_consent`), which still mints through
  `grant::mint_seerr`.
- A plaintext grant needs the person's consent and a fresh proof (`jf::plaintext`: the server's anonymous
  `/System/Info/Public` names it at that origin). It is never persisted, and it dies on sign-in, sign-out, a refusal and every
  return to the foreground (`//!` of `grant.rs`).

## Granted, pinned, reachable: three questions

- **Granted**: the server lets this account in. **Reachable**: something answers there now, as the right machine; never a
  reason to forget the grant or the pin. **Pinned** is the user's only control, "Favorite libraries", one answer per PROFILE
  (`Session::home_pins`: renaming the key breaks a rollback).
- Pins govern Home's shelves, the types in the navigation and the Library's Sources picker. They do not filter the browse
  grid, sort, the A-Z rail or item pages. **Search only ranks favourites first**: a browsing preference is not an
  authorization boundary. `browse::all_source_rows`, unscoped, feeds the favourites editor, the only way back for a library
  switched off.
- Never merge two of them. A final 401 read as "unreachable" sends the user to their router; an unreachable server read as not
  granted leaves nothing to retry. A pinned but dead source is absent from Home and says so in its own library section, never
  a spinner.

## Parsing answers

- **PMS-shaped JSON encodes numbers and bools as strings on some endpoints.** Every numeric or bool model field uses a lenient
  adapter from `models.rs` (`de_i64`, `de_f64`, `de_bool`). A strict field does not drop itself, it fails the whole
  `MediaContainer`, and the page is empty.
- **Send `Accept: application/json` explicitly** (`http::ACCEPT_JSON`): a PMS answers XML otherwise, which parses to 0 items.
- Titles of standard shelves are app strings: PMS shelves go through `hub_title::localized_hub_title` on Home and in a library
  alike. A title the table does not know, and a collection's own name, stay verbatim. Send the selected language tag as it is
  (`X-Plex-Language`).

## The session file (`session.rs`)

- **Change one field with `session::update(|s| ..)`.** `save` replaces the whole file and is for the flows that own all of it
  (sign-in, profile switch). A lost update boots the wrong profile. The closure is quick and never calls back into the module.
- The `IO` lock is held across `sync_all`, so nothing per frame may take it. A per-frame reader calls `session::peek()`, a
  lock and an `Arc` clone over a cache, never `IO` or a file read: on a miss it returns the last snapshot and queues one
  refresh.
- A view that keeps a value from `peek()` watches `VisibleSessionWatch` (or keys on `visible_generation()`); invalidating the
  drawing alone does not refresh it. `peek_settled()` tells a read still in progress from an empty session.
- Before touching the cache or a write path read the `//!` of `session.rs`. A write path re-reads the authority under `IO`,
  never the cache. Sign-out drops the cached tokens at once, and only a proven credential write ends `Revoked`. A `Locked`
  read is kept about a second (`LOCKED_RETRY`), never latched. When `async_persistence` is wired up it installs into this
  cache, not into a second one.

## The dormant plex.tv half

`account`, `discover`, `probe`, most of `auth.rs` and `net::keypin` compile and are tested, but plex.tv is never dialled. Do
not wire them back or delete them in passing: upstream still edits them. Read `docs/litefin-dormant-plex.md` before changing
one: what `Connection.local` means, `ResolvePin`, key mode and offline profile seating each hide a security trap.
