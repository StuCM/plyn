//! The letters beside a grid of several libraries. A letter's place in the merged list is known only once
//! the list has been read that far, since a title two libraries hold counts once. Where a letter begins in
//! each library is known at once from that library's own counts, so a list can start there instead.
use super::walk::{Order, Walk};
use super::{state, Id, Library, Reads, State};
use crate::watchlist::order::fold_key;
use plx_plex::plex::ServerId;
use std::sync::Arc;

/// How many titles begin with each letter, in the server's order.
pub(super) type Counts = Vec<(String, i64)>;
pub(super) type Filters = Vec<(String, String)>;

/// The most lists of counts remembered: a library's for each filter it was shown under.
const KEPT: usize = 24;

/// What the letters beside a grid stand for.
#[derive(Debug, PartialEq)]
pub struct Rail {
    /// Every letter some library has a title under. The counts are the libraries' own, copies and all.
    pub letters: Vec<(String, i64)>,
    /// The first title in the grid under each letter the list has been read to.
    pub reached: Vec<(String, usize)>,
    /// How many titles have been read.
    pub end: usize,
    /// The letter the list starts at, when not the first.
    pub from: Option<String>,
}

/// Where the viewer had a library's grid start, under those filters.
pub(super) struct Start {
    id: Id,
    filters: Filters,
    label: String,
}

impl Start {
    pub(super) fn is_of(&self, id: Id) -> bool { self.id == id }
}

fn rank(label: &str) -> Vec<u32> {
    if label == "#" { Vec::new() } else { fold_key(label) }
}

pub(super) fn sum(counts: &Counts) -> usize {
    counts.iter().map(|(_, n)| (*n).max(0) as usize).sum()
}

/// How many of a library's titles come before `label`, which it may have none under.
pub(super) fn before(counts: &Counts, label: &str) -> usize {
    let at = counts.iter().position(|(l, _)| l == label)
        .or_else(|| counts.iter().position(|(l, _)| rank(l) > rank(label))).unwrap_or(counts.len());
    counts[..at].iter().map(|(_, n)| (*n).max(0) as usize).sum()
}

/// The letter of a library's title number `at`.
fn letter_at(counts: &Counts, at: usize) -> Option<&str> {
    let mut end = 0;
    counts.iter().find(|(_, n)| { end += (*n).max(0) as usize; at < end }).map(|(label, _)| label.as_str())
}

/// The letters of `lists` as one list, in the first one's order with the others' put among them.
fn union(lists: &[&Counts]) -> Counts {
    let mut out = Counts::new();
    for (label, n) in lists.iter().copied().flatten().filter(|(_, n)| *n > 0) {
        if let Some((_, sum)) = out.iter_mut().find(|(l, _)| l == label) { *sum += n; continue; }
        let at = out.iter().position(|(l, _)| rank(l) > rank(label)).unwrap_or(out.len());
        out.insert(at, (label.clone(), *n));
    }
    out
}

/// The letters for a list whose titles are `places` (library, number in it) of `libraries`' counts.
pub(super) fn rail(libraries: &[Option<&Counts>], places: impl Iterator<Item = (usize, usize)>, from: Option<String>) -> Option<Rail> {
    let letters = union(&libraries.iter().copied().flatten().collect::<Vec<_>>());
    if letters.len() < 2 { return None; }
    let (mut reached, mut end) = (Vec::<(String, usize)>::new(), 0);
    for (n, (library, at)) in places.enumerate() {
        end = n + 1;
        let Some(label) = libraries[library].and_then(|counts| letter_at(counts, at)) else { continue };
        if !reached.iter().rev().any(|(l, _)| l == label) { reached.push((label.to_owned(), n)); }
    }
    Some(Rail { letters, reached, end, from })
}

impl State {
    pub(super) fn counts(&self, id: Id, filters: &[(String, String)]) -> Option<&Counts> {
        self.letters.iter().find(|((of, by), _)| *of == id && by == filters).map(|(_, counts)| counts)
    }

    fn keep(&mut self, id: Id, filters: Filters, counts: Counts) {
        self.letters.retain(|((of, by), _)| *of != id || *by != filters);
        self.letters.push(((id, filters), counts));
        if self.letters.len() > KEPT { self.letters.remove(0); }
    }

    pub(super) fn from(&self, id: Id) -> Option<&String> {
        self.from.iter().find(|start| start.id == id).map(|start| &start.label)
    }

    /// Where the list about to be read starts. A new order or filter begins at the beginning.
    pub(super) fn start_of(&mut self, id: Id, order: &str, filters: &[(String, String)]) -> Option<String> {
        let titles = Order::of(order).is_some_and(Order::by_title);
        self.from.retain(|start| start.id != id || titles && start.filters == filters);
        self.from(id).cloned()
    }
}

impl Reads {
    /// `library`'s counts under `filters`: remembered, or asked for now.
    pub(super) fn counts(&self, libraries: Vec<(Library, Filters)>) -> Vec<Option<Counts>> {
        let mut out: Vec<Option<Counts>> = {
            let state = state();
            libraries.iter().map(|(l, filters)| state.counts(l.id(), filters).cloned()).collect()
        };
        let missing: Vec<usize> = (0..out.len()).filter(|&i| out[i].is_none() && !libraries[i].0.down).collect();
        let ask = self.letters;
        let asked = missing.iter().map(|&i| {
            let (library, filters) = libraries[i].clone();
            Box::new(move || ask(&library, &filters)) as super::Asked<Counts>
        }).collect();
        for (i, counts) in missing.into_iter().zip(self.together(asked, false)) {
            if let Some(counts) = &counts { state().keep(libraries[i].0.id(), libraries[i].1.clone(), counts.clone()); }
            out[i] = counts;
        }
        out
    }
}

/// The libraries' counts changed since: ask again before the next use.
pub(super) fn forget(libraries: &[Library]) {
    state().letters.retain(|((id, _), _)| !libraries.iter().any(|l| l.id() == *id));
}

pub(super) fn ask_letters(library: &Library, filters: &Filters) -> Option<Counts> {
    let found = library.client.section_directory(library.section, "firstCharacter", filters)?;
    Some(found.directory.iter().filter(|d| !d.key.is_empty() && d.size > 0).map(|d| (d.title.clone(), d.size)).collect())
}

/// The list is on its way to the screen: get the counts its letters need, one small read a library and only
/// where they are not remembered.
pub(super) fn follow(reads: &Reads, walk: &Walk, libraries: &[Library]) {
    let wanted = { let state = state(); walk.uncounted(&state, libraries) };
    if wanted.is_empty() { return; }
    let (id, ask) = (libraries[0].id(), reads.letters);
    (reads.runner)(Box::new(move || {
        for (library, filters) in wanted {
            if let Some(counts) = ask(&library, &filters) { state().keep(library.id(), filters, counts); }
        }
        let mut state = state();
        let rail = state.walks.iter().rev().find(|w| w.leads(id)).map(|w| w.rail(&state));
        // else its next page is being read, and brings them
        if let (Some(rail), Some(shown)) = (rail, state.shown.iter_mut().find(|s| s.id == id && s.together)) { shown.rail = rail.map(Arc::new); }
    }));
}

/// Start the grid of this library, and those shown with it, at a letter, or at the beginning. The caller asks
/// for the list anew.
pub fn start_at(sid: ServerId, section: i64, label: Option<&str>) {
    let mut state = state();
    let id = (sid, section);
    let Some(filters) = state.walks.iter().rev().find(|w| w.leads(id)).map(|w| w.filters().to_vec()) else { return };
    state.from.retain(|start| start.id != id);
    let Some(shown) = state.shown.iter_mut().find(|s| s.id == id) else { return };
    shown.owed = true;
    state.seat = Some(id);
    if let Some(label) = label { state.from.push(Start { id, filters, label: label.to_owned() }); }
}

/// Was the list now on screen started at a letter, and is focus still to go to it? Said once.
pub fn take_seat(sid: ServerId, section: i64) -> bool {
    state().seat.take() == Some((sid, section))
}

impl super::super::view::ListingView<'_> {
    /// The letters beside a grid of several libraries, once each has counted its own.
    pub fn reflex_rail(self) -> Option<Arc<Rail>> {
        let id = self.id().map(|id| (id.sid, id.section))?;
        state().shown.iter().find(|s| s.id == id && s.together)?.rail.clone()
    }
}

/// A grid of this library with others behind it, and these letters beside it.
#[cfg(any(test, feature = "test-support"))]
pub fn seed_for_test(sid: ServerId, section: i64, rail: Rail) {
    let mut state = state();
    state.note((sid, section), Vec::new(), true, false);
    if let Some(shown) = state.shown.last_mut() { shown.rail = Some(Arc::new(rail)); }
}

#[cfg(any(test, feature = "test-support"))]
pub fn seat_for_test(sid: ServerId, section: i64) { state().seat = Some((sid, section)); }

#[cfg(any(test, feature = "test-support"))]
pub fn unseed_for_test(sid: ServerId, section: i64) {
    state().shown.retain(|s| s.id != (sid, section));
}

#[cfg(test)]
#[path = "letters_tests.rs"]
mod tests;
