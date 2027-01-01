use super::super::*;
use super::{draft, EVERY};
use plx_data::browse::reflex;
use plx_data::browse::SecKind;
use plx_plex::plex::{ClientKey, ServerId};

struct Off;
impl Drop for Off {
    fn drop(&mut self) { reflex::set(Default::default(), true, |_| false); }
}

fn rows(draft: MenuDraft) -> (Vec<(String, Action, bool)>, Option<String>) {
    let mut ids = Vec::new();
    let mut table = MenuTable::new(crate::registry::BAND);
    table.set(number(draft.form, &mut ids), None);
    let ticked: Vec<bool> = table.table.sections.iter().flat_map(|s| s.rows.iter()).map(|row| row.checked).collect();
    let bound = (0..table.table.n_rows() as usize).filter_map(|i| table.binding_at(i).map(|b| (b.id.clone(), b.action.clone())));
    (bound.zip(ticked).map(|((id, action), on)| (id, action, on)).collect(), draft.selected)
}

#[test]
fn all_libraries_leads_the_menu_and_carries_the_tick_until_one_is_picked() {
    let _guard = plx_base::testlock::serial();
    let session = plx_plex::plex::session::TempSession::new("menu-all-libraries");
    session.watching("u-menu-all-libraries");
    let _off = Off;
    let stores = plx_data::stores::Stores::default();
    stores.browse.borrow_mut().seed_two_source_table_for_test();
    stores.browse_run_for_test(plx_data::stores::browse::BrowseCmd::SetCur(0));
    let mut directory = plx_data::stores::browse::DirectorySnapshot::default();
    stores.capture_seeded_browse_for_test(&mut directory, plx_plex::plex::current_server());
    let films: Vec<(ServerId, i64)> = directory.view().sections().iter().filter(|s| s.kind == SecKind::Movie)
        .map(|s| (s.sid.unwrap(), s.key)).collect();
    assert_eq!(films.len(), 2, "premise: each server has a film library");
    let arg = LibraryMenuArg {
        host: plx_machine::machine::InstanceId(8),
        target: SectionAddress { epoch: 11, sid: films[0].0, section: films[0].1 },
        kind: LibraryMenuKind::Sources, anchor: [0; 4], folded: (0..4).collect(), opener: None,
    };
    assert!(draft(LibraryMenuKind::Sources, &arg, directory.view()).is_none(), "one library a kind: upstream's menu");

    let client = plx_plex::plex::client_for(plx_plex::plex::register_for_test("menu-all", "127.0.0.1", 9, "synthetic", "cid")).unwrap();
    let plan = films.iter().map(|&(sid, section)| reflex::Library { sid, section, client, at: ClientKey::of(client), down: false }).collect();
    reflex::set([plan, Vec::new()], false, |_| false);
    assert!(draft(LibraryMenuKind::Type, &arg, directory.view()).is_none(), "the other menus are upstream's");

    let (all, selected) = rows(draft(LibraryMenuKind::Sources, &arg, directory.view()).expect("offered"));
    assert!(all[0].0 == EVERY && matches!(all[0].1, Action::All) && all[0].2);
    assert_eq!(all.iter().filter(|row| row.2).count(), 1, "one tick");
    assert_eq!(selected.as_deref(), Some(EVERY));

    let target = super::pick(directory.view(), false).expect("a library is on view");
    assert_eq!((target.sid, target.section), films[0]);
    let (one, selected) = rows(draft(LibraryMenuKind::Sources, &arg, directory.view()).expect("still offered"));
    assert!(matches!(one[0].1, Action::All) && !one[0].2);
    assert_eq!(one.iter().filter(|row| row.2).count(), 1, "the library picked has the tick");
    assert_ne!(selected.as_deref(), Some(EVERY));

    super::pick(directory.view(), true);
    assert!(reflex::planned(films[1].0, films[1].1), "and all of them again");
}
