# MDBList

JellyRust can show a title's ratings from many sources (IMDb, TMDb, Rotten Tomatoes and its
audience score, Metacritic and its users, Trakt, Letterboxd, RogerEbert.com and MDBList's own
score) the way Litefin's MDBList Ratings plugin does. It asks MDBList's API (`api.mdblist.com`)
directly, with the person's own MDBList API key, not through the MDBList Ratings Jellyfin server
plugin Litefin reads. This page says how to connect, what is sent and what is kept. The client is
`rust-modules/src/mdblist/`; the Settings page is `screens/mdblist.rs`; the drawing is
`appkit/mdb_ratings.rs`.

## Connecting

Settings > Plugins > MDBList:

1. **MDBList Ratings** (Litefin's `plugin:enabled:mdblist-ratings`): off by default. While it is
   off, or no key is set, JellyRust dials nothing.
2. **API key**: the key from the person's mdblist.com account. It is typed on the television's
   keyboard and drawn as dots; once saved it is never shown again, and a new entry replaces it.
3. **Test connection** (the page also runs it on opening while MDBList is on with a key): asks
   `GET /user`, which answers whether the key is accepted and the account's daily request limit
   (`api_requests`) and use (`api_requests_count`). The status line under it says those counts, or
   why the check failed: a refused key (401, or 403 for a blocked account), a spent limit (429), no
   answer or a certificate that did not verify. Settings > Plugins shows the same in one line.
4. **Show MDB ratings in the hero** (Litefin's `pref:heroCarouselMdbList`, on by default): the
   Home hero carousel shows the slide's ratings in its meta line.

Litefin offers no choice of sources (its server plugin's administrator picks them), so neither does
JellyRust: every source MDBList answers with is shown, in MDBList's order. Litefin's Show Awards
Badges (`pref:showMdbAwards`) has no counterpart: MDBList's API reports no awards (Litefin's badges
come from the Jellyfin plugin's own award datasets), so it is a `feature:` row in
`docs/litefin-settings.md`.

## What is sent

- `GET https://api.mdblist.com/user?apikey=<key>` for Test connection.
- `GET https://api.mdblist.com/{imdb|tmdb}/{movie|show}/{id}/?apikey=<key>` for a title, by its
  IMDb id when it has one, else its TMDB id (TMDB numbers films and series separately, so the kind
  goes with it). The ids are the Jellyfin item's `ProviderIds`, read with one `/Items/{id}` request
  to the Jellyfin server (`jf::Jf::provider_ids`); an episode or a season asks as its series. A
  title with neither id asks nothing.
- A title is asked for only by a page that shows its ratings: a Jellyfin detail page, and the Home
  hero's slide on screen while its switch is on, the page is uncovered and its art in view; neither
  asks while Score Visibility hides that title's scores. Nothing is fetched ahead, because MDBList
  counts every request against the account's daily limit (1,000 on the free tier).

The key rides the query string, as MDBList takes it. The request door (`http.rs`) counts `apikey=`
as a credential, so it never leaves over plain http (MDBList's origin is https only, and its
certificate must verify; a failure is an error, never bypassed). No call site logs a URL, and the
event log's backstop (`nj_base::eventlog::redact_tokens`, then the local scrub) replaces the value
of any `apikey=` with `<redacted>`. The check logs its outcome alone (`mdblist: connected`,
`mdblist: check failed: <code>`), a lookup only its failure (`mdblist: lookup failed: <code>`).

## What is kept

The switch, the key and the hero switch, in one record beside the Jellyfin sign-in: the `mdblist`
extension of the session record's protected half (`mdblist/store.rs`,
`session::set_mdblist_connection`), the same place and the same routine write as the Seerr
connection. Never in `UiPrefs` or any public preference. Nothing typed on the MDBList page reaches
a log or a recording (`app::bridge::secret_text_entry`), and the page's logical state carries the
key's length only.

The ratings are held in memory only (`mdblist/cache.rs`): one entry per title for the session, at
most 256 (the least recently read goes first), so opening a page twice asks once. A failed title
waits two minutes before it is asked again; a refused key or a spent limit holds every new ask for
fifteen minutes, and a Test connection that MDBList answers lifts that hold. A new key, MDBList
switched off and Delete all local data forget every entry. Delete all local data also removes the
record (`mdblist::store::delete_all`).

## Drawing

- Details: a row under the tech pills, Litefin's `.mdblist-ratings-row` (a rating every 20, the
  number 8 after its mark), wrapping as Litefin's does but to two lines at most
  (`appkit::mdb_ratings::MAX_LINES`). The room is held from the page's first layout: both lines
  while MDBList has been asked and not yet answered, the lines the answer takes once it has, so the
  answer landing moves nothing under it; a title MDBList has no rating for holds no room on the
  next visit, and neither does Score Visibility hiding the scores. Jellyfin's own star and critic
  score in the meta row stay as they are.
- Home hero: pills at the end of the meta line, Litefin's `.hero-mdb-item` (white .2, padding 2x8,
  the number bold), in the community score's place: Litefin's hero drops its star once MDBList's
  ratings are in. While the hero shows MDBList's ratings, a borrowed slide's `shared by` run goes
  before that score slot, so the answer landing moves nothing else on the line.
- Marks: a source's name on the meta row's rating plate; Rotten Tomatoes' critics and audience
  wear the app's own tomato and crowd glyphs, fresh from 60 and muted below, as Litefin swaps its
  fresh and rotten icons. No provider logo is shipped or fetched.
- Numbers follow Litefin's formatter (`ratingsFormatter.js`): percentages for Rotten Tomatoes, its
  audience, Trakt and MDBList; Metacritic's bare 0-100 number; one decimal on ten for IMDb, TMDb,
  Letterboxd, Metacritic's users and the rest (`mdblist::models::score`).

## Testing it

`tests/mock_mdblist.py` serves both calls for the demo library (`--bad-key` answers 401,
`--rate-limit` 429, and `/__requests` lists the title requests with the key redacted);
`tests/test_mock_mdblist.py` is its self-test, run by `make check`. The demo library carries no
provider ids unless `tests/mock_jf.py` is started with `--provider-ids`. The simulator takes a
connection for one run from `/tmp/nativejelly-mdblistkey=<key>` and `/tmp/nativejelly-mdblist=<origin>`
(memory only), and `settings=mdblist` opens the page (`docs/litefin-shots.md`).
