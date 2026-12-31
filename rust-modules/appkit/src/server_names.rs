//! **Reflex: servers called by their own names** on the film page's server button and list, where
//! upstream names the library and its owner. Off until boot turns it on.
use plx_plex::plex::ServerId;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static ON: AtomicBool = AtomicBool::new(false);

pub fn show(on: bool) {
    ON.store(on, Relaxed);
}

/// What the server calls itself, `None` while the names are off or it has not said.
pub fn name_of(sid: ServerId) -> Option<&'static str> {
    if !ON.load(Relaxed) {
        return None;
    }
    plx_plex::plex::server_facts(sid).map(|f| f.name.trim()).filter(|n| !n.is_empty())
}
