use super::*;
use plx_plex::plex::ServerId;

fn film(sid: u16, guid: u8, added: i64) -> PmsMovie {
    PmsMovie { sid: ServerId::from_raw(sid), rk: format!("{sid}{guid}"), guid: Some([guid; 12]), title: format!("Film {guid}"),
        added_at: Some(added), ..Default::default() }
}

fn rows(sid: u16, revision: u64, rows: &[(&str, &str, Vec<PmsMovie>)]) -> ((ServerId, i64), HubsSnapshot) {
    let id = HubsId { epoch: 1, sid: ServerId::from_raw(sid), section: 1 };
    let shelves = rows.iter().map(|(id, title, items)| Shelf { id: (*id).into(), title: (*title).into(), total: 90, items: items.clone(), more: true, ..Default::default() }).collect();
    ((id.sid, 1), HubsSnapshot::of(shelves, id, revision))
}

fn waiting(sid: u16) -> ((ServerId, i64), HubsSnapshot) {
    ((ServerId::from_raw(sid), 1), HubsSnapshot::empty())
}

fn drawn(page: &Together) -> Vec<(String, Vec<String>)> {
    page.snapshot().view().shelves().iter().map(|s| (s.title.clone(), s.items.iter().map(|m| m.rk.clone()).collect())).collect()
}

fn list(rks: &[&str]) -> Vec<String> { rks.iter().map(|s| (*s).to_owned()).collect() }

struct Titles;
impl Titles { fn fold() -> Self { crate::one_title::show(true); Self } }
impl Drop for Titles { fn drop(&mut self) { crate::one_title::show(false); } }

#[test]
fn the_same_row_on_two_servers_is_one_and_each_title_is_in_it_once() {
    let _on = Titles::fold();
    let mut page = Together::default();
    let one = rows(0, 1, &[("movie.recentlyadded.1", "Recently Added", vec![film(0, 1, 50), film(0, 2, 30)]), ("movie.genre.1.12", "Comedy", vec![film(0, 3, 1)])]);
    let two = rows(1, 1, &[("movie.genre.4.77", "Horror", vec![film(1, 4, 1)]), ("movie.recentlyadded.4", "Newest films", vec![film(1, 5, 40), film(1, 1, 35)])]);
    assert!(page.look(&[one.clone(), two.clone()], 0));
    assert_eq!(drawn(&page), [("Recently Added".to_owned(), list(&["01", "15", "02"])), ("Comedy".into(), list(&["03"])), ("Horror".into(), list(&["14"]))]);
    assert!(page.snapshot().view().shelves().iter().all(|s| !s.more), "a merged row ends where it ends");
    assert!(!page.look(&[one, two], 16), "nothing new");
}

#[test]
fn a_late_server_is_waited_for_and_then_only_adds() {
    let _on = Titles::fold();
    let mut page = Together::default();
    let one = rows(0, 1, &[("movie.recentlyadded.1", "Recently Added", vec![film(0, 1, 50), film(0, 2, 30)])]);
    assert!(!page.look(&[one.clone(), waiting(1)], 100));
    assert!(!page.look(&[one.clone(), waiting(1)], 2500));
    assert!(page.look(&[one.clone(), waiting(1)], 2600), "it opens without the other");
    let two = rows(1, 1, &[("movie.recentlyadded.4", "x", vec![film(1, 5, 90)])]);
    assert!(page.look(&[one.clone(), two.clone()], 4000));
    assert_eq!(drawn(&page)[0].1, list(&["01", "02", "15"]), "nothing on screen moves");
    page.close();
    assert!(page.look(&[one, two], 5000));
    assert_eq!(drawn(&page)[0].1, list(&["15", "01", "02"]), "the next visit has the true order");
}

#[test]
fn a_row_the_store_gave_its_cards_up_for_keeps_them_here() {
    let mut page = Together::default();
    let two = rows(1, 1, &[]);
    assert!(page.look(&[rows(0, 1, &[("movie.x.1", "X", vec![film(0, 1, 1)])]), two.clone()], 0));
    let id = HubsId { epoch: 1, sid: ServerId::from_raw(0), section: 1 };
    let released = HubsSnapshot::of(vec![Shelf { id: "movie.x.1".into(), title: "X".into(), shown: 1, ..Default::default() }], id, 2);
    page.look(&[((id.sid, 1), released), two], 16);
    assert_eq!(drawn(&page)[0].1, list(&["01"]));
}
