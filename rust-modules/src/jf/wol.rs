//! **Wake-on-LAN** (Litefin's Display > Wake-on-LAN (WOL) switches and Server MAC Address): a
//! magic packet that wakes a sleeping server, and the waits Litefin keeps around it.
//!
//! The packet is six `0xFF` bytes then the server's MAC sixteen times, sent by UDP broadcast to
//! port 9 (Litefin's only port) from a plain `std` socket with `SO_BROADCAST`; no library is linked
//! and no FFI is added. When the broadcast address is refused (a sandbox or a libc that will not
//! send to `255.255.255.255`), the packet goes to the television's own subnet's broadcast address
//! instead, worked out from its address and the netmask `/proc/net/route` gives it, and the log
//! says which; where that cannot be read, nothing goes to a guessed address. Nothing is sent
//! unless a switch is on and a valid MAC is set.
//!
//! When the switches act, and how long the app then waits, follow Litefin
//! (`src/api/AuthManager.js`, `src/api/ApiClient.js`):
//!
//! * **On Startup**: once at launch, before the first request to the kept server (Litefin probes
//!   first and sends after a failed probe; the packet is harmless to a server that is up, and
//!   sending it first saves a timeout). Requests that then fail wait for the server: 6 probes,
//!   25 with Extended Wait. The same switch makes a sign-in's address lookup try again the same
//!   way once it found nothing (Litefin's `connectToServer`).
//! * **On Request Timeout**: a Jellyfin request that got no answer sends the packet and waits, 5
//!   probes (25 with Extended Wait), then is sent once more.
//! * **On Server Discovery**: the packet goes out as the sign-in page looks a server up (JellyRust's
//!   discovery is that lookup of the typed or recent address); there is no wait.
//!
//! Each waiter counts its own probes, as each of Litefin's loops does: [`RETRY`] after the
//! previous one failed, each on its own timeout. So a wait is the pauses (18 s for 6 probes, 75 s
//! for 25) plus the time the probes themselves take, which Litefin's labels round to about 18 s
//! and about 90 s; neither the time the failing request took before it joined nor another
//! waiter's probes come out of it. A request that fails within the pauses' length after the
//! packet, or while anyone still waits, joins the wake rather than sending again.
//!
//! A wait never runs on the main thread, which boots the app and then draws every frame, nor on a
//! worker the main thread joins (the playback stop's, `route::drain_scrobble`, and the progress
//! reporter that worker joins in turn): each marks itself ([`never_wait_on_this_thread`]), and a
//! request that fails there only sends. Other workers wait. While a wake is under way, [`waking`]
//! is true and the sign-in and Home loading states say so; any answer from the server
//! ([`answered`]: `catalog::Client::jf_send`, the image probe, the unencrypted-connection proof)
//! ends it.
use std::net::{IpAddr, Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A server's MAC address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mac(pub [u8; 6]);

impl Mac {
    /// Six hex pairs separated by `:` or `-` (one separator throughout), or twelve hex digits
    /// (Litefin's "raw hex"). Surrounding blanks are ignored; anything else is `None`.
    pub fn parse(text: &str) -> Option<Mac> {
        let text = text.trim();
        let pairs: Vec<&str> = match [':', '-'].into_iter().find(|sep| text.contains(*sep)) {
            Some(sep) => text.split(sep).collect(),
            None if text.len() == 12 && text.is_ascii() => (0..6).map(|i| &text[i * 2..i * 2 + 2]).collect(),
            None => return None,
        };
        if pairs.len() != 6 {
            return None;
        }
        let mut out = [0u8; 6];
        for (byte, pair) in out.iter_mut().zip(pairs) {
            if pair.len() != 2 || !pair.bytes().all(|b| b.is_ascii_hexdigit()) {
                return None;
            }
            *byte = u8::from_str_radix(pair, 16).ok()?;
        }
        Some(Mac(out))
    }

    /// The magic packet: six `0xFF` bytes, then the MAC sixteen times.
    pub fn packet(&self) -> [u8; 102] {
        let mut p = [0xFFu8; 102];
        for chunk in p[6..].chunks_exact_mut(6) {
            chunk.copy_from_slice(&self.0);
        }
        p
    }
}

impl std::fmt::Display for Mac {
    /// `AA:BB:CC:DD:EE:FF`, how the field shows a saved address.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [a, b, c, d, e, g] = self.0;
        write!(f, "{a:02X}:{b:02X}:{c:02X}:{d:02X}:{e:02X}:{g:02X}")
    }
}

/// The UDP port the packet goes to: Litefin's (its service sends to 9 alone).
pub const PORT: u16 = 9;
/// Litefin's pause between two probes of a waking server.
pub const RETRY: Duration = Duration::from_secs(3);

/// The four switches and the address, as the settings hold them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Prefs {
    pub startup: bool,
    pub timeout: bool,
    pub discovery: bool,
    pub extended: bool,
    pub mac: Option<Mac>,
}

impl Prefs {
    pub(crate) fn of(p: &crate::catalog::session::UiPrefs) -> Prefs {
        Prefs {
            startup: p.wol_on_startup,
            timeout: p.wol_on_timeout,
            discovery: p.wol_on_discovery,
            extended: p.wol_extended_wait,
            mac: Mac::parse(&p.wol_mac),
        }
    }

    /// The settings as they stand now (`session::peek`, safe on any thread).
    pub fn current() -> Prefs {
        Self::of(&crate::catalog::session::peek().ui_prefs)
    }
}

/// What asks for the packet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Startup,
    /// A sign-in's address lookup found nothing; the startup switch governs it (Litefin's
    /// `connectToServer`).
    SignIn,
    Timeout,
    Discovery,
}

impl Trigger {
    fn armed(self, p: &Prefs) -> bool {
        match self {
            Trigger::Startup | Trigger::SignIn => p.startup,
            Trigger::Timeout => p.timeout,
            Trigger::Discovery => p.discovery,
        }
    }

    /// How many probes the app waits for the server after the packet, [`RETRY`] apart: Litefin's
    /// 6 at startup and sign-in, 5 after a timed-out request, 25 for either with Extended Wait,
    /// and none for discovery, which only sends.
    pub fn attempts(self, extended: bool) -> u32 {
        match (self, extended) {
            (Trigger::Discovery, _) => 0,
            (_, true) => 25,
            (Trigger::Startup | Trigger::SignIn, false) => 6,
            (Trigger::Timeout, false) => 5,
        }
    }
}

/// What a wait needs of the world: a clock, a sleep and a sender. The real one is [`Real`]; the
/// tests' is a fake clock and a recording sender.
pub trait Env {
    fn now(&self) -> Instant;
    fn sleep(&self, d: Duration);
    /// Send `mac`'s packet; `false` when no socket would take it.
    fn send(&self, mac: &Mac) -> bool;
}

#[derive(Clone, Copy, Debug)]
struct Window {
    /// The packet's time plus its trigger's pauses: until then a request that fails joins this
    /// wake, as it does while anyone still waits ([`Waker::waiters`]).
    until: Instant,
    /// The probes each waiter makes ([`Trigger::attempts`] of the trigger that sent).
    attempts: u32,
    /// The server answered: the window is over, and waiters still in it go on at once.
    awake: bool,
}

/// One wake at a time: the window a packet opened, which every request that fails meanwhile joins
/// rather than sending again.
pub struct Waker {
    window: Mutex<Option<Window>>,
    /// Callers inside [`Waker::wait`]: while any is, the wake is under way whatever the clock says.
    waiters: AtomicU32,
}

impl Default for Waker {
    fn default() -> Self {
        Self::new()
    }
}

impl Waker {
    pub const fn new() -> Self {
        Self { window: Mutex::new(None), waiters: AtomicU32::new(0) }
    }

    fn window(&self) -> Option<Window> {
        *self.window.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Send for `trigger` when its switch is on and a valid MAC is set, and open the wait window
    /// of its [`Trigger::attempts`]. `true` when a packet left.
    pub fn wake(&self, env: &dyn Env, prefs: &Prefs, trigger: Trigger) -> bool {
        let Some(mac) = prefs.mac.filter(|_| trigger.armed(prefs)) else { return false };
        if !env.send(&mac) {
            return false;
        }
        let attempts = trigger.attempts(prefs.extended);
        if attempts > 0 {
            *self.window.lock().unwrap_or_else(|e| e.into_inner()) =
                Some(Window { until: env.now() + RETRY * attempts, attempts, awake: false });
        }
        true
    }

    /// A packet left and the server has not answered yet: inside its window, or while anyone still
    /// waits for it.
    pub fn waking(&self, now: Instant) -> bool {
        self.window().is_some_and(|w| !w.awake && (now < w.until || self.waiters.load(Ordering::Acquire) > 0))
    }

    fn is_awake(&self) -> bool {
        self.window().is_some_and(|w| w.awake)
    }

    /// The server answered: the wait is over.
    pub fn awake(&self) {
        if let Some(w) = self.window.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
            w.awake = true;
        }
    }

    /// Wait for the server: the window's [`Window::attempts`] probes of this caller's own, each
    /// [`RETRY`] after the one before it ended. `true` once a probe (this caller's or another
    /// waiter's) found it up; `false` when this caller's probes ran out.
    fn wait(&self, env: &dyn Env, probe: &mut dyn FnMut() -> bool) -> bool {
        let Some(attempts) = self.window().map(|w| w.attempts) else { return false };
        struct Waiting<'a>(&'a AtomicU32);
        impl Drop for Waiting<'_> {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::AcqRel);
            }
        }
        self.waiters.fetch_add(1, Ordering::AcqRel);
        let _waiting = Waiting(&self.waiters);
        for _ in 0..attempts {
            if self.is_awake() {
                return true;
            }
            env.sleep(RETRY);
            if self.is_awake() {
                return true;
            }
            if probe() {
                self.awake();
                return true;
            }
        }
        self.is_awake()
    }

    /// **After a request to the server got no answer**: join the wake under way, else start one
    /// for `trigger` (Request Timeout for a request, Startup for a sign-in's lookup), and wait.
    /// `true` when the server answered meanwhile, so the request is worth sending once more;
    /// `false` at once when no wake applies, so a server with Wake-on-LAN off fails as it did.
    pub fn recover(&self, env: &dyn Env, prefs: &Prefs, trigger: Trigger, probe: &mut dyn FnMut() -> bool) -> bool {
        if !self.waking(env.now()) && !self.wake(env, prefs, trigger) {
            return false;
        }
        self.wait(env, probe)
    }
}

// ---- the process's waker, over the real clock and the UDP socket

static WAKER: Waker = Waker::new();

thread_local! {
    static NO_WAIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The calling thread never waits for a waking server: the main thread, which boots the app and
/// then draws every frame (a frame-thread request the loop allows to block must not hold it for a
/// server's boot as well), called once, first thing at boot; and a worker the main thread joins,
/// first thing on that worker, or the join would hold the frame for the wait.
pub fn never_wait_on_this_thread() {
    NO_WAIT.with(|c| c.set(true));
}

/// The real clock, sleep and socket.
pub struct Real;

impl Env for Real {
    fn now(&self) -> Instant {
        Instant::now()
    }
    fn sleep(&self, d: Duration) {
        std::thread::sleep(d);
    }
    fn send(&self, mac: &Mac) -> bool {
        #[cfg(test)]
        if let Some(record) = TEST_SENDER.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
            return record(mac);
        }
        send_udp(mac)
    }
}

/// Launch: the packet before the first request to the kept server, when Wake-on-LAN on Startup is
/// on. `prefs` are the settings the boot just read.
pub fn at_startup(prefs: &Prefs) -> bool {
    let sent = WAKER.wake(&Real, prefs, Trigger::Startup);
    if sent {
        nj_base::eventlog::log("wol: magic packet sent at startup; waiting for the server while it wakes");
    }
    sent
}

/// The sign-in page looks a server up: the packet, when Wake-on-LAN on Server Discovery is on.
pub fn on_discovery() -> bool {
    let sent = WAKER.wake(&Real, &Prefs::current(), Trigger::Discovery);
    if sent {
        nj_base::eventlog::log("wol: magic packet sent as the sign-in page looks the server up");
    }
    sent
}

/// [`Waker::recover`] on the process's waker with the current settings. On a thread that never
/// waits ([`never_wait_on_this_thread`]) it only starts the wake and answers `false`.
pub fn recover(trigger: Trigger, mut probe: impl FnMut() -> bool) -> bool {
    if NO_WAIT.with(std::cell::Cell::get) {
        if !WAKER.waking(Instant::now()) {
            WAKER.wake(&Real, &Prefs::current(), trigger);
        }
        return false;
    }
    WAKER.recover(&Real, &Prefs::current(), trigger, &mut probe)
}

/// A wake is under way: the loading states say so. Cheap enough for a frame.
pub fn waking() -> bool {
    WAKER.waking(Instant::now())
}

/// The server answered something: a wake under way is over.
pub fn answered() {
    WAKER.awake();
}

/// The broadcast address, and the subnet's when that is refused.
fn send_udp(mac: &Mac) -> bool {
    let packet = mac.packet();
    let refused = match send_to(&packet, SocketAddrV4::new(Ipv4Addr::BROADCAST, PORT)) {
        Ok(()) => return true,
        Err(e) => e,
    };
    match subnet_broadcast().and_then(|to| send_to(&packet, SocketAddrV4::new(to, PORT)).map(|()| to)) {
        Ok(to) => {
            nj_base::eventlog::log(&format!(
                "wol: the broadcast address was refused ({refused}); the packet went to {to}, this network's broadcast address"
            ));
            true
        }
        Err(e) => {
            nj_base::eventlog::log(&format!("wol: no magic packet could be sent ({refused}; then {e})"));
            false
        }
    }
}

/// One packet from a fresh socket with `SO_BROADCAST` on.
fn send_to(packet: &[u8], to: SocketAddrV4) -> std::io::Result<()> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.set_broadcast(true)?;
    socket.send_to(packet, to)?;
    Ok(())
}

/// The television's own subnet's broadcast address: its address on the route out (`connect` on a
/// UDP socket sends nothing, it only picks the route, whose source address is the television's
/// own) under the netmask of the on-link route holding it, read from `/proc/net/route` rather than
/// `getifaddrs` (new FFI). `Err` where either is unknown (no IPv4 route; no such table, as on the
/// macOS simulator), so the packet never goes to a guessed host address.
fn subnet_broadcast() -> std::io::Result<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0))?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), PORT))?;
    let local = match socket.local_addr()?.ip() {
        IpAddr::V4(v4) if !v4.is_unspecified() && !v4.is_loopback() => v4,
        other => return Err(std::io::Error::other(format!("no IPv4 route ({other})"))),
    };
    let routes = std::fs::read_to_string("/proc/net/route")?;
    broadcast_in(&routes, local).ok_or_else(|| std::io::Error::other("no on-link route holds this address"))
}

/// `/proc/net/route`'s broadcast address for `local`: that of the narrowest on-link route (no
/// gateway, a netmask of /1 to /30) whose network holds it. The table prints each address as the
/// hex of its four bytes read as a native `u32`.
fn broadcast_in(routes: &str, local: Ipv4Addr) -> Option<Ipv4Addr> {
    let addr = |hex: &str| u32::from_str_radix(hex, 16).ok().map(|v| u32::from(Ipv4Addr::from(v.to_ne_bytes())));
    let local = u32::from(local);
    routes
        .lines()
        .skip(1)
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            let (dest, gateway, mask) = (addr(f.get(1)?)?, addr(f.get(2)?)?, addr(f.get(7)?)?);
            let bits = mask.count_ones();
            (gateway == 0 && (1..=30).contains(&bits) && local & mask == dest & mask).then_some((bits, Ipv4Addr::from(dest & mask | !mask)))
        })
        .max_by_key(|&(bits, _)| bits)
        .map(|(_, broadcast)| broadcast)
}

// ---- test seams
#[cfg(test)]
type Recorder = Box<dyn Fn(&Mac) -> bool + Send>;
#[cfg(test)]
static TEST_SENDER: Mutex<Option<Recorder>> = Mutex::new(None);

/// TEST ONLY: [`Real`] hands each packet to `record` instead of the network until the guard drops,
/// and the process's wake window starts closed.
#[cfg(test)]
pub(crate) fn record_packets_for_test(record: impl Fn(&Mac) -> bool + Send + 'static) -> RecordedPackets {
    *TEST_SENDER.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(record));
    *WAKER.window.lock().unwrap_or_else(|e| e.into_inner()) = None;
    RecordedPackets
}
#[cfg(test)]
pub(crate) struct RecordedPackets;
#[cfg(test)]
impl Drop for RecordedPackets {
    fn drop(&mut self) {
        *TEST_SENDER.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *WAKER.window.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// TEST and dev ONLY: open the process's wake window for `for_` without sending anything; a
/// request failing in it waits as many probes as fit `for_`'s pauses.
#[cfg(any(test, feature = "devtriggers"))]
pub(crate) fn hold_waking(now: Instant, for_: Duration) {
    let attempts = u32::try_from(for_.as_millis() / RETRY.as_millis()).unwrap_or(u32::MAX);
    *WAKER.window.lock().unwrap_or_else(|e| e.into_inner()) = Some(Window { until: now + for_, attempts, awake: false });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::net::SocketAddr;

    /// A clock that moves only when slept on, and a sender that records each packet.
    struct Fake {
        start: Instant,
        at: Cell<Duration>,
        sent: RefCell<Vec<[u8; 102]>>,
        refuse: bool,
    }

    impl Fake {
        fn new() -> Self {
            Self { start: Instant::now(), at: Cell::new(Duration::ZERO), sent: RefCell::new(Vec::new()), refuse: false }
        }
        fn elapsed(&self) -> Duration {
            self.at.get()
        }
    }

    impl Env for Fake {
        fn now(&self) -> Instant {
            self.start + self.at.get()
        }
        fn sleep(&self, d: Duration) {
            self.at.set(self.at.get() + d);
        }
        fn send(&self, mac: &Mac) -> bool {
            self.sent.borrow_mut().push(mac.packet());
            !self.refuse
        }
    }

    const MAC: Mac = Mac([0x00, 0x11, 0x22, 0xAA, 0xBB, 0xCC]);

    fn on(startup: bool, timeout: bool, discovery: bool, extended: bool) -> Prefs {
        Prefs { startup, timeout, discovery, extended, mac: Some(MAC) }
    }

    #[test]
    fn the_magic_packet_is_six_ff_then_the_mac_sixteen_times() {
        let p = MAC.packet();
        assert_eq!(p.len(), 102);
        assert_eq!(p[..6], [0xFF; 6]);
        for i in 0..16 {
            assert_eq!(p[6 + i * 6..12 + i * 6], MAC.0, "repetition {i}");
        }
    }

    #[test]
    fn a_mac_is_six_hex_pairs_with_one_separator_or_raw_hex() {
        for text in ["00:11:22:aa:bb:cc", "00-11-22-AA-BB-CC", " 001122aabbcc ", "00:11:22:AA:BB:CC"] {
            assert_eq!(Mac::parse(text), Some(MAC), "{text:?}");
        }
        for bad in ["", "00:11:22:aa:bb", "00:11:22:aa:bb:cc:dd", "00:11-22:aa:bb:cc", "0:11:22:aa:bb:cc", "00:11:22:aa:bb:cg",
            "001122aabbc", "00 11 22 aa bb cc", "001122aabbccdd", "+0:11:22:aa:bb:cc"] {
            assert_eq!(Mac::parse(bad), None, "{bad:?}");
        }
        assert_eq!(MAC.to_string(), "00:11:22:AA:BB:CC");
        assert_eq!(Mac::parse(&MAC.to_string()), Some(MAC));
    }

    /// Nothing leaves while every switch is off, or with no valid MAC, whatever asks.
    #[test]
    fn nothing_is_sent_while_off_or_without_a_mac() {
        let (w, env) = (Waker::new(), Fake::new());
        let mut probes = 0;
        for trigger in [Trigger::Startup, Trigger::SignIn, Trigger::Timeout, Trigger::Discovery] {
            assert!(!w.wake(&env, &on(false, false, false, true), trigger));
            assert!(!w.wake(&env, &Prefs { mac: None, ..on(true, true, true, false) }, trigger));
            assert!(!w.recover(&env, &Prefs::default(), trigger, &mut || { probes += 1; true }));
        }
        assert!(env.sent.borrow().is_empty() && probes == 0 && env.elapsed() == Duration::ZERO, "no packet, no probe, no wait");
        assert!(!w.waking(env.now()));
        assert_eq!(Prefs::of(&crate::catalog::session::UiPrefs::default()), Prefs::default(), "off and empty by default");
    }

    /// Each switch answers its own trigger only.
    #[test]
    fn each_switch_wakes_for_its_own_trigger() {
        let env = Fake::new();
        for (prefs, armed) in [(on(true, false, false, false), [true, true, false, false]),
            (on(false, true, false, false), [false, false, true, false]), (on(false, false, true, false), [false, false, false, true])] {
            for (trigger, want) in [Trigger::Startup, Trigger::SignIn, Trigger::Timeout, Trigger::Discovery].into_iter().zip(armed) {
                assert_eq!(Waker::new().wake(&env, &prefs, trigger), want, "{prefs:?} {trigger:?}");
            }
        }
    }

    /// Litefin's waits: a probe every 3 s, 6 of them after a startup packet (25 extended), 5 after
    /// a timed-out request (25 extended), none after discovery; the first probe that answers ends
    /// the wait and the request is sent again.
    #[test]
    fn the_waits_follow_litefins_counts_on_a_fake_clock() {
        for (trigger, extended, want) in [(Trigger::Startup, false, 6), (Trigger::Startup, true, 25), (Trigger::SignIn, false, 6),
            (Trigger::Timeout, false, 5), (Trigger::Timeout, true, 25)] {
            let (w, env) = (Waker::new(), Fake::new());
            let mut probes = 0;
            assert!(!w.recover(&env, &on(true, true, false, extended), trigger, &mut || { probes += 1; false }), "{trigger:?}");
            assert_eq!(probes, want, "{trigger:?} extended={extended}");
            assert_eq!(env.elapsed(), RETRY * want);
            assert_eq!(env.sent.borrow().len(), 1, "one packet");
            assert!(!w.waking(env.now()), "the window is over");
        }
        let (w, env) = (Waker::new(), Fake::new());
        let mut probes = 0;
        assert!(w.recover(&env, &on(false, true, false, false), Trigger::Timeout, &mut || { probes += 1; probes == 3 }));
        assert_eq!((probes, env.elapsed()), (3, RETRY * 3), "the third probe answers");
        assert!(!w.waking(env.now()));
        assert!(w.wake(&Fake::new(), &on(false, false, true, true), Trigger::Discovery));
        assert!(!w.waking(env.now()), "discovery opens no wait, even extended");
    }

    /// A startup packet opens the window: a request that fails in it waits without a second packet
    /// (even with the Request Timeout switch off), and once the server answers, waking is over.
    #[test]
    fn a_failing_request_joins_the_startup_wake() {
        let (w, env) = (Waker::new(), Fake::new());
        let prefs = on(true, false, false, false);
        assert!(w.wake(&env, &prefs, Trigger::Startup));
        assert!(w.waking(env.now()));
        env.sleep(Duration::from_secs(4)); // the first request's own timeout
        let mut probes = 0;
        assert!(w.recover(&env, &prefs, Trigger::Timeout, &mut || { probes += 1; probes == 2 }));
        assert_eq!(env.sent.borrow().len(), 1, "joined, not sent again");
        assert!(!w.waking(env.now()));
        // the server answered: a request failing after that, with only startup on, gives up at once
        env.sleep(Duration::from_secs(30));
        assert!(!w.recover(&env, &prefs, Trigger::Timeout, &mut || panic!("no probe")));
    }

    /// **A waiter makes its own probes, whatever they and the request before them cost.** Startup
    /// sends at boot; the first request fails 12 s later on its own connect timeout, joins, and
    /// still has its 6 probes, each on a 3 s timeout of its own, so a server up 20 s after the
    /// packet answers its second. Past the 18 s after the packet the wake is still under way
    /// while anyone waits, so a request failing then joins rather than giving up.
    #[test]
    fn each_waiter_makes_its_own_probes_whatever_they_cost() {
        let prefs = on(true, false, false, false);
        let costs = |env: &Fake| env.sleep(RETRY); // a probe that times out after 3 s
        let (w, env) = (Waker::new(), Fake::new());
        assert!(w.wake(&env, &prefs, Trigger::Startup));
        env.sleep(Duration::from_secs(12));
        let mut probes = 0;
        assert!(w.recover(&env, &prefs, Trigger::Timeout, &mut || {
            probes += 1;
            costs(&env);
            env.elapsed() >= Duration::from_secs(20)
        }));
        assert_eq!((probes, env.elapsed(), env.sent.borrow().len()), (2, Duration::from_secs(24), 1));

        let (w, env) = (Waker::new(), Fake::new());
        assert!(w.wake(&env, &prefs, Trigger::Startup));
        env.sleep(Duration::from_secs(12));
        let (mut probes, mut late) = (0, None);
        assert!(!w.recover(&env, &prefs, Trigger::Timeout, &mut || {
            probes += 1;
            costs(&env);
            if probes == 5 {
                late = Some((env.elapsed(), w.waking(env.now())));
            }
            false
        }));
        assert_eq!((probes, env.elapsed()), (6, Duration::from_secs(12) + (RETRY + RETRY) * 6), "6 probes of its own");
        assert_eq!(late, Some((Duration::from_secs(42), true)), "past the 18 s, waking while anyone waits");
        assert!(!w.waking(env.now()), "nobody waits and the 18 s are over");
        assert_eq!(env.sent.borrow().len(), 1);

        // a sign-in's lookup whose every pass takes 8 s still looks 6 times (25 extended)
        for (extended, want) in [(false, 6), (true, 25)] {
            let (w, env) = (Waker::new(), Fake::new());
            let mut passes = 0;
            assert!(!w.recover(&env, &on(true, false, false, extended), Trigger::SignIn, &mut || {
                passes += 1;
                env.sleep(Duration::from_secs(8));
                false
            }));
            assert_eq!((passes, env.elapsed()), (want, (RETRY + Duration::from_secs(8)) * want), "extended={extended}");
        }
    }

    /// Another waiter's answer ends this one's wait at its next step, without a probe of its own;
    /// a request failing after the answer starts a wake of its own.
    #[test]
    fn an_answer_ends_every_waiters_wait() {
        let (w, env) = (Waker::new(), Fake::new());
        assert!(w.wake(&env, &on(false, true, false, false), Trigger::Timeout));
        w.awake();
        assert!(w.wait(&env, &mut || panic!("no probe of its own")));
        assert!(!w.waking(env.now()));
        assert!(w.recover(&env, &on(false, true, false, false), Trigger::Timeout, &mut || true));
        assert_eq!(env.sent.borrow().len(), 2, "a later failure sends again");
    }

    /// A packet no socket would take opens no wait.
    #[test]
    fn a_refused_send_opens_no_wait() {
        let (w, mut env) = (Waker::new(), Fake::new());
        env.refuse = true;
        assert!(!w.recover(&env, &on(false, true, false, false), Trigger::Timeout, &mut || panic!("no probe")));
        assert!(!w.waking(env.now()) && env.elapsed() == Duration::ZERO);
    }

    /// The main thread never waits: a failure there with a wake under way answers at once, without
    /// a probe; the same call on a worker waits.
    #[test]
    fn the_main_thread_never_waits() {
        let _g = nj_base::testlock::serial();
        let _packets = record_packets_for_test(|_| true);
        hold_waking(Instant::now(), Duration::from_secs(60));
        std::thread::spawn(|| {
            never_wait_on_this_thread();
            let started = Instant::now();
            assert!(!recover(Trigger::Timeout, || panic!("no probe on the main thread")));
            assert!(started.elapsed() < Duration::from_secs(1));
        }).join().unwrap();
        assert!(waking(), "the wake goes on for the workers");
    }

    /// The fallback goes to the subnet's own broadcast address, whatever its width: a /16's is not
    /// a /24's `.255` (an ordinary host there), and an address no on-link route holds gets none.
    #[test]
    fn the_fallback_broadcast_is_the_subnets_own() {
        let ip = |s: &str| s.parse::<Ipv4Addr>().unwrap();
        let hex = |s: &str| format!("{:08X}", u32::from_ne_bytes(ip(s).octets()));
        let table = |rows: &[(&str, &str, &str)]| {
            let mut t = String::from("Iface\tDestination\tGateway\tFlags\tRefCnt\tUse\tMetric\tMask\tMTU\tWindow\tIRTT\n");
            for (dest, gw, mask) in rows {
                t += &format!("eth0\t{}\t{}\t0003\t0\t0\t0\t{}\t0\t0\t0\n", hex(dest), hex(gw), hex(mask));
            }
            t
        };
        let routes = table(&[("0.0.0.0", "10.0.0.1", "0.0.0.0"), ("10.0.0.0", "0.0.0.0", "255.255.0.0"),
            ("192.168.2.0", "0.0.0.0", "255.255.255.0"), ("10.0.9.9", "0.0.0.0", "255.255.255.255")]);
        assert_eq!(broadcast_in(&routes, ip("10.0.5.20")), Some(ip("10.0.255.255")), "a /16");
        assert_eq!(broadcast_in(&routes, ip("192.168.2.7")), Some(ip("192.168.2.255")), "a /24");
        assert_eq!(broadcast_in(&table(&[("192.168.0.0", "0.0.0.0", "255.255.254.0")]), ip("192.168.0.9")), Some(ip("192.168.1.255")), "a /23");
        let nested = table(&[("10.0.0.0", "0.0.0.0", "255.255.0.0"), ("10.0.5.0", "0.0.0.0", "255.255.255.0")]);
        assert_eq!(broadcast_in(&nested, ip("10.0.5.20")), Some(ip("10.0.5.255")), "the narrowest route holding it");
        assert_eq!(broadcast_in(&routes, ip("10.0.9.9")), Some(ip("10.0.255.255")), "a host route is not a network");
        assert_eq!(broadcast_in(&routes, ip("172.16.0.2")), None, "only the default route: nothing is guessed");
        assert_eq!(broadcast_in("", ip("10.0.5.20")), None);
    }

    /// The socket path delivers the 102 bytes, here to a loopback receiver rather than the network.
    #[test]
    fn the_socket_sends_the_packet_whole() {
        let rx = UdpSocket::bind("127.0.0.1:0").unwrap();
        rx.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        let SocketAddr::V4(at) = rx.local_addr().unwrap() else { unreachable!() };
        send_to(&MAC.packet(), at).unwrap();
        let mut buf = [0u8; 256];
        let (n, _) = rx.recv_from(&mut buf).unwrap();
        assert_eq!(buf[..n], MAC.packet());
    }
}

// ---- controls-debug slice
/// A colour button's Send Wake-on-LAN (Litefin's `sendWol`): one packet to the Server MAC Address
/// now, whichever switches are on, from a worker (the socket and the subnet lookup stay off the
/// frame), and the television's toast says how it went, as Litefin's does.
pub fn send_now() {
    let mac = Prefs::current().mac;
    let _ = nj_base::task::spawn_small("wol-send", move || {
        use nj_platform::i18n::msg;
        let message = match mac {
            None => msg::settings_controls_debug_wol_no_mac(),
            Some(mac) if Real.send(&mac) => {
                nj_base::eventlog::log("wol: magic packet sent from a colour button");
                msg::settings_controls_debug_wol_sent()
            }
            Some(_) => msg::settings_controls_debug_wol_failed(),
        };
        let _ = nj_platform::tv::toast::toast(message);
    });
}
// ---- end controls-debug slice
