//! **Reflex: today's most popular shows and films, by Plex's ids.** TMDB gives the lists, and its ids are of
//! no use to a server, which answers only to Plex's. Plex's own catalog search gives those, a title at a
//! time: [`FIRST`] of each list, the rest only when those gave fewer than ten that we hold. A title found
//! once is not looked up again while it stays on the list.
use super::tmdb::{Kind, Popular};
use super::Trouble;
use plx_plex::plex::watchlist::{WatchItem, WatchKind};

/// Titles of a list looked up before it is known whether more are needed.
pub(super) const FIRST: usize = 20;
/// The fewest answers the catalog search gives.
pub(super) const HITS: u32 = 10;

/// Who is asked. `popular` is `None` without a key; `find` is `None` when Plex did not answer.
pub(super) struct Ports<'a> {
    pub(super) popular: &'a dyn Fn(Kind) -> Option<Result<Vec<Popular>, Trouble>>,
    pub(super) find: &'a dyn Fn(&str) -> Option<Vec<WatchItem>>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Entry {
    id: i64,
    names: Vec<String>,
    year: Option<i32>,
    pub(super) guid: Option<String>,
    /// Plex was asked, and this is its answer.
    asked: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(super) struct Charts {
    pub(super) shows: Vec<Entry>,
    pub(super) films: Vec<Entry>,
    /// TMDB could not be reached and there is no list from before to show: worth asking again soon.
    pub(super) missed: bool,
}

impl Charts {
    /// Today's lists, their first titles looked up. A list that did not come stays yesterday's.
    pub(super) fn read(last: &Charts, ports: &Ports<'_>) -> Self {
        let mut missed = false;
        let mut list = |kind, last: &[Entry]| match (ports.popular)(kind) {
            None => Vec::new(),
            Some(Err(why)) => { missed |= why == Trouble::Unreachable && last.is_empty(); last.to_vec() }
            Some(Ok(titles)) => titles.into_iter().map(|t| {
                let known = last.iter().find(|entry| entry.id == t.id && entry.asked);
                Entry { id: t.id, names: t.names, year: t.year, guid: known.and_then(|entry| entry.guid.clone()), asked: known.is_some() }
            }).collect(),
        };
        let (shows, films) = (list(Kind::Shows, &last.shows), list(Kind::Films, &last.films));
        let mut out = Self { shows, films, missed };
        let mut plex = Plex { find: ports.find, asked: 0, silent: false };
        plex.look_up(&mut out.shows, FIRST, WatchKind::Show);
        plex.look_up(&mut out.films, FIRST, WatchKind::Movie);
        plex.say();
        out
    }

    /// Look up the rest of the lists named. Gives the titles that were not known before.
    pub(super) fn further(&mut self, shows: bool, films: bool, ports: &Ports<'_>) -> Vec<String> {
        let before: Vec<String> = self.guids().cloned().collect();
        let mut plex = Plex { find: ports.find, asked: 0, silent: false };
        if shows { plex.look_up(&mut self.shows, usize::MAX, WatchKind::Show); }
        if films { plex.look_up(&mut self.films, usize::MAX, WatchKind::Movie); }
        plex.say();
        self.guids().filter(|guid| !before.contains(guid)).cloned().collect()
    }

    pub(super) fn guids(&self) -> impl Iterator<Item = &String> {
        self.shows.iter().chain(&self.films).filter_map(|entry| entry.guid.as_ref())
    }
}

struct Plex<'a> {
    find: &'a dyn Fn(&str) -> Option<Vec<WatchItem>>,
    asked: usize,
    /// It did not answer: nothing more is asked this time.
    silent: bool,
}

impl Plex<'_> {
    fn look_up(&mut self, list: &mut [Entry], most: usize, kind: WatchKind) {
        for entry in list.iter_mut().take(most).filter(|entry| !entry.asked) {
            if self.silent { return; }
            self.asked += 1;
            let Some(found) = (self.find)(&entry.names[0]) else { self.silent = true; return };
            entry.asked = true;
            entry.guid = found.iter().find(|hit| hit.kind == Some(kind) && same(entry, hit)).map(|hit| hit.guid.clone());
        }
    }

    fn say(&self) {
        if self.asked > 0 { plx_base::eventlog::log(&format!("top ten: {} titles looked up", self.asked)); }
    }
}

/// The same name, letter for letter, from the same year or the one beside it: a wrong title would be worse
/// than one left out.
fn same(entry: &Entry, hit: &WatchItem) -> bool {
    let plain = |s: &str| s.replace('&', "and").chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let name = hit.title.as_deref().map(plain).filter(|name| !name.is_empty());
    name.is_some_and(|name| entry.names.iter().any(|known| plain(known) == name))
        && entry.year.zip(hit.year).is_some_and(|(a, b)| (a - b).abs() <= 1)
}

#[cfg(test)]
#[path = "charts_tests.rs"]
mod tests;
