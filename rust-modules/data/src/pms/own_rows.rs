//! **Reflex: Home's own rows**, in their order, over the catalog upstream publishes. The catalog,
//! its fetches, its paging and what it holds in memory are untouched: this is what `HubsView` reads
//! instead of the catalog's row list while `one_title` is on.
//!
//! * *Continue watching, TV shows*: the merged deck's episodes. It keeps the deck's identity, for what
//!   upstream does by it: a tile that stays its show's when the next episode takes its place.
//! * *Continue watching, Films*: the same deck's films. Either row pages the whole deck.
//! * *Top 10* and *Trending*, shows then films (`plex_lists`): what of them the servers hold.
//! * *Recently added*: every server's and library's Recently Added as one row, newest first, a title once.
use super::*;

pub const FILMS: &str = "reflex.films";
pub const RECENT: &str = "reflex.recent";

pub(super) struct OwnRow {
    /// Empty for the deck's own row.
    id: &'static str,
    title: String,
    /// The quieter word after the title.
    of: &'static str,
    items: Vec<Arc<PmsMovie>>,
    /// The catalog row it is made of (its first), which is what the store holds and pages.
    pub(super) catalog: usize,
}

/// The rows, or `None` while the switch is off or there is nothing to put in any: the page then
/// reads the catalog's own.
pub(super) fn of(items: &[Arc<PmsMovie>], hubs: &[HubRow], ledger: &crate::viewledger::ViewLedger) -> Option<Vec<OwnRow>> {
    if !crate::one_title::on() { return None; }
    let cards = |hub: &HubRow| items.get(hub.start..hub.start + hub.len).unwrap_or_default();
    let mut rows = Vec::new();
    if let Some((at, deck)) = hubs.iter().enumerate().find(|(_, hub)| hub.hub_id == DECK_ID) {
        let (episodes, films): (Vec<_>, Vec<_>) = cards(deck).iter().cloned().partition(|m| m.kind == 3);
        let title = plx_os::i18n::msg::reflex_home_continue();
        rows.push(OwnRow { id: "", title: title.into(), of: plx_os::i18n::msg::reflex_home_of_shows(), items: episodes, catalog: at });
        rows.push(OwnRow { id: FILMS, title: title.into(), of: plx_os::i18n::msg::reflex_home_of_films(), items: films, catalog: at });
    }
    // Over a catalog only: Home with nothing of its own is loading, empty or failed, and says so.
    for list in crate::plex_lists::rows().iter().filter(|_| !hubs.is_empty()) {
        let items = list.items.iter().map(|card| current(card, items, ledger)).collect();
        rows.push(OwnRow { id: list.id, title: list.title.clone(), of: "", items, catalog: 0 });
    }
    let recent = || hubs.iter().enumerate().filter(|(_, hub)| hub.hub_id.contains("recent") && !personal_video_hub(&hub.hub_id));
    if let Some((at, _)) = recent().next() {
        // a row the store let go of is empty slots, which name nothing
        let mut all: Vec<&Arc<PmsMovie>> = recent().flat_map(|(_, hub)| cards(hub)).filter(|m| !m.rk.is_empty()).collect();
        all.sort_by_key(|m| std::cmp::Reverse(m.added_at));
        let mut kept: Vec<Arc<PmsMovie>> = Vec::new();
        for m in all {
            if kept.len() == MAX_SHELF_ITEMS { break; }
            let twice = kept.iter().any(|k| plx_plex::plex::same_item((k.sid, &k.rk), (m.sid, &m.rk)));
            if !twice && !crate::one_title::held(kept.iter().map(|k| &**k), m) { kept.push(Arc::clone(m)); }
        }
        rows.push(OwnRow { id: RECENT, title: plx_os::i18n::msg::reflex_home_recent().into(), of: "", items: kept, catalog: at });
    }
    rows.retain(|row| !row.items.is_empty());
    (!rows.is_empty()).then_some(rows)
}

/// A list's card as Home would show it now: the catalog's own where it holds the title, else the card
/// with what has been marked since.
fn current(card: &Arc<PmsMovie>, items: &[Arc<PmsMovie>], ledger: &crate::viewledger::ViewLedger) -> Arc<PmsMovie> {
    if let Some(held) = items.iter().find(|m| plx_plex::plex::same_item((m.sid, &m.rk), (card.sid, &card.rk))) { return Arc::clone(held); }
    let mut card = (**card).clone();
    ledger.patch(0, [&mut card]);
    Arc::new(card)
}

/// The rows over the catalog as it stands. False when there is none, or it shows upstream's rows.
pub(crate) fn relist(state: &mut PmsState) -> bool {
    let Some(held) = &state.published else { return false };
    let Some(own) = of(&held.items, &held.hubs, &state.ledger) else { return false };
    let next = HomeCatalog { own: Some(Arc::new(own)), ..(**held).clone() };
    state.published = Some(Arc::new(next));
    state.catalog_gen = state.catalog_gen.wrapping_add(1);
    true
}

impl OwnRow {
    pub(super) fn hub<'a>(&'a self, hubs: &[HubRow]) -> HubRef<'a> {
        let deck = hubs.get(self.catalog).filter(|_| matches!(self.id, "" | FILMS));
        HubRef {
            identity: Some(match self.id {
                "" => HubIdentity::ContinueWatching,
                id => HubIdentity::Identifier { sid: ServerId::UNSET, id, key: "" },
            }),
            title: &self.title, source: self.of, total: self.items.len(), items: &self.items,
            offset: deck.map_or(0, |hub| hub.offset), more: deck.is_some_and(|hub| hub.more),
            landscape: false, epoch: hubs.get(self.catalog).map_or(0, |hub| hub.epoch),
        }
    }
}

/// Test hook: Home with `deck` as its deck, over one row that is not ours.
#[cfg(any(test, feature = "test-support"))]
pub fn seed_deck_for_test(state: &mut PmsState, adapter: &Arc<PmsAdapter>, deck: Vec<PmsMovie>) {
    seed_deck_home_for_test(state, adapter, deck.len());
    let source = state.srcs[0].last.as_mut().expect("just seeded");
    for (slot, card) in source.cw.iter_mut().zip(deck) { slot.m = Arc::new(card); }
    source.lane = Default::default();
    settle_deck(&mut state.srcs, true);
    let build = merge_with_scope(&state.srcs, &BrowseScope::standalone());
    commit(state, build, None);
}

#[cfg(test)]
#[path = "own_rows_tests.rs"]
mod tests;
