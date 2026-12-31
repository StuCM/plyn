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

#[test]
fn only_another_servers_copy_folds_and_only_while_on() {
    let own = film(0, Some(1), "Dune", 2021);
    let theirs = film(1, Some(1), "Dune", 2021);
    assert!(!held([&own].into_iter(), &theirs), "off");
    show(true);
    let (across, within) = (held([&own].into_iter(), &theirs), held([&own].into_iter(), &own));
    show(false);
    assert!(across);
    assert!(!within, "two editions on one server stay two");
}
