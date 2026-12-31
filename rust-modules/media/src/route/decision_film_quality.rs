//! **Reflex: one film's quality, remembered and applied** (the rule is [`crate::route::film_quality`]).
//!
//! The pick is kept beside the file it plays, in the remembered version's own entry
//! (`VersionChoiceEntry::extensions`, which every upstream write carries over), so the session file
//! gains no list of its own. While that film plays, `route::quality` answers with it and the default
//! quality in Settings is untouched. Off until the app's boot turns it on ([`enable`]).

use super::*;
use crate::route::film_quality::{self, Choice, Row};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

const KEY: &str = "reflex_quality";

/// What an item with a single file is filed under: the list keeps no entry without a media id, and
/// the page is told none for such an item. It names no file, so [`chosen_version`] never answers it,
/// and a build without this module reads it as a file that is gone.
pub(super) const ONLY_FILE: plx_plex::plex::MediaId = plx_plex::plex::MediaId(i64::MAX);

static ON: AtomicBool = AtomicBool::new(false);

/// The film being started or playing: what its pick is filed under, and the ceiling in force.
struct Playing { sid: ServerId, rk: String, quality: Option<Quality> }
static PLAYING: Mutex<Option<Playing>> = Mutex::new(None);

pub fn enable(on: bool) { ON.store(on, Relaxed); }

fn playing() -> std::sync::MutexGuard<'static, Option<Playing>> {
    PLAYING.lock().unwrap_or_else(|e| e.into_inner())
}

/// The ceiling this film plays under, when it has one of its own.
pub fn film_quality_in_force() -> Option<Quality> {
    if !ON.load(Relaxed) { return None; }
    playing().as_ref().and_then(|p| p.quality)
}

/// A request took the player: from here `route::quality` is this film's. A trailer has no pick.
pub(in crate::route) fn begin(sid: ServerId, rk: &str, preview: bool) {
    if !ON.load(Relaxed) { return; }
    *playing() = (!preview && !rk.is_empty())
        .then(|| Playing { sid, rk: rk.to_owned(), quality: remembered(sid, rk) });
}

/// A quality picked while a film is up is that film's. `false` leaves it to the default setting.
pub(in crate::route) fn picked_while_playing(quality: Quality) -> bool {
    if !ON.load(Relaxed) { return false; }
    let mut now = playing();
    let Some(p) = now.as_mut() else { return false };
    p.quality = Some(quality);
    let (sid, rk) = (p.sid, p.rk.clone());
    drop(now);
    file(sid, &rk, chosen_version(sid, &rk).unwrap_or_default(), quality);
    true
}

fn remembered(sid: ServerId, rk: &str) -> Option<Quality> {
    let (profile, machine_id) = memory_scope(sid)?;
    let entry = recall::<VersionChoiceEntry>(&profile, &(machine_id, rk.to_string()))?;
    serde_json::from_value(entry.extensions.0.get(KEY)?.clone()).ok()
}

fn file(sid: ServerId, rk: &str, media: plx_plex::plex::MediaId, quality: Quality) -> bool {
    let Some((user, machine_id)) = memory_scope(sid) else { return false };
    let media = if media.0 == 0 { ONLY_FILE } else { media };
    let (rk, Ok(value)) = (rk.to_string(), serde_json::to_value(quality)) else { return false };
    remember::<VersionChoiceEntry>(&user, (machine_id.clone(), rk.clone()), move |current| {
        let mut extensions = current.map(|e| e.extensions.clone()).unwrap_or_default();
        extensions.0.insert(KEY.to_owned(), value.clone());
        Some(VersionChoiceEntry { machine_id: machine_id.clone(), rating_key: rk.clone(), media_id: media.0, extensions })
    })
}

/// The Quality list for the item this page's Play starts, and the row it starts on. Empty while off.
pub fn film_rows(d: &plx_data::metadata::Detail) -> (Vec<Row>, Option<Choice>) {
    if !ON.load(Relaxed) { return (Vec::new(), None); }
    let rows = film_quality::rows(&files_of(d));
    let (sid, rk) = (item_sid(d.sid), d.play_rk());
    let kept = remembered(sid, rk)
        .and_then(|q| film_quality::picked(&rows, chosen_version(sid, rk).unwrap_or_default(), q));
    let now = kept.or_else(|| film_quality::start(&rows));
    (rows, now)
}

/// Remember `choice` for the item Play starts on this page.
pub fn choose_film_quality(sid: ServerId, rk: &str, choice: Choice) -> bool {
    file(sid, rk, choice.media, choice.quality)
}

/// The file an item starts on when the viewer picked none, `None` where the server's first file is it.
pub(in crate::route) fn start_of_page(d: &plx_data::metadata::Detail) -> Option<plx_plex::plex::MediaId> {
    if !ON.load(Relaxed) { return None; }
    film_quality::start(&film_quality::rows(&files_of(d))).map(|c| c.media).filter(|id| id.0 != 0)
}

/// [`start_of_page`] for an item no page has loaded, on the resolve worker.
pub(in crate::route) fn start_of_item(it: &plx_plex::plex::Metadata, env: &ResolveEnv) -> Option<plx_plex::plex::MediaId> {
    if !env.never_convert_four_k { return None; }
    let files = film_quality::files(&plx_data::pms::versions_of(it), &plx_data::metadata::version_parts_of(it),
        env.direct_play_mode, &env.caps, env.dolby_vision_mode, env.dv_capability);
    film_quality::start(&film_quality::rows(&files)).map(|c| c.media)
}

fn files_of(d: &plx_data::metadata::Detail) -> Vec<film_quality::File> {
    let caps = plx_os::devcaps::start_caps(&plx_plex::plex::session::applied_audio_refusals());
    let judge = |versions: &[plx_data::pms::MediaVersion], parts: &[plx_data::metadata::VersionPart]| {
        film_quality::files(versions, parts, direct_play_mode(), &caps, dolby_vision_mode(), plx_os::devcaps::dv::capability())
    };
    if let Some(versions) = d.versions_known(d.play_rk()) {
        return judge(versions, &d.version_parts);
    }
    let part = d.streams_part();
    if part.is_empty() { return Vec::new(); }
    let (vcodec, acodec) = match d.play_episode().filter(|_| d.is_show) {
        Some(ep) => (&ep.vcodec, &ep.acodec),
        None => (&d.vcodec, &d.acodec),
    };
    judge(
        &[plx_data::pms::MediaVersion {
            vcodec: vcodec.clone(), acodec: acodec.clone(), width: d.width, height: d.height, kbps: d.bitrate,
            dovi: d.dovi, hdr: d.hdr, ..Default::default()
        }],
        &[plx_data::metadata::VersionPart { id: Default::default(), part: part.to_owned(), audio: d.audio.clone(), subs: Vec::new() }],
    )
}

#[cfg(test)]
#[path = "decision_film_quality_tests.rs"]
mod tests;
