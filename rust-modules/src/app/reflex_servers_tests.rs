//! Reflex: the Servers page's three steps, walked by keys on the shared route rig ([`World`]).
use super::super::test_support::*;
use super::super::*;
use plx_data::browse::SecKind;
use plx_plex::plex::ServerId;
use plx_screens::servers::ServersScreen;
use plx_ui::reflex::OwnTab;

struct Off;
impl Drop for Off {
    fn drop(&mut self) {
        plx_appkit::own_layout::show(false);
        plx_data::kids::lock::load(None);
    }
}

fn press(w: &mut World, keys: &[Key]) {
    for key in keys {
        w.press(*key);
        w.settle(60);
    }
}

fn servers_page(w: &mut World) {
    show_page(&mut w.d, AppArg::Home);
    w.frames(40);
    nav_select_tab(&mut w.d, AppArg::Reflex(OwnTab::Servers));
    w.frames(60);
    assert!(w.on(&AppArg::Reflex(OwnTab::Servers)));
}

/// The server whose libraries the Servers page lists.
fn open(w: &World) -> Option<ServerId> {
    w.d.top_screen().and_then(|screen| screen.as_any()).and_then(|any| any.downcast_ref::<ServersScreen>())
        .expect("the Servers page is on top").open()
}

/// The library the store is on: its title, its type and whether it is a favourite.
fn library(w: &mut World) -> (String, SecKind, bool) {
    let rig = w.bridge.bridge();
    let directory = rig.browse_directory();
    let at = &directory.sections()[directory.current().expect("a library is on view")];
    (at.row.title.clone(), at.kind, at.row.pinned)
}

/// Every library that is not a favourite: (its server's row, its row there, title, type).
fn strangers(w: &mut World) -> Vec<(usize, usize, String, SecKind)> {
    let rig = w.bridge.bridge();
    let directory = rig.browse_directory();
    directory.sources().iter().enumerate().flat_map(|(server, (sid, _))| {
        directory.sections().iter().filter(move |library| library.sid == Some(*sid)).enumerate()
            .filter(|(_, library)| !library.row.pinned)
            .map(move |(nth, library)| (server, nth, library.row.title.clone(), library.kind)).collect::<Vec<_>>()
    }).collect()
}

fn open_library(w: &mut World, server: usize, nth: usize) -> (u32, u32) {
    press(w, &vec![Key::Down; server]);
    let on_server = w.elem().unwrap();
    press(w, &[Key::Ok]);
    assert!(open(w).is_some());
    press(w, &vec![Key::Down; nth]);
    let on_library = w.elem().unwrap();
    press(w, &[Key::Ok]);
    w.frames(60);
    assert!(w.on(&AppArg::Library), "OK on a library opens its grid");
    (on_server, on_library)
}

/// BACK climbs the grid's own regions first, as on every library page, then leaves.
fn back_off_the_library(w: &mut World) {
    for _ in 0..5 {
        if !w.d.top_arg().is_some_and(AppArg::is_library_family) { return; }
        press(w, &[Key::Back]);
    }
    panic!("BACK never left the library");
}

fn lit(w: &World) -> Option<u32> { w.d.nav.tabs.strip_selected }

#[test]
fn back_walks_the_grid_the_libraries_the_servers_then_home() {
    let _off = Off;
    plx_appkit::own_layout::show(true);
    let mut w = World::new("own-servers");
    servers_page(&mut w);
    let (server, nth, title, kind) = strangers(&mut w).into_iter().next().expect("premise: a library nobody favours");
    let (on_server, on_library) = open_library(&mut w, server, nth);
    assert_eq!(library(&mut w), (title, kind, false));
    assert_eq!(lit(&w), Some(OwnTab::Servers.key()), "still in Servers");

    back_off_the_library(&mut w);
    assert!(w.on(&AppArg::Reflex(OwnTab::Servers)) && open(&w).is_some());
    assert_eq!(w.elem(), Some(on_library), "on the library just left");
    press(&mut w, &[Key::Back]);
    assert_eq!((open(&w), w.elem()), (None, Some(on_server)), "on the server just left");
    press(&mut w, &[Key::Back]);
    assert!(w.on(&AppArg::Home));
}

#[test]
fn a_librarys_other_tabs_stay_over_the_servers_page() {
    let _off = Off;
    plx_appkit::own_layout::show(true);
    let mut w = World::new("own-servers-tabs");
    servers_page(&mut w);
    let (_, on_library) = open_library(&mut w, 0, 0);
    let section = library_key(&mut w);
    let ask = |w: &mut World, listing| {
        let ret = w.d.return_state();
        let request = plx_screens::registry::LibraryReq::OpenListing { listing, section };
        assert!(crate::app::content::library_navigation(&mut w.d, &mut w.bridge.bridge(), &request, ret).is_none());
        w.frames(60);
    };
    ask(&mut w, plx_screens::library::Listing::Recommended);
    assert!(w.on(&AppArg::LibraryRecommended { section }));
    ask(&mut w, plx_screens::library::Listing::Collections);
    assert!(w.on(&AppArg::LibraryCollections { section }));
    assert_eq!(lit(&w), Some(OwnTab::Servers.key()));
    back_off_the_library(&mut w);
    assert_eq!((open(&w).is_some(), w.elem()), (true, Some(on_library)));
}

fn library_key(w: &mut World) -> u32 {
    let rig = w.bridge.bridge();
    let directory = rig.browse_directory();
    directory.sections()[directory.current().unwrap()].key as u32
}

#[test]
fn the_type_tab_shows_its_own_library_and_not_the_one_visited() {
    let _off = Off;
    plx_appkit::own_layout::show(true);
    let mut w = World::new("own-servers-tab-off");
    servers_page(&mut w);
    let (server, nth, _, kind) = strangers(&mut w).into_iter().find(|s| s.3 != SecKind::Video).expect("premise");
    let tab = if kind == SecKind::Movie { HomeTab::Movies } else { HomeTab::Shows };
    open_library(&mut w, server, nth);
    let ret = w.d.return_state();
    crate::app::content::library_navigation(&mut w.d, &mut w.bridge.bridge(), &plx_screens::registry::LibraryReq::Tab(tab), ret);
    w.frames(90);
    assert!(w.d.top_arg().is_some_and(AppArg::is_library_family));
    let (_, now, favourite) = library(&mut w);
    assert_eq!((now, favourite), (kind, true));
    assert_ne!(lit(&w), Some(OwnTab::Servers.key()));
}

/// The PIN stands between Kids and the servers: the icon asks for it, and a library opened by any other
/// road is left for Kids again.
#[test]
fn the_kids_pin_is_asked_and_no_library_gets_round_it() {
    use plx_data::kids::lock;
    let _off = Off;
    plx_appkit::own_layout::show(true);
    let mut w = World::new("own-servers-kids");
    servers_page(&mut w);
    open_library(&mut w, 0, 0);
    lock::load(Some(br#"{"pin":"1234","inside":true}"#));
    w.frames(90);
    assert!(w.on(&AppArg::Reflex(OwnTab::Kids)), "a library open over Servers is no way out");

    nav_select_tab(&mut w.d, AppArg::Reflex(OwnTab::Servers));
    w.frames(90);
    assert!(w.on(&AppArg::Reflex(OwnTab::Kids)));

    for _ in 0..12 {
        if w.elem() == Some(OwnTab::Kids.key()) { break; }
        press(&mut w, &[Key::Up]);
    }
    for _ in 0..8 {
        if w.elem() == Some(OwnTab::Servers.key()) { break; }
        press(&mut w, &[Key::Right]);
    }
    assert_eq!(w.elem(), Some(OwnTab::Servers.key()), "premise: the icon is reached from Kids");
    press(&mut w, &[Key::Ok]);
    w.frames(60);
    assert!(w.on(&AppArg::Reflex(OwnTab::Kids)), "the icon asks for the PIN");
    assert!(lock::holds());
    for digit in b"1234" {
        let mut down = script_key(Key::Other, plx_machine::machine::Tick::default());
        for ev in &mut down {
            if let plx_machine::machine::InputKind::Key { sym, .. } = &mut ev.kind { *sym = u32::from(*digit); }
        }
        w.step(down);
    }
    w.frames(60);
    assert!(w.on(&AppArg::Reflex(OwnTab::Servers)), "and the PIN opens the page it was asked for");
}
