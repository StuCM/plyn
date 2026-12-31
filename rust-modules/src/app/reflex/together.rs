//! **Reflex: the favourite libraries of a kind as one.** Once a frame: which libraries those are, which
//! grids have to be read again because that changed, and the Recommended page's rows for all of them.
use super::super::{AppHost, Bridge};
use plx_data::browse::reflex::{self, shelves, Library};
use plx_data::browse::SecKind;
use plx_data::stores::browse::{BrowseCmd, DirectoryView, HubsView, LibraryWork, SectionAddress};
use plx_machine::machine::MachineId;
use plx_machine::present::{PresentEvent, Provenance, Scope};
use plx_plex::plex::{ClientKey, ClientKeys, KeyedClients};
use plx_screens::registry::AppArg;
use plx_ui::dispatch::Dispatcher;

#[derive(Default)]
pub(super) struct Together {
    rows: shelves::Together,
    /// The Recommended page on screen shows these rows.
    open: bool,
}

impl Together {
    pub(super) fn rows(&self) -> Option<HubsView<'_>> {
        self.open.then(|| self.rows.snapshot().view())
    }
}

/// The favourite libraries of `kind` in the order the viewer keeps them.
fn libraries(directory: DirectoryView<'_>, keys: &ClientKeys, kind: SecKind) -> Vec<Library> {
    let clients = KeyedClients::new(keys, plx_plex::plex::client_for);
    let sections = directory.sections();
    directory.presentation_order().iter().filter_map(|&at| sections.get(at)).filter(|s| s.row.pinned && s.kind == kind)
        .filter_map(|s| {
            let sid = s.sid?;
            let client = clients.client(sid)?;
            let down = directory.sources().iter().any(|(id, group)| *id == sid && !group.reachable());
            Some(Library { sid, section: s.key, client, at: ClientKey::of(client), down })
        }).collect()
}

fn on_worker(read: Box<dyn FnOnce() + Send>) -> bool {
    plx_base::task::spawn_small("grid-page", read)
}

impl Bridge<'_> {
    pub(in super::super) fn together_pump(&mut self, d: &mut Dispatcher<AppHost>, now: u32) {
        // a recording is made and played without these reads
        if self.retained.home_io.is_some() || !plx_data::one_title::on() { return; }
        let library = d.nav.tabs.stack.entries.iter().any(|page| page.arg.is_library_family());
        // a library opened from Servers is that library
        let plans = if super::servers(&d.nav).is_some() { Default::default() } else {
            let (directory, keys) = (self.retained.directory.view(), &self.retained.client_keys);
            [SecKind::Movie, SecKind::Show].map(|kind| libraries(directory, keys, kind))
        };
        let recommended = matches!(d.top_arg(), Some(AppArg::LibraryRecommended { .. }));
        let shown = recommended.then(|| self.recommended_of(&plans)).flatten();
        for sid in reflex::set(plans, !library, on_worker) {
            self.browse_run(BrowseCmd::ListingsChanged { sid, library_on_stack: library });
        }
        let was = std::mem::replace(&mut self.retained.reflex.together.open, shown.is_some());
        let Some(shown) = shown else {
            if !recommended && !library { self.retained.reflex.together.rows.close(); }
            return;
        };
        let rows: Vec<_> = shown.into_iter().map(|(target, section, own)| {
            // the page itself asks for its own library's rows
            if !own { self.browse_run(BrowseCmd::Addressed { target, work: LibraryWork::Hubs { may_publish: true } }); }
            ((target.sid, target.section), self.stores.browse.borrow().hubs_of(section))
        }).collect();
        let moved = self.retained.reflex.together.rows.look(&rows, now);
        if moved || !was { d.present.note_in_scope(Scope::Page, PresentEvent::Damage(Provenance::Landing(MachineId::Nav))); }
    }

    /// The libraries whose rows the page shows, its own first: address, place in the table, is it the page's own.
    fn recommended_of(&self, plans: &[Vec<Library>; 2]) -> Option<Vec<(SectionAddress, usize, bool)>> {
        let directory = self.retained.directory.view();
        let (epoch, current) = (directory.epoch()?, directory.sections().get(directory.current()?)?);
        let own = (current.sid?, current.key);
        // one library picked in Browse is the one its other pages show too
        if !reflex::planned(own.0, own.1) { return None; }
        let plan = plans.iter().find(|plan| plan.len() > 1 && plan.iter().any(|l| l.id() == own))?;
        let mut out: Vec<_> = plan.iter().filter_map(|l| {
            let section = directory.sections().iter().position(|s| (s.sid, s.key) == (Some(l.sid), l.section))?;
            Some((SectionAddress { epoch, sid: l.sid, section: l.section }, section, l.id() == own))
        }).collect();
        out.sort_by_key(|(.., own)| !own);
        Some(out)
    }
}
