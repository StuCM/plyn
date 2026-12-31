//! **Reflex: the Kids page's reads, started.** Once a frame: which tab is on screen, the libraries to
//! ask, and the one read `plx_data::kids` says is due, run on a worker.
use super::bridge::{AppHost, Bridge};
use plx_machine::machine::MachineId;
use plx_machine::present::{PresentEvent, Provenance, Scope};
use plx_plex::plex::KeyedClients;
use plx_ui::dispatch::Dispatcher;

impl Bridge<'_> {
    pub(super) fn kids_pump(&mut self, d: &mut Dispatcher<AppHost>, now: u32) {
        let open = d.nav.top_page().and_then(|page| page.inst.as_ref()?.screen.as_any()?
            .downcast_ref::<plx_screens::library::KidsScreen>().map(|kids| kids.tab()));
        let retained = &mut *self.retained;
        let keys = &retained.client_keys;
        let directory = retained.directory.view();
        let (changed, job) = retained.kids.pump(open, now,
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
