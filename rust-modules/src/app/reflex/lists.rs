//! **Reflex: Plex's Discover lists, kept.** Once a frame: is Home or Discover up, who is signed in, which
//! servers there are to ask; and the one read `plx_data::plex_lists` says is due, run on a worker.
use super::super::{AppHost, Bridge};
use plx_data::browse::SecKind;
use plx_data::plex_lists::{Job, Server};
use plx_data::stores::browse::DirectoryView;
use plx_machine::machine::MachineId;
use plx_machine::present::{PresentEvent, Provenance, Scope};
use plx_plex::plex::{ClientKey, ClientKeys, KeyedClients};
use plx_screens::registry::AppArg;
use plx_ui::dispatch::Dispatcher;
use plx_ui::reflex::OwnTab;

pub(super) fn file() -> std::path::PathBuf {
    plx_base::paths::persistent_state_root().join("reflex-lists.json")
}

/// The servers with a favourite film or show library, in the directory's order.
fn servers(directory: DirectoryView<'_>, keys: &ClientKeys) -> Vec<Server> {
    let clients = KeyedClients::new(keys, plx_plex::plex::client_for);
    let mut out: Vec<Server> = Vec::new();
    for library in directory.sections().iter().filter(|s| matches!(s.kind, SecKind::Movie | SecKind::Show)) {
        let Some(sid) = library.sid else { continue };
        let at = (library.key, library.row.pinned);
        if let Some(server) = out.iter_mut().find(|server| server.sid == sid) { server.libraries.push(at); continue; }
        let (Some(machine), Some(client)) = (keys.machine_of(sid), clients.client(sid)) else { continue };
        out.push(Server { machine: machine.to_owned(), sid, client, at: ClientKey::of(client), libraries: vec![at] });
    }
    out.retain(|server| server.libraries.iter().any(|(_, favourite)| *favourite));
    out
}

impl Bridge<'_> {
    pub(in super::super) fn lists_pump(&mut self, d: &mut Dispatcher<AppHost>, now: u32) {
        // a recording is made and played without these reads
        if self.retained.home_io.is_some() || !plx_data::one_title::on() { return; }
        let open = d.nav.top_page().is_some_and(|page| page.arg == AppArg::Home || page.arg == AppArg::Reflex(OwnTab::Discover));
        let retained = &mut *self.retained;
        let (keys, directory) = (&retained.client_keys, retained.directory.view());
        let (moved, job) = retained.reflex.lists.pump(open, now,
            file,
            || Self::watchlist_input().auth().cloned(), || servers(directory, keys));
        if moved {
            self.stores.hubs.relist();
            if open { d.present.note_in_scope(Scope::Page, PresentEvent::Damage(Provenance::Landing(MachineId::Nav))); }
        }
        if let Some(job) = job { super::on_worker("plex-lists", job, Job::run, Job::refuse); }
    }
}
