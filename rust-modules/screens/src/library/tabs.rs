//! **Reflex: a library's three pages as tabs** ("For you", "Collections", "All films") at the left of
//! the header row, in place of upstream's library names, its two places and its crumb. The pages are
//! upstream's own: this module only says what the row holds and which page each tab is.
use super::*;
use super::toolbar::{COLLECTIONS, RECOMMENDED};
use plx_os::i18n::msg;
use plx_ui::page_header::{item, HeaderItem};

/// Are the header's tabs in place of upstream's crumb? Always on the Kids page, which has no library.
pub(super) fn on() -> bool {
    plx_appkit::own_layout::on() || plx_data::kids::asking().is_some()
}

/// The "All films" tab. The other two wear the elements their upstream controls had.
pub(super) const ALL: u32 = 12;

const TABS: [(u32, Listing); 3] =
    [(RECOMMENDED, Listing::Recommended), (COLLECTIONS, Listing::Collections), (ALL, Listing::All)];

pub(super) fn elem_at(i: usize) -> Option<u32> {
    TABS.get(i).map(|(elem, _)| *elem)
}

pub(super) fn elems() -> Vec<u32> {
    TABS.iter().filter(|(_, listing)| *listing != Listing::All || plx_data::kids::asking().is_none()).map(|(elem, _)| *elem).collect()
}

/// The page `elem` is the tab of, `None` for anything else and while the tabs are off.
pub(super) fn listing_of(elem: u32) -> Option<Listing> {
    TABS.iter().find(|(e, _)| on() && *e == elem).map(|(_, listing)| *listing)
}

pub(super) fn items(current: Listing, kind: SecKind) -> Vec<HeaderItem> {
    if let Some(tabs) = super::kids::tabs() { return tabs; }
    TABS.iter().map(|(_, listing)| HeaderItem {
        selected_plate: *listing == current,
        ..item(match (listing, kind) {
            (Listing::Recommended, _) => msg::reflex_library_for_you(),
            (Listing::Collections, _) => msg::library_header_collections(),
            (Listing::All, SecKind::Show) => msg::reflex_library_all_shows(),
            (Listing::All, _) => msg::reflex_library_all_films(),
        })
    }).collect()
}

/// Which library this is, opening the menu of the others. On the row only when there are others.
pub(super) fn library_control(name: String) -> HeaderItem {
    HeaderItem { fold_glyph: true, fold_quiet: true, a11y: Some("libraries"), ..item(name) }
}
