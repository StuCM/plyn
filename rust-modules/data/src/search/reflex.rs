//! **Reflex: a title the servers hold but their own search missed**, a misheard one above all. The
//! catalog lane has Plex's own search answer for the query, and asks each server which of those titles
//! it holds, then drops them: here the first few are kept as the server's own cards, from that same
//! answer, and put after the exact matches. No request is added.
use super::catalog::CatalogSearchIo;
use super::{Item, Kind, SearchAdapter, SearchState, Shelf, Window};
use crate::pms::{parse_item, PmsMovie};
use crate::watchlist::{GuidLookup, WatchlistAuth};
use plx_plex::plex::watchlist::{WatchItem, WatchlistError};
use plx_plex::plex::{GuidKind, GuidLookupError, GuidMatch, KeyedClients, Metadata, ServerId};
use std::sync::{Mutex, PoisonError};

/// How far down Plex's answer a title may be and still be what was meant.
const LOOKED_AT: usize = 10;
/// Titles put into one search.
const SHOWN: usize = 5;

/// One query's titles, best first.
#[derive(Default)]
pub(super) struct Found {
    gen: u32,
    cards: Vec<PmsMovie>,
}

#[derive(Default)]
pub(super) struct FoundMail(Mutex<Option<Found>>);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

type Cards<'a> = Box<dyn Fn(ServerId, &[String]) -> Option<Vec<Metadata>> + 'a>;

/// The lane's own reads, with the cards of the best titles kept as they pass.
pub(super) struct Keep<'a> {
    io: &'a dyn CatalogSearchIo,
    cards: Cards<'a>,
    best: Mutex<Vec<String>>,
    kept: Mutex<Vec<(usize, PmsMovie)>>,
}

impl<'a> Keep<'a> {
    pub(super) fn new(io: &'a dyn CatalogSearchIo, clients: &'a KeyedClients<'a>) -> Self {
        Self::reading(io, Box::new(|sid, guids| clients.client(sid)?.cards_of(guids)))
    }

    pub(super) fn reading(io: &'a dyn CatalogSearchIo, cards: Cards<'a>) -> Self {
        Self { io, cards, best: Mutex::default(), kept: Mutex::default() }
    }

    pub(super) fn post(self, adapter: &SearchAdapter, gen: u32) {
        let mut kept = lock(&self.kept).split_off(0);
        kept.sort_by_key(|(at, _)| *at);
        let mut slot = lock(&adapter.found.0);
        if slot.as_ref().is_none_or(|old| old.gen <= gen) {
            *slot = Some(Found { gen, cards: kept.into_iter().map(|(_, card)| card).collect() });
        }
    }
}

impl CatalogSearchIo for Keep<'_> {
    fn search(&self, auth: &WatchlistAuth, q: &str, limit: u32) -> Result<Vec<WatchItem>, WatchlistError> {
        let items = self.io.search(auth, q, limit)?;
        *lock(&self.best) = items.iter().take(LOOKED_AT).map(|item| item.guid.clone()).collect();
        Ok(items)
    }
}

impl GuidLookup for Keep<'_> {
    /// Upstream's lookup, by the same request, read as whole cards.
    fn find(&self, sid: ServerId, _: GuidKind, guids: &[String]) -> Result<Vec<GuidMatch>, GuidLookupError> {
        let rows = (self.cards)(sid, guids).ok_or(GuidLookupError::Unanswered)?;
        let best = lock(&self.best);
        let mut held: Vec<GuidMatch> = Vec::new();
        for row in rows {
            let known = guids.contains(&row.guid) && !row.rating_key.is_empty();
            if !known || held.iter().any(|m| m.guid == row.guid) { continue; }
            if let Some(at) = best.iter().position(|guid| *guid == row.guid) {
                lock(&self.kept).push((at, parse_item(&row, sid)));
            }
            held.push(GuidMatch {
                facts: row.listing_facts(),
                blur: row.ultra_blur_colors.as_ref().and_then(|c| c.corners()),
                library_section_id: (row.library_section_id != 0).then_some(row.library_section_id),
                guid: row.guid,
                rating_key: row.rating_key,
            });
        }
        Ok(held)
    }
}

/// Take what a lookup found for the query on screen. Whether the shelves have to be built again.
pub(super) fn take(state: &mut SearchState, adapter: &SearchAdapter) -> bool {
    let Some(found) = lock(&adapter.found.0).take().filter(|found| found.gen == state.gen) else { return false };
    let any = !found.cards.is_empty();
    state.found = found;
    any
}

/// Put the found titles the servers' own answers have not got into `shelves`, copies folded.
pub(super) fn with_found(state: &SearchState, mut shelves: Vec<Shelf>) -> Vec<Shelf> {
    if state.found.gen != state.gen || !crate::one_title::on() || crate::kids::lock::holds() { return shelves; }
    let heard = plain(state.query());
    let has = |shelves: &[Shelf], card: &PmsMovie| shelves.iter().flat_map(|s| &s.items).any(|item| {
        matches!(item, Item::Media(m) if (m.sid, &m.rk) == (card.sid, &card.rk) || crate::one_title::same(m, card))
    });
    let missed: Vec<&PmsMovie> = state.found.cards.iter().filter(|card| !has(&shelves, card)).collect();
    let mut shown: Vec<&PmsMovie> = Vec::new();
    for card in missed {
        if shown.len() == SHOWN { break; }
        if !crate::one_title::held(shown.iter().copied(), card) { shown.push(card); }
    }
    for (kind, of) in [(Kind::Movie, 0), (Kind::Show, 1)] {
        let cards: Vec<Item> = shown.iter().filter(|c| c.kind == of).map(|c| Item::Media((*c).clone())).collect();
        if cards.is_empty() { continue; }
        match shelves.iter_mut().find(|s| s.kind == kind) {
            // a row the viewer has moved along is past its exact matches
            Some(shelf) if shelf.window.start > 0 => {}
            Some(shelf) => {
                let at = shelf.items.iter().rposition(|i| plain(i.title()).contains(&heard)).map_or(0, |i| i + 1);
                shelf.items.splice(at..at, cards);
            }
            None => {
                let place = |k: Kind| super::KINDS.iter().position(|kind| *kind == k);
                let at = shelves.iter().position(|s| place(s.kind) > place(kind)).unwrap_or(shelves.len());
                shelves.insert(at, Shelf { kind, items: cards, window: Window::default(), epoch: 0 });
            }
        }
    }
    shelves
}

/// Letters and digits only: what is said has no punctuation.
fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
#[path = "reflex_tests.rs"]
mod tests;
