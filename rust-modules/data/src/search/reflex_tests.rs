use super::*;
use crate::watchlist::WatchlistInput;
use std::sync::Arc;

const MATRIX: &str = "plex://movie/5d776824999c4a001f9a1b01";
const DARK: &str = "plex://show/5d776824999c4a001f9a1b02";

struct Plex;

impl CatalogSearchIo for Plex {
    fn search(&self, _: &WatchlistAuth, _: &str, _: u32) -> Result<Vec<WatchItem>, WatchlistError> {
        Ok([MATRIX, DARK].map(|guid| WatchItem { guid: guid.into(), ..Default::default() }).into())
    }
}

impl GuidLookup for Plex {
    fn find(&self, _: ServerId, _: GuidKind, _: &[String]) -> Result<Vec<GuidMatch>, GuidLookupError> {
        unreachable!("one lookup a server, not two")
    }
}

fn sid(i: u16) -> ServerId { ServerId::from_raw(i) }

fn held(guid: &str, kind: &str, title: &str) -> Metadata {
    Metadata { guid: guid.into(), kind: kind.into(), title: title.into(), rating_key: "7".into(), year: 1999, ..Default::default() }
}

/// The lane's job for generation `gen` over two servers that both hold the film; the second one the show too.
fn looked_up(adapter: &SearchAdapter, gen: u32) {
    let keep = Keep::reading(&Plex, Box::new(|server, guids| Some(guids.iter().filter_map(|guid| match guid.as_str() {
        MATRIX => Some(held(MATRIX, "movie", "The Matrix")),
        DARK if server == sid(1) => Some(held(DARK, "show", "Dark")),
        _ => None,
    }).collect())));
    let auth = WatchlistInput::for_test(7).auth().expect("a seated profile").clone();
    assert_eq!(keep.search(&auth, "the may tricks", 20).expect("Plex answered").len(), 2);
    for server in [sid(1), sid(0)] {
        assert_eq!(keep.find(server, GuidKind::Movie, &[MATRIX.into()]).expect("answered")[0].rating_key, "7");
        let shows = keep.find(server, GuidKind::Show, &[DARK.into()]).expect("answered");
        assert_eq!(shows.len(), usize::from(server == sid(1)), "what the lane drops is told as before");
    }
    keep.post(adapter, gen);
}

fn searching(q: &str) -> (SearchState, Arc<SearchAdapter>) {
    let state = SearchState { query: Some(q.into()), gen: 4, ..Default::default() };
    (state, Arc::default())
}

fn films(titles: &[&str]) -> Vec<Shelf> {
    let items = titles.iter().enumerate().map(|(i, title)| Item::Media(PmsMovie {
        sid: sid(0), rk: format!("{}", 100 + i), title: (*title).into(), ..Default::default()
    })).collect();
    vec![Shelf { kind: Kind::Movie, items, window: Window::default(), epoch: 0 }]
}

fn drawn(state: &SearchState, shelves: Vec<Shelf>) -> Vec<Vec<String>> {
    crate::one_title::show(true);
    let out = with_found(state, shelves);
    crate::one_title::show(false);
    out.iter().map(|s| s.items.iter().map(|i| i.title().to_owned()).collect()).collect()
}

#[test]
fn a_misheard_title_the_servers_hold_is_found_once_with_nothing_else_there() {
    let (mut state, adapter) = searching("the may tricks");
    looked_up(&adapter, 4);
    assert!(take(&mut state, &adapter));
    assert_eq!(drawn(&state, Vec::new()), [["The Matrix"], ["Dark"]]);
    assert!(with_found(&state, Vec::new()).is_empty(), "upstream's own search with the switch off");
}

#[test]
fn a_found_title_comes_after_the_exact_matches_and_never_twice() {
    let (mut state, adapter) = searching("Matrix");
    looked_up(&adapter, 4);
    take(&mut state, &adapter);
    assert_eq!(drawn(&state, films(&["Matrix Revisited", "Mattress"]))[0], ["Matrix Revisited", "The Matrix", "Mattress"]);
    let mut own = films(&["The Matrix"]);
    let Item::Media(film) = &mut own[0].items[0] else { panic!("a film") };
    film.year = 1999;
    assert_eq!(drawn(&state, own)[0], ["The Matrix"]);
    let mut along = films(&["Mattress"]);
    along[0].window.start = 12;
    assert_eq!(drawn(&state, along)[0], ["Mattress"], "a row that was moved along stays as it is");
}

#[test]
fn an_answer_for_another_query_is_dropped() {
    let (mut state, adapter) = searching("the may tricks");
    looked_up(&adapter, 3);
    assert!(!take(&mut state, &adapter));
    looked_up(&adapter, 4);
    assert!(take(&mut state, &adapter));
    state.gen = 5;
    assert!(drawn(&state, Vec::new()).is_empty(), "the query moved on");
}
