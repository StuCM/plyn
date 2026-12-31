//! **Reflex: one entry per title across servers.** Whether two rows are the same film, show or
//! episode, and the switch for folding them where upstream lists each server's own. Off until boot
//! turns it on, so upstream's tests grade upstream's rows. The UI thread's own, as the stores are.
use std::cell::Cell;

use crate::pms::{PmsMovie, SEASON_UNKNOWN};

thread_local!(static ON: Cell<bool> = const { Cell::new(false) });

pub fn show(on: bool) {
    ON.set(on);
}

pub fn on() -> bool {
    ON.get()
}

/// Are `a` and `b` one title? By plex.tv's id when both carry one; else, for a film or a show a
/// server matched with an older agent, by name and year. An episode is its show plus its number:
/// its own name proves nothing ("Pilot").
pub fn same(a: &PmsMovie, b: &PmsMovie) -> bool {
    if a.kind != b.kind { return false; }
    match a.kind {
        0 | 1 => match (a.guid, b.guid) {
            (Some(x), Some(y)) => x == y,
            _ => a.year > 0 && a.year == b.year && !a.title.is_empty() && a.title.to_lowercase() == b.title.to_lowercase(),
        },
        2 => a.show_guid.is_some() && a.show_guid == b.show_guid && a.season_index != SEASON_UNKNOWN && a.season_index == b.season_index,
        3 => a.show_guid.is_some() && a.show_guid == b.show_guid && a.season_index != SEASON_UNKNOWN
            && a.ep_index > 0 && (a.season_index, a.ep_index) == (b.season_index, b.ep_index),
        _ => false,
    }
}

/// Is `m` another server's copy of a title `rows` already holds? One server listing a title twice
/// (two editions) means it, so those stay two.
pub fn held<'a>(mut rows: impl Iterator<Item = &'a PmsMovie>, m: &PmsMovie) -> bool {
    on() && rows.any(|row| row.sid != m.sid && same(row, m))
}

#[cfg(test)]
#[path = "one_title_tests.rs"]
mod tests;
