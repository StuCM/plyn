use super::*;

/// With its own quality per film, the page wears one pill naming the size Play takes, on a film
/// with a single file too, and a size it cannot offer is not reported.
#[test]
fn the_quality_pill_names_the_size_play_takes_and_reports_only_what_it_offers() {
    use plx_appkit::quality_list::id_of;
    use plx_media::route::FilmSize;
    let film = |width, height| Detail {
        vcodec: "hevc".into(), acodec: "ac3".into(), width, height,
        audio: vec![plx_data::metadata::Stream { codec: "ac3".into(), channels: 6, ..Default::default() }],
        ..versioned("movie", 0)
    };
    let _guard = install(film(1920, 800));
    struct Off;
    impl Drop for Off { fn drop(&mut self) { plx_appkit::quality_list::show(false); plx_media::route::own_quality_per_film(false); } }
    plx_appkit::quality_list::show(true);
    plx_media::route::own_quality_per_film(true);
    let _off = Off;
    let mut screen = bare(&_guard, ServerId::UNSET, "leaf");
    let set = screen.hero_set(test_store().view());
    assert!(hero::own_pills::is_pill(set));
    assert_eq!(screen.detail(test_store().view()).and_then(hero::own_pills::size_shown), Some(FilmSize::P1080));
    let (ctls, n) = hero::hero_ctls(set);
    assert_eq!(ctls[..n].iter().filter(|c| **c == hero::HeroCtl::Version).count(), 1);
    let (_, effects) = step(&mut screen, &ScreenEvent::App(AppMsg::SelectVersion(id_of(FilmSize::P720))), None);
    assert_eq!(selected_version(&effects).unwrap().2, id_of(FilmSize::P720));
    let (_, effects) = step(&mut screen, &ScreenEvent::App(AppMsg::SelectVersion(id_of(FilmSize::K4))), None);
    assert!(selected_version(&effects).is_none(), "no 4K file");
    clear();

    plx_data::metadata::set_current_for_test(test_store().state_mut(), Some(film(3840, 1600)));
    let mut screen = bare(&_guard, ServerId::UNSET, "leaf");
    assert_eq!(screen.detail(test_store().view()).and_then(hero::own_pills::size_shown), Some(FilmSize::K4));
    let (_, effects) = step(&mut screen, &ScreenEvent::App(AppMsg::SelectVersion(id_of(FilmSize::P720))), None);
    assert!(selected_version(&effects).is_none(), "720p could only come from converting 4K");
    clear();
}

/// One server holds a film in an HD and a 4K library, and a second server holds it too: the page of either
/// offers the other's sizes and every copy, and only a 4K file that plays as it is is ever offered as 4K.
#[test]
fn a_film_in_two_libraries_of_a_server_offers_both_from_either_page() {
    use plx_appkit::quality_list::{id_of, lines, Line};
    use plx_data::metadata::AltCopy;
    use plx_media::route::FilmSize::{self, *};
    use plx_plex::plex::session::VersionChoiceEntry;
    let _guard = plx_base::testlock::serial();
    let session = plx_plex::plex::session::TempSession::new("two-libraries");
    session.seated("", "acct");
    plx_media::route::seed_memory_for_test::<VersionChoiceEntry>(&plx_plex::plex::session::peek());
    struct Off;
    impl Drop for Off {
        fn drop(&mut self) {
            clear();
            plx_media::route::unseed_memory_for_test::<VersionChoiceEntry>();
            plx_appkit::quality_list::show(false);
            plx_media::route::own_quality_per_film(false);
            plx_data::one_title::show(false);
            plx_plex::plex::reset_servers_for_test();
        }
    }
    let _off = Off;
    plx_plex::plex::reset_servers_for_test();
    let a = plx_plex::plex::register_for_test("own-a", "127.0.0.1", 1, "a", "cid");
    let b = plx_plex::plex::register_for_test("own-b", "127.0.0.1", 2, "b", "cid");
    let film = |rk: &str, width, height, vcodec: &str| Detail {
        sid: a, rk: rk.into(), vcodec: vcodec.into(), acodec: "ac3".into(), width, height,
        audio: vec![plx_data::metadata::Stream { codec: "ac3".into(), channels: 6, ..Default::default() }],
        ..versioned("movie", 0)
    };
    let copy = |sid, library: &str, rk: &str, width, height| AltCopy { sid, library: library.into(), rk: rk.into(), width, height, ..Default::default() };
    let open = |d: Detail| {
        let rk = d.rk.clone();
        plx_data::metadata::set_current_for_test(test_store().state_mut(), Some(d));
        test_store().run_with_keys(plx_data::stores::metadata::MetadataCmd::AltInstall { sid: a, rk: rk.clone(), copies: vec![
            copy(a, "Movies", "hd", 1920, 1080), copy(a, "Movies 4K", "uhd", 3840, 2160), copy(b, "Films", "7", 3840, 2160),
        ] }, &plx_data::pms::registry_keys_for_test());
        bare(&_guard, a, &rk)
    };
    let listed = |screen: &DetailScreen| -> Vec<(FilmSize, &'static str)> {
        let view = test_store().view();
        lines(view, screen.detail(view).unwrap()).0.iter().map(|l| (l.size(), match l {
            Line::In(_, "Movies 4K") => "4K library", Line::In(_, "Movies") => "HD library", Line::In(..) => "?",
            Line::Here(row) if row.choice().is_some() => "here", Line::Here(_) => "off",
        })).collect()
    };
    let pick = |screen: &mut DetailScreen, size| {
        let (_, effects) = step(screen, &ScreenEvent::App(AppMsg::SelectVersion(id_of(size))), None);
        effects.iter().find_map(|e| match &e.fx {
            Fx::App(AppFx::Content(ContentReq::Present(ContentArg::Detail { sid, rk }))) => Some((*sid, rk.clone())),
            _ => None,
        })
    };
    plx_appkit::quality_list::show(true);
    plx_media::route::own_quality_per_film(true);
    assert_eq!(listed(&open(film("hd", 1920, 1080, "hevc"))), [(P1080, "here"), (P720, "here"), (P480, "here")], "off");
    plx_data::one_title::show(true);

    let mut hd = open(film("hd", 1920, 1080, "hevc"));
    assert_eq!(listed(&hd), [(K4, "4K library"), (P1080, "here"), (P720, "here"), (P480, "here")]);
    assert!(hd.hero_set(test_store().view()).alt, "the Server button is there for the rest");
    assert_eq!(pick(&mut hd, P720), None, "its own sizes stay on the page");
    assert_eq!(pick(&mut hd, K4), Some((a, "uhd".to_owned())));

    let mut uhd = open(film("uhd", 3840, 2160, "hevc"));
    assert_eq!(listed(&uhd), [(K4, "here"), (P1080, "HD library"), (P720, "HD library"), (P480, "HD library")]);
    assert_eq!(pick(&mut uhd, P720), Some((a, "hd".to_owned())));
    let mut hd = open(film("hd", 1920, 1080, "hevc"));
    let shown = |s: &DetailScreen| s.detail(test_store().view()).and_then(hero::own_pills::size_shown);
    assert_eq!(shown(&hd), Some(P1080));
    step(&mut hd, &ScreenEvent::StoreChanged(StoreId::Metadata.ord(), 1), None);
    assert_eq!(shown(&hd), Some(P720), "the page opens on the size it was opened for");

    let broken = open(film("uhd", 3840, 2160, "av1"));
    assert_eq!(listed(&broken)[0], (K4, "off"), "4K that would need converting is still not offered");
}
