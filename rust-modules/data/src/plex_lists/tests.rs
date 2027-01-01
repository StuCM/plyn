use super::*;
use crate::watchlist::WatchlistInput;
use plx_plex::plex::{register_for_test, reset_servers_for_test};

fn hex(n: u8) -> String { format!("{n:02x}").repeat(12) }
fn film(n: u8) -> String { format!("plex://movie/{}", hex(n)) }
fn show(n: u8) -> String { format!("plex://show/{}", hex(n)) }

fn list(id: &str, titles: Vec<String>) -> PlexList {
    PlexList { title: id.into(), id: id.into(), sort: Sort::Both, came: titles.len(), titles, trouble: None }
}

fn lists(lists: Vec<PlexList>) -> PlexLists { PlexLists { lists, trouble: Vec::new() } }

fn meta(rk: &str, guid: &str, section: i64) -> Metadata {
    let kind = if guid.contains("/show/") { "show" } else { "movie" };
    serde_json::from_value(serde_json::json!({ "ratingKey": rk, "guid": guid, "type": kind, "title": rk, "thumb": "/t", "librarySectionID": section })).unwrap()
}

fn server(machine: &str, port: i32) -> Server {
    let sid = register_for_test(machine, "127.0.0.1", port, "synthetic", "cid");
    let client = plx_plex::plex::client_for(sid).expect("just registered");
    Server { machine: machine.into(), sid, client, at: ClientKey::of(client), libraries: vec![(1, true), (9, false)] }
}

fn auth() -> Option<WatchlistAuth> { WatchlistInput::for_test(1).auth().cloned() }

fn read(from: PlexLists, servers: &[Server], cards: impl Fn(&Server, &[String]) -> Option<Vec<Metadata>>) -> Saved {
    match ask(&auth().unwrap(), None, &Charts::default(), &nobody(), servers, || from, cards) { Mail::Read(saved) => saved, _ => panic!("no read") }
}

fn shown(rows: &[ListRow]) -> Vec<(&'static str, Vec<&str>)> {
    rows.iter().map(|row| (row.id, row.items.iter().map(|m| m.rk.as_str()).collect())).collect()
}

/// A build with no key, and no lookups.
fn nobody() -> Ports<'static> { Ports { popular: &|_| None, find: &|_| panic!("no chart, nothing to look up") } }

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self { Self(std::env::temp_dir().join(format!("plex-lists-{name}-{}.json", std::process::id()))) }
}
impl Drop for Dir {
    fn drop(&mut self) { let _ = std::fs::remove_file(&self.0); }
}

#[test]
fn a_row_holds_only_what_the_servers_have_once_each_in_plexs_order() {
    let _guard = plx_base::testlock::serial();
    reset_servers_for_test();
    let servers = [server("one", 9), server("two", 10)];
    let from = lists(vec![
        list("popular", vec![film(8)]),
        list("home.trending", vec![film(3), film(1), show(5), film(2), film(4)]),
        list("trending.again", vec![film(1), show(6)]),
    ]);
    let saved = read(from, &servers, |server, asked| {
        assert_eq!(asked, [film(3), film(1), show(5), film(2), film(4), show(6), film(8)], "Home's lists first, a title once");
        Some(if server.machine == "one" { vec![meta("1a", &film(1), 1), meta("h", &film(4), 9), meta("odd", &film(7), 1)] }
            else { vec![meta("1b", &film(1), 1), meta("3b", &film(3), 1), meta("5b", &show(5), 1)] })
    });
    let rows = home_rows(&saved, &servers);
    assert_eq!(shown(&rows), [("reflex.trending.shows", vec!["5b"]), ("reflex.trending.films", vec!["3b", "1a"])], "nothing from a hidden library");
    assert_eq!(rows[1].items[0].sid, servers[1].sid);
    let told = tell(&saved, &servers);
    assert_eq!(told.lists.iter().map(|l| (l.title.as_str(), l.came, l.looked_up, l.held)).collect::<Vec<_>>(),
        [("popular", 1, 1, 0), ("home.trending", 5, 5, 3), ("trending.again", 2, 2, 1)]);
    reset_servers_for_test();
}

#[test]
fn a_top_ten_is_one_only_when_plex_calls_it_that() {
    let _guard = plx_base::testlock::serial();
    reset_servers_for_test();
    let servers = [server("one", 9)];
    let all: Vec<String> = (1..=15).map(film).collect();
    let cards = |_: &Server, asked: &[String]| Some(asked.iter().enumerate().map(|(n, guid)| meta(&n.to_string(), guid, 1)).collect());
    let mut top = list("movies.top_10", all.clone());
    top.title = "Top 10 Movies".into();
    let rows = home_rows(&read(lists(vec![list("trending", all.clone()), top]), &servers, cards), &servers);
    assert_eq!(rows.iter().map(|r| (r.id, r.title.as_str(), r.items.len())).collect::<Vec<_>>(),
        [("reflex.top.films", "Top 10 Movies", 10), ("reflex.trending.films", "Trending films", 15)]);
    assert!(home_rows(&read(lists(vec![list("popular", all), list("top.rated", vec![film(1)])]), &servers, cards), &servers).is_empty());
    reset_servers_for_test();
}

#[test]
fn only_so_many_titles_are_ever_asked_for() {
    let many: Vec<PlexList> = (0..12u8).map(|n| list(&format!("l{n}"), (0..21).map(|m| film(n * 21 + m)).collect())).collect();
    let asked = wanted(&read(lists(many), &[], |_, _| None));
    assert_eq!(asked.len(), MOST_TITLES);
    assert!(!asked.contains(&film(20)), "the first twenty of each");
}

#[test]
fn a_read_is_kept_for_a_day_and_a_restart_asks_nobody() {
    let _guard = plx_base::testlock::serial();
    reset_servers_for_test();
    let (one, two) = (server("one", 9), server("two", 10));
    let dir = Dir::new("day");
    let file = || dir.0.clone();
    let from = lists(vec![list("trending", vec![film(1)])]);
    let saved = read(from, std::slice::from_ref(&one), |_, _| Some(vec![meta("1", &film(1), 1)]));
    Job { work: Work::Load, file: file(), mail: Mailbox::default(), erased: ERASED.load(Relaxed) }.save(&saved);

    let mut held = Lists::default();
    assert!(held.pump(false, 0, || panic!(), || panic!(), || panic!()).1.is_none(), "neither page is up");
    let (_, load) = held.pump(true, 0, file, auth, || vec![one.clone()]);
    assert!(report().waiting && rows().is_empty());
    load.expect("the disk first").run();
    let (moved, job) = held.pump(true, 1, file, auth, || vec![one.clone()]);
    assert!(moved && job.is_none());
    assert_eq!(shown(&rows()), [("reflex.trending.films", vec!["1"])]);
    for now in [SETTLE_MS + 1, RETRY_MS * 9] {
        assert!(held.pump(true, now, file, auth, || vec![one.clone()]).1.is_none(), "read today");
    }
    // a server that turns up later is asked about the same lists, once in a while if it says nothing
    let both = || vec![one.clone(), two.clone()];
    let (_, job) = held.pump(true, RETRY_MS * 9, file, auth, both);
    let job = job.expect("the new one");
    assert!(matches!(&job.work, Work::Read { saved: Some(_), servers, .. } if servers.len() == 1 && servers[0].machine == "two"));
    assert_eq!(report().silent, 1);
    job.refuse();
    assert!(held.pump(true, RETRY_MS * 9 + 5, file, auth, both).1.is_none());
    assert_eq!(shown(&rows()), [("reflex.trending.films", vec!["1"])], "what one server said stands");
    assert!(held.pump(true, RETRY_MS * 10, file, auth, both).1.is_some());

    // yesterday's are shown while they are read again, last week's are not
    for (age, rows_left) in [(DAY + 5, 1), (STALE + 5, 0)] {
        Job { work: Work::Load, file: file(), mail: Mailbox::default(), erased: ERASED.load(Relaxed) }.save(&Saved { at: unix() - age, ..saved.clone() });
        let mut held = Lists::default();
        held.pump(true, 0, file, auth, || vec![one.clone()]).1.unwrap().run();
        held.pump(true, 1, file, auth, || vec![one.clone()]);
        assert_eq!(rows().len(), rows_left);
        let (_, job) = held.pump(true, SETTLE_MS, file, auth, || vec![one.clone()]);
        assert!(matches!(job.expect("due").work, Work::Read { saved: None, .. }));
    }
    // another profile sees nothing of it, and signing out says so
    let mut held = Lists::default();
    let other = || auth().map(|mut a| { a.user.uuid = "other".into(); a });
    held.pump(true, 0, file, other, || vec![one.clone()]).1.unwrap().run();
    held.pump(true, 1, file, other, || vec![one.clone()]);
    assert!(rows().is_empty() && report().waiting);
    held.pump(true, 2, file, || None, || vec![one.clone()]);
    assert_eq!(report().trouble, [Trouble::SignedOut]);
    show_for_test(Vec::new(), Report::default());
    reset_servers_for_test();
}

#[test]
fn a_read_from_before_everything_was_deleted_writes_nothing() {
    let file = Dir::new("erased");
    let job = |erased| Job { work: Work::Load, file: file.0.clone(), mail: Mailbox::default(), erased };
    let saved = Saved { who: String::new(), at: unix(), lists: lists(Vec::new()), held: Vec::new(), charts: Charts::default() };
    job(ERASED.load(Relaxed).wrapping_sub(1)).save(&saved);
    assert!(!file.0.exists());
    job(ERASED.load(Relaxed)).save(&saved);
    assert!(file.0.exists());
}

#[test]
fn a_read_that_fails_says_why_and_waits_and_a_bad_file_is_no_file() {
    let _guard = plx_base::testlock::serial();
    reset_servers_for_test();
    let one = server("one", 9);
    let dir = Dir::new("bad");
    std::fs::write(&dir.0, b"{\"who\":7").unwrap();
    let ask_one = || vec![one.clone()];
    let mut held = Lists::default();
    held.pump(true, 0, || dir.0.clone(), auth, ask_one).1.unwrap().run();
    let (_, job) = held.pump(true, SETTLE_MS, || dir.0.clone(), auth, ask_one);
    let job = job.expect("a first read");
    assert!(held.pump(true, SETTLE_MS + 1, || dir.0.clone(), auth, ask_one).1.is_none(), "one at a time: a slow one holds nothing up");
    *job.mail.lock().unwrap() = Some(ask(&auth().unwrap(), None, &Charts::default(), &nobody(), &[], || PlexLists { trouble: vec![Trouble::Refused], ..PlexLists::default() }, |_, _| None));
    let (moved, job) = held.pump(true, SETTLE_MS + 2, || dir.0.clone(), auth, ask_one);
    assert!(moved && job.is_none() && rows().is_empty());
    assert_eq!((report().waiting, report().trouble.clone()), (false, vec![Trouble::Refused]));
    assert!(held.pump(true, SETTLE_MS + RETRY_MS, || dir.0.clone(), auth, ask_one).1.is_some());
    show_for_test(Vec::new(), Report::default());
    reset_servers_for_test();
}

#[test]
fn a_page_that_failed_is_asked_for_again_within_the_hour_only_if_home_needs_it() {
    let some = |id| PlexLists { lists: vec![list(id, vec![film(1)])], trouble: vec![Trouble::Unreachable] };
    assert_eq!((keeps(&some("popular")), keeps(&some("trending")), keeps(&PlexLists::default())), (HOUR, DAY, DAY));
}

/// TMDB's list, in its order, numbered over what we hold: the second twenty titles are looked up, and asked
/// for, only for the list that came up short.
#[test]
fn a_top_ten_is_the_first_ten_we_hold_of_tmdbs_list() {
    use plx_plex::plex::watchlist::{WatchItem, WatchKind};
    let _guard = plx_base::testlock::serial();
    reset_servers_for_test();
    let servers = [server("one", 9), server("two", 10)];
    // the number in a name is the title's id in the catalog; the films come after the shows
    let popular = |kind| Some(Ok((1..=40).map(|n| tmdb::Popular { id: n, names: vec![format!("{}", if kind == tmdb::Kind::Films { n + 100 } else { n })], year: Some(2024) }).collect()));
    let looked = std::cell::Cell::new(0);
    let find = |name: &str| {
        looked.set(looked.get() + 1);
        let n: u8 = name.parse().unwrap();
        let (kind, guid) = if n > 100 { (WatchKind::Movie, film(n)) } else { (WatchKind::Show, show(n)) };
        Some(vec![WatchItem { hex: hex(n), guid, kind: Some(kind), title: Some(name.into()), year: Some(2024), ..Default::default() }])
    };
    let asked = std::cell::RefCell::new(Vec::new());
    // of the shows, every third; of the films, every one
    let cards = |server: &Server, guids: &[String]| {
        asked.borrow_mut().push((server.machine.clone(), guids.len()));
        Some(guids.iter().filter(|guid| { let (kind, hex) = title(guid).unwrap(); kind == 0 || hex[0] % 3 == 0 }).map(|guid| meta(&guid[guid.len() - 2..], guid, 1)).collect())
    };
    let Mail::Read(saved) = ask(&auth().unwrap(), None, &Charts::default(), &Ports { popular: &popular, find: &find }, &servers, || lists(vec![list("top 10", vec![film(1)])]), cards) else { panic!() };
    let rows = home_rows(&saved, &servers);
    assert_eq!(rows.iter().map(|r| (r.id, r.title.as_str())).collect::<Vec<_>>(), [("reflex.top.shows", "Top 10 shows today"), ("reflex.top.films", "Top 10 films today")]);
    assert_eq!(rows[0].items.iter().map(|m| m.rk.clone()).collect::<Vec<_>>(), (1..=10).map(|n| format!("{:02x}", n * 3)).collect::<Vec<_>>());
    assert_eq!(rows[1].items.iter().map(|m| m.rk.clone()).collect::<Vec<_>>(), (101..=110).map(|n| format!("{n:02x}")).collect::<Vec<_>>());
    assert_eq!(looked.get(), 60, "twenty of each, then the other twenty shows");
    assert_eq!(asked.take(), [("one".to_owned(), 41), ("two".into(), 41), ("one".into(), 20), ("two".into(), 20)]);
    reset_servers_for_test();
}

/// The logo at the top of Home: a film's and a show's own, an episode's show's. It is what the server named,
/// it outlives the disk, and a server too old to name one leaves it to be looked up.
#[test]
fn a_card_keeps_its_logo_from_every_answer_and_from_the_disk() {
    let _guard = plx_base::testlock::serial();
    reset_servers_for_test();
    let one = server("one", 9);
    let card = |kind: &str, rk: &str, images: Option<&str>| {
        let mut v = serde_json::json!({ "ratingKey": rk, "type": kind, "title": "T", "thumb": "/t", "librarySectionID": 1,
            "guid": if kind == "show" { show(1) } else { film(1) }, "grandparentRatingKey": "50" });
        if let Some(of) = images { v["Image"] = serde_json::json!([{ "type": "clearLogo", "url": format!("/library/metadata/{of}/clearLogo/17") }]); }
        serde_json::from_value::<Metadata>(v).unwrap()
    };
    // the deck and Recently Added are read through this same card
    for (kind, rk, of) in [("movie", "7", "7"), ("show", "8", "8"), ("episode", "9", "50")] {
        assert_eq!(crate::pms::shelf_card(&card(kind, rk, Some(of)), one.sid).unwrap().logo, Some(format!("/library/metadata/{of}/clearLogo/17")), "{kind}");
        assert_eq!(crate::pms::shelf_card(&card(kind, rk, None), one.sid).unwrap().logo, None, "{kind}: looked up by its key");
    }
    let file = Dir::new("logo");
    let saved = read(lists(vec![list("trending", vec![film(1), show(1)])]), std::slice::from_ref(&one), |_, _| Some(vec![card("movie", "7", Some("7")), card("show", "8", Some("8"))]));
    let job = || Job { work: Work::Load, file: file.0.clone(), mail: Mailbox::default(), erased: ERASED.load(Relaxed) };
    job().save(&saved);
    let Mail::Loaded(Some(back)) = job().answer() else { panic!("not on disk") };
    let logos: Vec<_> = home_rows(&back, std::slice::from_ref(&one)).iter().map(|row| (row.id, row.items[0].logo.clone())).collect();
    assert_eq!(logos, [("reflex.trending.shows", Some("/library/metadata/8/clearLogo/17".to_owned())), ("reflex.trending.films", Some("/library/metadata/7/clearLogo/17".to_owned()))]);
    reset_servers_for_test();
}
