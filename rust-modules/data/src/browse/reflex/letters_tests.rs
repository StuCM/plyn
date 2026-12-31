use super::super::tests::{at_once, both, got, names, server};
use super::super::walk::Step;
use super::super::{Ask, Rows};
use super::*;
use plx_plex::plex::Metadata;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Titles by letter. The first server has them all; the second only some, and one of its own under C.
fn titles(sid: u16) -> Vec<String> {
    let all: Vec<String> = ["3", "A", "B", "C", "D", "É", "Z"].iter()
        .flat_map(|l| (0..40).map(move |n| format!("{l}{n:02}"))).collect();
    if sid % 2 == 0 { return all.into_iter().filter(|t| !t.starts_with('C')).collect(); }
    all.into_iter().enumerate().filter(|(n, t)| n % 4 == 0 && !t.starts_with('A') || t.starts_with('C')).map(|(_, t)| t).collect()
}

fn page(ask: &Ask) -> Option<Rows> {
    let all: Vec<Metadata> = titles(ask.library.sid.raw()).into_iter().map(|title| Metadata { kind: "movie".into(),
        guid: format!("plex://movie/{:0>24}", title.bytes().map(|b| format!("{b:x}")).collect::<String>()),
        rating_key: title.clone(), title, year: 1990, ..Default::default() }).collect();
    let total = all.len();
    Some((all.into_iter().skip(ask.start).take(ask.size).collect(), total))
}

fn counts(sid: u16) -> Counts {
    let mut out = Counts::new();
    for title in titles(sid) {
        let letter = title.chars().next().filter(|c| !c.is_ascii_digit()).map_or("#".into(), |c| c.to_string());
        match out.last_mut() { Some((l, n)) if *l == letter => *n += 1, _ => out.push((letter, 1)) }
    }
    out
}

fn reads(letters: fn(&Library, &Filters) -> Option<Counts>) -> Reads {
    Reads { runner: at_once, patience: Duration::from_millis(30), page, letters }
}

/// Every title of the two servers from `letter` on, once.
fn from(letter: char) -> Vec<String> {
    let mut all: Vec<String> = titles(60).into_iter().chain(titles(61)).collect();
    all.sort_by_key(|t| fold_key(t));
    all.dedup();
    let at = all.iter().position(|t| fold_key(t)[0] >= fold_key(&letter.to_string())[0]).unwrap();
    all.split_off(at)
}

/// These share what is remembered of a library's letters.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn clear() { state().letters.clear(); }

#[test]
fn a_list_from_a_letter_is_the_whole_lists_end_and_each_library_is_asked_once() {
    let _alone = alone();
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    clear();
    let reads = reads(|l, _| { ASKED.fetch_add(1, Ordering::SeqCst); Some(counts(l.sid.raw())) });
    let libs = both();
    // C is on the second server alone, É after D, and A nowhere on the second
    for letter in ['A', 'C', 'D', 'É', 'Z'] {
        let mut walk = Walk::new(&libs, "titleSort", &[]).starting(Some(letter.to_string()));
        let mut seen = Vec::new();
        loop {
            let (items, total) = got(walk.page(seen.len(), &reads, &libs));
            seen.extend(names(&items));
            if seen.len() >= total { break; }
        }
        let want = from(if letter == 'É' { 'e' } else { letter });
        assert_eq!(seen, want, "{letter}");
        let rail = walk.rail(&state()).expect("both counted");
        assert_eq!((rail.from.as_deref(), rail.end), (Some(letter.to_string().as_str()), want.len()));
        assert_eq!(rail.reached[0], (letter.to_string(), 0));
    }
    assert_eq!(ASKED.load(Ordering::SeqCst), 2, "one small read a library, remembered");
    clear();
}

#[test]
fn the_letters_say_where_each_begins_only_as_far_as_the_list_was_read() {
    let _alone = alone();
    clear();
    let libs = both();
    for l in &libs { state().keep(l.id(), Vec::new(), counts(l.sid.raw())); }
    let mut walk = Walk::new(&libs, "titleSort", &[]);
    got(walk.page(0, &reads(|_, _| None), &libs));
    let rail = walk.rail(&state()).unwrap();
    assert_eq!(rail.letters.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(), ["#", "A", "B", "C", "D", "É", "Z"]);
    assert_eq!((rail.reached.clone(), rail.end), (vec![("#".into(), 0), ("A".into(), 40)], 60));
    got(walk.page(60, &reads(|_, _| None), &libs));
    assert_eq!(walk.rail(&state()).unwrap().reached[2], ("B".into(), 80));
    let mut down = Walk::new(&libs, "titleSort:desc", &[]);
    got(down.page(0, &reads(|_, _| None), &libs));
    assert_eq!(down.rail(&state()), None, "Z to A has none");
    assert!(down.uncounted(&state(), &libs).is_empty(), "and asks for none");
    clear();
}

#[test]
fn letters_wait_for_every_library_and_are_asked_for_again_when_they_do_not_add_up() {
    let _alone = alone();
    clear();
    let libs = both();
    let mut walk = Walk::new(&libs, "titleSort", &[]);
    got(walk.page(0, &reads(|_, _| None), &libs));
    assert_eq!(walk.uncounted(&state(), &libs).len(), 2);
    state().keep(libs[0].id(), Vec::new(), counts(60));
    assert_eq!(walk.rail(&state()), None);
    // the second library had one title fewer when it was counted
    let mut old = counts(61);
    old[0].1 -= 1;
    state().keep(libs[1].id(), Vec::new(), old);
    assert_eq!(walk.uncounted(&state(), &libs).iter().map(|(l, _)| l.id()).collect::<Vec<_>>(), [libs[1].id()]);
    let start = || Walk::new(&libs, "titleSort", &[]).starting(Some("Z".into()));
    assert!(matches!(start().page(0, &reads(|_, _| None), &libs), Step::Moved), "it would start at the wrong title");
    forget(&libs);
    let mut again = start().trusting();
    let counted = reads(|l, _| Some(counts(l.sid.raw())));
    assert_eq!(names(&got(again.page(0, &counted, &libs)).0), from('Z'));
    clear();
}

#[test]
fn a_library_that_will_not_say_is_left_out_and_no_answer_at_all_is_a_failure() {
    let _alone = alone();
    clear();
    let libs = both();
    let start = || Walk::new(&libs, "titleSort", &[]).starting(Some("C".into()));
    let mut walk = start();
    let (items, _) = got(walk.page(0, &reads(|l, _| (l.sid.raw() == 60).then(|| counts(60))), &libs));
    assert_eq!((names(&items)[0].as_str(), walk.short()), ("D00", true));
    clear();
    assert!(matches!(start().page(0, &reads(|_, _| None), &libs), Step::Failed));
    clear();
}

#[test]
fn a_start_is_kept_with_its_filters_and_order_only() {
    let _alone = alone();
    clear();
    let id = server(60, false).id();
    let genre = vec![("genre".to_owned(), "7".to_owned())];
    let started = || State { from: vec![Start { id, filters: genre.clone(), label: "M".into() }], ..Default::default() };
    assert_eq!(started().start_of(id, "titleSort", &genre).as_deref(), Some("M"));
    for (order, filters) in [("titleSort:desc", &genre), ("year", &genre), ("titleSort", &Vec::new())] {
        let mut state = started();
        assert_eq!((state.start_of(id, order, filters), state.from.len()), (None, 0), "{order}");
    }
    let mut state = started();
    state.note(id, Vec::new(), true, false);
    assert!(state.stale(false).is_empty());
    state.note(id, Vec::new(), false, false);
    assert!(state.from.is_empty(), "one library's own grid has upstream's letters");
}
