use super::*;
use super::super::super::test_support::*;
use plx_data::metadata::{Detail, Stream};
use plx_plex::plex::session::{self, Preferences, Session};
use plx_plex::plex::MediaId;

/// Drops in reverse, so the switch and the registry are put back while the guard is still held.
/// A seated viewer, one server, and the feature on for the length of the test.
fn seated() -> (plx_base::testlock::Serial, session::TempSession, On, ServerId) {
    let mut ps = PlaybackSession::IDLE;
    let guard = fresh_registry(&mut ps);
    let session = session::TempSession::new("film-quality");
    session.seated("", "acct");
    let sid = plx_plex::plex::register_for_test("machine-fq", "127.0.0.1", 32412, "tok", "cid-fq");
    seed_memory_for_test::<VersionChoiceEntry>(&Session {
        client_id: "cid-1".into(), account_token: "acct".into(), prefs: Preferences::default(), ..Default::default()
    });
    enable(true);
    (guard, session, On, sid)
}
struct On;
impl Drop for On {
    fn drop(&mut self) {
        enable(false);
        *playing() = None;
        unseed_memory_for_test::<VersionChoiceEntry>();
        plx_plex::plex::reset_servers_for_test();
    }
}

fn film(sid: ServerId, codecs: &[&str]) -> Detail {
    Detail {
        sid, rk: "10".into(), kind: "movie".into(), part: "/library/parts/1/film.mkv".into(), vcodec: "hevc".into(),
        acodec: codecs[0].into(), width: 1920, height: 800, bitrate: 12_000,
        audio: codecs.iter().map(|c| Stream { codec: (*c).into(), channels: 6, ..Default::default() }).collect(),
        ..Default::default()
    }
}

#[test]
fn a_pick_is_kept_for_that_film_and_leaves_the_default_alone() {
    let (_g, _s, _on, sid) = seated();
    let d = film(sid, &["ac3"]);
    let (rows, now) = film_rows(&d);
    assert_eq!(now.unwrap().quality, Quality::Original, "nothing picked: the file as it is");
    let low = rows.iter().filter_map(|r| r.choice()).find(|c| c.size.label() == "480p").unwrap();
    assert!(choose_film_quality(sid, "10", low));
    assert_eq!(film_rows(&d).1, Some(low));
    assert_eq!(chosen_version(sid, "10"), None, "a film with one file names no version");

    let default = default_quality();
    begin(sid, "10", false);
    assert_eq!(quality(), Quality::P480);
    assert_eq!(default_quality(), default);
    begin(sid, "11", false);
    assert_eq!(quality(), default, "the next film does not inherit it");
    begin(sid, "10", true);
    assert_eq!(quality(), default, "nor does the film's trailer");
}

#[test]
fn a_quality_picked_during_the_film_is_that_films() {
    let (_g, _s, _on, sid) = seated();
    assert!(!picked_while_playing(Quality::P720), "with nothing playing it is the default setting's");
    begin(sid, "10", false);
    assert!(picked_while_playing(Quality::P720));
    assert_eq!(quality(), Quality::P720);
    assert_eq!(film_rows(&film(sid, &["ac3"])).1.unwrap().size.label(), "720p", "the page shows it next time");
}

#[test]
fn choosing_a_file_afterwards_keeps_the_quality_beside_it() {
    let (_g, _s, _on, sid) = seated();
    begin(sid, "10", false);
    picked_while_playing(Quality::P720);
    assert!(choose_version(sid, "10", MediaId(7)));
    assert_eq!((chosen_version(sid, "10"), remembered(sid, "10")), (Some(MediaId(7)), Some(Quality::P720)));
}

#[test]
fn a_commentary_does_not_make_a_truehd_film_playable() {
    let (_g, _s, _on, sid) = seated();
    let mut d = film(sid, &["truehd", "ac3"]);
    (d.width, d.height) = (3840, 1600);
    assert!(film_rows(&d).1.is_some());
    d.audio[1].title = "Director's Commentary".into();
    assert_eq!(film_rows(&d).1, None);
}

#[test]
fn switched_off_nothing_changes() {
    let (_g, _s, _on, sid) = seated();
    enable(false);
    begin(sid, "10", false);
    assert!(!picked_while_playing(Quality::P720));
    assert_eq!((film_quality_in_force(), start_of_page(&film(sid, &["ac3"]))), (None, None));
}
