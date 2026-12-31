use super::super::watchlist::WatchResponse;
use super::*;

const ROOT: &str = r#"{"MediaProvider":{"Feature":[{"type":"promoted","key":"/hubs/promoted"},{"type":"content","Directory":[
    {"id":"home","Pivot":[{"id":"discover.recommended","key":"/hubs/sections/start","type":"hub"},{"key":"view://x","type":"view"}]},
    {"id":"watchlist","Pivot":[{"key":"/hubs/sections/watchlist","type":"hub"}]}]}]}}"#;

fn hex(n: usize) -> String { format!("{n:024x}") }

/// Answer by path; what is not listed is a 404. Returns what was read and the paths asked for.
fn answered(answers: &[(&str, Result<(u16, String), WatchlistError>)]) -> (PlexLists, Vec<String>) {
    let mut asked = Vec::new();
    let got = read(&mut |req| {
        let path = req.url.strip_prefix(discover().as_str()).expect("the provider's own host").to_owned();
        assert_eq!(req.method, "GET");
        let answer = answers.iter().find(|(at, _)| *at == path).map(|(_, a)| a.clone()).unwrap_or(Ok((404, String::new())));
        asked.push(path);
        answer.map(|(status, body)| WatchResponse { status, body: body.into_bytes(), etag: None })
    });
    (got, asked)
}

fn ok(body: &str) -> Result<(u16, String), WatchlistError> { Ok((200, body.to_owned())) }

#[test]
fn the_root_names_the_page_and_each_list_keeps_its_order_and_kind() {
    let page = format!(r#"{{"MediaContainer":{{"size":2,"Hub":[
        {{"title":"Trending Movies","hubIdentifier":"home.trending.movies","Metadata":[
            {{"guid":"plex://movie/{}","type":"movie"}},{{"ratingKey":"{}","type":"movie"}},{{"guid":"plex://movie/{}"}},{{"type":"clip"}},7]}},
        {{"title":"Mixed","Metadata":[{{"score":1,"Metadata":{{"ratingKey":"{}","type":"show"}}}},{{"guid":"plex://movie/{}"}}]}}]}}}}"#,
        hex(1), hex(2), hex(1), hex(3), hex(4));
    let (got, asked) = answered(&[("/", ok(ROOT)), ("/hubs/sections/start", ok(&page)), ("/hubs/promoted", ok(r#"{"MediaContainer":{"size":0}}"#))]);
    assert_eq!(asked, ["/", "/hubs/sections/start", "/hubs/promoted"]);
    assert_eq!(got.trouble, []);
    let [films, mixed] = got.lists.as_slice() else { panic!("{got:?}") };
    assert_eq!((films.title.as_str(), films.id.as_str(), films.sort, films.came), ("Trending Movies", "home.trending.movies", Sort::Films, 5));
    assert_eq!(films.titles, [format!("plex://movie/{}", hex(1)), format!("plex://movie/{}", hex(2))]);
    assert_eq!((mixed.sort, mixed.titles.len()), (Sort::Both, 2));
}

#[test]
fn a_list_without_titles_is_asked_for_only_at_the_provider() {
    let page = r#"{"MediaContainer":{"Hub":[{"title":"A","key":"/hubs/a?x=1"},{"title":"B","key":"https://elsewhere.example/b"},
        {"title":"C","key":"//elsewhere.example/c"},{"title":"D","key":"/hubs/d"}]}}"#;
    let filled = format!(r#"{{"MediaContainer":{{"Metadata":[{{"guid":"plex://show/{}"}}]}}}}"#, hex(5));
    let (got, asked) = answered(&[("/", ok("{}")), (HOME, ok(page)), ("/hubs/a?x=1", ok(&filled)), ("/hubs/d", Ok((500, String::new())))]);
    assert_eq!(asked, ["/", HOME, "/hubs/a?x=1", "/hubs/d"]);
    assert_eq!(got.lists.iter().map(|l| (l.title.as_str(), l.sort, l.trouble)).collect::<Vec<_>>(),
        [("A", Sort::Shows, None), ("B", Sort::Other, None), ("C", Sort::Other, None), ("D", Sort::Other, Some(Trouble::Refused))]);
}

#[test]
fn a_page_that_does_not_come_says_why_and_costs_no_other() {
    let lists = r#"{"MediaContainer":{"Hub":[{"title":"P","Metadata":[]}]}}"#;
    for (answer, why) in [
        (Ok((401, String::new())), Trouble::SignedOut), (Ok((403, String::new())), Trouble::Refused),
        (Err(WatchlistError::Transport), Trouble::Unreachable), (ok("<html>"), Trouble::Unreadable),
        (ok(""), Trouble::Unreadable), (ok("[]"), Trouble::Unreadable), (ok(r#"{"MediaContainer":{}}"#), Trouble::Unreadable),
        (ok(r#"{"MediaContainer":[1]}"#), Trouble::Unreadable),
    ] {
        let (got, _) = answered(&[("/", ok(ROOT)), ("/hubs/sections/start", answer), ("/hubs/promoted", ok(lists))]);
        assert_eq!(got.trouble, [why]);
        assert_eq!(got.lists.len(), 1);
    }
}

#[test]
fn odd_entries_are_no_list_and_no_panic() {
    for hubs in ["null", "{}", "7", r#""x""#, "[null, 7, [], {}]", r#"[{"title":4,"hubIdentifier":null}]"#] {
        let (got, _) = answered(&[("/", ok("{}")), (HOME, ok(&format!(r#"{{"MediaContainer":{{"size":1,"Hub":{hubs}}}}}"#)))]);
        assert_eq!(got, PlexLists::default(), "{hubs}");
    }
    let (got, _) = answered(&[("/", ok("{}")), (HOME, ok(r#"{"MediaContainer":{"Hub":[{"title":"T","Metadata":{"a":1}},{"title":"U","Metadata":[{"guid":"plex://movie/zz"},{"guid":"plex://episode/000000000000000000000001"}]}]}}"#))]);
    assert_eq!(got.lists.iter().map(|l| (l.came, l.titles.len())).collect::<Vec<_>>(), [(0, 0), (2, 0)]);
}

#[test]
fn signed_out_or_offline_at_the_root_asks_no_more() {
    for (answer, why) in [(Ok((401, String::new())), Trouble::SignedOut), (Err(WatchlistError::Transport), Trouble::Unreachable)] {
        let (got, asked) = answered(&[("/", answer)]);
        assert_eq!((got.trouble, asked.len()), (vec![why], 1));
    }
}

#[test]
fn the_number_of_lists_and_of_requests_is_bounded() {
    let hubs: Vec<String> = (0..60).map(|n| format!(r#"{{"title":"L{n}","key":"/hubs/l{n}"}}"#)).collect();
    let (got, asked) = answered(&[("/", ok("{}")), (HOME, ok(&format!(r#"{{"MediaContainer":{{"Hub":[{}]}}}}"#, hubs.join(","))))]);
    assert_eq!((got.lists.len(), asked.len()), (MOST_LISTS, 2 + MOST_FOLLOWED));
}

#[test]
fn a_servers_cards_are_asked_for_in_as_few_requests_as_it_takes() {
    let guids: Vec<String> = (0..41).map(|n| format!("plex://movie/{}", hex(n))).chain((0..3).map(|n| format!("plex://show/{}", hex(n))))
        .chain(["imdb://tt1".to_owned()]).collect();
    let paths = card_paths(&guids);
    assert_eq!(paths.len(), 3);
    assert!(paths[..2].iter().all(|p| p.starts_with("/library/all?type=1&guid=")) && paths[2].starts_with("/library/all?type=2&guid="));
    assert!(card_paths(&[]).is_empty());
}
