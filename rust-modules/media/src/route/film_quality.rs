//! **Reflex: the Quality list of one film or episode**, as a pure rule over its files. A row is a
//! picture size, not a file: the rule names the file each row plays and the ceiling it plays under.
//!
//! * 4K is only ever the 4K file itself ([`super::four_k`]), so it is off when no 4K file plays as it is.
//! * A smaller row plays a file of that size, else the best larger file below 4K under that ceiling.
//! * With nothing below 4K the smaller rows are off: they could only come from converting 4K.

use plx_data::metadata::VersionPart;
use plx_data::pms::MediaVersion;
use plx_plex::plex::MediaId;
use plx_plex::plex::session::{DirectPlayMode, DolbyVisionMode};

use super::plan::{audio_is_commentary, audio_direct_plays_track_with, frozen_dv_decision, part_is_streamable, video_direct_plays, Quality};

/// Largest first, which is the order the list draws them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Size { K4, P1080, P720, P480 }

impl Size {
    pub const ALL: [Size; 4] = [Size::K4, Size::P1080, Size::P720, Size::P480];

    pub fn of(width: i64, height: i64) -> Size {
        if super::is_four_k(width, height) { Size::K4 }
        else if width > 1280 || height > 720 { Size::P1080 }
        else if width > 854 || height > 576 { Size::P720 }
        else { Size::P480 }
    }

    /// The conventional name, the same in every shipped language.
    pub fn label(self) -> &'static str {
        match self { Size::K4 => "4K", Size::P1080 => "1080p", Size::P720 => "720p", Size::P480 => "480p" }
    }

    pub fn c_label(self) -> &'static std::ffi::CStr {
        match self { Size::K4 => c"4K", Size::P1080 => c"1080p", Size::P720 => c"720p", Size::P480 => c"480p" }
    }

    fn ceiling(self) -> Quality {
        match self {
            Size::K4 => Quality::Original,
            Size::P1080 => Quality::P1080High,
            Size::P720 => Quality::P720,
            Size::P480 => Quality::P480,
        }
    }
}

/// One file of the item. `id` is 0 when the item has a single file, which needs no naming.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct File {
    pub id: MediaId,
    pub width: i64,
    pub height: i64,
    pub kbps: i64,
    /// The television plays it as it is, so the server converts nothing.
    pub direct: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Choice {
    pub size: Size,
    pub media: MediaId,
    pub quality: Quality,
    pub converts: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Ready(Choice),
    /// Shown but not offered: 4K that would need converting, or a smaller size of a film held only in 4K.
    Off(Size),
}

impl Row {
    pub fn size(self) -> Size {
        match self { Row::Ready(c) => c.size, Row::Off(size) => size }
    }
    pub fn choice(self) -> Option<Choice> {
        match self { Row::Ready(c) => Some(c), Row::Off(_) => None }
    }
}

/// The list, largest first. A size larger than every file is absent rather than off.
pub fn rows(files: &[File]) -> Vec<Row> {
    let size = |f: &File| Size::of(f.width, f.height);
    let best = |keep: &dyn Fn(&File) -> bool| {
        files.iter().filter(|f| keep(f)).max_by_key(|f| (f.direct, f.height.max(f.width * 9 / 16), f.kbps)).copied()
    };
    let Some(largest) = files.iter().map(size).min() else { return Vec::new() };
    Size::ALL.into_iter().filter(|s| *s >= largest).map(|want| {
        if want == Size::K4 {
            return match best(&|f| size(f) == Size::K4).filter(|f| f.direct) {
                Some(f) => Row::Ready(Choice { size: want, media: f.id, quality: Quality::Original, converts: false }),
                None => Row::Off(want),
            };
        }
        if let Some(f) = best(&|f| size(f) == want) {
            return Row::Ready(Choice { size: want, media: f.id, quality: Quality::Original, converts: !f.direct });
        }
        match best(&|f| size(f) < want && size(f) != Size::K4) {
            Some(f) => Row::Ready(Choice { size: want, media: f.id, quality: want.ceiling(), converts: true }),
            None => Row::Off(want),
        }
    }).collect()
}

/// **What plays when nothing was picked**: the largest row that converts nothing, else the largest on offer.
pub fn start(rows: &[Row]) -> Option<Choice> {
    let ready = || rows.iter().filter_map(|r| r.choice());
    ready().find(|c| !c.converts).or_else(|| ready().next())
}

/// The row a remembered file and ceiling stand for, `None` when they no longer match one.
pub fn picked(rows: &[Row], media: MediaId, quality: Quality) -> Option<Choice> {
    rows.iter().filter_map(|r| r.choice()).find(|c| c.media == media && c.quality == quality)
}

/// The item's files as this television sees them. A 4K file is judged as Force Direct Play judges it,
/// because that is how it will be played.
pub(super) fn files(
    versions: &[MediaVersion], parts: &[VersionPart], mode: DirectPlayMode, caps: &plx_os::devcaps::Caps,
    dv_mode: DolbyVisionMode, dv_probed: plx_os::devcaps::dv::DvCapability,
) -> Vec<File> {
    versions.iter().map(|v| {
        let mode = if super::is_four_k(v.width, v.height) { DirectPlayMode::Forced } else { mode };
        let dv = frozen_dv_decision(dv_mode, dv_probed, v.dovi, &v.vcodec).presentation;
        let audio = |codec: &str, channels, rate, dts| audio_direct_plays_track_with(caps, mode, codec, channels, rate, dts);
        let part = parts.iter().find(|p| p.id == v.id);
        let sound = match part.filter(|p| !p.audio.is_empty()) {
            Some(p) => p.audio.iter().enumerate().any(|(i, a)| !audio_is_commentary(&p.audio, i)
                && audio(&a.codec, a.channels, a.sampling_rate, a.has_dts_extension())),
            None => audio(&v.acodec, v.channels, 0, false),
        };
        File {
            id: v.id, width: v.width, height: v.height, kbps: v.kbps,
            direct: mode != DirectPlayMode::Disabled && sound
                && video_direct_plays(&v.vcodec, v.width, v.height, dv, caps)
                && part.is_none_or(|p| part_is_streamable(&p.part)),
        }
    }).collect()
}

#[cfg(test)]
#[path = "film_quality_tests.rs"]
mod tests;
