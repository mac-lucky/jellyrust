//! display-misc slice: **the Jellyfin server's clock**, for Settings > Display > Time Source's
//! Jellyfin Server. As Litefin's `TimeManager.syncServerTime` does, it asks `GET /GetUTCTime`,
//! whose answer stamps when the server received the request and when it sent the reply, and keeps
//! the server's lead over the TV's clock NTP-style: the reply's send time plus half the round trip
//! the server did not spend, against the TV's clock when the reply landed. It is asked only while
//! that source is picked, on a worker, at sign-in and every 15 minutes (Litefin's
//! `SYNC_INTERVAL_MS`), so the clocks never wait on the network.
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Deserialize;

/// Litefin's `SYNC_INTERVAL_MS`.
const RESYNC: Duration = Duration::from_secs(15 * 60);
/// After a failed ask, the next one waits this long.
const RETRY: Duration = Duration::from_secs(60);

/// The server's lead over the TV's clock in milliseconds, once [`KNOWN`].
static OFFSET_MS: AtomicI64 = AtomicI64::new(0);
static KNOWN: AtomicBool = AtomicBool::new(false);
static ASKING: AtomicBool = AtomicBool::new(false);
/// When the next ask is due, and which server the offset belongs to.
static DUE: Mutex<Option<(Instant, String)>> = Mutex::new(None);

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct UtcTime {
    #[serde(default)]
    request_reception_time: String,
    #[serde(default)]
    response_transmission_time: String,
}

/// The server's lead over the TV's clock in whole seconds, once measured for the server signed in
/// to; `None` before (the clock then reads the TV's own, as Litefin's falls back to the browser's).
pub(crate) fn offset_s() -> Option<i64> {
    KNOWN.load(Ordering::Acquire).then(|| (OFFSET_MS.load(Ordering::Acquire) as f64 / 1000.0).round() as i64)
}

/// The lead NTP-style from the TV's clock when the request left (`t0_ms`) and the reply landed
/// (`t3_ms`), and the server's reception and transmission stamps: the reply's send time plus half
/// of the round trip the server did not spend handling it, minus the landing time.
pub(crate) fn lead_ms(t0_ms: i64, t3_ms: i64, reception_ms: i64, transmission_ms: i64) -> i64 {
    let delay = ((t3_ms - t0_ms) - (transmission_ms - reception_ms)).max(0) / 2;
    transmission_ms + delay - t3_ms
}

/// `2026-11-28T12:34:56.1234567Z` as Unix milliseconds; `None` for anything else.
fn iso_ms(s: &str) -> Option<i64> {
    let secs = super::convert::iso_to_unix(s);
    if secs == 0 {
        return None;
    }
    let frac = s.get(19..).and_then(|r| r.strip_prefix('.')).unwrap_or("");
    let digits: String = frac.chars().take_while(char::is_ascii_digit).chain("000".chars()).take(3).collect();
    Some(secs * 1000 + digits.parse::<i64>().unwrap_or(0))
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Ask the signed-in server for its clock when an ask is owed: the server source is picked, a
/// Jellyfin server is signed in, nothing is asking, and the last answer is older than [`RESYNC`]
/// (or was for another server, or failed [`RETRY`] ago). Called every frame the rail draws.
pub(crate) fn ensure_synced(server_source: bool) {
    if !server_source || ASKING.load(Ordering::Acquire) {
        return;
    }
    let Some(client) = crate::catalog::client_opt() else { return };
    let origin = client.origin().base().to_ascii_lowercase();
    {
        let due = DUE.lock().unwrap_or_else(|e| e.into_inner());
        if due.as_ref().is_some_and(|(at, of)| *of == origin && Instant::now() < *at) {
            return;
        }
    }
    if client.jf().is_none() || ASKING.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = nj_base::task::spawn_small("server time", move || {
        let lead = client.jf().and_then(|j| {
            let t0 = now_ms();
            let answer: UtcTime = j.get("/GetUTCTime")?;
            let t3 = now_ms();
            Some(lead_ms(t0, t3, iso_ms(&answer.request_reception_time)?, iso_ms(&answer.response_transmission_time)?))
        });
        record(&origin, lead);
        ASKING.store(false, Ordering::Release);
        nj_machine::idle::invalidate();
    });
    if !spawned {
        ASKING.store(false, Ordering::Release);
    }
}

/// Keep an answer for `origin` (a failure keeps the last one and retries sooner).
fn record(origin: &str, lead: Option<i64>) {
    let mut due = DUE.lock().unwrap_or_else(|e| e.into_inner());
    let same = due.as_ref().is_some_and(|(_, of)| of == origin);
    match lead {
        Some(ms) => {
            OFFSET_MS.store(ms, Ordering::Release);
            KNOWN.store(true, Ordering::Release);
            nj_base::eventlog::log(&format!("server time: lead {ms} ms"));
        }
        None if !same => KNOWN.store(false, Ordering::Release),
        None => {}
    }
    *due = Some((Instant::now() + if lead.is_some() { RESYNC } else { RETRY }, origin.to_owned()));
}

/// TEST ONLY: as if the server signed in to were `lead_ms` ahead (`None`: never measured).
#[cfg(test)]
pub(crate) fn set_for_test(lead_ms: Option<i64>) {
    OFFSET_MS.store(lead_ms.unwrap_or(0), Ordering::Release);
    KNOWN.store(lead_ms.is_some(), Ordering::Release);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Litefin's arithmetic: a 200 ms round trip of which the server spent 50 puts the reply 75 ms
    /// in flight, so a reply sent at 10:00:05.000 that lands at the TV's 10:00:00.100 is 4975 ms
    /// ahead; a server stamp that cannot be read is no answer.
    #[test]
    fn the_lead_is_the_send_time_plus_the_one_way_delay() {
        let t0 = iso_ms("2026-11-28T09:59:59.9000000Z").unwrap();
        let t3 = iso_ms("2026-11-28T10:00:00.1000000Z").unwrap();
        let rx = iso_ms("2026-11-28T10:00:04.950Z").unwrap();
        let tx = iso_ms("2026-11-28T10:00:05Z").unwrap();
        assert_eq!(t3 - t0, 200);
        assert_eq!(lead_ms(t0, t3, rx, tx), 4975);
        assert_eq!(lead_ms(t0, t3, tx, tx), 5000 + 100 - 100, "a server that took no time: half the round trip");
        assert_eq!(iso_ms("0001-01-01T00:00:00Z"), None);
        assert_eq!(iso_ms("noon"), None);
        let _g = nj_base::testlock::serial();
        set_for_test(Some(4975));
        assert_eq!(offset_s(), Some(5));
        set_for_test(None);
        assert_eq!(offset_s(), None);
    }
}
