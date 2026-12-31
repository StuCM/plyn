use super::*;

fn film(server: u16, rk: &str, guid: u8, rating: &str, added: i64) -> PmsMovie {
    PmsMovie { sid: ServerId::from_raw(server), rk: rk.into(), title: rk.into(), guid: Some([guid; 12]), rating: rating.into(),
        added_at: Some(added), ..PmsMovie::default() }
}

fn library() -> Library {
    let sid = plx_plex::plex::register_for_test("kids", "127.0.0.1", 9, "synthetic", "cid");
    let client = plx_plex::plex::client_for(sid).expect("just registered");
    Library { sid, key: 1, show: false, client, at: ClientKey::of(client) }
}

fn rks(shelf: &Shelf) -> Vec<&str> {
    shelf.items.iter().map(|m| m.rk.as_str()).collect()
}

#[test]
fn only_a_listed_rating_is_for_kids() {
    for rating in ["U", "PG", "gb/U", "TV-Y7"] { assert!(allowed(&film(0, "a", 1, rating, 0)), "{rating}"); }
    for rating in ["", "12", "12A", "15", "18", "PG-13", "TV-PG", "TV-14", "R", "NR", "gb/12A", "u"] {
        assert!(!allowed(&film(0, "a", 1, rating, 0)), "{rating}");
    }
}

#[test]
fn a_row_is_newest_first_with_each_title_once() {
    crate::one_title::show(true);
    let kept = fold(vec![film(0, "old", 1, "U", 1), film(0, "both", 2, "U", 5), film(1, "both-too", 2, "U", 9)]);
    crate::one_title::show(false);
    assert_eq!(kept.iter().map(|m| m.rk.as_str()).collect::<Vec<_>>(), ["both-too", "old"]);
}

#[test]
fn asking_ends_with_the_call_it_was_for() {
    assert_eq!(asking(), None);
    {
        let _outer = Asking::on(Tab::Watch);
        { let _inner = Asking::on(Tab::Collections); assert_eq!(asking(), Some(Tab::Collections)); }
        assert_eq!(asking(), Some(Tab::Watch));
    }
    assert_eq!(asking(), None);
}

#[test]
fn a_tab_is_read_once_when_opened_and_again_only_when_it_is_old() {
    let _guard = plx_base::testlock::serial();
    let home = crate::pms::HubsSnapshot::empty_for_test();
    let mut kids = Kids::default();
    let library = library();
    let ask = || vec![library.clone()];
    assert!(kids.pump(None, 0, || panic!("the page is shut"), home.view()).1.is_none());
    let (_, job) = kids.pump(Some(Tab::Watch), 0, ask, home.view());
    assert!(kids.pump(Some(Tab::Watch), 10, ask, home.view()).1.is_none(), "one read at a time");
    assert!(kids.snapshot(Tab::Watch).view().shelves().is_empty());
    job.expect("a first read").answer(Some(vec![("kids.films", vec![film(0, "a", 1, "U", 1)]), ("kids.shows", Vec::new())]));
    let (changed, job) = kids.pump(Some(Tab::Watch), 20, ask, home.view());
    assert!(changed && job.is_none());
    let shown = kids.snapshot(Tab::Watch).view();
    assert_eq!(shown.shelves().iter().map(rks).collect::<Vec<_>>(), [["a"]], "a row with nothing in it is left out");
    assert!(kids.pump(Some(Tab::Watch), KEEP_MS - 1, ask, home.view()).1.is_none());
    assert!(kids.pump(Some(Tab::Watch), KEEP_MS, ask, home.view()).1.is_some());
}

#[test]
fn a_read_nobody_answered_is_tried_again_and_keeps_the_rows() {
    let _guard = plx_base::testlock::serial();
    let home = crate::pms::HubsSnapshot::empty_for_test();
    let mut kids = Kids::default();
    let library = library();
    let ask = || vec![library.clone()];
    kids.pump(Some(Tab::Watch), 0, ask, home.view()).1.unwrap().answer(Some(vec![("kids.films", vec![film(0, "a", 1, "U", 1)])]));
    kids.pump(Some(Tab::Watch), 1, ask, home.view());
    kids.pump(Some(Tab::Watch), KEEP_MS, ask, home.view()).1.unwrap().refuse();
    assert!(kids.pump(Some(Tab::Watch), KEEP_MS + 1, ask, home.view()).1.is_none());
    assert_eq!(kids.snapshot(Tab::Watch).view().shelves().len(), 1);
    assert!(kids.pump(Some(Tab::Watch), KEEP_MS + RETRY_MS, ask, home.view()).1.is_some());
}

/// A profile switch changes the client's credential in place: the rows it brought go with it, and a
/// read still out for the old one lands nowhere.
#[test]
fn another_profile_starts_over() {
    let _guard = plx_base::testlock::serial();
    let home = crate::pms::HubsSnapshot::empty_for_test();
    let mut kids = Kids::default();
    let library = library();
    let old = kids.pump(Some(Tab::Watch), 0, || vec![library.clone()], home.view()).1.unwrap();
    let mut moved = library.clone();
    moved.at.token += 1;
    assert!(newest(&moved, None).is_none(), "and a worker asks nothing under another credential");
    assert!(kids.pump(Some(Tab::Watch), 1, || vec![moved.clone()], home.view()).1.is_some());
    old.answer(Some(vec![("kids.films", vec![film(0, "a", 1, "U", 1)])]));
    kids.pump(Some(Tab::Watch), 2, || vec![moved.clone()], home.view());
    assert!(kids.snapshot(Tab::Watch).view().shelves().is_empty());
}
