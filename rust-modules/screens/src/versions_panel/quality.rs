//! **Reflex: the Select Version panel over the film's sizes** (`plx_appkit::quality_list`) in place of
//! its files, on a film's page. The failure screen keeps upstream's list: it offers the failed item's files.
use super::*;
use plx_data::metadata::MetadataView;
use plx_appkit::quality_list::Line;
use plx_media::route::FilmQuality;

fn rows<'a>(meta: MetadataView<'a>, arg: &VersionsArg) -> Option<(Vec<Line<'a>>, Option<FilmQuality>)> {
    if arg.source != Source::Page || !plx_appkit::quality_list::on() { return None; }
    crate::registry::versions_page(meta, arg).map(|d| plx_appkit::quality_list::lines(meta, d)).filter(|(rows, _)| !rows.is_empty())
}

/// The panel, opened on the size Play takes; `None` where upstream's list of files is the one to show.
pub fn open(meta: MetadataView<'_>, entry: EntryId, arg: &VersionsArg, can_play: bool) -> Option<VersionsPanelScreen> {
    let (rows, now) = rows(meta, arg)?;
    let mut menu = Menu::new(host_of(arg), Class::Picker, plx_ui::table_screen::BAND_BASE);
    let unavailable = (!can_play).then(plx_os::i18n::msg::browse_detail_no_playback);
    let opening = rows.iter().position(|r| now.is_some_and(|c| c.size == r.size())).unwrap_or(0);
    menu.step(Event::ReplaceRoot { slide: None }, &mut |page| {
        page.is_none().then(|| {
            let form = Form::new().section(plx_appkit::quality_list::section(&rows, now, VersionRow, unavailable));
            Page::root(form).initial(Some(VersionRow(opening as u16)))
        })
    });
    let versions = rows.iter().map(|r| plx_appkit::quality_list::id_of(r.size())).collect();
    Some(VersionsPanelScreen { entry, arg: arg.clone(), versions, menu })
}
