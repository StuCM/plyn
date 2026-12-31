//! **Reflex: what the app does for the pages this fork adds**, a child of the bridge so that it reads the
//! bridge's own state and no field of upstream's changes who may see it. Upstream's files only call in.
use super::{AppHost, AppViews, Bridge};
use crate::app::chrome::Pill;
use plx_machine::machine::{MachineId, NavOp};
use plx_plex::plex::{MediaId, ServerId};
use plx_screens::library::Listing;
use plx_screens::registry::{AppArg, PageMemory};
use plx_ui::dispatch::Dispatcher;
use plx_ui::reflex::OwnTab;
use plx_ui::widgets::{self, TabFace};

#[path = "reflex/kids.rs"]
pub(in crate::app) mod kids;

type Return = plx_ui::screen::ReturnState<u32, PageMemory>;

/// What the pages hold between frames.
#[derive(Default)]
pub(crate) struct Held {
    kids: plx_data::kids::Kids,
}

/// The rows a page of ours answers a library page's question with, while it is the one asking.
pub(super) fn section_hubs<'a>(views: &AppViews<'a>) -> Option<plx_data::stores::browse::HubsView<'a>> {
    plx_data::kids::asking().map(|tab| views.reflex.kids.snapshot(tab).view())
}

/// The strip: upstream's Home and type pills less Videos, then ours, the Watchlist and Search.
pub(in crate::app) fn strip(mut keys: Vec<u32>) -> Vec<u32> {
    keys.retain(|key| *key != widgets::TAB_KEY_VIDEOS);
    keys.extend([OwnTab::Kids.key(), OwnTab::Discover.key(), widgets::TAB_KEY_WATCHLIST, widgets::TAB_KEY_SEARCH]);
    keys
}

pub(in crate::app) fn pill(key: u32) -> Pill {
    OwnTab::of_key(key).map_or(Pill::Home, Pill::Reflex)
}

pub(in crate::app) fn face(key: u32) -> TabFace {
    TabFace::Label(OwnTab::of_key(key).map(plx_screens::registry::reflex::label).unwrap_or_default())
}

/// A row of the film page's Quality list, reported through upstream's Select Version message. False: `media`
/// is one of the server's own files, for upstream to remember.
pub(in crate::app) fn pick_size(bridge: &mut Bridge<'_>, sid: ServerId, rk: &str, media: MediaId) -> bool {
    let Some(size) = plx_appkit::quality_list::size_of(media) else { return false };
    let picked = bridge.metadata_view().current().filter(|d| d.play_rk() == rk)
        .and_then(|d| plx_media::route::film_rows(d).0.into_iter().filter_map(|r| r.choice()).find(|c| c.size == size));
    if let Some(choice) = picked {
        plx_media::route::choose_film_quality(sid, rk, choice);
    }
    true
}

/// A library's tab pressed on a page over the grid: Browse uncovers the grid, another tab takes the page's
/// place. Gives `ret` back when the press is upstream's to answer.
pub(in crate::app) fn open_tab(
    d: &mut Dispatcher<AppHost>, listing: Listing, section: u32, ret: Return,
) -> Option<Return> {
    let on_tab = plx_appkit::own_layout::on()
        && matches!(d.top_arg(), Some(AppArg::LibraryCollections { .. } | AppArg::LibraryRecommended { .. }));
    if !on_tab { return Some(ret); }
    let child = match listing {
        Listing::All => { super::nav_pop_with_return(d, ret); return None; }
        Listing::Collections => AppArg::LibraryCollections { section },
        Listing::Recommended => AppArg::LibraryRecommended { section },
    };
    d.request_with_return(MachineId::Nav, NavOp::SelectTabWithChild { tab: AppArg::Library, child }, ret);
    None
}

/// `/tmp/plxnative-discover-page`, `/tmp/plxnative-kids-page`: boot straight onto that page.
pub(crate) fn boot_page(d: &mut Dispatcher<AppHost>) {
    let asked = if plx_base::devtrig::flag("discover-page") {
        OwnTab::Discover
    } else if plx_base::devtrig::flag("kids-page") {
        OwnTab::Kids
    } else {
        return;
    };
    super::nav_select_tab(d, AppArg::Reflex(asked));
}

#[cfg(test)]
#[path = "reflex_tests.rs"]
mod tests;
#[cfg(test)]
#[path = "reflex_home_tests.rs"]
mod home_tests;
