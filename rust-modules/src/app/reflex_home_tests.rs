//! Reflex: its Home page walked by keys on the shared route rig ([`World`]).
use super::super::test_support::*;
use super::super::*;

struct Off;
impl Drop for Off {
    fn drop(&mut self) { plx_appkit::own_layout::show(false); }
}

fn press(w: &mut World, keys: &[Key]) {
    for key in keys {
        w.press(*key);
        w.settle(60);
    }
}

fn cell(w: &World) -> Option<(usize, usize)> { w.home_card().0 }

#[test]
fn home_opens_on_its_first_tile_and_the_bar_is_one_press_above() {
    let _off = Off;
    plx_appkit::own_layout::show(true);
    let mut w = World::home_grid("own-home", 3, 6);
    assert_eq!(cell(&w), Some((0, 0)));
    press(&mut w, &[Key::Right, Key::Right, Key::Down]);
    assert_eq!(cell(&w).map(|(row, _)| row), Some(1));
    press(&mut w, &[Key::Up, Key::Up]);
    assert!(w.on_nav(), "no billboard between the first row and the bar");
    press(&mut w, &[Key::Down]);
    assert_eq!(cell(&w).map(|(row, _)| row), Some(0));
    press(&mut w, &[Key::Down, Key::Down, Key::Back]);
    assert_eq!(cell(&w).map(|(row, _)| row), Some(0), "BACK climbs to the first row");
    assert!(w.on(&AppArg::Home));
}

#[test]
fn a_title_opened_from_home_comes_back_to_its_tile_and_its_place() {
    let _off = Off;
    plx_appkit::own_layout::show(true);
    let mut w = World::home_grid("own-home-back", 3, 6);
    press(&mut w, &[Key::Down, Key::Down, Key::Right, Key::Right]);
    let (at, y) = (w.home_card(), w.focused_top());
    press(&mut w, &[Key::Ok]);
    assert!(matches!(w.d.top_arg(), Some(AppArg::Content(_))), "{:?}", w.d.top_arg().is_some());
    press(&mut w, &[Key::Back]);
    assert_eq!(w.home_card(), at);
    assert!((w.focused_top() - y).abs() < 1.0, "the row rests where it did");
}

impl World {
    /// Where the focused Home tile is drawn.
    fn focused_top(&self) -> f32 {
        self.with_home(|home, cx, focus| home.focused_rect::<AppHost>(focus, cx, plx_ui::screen::At::Drawn)).flatten().expect("a tile").y
    }
}
