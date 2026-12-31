use super::*;
use std::sync::Arc;

fn film(slot: u16, rk: &str, viewed: i64) -> CwItem {
    CwItem {
        last_viewed_at: viewed,
        position: 0,
        m: Arc::new(PmsMovie {
            sid: ServerId::from_raw(slot), rk: rk.into(), guid: Some([7; 12]),
            part: "/library/parts/1/file.mkv".into(), ..PmsMovie::default()
        }),
    }
}

fn held(row: CwItem) -> Held { held_all(vec![row]) }

fn held_all(rows: Vec<CwItem>) -> Held {
    let mut held = Held::default();
    let mut lane = Lane::default();
    lane.rows = rows;
    lane.placed = true;
    held.feed(&lane, &[]);
    held
}

/// With its switch on, a film groups by its own id as a show does.
#[test]
fn a_film_two_servers_list_is_one_tile_while_titles_fold() {
    crate::one_title::show(true);
    let (own, theirs) = (film(0, "own", 5), film(1, "theirs", 9));
    let (a, b) = (held(own.clone()), held(theirs.clone()));
    let roster = [Source { held: &a, eligible: true }, Source { held: &b, eligible: true }];
    let shown: Vec<String> = present(vec![((), &theirs), ((), &own)], &roster, &[]).into_iter().map(|(_, c)| c.m.rk.clone()).collect();
    crate::one_title::show(false);
    assert_eq!(shown, ["own"]);
}

/// One server lists the film from two libraries, and a third time as another edition in the first.
#[test]
fn one_servers_libraries_are_one_tile_and_an_edition_keeps_its_own() {
    let of = |rk: &str, viewed, sec| {
        let mut card = film(0, rk, viewed);
        Arc::make_mut(&mut card.m).sec = sec;
        card
    };
    let rows = vec![of("hd", 9, 1), of("4k", 7, 2), of("cut", 5, 1)];
    let shown = |on| {
        crate::one_title::show(on);
        let a = held_all(rows.clone());
        let roster = [Source { held: &a, eligible: true }];
        let shown: Vec<String> = present(rows.iter().map(|r| ((), r)).collect(), &roster, &[]).into_iter().map(|(_, c)| c.m.rk.clone()).collect();
        crate::one_title::show(false);
        shown
    };
    assert_eq!(shown(false).len(), 3);
    assert_eq!(shown(true), ["hd", "cut"]);
}
