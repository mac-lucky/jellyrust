# Security policy

## Reporting a vulnerability

Report to the maintainer, macluckylab, privately through GitHub's vulnerability reporting at
<https://github.com/mac-lucky/jellyrust/security/advisories/new>, not in a public issue. Leave out
access tokens, server addresses and anything about what is being watched.

JellyRust is a modified version of [Native Jelly](https://github.com/sostk/native-jelly), itself a
fork of [PlxNative](https://github.com/GLinnik21/plx-native). A flaw that is also present upstream
is worth reporting there too, through that project's own security policy.

## What is in scope

The app, its packaging, and the host-side tools in `tools/` and `ci/`. Concretely, the things worth
looking at:

- **The `/tmp` trigger surface.** `/tmp` is mode 1777 in webOS's production jail, so any co-resident
  process can create files there. Roughly forty `nativejelly-*` files change behaviour, and three are
  outright takeovers: `nativejelly-token` beats the signed-in session, `nativejelly-servers` injects a
  server and its token, `nativejelly-url` replaces the stream. **All of it is compiled out of a
  release build** by dropping the `devtriggers` cargo feature, and `ci/check-elf.sh` measures that
  on the shipped bytes rather than asserting it. A release binary that still carries any of it is a
  valid report, and a serious one.
- **The event log.** `nativejelly-events.log` is created 0600 and every line goes through
  `eventlog::scrub::scrub_local` before the write. A line that reaches it carrying a credential, a
  Jellyfin access token, a server's host name, a user name, a household name or anything about what
  is being watched is a valid report; see [PRIVACY.md](PRIVACY.md) for the contract that is meant
  to hold.
- **The Jellyfin sign-in file.** `jellyfin.json` holds the server address, the user, and the access
  token that server issued, never the password. A user who turned on Require PIN for this profile
  also has their profile PIN there as a salted PBKDF2-HMAC-SHA-256 verifier, never the digits (kept
  through a refused sign-in until the user signs in again); the
  PIN is a local convenience lock, not a security boundary against someone who can read the file.
  A PIN digit, or the key presses or pointer clicks that typed one, reaching the event log or the recorder is in
  scope. It is written 0600 through the same atomic door as
  the session file, and is **not** encrypted with the Key Manager. A way to read it from another
  process, or to make the app write it somewhere world-readable, is in scope. So is any path where
  the password outlives the sign-in request, and any key press, typed text or pointer click on the
  sign-in page (its address, user name and password fields alike) reaching the event log, the
  debug overlay or the recorder. Lines about the connection are logged with the server's address
  replaced by `<host>`, as every line is (the event log entry above).
- **TLS.** Certificate verification is on for every HTTPS request. When a server's certificate
  fails only its validity-date check (the television has no battery-backed clock) and a public key
  was remembered for that exact host and port from an earlier fully verified connection, the
  request is repeated with the chain-and-date check replaced by a pin on that key; the name check
  stays on. A host with no remembered key never takes this path (`net.rs`,
  `net::keypin`). The product path talks only to the Jellyfin server whose address you enter and,
  once you set it up in Settings > Plugins > Seerr, the Seerr server you enter there (and TMDB's
  image host when that server does not pass images through, `docs/seerr.md`), and once you turn it
  on in Settings > Plugins > MDBList, MDBList's API at `https://api.mdblist.com` (`docs/mdblist.md`).
  The Seerr API key follows the same rule as a Jellyfin token: over `http://` it is sent only where
  a token could be. Settings > Plugins > Seerr asks for that consent for its own address when a
  plain-http one is saved or tested, keeps the answer for that exact address and mints a grant that
  admits that origin alone (`seerr/store.rs`); a changed address revokes it and is asked again.
  Unlike a Jellyfin server, Seerr answers no anonymous request with an identity to check, so the
  answer is for the address alone: after a sign-in or a network change the grant is minted again
  from it, and the key goes to whatever answers at that address. The MDBList key rides MDBList's query string (`apikey=`) and goes only to that
  https origin; the event log redacts it on any line that carries it.
  Over `http://`, your password, access token and everything JellyRust exchanges with that
  server travel without encryption, so enter `https://` for a server you reach over the internet.
  A token sent over plaintext to an origin the user did not enter, or to a server other than the
  one the token names, is in scope.
  Only an explicit developer-trigger build can otherwise allow the lab path, and it logs the
  exception without the URL.
  Anything that disables, downgrades or bypasses these rules is in scope, including a key-mode
  request that accepts a different key or a wrong name; so is any path where a failure to *set* a
  security option results in a request going out anyway.
- **Reverse proxy headers.** Settings > Account > Reverse Proxy Headers (or Proxy Headers on the
  sign-in page, for the typed address) adds headers a person
  enters (typically a gateway's client secret) to every request to that one server's exact origin,
  over both transports and the media plane (`net/src/net/proxy_headers.rs`). They are kept with the
  sign-in, never shown once saved, redacted from the event log by value, and typed on a page whose
  key presses stay out of the log and the recorder. A header name is refused unless it is an HTTP
  token that is not a credential or framing header JellyRust sets itself, and a value with a line
  break is refused, so neither can inject a line. A libcurl request carrying them does not follow
  redirects, and one that follows redirects carries none; the plaintext media path follows a
  redirect by opening each hop afresh, asking again for that hop's origin, so a hop to the same
  origin carries them and a hop anywhere else carries none. Set on the sign-in page, they also go,
  for the length of the sign-in's lookup, to each address it tries for what was typed (the same
  host on Jellyfin's and the proxy ports, `jf/address.rs`), except that headers kept for an https
  address never go to a plain-http one, and stay with the one that answers when it could receive
  them (`jf/store.rs` `trying_sign_in`, `reaches`). Over plain http they go only where the person
  allowed a token to: in a developer build, or to an origin they allowed unencrypted connections
  to, with its grant live or their kept answer (`jf/store.rs` `plaintext_headers_allowed`, asked as
  each request is built), so the identity re-proof at boot and after a network change carries
  them, and the anonymous `/System/Info/Public` probe before the first consent carries none: a
  plain-http server behind a gateway that refuses that probe without its headers cannot be signed
  in to in a store build (use its https address). Such a
  header reaching another origin (Seerr, MDBList, TMDB, a redirect target, a host other than the one
  typed), plain http when it was set for https or without that consent, a log, or the wire with a
  line break in it, is in scope.
- **Wake-on-LAN.** With a Wake-on-LAN switch on and a MAC address set, the app sends a UDP
  broadcast to port 9 of the local network carrying that address (`jf/wol.rs`), to
  255.255.255.255 or, where that is refused, to the subnet's own broadcast address under the
  netmask `/proc/net/route` gives (none at all where it cannot be read); with every switch off it
  sends none. A packet sent while every switch is off, or to anything but a broadcast address, is
  in scope.
- **The session file.** `<id>-auth.json` holds one access token per server your account can reach.
  It is encrypted with the firmware's authenticated Key Manager where
  `com.webos.service.keymanager3` is available and permitted, with a 0600 plaintext compatibility
  fallback otherwise. The legacy `com.palm.keymanager` AES-CFB interface is not used because it
  provides no authenticated-encryption operation. The file is always created 0600 through
  `open(2)`'s own mode argument. A downgrade of an existing encrypted file, a way to read it from
  another process, or a way to make the app write it somewhere world-readable is in scope.
- **The bundled FFmpeg.** Built from unmodified FFmpeg 9.0 with demuxers, parsers, bitstream
  filters, subtitle decoders, the audio decoders `ci/build-ffmpeg.sh` lists (TrueHD/MLP, FLAC,
  ALAC, Vorbis, PCM, MP2) and the AC-3 encoder. All of them are fed untrusted bytes from the
  network, so a parser or decoder bug reachable through `ff.rs` is in scope. Report FFmpeg's own
  bugs upstream as well.

## What is not in scope

- Post-compromise access by an attacker who already has root on the television. Root is not an app
  prerequisite; a report whose only precondition is an already-rooted OS describes a platform
  compromise rather than an app sandbox escape.
- The webosbrew Homebrew Channel, webOS itself, LG's own libraries, or the Jellyfin server.
  Report those to their maintainers.
- Missing hardening that costs nothing to an attacker who is already executing code in the app's
  jail, unless you can show a concrete consequence.

## What this app does not have

No account of its own, no server, no payment path, and no user-generated content. It signs in to
**your** Jellyfin server and talks only to it, to your Seerr server if you set one up
(`docs/seerr.md`) and to TMDB's image host for posters that server does not pass through, to
MDBList if you turn it on (`docs/mdblist.md`), and, with Wake-on-LAN on, broadcasts a wake-up
packet on the local network.

**It has no telemetry.** JellyRust contains no crash-reporting, analytics or other reporting code:
the Sentry and PostHog clients, the report queue and the consent screens inherited from Native Jelly
were removed from this fork, and the package ships no crash-upload helper. A crash is written only
to the local crash log on the television. The app never contacts plex.tv or Plex's metadata provider
(`catalog/account.rs`, `catalog/discover.rs`). A build that sends anything to a host other than the
Jellyfin server you entered, the Seerr server you entered, for posters that server does not pass
through TMDB's image host, and, with MDBList on, `api.mdblist.com`, or that sends anything but the
Wake-on-LAN packet to the local network's broadcast address, is a valid report, and a serious
one. So is a Seerr or MDBList API key reaching a log or a plain preference file. [PRIVACY.md](PRIVACY.md) is the
full account of what the app stores.
