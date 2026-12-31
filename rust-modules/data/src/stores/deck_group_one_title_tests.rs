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

fn held(row: CwItem) -> Held {
    let mut held = Held::default();
    let mut lane = Lane::default();
    lane.rows = vec![row];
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
