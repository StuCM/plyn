//! Reflex: the rows of a library that is not the one being browsed.
use super::{BrowseStore, HubsSnapshot};

impl BrowseStore {
    pub fn hubs_of(&self, section: usize) -> HubsSnapshot {
        self.state.hubs_snapshot(section)
    }
}
