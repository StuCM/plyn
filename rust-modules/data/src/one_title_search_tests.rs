use super::*;
use crate::search::test_support::merge_favs;

/// With its switch on, a film two servers hold is one card, the first server's.
#[test]
fn one_film_on_two_servers_is_one_card_while_titles_fold() {
    let source = |slot: u16, titles: &[(&str, u8)]| {
        let mut items = Source::EMPTY.items;
        items[0] = titles.iter().map(|(title, guid)| Item::Media(crate::pms::PmsMovie {
            sid: ServerId::from_raw(slot), title: (*title).into(), guid: Some([*guid; 12]), ..Default::default()
        })).collect();
        Source { status: Status::Answered, items, ..Source::EMPTY }
    };
    let sources = [source(0, &[("Dune", 1), ("Heat", 2)]), source(1, &[("Dune", 1), ("Alien", 3)])];
    let drawn = |on: bool| {
        crate::one_title::show(on);
        let shelves = merge_favs(&sources);
        crate::one_title::show(false);
        shelves[0].items.iter().map(|it| (it.sid().raw(), it.title().to_string())).collect::<Vec<_>>()
    };
    assert_eq!(drawn(false).len(), 4, "upstream's: every copy");
    assert_eq!(drawn(true), [(0, "Dune".to_string()), (0, "Heat".to_string()), (1, "Alien".to_string())]);
}
