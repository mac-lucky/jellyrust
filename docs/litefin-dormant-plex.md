# The dormant plex.tv half of the catalog

Read before changing `catalog/account.rs`, `discover.rs`, `probe.rs`, the discovery, picker and switch flows of
`auth.rs`, or `net::keypin`. They compile and are tested, but the product never reaches them: `account.rs` refuses
every origin except the loopback stand-in (`/tmp/nativejelly-plextv`). Do not wire them back and do not delete them in
passing: upstream still edits them. How Plex structures shared servers, with measurements: `shared-servers.md`.

## Finding a server (`probe.rs`, `auth.rs`)

- A probe verifies `machineIdentifier` in the answer before it accepts an address. `Connection.local` means "a private
  (RFC1918) address", not "on our LAN": another machine may answer there. `publicAddressMatches` is the field that means
  the latter; without it, a server that is not ours keeps only its advertised HTTPS address.
- Only an answer this build may send a credential to can win the race. `probe::candidates` stamps
  `credential_eligible` once, from the policy; asking again at activation let a plaintext twin become the live
  server for about 100 ms. The verdict order is `At` > `InsecureOnly` > `Refused` > `No`, and `InsecureOnly` ("Not
  secure") outranks a 401.
- `/identity` proves the machine, not the token. A server becomes the primary only after an authenticated
  `GET /library/sections`; an empty container is a success. These attempts share 20 s, each capped at 5 s for a local and
  10 s for a remote or relay address; probing and pacing do not spend that budget.

## Dialling without DNS (`net::origin::ResolvePin`)

- A `*.plex.direct` name resolves only through the public zone, so a LAN with its uplink down, or a router with
  DNS-rebind protection, cannot reach a server one hop away. The pin dials the address advertised beside the name.
- A pin is built only when the dashed label encodes the stored address, for the probe as well as the winning `Client`. It
  changes where the address comes from, never what is trusted: the name stays in the URL and in SNI.
- `/tmp/nativejelly-nowan` makes every unpinned name fail the way a dead resolver does.

## Key mode (`net::keypin`)

- The TV has no battery clock, so before NTP a valid certificate can read as expired (`CURLINFO_SSL_VERIFYRESULT` 10) or
  not yet valid (9). Only then, and only with a remembered key for that exact `host:port`, the request is repeated once with
  `CURLOPT_PINNEDPUBLICKEY`, `CURLOPT_SSL_VERIFYPEER` 0 and `CURLOPT_SSL_VERIFYHOST` still 2.
- **Its security is the key pin plus the name check, and nothing the date check used to imply.** OpenSSL stops at the
  first error, so 9 or 10 does not prove that the date was the only problem; it also engages for a certificate that has
  really expired; the remembered key has no expiry of its own.
- `keypin::apply` sets the pin first and drops `VERIFYPEER` only after libcurl accepted it; `confirm` compares the leaf's
  key again, for a TLS backend that accepts the option and never enforces it. Every key-mode handle uses
  `CURLOPT_FRESH_CONNECT` and `CURLOPT_FORBID_REUSE`. A different key is rc 90 and is never served.
- Learn a key only from a fully verified connection to an origin that has a `ResolvePin`, never from a key-mode answer
  or a relay. The keys live in `Session::server_key_pins`; `session::replace_cache` is the one place that projects them
  into the table.
- They sit in the public preferences, so sign-out forgets them through `storage::state::ACCOUNT_BOUND_PREFERENCES`. A new
  account-bound preference goes in that list too.
- A success latches the host for 10 minutes. Log neither a pin nor a `host:port`.

## Switching profile offline

- Every online seating stores a `ProfileCreds` record in `Session::profiles`, with a `PinVerifier` for a protected
  profile (PBKDF2 under a random salt), never the PIN.
- `account::SwitchOutcome` decides: `Refused` by plex.tv ends the switch, only `Unreachable` falls through to
  `auth::offline_activation`, which seats a protected profile on its PIN and says so when a profile was never seated
  online.
- `account::plex_tv_recently_unreachable` (a 45 s memo) sends the pick to the cache first, so an outage does not cost a
  connect timeout per pick.

## Plaintext grants from discovery (`grant.rs`)

- Discovery mints a grant only from a fresh `InsecureEvidence::plaintext_eligibility` verdict and the recorded
  `Session::plaintext_consent`, captured at the spawn site as `grant::PlaintextAsk`. A stored plaintext origin registers
  without a token until discovery mints again.
- `grant::UpgradeRetry` keeps rediscovering a granted server, and an HTTPS registration retires the grant.
