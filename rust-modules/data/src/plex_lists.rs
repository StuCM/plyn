//! **Reflex: Plex's Discover lists, and which of their titles our servers hold.** Read once a day, on a
//! worker, while Home or Discover is up; kept on disk between, so that opening Home asks nobody anything.
//!
//! Plex is asked for the lists. Each server is then asked, by id, for its own cards of the first
//! [`LOOKED_UP`] titles of each list: at most [`MOST_TITLES`] in all, forty to a request, never a library.
//! The two Top 10 rows are TMDB's lists where the build has a key for it (`charts`), else Plex's own.
//! Home reads the outcome through [`rows`] and shows it when there is one; nothing waits for it.
use crate::pms::PmsMovie;
use crate::watchlist::{decode_hex, WatchlistAuth};
use plx_os::i18n::msg;
use plx_plex::plex::account::AccountClient;
use plx_plex::plex::reflex::{tmdb, PlexList, PlexLists, Sort, Trouble};
use plx_plex::plex::{Client, ClientKey, Metadata, ServerId};
use charts::{Charts, Ports};
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

mod charts;

pub const LOOKED_UP: usize = 20;
pub const MOST_TITLES: usize = 160;
const HOUR: i64 = 60 * 60;
const DAY: i64 = 24 * HOUR;
/// Lists older than this are not shown at all: a television left off for a month.
const STALE: i64 = 7 * DAY;
/// How long after a read that failed, or a server that did not answer.
const RETRY_MS: u32 = 10 * 60 * 1000;
/// Home's own reads go first.
const SETTLE_MS: u32 = 3000;

/// A film or a show by Plex's id for it: `kind` is the card's own (0 film, 1 show).
type Title = (i32, [u8; 12]);

/// What the ids of Home's Top 10 rows begin with.
pub const TOP: &str = "reflex.top.";

fn title(guid: &str) -> Option<Title> {
    let (kind, hex) = guid.strip_prefix("plex://")?.split_once('/')?;
    Some((match kind { "movie" => 0, "show" => 1, _ => return None }, decode_hex(hex)?))
}

/// A server to ask, on the client it holds now, and whether each of its libraries is a favourite.
#[derive(Clone)]
pub struct Server {
    pub machine: String,
    pub sid: ServerId,
    pub client: &'static Client,
    pub at: ClientKey,
    pub libraries: Vec<(i64, bool)>,
}

/// One server's cards for the lists' titles. A slot number is this run's alone, so on disk a server goes
/// by its machine id.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Held {
    machine: String,
    cards: Vec<PmsMovie>,
}

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Saved {
    who: String,
    at: i64,
    lists: PlexLists,
    held: Vec<Held>,
    #[serde(default)]
    charts: Charts,
}

/// How long lists stand: a day, unless a page did not come and Home has no list for it.
fn keeps(lists: &PlexLists) -> i64 {
    if lists.trouble.is_empty() || lists.lists.iter().any(|list| part(list).is_some()) { DAY } else { HOUR }
}

fn who(auth: &WatchlistAuth) -> String {
    format!("{}/{}", auth.user.uuid, auth.user.id)
}

enum Mail {
    Loaded(Option<Saved>),
    Read(Saved),
    Failed(Trouble),
}

type Mailbox = Arc<Mutex<Option<Mail>>>;

/// How often everything on this television has been deleted: work from before writes nothing.
static ERASED: AtomicU32 = AtomicU32::new(0);

pub fn forget() {
    ERASED.fetch_add(1, Relaxed);
}

enum Work {
    Load,
    /// `saved`: today's lists, when only some servers are still to be asked about them. `last`: the charts
    /// before, whose titles need no looking up again.
    Read { auth: WatchlistAuth, saved: Option<Saved>, last: Charts, servers: Vec<Server> },
}

/// One piece of work for a worker; it always answers.
pub struct Job {
    work: Work,
    file: PathBuf,
    mail: Mailbox,
    erased: u32,
}

impl Job {
    pub fn run(self) {
        let mail = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.answer())).unwrap_or(Mail::Failed(Trouble::Unreadable));
        *self.mail.lock().unwrap_or_else(|e| e.into_inner()) = Some(mail);
    }

    /// The worker never started.
    pub fn refuse(self) {
        *self.mail.lock().unwrap_or_else(|e| e.into_inner()) = Some(Mail::Failed(Trouble::Unreachable));
    }

    fn answer(&self) -> Mail {
        match &self.work {
            Work::Load => Mail::Loaded(std::fs::read(&self.file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok())),
            Work::Read { auth, saved, last, servers } => {
                let account = AccountClient::new(&auth.client_id, Some(&auth.credential));
                let ports = Ports { popular: &|kind| tmdb::has_key().then(|| tmdb::popular(kind)),
                    find: &|name| account.catalog_search(name, charts::HITS, &mut account.watchlist_transport()).ok() };
                let mail = ask(auth, saved.clone(), last, &ports, servers, || plx_plex::plex::reflex::read(&mut account.watchlist_transport()),
                    |server, guids| (ClientKey::of(server.client) == server.at).then(|| server.client.cards_of(guids)).flatten());
                if let Mail::Read(saved) = &mail { self.save(saved); }
                mail
            }
        }
    }

    fn save(&self, saved: &Saved) {
        if ERASED.load(Relaxed) != self.erased { return; }
        let wrote = serde_json::to_vec(saved).is_ok_and(|bytes| plx_base::paths::ensure_persistent_state_root().is_ok()
            && plx_plex::plex::session::write_atomic(&self.file, &bytes).is_ok());
        if !wrote { plx_base::eventlog::log("plex lists: could not be saved"); }
    }
}

fn unix() -> i64 {
    plx_base::clock::wall_now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs() as i64)
}

fn ask(auth: &WatchlistAuth, saved: Option<Saved>, last: &Charts, ports: &Ports<'_>, servers: &[Server], lists: impl FnOnce() -> PlexLists,
    cards: impl Fn(&Server, &[String]) -> Option<Vec<Metadata>>) -> Mail {
    let today = saved.is_some();
    let mut saved = match saved {
        Some(saved) => saved,
        None => {
            let lists = lists();
            if let (true, Some(why)) = (lists.lists.is_empty(), lists.trouble.first()) { return Mail::Failed(*why); }
            Saved { who: who(auth), at: unix(), lists, held: Vec::new(), charts: Charts::read(last, ports) }
        }
    };
    let wanted = wanted(&saved);
    for server in servers {
        let Some(found) = cards(server, &wanted) else { continue };
        saved.held.retain(|held| held.machine != server.machine);
        saved.held.push(Held { machine: server.machine.clone(), cards: asked_for(&wanted, &found, server) });
    }
    if !today { look_further(&mut saved, ports, servers, cards); }
    Mail::Read(saved)
}

/// A server's cards for the titles it was asked for, and no others.
fn asked_for(wanted: &[String], found: &[Metadata], server: &Server) -> Vec<PmsMovie> {
    let asked: Vec<Title> = wanted.iter().filter_map(|guid| title(guid)).collect();
    found.iter().filter_map(|m| crate::pms::shelf_card(m, server.sid))
        .filter(|m| m.guid.is_some_and(|guid| asked.contains(&(m.kind, guid)))).collect()
}

/// A chart whose first titles gave fewer than ten of ours: look up the rest of it, and ask for those.
fn look_further(saved: &mut Saved, ports: &Ports<'_>, servers: &[Server], cards: impl Fn(&Server, &[String]) -> Option<Vec<Metadata>>) {
    let short = |chart: &[charts::Entry]| ours(saved, servers, chart.iter().filter_map(|entry| entry.guid.as_ref())).len() < 10;
    let (shows, films) = (short(&saved.charts.shows), short(&saved.charts.films));
    let more = saved.charts.further(shows, films, ports);
    if more.is_empty() { return; }
    for server in servers {
        let Some(held) = saved.held.iter_mut().find(|held| held.machine == server.machine) else { continue };
        if let Some(found) = cards(server, &more) { held.cards.extend(asked_for(&more, &found, server)); }
    }
}

/// The titles to ask a server for, those of Home's rows first.
fn wanted(saved: &Saved) -> Vec<String> {
    let (home, others): (Vec<_>, Vec<_>) = saved.lists.lists.iter().partition(|list| part(list).is_some());
    let mut out: Vec<String> = Vec::new();
    for guid in saved.charts.guids() {
        if !out.contains(guid) { out.push(guid.clone()); }
    }
    for guid in home.into_iter().chain(others).flat_map(|list| list.titles.iter().take(LOOKED_UP)) {
        if out.len() < MOST_TITLES && !out.contains(guid) { out.push(guid.clone()); }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Top,
    Trending,
}

/// Which of Home's rows a list feeds, by what Plex calls it.
fn part(list: &PlexList) -> Option<Part> {
    let name = format!("{} {}", list.id, list.title).to_lowercase().replace(['.', '-', '_'], " ");
    if ["top 10", "top10", "top ten"].iter().any(|word| name.contains(word)) { Some(Part::Top) }
    else { name.contains("trending").then_some(Part::Trending) }
}

/// A row for Home, in the order Home shows them.
#[derive(Clone)]
pub struct ListRow {
    pub id: &'static str,
    pub title: String,
    pub items: Vec<Arc<PmsMovie>>,
}

/// One list as the read-out on Discover tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub title: String,
    pub sort: Sort,
    pub came: usize,
    /// How many of the titles were looked up, and how many of those we hold.
    pub looked_up: usize,
    pub held: usize,
    pub trouble: Option<Trouble>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Nothing has been answered yet.
    pub waiting: bool,
    pub trouble: Vec<Trouble>,
    pub lists: Vec<Told>,
    /// Servers that have not said what they hold.
    pub silent: usize,
}

thread_local!(static ROWS: RefCell<Rc<Vec<ListRow>>> = RefCell::default());
thread_local!(static REPORT: RefCell<Rc<Report>> = RefCell::default());

/// Home's rows from the lists: the UI thread's own, as the stores are.
pub fn rows() -> Rc<Vec<ListRow>> {
    ROWS.with_borrow(Rc::clone)
}

pub fn report() -> Rc<Report> {
    REPORT.with_borrow(Rc::clone)
}

#[cfg(any(test, feature = "test-support"))]
pub fn show_for_test(rows: Vec<ListRow>, report: Report) {
    ROWS.set(Rc::new(rows));
    REPORT.set(Rc::new(report));
}

/// Our copy of `wanted`: the first server's that holds it, from a library that is not hidden.
fn copy(saved: &Saved, servers: &[Server], wanted: Title) -> Option<Arc<PmsMovie>> {
    servers.iter().find_map(|server| {
        let held = saved.held.iter().find(|held| held.machine == server.machine)?;
        let shown = |sec: i64| server.libraries.iter().all(|(key, favourite)| *key != sec || *favourite);
        let card = held.cards.iter().find(|m| m.guid == Some(wanted.1) && m.kind == wanted.0 && shown(m.sec))?;
        Some(Arc::new(PmsMovie { sid: server.sid, ..card.clone() }))
    })
}

/// Our copies of `titles`, in their order, a title once.
fn ours<'a>(saved: &Saved, servers: &[Server], titles: impl Iterator<Item = &'a String>) -> Vec<Arc<PmsMovie>> {
    let mut seen = Vec::new();
    titles.filter_map(|guid| title(guid)).filter(|t| !seen.contains(t) && { seen.push(*t); true })
        .filter_map(|t| copy(saved, servers, t)).collect()
}

const SHOW: &str = "plex://show/";
const FILM: &str = "plex://movie/";

fn home_rows(saved: &Saved, servers: &[Server]) -> Vec<ListRow> {
    let of = |wanted: Part| saved.lists.lists.iter().filter(move |list| part(list) == Some(wanted));
    let mut rows = Vec::new();
    for (id, form, title, chart) in [("reflex.top.shows", SHOW, msg::reflex_home_top_shows(), &saved.charts.shows),
        ("reflex.top.films", FILM, msg::reflex_home_top_films(), &saved.charts.films)] {
        let (title, mut items) = if chart.is_empty() {
            // Plex's own title says of what, and of when, it is the top ten
            let Some(list) = of(Part::Top).find(|list| list.titles.iter().any(|guid| guid.starts_with(form))) else { continue };
            (list.title.clone(), ours(saved, servers, list.titles.iter().filter(|guid| guid.starts_with(form))))
        } else {
            (title.into(), ours(saved, servers, chart.iter().filter_map(|entry| entry.guid.as_ref())))
        };
        items.truncate(10);
        rows.push(ListRow { id, title, items });
    }
    for (id, form, title) in [("reflex.trending.shows", SHOW, msg::reflex_home_trending_shows()),
        ("reflex.trending.films", FILM, msg::reflex_home_trending())] {
        let titles = of(Part::Trending).flat_map(|list| list.titles.iter().take(LOOKED_UP)).filter(|guid| guid.starts_with(form));
        rows.push(ListRow { id, title: title.into(), items: ours(saved, servers, titles) });
    }
    rows.retain(|row| !row.items.is_empty() && !row.title.is_empty());
    rows
}

fn tell(saved: &Saved, servers: &[Server]) -> Report {
    let asked = wanted(saved);
    let lists = saved.lists.lists.iter().map(|list| {
        let looked: Vec<Title> = list.titles.iter().take(LOOKED_UP).filter(|guid| asked.contains(guid)).filter_map(|guid| title(guid)).collect();
        Told { title: if list.title.is_empty() { list.id.clone() } else { list.title.clone() }, sort: list.sort, came: list.came,
            looked_up: looked.len(), held: looked.iter().filter(|t| copy(saved, servers, **t).is_some()).count(), trouble: list.trouble }
    }).collect();
    let silent = servers.iter().filter(|server| !saved.held.iter().any(|held| held.machine == server.machine)).count();
    Report { waiting: false, trouble: saved.lists.trouble.clone(), lists, silent }
}

/// The lists we have and the one piece of work out for them.
#[derive(Default)]
pub struct Lists {
    loaded: bool,
    saved: Option<Saved>,
    failed: Option<Trouble>,
    who: Option<String>,
    out: bool,
    mail: Mailbox,
    since: Option<u32>,
    /// When the lists were last asked for, and each server.
    asked: Option<u32>,
    tried: Vec<(String, u32)>,
    /// What the rows were made from: a server that comes or goes, or a favourite that changes.
    shown: Vec<(String, ServerId, Vec<(i64, bool)>)>,
    erased: u32,
}

impl Lists {
    /// One frame. `open`: Home or Discover is up and has its own rows. Gives whether what is published
    /// moved, and what to run next.
    pub fn pump(&mut self, open: bool, now: u32, file: impl FnOnce() -> PathBuf, auth: impl FnOnce() -> Option<WatchlistAuth>,
        servers: impl FnOnce() -> Vec<Server>) -> (bool, Option<Job>) {
        let erased = ERASED.load(Relaxed);
        if erased != self.erased { *self = Self { erased, since: self.since, ..Self::default() }; }
        let mail = self.mail.lock().unwrap_or_else(|e| e.into_inner()).take();
        let mut moved = mail.is_some();
        match mail {
            Some(Mail::Loaded(saved)) => { self.loaded = true; self.saved = saved.filter(|s| (0..STALE).contains(&(unix() - s.at))); }
            Some(Mail::Read(saved)) => { self.saved = Some(saved); self.failed = None; }
            Some(Mail::Failed(why)) => { self.loaded = true; self.failed = Some(why); }
            None => {}
        }
        if moved { self.out = false; }
        if !open { self.since = None; }
        if !open && !moved { return (false, None); }
        let auth = auth();
        let is = auth.as_ref().map(who);
        if is != self.who {
            // the last profile's work answers a mailbox nobody reads; what is on disk may be this one's
            *self = Self { who: is, since: self.since, erased, ..Self::default() };
            moved = true;
        }
        self.saved.take_if(|saved| self.who.as_ref() != Some(&saved.who));
        let servers = servers();
        let shown: Vec<_> = servers.iter().map(|s| (s.machine.clone(), s.sid, s.libraries.clone())).collect();
        if shown != self.shown { self.shown = shown; moved = true; }
        if moved { self.publish(&servers); }
        (moved, self.next(open, now, file, auth, servers))
    }

    fn next(&mut self, open: bool, now: u32, file: impl FnOnce() -> PathBuf, auth: Option<WatchlistAuth>, servers: Vec<Server>) -> Option<Job> {
        if !open || self.out { return None; }
        let since = *self.since.get_or_insert(now);
        let auth = auth?;
        let long_ago = |at: u32| now.wrapping_sub(at) >= RETRY_MS;
        let work = if !self.loaded { Work::Load } else {
            if now.wrapping_sub(since) < SETTLE_MS || servers.is_empty() { return None; }
            let today = self.saved.as_ref().filter(|saved| (0..if saved.charts.missed { HOUR } else { keeps(&saved.lists) }).contains(&(unix() - saved.at))).cloned();
            let mut to_ask = servers;
            if let Some(saved) = &today {
                to_ask.retain(|s| !saved.held.iter().any(|held| held.machine == s.machine)
                    && self.tried.iter().all(|(machine, at)| *machine != s.machine || long_ago(*at)));
                if to_ask.is_empty() { return None; }
            } else {
                if self.asked.is_some_and(|at| !long_ago(at)) { return None; }
                self.asked = Some(now);
            }
            self.tried.retain(|(machine, _)| to_ask.iter().all(|s| s.machine != *machine));
            self.tried.extend(to_ask.iter().map(|s| (s.machine.clone(), now)));
            let last = self.saved.as_ref().map(|saved| saved.charts.clone()).unwrap_or_default();
            Work::Read { auth, saved: today, last, servers: to_ask }
        };
        self.out = true;
        Some(Job { work, file: file(), mail: Arc::clone(&self.mail), erased: self.erased })
    }

    fn publish(&self, servers: &[Server]) {
        let saved = self.saved.as_ref();
        let mut report = saved.map(|saved| tell(saved, servers)).unwrap_or(Report { waiting: true, ..Report::default() });
        let failed = if self.who.is_none() { Some(Trouble::SignedOut) } else { self.failed };
        if let Some(why) = failed { report.waiting = false; report.trouble = vec![why]; }
        ROWS.set(Rc::new(saved.map(|saved| home_rows(saved, servers)).unwrap_or_default()));
        REPORT.set(Rc::new(report));
    }
}

#[cfg(test)]
#[path = "plex_lists/tests.rs"]
mod tests;
