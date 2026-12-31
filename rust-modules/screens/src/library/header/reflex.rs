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
            if let Some(readout) = self.filtered_readout(cx) {
                right.push(HeaderItem { label: readout, readout: true, ..Default::default() });
            }
            let directory = H::directory(cx);
            if let Some(view) = self.view_section(cx) {
                let kind = directory.sections()[view].kind;
                self.folded = directory.favorite_sections_for(view).filter(|(_, section)| section.kind == kind)
                    .filter_map(|(index, _)| u32::try_from(index).ok()).collect();
                if self.folded.len() > 1 {
                    right.push(tabs::library_control(self.library_label(view, cx)));
                    right.push(divider());
                }
            }
            right.push(HeaderItem::sort_control(plx_os::i18n::msg::library_header_sort_filter(), sort));
        }
        let page = PageHeader::new(PageHeaderSpec { left: tabs::items(self.listing, self.kind), right, ..Default::default() }, &[], cx.measure);
        let layout = page.layout(SCR_W, cx.measure);
        self.header_row(page, layout)
    }
}
