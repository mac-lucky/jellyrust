# Seerr

JellyRust can talk to a Seerr server (the successor of Jellyseerr and Overseerr,
github.com/seerr-team/seerr) for Discover and requests. It talks to it directly, with the server's
API key, not through Litefin's server plugin. This page says how to connect, what is sent and what is
kept, and what Discover, the Seerr detail page and the Details page's Seerr rows do. The client is
`rust-modules/src/seerr/` (`live.rs` is the opened client the workers share); the Settings page is
`screens/seerr.rs`, Discover `screens/discover.rs`, the Seerr detail page and its season picker
`screens/seerr_title.rs`, the Details page's rows `screens/detail/seerr.rs`.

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

While Seerr is on and set up and someone is signed in to Jellyfin, the app also runs that check by
itself once for that user (`seerr::live::ensure_checked`, from the rail's refresh), and keeps the
opened client for the Discover reads and requests that follow, until the connection or the user
changes. A check that found nothing answering, or a server error (Seerr restarting, the network
not up yet after a wake), is made again a minute later (`seerr::live::RETRY`) while a rail page
draws; any other failed check is an answer, not repeated until the connection or the user
changes, or Test connection runs again.

## Discover

The rail shows **Discover** under Home (Litefin's place) only while Seerr is connected for the
signed-in user: on, set up, and its last check, made for that user, succeeded
(`seerr::live::connected`). Otherwise the rail is exactly as without Seerr. The page is a peer of
Home, like Favorites and Search.

Its rows are Litefin's built-in list in Litefin's order (`pages/discover/DiscoverRowSet.js`):
Trending, Popular movies, Upcoming movies, Popular series, Upcoming series, one Seerr list each,
drawn as Home's classic poster rows. A card shows the title and its year, Seerr's MOVIE or SERIES
pill top-left and, top-right, Seerr's status: a clock for requested, pending or processing, a dash
for partly available, a tick for available, nothing for a title nobody asked for. Each row reads
page 1 when the page opens and its next page once the remote comes within eight cards of its end; a
page lands at the row's end and moves nothing on screen. A list that is empty, or fails, leaves its
row out; with no row at all the page says it could not load Seerr (or that Seerr has nothing to
show) and the rail takes focus. Posters come through the poster cache like the library's, from the
address `Client::image_url` builds (the server's proxy, or TMDB's image host).

OK on a card Seerr has in the library (available or partly, with its `jellyfinMediaId`) opens that
item's Jellyfin detail page; any other card opens the Seerr detail page. Back from that page reads
the title again and the card wears its status now (a request filed there shows as its clock), in
place; the Details page's Seerr row does the same. Discover writes no Jellyfin watch state.

## The Seerr detail page and requests

The Seerr detail page is the Jellyfin detail page's layout (Litefin draws the same for both): the
backdrop, the poster, the title, the year and the runtime (a film) or the season count (a series),
Seerr's status and the genres, the actions and the overview. The actions are **View in Jellyfin**
while Seerr has the title in the library, then **Request** (a film nobody asked for), **Request
seasons** (a series with a season still to ask for) or the title's state, **Requested** (a pending
or approved request, or a season still on its way) or **Available** (every season in the library,
whole or in part), which OK leaves alone. A completed or declined request is not on its way: a
title Seerr marks deleted after it arrived can be requested again. A series Seerr lists no season of yet has no request control. Request
seasons opens a picker of the series' seasons with each one's status; the seasons still to ask for
start chosen, OK ticks and unticks them, and the last row requests the chosen ones. A picker whose
read of the seasons fails says why instead, with nothing to press.

A request goes through the shared client as the linked Seerr user (`X-Api-User`), with the body
above. Its answer is a line under the actions: sent, or the reason the client typed (already
requested, nothing left to request, no linked user, refused, the server not answering, Seerr not
knowing the title, or an error of Seerr's own), and the title is read again so its status follows;
until that read lands the actions file nothing more. Without a linked Seerr user there is no
Request control and the line says requests are off.

## The Details page's Seerr rows

Three Settings > Details rows, listed only while Seerr is connected (Litefin's Details tab):

- **Seerr recommendations** (on by default, Litefin's default): a row of Seerr's recommendations for
  the title at the end of the Jellyfin detail page, its cards Discover's.
- **Show streaming services** (off by default, Litefin's default): the services the title streams
  on (subscription) and is sold by, in the chosen country, as Stream and Buy rows of the metadata
  table under the hero. Another country's services are never shown instead.
- **Streaming availability country**: one of a fixed list of country codes; until one is picked it
  is the television's own (its locale's country), else US. Litefin falls back to one fixed country
  (IT) instead; the television's locale is the better guess for a household.

Only a film or a series whose Jellyfin item carries a TMDB id (`ProviderIds.Tmdb`) is asked about,
once per page. While Seerr is off, or a setting is, or Seerr does not answer, those rows are simply
not there: Home and the detail page never wait for Seerr.

## What is sent

- To the Seerr server: every call carries `X-Api-Key`; a call made for the viewer (who am I, the
  Discover lists, details, request status, a request) also carries `X-Api-User`, the linked Seerr
  user's id. A request sends `{"mediaType":"movie","mediaId":<tmdb id>}`, or for a series
  `{"mediaType":"tv","mediaId":<tmdb id>,"seasons":[...]}`. Only Seerr's 201 means a request was
  filed: its 202 (no season asked for is left to request) and 409 (already requested) come back as
  `SeerrError::NothingToRequest` and `SeerrError::AlreadyRequested`.
- Over plain http the key is sent only where a Jellyfin token could go: a developer build, or a
  live grant for exactly that address after the person allowed an unencrypted connection to it
  (`catalog::grant`). The page asks for that itself, the Jellyfin sign-in's *Connect without
  encryption?*, when a plain-http address is saved or tested: the answer is kept for that exact
  address with the connection (`Stored::plaintext`), mints the grant (`seerr::store::connection`,
  again after a sign-in or a return to the foreground, with no proof of who answers there: Seerr
  has no anonymous identity to check), and goes with a changed address, which is asked again. The
  question gives the stronger wording for an address that is not a home-network number. Not allowed, Test connection says so and nothing is sent; the request door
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

Delete all local data removes the record and the live copy (`seerr::store::delete_all`). The
opened client holds the key too, so any change of the live copy (Seerr off, a new address or key,
Delete all local data) drops it (`seerr::live::forget`).

## Testing it

`tests/mock_seerr.py` serves the calls above (paged users with one linked to `tests/mock_jf.py`'s
user, the five Discover lists at three pages each, details with seasons and their status and watch
providers for US, GB and PL, recommendations, request create with the bodies kept at `/__requests`
and Seerr's 409 and 202 refusals, the image proxy), with `--demo` (the demo library's titles and
artwork, under the TMDB ids `tests/mock_jf.py --demo` gives its films and series), `--no-imageproxy`
and `--bad-key` modes; its first film is available as Sintel, which exists in `mock_jf.py --demo`.
`tests/test_mock_seerr.py` is its self-test, run by `make check`. The simulator takes a connection
for one run from `/tmp/nativejelly-seerr=<url>` and `/tmp/nativejelly-seerrkey=<key>` (memory
only); `settings=seerr` opens the Settings page, `discover[=<row>]` the Discover page and
`seerrtitle=movie:<id>|tv:<id>` (with `seerrok`) a Seerr detail page (`docs/litefin-shots.md`).
