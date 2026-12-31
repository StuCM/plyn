//! **Reflex: what the Kids page shows.** Films and shows of every favourite library that carry an age
//! rating a child may watch, asked of each server by that rating: a few short lists, read when the
//! page is opened and kept half an hour, never a whole library.
//!
//! The page itself is upstream's Recommended page (`screens::library::kids`) reading these rows in
//! place of a library's own, so they are published as that page's own type.
pub mod lock;
pub mod names;

use crate::browse::section_hubs::{HubsId, HubsSnapshot, Shelf};
use crate::pms::{HubsView, PmsMovie, MAX_SHELF_ITEMS};
use crate::stores::browse::{DirectoryView, SecKind};
use plx_plex::plex::{Client, ClientKey, SectionQuery, ServerId};
use std::cell::Cell;
use std::sync::{Arc, Mutex};

/// The ratings the page shows: UK certificates up to PG, and the US ones a server writes instead.
/// A title with no rating, or any other, is not shown.
const RATINGS: [&str; 13] = ["U", "Uc", "PG", "G", "TV-Y", "TV-Y7", "TV-Y7-FV", "TV-G",
    "gb/U", "gb/Uc", "gb/PG", "gb/0+", "gb/6+"];

/// The Collections tab's rows, by the genre a server files them under.
const GENRES: [&str; 6] = ["Animation", "Family", "Adventure", "Comedy", "Fantasy", "Musical"];

/// How long a tab's rows stand before opening the page reads them again.
const KEEP_MS: u32 = 30 * 60 * 1000;
/// How long after a read that no server answered.
const RETRY_MS: u32 = 15 * 1000;

pub fn allowed(m: &PmsMovie) -> bool {
    RATINGS.contains(&m.rating.as_str())
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Watch,
    Collections,
}

thread_local!(static ASKING: Cell<Option<Tab>> = const { Cell::new(None) });

/// While this lives, a page that asks the host for a library's rows is the Kids page, on this tab.
/// The UI thread's own, held for one call into the page.
pub struct Asking(Option<Tab>);

impl Asking {
    pub fn on(tab: Tab) -> Self {
        Self(ASKING.replace(Some(tab)))
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        ASKING.set(self.0);
    }
}

pub fn asking() -> Option<Tab> {
    ASKING.get()
}

/// One library to ask, on the client its server holds now.
#[derive(Clone)]
pub struct Library {
    pub sid: ServerId,
    pub key: i64,
    pub show: bool,
    pub client: &'static Client,
    /// The client as it was when asked for: a profile switch changes its credential in place.
    pub at: ClientKey,
}

/// The favourite film and show libraries.
pub fn libraries(directory: DirectoryView<'_>, client: impl Fn(ServerId) -> Option<&'static Client>) -> Vec<Library> {
    directory.sections().iter().filter(|s| s.row.pinned && matches!(s.kind, SecKind::Movie | SecKind::Show))
        .filter_map(|s| {
            let sid = s.sid?;
            let client = client(sid)?;
            Some(Library { sid, key: s.key, show: s.kind == SecKind::Show, client, at: ClientKey::of(client) })
        }).collect()
}

/// Rows by title, as a read found them.
type Rows = Vec<(&'static str, Vec<PmsMovie>)>;
type Mail = Arc<Mutex<Option<(Tab, Option<Rows>)>>>;

/// One read, run on a worker by whoever [`Kids::pump`] hands it to; it always answers.
pub struct Job {
    tab: Tab,
    libraries: Vec<Library>,
    mail: Mail,
}

impl Job {
    pub fn run(self) {
        let rows = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| read(self.tab, &self.libraries))).unwrap_or(None);
        self.answer(rows);
    }

    /// The worker never started.
    pub fn refuse(self) {
        self.answer(None);
    }

    fn answer(&self, rows: Option<Rows>) {
        *self.mail.lock().unwrap_or_else(|e| e.into_inner()) = Some((self.tab, rows));
    }
}

fn pairs(terms: &[(&str, &str)]) -> Vec<(String, String)> {
    terms.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
}

/// The newest titles of `library` a child may watch, of one genre or of any. `None`: no answer.
fn newest(library: &Library, genre: Option<&str>) -> Option<Vec<PmsMovie>> {
    if ClientKey::of(library.client) != library.at { return None; }
    let kind = if library.show { "2" } else { "1" };
    let ratings = RATINGS.join(",");
    let mut terms = vec![("type", kind), ("contentRating", ratings.as_str())];
    if let Some(genre) = genre { terms.push(("genre", genre)); }
    let found = library.client.section_items_query(&SectionQuery { section_key: library.key, sort: "addedAt:desc",
        filters: &pairs(&terms), start: 0, size: MAX_SHELF_ITEMS as i64, include_meta: false })?;
    // a server that ignores the filter must not put a film for adults here
    Some(found.metadata.iter().filter_map(|m| crate::pms::shelf_card(m, library.sid))
        .map(|m| crate::one_title::from_library(m, library.key)).filter(allowed).collect())
}

fn read(tab: Tab, libraries: &[Library]) -> Option<Rows> {
    let mut answered = false;
    let mut rows: Rows = Vec::new();
    match tab {
        Tab::Watch => for (id, show) in [("kids.films", false), ("kids.shows", true)] {
            let found: Vec<_> = libraries.iter().filter(|l| l.show == show).filter_map(|l| newest(l, None)).collect();
            answered |= !found.is_empty();
            rows.push((id, found.into_iter().flatten().collect()));
        },
        Tab::Collections => {
            rows = GENRES.iter().map(|genre| (*genre, Vec::new())).collect();
            for library in libraries.iter().filter(|l| ClientKey::of(l.client) == l.at) {
                let kind = if library.show { "2" } else { "1" };
                let Some(listed) = library.client.section_directory(library.key, "genre", &pairs(&[("type", kind)])) else { continue };
                answered = true;
                for (name, row) in &mut rows {
                    let Some(genre) = listed.directory.iter().find(|d| d.title.eq_ignore_ascii_case(name)) else { continue };
                    row.extend(newest(library, Some(&genre.key)).unwrap_or_default());
                }
            }
        }
    }
    answered.then_some(rows)
}

/// Newest first, a title once whichever servers hold it, one shelf's worth.
fn fold(mut items: Vec<PmsMovie>) -> Vec<PmsMovie> {
    items.sort_by_key(|m| std::cmp::Reverse(m.added_at));
    let mut kept: Vec<PmsMovie> = Vec::new();
    for m in items {
        if kept.len() == MAX_SHELF_ITEMS { break; }
        if !crate::one_title::held(kept.iter(), &m) { kept.push(m); }
    }
    kept
}

fn shelf(id: &str, title: &str, items: Vec<PmsMovie>) -> Shelf {
    Shelf { id: id.into(), title: title.into(), total: items.len(), positions: (0..items.len()).collect(), end: items.len(),
        items, ..Shelf::default() }
}

fn title_of(id: &'static str) -> &'static str {
    use plx_os::i18n::msg;
    match id {
        "kids.films" => msg::reflex_kids_films(),
        "kids.shows" => msg::reflex_kids_shows(),
        genre => genre,
    }
}

#[derive(Default)]
struct Page {
    /// `None` until a read answers.
    rows: Option<Vec<Shelf>>,
    asked: Option<u32>,
    failed: bool,
}

/// The page's rows and the one read it has out.
pub struct Kids {
    pages: [Page; 2],
    out: bool,
    mail: Mail,
    /// The libraries the rows came from: another profile, or another favourite, starts over.
    of: Vec<(ServerId, i64, ClientKey)>,
    deck: Option<crate::pms::CatalogGen>,
    revision: u64,
    published: [HubsSnapshot; 2],
}

impl Default for Kids {
    fn default() -> Self {
        Self { pages: Default::default(), out: false, mail: Mail::default(), of: Vec::new(), deck: None, revision: 0,
            published: [HubsSnapshot::empty(), HubsSnapshot::empty()] }
    }
}

impl Kids {
    pub fn snapshot(&self, tab: Tab) -> &HubsSnapshot {
        &self.published[tab as usize]
    }

    /// One frame of the page: take an answer, follow Home's Continue Watching, and say what to read
    /// next. `open` is the tab on screen, `None` while the page is not. True when the rows moved.
    pub fn pump(&mut self, open: Option<Tab>, now: u32, libraries: impl FnOnce() -> Vec<Library>, home: HubsView<'_>) -> (bool, Option<Job>) {
        let mut changed = false;
        let mail = self.mail.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some((tab, rows)) = mail {
            self.out = false;
            let page = &mut self.pages[tab as usize];
            page.failed = rows.is_none();
            if let Some(rows) = rows {
                page.rows = Some(rows.into_iter().map(|(id, items)| shelf(id, title_of(id), fold(items)))
                    .filter(|row| !row.items.is_empty()).collect());
                changed = true;
            }
        }
        let Some(tab) = open else { return (changed && self.publish(home), None) };
        let libraries = libraries();
        let of: Vec<_> = libraries.iter().map(|l| (l.sid, l.key, l.at)).collect();
        if of != self.of {
            // a read still out answers the old mailbox, which nobody reads
            *self = Self { of, revision: self.revision, ..Self::default() };
            changed = true;
        }
        if self.deck != Some(home.catalog_generation()) {
            self.deck = Some(home.catalog_generation());
            changed = true;
        }
        if changed { self.publish(home); }
        let page = &mut self.pages[tab as usize];
        let wait = if page.failed { RETRY_MS } else { KEEP_MS };
        let due = page.asked.is_none_or(|at| now.wrapping_sub(at) >= wait);
        if self.out || !due || libraries.is_empty() { return (changed, None); }
        page.asked = Some(now);
        self.out = true;
        (changed, Some(Job { tab, libraries, mail: Arc::clone(&self.mail) }))
    }

    fn publish(&mut self, home: HubsView<'_>) -> bool {
        self.revision += 1;
        for tab in [Tab::Watch, Tab::Collections] {
            let Some(rows) = &self.pages[tab as usize].rows else { self.published[tab as usize] = HubsSnapshot::empty(); continue };
            let mut rows = rows.clone();
            if tab == Tab::Watch {
                let deck: Vec<PmsMovie> = home.deck().filter(|m| allowed(m)).cloned().collect();
                if !deck.is_empty() {
                    rows.insert(0, Shelf { is_continue: true, landscape: true,
                        ..shelf("kids.continue", plx_os::i18n::msg::reflex_kids_continue(), deck) });
                }
            }
            let id = HubsId { epoch: 0, sid: ServerId::UNSET, section: -1 - tab as i64 };
            self.published[tab as usize] = HubsSnapshot::of(rows, id, self.revision);
        }
        true
    }
}

#[cfg(test)]
#[path = "kids_tests.rs"]
mod tests;
