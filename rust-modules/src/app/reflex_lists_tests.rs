//! Reflex: Plex's lists landing on Home while it is on screen, on the shared route rig ([`World`]).
use super::super::test_support::*;
use super::super::*;
use plx_data::plex_lists::{show_for_test, ListRow, Report};

struct Off;
impl Drop for Off {
    fn drop(&mut self) {
        plx_appkit::own_layout::show(false);
        plx_data::one_title::show(false);
        show_for_test(Vec::new(), Report::default());
    }
}

/// Publish the lists as a landing does.
fn land(w: &mut World, ids: &[&'static str]) {
    let card = |id: &str| std::sync::Arc::new(plx_data::pms::PmsMovie { rk: format!("{id}-1"), title: id.into(), ..Default::default() });
    show_for_test(ids.iter().map(|id| ListRow { id, title: (*id).into(), items: vec![card(id)] }).collect(), Report::default());
    w.bridge.bridge().stores.hubs.relist();
    w.settle(120);
}

#[test]
fn rows_that_land_under_the_reader_leave_focus_on_its_title() {
    let _off = Off;
    plx_appkit::own_layout::show(true);
    plx_data::one_title::show(true);
    let mut w = World::home_grid("own-lists", 3, 6);
    land(&mut w, &["reflex.trending.shows"]);
    for _ in 0..4 { w.press(Key::Down); w.settle(60); }
    let (Some((row, column)), title) = w.home_card() else { panic!("a tile") };
    assert_eq!(title.as_deref(), Some("reflex.trending.shows-1"));
    land(&mut w, &["reflex.top.films", "reflex.trending.films", "reflex.trending.shows"]);
    assert_eq!(w.home_card(), (Some((row + 2, column)), title), "the same title, two rows further down");
    for above in ["reflex.trending.films-1", "reflex.top.films-1"] {
        w.press(Key::Up);
        w.settle(60);
        assert_eq!(w.home_card().1.as_deref(), Some(above));
    }
    // its row goes from under it: focus is on a title that is there
    land(&mut w, &["reflex.trending.films"]);
    assert_eq!(w.home_card().1.as_deref(), Some("reflex.trending.films-1"));
}
