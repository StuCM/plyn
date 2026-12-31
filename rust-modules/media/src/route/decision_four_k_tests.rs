//! Reflex: a 4K file is played as it is or refused, whatever the settings ask for.

use super::*;
#[allow(unused_imports)]
use super::test_support::*;

fn stream(id: i64, codec: &str, channels: i64) -> plx_data::metadata::Stream {
    plx_data::metadata::Stream { id, codec: codec.into(), channels, index: 1, selected: true, ..Default::default() }
}

fn resolve(width: i64, height: i64, acodec: &str, mde: &'static [u8], prepare: impl FnOnce(&mut ResolveEnv)) -> (Plan, Vec<String>) {
    let mut ps = crate::route::PlaybackSession::IDLE;
    let _g = fresh_registry(&mut ps);
    let (port, seen, server) = plan_pms_within(12, mde, std::time::Duration::from_secs(2), false);
    let sid = plx_plex::plex::register_for_test("four-k", "127.0.0.1", port, "token", "four-k-client");
    let mut env = ResolveEnv::snapshot(&ps, plx_data::stores::metadata::MetadataStore::default().view(), sid, "rk-1");
    env.never_convert_four_k = true;
    env.src_kbps = 40_000;
    env.cached_item = Some(plx_data::metadata::PlayingItem {
        sid, rk: "rk-1".into(), kind: "movie".into(), width, height, bitrate: 40_000, video_kbps: 38_000,
        audio: vec![stream(7, acodec, 6)],
        versions: Default::default(), show_rk: String::new(), duration_ms: None, subs: Vec::new(), video_fps: 0.0, video_bit_depth: None,
        dovi: Default::default(), markers: Vec::new(), chapters: Vec::new(), hdr: false, sub_choice: Default::default(),
    });
    prepare(&mut env);
    let plan = build_stream(&plx_base::task::OffFrame::for_test(), "rk-1", "/library/parts/9/1/file.mkv", "hevc", acodec, &env);
    let requests = seen.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
    server.join().unwrap();
    plx_plex::plex::reset_servers_for_test();
    (plan, requests)
}

/// The two requests that make a server convert: registering the conversion, and starting it.
fn asked_to_convert(plan: &Plan, requests: &[String]) -> bool {
    let converts = |line: &str| line.contains("/transcode/universal/start")
        || (line.contains("/decision?") && query_param(line, "directPlay") == Some("0"));
    plan.url.contains("/transcode/universal/") || requests.iter().any(|line| converts(line))
}

#[test]
fn a_4k_film_with_only_truehd_is_refused_rather_than_converted() {
    let (plan, requests) = resolve(3840, 1600, "truehd", MDE_TRANSCODE_COPY, |_| {});
    assert!(!asked_to_convert(&plan, &requests), "{} {requests:?}", plan.url);
    assert!(plan.url.is_empty(), "{}", plan.url);
    assert!(matches!(plan.verdict, Some(PlayVerdict::Forced(ForcedFailure::Audio { .. }))), "{:?}", plan.verdict);
}

/// The only track the television can play is people talking over the film.
#[test]
fn a_commentary_is_not_played_in_place_of_a_4k_films_own_track() {
    let (plan, requests) = resolve(3840, 1600, "truehd", MDE_TRANSCODE_COPY, |env| {
        let mut talk = stream(8, "ac3", 2);
        (talk.title, talk.selected, talk.index) = ("Director's Commentary".into(), false, 2);
        env.cached_item.as_mut().unwrap().audio.push(talk);
    });
    assert!(!asked_to_convert(&plan, &requests), "{} {requests:?}", plan.url);
    assert!(plan.url.is_empty(), "{}", plan.url);
}

#[test]
fn a_lower_quality_never_converts_a_4k_file() {
    for quality in [Quality::P480, Quality::P1080, Quality::Auto] {
        let (plan, requests) = resolve(3840, 2160, "eac3", MDE_DIRECTPLAY, |env| env.quality = quality);
        assert!(!asked_to_convert(&plan, &requests), "{quality:?}: {} {requests:?}", plan.url);
        assert!(plan.url.contains("/library/parts/9/"), "{quality:?}: {}", plan.url);
        assert_eq!(plan.direct_play_mode, DirectPlayMode::Forced, "the player keeps to it for the whole film");
    }
}

#[test]
fn direct_play_disabled_does_not_convert_a_4k_file_either() {
    let (plan, requests) = resolve(3840, 2160, "eac3", MDE_DIRECTPLAY, |env| env.direct_play_mode = DirectPlayMode::Disabled);
    assert!(!asked_to_convert(&plan, &requests), "{} {requests:?}", plan.url);
    assert!(plan.url.contains("/library/parts/9/"), "{}", plan.url);
}

/// Off is upstream's behaviour, and the proof that the tests above see a conversion when there is one.
#[test]
fn without_the_rule_a_4k_file_converts() {
    let (plan, requests) = resolve(3840, 2160, "eac3", MDE_TRANSCODE, |env| {
        env.never_convert_four_k = false;
        env.quality = Quality::P480;
    });
    assert!(asked_to_convert(&plan, &requests), "{} {requests:?}", plan.url);
}

/// The control: the same requests are seen when they are made.
#[test]
fn a_1080p_file_still_converts() {
    let (plan, requests) = resolve(1920, 1080, "eac3", MDE_TRANSCODE, |env| env.quality = Quality::P480);
    assert!(asked_to_convert(&plan, &requests), "{} {requests:?}", plan.url);
    assert_eq!(plan.direct_play_mode, DirectPlayMode::Auto);
}
