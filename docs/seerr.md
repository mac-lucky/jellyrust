# Seerr

JellyRust can talk to a Seerr server (the successor of Jellyseerr and Overseerr,
github.com/seerr-team/seerr) for Discover and requests. It talks to it directly, with the server's
API key, not through Litefin's server plugin. This page says how to connect, what is sent and what is
kept. The client is `rust-modules/src/seerr/`; the Settings page is `screens/seerr.rs`.

## Connecting

Settings > Plugins > Seerr:

1. **Server address**: the address the Seerr web app is reached at. A written scheme and port are
   taken as written (`https://` without a port is 443, `http://` is 80). Without a scheme, an
   address with a port is plain http (Seerr's own port is 5055) unless the port is 443, a bare
   address on the home network (an IP, a dotless name, `.local`, `.lan`, `.home`, `.internal`) is
   `http://<host>:5055`, and any other name is `https://<name>`. Seerr serves from the root of its
   address, so an address with a path is refused.
2. **API key**: Seerr's Settings > General > API Key. It is typed on the television's keyboard and
   drawn as dots; once saved it is never shown again, and a new entry replaces it.
3. **Use Seerr**: off by default. While it is off, or the address or the key is missing, JellyRust
   dials nothing.
4. **Test connection** (the page also runs it on opening while Seerr is on and set up): asks
   `/api/v1/status` for the version, `/api/v1/auth/me` whether the key is accepted,
   `/api/v1/settings/public` whether the server proxies TMDB images (`cacheImages`), and pages
   `/api/v1/user` for the Seerr user whose `jellyfinUserId` is the signed-in Jellyfin user. The
   status line under it says the version, who requests are made as and where images come from, or
   why the check failed. An image probe that does not answer fails the check; TMDB direct is chosen
   only when the server says it does not proxy. Settings > Plugins shows the same in one line.

No Seerr user linked to the Jellyfin user means Discover still reads and requests are refused
(`SeerrError::NoViewer`): Seerr would otherwise file them under the key's own user, the
administrator.

## What is sent

- To the Seerr server: every call carries `X-Api-Key`; a call made for the viewer (who am I, the
  Discover lists, details, request status, a request) also carries `X-Api-User`, the linked Seerr
  user's id. A request sends `{"mediaType":"movie","mediaId":<tmdb id>}`, or for a series
  `{"mediaType":"tv","mediaId":<tmdb id>,"seasons":[...]}`. Only Seerr's 201 means a request was
  filed: its 202 (no season asked for is left to request) and 409 (already requested) come back as
  `SeerrError::NothingToRequest` and `SeerrError::AlreadyRequested`.
- Over plain http the key is sent only where a Jellyfin token could go: a developer build, or a
  live grant for exactly that address after the person allowed an unencrypted connection to it
  (`catalog::grant`). Otherwise Test connection says so and nothing is sent; the request door
  (`http.rs`) counts the `X-Api-Key` header as a credential and refuses it too. Over https the
  certificate must verify; a failure is an error, never bypassed. Redirects are never followed.
- To TMDB's image host (`image.tmdb.org`): only when the Seerr server does not proxy images. The
  connection check records which, and the status line names it, because that is one more network
  peer. Image URLs carry no key.

## What is kept

The switch, the address (as typed) and the key, in one record beside the Jellyfin sign-in: the
`seerr` extension of the session record's protected half (`seerr/store.rs`,
`session::set_seerr_connection`), which on a television reaches the same store as the Jellyfin
access token. Writing it is a routine save, never the authority a fresh Jellyfin sign-in takes, so
a Settings edit cannot weaken how that protected half (the Jellyfin token included) is stored; a
save that fails is logged (`seerr: the session record did not take the connection`). Never in
`UiPrefs` or any public preference. The last check's answer is held in memory only, for the
Jellyfin user it was made for: after a Who's watching switch or a sign-out the page checks again.

Nothing typed on the Seerr page reaches a log: the loop writes `raw=<withheld>` for its key and
text events and refuses to record them (`app::bridge::secret_text_entry`), the page's logical state carries the
key's length only, and the event log's backstop also redacts an `X-Api-Key:` header line. The
check logs its outcome alone (`seerr: connected images=... viewer=...`, `seerr: check failed:
<code>`).

Delete all local data removes the record and the live copy (`seerr::store::delete_all`).

## Testing it

`tests/mock_seerr.py` serves the calls above (paged users with one linked to `tests/mock_jf.py`'s
user, the five Discover lists, details, request create with the bodies kept at `/__requests`, the
image proxy), with `--no-imageproxy` and `--bad-key` modes; `tests/test_mock_seerr.py` is its
self-test, run by `make check`. The simulator takes a connection for one run from `/tmp/nativejelly-seerr=<url>` and
`/tmp/nativejelly-seerrkey=<key>` (memory only), and `settings=seerr` opens the page
(`docs/litefin-shots.md`).
