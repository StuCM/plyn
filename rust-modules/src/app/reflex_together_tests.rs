//! Reflex: which libraries are shown as one, on the shared route rig ([`World`]).
use super::super::test_support::*;
use super::super::*;
use plx_data::browse::{reflex, SecKind};
use plx_plex::plex::ServerId;
use plx_ui::reflex::OwnTab;

struct Off;
impl Drop for Off {
    fn drop(&mut self) {
        plx_appkit::own_layout::show(false);
        plx_data::one_title::show(false);
        reflex::set(Default::default(), true, |_| false);
    }
}

/// The favourite libraries of `kind`: server and section.
fn favourites(w: &mut World, kind: SecKind) -> Vec<(ServerId, i64)> {
    let rig = w.bridge.bridge();
    let directory = rig.browse_directory();
    directory.sections().iter().filter(|s| s.row.pinned && s.kind == kind).filter_map(|s| Some((s.sid?, s.key))).collect()
}

fn favour_all(w: &mut World) {
    let mut rig = w.bridge.bridge();
    let libs = (0..rig.browse_directory().sections().len()).map(|at| (at, true)).collect();
    rig.browse_run(plx_data::stores::browse::BrowseCmd::ApplyPins { libs, live_tv: None });
}

fn planned(ids: &[(ServerId, i64)]) -> Vec<bool> {
    ids.iter().map(|&(sid, key)| reflex::planned(sid, key)).collect()
}

#[test]
fn a_kinds_favourites_are_one_except_over_the_servers_page() {
    let _off = Off;
    plx_appkit::own_layout::show(true);
    plx_data::one_title::show(true);
    let mut w = World::new("own-together");
    show_page(&mut w.d, AppArg::Home);
    favour_all(&mut w);
    w.frames(40);
    let kinds = [SecKind::Movie, SecKind::Show].map(|kind| favourites(&mut w, kind));
    assert!(kinds.iter().any(|ids| ids.len() > 1), "premise: two favourites of a kind {kinds:?}");
    for ids in &kinds {
        assert_eq!(planned(ids), vec![ids.len() > 1; ids.len()]);
    }
    nav_select_tab(&mut w.d, AppArg::Reflex(OwnTab::Servers));
    w.frames(60);
    for ids in &kinds {
        assert_eq!(planned(ids), vec![false; ids.len()], "a library opened from Servers is that one");
    }
}

#[test]
fn switched_off_nothing_is_planned() {
    let _off = Off;
    let mut w = World::new("own-together-off");
    show_page(&mut w.d, AppArg::Home);
    favour_all(&mut w);
    w.frames(40);
    for kind in [SecKind::Movie, SecKind::Show] {
        assert!(!planned(&favourites(&mut w, kind)).contains(&true));
    }
}
