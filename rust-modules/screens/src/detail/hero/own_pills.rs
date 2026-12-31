//! **Reflex: the film page's two named pills.** The Version control becomes a pill after the discs
//! naming the size Play takes, on every film rather than only one with two versions, and *Also
//! available* wears the name of the server the page is on. Both are upstream's own pill around another
//! label, so all that is here is which labels, their widths and what a pick means.
use super::*;
use plx_appkit::quality_list;
use plx_data::metadata::MetadataView;
use plx_media::route::{FilmSize, Preview};
use plx_plex::plex::{MediaId, ServerId};
use std::borrow::Cow;
use std::cell::RefCell;

/// The widest a server's name is drawn on its pill.
const SERVER_NAME_W: f32 = 300.0;

/// Is the row's Version control the Quality pill rather than upstream's disc?
pub fn is_pill(set: HeroSet) -> bool {
    set.version && plx_appkit::quality_list::on()
}

/// [`HeroSet::version`]: is there a size to name? `disc` is upstream's own answer, for a page without the pill.
pub fn version_shown(d: Option<&Detail>, disc: bool) -> bool {
    if plx_appkit::quality_list::on() { d.and_then(size_shown).is_some() } else { disc }
}

/// The size the pill names: the one Play takes, or the largest while none of them can play.
pub fn size_shown(d: &Detail) -> Option<FilmSize> {
    let (rows, now) = plx_media::route::film_rows(d);
    now.map(|c| c.size).or_else(|| rows.first().map(|r| r.size()))
}

/// Is `media` a size this page's Quality list offers?
pub fn offers(d: &Detail, media: MediaId) -> bool {
    plx_appkit::quality_list::size_of(media)
        .is_some_and(|size| plx_media::route::film_rows(d).0.iter().any(|r| r.choice().is_some_and(|c| c.size == size)))
}

thread_local! {
    /// The size picked for a copy whose page has not opened yet.
    static WANTED: RefCell<Option<(ServerId, String, FilmSize)>> = const { RefCell::new(None) };
}

/// The page to open for a size picked from another library, `None` for one this page offers.
pub fn other_copy(meta: MetadataView<'_>, d: &Detail, media: MediaId) -> Option<crate::registry::ContentArg> {
    let size = quality_list::size_of(media)?;
    let copy = quality_list::elsewhere(meta, d, size)?;
    WANTED.set(Some((copy.sid, copy.rk.clone(), size)));
    Some(crate::registry::ContentArg::Detail { sid: copy.sid, rk: copy.rk.clone() })
}

/// The page of `d` has landed: Play takes the size it was opened for, if this copy can give it.
pub fn arrived(d: &Detail) {
    let rows = || plx_media::route::film_rows(d).0;
    let ours = |w: &(ServerId, String, FilmSize)| (w.0, w.1.as_str()) == (d.sid, d.rk.as_str());
    if !WANTED.with_borrow(|w| w.as_ref().is_some_and(ours)) || rows().is_empty() { return; }
    let Some((_, _, size)) = WANTED.take() else { return };
    if let Some(choice) = rows().into_iter().filter_map(|r| r.choice()).find(|c| c.size == size) {
        plx_media::route::choose_film_quality(plx_media::route::item_sid(d.sid), d.play_rk(), choice);
    }
}

/// What Play does here: a size below the file's own is made by the server, whatever the file could do as it is.
pub(super) fn preview<'d>(d: &'d Detail, picks: &[PreplayPick]) -> Option<(Preview, plx_media::route::PlayedVideo<'d>)> {
    let shrinks = plx_media::route::film_rows(d).1.is_some_and(|c| c.converts);
    plx_media::route::detail_playback_preview(d, picks).map(|(preview, file)| match preview {
        Preview::DirectPlay | Preview::Remux if shrinks => (Preview::Converts, file),
        as_it_is => (as_it_is, file),
    })
}

/// The label `ctl` wears in place of upstream's, `None` when it wears upstream's.
fn label(d: Option<&Detail>, measure: &dyn Measure, set: HeroSet, ctl: HeroCtl) -> Option<Cow<'static, CStr>> {
    match ctl {
        HeroCtl::Version if is_pill(set) => Some(size_shown(d?)?.c_label().into()),
        HeroCtl::Alt => {
            let name = plx_appkit::server_names::name_of(d?.sid)?;
            let fitted = plx_gfx::text::elide_by(name, SERVER_NAME_W, false, |t| measure.width_str(t, theme::size::BODY, true));
            std::ffi::CString::new(fitted).ok().map(Into::into)
        }
        _ => None,
    }
}

fn pill_w(d: Option<&Detail>, measure: &dyn Measure, set: HeroSet, ctl: HeroCtl) -> Option<f32> {
    label(d, measure, set, ctl).map(|text| plx_appkit::hero_layout::pill_w(measure, &text, theme::size::BODY, false, Some(ALT_ICON)))
}

/// [`hero_widths`] with the pills at their own widths. The Quality pill keeps the Version slot and is
/// the same width whatever has the focus.
pub fn widths(
    d: Option<&Detail>, measure: &dyn Measure, set: HeroSet, has_restart: bool, unfurl: [f32; DISCS], named_episode: bool,
) -> HeroWidths {
    let alt = pill_w(d, measure, set, HeroCtl::Alt);
    let quality = pill_w(d, measure, set, HeroCtl::Version);
    if alt.is_none() && quality.is_none() {
        return hero_widths(measure, set, has_restart, unfurl, named_episode);
    }
    let alt = alt.unwrap_or_else(|| alt_pill_w(measure));
    let slot = disc_slot(HeroCtl::Version).expect("Version has a slot");
    let placed = |mut disc: [f32; DISCS]| {
        if let Some(w) = quality { disc[slot] = w; }
        disc
    };
    let mut label_w = [0.0f32; DISCS];
    let (row, n) = hero_ctls(set);
    for (slot, text) in row[..n].iter().filter_map(|c| disc_verb(*c, named_episode)) {
        label_w[slot] = measure.width(text, theme::size::BODY, true);
    }
    if quality.is_some() { label_w[slot] = 0.0; }
    let disc = plx_appkit::hero_layout::disc_caps_with(unfurl, label_w, |disc| {
        let trial = HeroWidths { pill: hero_pill_w(measure, set.restart), alt, disc: placed(disc) };
        let (widths, n) = control_widths(set, trial);
        plx_appkit::hero_layout::row_right(&widths[..n])
    });
    HeroWidths { pill: hero_pill_w(measure, has_restart), alt, disc: placed(disc) }
}

/// Draw `ctl` with `pill`, given this module's label. False: it wears upstream's, for upstream to draw.
pub fn draw(d: Option<&Detail>, measure: &dyn Measure, set: HeroSet, ctl: HeroCtl, pill: impl FnOnce(&CStr)) -> bool {
    label(d, measure, set, ctl).map(|text| pill(&text)).is_some()
}

#[cfg(test)]
#[path = "own_pills_tests.rs"]
mod tests;
