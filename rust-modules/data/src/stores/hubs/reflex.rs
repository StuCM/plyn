//! Reflex: Home's own rows made again when what they are made of beside the catalog has moved.
use super::HubsStore;

impl HubsStore {
    /// Plex's lists have landed: put their rows on Home, or take them off.
    pub fn relist(&mut self) {
        if crate::pms::own_rows::relist(&mut self.state) { self.bump(); }
    }
}
