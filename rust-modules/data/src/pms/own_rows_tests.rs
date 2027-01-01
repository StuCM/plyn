use super::*;

fn card(server: u16, rk: &str, kind: i32, guid: u8, added: i64) -> Arc<PmsMovie> {
    Arc::new(PmsMovie { sid: ServerId::from_raw(server), rk: rk.into(), kind, guid: Some([guid; 12]), show_guid: Some([guid; 12]),
        season_index: 1, ep_index: 1, added_at: Some(added), ..PmsMovie::default() })
}

fn catalog(rows: &[(&str, Vec<Arc<PmsMovie>>)]) -> (Vec<Arc<PmsMovie>>, Vec<HubRow>) {
    let (mut items, mut hubs) = (Vec::new(), Vec::new());
    for (id, cards) in rows {
        hubs.push(HubRow { title: (*id).into(), hub_id: (*id).into(), key: String::new(), source: String::new(), total: 0,
            start: items.len(), len: cards.len(), offset: 0, more: *id == DECK_ID, landscape: false, epoch: 0 });
        items.extend(cards.iter().cloned());
    }
    (items, hubs)
}

fn rows(items: &[Arc<PmsMovie>], hubs: &[HubRow]) -> Vec<(&'static str, Vec<String>)> {
    crate::one_title::show(true);
    let own = of(items, hubs, &Default::default());
    crate::one_title::show(false);
    own.unwrap_or_default().iter().map(|row| (row.id, row.items.iter().map(|m| m.rk.clone()).collect())).collect()
}

#[test]
fn the_deck_splits_and_every_recently_added_is_one_row_newest_first() {
    let (items, hubs) = catalog(&[
        (DECK_ID, vec![card(0, "film", 0, 1, 0), card(0, "ep", 3, 2, 0), card(1, "film2", 0, 3, 0)]),
        ("home.movies.recent", vec![card(0, "old", 0, 4, 10), card(0, "both", 0, 5, 5)]),
        ("home.playlists", vec![card(0, "list", 0, 9, 99)]),
        ("home.movies.recent", vec![card(1, "both-too", 0, 5, 30), card(1, "", 0, 6, 40)]),
        ("home.videos.recent", vec![card(1, "holiday", 0, 7, 50)]),
    ]);
    assert_eq!(rows(&items, &hubs), [
        ("", vec!["ep".to_string()]),
        (FILMS, vec!["film".into(), "film2".into()]),
        (RECENT, vec!["both-too".into(), "old".into()]),
    ]);
}

#[test]
fn an_empty_row_is_left_out_and_nothing_at_all_leaves_upstreams_rows() {
    let (items, hubs) = catalog(&[(DECK_ID, vec![card(0, "ep", 3, 2, 0)])]);
    assert_eq!(rows(&items, &hubs), [("", vec!["ep".to_string()])]);
    let (items, hubs) = catalog(&[(DECK_ID, vec![card(0, "film", 0, 2, 0)])]);
    assert_eq!(rows(&items, &hubs), [(FILMS, vec!["film".to_string()])]);
    let (items, hubs) = catalog(&[("home.playlists", vec![card(0, "list", 0, 9, 99)])]);
    assert!(rows(&items, &hubs).is_empty());
    assert!(of(&items, &hubs, &Default::default()).is_none(), "off");
}

#[test]
fn plexs_lists_stand_between_the_deck_and_recently_added_and_never_alone() {
    let list = |id, cards: Vec<Arc<PmsMovie>>| crate::plex_lists::ListRow { id, title: id.into(), items: cards };
    crate::plex_lists::show_for_test(vec![list("reflex.top.films", vec![card(0, "top", 0, 1, 0)]),
        list("reflex.trending.films", vec![card(0, "film", 0, 2, 0), card(1, "t2", 0, 3, 0)])], Default::default());
    let mut played = (*card(0, "film", 0, 2, 0)).clone();
    played.resume_ms = 9;
    let (items, hubs) = catalog(&[(DECK_ID, vec![Arc::new(played), card(0, "ep", 3, 4, 0)]), ("home.movies.recent", vec![card(0, "new", 0, 5, 1)])]);
    crate::one_title::show(true);
    let own = of(&items, &hubs, &Default::default()).unwrap();
    let ledger = crate::viewledger::ViewLedger::default();
    ledger.record(&crate::viewstate::ViewAt::leaf(ServerId::from_raw(1), "t2"), crate::viewstate::ViewEdit::Watched(true));
    let marked = of(&items, &hubs, &ledger).unwrap();
    let alone = of(&[], &[], &ledger);
    crate::one_title::show(false);
    crate::plex_lists::show_for_test(Vec::new(), Default::default());
    assert_eq!(own.iter().map(|row| row.id).collect::<Vec<_>>(), ["", FILMS, "reflex.top.films", "reflex.trending.films", RECENT]);
    assert_eq!(own[3].items[0].resume_ms, 9, "a title Home already holds is the same tile");
    assert!(!own[3].items[1].watched && marked[3].items[1].watched, "a mark made since shows");
    assert!(alone.is_none(), "an empty Home stays an empty Home");
}

#[test]
fn a_landing_makes_the_rows_again_over_the_same_catalog() {
    let _guard = plx_base::testlock::serial();
    let mut store = crate::stores::hubs::HubsStore::default();
    store.seed_deck_home_for_test(2);
    let titles = |store: &crate::stores::hubs::HubsStore| {
        let snapshot = store.snapshot();
        let view = snapshot.view();
        (view.catalog_generation(), (0..view.hub_count()).map(|i| view.hub(i).unwrap().title.to_owned()).collect::<Vec<_>>())
    };
    let before = titles(&store);
    store.relist();
    assert!(titles(&store) == before, "upstream's rows are not ours to make again");
    crate::one_title::show(true);
    crate::plex_lists::show_for_test(vec![crate::plex_lists::ListRow { id: "reflex.trending.films", title: "T".into(), items: vec![card(0, "t", 0, 1, 0)] }], Default::default());
    store.relist();
    let with = titles(&store);
    crate::plex_lists::show_for_test(Vec::new(), Default::default());
    store.relist();
    let without = titles(&store);
    crate::one_title::show(false);
    assert!(with.1.contains(&"T".to_owned()) && !without.1.contains(&"T".to_owned()), "{with:?} {without:?}");
    assert!(before.0 != with.0 && with.0 != without.0);
}

/// Either half says there is more of the deck, and which of it this is.
#[test]
fn both_continue_watching_rows_are_the_deck_and_page_it() {
    let (items, mut hubs) = catalog(&[(DECK_ID, vec![card(0, "film", 0, 1, 0), card(0, "ep", 3, 2, 0)]), ("home.movies.recent", vec![card(0, "new", 0, 3, 1)])]);
    hubs[0].offset = 12;
    crate::one_title::show(true);
    let own = of(&items, &hubs, &Default::default()).unwrap();
    crate::one_title::show(false);
    let told: Vec<_> = own.iter().map(|row| row.hub(&hubs)).map(|hub| (hub.title, hub.source, hub.more, hub.offset)).collect();
    assert_eq!(told, [("Continue watching", "TV shows", true, 12), ("Continue watching", "Films", true, 12), ("Recently added", "", false, 0)]);
    assert!(matches!(own[0].hub(&hubs).identity, Some(HubIdentity::ContinueWatching)), "a show's tile outlives its episode");
}
