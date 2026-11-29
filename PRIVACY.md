# JellyRust Privacy Policy

The app shows a shorter version of this policy under Settings, About, Legal notices, Privacy policy.

## Who is responsible

macluckylab is responsible only for the data JellyRust stores locally on the television. Contact:
<https://github.com/mac-lucky/jellyrust/issues>.

## Your Jellyfin server

JellyRust is an independent client for Jellyfin. It has no account, online service or reporting of
its own and sends nothing anywhere except to your Jellyfin server and, if you set one up, your
Seerr server (and TMDB's image host, for posters that server does not pass through), and to MDBList
if you turn it on (both below), and, if you turn on Wake-on-LAN, a wake-up packet to your home
network (below): signing in, browsing and playing
media, watch progress and every other server feature go directly to the Jellyfin server whose
address you enter, and are handled by that server and whoever operates it. JellyRust's developer
does not receive any of it.

## Your Seerr server

If you set up Seerr in Settings > Plugins, JellyRust also talks to that Seerr server, directly, with
the API key you enter there: it checks the connection, reads what Seerr suggests and what it knows
about a title, and sends the requests you make, as the Seerr user linked to your Jellyfin user.
That server and whoever operates it handle all of it. When the Seerr server does not pass images
through itself, posters are loaded from TMDB's image host (image.tmdb.org), which then sees the
television's address; Settings > Plugins > Seerr says which. Seerr is off until you turn it on, and
while it is off, or has no address or key, JellyRust contacts nothing for it. Over plain http the
key is sent only to an address you allowed unencrypted connections to, as for Jellyfin, but Seerr
has no identity JellyRust can check, so whatever answers at that address receives it.

## Wake-on-LAN and reverse proxy headers

If you turn on one of the Wake-on-LAN switches in Settings > Display and enter your server's MAC
address, JellyRust sends a Wake-on-LAN packet when the switch says (when it starts, when a request
gets no answer, or when the sign-in page looks a server up). The packet is a broadcast on your
home network, to UDP port 9, and carries only that MAC address: every device on the network
receives it, and it leaves the network no further than your router lets a broadcast go. With every
switch off, or no address entered, JellyRust sends none.

If you add reverse proxy headers to your server in Settings > Account > Reverse Proxy Headers, or
with Proxy Headers on the sign-in page before you sign in to it (the headers a gateway such as
Cloudflare Zero Trust or Pangolin asks for), JellyRust adds them to
every request to that server's address, images and playback included, and to no other address:
not your Seerr server, not MDBList and not TMDB. Set on the sign-in page, they go to each address
the sign-in tries for what you typed (the same server name or IP on the ports Jellyfin and
reverse proxies use) until one answers, and from then on to that one; headers set for an https
address never go to a plain-http one, where anyone on the way could read them, and over plain http
they go only to an address you allowed unencrypted connections to, as your sign-in does. Their values are typically credentials of that
gateway, which receives them; JellyRust never shows a saved value again and never writes one to
its log.

## MDBList

If you turn on MDBList in Settings > Plugins > MDBList and enter your MDBList API key, JellyRust
asks MDBList (api.mdblist.com) for the ratings of each film or series whose details page you open,
and of the titles Home's hero carousel shows unless you turn that off there. An episode or a
season is asked about as its series. Each request carries your API key and the title's IMDb or TMDB
identifier, which JellyRust reads from your Jellyfin server; MDBList, run by its own operator,
receives them and sees the television's address. Test connection asks MDBList for your account's
daily request limit and how much of it is used. The ratings are kept in memory only, for at most
256 titles, until JellyRust closes, MDBList is turned off or the key changes; a title whose answer
is still kept is not asked about again. The key is kept with
the sign-in and sent only over an encrypted connection, never over plain http. MDBList is off
until you turn it on, and while it is off, or has no key, JellyRust contacts it for nothing.
[docs/mdblist.md](docs/mdblist.md) has the details.

JellyRust contains no crash-reporting or analytics code. The optional crash reports and product
analytics that Native Jelly offers were removed from this fork, together with the question that
asks for them.

When you enter an address without `http://` or `https://`, JellyRust tries plain http first for an
address on your home network and https first for a domain name, and falls back to the other if the
first does not answer. Over http, your password, access token and everything JellyRust exchanges
with the server travel over the network without encryption. Enter the full `https://` address for
a server you reach over the internet.

JellyRust sends nothing that signs you in over plain http until you allow it for that server. It
asks once, naming the server and saying whether its address is on your home network or the
internet. The answer covers that server at that address only. Each time JellyRust connects, it
first checks, without sending anything that signs you in, that the same server answers there. The
answers are stored on this television without any user name or token. They are kept when you sign
out; Settings > Account lists them under Unencrypted connections and turns each one off, and Delete all local
data removes them.

## On this television

JellyRust stores the address, name, identifier and version of the Jellyfin server you signed in to,
and for each person signed in on this television (up to twelve, listed on the Who's watching?
screen) their user name and user identifier there, the access token that server issued to this
television and the device identifier it was issued under, in one file created with mode 0600. It
never stores your password, and no key you press or text you type on the sign-in page reaches the
event log (lines about the connection are written with the server's address replaced by `<host>`, as every line is). If a person turns on Require PIN for this profile (Settings >
Account), their profile's PIN is kept with their sign-in as a salted one-way verifier, never the
digits themselves, and no PIN digit reaches the event log. When the server refuses a person's
sign-in (the token was revoked or expired), their sign-in is removed but that verifier is kept, with
their user and server identifiers and no token, until they sign in again. If you set up Seerr, the Seerr switch, the server address and the API
key are kept with the sign-in, in the same place, and so are MDBList's switches and API key if you
set it up, and your server's reverse proxy headers if you add any. The ratings MDBList answers are
held in memory only. The Wake-on-LAN switches and the server's MAC address are kept with the app's
other display preferences.

It also keeps downloaded artwork (posters, backdrops and cast images, cached as bounded files for
reuse across restarts), the fallback font file you pick from your server in Settings > Display, each person's Home library choices, recent searches and subtitle timing
adjustments, kept apart from everyone else's, your playback quality, Direct Play and app language
preferences, which the whole television shares, and local technical logs: a small rotating event
log and a bounded storage status snapshot. It keeps no bookmark of its own for where you stopped
watching: playback position is held by your Jellyfin server.

Development builds have an input and frame recorder used to reproduce bugs. A release build, the
one you install, has it compiled out, and its recordings never leave the device they were made on.

## Retention

Signing out removes that one person's Jellyfin sign-in from this television (their user name and
identifier there, the access token and their profile's PIN) and asks the server to revoke the token; everyone else
signed in stays. When the last person signs out, the address, name and identifier of the server
signed in to last are kept, with no user or token, so the sign-in screen can offer it under Recent;
signing in to another server replaces it. A server's reverse proxy headers are kept with that
server's address when everyone signs out, because signing in to it again needs them.

**Signing out does not currently remove anything else JellyRust keeps**, including that server and
the signed-out person's library choices, searches and subtitle adjustments: use Delete all local
data to remove those. The event log rotates continuously and the storage snapshot is replaced when
its bounded status changes. The app language preference belongs to this television and is kept
when you sign out. Delete all local data signs everyone out, asks the server to revoke every token,
and removes all of it, including the server under Recent, the Seerr address and key, the MDBList key,
the reverse proxy headers, the server's MAC address, the downloaded fallback font and the language
preference.

## Your choices

There is no reporting to turn on or off. Seerr and MDBList are off until you turn them on in
Settings > Plugins. The details page's Ghost Mode button plays a title without telling your
Jellyfin server you watched it: no playback progress, no "now playing" and no watched mark is sent
for it, so the server keeps none (it still serves the video, so it still sees the stream itself).
Intros that Settings > Plugins > Local intros plays before a film report nothing either.
Delete all local data in Settings removes everything JellyRust stored on this television. What
your Jellyfin server keeps, such as watch progress and favourites, is managed on that server.

## Where data is processed

JellyRust's developer processes nothing JellyRust does, and no third party does either, except
TMDB's image host, which serves posters (and sees this television's address) when your Seerr
server does not pass them through, and MDBList, which receives your API key and the identifiers of
the titles you open and of those Home's hero carousel shows, if you turn it on. A Jellyfin or Seerr
server you connect to may be located
anywhere and is operated by whoever runs it, not by JellyRust's developer.

## Uninstalling

Removing JellyRust removes the application, but webOS gives an application no way to run code as
it is removed, so anything kept outside the application's own directory can survive. Your sign-in
is deliberately kept there so that reinstalling does not sign you out, and so is your app language
preference. Use Delete all local data **before** uninstalling if you want nothing of JellyRust left
on this television.

## Contact and non-affiliation

Privacy questions: <https://github.com/mac-lucky/jellyrust/issues>. Issues there are public, so do
not post anything you would not want others to read. Report security vulnerabilities privately at
<https://github.com/mac-lucky/jellyrust/security/advisories/new>.

JellyRust is an independent, unofficial application. It is not produced by, endorsed by, or
affiliated with the Jellyfin project, LG Electronics Inc., Native Jelly, PlxNative or Litefin.
