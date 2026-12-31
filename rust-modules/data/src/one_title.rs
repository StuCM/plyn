//! **Reflex: one entry per title across servers and libraries.** Whether two rows are the same film, show or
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

/// Is `m` a copy in another library, on whichever server, of a title `rows` already holds?
pub fn held<'a>(mut rows: impl Iterator<Item = &'a PmsMovie>, m: &PmsMovie) -> bool {
    on() && rows.any(|row| copies(row, m))
}

/// Is one entry enough for `a` and `b`? One library listing a title twice (two editions) means it, so
/// those stay two. On one server the libraries must be known and the title matched by its id: that is
/// how the film's page finds the copy left out.
pub fn copies(a: &PmsMovie, b: &PmsMovie) -> bool {
    same(a, b) && (a.sid != b.sid || elsewhere(a, b) && (a.kind > 1 || a.guid.is_some() && b.guid.is_some()))
}

/// Are they in two libraries of their server, as far as it said?
pub fn elsewhere(a: &PmsMovie, b: &PmsMovie) -> bool {
    a.sec > 0 && b.sec > 0 && a.sec != b.sec
}

/// Does the film page have a copy to offer in another library, if only of its own server?
pub fn in_two_libraries(copies: &[crate::metadata::AltCopy]) -> bool {
    on() && copies.iter().any(|c| (c.sid, &c.library) != (copies[0].sid, &copies[0].library))
}

/// `m`, read from library `sec`: a server names the library on the list and not always on each title.
pub fn from_library(mut m: PmsMovie, sec: i64) -> PmsMovie {
    if m.sec <= 0 { m.sec = sec; }
    m
}

#[cfg(test)]
#[path = "one_title_tests.rs"]
mod tests;
