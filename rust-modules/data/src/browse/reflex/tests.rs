use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// A server's list by title: "Film 003" and so on, in groups the two share or not.
pub(super) fn server(sid: u16, down: bool) -> Library {
    static CLIENT: std::sync::OnceLock<&'static Client> = std::sync::OnceLock::new();
    let client = *CLIENT.get_or_init(|| {
        let _serial = plx_base::testlock::serial();
        plx_plex::plex::client_for(plx_plex::plex::register_for_test("grid", "127.0.0.1", 9, "synthetic", "cid")).expect("just registered")
    });
    Library { sid: ServerId::from_raw(sid), section: 1, client, at: ClientKey::of(client), down }
}

fn film(n: usize) -> Metadata {
    Metadata { kind: "movie".into(), title: format!("Film {n:03}"), rating_key: format!("{n}"), year: 1990, added_at: n as i64,
        guid: format!("plex://movie/{n:024x}"), ..Default::default() }
}

/// Server 60 has the even films and server 61 every third one, of 300.
fn page(ask: &Ask) -> Option<Rows> {
    let step = if ask.library.sid.raw() % 2 == 0 { 2 } else { 3 };
    let mut all: Vec<Metadata> = (0..300).filter(|n| n % step == 0).map(film).collect();
    if ask.order.ends_with(":desc") { all.reverse(); }
    let total = all.len();
    Some((all.into_iter().skip(ask.start).take(ask.size).collect(), total))
}

pub(super) fn at_once(job: Box<dyn FnOnce() + Send>) -> bool { job(); true }

fn reads(page: fn(&Ask) -> Option<Rows>) -> Reads {
    Reads { runner: at_once, patience: Duration::from_millis(30), page, letters: |_, _| None }
}

pub(super) fn names(items: &[crate::pms::PmsMovie]) -> Vec<String> {
    items.iter().map(|m| m.title.clone()).collect()
}

pub(super) fn both() -> [Library; 2] { [server(60, false), server(61, false)] }

#[track_caller]
pub(super) fn got(step: Step) -> (Vec<crate::pms::PmsMovie>, usize) {
    match step { Step::Page(items, total) => (items, total), Step::Failed => panic!("failed"), Step::Moved => panic!("moved") }
}

#[test]
fn two_libraries_read_as_one_in_order_with_each_title_once() {
    for (order, turned) in [("titleSort", false), ("addedAt:desc", true)] {
        let (libs, reads) = (both(), reads(page));
        let mut walk = Walk::new(&libs, order, &[]);
        let mut seen = Vec::new();
        let mut last = usize::MAX;
        loop {
            let (items, total) = got(walk.page(seen.len(), &reads, &libs));
            assert!(total <= last && total >= seen.len() + items.len(), "the size only comes down to the true one");
            last = total;
            seen.extend(names(&items));
            if seen.len() >= total { break; }
        }
        let mut want: Vec<String> = (0..300).filter(|n| n % 2 == 0 || n % 3 == 0).map(|n| format!("Film {n:03}")).collect();
        if turned { want.reverse(); }
        assert_eq!(seen, want, "{order}");
        assert_eq!(last, want.len());
    }
}

#[test]
fn of_two_copies_the_first_librarys_is_shown() {
    let libs = both();
    let (items, _) = got(Walk::new(&libs, "", &[]).page(0, &reads(page), &libs));
    assert!(items.iter().filter(|m| m.rk.parse::<usize>().unwrap() % 6 == 0).all(|m| m.sid == libs[0].sid));
}

/// One server's HD and 4K libraries hold the same films, a second server holds them too, and the HD library
/// has an edition of its first. The answers name no library, as a server's may not.
#[test]
fn two_libraries_of_one_server_are_one_list_too() {
    fn page(ask: &Ask) -> Option<Rows> {
        let mut all: Vec<Metadata> = (0..5).map(film).collect();
        if ask.library.section == 1 && ask.library.sid.raw() == 60 { all.insert(1, Metadata { rating_key: "cut".into(), ..film(0) }); }
        let total = all.len();
        Some((all.into_iter().skip(ask.start).take(ask.size).collect(), total))
    }
    let libs = [server(60, false), Library { section: 2, ..server(60, false) }, server(61, false)];
    let (items, total) = got(Walk::new(&libs, "", &[]).page(0, &reads(page), &libs));
    assert_eq!(names(&items), ["Film 000", "Film 000", "Film 001", "Film 002", "Film 003", "Film 004"]);
    assert_eq!((total, items.iter().all(|m| (m.sid.raw(), m.sec) == (60, 1))), (6, true));
}

static ASKED: AtomicUsize = AtomicUsize::new(0);

#[test]
fn a_page_costs_a_request_or_so_a_server_and_an_old_one_is_read_from_its_place() {
    fn counted(ask: &Ask) -> Option<Rows> { ASKED.fetch_add(1, Ordering::SeqCst); page(ask) }
    let (libs, reads) = (both(), reads(counted));
    let mut walk = Walk::new(&libs, "titleSort", &[]);
    let (first, _) = got(walk.page(0, &reads, &libs));
    assert_eq!((first.len(), ASKED.swap(0, Ordering::SeqCst)), (60, 2), "one request each");
    got(walk.page(60, &reads, &libs));
    assert!(ASKED.swap(0, Ordering::SeqCst) <= 2);
    let (again, _) = got(walk.page(0, &reads, &libs));
    assert_eq!(names(&again), names(&first));
    assert_eq!(ASKED.load(Ordering::SeqCst), 2);
}

#[test]
fn a_server_that_does_not_answer_is_left_out_and_nothing_is_lost_of_the_other() {
    fn one(ask: &Ask) -> Option<Rows> { (ask.library.sid.raw() == 60).then(|| page(ask)).flatten() }
    let libs = both();
    let mut walk = Walk::new(&libs, "titleSort", &[]);
    let (items, total) = got(walk.page(0, &reads(one), &libs));
    assert_eq!((names(&items)[1].as_str(), total, walk.short()), ("Film 002", 150, true));
    // the servers are back, but what is on screen stays in place until the list is read afresh
    assert_eq!(names(&got(walk.page(60, &reads(page), &libs)).0)[0], "Film 120");
    let mut none = Walk::new(&libs, "titleSort", &[]);
    assert!(matches!(none.page(0, &reads(|_| None), &libs), Step::Failed), "no answer from anyone is a failed page");
}

#[test]
fn a_slow_server_is_waited_for_a_moment_only() {
    static PARKED: Mutex<Vec<Box<dyn FnOnce() + Send>>> = Mutex::new(Vec::new());
    static TURN: AtomicUsize = AtomicUsize::new(0);
    fn second_never_ends(job: Box<dyn FnOnce() + Send>) -> bool {
        if TURN.fetch_add(1, Ordering::SeqCst) == 1 { PARKED.lock().unwrap().push(job); } else { job(); }
        true
    }
    let libs = both();
    let reads = Reads { runner: second_never_ends, ..reads(page) };
    let mut walk = Walk::new(&libs, "titleSort", &[]);
    assert_eq!(got(walk.page(0, &reads, &libs)).1, 150);
    assert!(walk.short());
}

#[test]
fn a_server_known_to_be_down_is_not_asked() {
    fn up(ask: &Ask) -> Option<Rows> { assert!(!ask.library.down); page(ask) }
    let libs = [server(60, true), server(61, false)];
    assert_eq!(got(Walk::new(&libs, "titleSort", &[]).page(0, &reads(up), &libs)).1, 100);
}

#[test]
fn a_list_that_changed_under_an_old_page_is_counted_again() {
    fn shifted(ask: &Ask) -> Option<Rows> {
        let mut rows = page(ask)?;
        for m in &mut rows.0 { m.rating_key.push('x'); }
        Some(rows)
    }
    let libs = both();
    let mut walk = Walk::new(&libs, "titleSort", &[]);
    got(walk.page(0, &reads(page), &libs));
    assert!(matches!(walk.page(0, &reads(shifted), &libs), Step::Moved));
    let (items, _) = got(walk.page(0, &reads(|_| None), &libs));
    assert_eq!((names(&items)[0].as_str(), items.len()), ("Film 000", 60), "no answer keeps the places");
}

#[test]
fn an_order_the_titles_do_not_carry_is_not_merged() {
    for sort in ["", "titleSort", "titleSort:desc", "mediaHeight:desc", "unviewedLeafCount:desc", "viewCount"] { assert!(Order::of(sort).is_some(), "{sort}"); }
    for sort in ["random", "episode.addedAt:desc", "somethingNew"] { assert_eq!(Order::of(sort), None, "{sort}"); }
}

#[test]
fn a_grid_is_read_again_when_what_it_should_show_changes_and_only_once() {
    let mut state = State { plans: [both().to_vec(), Vec::new()], ..Default::default() };
    let id = (ServerId::from_raw(60), 1);
    assert!(state.together(id));
    let of = state.ids(id);
    state.note(id, of.clone(), true, false);
    assert!(state.stale(true).is_empty());
    state.single[0] = true;
    assert!(state.together(id), "the grid still holds the merged list");
    assert_eq!((state.stale(false), state.stale(false)), (vec![id.0], vec![]));
    state.note(id, Vec::new(), false, false);
    assert!(!state.together(id));
    state.single[0] = false;
    assert_eq!(state.stale(false), [id.0]);
    state.note(id, of, true, true);
    assert!(state.stale(false).is_empty(), "a short list stays while the page is open");
    assert_eq!(state.stale(true), [id.0]);
}
