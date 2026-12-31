//! Several libraries' lists read as one: always the title that comes first next, each once.
use super::letters::{self, Counts, Filters, Rail};
use super::{Ask, Asked, Id, Library, Reads, Rows};
use crate::one_title::from_library;
use crate::pms::{parse_item, PmsMovie};
use crate::stores::page_cache::PAGE;
use crate::watchlist::order::fold_key;
use plx_plex::plex::Metadata;
use std::cmp::Ordering;
use std::collections::{HashMap, VecDeque};

/// Rounds of reading one request may take. A place further down is reached by the requests after it.
const MOST_ROUNDS: usize = 12;

/// The order a list was asked for in, for comparing the next titles of two of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Order {
    by: By,
    down: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum By { Title, Year, Released, Added, Viewed, Rating, Audience, Own, Certificate, Duration, Plays, Height, Unwatched }

#[derive(PartialEq, PartialOrd)]
enum Key {
    Text(Vec<u32>),
    Number(f64),
}

impl Order {
    /// `None` for an order the titles themselves do not carry.
    pub(super) fn of(sort: &str) -> Option<Order> {
        let first = sort.split(',').next().unwrap_or(sort);
        let (key, way) = first.split_once(':').unwrap_or((first, ""));
        let by = match key {
            "" | "titleSort" => By::Title,
            "year" => By::Year,
            "originallyAvailableAt" => By::Released,
            "addedAt" => By::Added,
            "lastViewedAt" => By::Viewed,
            "rating" => By::Rating,
            "audienceRating" => By::Audience,
            "userRating" => By::Own,
            "contentRating" => By::Certificate,
            "duration" => By::Duration,
            "viewCount" => By::Plays,
            "mediaHeight" => By::Height,
            "unviewedLeafCount" => By::Unwatched,
            _ => return None,
        };
        Some(Order { by, down: way.starts_with("desc") })
    }

    /// A to Z, as the letters are.
    pub(super) fn by_title(self) -> bool { self == Order { by: By::Title, down: false } }

    fn key(self, m: &Metadata) -> Key {
        let number = |n: i64| Key::Number(n as f64);
        match self.by {
            By::Title => Key::Text(title_key(m)),
            By::Released => Key::Text(m.originally_available_at.chars().map(u32::from).collect()),
            By::Certificate => Key::Text(fold_key(&m.content_rating)),
            By::Year => number(m.year),
            By::Added => number(m.added_at),
            By::Viewed => number(m.last_viewed_at),
            By::Rating => Key::Number(m.rating),
            By::Audience => Key::Number(m.audience_rating),
            By::Own => Key::Number(m.user_rating),
            By::Duration => number(m.duration),
            By::Plays => number(m.view_count),
            By::Height => number(m.media.iter().map(|v| v.height).max().unwrap_or(0)),
            By::Unwatched => number(m.leaf_count - m.viewed_leaf_count),
        }
    }

    fn compare(self, a: &Row, b: &Row) -> Ordering {
        let by = a.key.partial_cmp(&b.key).unwrap_or(Ordering::Equal);
        (if self.down { by.reverse() } else { by }).then_with(|| a.title.cmp(&b.title))
    }
}

fn title_key(m: &Metadata) -> Vec<u32> {
    fold_key(if m.title_sort.is_empty() { &m.title } else { &m.title_sort })
}

struct Row {
    card: PmsMovie,
    key: Key,
    title: Vec<u32>,
}

/// How far one library has been read.
struct Source {
    filters: Vec<(String, String)>,
    /// Rows asked for and had, and how many of them have been taken.
    read: usize,
    taken: usize,
    total: Option<usize>,
    ahead: VecDeque<Row>,
    /// Not read any further: it fell silent or behind.
    lost: bool,
}

impl Source {
    fn done(&self) -> bool {
        self.lost || self.total.is_some_and(|total| self.read >= total)
    }

    fn left(&self) -> usize {
        if self.lost { self.ahead.len() } else { self.total.unwrap_or(0).saturating_sub(self.taken) }
    }
}

/// A title in the merged list: whose it is and where it stands in that library's own.
struct Place {
    source: usize,
    at: usize,
    rk: String,
    title: String,
    year: i32,
    kind: i32,
}

pub(super) struct Walk {
    of: Vec<Id>,
    order: String,
    by: Order,
    asked: Vec<(String, String)>,
    /// Empty until the first page is read.
    sources: Vec<Source>,
    places: Vec<Place>,
    by_guid: HashMap<[u8; 12], Vec<Id>>,
    by_name: HashMap<(i32, String), Vec<(Id, bool)>>,
    /// The letter every library's list is read from, when not from its first title.
    from: Option<String>,
    /// A library whose size is not what its letters add up to is taken at its word.
    trusting: bool,
    /// One was not.
    miscounted: bool,
}

pub(super) enum Step {
    /// The cards, and the most titles the list can still have.
    Page(Vec<PmsMovie>, usize),
    Failed,
    /// What was read before is not where it was.
    Moved,
}

impl Walk {
    pub(super) fn new(libraries: &[Library], order: &str, filters: &[(String, String)]) -> Self {
        Self { of: libraries.iter().map(Library::id).collect(), order: order.into(), asked: filters.to_vec(),
            by: Order::of(order).unwrap_or(Order { by: By::Title, down: false }),
            sources: Vec::new(), places: Vec::new(), by_guid: HashMap::new(), by_name: HashMap::new(),
            from: None, trusting: false, miscounted: false }
    }

    pub(super) fn starting(self, from: Option<String>) -> Self { Self { from, ..self } }

    pub(super) fn trusting(self) -> Self { Self { trusting: true, ..self } }

    pub(super) fn filters(&self) -> &[(String, String)] { &self.asked }

    /// Is it the grid of library `id`, with the others behind it?
    pub(super) fn leads(&self, id: Id) -> bool { self.of.first() == Some(&id) }

    /// The libraries whose letters are not known, or do not add up to its size any more.
    pub(super) fn uncounted(&self, state: &super::State, libraries: &[Library]) -> Vec<(Library, Filters)> {
        if !self.by.by_title() { return Vec::new(); }
        self.sources.iter().zip(libraries).filter(|(s, _)| !s.lost && s.total != Some(0))
            .filter(|(s, l)| state.counts(l.id(), &s.filters).map(letters::sum) != s.total)
            .map(|(s, l)| (l.clone(), s.filters.clone())).collect()
    }

    /// The letters beside the list as far as it has been read. `None` until every library has counted.
    pub(super) fn rail(&self, state: &super::State) -> Option<Rail> {
        if !self.by.by_title() { return None; }
        let counts: Vec<Option<&Counts>> = self.sources.iter().zip(&self.of)
            .map(|(s, id)| state.counts(*id, &s.filters).filter(|_| !s.lost)).collect();
        if self.sources.iter().zip(&counts).any(|(s, c)| c.is_none() && !s.lost && s.total != Some(0)) { return None; }
        letters::rail(&counts, self.places.iter().map(|p| (p.source, p.at)), self.from.clone())
    }

    pub(super) fn same_libraries(&self, libraries: &[Library]) -> bool {
        self.of.len() == libraries.len() && libraries.iter().all(|l| self.of.contains(&l.id()))
    }

    pub(super) fn is_of(&self, libraries: &[Library], order: &str, filters: &[(String, String)], from: Option<&String>) -> bool {
        self.from.as_ref() == from && self.of.iter().copied().eq(libraries.iter().map(Library::id)) && self.order == order && self.asked == filters
    }

    /// Did a server stop part of the way?
    pub(super) fn short(&self) -> bool {
        self.sources.iter().any(|s| s.lost)
    }

    /// The grid's page from `start`.
    pub(super) fn page(&mut self, start: usize, reads: &Reads, libraries: &[Library]) -> Step {
        if self.sources.is_empty() && !self.open(reads, libraries) { return Step::Failed; }
        let end = start + PAGE;
        let mut fresh: HashMap<usize, PmsMovie> = HashMap::new();
        let mut rounds = 0;
        while self.places.len() < end {
            if self.sources.iter().any(|s| s.ahead.is_empty() && !s.done()) {
                if rounds == MOST_ROUNDS || !self.refill(reads, libraries) { return Step::Failed; }
                if self.miscounted { return Step::Moved; }
                rounds += 1;
                continue;
            }
            let Some(card) = self.next() else { break };
            let at = self.places.len() - 1;
            if at >= start { fresh.insert(at, card); }
        }
        let end = end.min(self.places.len());
        let Some(items) = self.again(start.min(end)..end, fresh, reads, libraries) else { return Step::Moved };
        Step::Page(items, self.places.len() + self.sources.iter().map(Source::left).sum::<usize>())
    }

    /// False when it is to start at a letter and no library says where that is.
    fn open(&mut self, reads: &Reads, libraries: &[Library]) -> bool {
        let up = libraries.iter().any(|l| !l.down);
        self.sources = reads.filters(libraries, &self.asked).into_iter().zip(libraries).map(|(filters, library)| {
            let lost = filters.is_err() || (up && library.down);
            let filters = filters.unwrap_or_default();
            let total = filters.is_none().then_some(0);
            Source { filters: filters.unwrap_or_default(), read: 0, taken: 0, total, ahead: VecDeque::new(), lost }
        }).collect();
        let Some(from) = &self.from else { return true };
        let open: Vec<usize> = (0..self.sources.len()).filter(|&i| !self.sources[i].done()).collect();
        let counts = reads.counts(open.iter().map(|&i| (libraries[i].clone(), self.sources[i].filters.clone())).collect());
        let known = open.is_empty() || counts.iter().any(Option::is_some);
        for (i, counts) in open.into_iter().zip(counts) {
            let source = &mut self.sources[i];
            let Some(counts) = counts else { source.lost = true; continue };
            source.read = letters::before(&counts, from);
            source.taken = source.read;
            source.total = Some(letters::sum(&counts));
        }
        if !known { self.sources.clear(); }
        known
    }

    /// Read on in every library that is running out. False when nothing can be shown without an answer.
    fn refill(&mut self, reads: &Reads, libraries: &[Library]) -> bool {
        let wants: Vec<usize> = (0..self.sources.len())
            .filter(|&i| !self.sources[i].done() && self.sources[i].ahead.len() < PAGE / 2).collect();
        let ready = self.sources.iter().any(|s| !s.ahead.is_empty());
        let asked = wants.iter().map(|&i| {
            let source = &self.sources[i];
            self.ask(reads, &libraries[i], source.filters.clone(), source.read, PAGE)
        }).collect();
        let answers: Vec<Option<Rows>> = reads.together(asked, ready);
        if !ready && answers.iter().all(Option::is_none) { return false; }
        for (i, answer) in wants.into_iter().zip(answers) {
            let source = &mut self.sources[i];
            let Some((rows, total)) = answer else {
                // one that still has titles in hand is asked again when they run out
                source.lost |= source.ahead.is_empty();
                continue;
            };
            self.miscounted |= !self.trusting && source.total.is_some_and(|known| self.from.is_some() && known != total);
            source.read += rows.len();
            source.total = Some(if rows.is_empty() { source.read } else { total });
            source.ahead.extend(rows.iter().map(|m| Row {
                key: self.by.key(m), title: title_key(m), card: from_library(parse_item(m, libraries[i].sid), libraries[i].section),
            }));
        }
        true
    }

    fn ask(&self, reads: &Reads, library: &Library, filters: Vec<(String, String)>, start: usize, size: usize) -> Asked<Rows> {
        let page = reads.page;
        let ask = Ask { library: library.clone(), order: self.order.clone(), filters, start, size };
        Box::new(move || page(&ask))
    }

    /// The next title no other library has given, entered in the list.
    fn next(&mut self) -> Option<PmsMovie> {
        loop {
            let first = (0..self.sources.len()).filter(|&i| !self.sources[i].ahead.is_empty())
                .reduce(|a, b| match self.by.compare(&self.sources[a].ahead[0], &self.sources[b].ahead[0]) {
                    Ordering::Greater => b,
                    Ordering::Less | Ordering::Equal => a,
                })?;
            let source = &mut self.sources[first];
            let card = source.ahead.pop_front()?.card;
            source.taken += 1;
            let at = source.taken - 1;
            if self.held(&card, self.of[first]) { continue; }
            self.places.push(Place { source: first, at, rk: card.rk.clone(), title: card.title.clone(), year: card.year, kind: card.kind });
            return Some(card);
        }
    }

    /// [`crate::one_title::held`], asked of thousands: is it another library's copy? If not, remember it.
    fn held(&mut self, m: &PmsMovie, of: Id) -> bool {
        let named = (m.year > 0 && !m.title.is_empty()).then(|| (m.year, m.title.to_lowercase()));
        let by_guid = m.guid.is_some_and(|guid| self.by_guid.get(&guid).is_some_and(|on| on.iter().any(|id| *id != of)));
        let by_name = named.as_ref().and_then(|name| self.by_name.get(name))
            .is_some_and(|on| on.iter().any(|(id, guid)| id.0 != of.0 && !(*guid && m.guid.is_some())));
        if by_guid || by_name { return true; }
        if let Some(guid) = m.guid { self.by_guid.entry(guid).or_default().push(of); }
        if let Some(name) = named { self.by_name.entry(name).or_default().push((of, m.guid.is_some())); }
        false
    }

    /// The cards of `range`: those just read, and the rest from where they were found before. `None` when a
    /// title is no longer there.
    fn again(&self, range: std::ops::Range<usize>, mut fresh: HashMap<usize, PmsMovie>, reads: &Reads, libraries: &[Library]) -> Option<Vec<PmsMovie>> {
        let gone: Vec<usize> = range.clone().filter(|at| !fresh.contains_key(at)).collect();
        let spans: Vec<(usize, usize, usize)> = (0..self.sources.len()).filter_map(|i| {
            let at = || gone.iter().map(|&at| &self.places[at]).filter(|p| p.source == i).map(|p| p.at);
            Some((i, at().min()?, at().max()?))
        }).collect();
        let asked = spans.iter().map(|&(i, from, to)|
            self.ask(reads, &libraries[i], self.sources[i].filters.clone(), from, to + 1 - from)).collect();
        for (&(i, ..), answer) in spans.iter().zip(reads.together(asked, false)) {
            let Some((rows, _)) = answer else { continue };
            for &at in gone.iter().filter(|&&at| self.places[at].source == i) {
                let row = rows.iter().find(|m| m.rating_key == self.places[at].rk)?;
                fresh.insert(at, from_library(parse_item(row, libraries[i].sid), libraries[i].section));
            }
        }
        Some(range.map(|at| fresh.remove(&at).unwrap_or_else(|| {
            // its server is not answering: the title keeps its place without its picture
            let p = &self.places[at];
            PmsMovie { sid: libraries[p.source].sid, sec: libraries[p.source].section, rk: p.rk.clone(), title: p.title.clone(),
                year: p.year, kind: p.kind, ..Default::default() }
        })).collect())
    }
}
