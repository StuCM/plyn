//! **Reflex: the Kids page's reads, started.** Once a frame: which tab is on screen, the libraries to
//! ask, and the one read `plx_data::kids` says is due, run on a worker.
use super::super::{AppHost, Bridge};
use plx_data::kids::lock;
use plx_machine::machine::MachineId;
use plx_machine::present::{PresentEvent, Provenance, Scope};
use plx_plex::plex::KeyedClients;
use plx_screens::registry::{AppArg, ContentArg};
use plx_ui::dispatch::Dispatcher;
use plx_ui::reflex::OwnTab;

fn lock_file() -> std::path::PathBuf {
    plx_base::paths::persistent_state_root().join("reflex-kids.json")
}

/// Boot: the PIN, if a grown-up set one, and whether a child was on the page when the app ended.
pub(in crate::app) fn load_lock() {
    lock::load(std::fs::read(lock_file()).ok().as_deref());
}

/// May a child kept on the Kids page not open this from a title's page? A person, a collection or a
/// title from elsewhere leads out to films for adults; the title's own seasons and episodes do not.
pub(in crate::app) fn keeps_in(arg: &ContentArg) -> bool {
    lock::holds() && !matches!(arg, ContentArg::Detail { .. })
}

/// Keep a child in: whatever moved the app off the Kids page (a restart, a link from the television's
/// own search, a remote on a phone), go back there.
fn keep_in(d: &mut Dispatcher<AppHost>) {
    let entries = &d.nav.tabs.stack.entries;
    let here = entries.iter().any(|page| page.arg == AppArg::Reflex(OwnTab::Kids));
    let signed_in = entries.first().is_some_and(|page| page.arg == AppArg::Home);
    lock::here(here);
    if lock::holds() && signed_in && !here && !d.has_parked_nav(|_| true) {
        super::super::nav_select_tab(d, AppArg::Reflex(OwnTab::Kids));
    }
    if let Some(bytes) = lock::unsaved() {
        let _ = plx_base::storage_worker::submit_retained(move || {
            if plx_base::paths::ensure_persistent_state_root().is_err()
                || plx_plex::plex::session::write_atomic(&lock_file(), &bytes).is_err() {
                plx_base::eventlog::log("kids: the PIN could not be saved");
            }
        });
    }
}

impl Bridge<'_> {
    pub(in super::super) fn kids_pump(&mut self, d: &mut Dispatcher<AppHost>, now: u32) {
        keep_in(d);
        let open = d.nav.top_page().and_then(|page| page.inst.as_ref()?.screen.as_any()?
            .downcast_ref::<plx_screens::library::KidsScreen>().map(|kids| kids.tab()));
        let retained = &mut *self.retained;
        let keys = &retained.client_keys;
        let directory = retained.directory.view();
        let (changed, job) = retained.reflex.kids.pump(open, now,
            || plx_data::kids::libraries(directory, |sid| KeyedClients::new(keys, plx_plex::plex::client_for).client(sid)), retained.hubs.view());
        if changed && open.is_some() {
            d.present.note_in_scope(Scope::Page, PresentEvent::Damage(Provenance::Landing(MachineId::Nav)));
        }
        let Some(job) = job else { return };
        let slot = std::sync::Arc::new(std::sync::Mutex::new(Some(job)));
        let taken = std::sync::Arc::clone(&slot);
        let take = |slot: &std::sync::Mutex<Option<plx_data::kids::Job>>| slot.lock().unwrap_or_else(|e| e.into_inner()).take();
        if !plx_base::task::spawn_small("kids-rows", move || if let Some(job) = take(&taken) { job.run() }) {
            if let Some(job) = take(&slot) { job.refuse(); }
        }
    }
}
