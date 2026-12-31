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
    let own = of(items, hubs);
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
        ("", vec!["film".to_string(), "film2".into()]),
        (NEXT_EPISODES, vec!["ep".into()]),
        (RECENT, vec!["both-too".into(), "old".into()]),
    ]);
}

#[test]
fn an_empty_row_is_left_out_and_nothing_at_all_leaves_upstreams_rows() {
    let (items, hubs) = catalog(&[(DECK_ID, vec![card(0, "ep", 3, 2, 0)])]);
    assert_eq!(rows(&items, &hubs), [(NEXT_EPISODES, vec!["ep".to_string()])]);
    let (items, hubs) = catalog(&[("home.playlists", vec![card(0, "list", 0, 9, 99)])]);
    assert!(rows(&items, &hubs).is_empty());
    assert!(of(&items, &hubs).is_none(), "off");
}
