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
