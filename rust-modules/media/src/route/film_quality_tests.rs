use super::*;

fn file(id: i64, width: i64, height: i64, direct: bool) -> File {
    File { id: MediaId(id), width, height, kbps: 8_000, direct }
}

fn drawn(files: &[File]) -> Vec<(&'static str, Option<(i64, Quality, bool)>)> {
    rows(files).into_iter().map(|r| (r.size().label(), r.choice().map(|c| (c.media.0, c.quality, c.converts)))).collect()
}

const UHD: (i64, i64) = (3840, 1600);
const HD: (i64, i64) = (1920, 800);

#[test]
fn four_k_is_its_own_file_and_everything_smaller_comes_from_the_1080p_one() {
    let files = [file(1, UHD.0, UHD.1, true), file(2, HD.0, HD.1, true)];
    assert_eq!(drawn(&files), [
        ("4K", Some((1, Quality::Original, false))),
        ("1080p", Some((2, Quality::Original, false))),
        ("720p", Some((2, Quality::P720, true))),
        ("480p", Some((2, Quality::P480, true))),
    ]);
    assert_eq!(start(&rows(&files)).unwrap().size, Size::K4);
}

#[test]
fn a_film_held_only_in_4k_offers_nothing_smaller() {
    assert_eq!(drawn(&[file(1, UHD.0, UHD.1, true)]),
        [("4K", Some((1, Quality::Original, false))), ("1080p", None), ("720p", None), ("480p", None)]);
}

#[test]
fn four_k_the_television_cannot_play_is_off_and_the_film_starts_at_1080p() {
    let files = [file(1, UHD.0, UHD.1, false), file(2, HD.0, HD.1, true)];
    assert_eq!(drawn(&files)[0], ("4K", None));
    assert_eq!(start(&rows(&files)).unwrap().media, MediaId(2));
    assert_eq!(start(&rows(&[file(1, UHD.0, UHD.1, false)])), None);
}

#[test]
fn a_film_without_4k_has_no_4k_row_and_one_file_needs_no_name() {
    assert_eq!(drawn(&[file(0, HD.0, HD.1, false)]), [
        ("1080p", Some((0, Quality::Original, true))),
        ("720p", Some((0, Quality::P720, true))),
        ("480p", Some((0, Quality::P480, true))),
    ]);
}

#[test]
fn of_several_1080p_files_the_one_that_converts_nothing_wins_over_the_bigger_one() {
    let mut big = file(1, 1920, 1080, false);
    big.kbps = 30_000;
    assert_eq!(drawn(&[big, file(2, HD.0, HD.1, true)])[0], ("1080p", Some((2, Quality::Original, false))));
}

#[test]
fn a_smaller_file_is_played_as_it_is_and_the_start_prefers_it_to_converting() {
    let files = [file(1, HD.0, HD.1, false), file(2, 1280, 536, true)];
    assert_eq!(drawn(&files)[1], ("720p", Some((2, Quality::Original, false))));
    assert_eq!(start(&rows(&files)).unwrap().size, Size::P720);
}

#[test]
fn a_remembered_pick_finds_its_row_and_a_vanished_file_finds_none() {
    let rows = rows(&[file(1, UHD.0, UHD.1, true), file(2, HD.0, HD.1, true)]);
    assert_eq!(picked(&rows, MediaId(2), Quality::P720).unwrap().size, Size::P720);
    assert_eq!(picked(&rows, MediaId(9), Quality::Original), None);
}

fn uhd_with(codecs: &[&str]) -> bool {
    let v = MediaVersion { id: MediaId(1), vcodec: "hevc".into(), acodec: codecs[0].into(), channels: 6,
        width: UHD.0, height: UHD.1, ..Default::default() };
    let audio = codecs.iter().map(|c| plx_data::metadata::Stream { codec: (*c).into(), channels: 6, ..Default::default() }).collect();
    let part = VersionPart { id: MediaId(1), part: "/library/parts/1/file.mkv".into(), audio, subs: Vec::new() };
    files(&[v], &[part], DirectPlayMode::Auto, &plx_os::devcaps::Caps::assumed(), Default::default(),
        plx_os::devcaps::dv::DvCapability::Unknown)[0].direct
}

/// The television plays whichever track it can, so one AC-3 track is enough beside TrueHD.
#[test]
fn a_4k_film_with_only_truehd_is_off_and_one_with_ac3_beside_it_is_not() {
    assert!(!uhd_with(&["truehd"]));
    assert!(uhd_with(&["truehd", "ac3"]));
}
