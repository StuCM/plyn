//! Reflex: *All libraries* at the head of the libraries menu, for the grid that shows them as one.
use super::*;
use plx_data::browse::reflex;

const EVERY: &str = "all-libraries";

/// The library being browsed, and its server.
fn current<'a>(directory: DirectoryView<'a>) -> Option<&'a plx_data::browse::view::SectionView> {
    directory.sections().get(directory.current()?)
}

/// Upstream's libraries menu under a row for all of them, which is the ticked one while they are together.
pub(super) fn draft(kind: LibraryMenuKind, arg: &LibraryMenuArg, directory: DirectoryView<'_>) -> Option<MenuDraft> {
    let (at, now) = (directory.current()?, current(directory)?);
    if kind != LibraryMenuKind::Sources || arg.folded.len() < 2 || !reflex::offered(now.kind) { return None; }
    let together = now.sid.is_some_and(|sid| reflex::planned(sid, now.key));
    let mut sections = directory.sections().to_vec();
    if together { sections[at].row.current = false; }
    let groups: Vec<SrcGroup> = directory.sources().iter().map(|(_, group)| group.clone()).collect();
    let mut draft = source_draft(directory.epoch().unwrap_or(0), at, &groups, &sections, &arg.folded, directory.refreshing());
    let all = choice(MenuSection::new(""), EVERY.into(), Action::All,
        Row::new(plx_os::i18n::msg::reflex_library_all()).checked(together));
    draft.form = MenuForm::new().section(all).then(draft.form);
    if together { draft.selected = Some(EVERY.into()); }
    draft.stamp.extend([13, u8::from(together)]);
    Some(draft)
}

/// One library was picked, or all: the grid of the library picked follows when the menu has closed.
pub(super) fn pick(directory: DirectoryView<'_>, all: bool) -> Option<SectionAddress> {
    let now = current(directory)?;
    reflex::pick(now.kind, !all);
    section_target(directory.epoch()?, now).map(|(_, target)| target)
}

#[cfg(test)]
#[path = "reflex_tests.rs"]
mod tests;
