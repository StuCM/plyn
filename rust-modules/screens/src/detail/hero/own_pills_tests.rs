use super::*;
use plx_appkit::quality_list;
use plx_ui::fixture::FixtureMeasure;

struct Off;
impl Drop for Off {
    fn drop(&mut self) {
        quality_list::show(false);
        plx_media::route::own_quality_per_film(false);
    }
}

fn on() -> Off {
    quality_list::show(true);
    plx_media::route::own_quality_per_film(true);
    Off
}

fn film(width: i64, height: i64) -> Detail {
    Detail {
        rk: "leaf".into(), kind: "movie".into(), title: "Leaf".into(), part: "/library/parts/1/leaf.mkv".into(),
        vcodec: "hevc".into(), acodec: "ac3".into(), width, height, dur_ms: 6_000_000,
        audio: vec![plx_data::metadata::Stream { codec: "ac3".into(), channels: 6, ..Default::default() }],
        ..Default::default()
    }
}

/// A film with a single file wears the pill too, naming the size Play takes, and only a size it offers is one.
#[test]
fn the_pill_names_the_size_play_takes_and_offers_only_what_the_film_has() {
    let _guard = plx_base::testlock::serial();
    let one = film(1920, 800);
    assert!(!version_shown(Some(&one), false), "upstream's answer while the pills are off");
    let _off = on();
    assert!(version_shown(Some(&one), false));
    assert_eq!(size_shown(&one), Some(FilmSize::P1080));
    assert!(offers(&one, quality_list::id_of(FilmSize::P720)));
    assert!(!offers(&one, quality_list::id_of(FilmSize::K4)), "no 4K file");
    let four_k = film(3840, 1600);
    assert_eq!(size_shown(&four_k), Some(FilmSize::K4));
    assert!(!offers(&four_k, quality_list::id_of(FilmSize::P720)), "720p could only come from converting 4K");
}

/// It is one pill at the end of the row, never a disc nor a row of the … menu, and its width does not
/// move with the focus.
#[test]
fn the_pill_ends_the_row_at_a_width_of_its_own() {
    let _guard = plx_base::testlock::serial();
    let set = HeroSet { version: true, tracks: true, restart: true, watchlist: true, alt: true, ..Default::default() };
    assert!(!is_pill(set));
    let _off = on();
    let (ctls, n) = hero_ctls(set);
    assert_eq!(ctls[n - 1], HeroCtl::Version);
    assert_eq!(ctls[..n].iter().filter(|c| **c == HeroCtl::Version).count(), 1);
    let (moved, m) = overflow_ctls(set);
    assert!(!moved[..m].contains(&HeroCtl::Version));
    let film = film(1920, 800);
    let slot = disc_slot(HeroCtl::Version).unwrap();
    let mut unfurl = [0.0; DISCS];
    let rest = widths(Some(&film), &FixtureMeasure, set, true, unfurl, false).disc[slot];
    unfurl[slot] = 1.0;
    let focused = widths(Some(&film), &FixtureMeasure, set, true, unfurl, false).disc[slot];
    let want = plx_appkit::hero_layout::pill_w(&FixtureMeasure, FilmSize::P1080.c_label(), theme::size::BODY, false, Some(ALT_ICON));
    assert_eq!((rest, focused), (want, want));
}
