//! **Reflex: what each page this fork adds is** (`plx_ui::reflex::OwnTab`): its label and its mount.
//! The screens themselves are named in `registry.rs`, the one file that may (`ci/check-deps.sh`, `sibling`).
pub use super::library::Listing; // a request's field, for the screens that make it
use crate::registry::{AppArg, HomeLike, LibraryLike, PageMemory};
use plx_machine::machine::{EntryId, Host, InstanceId};
use plx_ui::reflex::OwnTab;
use plx_ui::screen::{ReturnState, Screen};

pub fn label(tab: OwnTab) -> String {
    match tab {
        OwnTab::Discover => plx_os::i18n::msg::reflex_tab_discover().into(),
        OwnTab::Kids => plx_os::i18n::msg::reflex_tab_kids().into(),
        OwnTab::Servers => plx_os::i18n::msg::reflex_tab_servers().into(),
    }
}

pub(crate) fn mount<H: Host<Arg = AppArg> + LibraryLike>(
    tab: OwnTab, id: InstanceId, entry: EntryId, ret: &ReturnState<u32, PageMemory>,
) -> Box<dyn Screen<H>> {
    match tab {
        OwnTab::Discover => Box::new(super::discover::DiscoverScreen::new(entry)),
        OwnTab::Kids => {
            let mut page = super::library::KidsScreen::new(entry, id);
            if let PageMemory::Library(memory) = &ret.memory { page.restore(memory); }
            Box::new(page)
        }
        OwnTab::Servers => Box::new(super::servers::ServersScreen::new(entry, ret.focus.map(|key| key.elem))),
    }
}

/// The Settings pages' two columns, clear of the bar, which a page of ours wears and those do not.
pub(crate) fn under_bar() -> plx_ui::route_screen::RouteLayout {
    let mut layout = plx_ui::route_screen::RouteLayout::screen();
    for column in [&mut layout.narrative, &mut layout.content] {
        column.y += plx_ui::theme::space::XL;
        column.h -= plx_ui::theme::space::XL;
    }
    layout
}

/// Home, while the own layout is on.
pub(crate) fn mount_home<H: Host<Arg = AppArg> + HomeLike>(
    id: InstanceId, entry: EntryId, ret: &ReturnState<u32, PageMemory>,
) -> Box<dyn Screen<H>> {
    let mut page = super::home::reflex::OwnHomeScreen::new(entry, id);
    if let PageMemory::Home(memory) = &ret.memory { page.restore(memory); }
    Box::new(page)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::registry::{every_page_arg, every_surface_arg, HomeTab};
    use plx_machine::machine::Chrome;
    use plx_ui::screen::ScreenArg;

    /// Every page mounts, conforms and answers to its own word.
    pub(crate) fn conform_every_page() -> plx_ui::a11y::Namespaces {
        OwnTab::ALL.into_iter().flat_map(|tab| {
            let answered = match tab {
                OwnTab::Discover => super::super::discover::tests::discover_conforms(),
                OwnTab::Kids => super::super::library::kids_conforms(),
                OwnTab::Servers => super::super::servers::tests::servers_conforms(),
            };
            assert_eq!(answered, [tab.word()]);
            answered
        }).collect()
    }

    #[test]
    fn every_page_conforms() {
        assert_eq!(conform_every_page().len(), OwnTab::ALL.len());
    }

    /// Upstream's censuses are of upstream's pages: these are held to the same rules here.
    #[test]
    fn a_page_of_ours_is_none_of_upstreams_and_wears_the_bar() {
        for tab in OwnTab::ALL {
            let page = AppArg::Reflex(tab);
            assert!(page.chrome() == Chrome::TabBar);
            assert_eq!(page.route_probe().word, tab.word());
            for other in every_page_arg().iter().chain(&every_surface_arg()) {
                assert!(!page.same_instance(other) && page.id() != other.id());
            }
            assert!(every_page_arg().iter().all(|other| other.route_probe().word != tab.word()));
            assert_eq!(HomeTab::from_strip_key(tab.key()), Some(HomeTab::Reflex(tab)));
            assert_eq!(HomeTab::Reflex(tab).section(), None);
            assert!(!HomeTab::ALL.contains(&HomeTab::Reflex(tab)));
        }
        assert!(!AppArg::Reflex(OwnTab::Discover).same_instance(&AppArg::Reflex(OwnTab::Kids)));
    }

    /// The pages' recorded fields. They are not in upstream's `SCREEN_SHAPES`, so a recording made on one
    /// of these pages is not refused when they change: move this with them, and take such recordings again.
    #[test]
    fn the_recorded_shapes_are_these() {
        assert_eq!([super::super::discover::DiscoverScreen::SHAPE, super::super::library::KidsScreen::SHAPE,
            super::super::servers::ServersScreen::SHAPE], [
            "DiscoverScreen{entry:u32,sel:u32}",
            "KidsScreen{tab:u32,pad:Option<{then:u32,typed:u32}>,page:RecommendedScreen}",
            "ServersScreen{entry:u32,open:Option<u32>,sel:u32}",
        ]);
    }
}
