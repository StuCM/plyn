use super::*;
use plx_plex::plex::ServerId;

fn film(server: u16, guid: Option<u8>, title: &str, year: i32) -> PmsMovie {
    PmsMovie { sid: ServerId::from_raw(server), guid: guid.map(|g| [g; 12]), title: title.into(), year, ..PmsMovie::default() }
}

fn episode(server: u16, show: Option<u8>, season: i32, ep: i32) -> PmsMovie {
    PmsMovie { sid: ServerId::from_raw(server), kind: 3, show_guid: show.map(|g| [g; 12]), season_index: season, ep_index: ep,
        title: "Pilot".into(), year: 2020, ..PmsMovie::default() }
}

#[test]
fn a_film_is_matched_by_its_id_and_by_name_and_year_only_without_one() {
    assert!(same(&film(0, Some(1), "Dune", 2021), &film(1, Some(1), "Dune: Part One", 2021)));
    assert!(!same(&film(0, Some(1), "Dune", 2021), &film(1, Some(2), "Dune", 2021)), "two ids are two films");
    assert!(same(&film(0, Some(1), "Dune", 2021), &film(1, None, "DUNE", 2021)));
    assert!(!same(&film(0, None, "Dune", 1984), &film(1, None, "Dune", 2021)));
    assert!(!same(&film(0, None, "Dune", 0), &film(1, None, "Dune", 0)), "no year is no evidence");
}

#[test]
fn an_episode_is_its_show_and_number_never_its_name() {
    assert!(same(&episode(0, Some(1), 1, 1), &episode(1, Some(1), 1, 1)));
    assert!(!same(&episode(0, Some(1), 1, 1), &episode(1, Some(2), 1, 1)));
    assert!(!same(&episode(0, Some(1), 1, 1), &episode(1, Some(1), 2, 1)));
    assert!(!same(&episode(0, None, 1, 1), &episode(1, None, 1, 1)));
}

fn folds(rows: &[PmsMovie], m: &PmsMovie) -> bool {
    show(true);
    let held = held(rows.iter(), m);
    show(false);
    held
}

#[test]
fn another_servers_copy_folds_and_only_while_on() {
    let (own, theirs) = (film(0, Some(1), "Dune", 2021), film(1, Some(1), "Dune", 2021));
    assert!(!held([&own].into_iter(), &theirs), "off");
    assert!(folds(&[own], &theirs));
}

/// One server's 4K and HD libraries hold one film; one library holding it twice means two editions.
#[test]
fn a_copy_in_another_library_of_the_same_server_folds_and_an_edition_does_not() {
    let hd = from_library(film(0, Some(1), "Dune", 2021), 1);
    let four_k = from_library(film(0, Some(1), "Dune", 2021), 2);
    assert!(folds(&[hd.clone()], &four_k));
    assert!(!folds(&[hd.clone()], &hd), "two editions in one library");
    assert!(!folds(&[hd.clone()], &film(0, Some(1), "Dune", 2021)), "a library nobody named may be the same one");
    assert_eq!(from_library(hd.clone(), 9).sec, 1, "the server's own word stands");
    let unmatched = from_library(film(0, None, "Dune", 2021), 2);
    assert!(!folds(&[hd], &unmatched), "by name alone the film's page could not find it");
}

#[test]
fn the_page_offers_the_copies_of_one_server_when_they_are_in_two_libraries() {
    let copy = |library: &str, rk: &str| crate::metadata::AltCopy { library: library.into(), rk: rk.into(), ..Default::default() };
    let two = [copy("Movies", "4"), copy("Movies 4K", "9")];
    assert!(!in_two_libraries(&two), "off");
    show(true);
    let offered = [&two[..], &[copy("Movies", "4"), copy("Movies", "5")], &[]].map(in_two_libraries);
    show(false);
    assert_eq!(offered, [true, false, false]);
}
