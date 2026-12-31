//! **Reflex: one grid of the favourite libraries of a kind**, across servers, each title once.
//!
//! Upstream's grid asks for page after page of one library. While libraries are shown together, that same
//! request is answered here by reading each of them in the order asked for, a page at a time and no further
//! than the grid has been scrolled, and always taking the title that comes first ([`walk`]). Nothing reads a
//! whole library, so the exact number of titles is known only at the end, and nobody is told one before.
//!
//! What it cannot put in one order (a random sort, a sort by newest episode) stays the one library's list.
use super::{fetch_listing_page, genre_entry, restorable, ListingPage, Resolved, Restore, SecKind};
use plx_plex::plex::{Client, ClientKey, Metadata, SectionQuery, ServerId};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

pub mod letters;
pub mod shelves;
mod walk;
use walk::{Order, Step, Walk};

/// Runs a read on a worker of the application's. False when it could not be started.
pub type Runner = fn(Box<dyn FnOnce() + Send>) -> bool;

/// One of the libraries shown together, on the client its server holds now.
#[derive(Clone)]
pub struct Library {
    pub sid: ServerId,
    pub section: i64,
    pub client: &'static Client,
    pub at: ClientKey,
    /// The server is known not to answer: not waited for.
    pub down: bool,
}

type Id = (ServerId, i64);

impl Library {
    pub fn id(&self) -> Id { (self.sid, self.section) }
}

fn slot(kind: SecKind) -> Option<usize> {
    match kind { SecKind::Movie => Some(0), SecKind::Show => Some(1), SecKind::Video => None }
}

/// What is in a library's grid now, as its last read left it.
struct Shown {
    id: Id,
    /// The libraries that were to be shown together when it was read.
    of: Vec<Id>,
    together: bool,
    /// A server fell behind or silent, so its titles stop part of the way down.
    short: bool,
    /// It was asked to be read again and has not been yet.
    owed: bool,
    /// The letter it starts at, and the letters beside it.
    from: Option<String>,
    rail: Option<Arc<letters::Rail>>,
}

#[derive(Default)]
struct State {
    runner: Option<Runner>,
    plans: [Vec<Library>; 2],
    /// The viewer asked for one library of that kind.
    single: [bool; 2],
    shown: Vec<Shown>,
    walks: Vec<Walk>,
    genres: Vec<(Id, Vec<(String, String)>)>,
    letters: Vec<((Id, letters::Filters), letters::Counts)>,
    from: Vec<letters::Start>,
    /// The grid just asked to start somewhere else: focus goes to its first title when that is there.
    seat: Option<Id>,
}

static STATE: Mutex<State> = Mutex::new(State {
    runner: None, plans: [Vec::new(), Vec::new()], single: [false; 2], shown: Vec::new(), walks: Vec::new(), genres: Vec::new(),
    letters: Vec::new(), from: Vec::new(), seat: None,
});

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(PoisonError::into_inner)
}

impl State {
    fn plan(&self, id: Id) -> Option<&Vec<Library>> {
        (0..2).filter(|&k| !self.single[k] && self.plans[k].len() > 1).map(|k| &self.plans[k])
            .find(|plan| plan.iter().any(|l| l.id() == id))
    }

    fn ids(&self, id: Id) -> Vec<Id> {
        self.plan(id).map(|plan| plan.iter().map(Library::id).collect()).unwrap_or_default()
    }

    fn together(&self, id: Id) -> bool {
        self.shown.iter().find(|s| s.id == id).map_or_else(|| self.plan(id).is_some(), |s| s.together)
    }

    /// The servers whose grids no longer show what they should. `idle`: no library page is open, so a list
    /// that stopped short may be read again too.
    fn stale(&mut self, idle: bool) -> Vec<ServerId> {
        let mut servers = Vec::new();
        for i in 0..self.shown.len() {
            let now = self.ids(self.shown[i].id);
            let from = self.from(self.shown[i].id).cloned();
            let shown = &mut self.shown[i];
            if shown.owed || !(shown.of != now || shown.from != from || idle && shown.short) { continue; }
            shown.owed = true;
            if !servers.contains(&shown.id.0) { servers.push(shown.id.0); }
        }
        servers
    }

    fn note(&mut self, id: Id, of: Vec<Id>, together: bool, short: bool) {
        self.shown.retain(|s| s.id != id);
        if !together { self.from.retain(|start| !start.is_of(id)); }
        self.shown.push(Shown { id, of, together, short, owed: false, from: self.from(id).cloned(), rail: None });
    }
}

/// The favourite libraries to show together, films then shows, as they are this frame. Returns the servers
/// whose listings have to be read again (`BrowseCmd::ListingsChanged`).
pub fn set(plans: [Vec<Library>; 2], idle: bool, runner: Runner) -> Vec<ServerId> {
    let mut state = state();
    state.runner = Some(runner);
    state.plans = plans;
    if idle { state.single = [false; 2]; state.from.clear(); }
    state.stale(idle)
}

/// Are there several libraries of `kind` to show together?
pub fn offered(kind: SecKind) -> bool {
    slot(kind).is_some_and(|k| state().plans[k].len() > 1)
}

/// The viewer picked one library of `kind`, or all of them.
pub fn pick(kind: SecKind, single: bool) {
    let mut state = state();
    state.from.clear();
    if let Some(k) = slot(kind) { state.single[k] = single; }
}

/// Is this library's grid the one of all of them?
pub fn together(sid: ServerId, section: i64) -> bool {
    state().together((sid, section))
}

/// Are this library's pages to be shown with the others'?
pub fn planned(sid: ServerId, section: i64) -> bool {
    state().plan((sid, section)).is_some()
}

/// Is this page of the grid to be read here? `primary`: it lists the library's own films or shows.
pub(super) fn takes(sid: ServerId, section: i64, primary: bool, sort: &str) -> bool {
    let mut state = state();
    if state.runner.is_none() { return false; }
    let id = (sid, section);
    let of = state.ids(id);
    let takes = primary && !of.is_empty() && Order::of(sort).is_some();
    if !takes { state.note(id, of, false, false); }
    takes
}

impl super::BrowseState {
    pub(super) fn reflex_together(&self) -> bool {
        self.section_sid(self.cur()).zip(self.sections.get(self.cur())).is_some_and(|(sid, s)| together(sid, s.key))
    }
}

impl super::view::ListingView<'_> {
    /// Is this the grid of several libraries together?
    pub fn reflex_together(self) -> bool {
        self.id().is_some_and(|id| together(id.sid, id.section))
    }
}

/// [`fetch_listing_page`] over every library shown with this one.
pub(super) fn read(client: &'static Client, sid: ServerId, query: &SectionQuery<'_>, restore: Option<&Restore>) -> ListingPage {
    let id = (sid, query.section_key);
    let (plan, runner) = {
        let state = state();
        (state.plan(id).cloned().unwrap_or_default(), state.runner)
    };
    let (Some(runner), false) = (runner, plan.is_empty()) else { return fetch_listing_page(client, sid, query, false, restore) };
    let reads = Reads { runner, patience: PATIENCE, page: ask_page, letters: letters::ask_letters };
    let mut libraries = plan.clone();
    // the library the page is of comes first: of two copies, its own is shown
    libraries.sort_by_key(|l| l.id() != id);
    let (menu, order, filters) = opening(&reads, &libraries[0], query, restore);
    let single = || {
        state().note(id, plan.iter().map(Library::id).collect(), false, false);
        fetch_listing_page(client, sid, query, false, restore)
    };
    if Order::of(&order).is_none() { return single(); }
    let start = query.start as usize;
    let (walk, from) = {
        let mut state = state();
        let from = state.start_of(id, &order, &filters);
        let at = state.walks.iter().position(|w| start > 0 && w.is_of(&libraries, &order, &filters, from.as_ref()));
        (at.map(|at| state.walks.remove(at)), from)
    };
    let mut walk = walk.unwrap_or_else(|| Walk::new(&libraries, &order, &filters).starting(from.clone()));
    let mut page = match walk.page(start, &reads, &libraries) {
        // a library was added to or taken from since: count its titles again
        Step::Moved => {
            letters::forget(&libraries);
            walk = Walk::new(&libraries, &order, &filters).starting(from).trusting();
            walk.page(start, &reads, &libraries)
        }
        step => step,
    };
    if let Step::Moved = page { page = Step::Failed; }
    let short = walk.short();
    if let (Step::Page(..), 0) = (&page, start) { letters::follow(&reads, &walk, &libraries); }
    {
        let mut state = state();
        let rail = walk.rail(&state).map(Arc::new);
        state.walks.retain(|w| !w.same_libraries(&libraries));
        state.walks.push(walk);
        if state.walks.len() > 2 { state.walks.remove(0); }
        if let Step::Page(..) = page {
            state.note(id, plan.iter().map(Library::id).collect(), true, short);
            if let Some(shown) = state.shown.last_mut() { shown.rail = rail; }
        }
    }
    match page {
        Step::Page(items, total) => ListingPage { items, total: total as i64, ..menu },
        Step::Failed | Step::Moved => ListingPage::failed(),
    }
}

/// The first page brings the sort menu and the choices remembered for the library, as upstream reads them,
/// without a title: then the order and the filters are known, and the titles are read from every library.
fn opening(reads: &Reads, lead: &Library, query: &SectionQuery<'_>, restore: Option<&Restore>) -> (ListingPage, String, Vec<(String, String)>) {
    let (mut order, mut filters) = (query.sort.to_owned(), query.filters.to_vec());
    let unsettled = || ListingPage { resolved: Resolved { sort: false, genre: false }, ..ListingPage::failed() };
    if !query.include_meta { return (ListingPage { resolved: Resolved::default(), ..ListingPage::failed() }, order, filters); }
    if lead.down { return (unsettled(), order, filters); }
    let (lib, sort, terms, kept) = (lead.clone(), order.clone(), filters.clone(), restore.cloned());
    let asked: Vec<Asked<ListingPage>> = vec![Box::new(move || {
        let head = SectionQuery { section_key: lib.section, sort: &sort, filters: &terms, start: 0, size: 0, include_meta: true };
        Some(fetch_listing_page(lib.client, lib.sid, &head, false, kept.as_ref())).filter(|page| page.total >= 0)
    })];
    let Some(menu) = reads.together(asked, true).pop().flatten() else { return (unsettled(), order, filters) };
    if let (Some((key, desc)), Some(sorts), Some(restore)) = (&menu.restored, &menu.sorts, restore) {
        if let Some(entry) = restorable(sorts, key, restore.kind, true) { order = entry.query(*desc); }
    }
    if let Some(genre) = &menu.genre { filters.push(("genre".into(), genre.id.clone())); }
    (menu, order, filters)
}

/// How long a slow server is waited for once another has titles to show.
const PATIENCE: std::time::Duration = std::time::Duration::from_millis(2500);

type Asked<T> = Box<dyn FnOnce() -> Option<T> + Send>;
/// Rows from a place in a library's list, and how many it has in all.
type Rows = (Vec<Metadata>, usize);

struct Ask {
    library: Library,
    order: String,
    filters: Vec<(String, String)>,
    start: usize,
    size: usize,
}

struct Reads {
    runner: Runner,
    patience: std::time::Duration,
    page: fn(&Ask) -> Option<Rows>,
    letters: fn(&Library, &letters::Filters) -> Option<letters::Counts>,
}

fn ask_page(ask: &Ask) -> Option<Rows> {
    let found = ask.library.client.section_items_query(&SectionQuery {
        section_key: ask.library.section, sort: &ask.order, filters: &ask.filters,
        start: ask.start as i64, size: ask.size as i64, include_meta: false,
    })?;
    let total = usize::try_from(found.total_size).unwrap_or(0).max(ask.start + found.metadata.len());
    Some((found.metadata, total))
}

impl Reads {
    /// Every read at once, answers in their order. Once there is something to show (`ready`, or the first
    /// answer) the rest have [`Self::patience`] left; until then they are waited for.
    fn together<T: Send + 'static>(&self, asked: Vec<Asked<T>>, mut ready: bool) -> Vec<Option<T>> {
        let mut out: Vec<Option<T>> = asked.iter().map(|_| None).collect();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut left = 0;
        for (i, ask) in asked.into_iter().enumerate() {
            let tx = tx.clone();
            left += usize::from((self.runner)(Box::new(move || {
                let answer = std::panic::catch_unwind(std::panic::AssertUnwindSafe(ask)).unwrap_or(None);
                let _ = tx.send((i, answer));
            })));
        }
        drop(tx);
        while left > 0 {
            let answer = if ready { rx.recv_timeout(self.patience).ok() } else { rx.recv().ok() };
            let Some((i, answer)) = answer else { break };
            left -= 1;
            ready |= answer.is_some();
            out[i] = answer;
        }
        out
    }

    /// `filters` in each library's own terms: a genre's number is its server's own. `None` for a library
    /// that has no such genre, an error for one that did not say.
    fn filters(&self, libraries: &[Library], filters: &[(String, String)]) -> Vec<Result<Option<Vec<(String, String)>>, ()>> {
        let Some(genre) = filters.iter().position(|(k, _)| k == "genre") else {
            return libraries.iter().map(|_| Ok(Some(filters.to_vec()))).collect();
        };
        let mut lists: Vec<Option<Vec<(String, String)>>> = {
            let state = state();
            libraries.iter().map(|l| state.genres.iter().find(|(id, _)| *id == l.id()).map(|(_, list)| list.clone())).collect()
        };
        let missing: Vec<usize> = (0..libraries.len()).filter(|&i| lists[i].is_none() && !libraries[i].down).collect();
        let asked = missing.iter().map(|&i| {
            let library = libraries[i].clone();
            let kind: Vec<_> = filters.iter().filter(|(k, _)| k == "type").cloned().collect();
            Box::new(move || {
                let found = library.client.section_directory(library.section, "genre", &kind)?;
                Some(found.directory.iter().filter_map(genre_entry).map(|g| (g.id, g.title)).collect::<Vec<_>>())
            }) as Asked<Vec<(String, String)>>
        }).collect();
        for (i, list) in missing.into_iter().zip(self.together(asked, false)) {
            if let Some(list) = &list { state().genres.push((libraries[i].id(), list.clone())); }
            lists[i] = list;
        }
        let wanted = &filters[genre].1;
        let name = lists[0].as_ref().and_then(|list| list.iter().find(|(id, _)| id == wanted)).map(|(_, name)| name.to_lowercase());
        lists.iter().enumerate().map(|(i, list)| {
            if i == 0 { return Ok(Some(filters.to_vec())); }
            let (Some(name), Some(list)) = (&name, list) else { return Err(()) };
            Ok(list.iter().find(|(_, title)| title.to_lowercase() == *name).map(|(id, _)| {
                let mut own = filters.to_vec();
                own[genre].1.clone_from(id);
                own
            }))
        }).collect()
    }
}

#[cfg(test)]
#[path = "reflex/tests.rs"]
mod tests;
