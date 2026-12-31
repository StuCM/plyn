//! **Reflex: the Quality list**, the film page's rows over `plx_media::route::film_rows`: a picture
//! size each, what the server does for it, and the check mark on the one Play takes now.
//!
//! A row travels as a [`MediaId`] below zero, which no server gives a file, so it is reported through
//! the Select Version list's own message and no upstream message or recorded shape changes.
use plx_data::metadata::{AltCopy, Detail, MetadataView};
use plx_media::route::{FilmQuality, FilmQualityRow, FilmSize};
use plx_plex::plex::MediaId;
use plx_ui::form::{FormId, FormSection, RowKind};
use plx_ui::table::Row;
use std::cell::Cell;

thread_local!(static ON: Cell<bool> = const { Cell::new(false) });

/// The list and its button, off until boot turns them on. The UI thread's own, as `own_layout`'s is.
pub fn show(on: bool) {
    ON.set(on);
}

pub fn on() -> bool {
    ON.get()
}

pub fn id_of(size: FilmSize) -> MediaId {
    MediaId(-1 - size as i64)
}

/// The size a reported id stands for, `None` for a file's own id.
pub fn size_of(id: MediaId) -> Option<FilmSize> {
    FilmSize::ALL.into_iter().find(|s| id_of(*s) == id)
}

/// One line of the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line<'a> {
    Here(FilmQualityRow),
    /// A size this copy cannot give and the server's copy in the named library can.
    In(FilmSize, &'a str),
}

impl Line<'_> {
    pub fn size(self) -> FilmSize {
        match self { Line::Here(row) => row.size(), Line::In(size, _) => size }
    }
}

/// The server's copies of the page's film or episode in its other libraries. A show has none here: its
/// Quality list is of an episode, and the copies are of the show.
fn beside<'a>(meta: MetadataView<'a>, d: &Detail) -> impl Iterator<Item = &'a AltCopy> + Clone {
    let own = |c: &AltCopy| c.sid == d.sid && c.rk == d.rk;
    let copies = if plx_data::one_title::on() && d.play_rk() == d.rk { meta.alt_copies(d.sid, &d.rk) } else { &[] };
    let library = copies.iter().find(|c| own(c)).map(|c| &c.library);
    let sid = d.sid;
    copies.iter().filter(move |c| library.is_some_and(|own| c.sid == sid && c.library != *own) && c.width > 0)
}

/// The one of `copies` to go to for `size`: a file of that size before a larger one made smaller. 4K is
/// never made smaller, here as on the copy's own page.
fn copy_for<'a>(copies: impl Iterator<Item = &'a AltCopy>, size: FilmSize) -> Option<&'a AltCopy> {
    let of = |c: &AltCopy| FilmSize::of(c.width, c.height);
    copies.filter(|c| of(c) == size || of(c) < size && of(c) != FilmSize::K4).max_by_key(|c| (of(c), c.width))
}

/// The Quality list: this copy's own rows, and the sizes only another library of the server has.
pub fn lines<'a>(meta: MetadataView<'a>, d: &Detail) -> (Vec<Line<'a>>, Option<FilmQuality>) {
    let (rows, now) = plx_media::route::film_rows(d);
    if rows.is_empty() { return (Vec::new(), now); }
    let copies = beside(meta, d);
    let lines = FilmSize::ALL.into_iter().filter_map(|size| {
        let own = rows.iter().find(|r| r.size() == size).copied();
        if own.is_some_and(|r| r.choice().is_some()) { return own.map(Line::Here); }
        copy_for(copies.clone(), size).map(|c| Line::In(size, &c.library)).or(own.map(Line::Here))
    }).collect();
    (lines, now)
}

/// The copy to open for `size`, `None` when this one gives it or none does.
pub fn elsewhere<'a>(meta: MetadataView<'a>, d: &Detail, size: FilmSize) -> Option<&'a AltCopy> {
    lines(meta, d).0.iter().any(|l| matches!(l, Line::In(of, _) if *of == size)).then(|| copy_for(beside(meta, d), size))?
}

pub fn section<Id: FormId, D>(
    rows: &[Line<'_>], now: Option<FilmQuality>, id: impl Fn(u16) -> Id, unavailable: Option<&str>,
) -> FormSection<Id, MediaId, D> {
    let mut sec = FormSection::new(plx_os::i18n::msg::widgets_menu_quality());
    for (n, row) in rows.iter().enumerate() {
        let size = row.size();
        let mut face = Row::new(size.label()).checked(now.is_some_and(|c| c.size == size));
        let choice = match row { Line::Here(row) => row.choice(), Line::In(..) => None };
        if let Line::In(_, library) = row { face = face.detail(*library); }
        if let Some(choice) = choice {
            face = face.detail(if choice.converts {
                plx_os::i18n::msg::browse_detail_converts()
            } else {
                plx_os::i18n::msg::browse_detail_direct_play()
            });
        }
        sec = sec.item(id(n as u16), RowKind::Button, id_of(size), face).disabled(unavailable.is_some() || matches!(row, Line::Here(row) if row.choice().is_none()));
    }
    match unavailable { Some(why) => sec.note(why), None => sec }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_size_has_an_id_no_file_can_have_and_comes_back_from_it() {
        for size in FilmSize::ALL {
            assert!(id_of(size).0 < 0);
            assert_eq!(size_of(id_of(size)), Some(size));
        }
        assert_eq!(size_of(MediaId(3086)), None);
        assert_eq!(size_of(MediaId(0)), None);
    }
}
