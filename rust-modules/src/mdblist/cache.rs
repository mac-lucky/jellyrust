//! **The ratings this session has asked MDBList for**: one entry per title, in memory only, at
//! most [`CAPACITY`] of them (the least recently read goes first), so opening a page twice asks
//! once. A failure is held for [`RETRY`] before that title is asked again, and a refused key or a
//! spent request limit holds every new ask for [`BLOCK`], so a broken key does not hammer the API.
//! A title is asked for only by a page that shows its ratings ([`lookup`]), never ahead of one:
//! MDBList's free tier allows 1,000 requests a day.
//!
//! A page names a Jellyfin item ([`Subject`]); the worker reads that item's type and
//! `ProviderIds` from its server (`jf::Jf::provider_ids`, climbing from an episode or a season to
//! its series) and asks MDBList by IMDb's id, else TMDB's (`client::choose`). A new key, MDBList
//! switched off and Delete all local data forget every entry.
use super::client::{Client, Connection, MdbError, MediaKind, Provider};
use super::models::Mark;
use crate::catalog::ServerId;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Entries kept; past it the least recently read one goes.
pub(crate) const CAPACITY: usize = 256;
/// How long a failed title waits before it is asked again.
pub(crate) const RETRY: Duration = Duration::from_secs(120);
/// How long a refused key or a spent limit holds every new ask.
pub(crate) const BLOCK: Duration = Duration::from_secs(15 * 60);

/// What a page asks about: a Jellyfin item on a server. A movie or a series asks as itself, an
/// episode or a season as its series.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Subject {
    pub sid: ServerId,
    pub rk: String,
}

/// Where a title's ratings stand.
#[derive(Clone, Debug, PartialEq)]
pub enum Lookup {
    /// MDBList is off or has no key: nothing was asked.
    Off,
    /// Asked; the answer has not landed.
    Pending,
    /// The answer: empty when MDBList has no rating for the title, or does not know it.
    Ready(Arc<[Mark]>),
    /// The last ask failed; the title is asked again after a back-off.
    Failed,
}

impl Lookup {
    pub fn marks(&self) -> &[Mark] {
        match self {
            Lookup::Ready(marks) => marks,
            _ => &[],
        }
    }
}

enum State {
    Pending,
    Ready(Arc<[Mark]>),
    Failed(Instant),
}

struct Entry {
    subject: Subject,
    state: State,
    used: u64,
}

/// The entries and the global hold, for the connection of one generation.
pub(crate) struct Cache {
    generation: u64,
    clock: u64,
    entries: Vec<Entry>,
    blocked_until: Option<Instant>,
}

impl Cache {
    pub(crate) const fn new() -> Self {
        Self { generation: 0, clock: 0, entries: Vec::new(), blocked_until: None }
    }

    /// Entries asked under another key are about another account's view: forget them.
    fn sync(&mut self, generation: u64) {
        if self.generation != generation {
            self.entries.clear();
            self.blocked_until = None;
            self.generation = generation;
        }
    }

    fn touch(&mut self, subject: &Subject) -> Option<&mut Entry> {
        self.clock += 1;
        let clock = self.clock;
        let entry = self.entries.iter_mut().find(|e| e.subject == *subject)?;
        entry.used = clock;
        Some(entry)
    }

    /// **A page's ask** at `now`: the standing answer, or `None` when the caller must fetch (the
    /// entry is then pending, so a second ask before the answer lands does not fetch again).
    pub(crate) fn begin(&mut self, subject: &Subject, generation: u64, now: Instant) -> Option<Lookup> {
        self.sync(generation);
        let blocked = self.blocked_until.is_some_and(|until| now < until);
        match self.touch(subject).map(|e| &e.state) {
            Some(State::Pending) => return Some(Lookup::Pending),
            Some(State::Ready(marks)) => return Some(Lookup::Ready(marks.clone())),
            Some(State::Failed(until)) if now < *until => return Some(Lookup::Failed),
            _ if blocked => return Some(Lookup::Failed),
            _ => {}
        }
        let clock = self.clock;
        match self.entries.iter_mut().find(|e| e.subject == *subject) {
            Some(e) => e.state = State::Pending,
            None => {
                if self.entries.len() >= CAPACITY {
                    // the least recently read, an answered one before one still in flight
                    if let Some(i) = self.entries.iter().enumerate()
                        .min_by_key(|(_, e)| (matches!(e.state, State::Pending), e.used)).map(|(i, _)| i) {
                        self.entries.swap_remove(i);
                    }
                }
                self.entries.push(Entry { subject: subject.clone(), state: State::Pending, used: clock });
            }
        }
        None
    }

    /// The answer to an ask made under `generation`, unless the key changed since. Not found is an
    /// answer (no ratings) for the session; a refused key or a spent limit also holds every ask.
    pub(crate) fn land(&mut self, subject: &Subject, generation: u64, outcome: Result<Vec<Mark>, MdbError>, now: Instant) {
        if self.generation != generation {
            return;
        }
        let state = match outcome {
            Ok(marks) => State::Ready(marks.into()),
            Err(MdbError::NotFound) => State::Ready(Arc::from([])),
            Err(e) => {
                if matches!(e, MdbError::BadKey | MdbError::RateLimited) {
                    self.blocked_until = Some(now + BLOCK);
                }
                State::Failed(now + RETRY)
            }
        };
        if let Some(e) = self.entries.iter_mut().find(|e| e.subject == *subject) {
            e.state = state;
        }
    }

    /// The standing answer, asking nothing.
    pub(crate) fn peek(&mut self, subject: &Subject, generation: u64) -> Option<Arc<[Mark]>> {
        self.sync(generation);
        match &self.touch(subject)?.state {
            State::Ready(marks) => Some(marks.clone()),
            _ => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }
}

static CACHE: Mutex<Cache> = Mutex::new(Cache::new());

fn cache() -> std::sync::MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(|e| e.into_inner())
}

/// **The ratings for `subject`, asking MDBList when nobody has yet.** Non-blocking: an ask runs on
/// a worker and wakes the frame when it lands. Off or without a key, nothing is asked.
pub fn lookup(subject: &Subject) -> Lookup {
    // A controlled or replayed boot never loads the connection (`app::boot`), so it asks nothing.
    let Ok(conn) = super::store::connection() else { return Lookup::Off };
    if let Some(standing) = cache().begin(subject, conn.generation, Instant::now()) {
        return standing;
    }
    let s = subject.clone();
    let spawned = nj_base::task::spawn_small("mdblist", move || {
        let outcome = fetch(&conn, &s);
        if let Err(e) = outcome {
            nj_base::eventlog::log(&format!("mdblist: lookup failed: {}", e.code()));
        }
        cache().land(&s, conn.generation, outcome, Instant::now());
        nj_machine::idle::invalidate();
    });
    if !spawned {
        cache().land(subject, super::store::generation(), Err(MdbError::Unreachable), Instant::now());
        return Lookup::Failed;
    }
    Lookup::Pending
}

/// The ratings already answered for `subject`, asking nothing (a draw reads this).
pub fn marks(subject: &Subject) -> Option<Arc<[Mark]>> {
    super::store::connection().ok()?;
    cache().peek(subject, super::store::generation())
}

/// Forget every entry (Delete all local data).
pub fn clear() {
    let mut c = cache();
    c.entries.clear();
    c.blocked_until = None;
}

/// A connection check that MDBList answered lifts the hold a refused key or a spent limit set.
pub fn unblock() {
    cache().blocked_until = None;
}

/// A page test's stand-in for the worker: `subject` asked and in flight (`None`) or answered.
#[cfg(test)]
pub(crate) fn seed_for_test(subject: &Subject, answer: Option<Vec<Mark>>) {
    let (generation, now) = (super::store::generation(), Instant::now());
    let mut c = cache();
    let _ = c.begin(subject, generation, now);
    if let Some(marks) = answer {
        c.land(subject, generation, Ok(marks), now);
    }
}

/// The worker's half: the item's ids from its Jellyfin server, then MDBList.
fn fetch(conn: &Connection, subject: &Subject) -> Result<Vec<Mark>, MdbError> {
    let jf = crate::catalog::client_for(subject.sid).and_then(|c| c.jf()).ok_or(MdbError::Unreachable)?;
    let Some((kind, provider, id)) = ask_by(&subject.rk, |rk| jf.provider_ids(rk))? else { return Ok(Vec::new()) };
    Client::new(conn).ratings(kind, provider, &id)
}

/// The id MDBList is asked by for item `rk`, its ids read by `read` (one Jellyfin item read): an
/// episode or a season climbs to its series. `None` when MDBList cannot be asked about it (a kind
/// it does not rate, or neither id); an unread item is a failure, which backs off, while an
/// episode without a series is not found, an answer for the session.
fn ask_by(rk: &str, read: impl Fn(&str) -> Option<crate::jf::ItemIds>) -> Result<Option<(MediaKind, Provider, String)>, MdbError> {
    let mut item = read(rk).ok_or(MdbError::Unreachable)?;
    if matches!(item.kind.as_str(), "Episode" | "Season") {
        let series = item.series_rk.clone().ok_or(MdbError::NotFound)?;
        item = read(&series).ok_or(MdbError::Unreachable)?;
    }
    Ok(super::client::choose(&item.kind, &item.ids))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mdblist::Score;

    fn subject(rk: &str) -> Subject {
        Subject { sid: ServerId::from_raw(1), rk: rk.into() }
    }

    fn imdb(n: i64) -> Vec<Mark> {
        vec![Mark { source: "imdb".into(), score: Score::Tenths(n) }]
    }

    /// The first ask fetches, a second before the answer does not, and the answer is then read
    /// from memory: a page opened twice asks once.
    #[test]
    fn a_title_is_asked_once_and_then_read_from_memory() {
        let (mut c, now) = (Cache::new(), Instant::now());
        assert_eq!(c.begin(&subject("105"), 1, now), None, "the first ask fetches");
        assert_eq!(c.begin(&subject("105"), 1, now), Some(Lookup::Pending), "in flight: no second fetch");
        assert_eq!(c.peek(&subject("105"), 1), None);
        c.land(&subject("105"), 1, Ok(imdb(71)), now);
        assert_eq!(c.begin(&subject("105"), 1, now).unwrap().marks(), imdb(71).as_slice());
        assert_eq!(c.peek(&subject("105"), 1).as_deref(), Some(imdb(71).as_slice()));
        assert_eq!(c.len(), 1);
    }

    /// Never more than [`CAPACITY`] entries: the one read longest ago goes, and a title read
    /// recently stays.
    #[test]
    fn the_least_recently_read_entry_is_evicted_at_capacity() {
        let (mut c, now) = (Cache::new(), Instant::now());
        for n in 0..CAPACITY {
            assert!(c.begin(&subject(&n.to_string()), 1, now).is_none());
            c.land(&subject(&n.to_string()), 1, Ok(imdb(n as i64)), now);
        }
        assert!(c.begin(&subject("0"), 1, now).is_some(), "read again: now the newest");
        assert!(c.begin(&subject("new"), 1, now).is_none());
        assert_eq!(c.len(), CAPACITY);
        assert!(c.peek(&subject("0"), 1).is_some(), "kept");
        assert!(c.peek(&subject("1"), 1).is_none(), "the oldest read went");
        assert!(c.begin(&subject("1"), 1, now).is_none(), "and is asked again");
        assert_eq!(c.len(), CAPACITY);
    }

    /// A failure waits [`RETRY`] before its title is asked again; a refused key or a spent limit
    /// holds every new ask for [`BLOCK`]; a title MDBList does not know is an empty answer.
    #[test]
    fn a_failure_backs_off_and_a_refused_key_holds_every_ask() {
        let (mut c, now) = (Cache::new(), Instant::now());
        assert!(c.begin(&subject("a"), 1, now).is_none());
        c.land(&subject("a"), 1, Err(MdbError::Unreachable), now);
        assert_eq!(c.begin(&subject("a"), 1, now + RETRY / 2), Some(Lookup::Failed), "still backing off");
        assert!(c.begin(&subject("b"), 1, now).is_none(), "another title is still asked");
        assert!(c.begin(&subject("a"), 1, now + RETRY).is_none(), "asked again after the back-off");
        c.land(&subject("b"), 1, Err(MdbError::BadKey), now);
        assert_eq!(c.begin(&subject("c"), 1, now + RETRY), Some(Lookup::Failed), "a refused key holds new asks");
        assert!(c.begin(&subject("c"), 1, now + BLOCK).is_none(), "until the hold ends");
        c.land(&subject("c"), 1, Err(MdbError::NotFound), now + BLOCK);
        assert_eq!(c.begin(&subject("c"), 1, now + BLOCK), Some(Lookup::Ready(Arc::from([]))), "not found is an answer");
        c.land(&subject("a"), 1, Err(MdbError::RateLimited), now + BLOCK);
        assert_eq!(c.begin(&subject("d"), 1, now + BLOCK), Some(Lookup::Failed), "a spent limit holds new asks");
    }

    /// A new key forgets every entry and the hold, and an answer asked under the old key is dropped.
    #[test]
    fn a_new_key_forgets_and_a_late_answer_is_dropped() {
        let (mut c, now) = (Cache::new(), Instant::now());
        assert!(c.begin(&subject("a"), 1, now).is_none());
        c.land(&subject("a"), 1, Err(MdbError::BadKey), now);
        assert!(c.begin(&subject("a"), 2, now).is_none(), "a new key asks again at once");
        c.land(&subject("a"), 1, Ok(imdb(10)), now);
        assert_eq!(c.peek(&subject("a"), 2), None, "the old key's answer is dropped");
        c.land(&subject("a"), 2, Ok(imdb(20)), now);
        assert_eq!(c.peek(&subject("a"), 2).as_deref(), Some(imdb(20).as_slice()));
    }

    /// Off or without a key, a page's ask dials nothing and reads nothing.
    #[test]
    fn off_or_unset_asks_nothing() {
        use crate::mdblist::store::{self, Stored};
        let _g = nj_base::testlock::serial();
        for s in [Stored::default(), Stored { enabled: true, ..Default::default() },
            Stored { api_key: "sample-mdblist-key".into(), ..Default::default() }] {
            store::set(s);
            let before = cache().len();
            assert_eq!(lookup(&subject("105")), Lookup::Off);
            assert_eq!(marks(&subject("105")), None);
            assert_eq!(cache().len(), before, "no entry, so no worker was started");
        }
        store::set(Stored::default());
    }

    /// The worker asks by the item's own ids for a movie or a series and by its series' for an
    /// episode or a season; an unread item fails (and backs off), an episode without a series is
    /// not found, and a kind MDBList does not rate asks nothing.
    #[test]
    fn the_worker_asks_by_the_title_or_by_an_episodes_series() {
        let item = |kind: &str, ids: &[(&str, &str)], series: Option<&str>| crate::jf::ItemIds {
            kind: kind.into(),
            ids: ids.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect(),
            series_rk: series.map(str::to_owned),
        };
        let library = std::collections::HashMap::from([
            ("105", item("Movie", &[("Imdb", "tt1"), ("Tmdb", "9")], None)),
            ("201", item("Series", &[("Tmdb", "77")], None)),
            ("202", item("Episode", &[("Imdb", "tt-episode")], Some("201"))),
            ("203", item("Season", &[], Some("201"))),
            ("204", item("Episode", &[("Imdb", "tt-episode")], None)),
            ("205", item("Episode", &[], Some("gone"))),
            ("300", item("BoxSet", &[("Tmdb", "5")], None)),
        ]);
        let reads = std::cell::RefCell::new(Vec::new());
        let ask = |rk: &str| {
            reads.borrow_mut().clear();
            ask_by(rk, |rk| {
                reads.borrow_mut().push(rk.to_owned());
                library.get(rk).cloned()
            })
        };
        assert_eq!(ask("105"), Ok(Some((MediaKind::Movie, Provider::Imdb, "tt1".into()))), "IMDb first");
        assert_eq!(ask("201"), Ok(Some((MediaKind::Show, Provider::Tmdb, "77".into()))), "else TMDB");
        assert_eq!(ask("202"), Ok(Some((MediaKind::Show, Provider::Tmdb, "77".into()))), "an episode as its series");
        assert_eq!(*reads.borrow(), ["202", "201"], "the episode, then its series");
        assert_eq!(ask("203"), Ok(Some((MediaKind::Show, Provider::Tmdb, "77".into()))), "a season as its series");
        assert_eq!(ask("204"), Err(MdbError::NotFound), "an episode without a series is not found");
        assert_eq!(ask("205"), Err(MdbError::Unreachable), "its series unread: a failure");
        assert_eq!(ask("999"), Err(MdbError::Unreachable), "the item unread: a failure");
        assert_eq!(ask("300"), Ok(None), "a kind MDBList does not rate asks nothing");
    }
}
