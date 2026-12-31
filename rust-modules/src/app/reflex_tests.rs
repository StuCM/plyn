//! Reflex: a library's three pages as tabs, walked by keys on the shared route rig ([`World`]).
use super::super::test_support::*;
use super::super::*;
use plx_ui::reflex::OwnTab;
use plx_screens::library::{LibraryScreen, RecommendedScreen};

/// The page on top and the header tab focus is on, by element.
fn at(w: &World) -> (&'static str, u32) {
    let any = w.focused_screen().and_then(|screen| screen.as_any());
    let page = match w.d.top_arg() {
        Some(AppArg::LibraryRecommended { .. }) => "recommended",
        Some(AppArg::LibraryCollections { .. }) => "collections",
        Some(AppArg::Library) => "browse",
        Some(AppArg::Home) => "home",
        _ => "other",
    };
    assert!(page == "home" || any.is_some_and(|any| any.is::<LibraryScreen>() || any.is::<RecommendedScreen>()), "{page}");
    (page, w.elem().unwrap_or(u32::MAX))
}

fn press(w: &mut World, keys: &[Key]) {
    for key in keys {
        w.press(*key);
        w.settle(60);
    }
}

fn climb(w: &mut World) {
    for _ in 0..4 {
        if matches!(w.elem(), Some(RECOMMENDED | COLLECTIONS | BROWSE)) { return; }
        press(w, &[Key::Up]);
    }
    panic!("UP never reached the tabs: {:?}", w.elem());
}

const COLLECTIONS: u32 = 8;
const RECOMMENDED: u32 = 9;
const BROWSE: u32 = 12;

struct Off;
impl Drop for Off {
    fn drop(&mut self) { plx_appkit::own_layout::show(false); }
}

fn movies(w: &mut World) {
    show_page(&mut w.d, AppArg::Home);
    w.frames(40);
    nav_tab(&mut w.d, &mut w.bridge.bridge(), HomeTab::Movies, None, None);
    w.frames(90);
}

#[test]
fn a_library_opens_on_recommended_and_every_tab_reaches_the_other_two() {
    let _off = Off;
    plx_appkit::own_layout::show(true);
    let mut w = World::new("own-tabs");
    movies(&mut w);
    assert_eq!(at(&w).0, "recommended", "nothing chosen yet");

    climb(&mut w);
    press(&mut w, &[Key::Left, Key::Left]);
    assert_eq!(at(&w), ("recommended", RECOMMENDED));
    press(&mut w, &[Key::Right, Key::Ok]);
    assert_eq!(at(&w).0, "collections");
    climb(&mut w);
    press(&mut w, &[Key::Left, Key::Left, Key::Right, Key::Right, Key::Ok]);
    assert_eq!(at(&w).0, "browse");
    climb(&mut w);
    press(&mut w, &[Key::Left, Key::Left, Key::Left, Key::Ok]);
    assert_eq!(at(&w).0, "recommended");
    climb(&mut w);
    press(&mut w, &[Key::Left, Key::Left, Key::Right, Key::Right, Key::Ok]);
    assert_eq!(at(&w).0, "browse", "straight from the first tab to the last");
}

#[test]
fn back_leaves_every_tab_for_home() {
    let _off = Off;
    plx_appkit::own_layout::show(true);
    for (n, rights) in [0, 1, 2].into_iter().enumerate() {
        let mut w = World::new(&format!("own-tabs-back-{n}"));
        movies(&mut w);
        if rights > 0 {
            climb(&mut w);
            press(&mut w, &[Key::Left, Key::Left]);
            for _ in 0..rights { press(&mut w, &[Key::Right]); }
            press(&mut w, &[Key::Ok]);
        }
        let from = at(&w).0;
        for _ in 0..4 {
            if at(&w).0 == "home" { break; }
            assert_eq!(at(&w).0, from, "BACK never passes through another tab");
            press(&mut w, &[Key::Back]);
        }
        assert_eq!(at(&w).0, "home", "from {from}");
    }
}

#[test]
fn the_top_bar_holds_only_its_own_destinations() {
    let _off = Off;
    plx_appkit::own_layout::show(true);
    let mut w = World::new("own-bar");
    movies(&mut w);
    let base = plx_ui::dispatch::STRIP_BASE;
    let strip: Vec<u32> = w.d.nav.tabs.strip.iter().map(|member| member.elem).collect();
    assert_eq!(strip, vec![base + 4, base, plx_ui::widgets::TAB_KEY_MOVIES, plx_ui::widgets::TAB_KEY_SHOWS,
        OwnTab::Kids.key(), OwnTab::Discover.key(),
        plx_ui::widgets::TAB_KEY_WATCHLIST, base + 3, OwnTab::Servers.key()]);
}

struct NoPin;
impl Drop for NoPin { fn drop(&mut self) { plx_data::kids::lock::load(None); } }

/// However the app got off the Kids page (a restart opens Home), a child kept in goes back to it.
#[test]
fn a_child_kept_in_is_brought_back_to_kids() {
    use plx_data::kids::lock;
    let (_off, _no_pin) = (Off, NoPin);
    plx_appkit::own_layout::show(true);
    let mut w = World::new("own-kids-lock");
    lock::load(Some(br#"{"pin":"1234","inside":true}"#));
    movies(&mut w);
    assert!(matches!(w.d.top_arg(), Some(AppArg::Reflex(OwnTab::Kids))));
    lock::leave();
    movies(&mut w);
    assert_eq!(at(&w).0, "recommended", "out with the PIN is out");
    nav_select_tab(&mut w.d, AppArg::Reflex(OwnTab::Kids));
    w.frames(60);
    assert!(lock::holds(), "and coming back closes it again");
}

/// Upstream grades its own bar pages for this over `every_route()`: ours are held to it here.
#[test]
fn each_page_of_ours_publishes_the_strip_and_owns_the_pointer() {
    use plx_machine::machine::Tick;
    let _guard = plx_base::testlock::serial();
    let _off = Off;
    plx_appkit::own_layout::show(true);
    for tab in OwnTab::ALL {
        let mut d = Dispatcher::<AppHost>::new();
        let mut owner = crate::app::runtime_owners::Harness::new(|| 0);
        let mut rig = owner.bridge();
        let at = |n: u32| Tick { ms: n * 16, dt_us: 16_667 };
        super::super::test_support::frame(&mut d, &mut rig, AppArg::Reflex(tab), at(0), vec![]);
        for n in 1..4 { super::super::frame(&mut d, &mut rig, at(n), vec![]); }
        assert!(wears_tab_bar(&AppArg::Reflex(tab)) && owns_input(&d), "{tab:?}");
        assert_eq!(d.nav.tabs.strip_selected, Some(tab.key()), "{tab:?}: its own pill is the lit one");
    }
}
