//! The Recommended page's rows for several libraries together: one row where the servers have the same one,
//! a title in it once. Made from the rows each library's own page would show, which are read by upstream.
use super::super::section_hubs::{HubsId, HubsSnapshot, Publication, Shelf};
use crate::pms::{PmsMovie, MAX_SHELF_ITEMS};

/// Rows whose subject is in their identifier: the same row whatever each server calls it. Any other row is
/// also told apart by its title, since "more in this genre" is one identifier for every genre.
const FIXED: [&str; 9] = ["inprogress", "ondeck", "recentlyadded", "recentlyreleased", "recentlyviewed", "topunwatched",
    "toprated", "rediscover", "startwatching"];

/// How long the page waits for the other servers' rows before it opens without them.
const PATIENCE_MS: u32 = 2500;

/// The same row on two servers: its identifier without the numbers, which are each server's own.
fn name_of(shelf: &Shelf) -> String {
    let id = shelf.id.to_lowercase();
    let plain: Vec<&str> = id.split('.').filter(|part| part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit())).collect();
    let id = plain.join(".");
    if FIXED.iter().any(|word| id.contains(word)) { id } else { format!("{id}\n{}", shelf.title.trim().to_lowercase()) }
}

fn newest_first(name: &str) -> bool {
    name.contains("recentlyadded")
}

/// `rows` as one, each title once: by the day it was added where the row is about that, else a title from
/// each in turn. What `before` holds stays where it is on screen and the rest follows it.
fn fold(name: &str, rows: &[&Vec<PmsMovie>], before: &[PmsMovie]) -> Vec<PmsMovie> {
    let longest = rows.iter().map(|row| row.len()).max().unwrap_or(0);
    let mut all: Vec<&PmsMovie> = (0..longest).flat_map(|i| rows.iter().filter_map(move |row| row.get(i))).collect();
    if newest_first(name) && rows.len() > 1 { all.sort_by_key(|m| std::cmp::Reverse(m.added_at)); }
    let mut kept: Vec<PmsMovie> = before.iter()
        .filter_map(|old| all.iter().find(|m| (m.sid, &m.rk) == (old.sid, &old.rk))).map(|m| (*m).clone()).collect();
    for m in all {
        if kept.len() == MAX_SHELF_ITEMS { break; }
        if kept.iter().any(|k| (k.sid, &k.rk) == (m.sid, &m.rk)) || crate::one_title::held(kept.iter(), m) { continue; }
        kept.push(m.clone());
    }
    kept
}

/// One library's rows as last seen; a row the store gave its cards up for keeps them here.
#[derive(Default)]
struct Seen {
    at: Option<(HubsId, u64)>,
    rows: Vec<(String, Shelf)>,
}

impl Seen {
    fn look(&mut self, now: &HubsSnapshot, library: i64) -> bool {
        let view = now.view();
        let Some(at) = view.id().zip(view.revision()) else { return false };
        if view.publication() == Publication::Fetching && view.shelves().is_empty() || self.at == Some(at) { return false; }
        let before = std::mem::take(&mut self.rows);
        self.rows = view.shelves().iter().map(|shelf| {
            let mut row = Shelf { more: false, shown: 0, offset: 0, ..shelf.clone() };
            if shelf.released() {
                if let Some((_, old)) = before.iter().find(|(_, old)| old.id == shelf.id && old.key == shelf.key) { row.items.clone_from(&old.items); }
            }
            for m in &mut row.items { if m.sec <= 0 { m.sec = library; } }
            (name_of(shelf), row)
        }).collect();
        self.at = Some(at);
        true
    }
}

/// The page's rows, held while it is open.
pub struct Together {
    of: Vec<(plx_plex::plex::ServerId, i64)>,
    seen: Vec<Seen>,
    since: u32,
    revision: u64,
    rows: Vec<(String, Shelf)>,
    published: HubsSnapshot,
}

impl Default for Together {
    fn default() -> Self {
        Self { of: Vec::new(), seen: Vec::new(), since: 0, revision: 0, rows: Vec::new(), published: HubsSnapshot::empty() }
    }
}

impl Together {
    pub fn snapshot(&self) -> &HubsSnapshot { &self.published }

    /// The page closed: the next visit starts from what the servers have then.
    pub fn close(&mut self) {
        if !self.of.is_empty() { *self = Self { revision: self.revision, ..Self::default() }; }
    }

    /// One frame with the page open on `libraries[0]`, each with its own rows. True when the page's changed.
    pub fn look(&mut self, libraries: &[((plx_plex::plex::ServerId, i64), HubsSnapshot)], now: u32) -> bool {
        if !self.of.iter().copied().eq(libraries.iter().map(|(id, _)| *id)) {
            self.close();
            self.of = libraries.iter().map(|(id, _)| *id).collect();
            self.seen = libraries.iter().map(|_| Seen::default()).collect();
            self.since = now;
        }
        let mut moved = false;
        for (seen, ((_, library), rows)) in self.seen.iter_mut().zip(libraries) { moved |= seen.look(rows, *library); }
        let opened = self.published.view().revision().is_some();
        let waited = now.wrapping_sub(self.since) >= PATIENCE_MS;
        let all = self.seen.iter().all(|seen| seen.at.is_some());
        let some = self.seen.iter().any(|seen| !seen.rows.is_empty());
        // nothing from anyone yet is upstream's to say: still loading, or no answer
        if !(all || waited && some) || opened && !moved { return false; }
        self.publish(libraries[0].1.view().id());
        true
    }

    fn publish(&mut self, id: Option<HubsId>) {
        let mut names: Vec<&String> = self.rows.iter().map(|(name, _)| name).collect();
        for (name, _) in self.seen.iter().flat_map(|seen| &seen.rows) {
            if !names.contains(&name) { names.push(name); }
        }
        let rows: Vec<(String, Shelf)> = names.into_iter().filter_map(|name| {
            let of: Vec<&Shelf> = self.seen.iter().flat_map(|seen| &seen.rows).filter(|(n, _)| n == name).map(|(_, row)| row).collect();
            let first = *of.first()?;
            let before = self.rows.iter().find(|(n, _)| n == name).map_or(&[][..], |(_, row)| &row.items);
            let items = fold(name, &of.iter().map(|row| &row.items).collect::<Vec<_>>(), before);
            (!items.is_empty()).then(|| (name.clone(), Shelf {
                total: if of.len() == 1 { first.total } else { items.len() },
                positions: (0..items.len()).collect(), end: items.len(),
                landscape: of.iter().all(|row| row.landscape), items, ..first.clone()
            }))
        }).collect();
        self.revision += 1;
        if let Some(id) = id { self.published = HubsSnapshot::of(rows.iter().map(|(_, row)| row.clone()).collect(), id, self.revision); }
        self.rows = rows;
    }
}

#[cfg(test)]
#[path = "shelves_tests.rs"]
mod tests;
