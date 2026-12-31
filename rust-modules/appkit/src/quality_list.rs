//! **Reflex: the Quality list**, the film page's rows over `plx_media::route::film_rows`: a picture
//! size each, what the server does for it, and the check mark on the one Play takes now.
//!
//! A row travels as a [`MediaId`] below zero, which no server gives a file, so it is reported through
//! the Select Version list's own message and no upstream message or recorded shape changes.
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

pub fn section<Id: FormId, D>(
    rows: &[FilmQualityRow], now: Option<FilmQuality>, id: impl Fn(u16) -> Id, unavailable: Option<&str>,
) -> FormSection<Id, MediaId, D> {
    let mut sec = FormSection::new(plx_os::i18n::msg::widgets_menu_quality());
    for (n, row) in rows.iter().enumerate() {
        let size = row.size();
        let mut face = Row::new(size.label()).checked(now.is_some_and(|c| c.size == size));
        if let Some(choice) = row.choice() {
            face = face.detail(if choice.converts {
                plx_os::i18n::msg::browse_detail_converts()
            } else {
                plx_os::i18n::msg::browse_detail_direct_play()
            });
        }
        sec = sec.item(id(n as u16), RowKind::Button, id_of(size), face).disabled(unavailable.is_some() || row.choice().is_none());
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
