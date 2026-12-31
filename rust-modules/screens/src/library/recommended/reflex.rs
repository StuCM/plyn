//! Reflex: the Recommended page under a library's tabs, in place of upstream's crumb.
use super::*;
use crate::library::Listing;

/// Is `elem` one of the header row's own stops, the crumb's root or a tab?
pub(super) fn header_elem(elem: u32) -> bool {
    elem == CRUMB_ELEM || tabs::listing_of(elem).is_some()
}

pub(super) fn header(measure: &dyn plx_machine::machine::Measure) -> HeaderRow {
    let page = PageHeader::new(PageHeaderSpec { left: tabs::items(Listing::Recommended), ..Default::default() }, &[], measure);
    let layout = page.layout(SCR_W, measure);
    let stops = tabs::elems().into_iter().enumerate().map(|(i, elem)| (elem, i)).collect();
    HeaderRow::new(page, layout, stops)
}

impl RecommendedScreen {
    /// The size of [`Self::draw_beside_title`]'s line.
    pub(in crate::library) const BESIDE_TITLE: i32 = 44;

    /// A press on `elem`, if it is a tab: another tab asks for its page, this page's own does nothing.
    pub(super) fn reflex_tab<H: LibraryLike>(&self, elem: u32, fx: &mut Effects<'_, H>) -> bool {
        let Some(listing) = tabs::listing_of(elem) else { return false };
        let section = self.section.as_ref().filter(|_| listing != Listing::Recommended).and_then(|section| u32::try_from(section.key).ok());
        if let Some(section) = section {
            fx.push(Fx::App(AppFx::Library(LibraryReq::OpenListing { listing, section })));
        }
        true
    }

    /// A line at the right end of the title row, moving with it (the Kids page's greeting).
    pub(in crate::library) fn draw_beside_title<H: LibraryLike>(&self, f: &DrawFrame<'_, '_, H>, text: &std::ffi::CStr, ink: [f32; 4]) {
        f.painter.alpha(f.page_alpha).text(text.as_ptr(), SCR_W - MARGIN_X, CONTENT_TOP - self.scroll.pos, Self::BESIDE_TITLE, ink, 2, 1);
    }
}
