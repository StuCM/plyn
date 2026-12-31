//! Reflex: the Library and Collections pages' header row with a library's three pages as tabs.
use super::*;

impl LibraryScreen {
    /// The row of either page as tabs, then the library's name when there are others, then Sort.
    pub(super) fn reflex_header<H: LibraryLike>(&mut self, cx: &Cx<'_, H>) -> HeaderRow {
        self.libraries.clear();
        self.folded.clear();
        let mut right = Vec::new();
        let sort = self.sort_value(cx);
        if self.listing == Listing::Collections {
            let declared = if self.listed == plx_data::browse::LibraryType::Collections { H::listing(cx).sorts().len() } else { 0 };
            self.collections_sort = crate::library::collections_page::sort_visible(declared);
            if self.collections_sort { right.push(HeaderItem::sort_control(plx_os::i18n::msg::browse_library_sort(), sort)); }
        } else {
            let (planned, together, from) = self.reflex_together(cx);
            if let Some(from) = from {
                right.push(HeaderItem { label: plx_os::i18n::msg::reflex_library_from(&from), readout: true, ..Default::default() });
            }
            if let Some(readout) = self.filtered_readout(cx).filter(|_| !planned && !together) {
                right.push(HeaderItem { label: readout, readout: true, ..Default::default() });
            }
            let directory = H::directory(cx);
            if let Some(view) = self.view_section(cx) {
                let kind = directory.sections()[view].kind;
                self.folded = directory.favorite_sections_for(view).filter(|(_, section)| section.kind == kind)
                    .filter_map(|(index, _)| u32::try_from(index).ok()).collect();
                if self.folded.len() > 1 {
                    right.push(tabs::library_control(if planned { plx_os::i18n::msg::reflex_library_all().to_owned() } else { self.library_label(view, cx) }));
                    right.push(divider());
                }
            }
            right.push(HeaderItem::sort_control(plx_os::i18n::msg::library_header_sort_filter(), sort));
        }
        let page = PageHeader::new(PageHeaderSpec { left: tabs::items(self.listing), right, ..Default::default() }, &[], cx.measure);
        let layout = page.layout(SCR_W, cx.measure);
        self.header_row(page, layout)
    }

    /// Is this library's grid to be the one of all of them, is it now, and
    /// at which letter does it start?
    pub(super) fn reflex_together<H: LibraryLike>(&self, cx: &Cx<'_, H>) -> (bool, bool, Option<String>) {
        let section = self.view_section(cx).and_then(|index| H::directory(cx).sections().get(index));
        let planned = self.listing == Listing::All && self.listed == plx_data::browse::LibraryType::Primary
            && section.and_then(|s| Some((s.sid?, s.key))).is_some_and(|(sid, key)| plx_data::browse::reflex::planned(sid, key));
        let listing = H::listing(cx);
        (planned, listing.reflex_together(), listing.reflex_rail().and_then(|rail| rail.from.clone()))
    }

    /// The header's word for the letter the list starts at, or nothing.
    pub(in crate::library) fn reflex_from(&self) -> String {
        self.header.row().filter(|_| tabs::on()).and_then(|row| row.page.spec().right.iter().find(|item| item.readout))
            .map_or_else(String::new, |item| item.label.clone())
    }

    /// The capsule over a scrolled grid of several libraries: which title focus is on, counted from one,
    /// in place of a size nobody knows yet, and the letter it is counted from when not the first.
    pub(in crate::library) fn reflex_capsule<'a, H: LibraryLike>(
        &self, from: &'a str, name: Option<(&'a str, &'a str, &'a str)>, total: i64, f: &DrawFrame<'_, '_, H>,
    ) -> (Option<(&'a str, &'a str, &'a str)>, i64) {
        if name.is_none() || !self.reflex_together(f.cx).1 { return (name, total); }
        let at = f.focus.current.filter(|key| key.entry == self.entry).and_then(|key| self.pair.detail.index_of(key.elem));
        (Some((plx_os::i18n::msg::reflex_library_all(), "", from)), at.map_or(1, |at| at as i64 + 1))
    }
}
