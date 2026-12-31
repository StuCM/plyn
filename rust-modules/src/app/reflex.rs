//! **Reflex: what the app does for the pages this fork adds**, a child of the bridge so that it reads the
//! bridge's own state and no field of upstream's changes who may see it. Upstream's files only call in.
use super::{AppHost, AppViews, Bridge};
use crate::app::chrome::Pill;
use plx_data::stores::browse::BrowseCmd;
use plx_machine::machine::{EntryId, MachineId, NavOp};
use plx_plex::plex::{MediaId, ServerId};
use plx_screens::library::Listing;
use plx_screens::registry::{AppArg, HomeTab, LibraryReq, PageMemory};
use plx_ui::containers::Navigation;
use plx_ui::dispatch::Dispatcher;
use plx_ui::icons::Icon;
use plx_ui::reflex::OwnTab;
use plx_ui::widgets::{self, TabFace};

#[path = "reflex/kids.rs"]
pub(in crate::app) mod kids;
#[path = "reflex/lists.rs"]
mod lists;
#[path = "reflex/together.rs"]
mod together;

type Return = plx_ui::screen::ReturnState<u32, PageMemory>;

/// What the pages hold between frames.
#[derive(Default)]
pub(crate) struct Held {
    kids: plx_data::kids::Kids,
    lists: plx_data::plex_lists::Lists,
    together: together::Together,
}

/// Run a page's read on a worker; one that cannot start is told so.
fn on_worker<J: Send + 'static>(name: &'static str, job: J, run: fn(J), refuse: fn(J)) {
    let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(job)));
    let taken = std::sync::Arc::clone(&slot);
    if !plx_base::task::spawn_small(name, move || if let Some(job) = taken.lock().unwrap_or_else(|e| e.into_inner()).take() { run(job) }) {
        if let Some(job) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() { refuse(job); }
    }
}

/// The rows a page of ours answers a library page's question with, while it is the one asking.
pub(super) fn section_hubs<'a>(views: &AppViews<'a>) -> Option<plx_data::stores::browse::HubsView<'a>> {
    plx_data::kids::asking().map(|tab| views.reflex.kids.snapshot(tab).view()).or_else(|| views.reflex.together.rows())
}

/// The strip: upstream's Home and type pills less Videos, then ours, the Watchlist and Search, and the
/// Servers icon at the far end.
pub(in crate::app) fn strip(mut keys: Vec<u32>) -> Vec<u32> {
    keys.retain(|key| *key != widgets::TAB_KEY_VIDEOS);
    keys.extend([OwnTab::Kids.key(), OwnTab::Discover.key(), widgets::TAB_KEY_WATCHLIST, widgets::TAB_KEY_SEARCH,
        OwnTab::Servers.key()]);
    keys
}

pub(in crate::app) fn pill(key: u32) -> Pill {
    OwnTab::of_key(key).map_or(Pill::Home, Pill::Reflex)
}

pub(in crate::app) fn face(key: u32) -> TabFace {
    if key == OwnTab::Servers.key() { return TabFace::Icon(Icon::Server); }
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

/// The Servers page a library was opened from, while it is on the stack.
fn servers(nav: &Navigation<AppHost>) -> Option<EntryId> {
    nav.tabs.stack.entries.iter().find(|page| page.arg == AppArg::Reflex(OwnTab::Servers)).map(|page| page.id)
}

/// The page whose pill the bar lights: a library opened from Servers is still in Servers, and Other Videos
/// has no pill of its own here.
pub(super) fn bar_route(d: &Dispatcher<AppHost>, route: &AppArg) -> AppArg {
    if route.is_library_family() && servers(&d.nav).is_some() { AppArg::Reflex(OwnTab::Servers) } else { route.clone() }
}

/// Is `dest` a library page on its way up over Servers? The capsule then stays where it is.
pub(super) fn opening_in_servers(rig: &Bridge<'_>, nav: &Navigation<AppHost>, dest: &AppArg) -> bool {
    dest.is_library_family() && rig.mounter.library_kind.is_none() && servers(nav).is_some()
}

/// A library opened from Servers stands over that page, not over Home: what opens it, and the moves off it
/// that upstream would answer by unwinding to Home. Gives `ret` back for everything else.
pub(in crate::app) fn over_servers(
    d: &mut Dispatcher<AppHost>, rig: &mut Bridge<'_>, request: &LibraryReq, ret: Return,
) -> Option<Return> {
    let Some(page) = servers(&d.nav) else { return Some(ret) };
    let library = d.top_arg().is_some_and(|top| top.is_library_family());
    let grid = d.top_arg() == Some(&AppArg::Library);
    let op = match request {
        LibraryReq::OpenListing { listing: Listing::All, .. } if !library => {
            // the grid is of the library the page has just selected, whatever its type
            rig.mounter.library_kind = None;
            rig.retained.library_commands.clear();
            NavOp::Push(AppArg::Library)
        }
        LibraryReq::OpenListing { listing: Listing::Collections, section } if library && !grid =>
            NavOp::Replace(AppArg::LibraryCollections { section: *section }),
        LibraryReq::OpenListing { listing: Listing::Recommended, section } if library && !grid =>
            NavOp::Replace(AppArg::LibraryRecommended { section: *section }),
        LibraryReq::BackToHome { .. } if library => NavOp::PopTo(page),
        LibraryReq::Tab(tab @ (HomeTab::Movies | HomeTab::Shows)) if library => {
            let kind = tab.section()?;
            // the tab shows its own library, not the one visited from here
            if let Some(epoch) = rig.retained.directory.view().epoch() {
                rig.browse_run(BrowseCmd::EndVisit { epoch, kind });
                rig.refresh_browse_directory();
            }
            let child = rig.remembered_library_child(kind).map(|(child, ..)| child);
            rig.enter_library(kind);
            rig.aim_library(kind);
            match child {
                Some(child) => NavOp::SelectTabWithChild { tab: AppArg::Library, child },
                None => NavOp::SelectTab(AppArg::Library),
            }
        }
        _ => return Some(ret),
    };
    d.request_with_return(MachineId::Nav, op, ret);
    None
}

/// `/tmp/plxnative-discover-page`, `-kids-page`, `-servers-page`: boot straight onto that page.
pub(crate) fn boot_page(d: &mut Dispatcher<AppHost>) {
    let asked = if plx_base::devtrig::flag("discover-page") {
        OwnTab::Discover
    } else if plx_base::devtrig::flag("kids-page") {
        OwnTab::Kids
    } else if plx_base::devtrig::flag("servers-page") {
        OwnTab::Servers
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
#[cfg(test)]
#[path = "reflex_kids_names_tests.rs"]
mod names_tests;
#[cfg(test)]
#[path = "reflex_servers_tests.rs"]
mod servers_tests;
#[cfg(test)]
#[path = "reflex_lists_tests.rs"]
mod lists_tests;
#[cfg(test)]
#[path = "reflex_together_tests.rs"]
mod together_tests;
