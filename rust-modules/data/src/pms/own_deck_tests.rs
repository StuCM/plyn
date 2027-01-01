//! Each Continue Watching row fills from its own kind and neither disturbs the other.
use super::super::*;
use plx_plex::plex::MediaContainer as Container;
use std::cell::RefCell;

/// A server's listing, newest first: rating key, kind, title number, last viewed.
struct Server { slot: u16, rows: Vec<(String, &'static str, u8, i64)>, asked: RefCell<Vec<(usize, usize)>> }

impl Server {
    fn new(slot: u16, mut rows: Vec<(&'static str, u8, i64)>) -> Self {
        rows.sort_by_key(|row| std::cmp::Reverse(row.2));
        Server { slot, rows: rows.into_iter().map(|(kind, n, viewed)| (format!("s{slot}-{kind}-{n}"), kind, n, viewed)).collect(), asked: RefCell::default() }
    }

    fn json(&self, start: usize, size: usize) -> Vec<serde_json::Value> {
        self.rows.iter().skip(start).take(size).map(|(key, kind, n, viewed)| {
            let id = format!("{n:02x}").repeat(12);
            let mut row = serde_json::json!({"ratingKey": key, "type": kind, "title": "T", "thumb": "/p", "lastViewedAt": viewed, "librarySectionID": 1});
            if *kind == "movie" { row["guid"] = format!("plex://movie/{id}").into(); }
            else { row["grandparentGuid"] = format!("plex://show/{id}").into(); row["grandparentRatingKey"] = format!("show{n}").into(); row["grandparentThumb"] = "/p".into(); row["parentIndex"] = 1.into(); row["index"] = 1.into(); }
            row
        }).collect()
    }

    fn page(&self, start: usize, size: usize) -> Option<Container> {
        self.asked.borrow_mut().push((start, size));
        serde_json::from_value(serde_json::json!({"offset": start, "totalSize": self.rows.len(), "Metadata": self.json(start, size)})).ok()
    }

    /// What a refresh brings.
    fn source(&self) -> Src {
        let hub = serde_json::json!({"hubIdentifier": "continueWatching", "more": self.rows.len() > 12, "totalSize": self.rows.len(), "Metadata": self.json(0, 12)});
        let cw: Container = serde_json::from_value(serde_json::json!({"Hub": [hub]})).unwrap();
        let sid = ServerId::from_raw(self.slot);
        let mut build = SourceBuild::default();
        project_deck(&mut build, &cw, sid);
        with_lookahead(&mut build, sid, |start, size| self.page(start, size));
        let mut src = Src::new(sid, format!("s{}", self.slot), &registry_keys_for_test());
        (src.state, src.last, src.deck_read) = (HubState::Ready, Some(build), DeckRead::Answered);
        src.feed_copies();
        src
    }
}

struct Off;
impl Drop for Off { fn drop(&mut self) { crate::one_title::show(false); plx_plex::plex::reset_servers_for_test(); } }

fn home(servers: &[&Server]) -> (PmsState, Arc<PmsAdapter>, Off) {
    plx_plex::plex::reset_servers_for_test();
    crate::one_title::show(true);
    for server in servers {
        let sid = plx_plex::plex::register_for_test(&format!("own-deck-{}", server.slot), "127.0.0.1", 9, "synthetic", "fixture");
        assert_eq!(sid.raw(), server.slot);
    }
    let mut srcs: Vec<Src> = servers.iter().map(|server| server.source()).collect();
    settle_deck(&mut srcs, true);
    let mut state = PmsState::default();
    let build = merge_with_scope(&srcs, &BrowseScope::standalone());
    state.srcs = srcs;
    commit(&mut state, build, None);
    (state, Arc::default(), Off)
}

/// A row's rating keys by its quiet word, and whether it has more to ask for.
fn row(state: &PmsState, of: &str) -> (Vec<String>, bool) {
    let snapshot = hubs_snapshot(state);
    let view = snapshot.view();
    let found = (0..view.hub_count()).filter_map(|n| view.hub(n)).find(|hub| hub.source == of)
        .map(|hub| (hub.items.iter().map(|m| m.rk.clone()).collect(), hub.more));
    found.unwrap_or_default()
}

/// Asks for what follows until nothing does, each read answered as its server would.
fn scroll_to_the_end(state: &mut PmsState, adapter: &Arc<PmsAdapter>, servers: &[&Server], of: &str) -> Vec<String> {
    let mut seen = row(state, of).0;
    for _ in 0..20 {
        if !row(state, of).1 { break; }
        let mut out = Vec::new();
        let _ = request_deck_page(state, adapter, false, &BrowseScope::standalone(), &mut |request| out.push(request));
        for request in out {
            let server = servers.iter().find(|s| ServerId::from_raw(s.slot) == request.sid).unwrap();
            let (mut lane, hidden) = request.lane.clone().unwrap();
            let read = deck::read_ahead(request.sid, &mut lane, deck::PAGE, &hidden, |s, n| server.page(s, n));
            let _ = land(state, adapter, &request.complete_for_test(read.ok().map(|()| SourceBuild { lane, ..Default::default() })));
        }
        for key in row(state, of).0 { if !seen.contains(&key) { seen.push(key); } }
    }
    seen
}

fn listing(kind: &'static str, ids: std::ops::Range<u8>, newest: i64) -> Vec<(&'static str, u8, i64)> {
    ids.enumerate().map(|(at, n)| (kind, n, newest - at as i64)).collect()
}

const SHOWS: &str = "TV shows";
const FILMS: &str = "Films";

/// The two rows over a crowd of one kind with three of the other behind it.
fn a_crowd_hides_nothing(crowd: &'static str, few: &'static str, crowd_row: &str, few_row: &str) {
    let _guard = plx_base::testlock::serial();
    let one = Server::new(0, [listing(crowd, 0..30, 9000), listing(few, 100..103, 100)].concat());
    let servers = [&one];
    let (mut state, adapter, _off) = home(&servers);
    let want: Vec<String> = (100..103).map(|n| format!("s0-{few}-{n}")).collect();
    assert_eq!(row(&state, few_row).0, want, "all three, behind thirty newer");
    let all = scroll_to_the_end(&mut state, &adapter, &servers, crowd_row);
    assert_eq!(all, (0..30).map(|n| format!("s0-{crowd}-{n}")).collect::<Vec<_>>());
    assert_eq!(row(&state, few_row).0, want, "the other row is as it was");
    assert_eq!(row(&state, crowd_row).0, all, "and nothing left this one");
}

#[test]
fn three_films_behind_thirty_episodes_are_all_there_however_far_the_shows_go() { a_crowd_hides_nothing("episode", "movie", SHOWS, FILMS); }

#[test]
fn three_shows_behind_thirty_films_are_all_there_however_far_the_films_go() { a_crowd_hides_nothing("movie", "episode", FILMS, SHOWS); }

#[test]
fn a_removed_card_goes_from_its_own_row_and_from_both_servers() {
    let _guard = plx_base::testlock::serial();
    for (kind, mine, other) in [("movie", FILMS, SHOWS), ("episode", SHOWS, FILMS)] {
        // both servers hold titles 1 to 20 of each kind, the second a little older
        let deck = |newest: i64| [listing("episode", 1..21, newest), listing("movie", 101..121, newest - 200)].concat();
        let (one, two) = (Server::new(0, deck(9000)), Server::new(1, deck(8999)));
        let (mut state, _, _off) = home(&[&one, &two]);
        let (before, untouched) = (row(&state, mine).0, row(&state, other).0);
        assert_eq!((before.len(), untouched.len()), (20, 20), "{kind}: a title on both is one tile");
        assert!(before.iter().chain(&untouched).all(|key| key.starts_with("s0-")));
        let n = if kind == "movie" { 101 } else { 1 };
        // what the item menu's Remove publishes, one edit for each server's copy
        for slot in [0, 1] {
            assert!(edit_item(&mut state, &ViewAt::leaf(ServerId::from_raw(slot), &format!("s{slot}-{kind}-{n}")), ViewEdit::LeftDeck));
            assert_eq!(row(&state, other).0, untouched, "{kind}: the other row");
        }
        assert_eq!(row(&state, mine).0, before[1..], "{kind}: gone, and no copy in its place");
    }
}

/// How a server is asked: its preview, then once for the rest, and never past [`READ`](super::READ) rows.
#[test]
fn a_listing_is_one_more_request_and_ends_at_its_bound() {
    let _guard = plx_base::testlock::serial();
    for (rows, asked, shown) in [(8, vec![], 8), (40, vec![(11, 85)], 40), (200, vec![(11, 85)], super::READ)] {
        let server = Server::new(0, listing("movie", 0..rows, 9000));
        let (state, _, _off) = home(&[&server]);
        assert_eq!(*server.asked.borrow(), asked, "{rows} rows");
        assert_eq!((row(&state, FILMS).0.len(), row(&state, FILMS).1), (shown, false), "{rows} rows");
    }
}

/// A server that gives fewer rows than asked is asked for the rest; one whose list moved is read where it is now.
#[test]
fn a_stingy_or_changed_server_still_gives_every_row() {
    let _guard = plx_base::testlock::serial();
    crate::one_title::show(true);
    let _off = Off;
    let server = Server::new(0, listing("movie", 0..50, 9000));
    let sid = ServerId::from_raw(0);
    for most in [5, 20, 30] {
        let mut list = super::listing(|start, size| server.page(start, size.min(most)));
        let mut lane = deck::Lane::default();
        for _ in 0..10 { let _ = deck::read_ahead(sid, &mut lane, 50, &[], &mut list); }
        assert_eq!(lane.rows.len(), 50, "{most} at a time");
    }
    // what the preview ended with has moved down nine places since, or has gone
    for (key, left) in [("s0-movie-20", 29), ("gone", 50)] {
        let mut lane = deck::Lane { tail: deck::Anchor { position: 11, key: key.into() }, ..Default::default() };
        deck::read_ahead(sid, &mut lane, 96, &[], super::listing(|start, size| server.page(start, size))).unwrap();
        assert_eq!((lane.rows.len(), lane.done), (left, true), "{key}: every row after it, once");
    }
}
