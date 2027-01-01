use super::*;
use std::cell::{Cell, RefCell};

fn popular(ids: std::ops::Range<i64>) -> Vec<Popular> {
    ids.map(|id| Popular { id, names: vec![format!("Title {id}")], year: Some(2024) }).collect()
}

fn hit(kind: WatchKind, title: &str, year: Option<i32>, n: u8) -> WatchItem {
    let hex = format!("{n:02x}").repeat(12);
    let word = if kind == WatchKind::Show { "show" } else { "movie" };
    WatchItem { guid: format!("plex://{word}/{hex}"), hex, kind: Some(kind), title: Some(title.into()), year, ..Default::default() }
}

fn entry(names: &[&str], year: Option<i32>) -> Entry {
    Entry { id: 1, names: names.iter().map(|n| (*n).to_owned()).collect(), year, guid: None, asked: false }
}

#[test]
fn a_title_is_itself_by_name_and_year_and_never_a_near_one() {
    let known = entry(&["Salt & Smoke", "Sel et fumée"], Some(2024));
    for (title, year, is) in [("Salt and Smoke", Some(2024), true), ("SALT & SMOKE!", Some(2025), true), ("Sel et Fumée", Some(2023), true),
        ("Salt & Smoke 2", Some(2024), false), ("Salt & Smoke", Some(2019), false), ("Salt & Smoke", None, false), ("", Some(2024), false)] {
        assert_eq!(same(&known, &hit(WatchKind::Movie, title, year, 1)), is, "{title} {year:?}");
    }
    assert!(!same(&entry(&["?!"], Some(2024)), &hit(WatchKind::Movie, "!!", Some(2024), 1)), "nothing to compare");
}

#[test]
fn twenty_of_each_are_looked_up_once_and_the_rest_only_when_wanted() {
    let asked = RefCell::new(Vec::new());
    let find = |name: &str| {
        asked.borrow_mut().push(name.to_owned());
        // a show of the same name is not the film
        Some(vec![hit(WatchKind::Show, name, Some(2024), 1), hit(WatchKind::Movie, name, Some(2024), 2)])
    };
    let day = Cell::new(1);
    let popular = |kind| Some(Ok(match kind { Kind::Shows => popular(day.get()..day.get() + 40), Kind::Films => popular(500..540) }));
    let ports = Ports { popular: &popular, find: &find };
    let mut charts = Charts::read(&Charts::default(), &ports);
    assert_eq!(asked.take().len(), 2 * FIRST);
    assert!(charts.shows[0].guid.as_ref().unwrap().starts_with("plex://show/") && charts.films[0].guid.as_ref().unwrap().starts_with("plex://movie/"));
    charts.further(false, true, &ports);
    assert_eq!(asked.take(), (520..540).map(|n| format!("Title {n}")).collect::<Vec<_>>(), "the films alone");
    // the next day one show has gone and one is new
    day.set(2);
    let next = Charts::read(&charts, &ports);
    assert_eq!(asked.take(), ["Title 21"]);
    assert_eq!((next.shows.len(), next.films.len()), (40, 40));
}

#[test]
fn a_service_that_says_nothing_is_not_asked_again_and_yesterday_stands() {
    let asked = Cell::new(0);
    let silent = |_: &str| { asked.set(asked.get() + 1); None };
    let first = Charts::read(&Charts::default(), &Ports { popular: &|_| Some(Ok(popular(1..41))), find: &silent });
    assert_eq!(asked.get(), 1, "one unanswered lookup ends them all");
    assert!(first.shows.iter().all(|entry| !entry.asked), "to be asked another day");
    let away = Ports { popular: &|_| Some(Err(Trouble::Unreachable)), find: &silent };
    let kept = Charts::read(&first, &away);
    assert_eq!((&kept.shows, kept.missed), (&first.shows, false));
    assert!(Charts::read(&Charts::default(), &away).missed, "nothing at all: soon again");
    let refused = Ports { popular: &|_| Some(Err(Trouble::SignedOut)), find: &silent };
    assert!(!Charts::read(&Charts::default(), &refused).missed, "a key that is refused is refused tomorrow too");
    assert_eq!(Charts::read(&first, &Ports { popular: &|_| None, find: &silent }), Charts::default(), "no key, no list");
}
