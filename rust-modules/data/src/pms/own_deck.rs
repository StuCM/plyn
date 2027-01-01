//! **Reflex: Continue Watching as two whole rows.** Upstream's deck is a window of 24 cards over every
//! server's listing, moved as it scrolls. Cut into a row of shows and a row of films, that window would be
//! short of one or the other, and moving it for one row would move the other. So while `one_title` is on,
//! the deck is not a window: each server's listing is read once, its first [`READ`] rows in a single
//! request, and shown whole. The lanes, their merge, folding and removal are upstream's, unchanged.
//!
//! A server has no Continue Watching by kind for all its libraries at once, only one per library, which
//! would be a request for each.
use super::MAX_SHELF_ITEMS;
use plx_plex::plex::{MediaContainer, Metadata};

/// A server's newest titles in progress, of both kinds together: what is past them is not shown.
pub const READ: usize = 96;
/// The most cards a row can be given: every one that four servers' reads hold.
pub const MOST: usize = 4 * READ;

/// How many cards the deck shows at once.
pub(crate) fn window() -> usize {
    if crate::one_title::on() { MOST } else { MAX_SHELF_ITEMS }
}

/// The switch is the page's thread's; a read runs on another.
pub(super) struct Carried(bool);

pub(super) fn carry(on: bool) -> Carried {
    let was = crate::one_title::on();
    crate::one_title::show(on);
    Carried(was)
}

impl Drop for Carried {
    fn drop(&mut self) { crate::one_title::show(self.0); }
}

/// A server's listing as the lanes read it, a page at a time: here it ends after [`READ`] rows, and the
/// first page asked for brings all of them. A server that answers with fewer is asked again.
pub(super) fn listing(mut list: impl FnMut(usize, usize) -> Option<MediaContainer>) -> impl FnMut(usize, usize) -> Option<MediaContainer> {
    let on = crate::one_title::on();
    let mut held: Option<Block> = None;
    move |start, size| {
        if !on { return list(start, size); }
        if start >= READ { return None; }
        let size = size.min(READ - start);
        // behind what was read: the lane is looking for a row that moved
        if held.take_if(|block| start < block.at).is_some() {
            return list(start, size).map(|mc| MediaContainer { total_size: mc.total_size.min(READ as i64), ..mc });
        }
        if !held.as_ref().is_some_and(|block| block.has(start, size)) {
            held = Some(Block::new(start, list(start, READ - start).filter(|mc| mc.offset == start as i64)?));
        }
        held.as_mut().map(|block| block.page(start, size))
    }
}

/// Rows read at once and handed on a page at a time. A page overlaps the one before by a row, which the
/// lane knows by its key alone.
struct Block {
    at: usize,
    total: usize,
    rows: Vec<(String, Option<Metadata>)>,
}

impl Block {
    fn new(at: usize, mc: MediaContainer) -> Self {
        let end = at + mc.metadata.len();
        // without a total, a short answer is the end
        let total = if mc.total_size > 0 { mc.total_size as usize } else if end < READ { end } else { READ };
        Block { at, total: total.min(READ), rows: mc.metadata.into_iter().map(|m| (m.rating_key.clone(), Some(m))).collect() }
    }

    fn has(&self, start: usize, size: usize) -> bool {
        let end = self.at + self.rows.len();
        start < end && (start + size <= end || end >= self.total)
    }

    fn page(&mut self, start: usize, size: usize) -> MediaContainer {
        let metadata: Vec<Metadata> = self.rows.iter_mut().skip(start - self.at).take(size)
            .map(|(key, row)| row.take().unwrap_or_else(|| Metadata { rating_key: key.clone(), ..Default::default() })).collect();
        MediaContainer { offset: start as i64, total_size: self.total as i64, metadata, ..Default::default() }
    }
}

#[cfg(test)]
#[path = "own_deck_tests.rs"]
mod tests;
