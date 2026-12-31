//! Reflex: the letters beside a grid of several libraries. Where a letter begins in that list is known only
//! once it has been read that far: such a letter is jumped to as focus moves, as upstream's are. Any other
//! is only pointed at, and OK starts the list at it; the first letter starts it at the beginning again.
use super::*;
use crate::library::LibraryScreen;
use plx_data::browse::reflex::letters::{self, Rail};
use plx_data::stores::browse::{LibraryWork, ListingView, QueryEdit};
use plx_machine::machine::Effects;

/// A letter's place for a letter whose own is not known. Each differs, so none of them reads as empty, and
/// all lie past any grid's end, so none is jumped to or marks a title.
const UNKNOWN: usize = usize::MAX / 2;

/// The letters on the rail and `RailPart::starts` for them, with the trailing entry.
pub(super) fn places(rail: &Rail) -> (Vec<String>, Vec<usize>) {
    let letters = alphabet(&rail.letters);
    let mut starts = vec![UNKNOWN + letters.len(); letters.len() + 1];
    for (i, (label, count)) in letters.iter().enumerate().rev() {
        starts[i] = if *count <= 0 { starts[i + 1] } else {
            rail.reached.iter().find(|(reached, _)| reached == label).map_or(UNKNOWN + i, |(_, at)| *at)
        };
    }
    (letters.into_iter().map(|(label, _)| label).collect(), starts)
}

impl RailPart {
    /// The letters of several libraries' grid in place of upstream's. False when it is not one.
    pub(super) fn refresh_reflex(&mut self, view: ListingView<'_>, keys: &mut KeyRegistry, section: &LibrarySectionIdentity) -> bool {
        let Some(rail) = view.reflex_rail() else { return false };
        let (letters, starts) = places(&rail);
        self.starts = starts;
        for (index, label) in letters.into_iter().enumerate() {
            self.labels.push(CString::new(label.as_str()).unwrap_or_default());
            self.elems.push(keys.register(LibraryIdentity::Rail { section: section.clone(), label }, self.group, index));
        }
        let (y, cx, height, max) = rail_geom(self.elems.len());
        self.rect = Rect::new(cx - RAIL_TRACK_W * 0.5, y, RAIL_TRACK_W, height);
        self.scroll_target = self.scroll_target.clamp(0.0, max);
        true
    }
}

impl LibraryScreen {
    /// OK on a letter the list has not been read to starts the list there. False for every other letter.
    pub(in crate::library) fn reflex_start_at<H: LibraryLike>(&mut self, elem: u32, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> bool {
        let Some(rail) = H::listing(cx).reflex_rail() else { return false };
        let part = &self.pair.master;
        let Some(index) = part.elems.iter().position(|e| *e == elem) else { return false };
        if part.starts[index] < UNKNOWN || part.letter_empty(index) { return false; }
        let label = part.labels[index].to_string_lossy().into_owned();
        self.reflex_start(&label, &rail, cx, fx)
    }

    /// The list started at a letter has landed. Its page was empty meanwhile, so focus had left the grid.
    pub(in crate::library) fn reflex_landed<H: LibraryLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        let here = cx.focus.current.is_none_or(|key| key.entry == self.entry);
        if self.address(cx).is_some_and(|at| letters::take_seat(at.sid, at.section)) && here {
            self.reseat(plx_ui::screen::FocusTarget::ContainerGroup(self.pair.groups_config().detail), fx);
        }
    }

    /// Back at the top of a list that starts at a letter goes to the list's beginning.
    pub(in crate::library) fn reflex_start_over<H: LibraryLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> bool {
        let in_grid = cx.focus.current.filter(|key| key.entry == self.entry)
            .is_some_and(|key| region_of_elem(key.elem) == Some(KeyRegion::Grid));
        if !in_grid || self.scroll_target > 0.5 { return false; }
        let Some(rail) = H::listing(cx).reflex_rail().filter(|rail| rail.from.is_some()) else { return false };
        let first = rail.letters[0].0.clone();
        self.reflex_start(&first, &rail, cx, fx)
    }

    /// The same query asked again, which upstream answers with a fresh list from its top.
    fn reflex_start<H: LibraryLike>(&mut self, label: &str, rail: &Rail, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> bool {
        let listing = H::listing(cx);
        let (Some(target), Some(sort)) = (self.address(cx), listing.sorts().get(listing.sort_index())) else { return false };
        let sort = QueryEdit::Sort { key: sort.key.clone(), desc: listing.sort_desc() };
        letters::start_at(target.sid, target.section, (label != rail.letters[0].0).then_some(label));
        self.store(target, LibraryWork::Commit { select: false, choice: false, query: Some(sort) }, fx);
        true
    }
}

#[cfg(test)]
#[path = "reflex_tests.rs"]
mod tests;
