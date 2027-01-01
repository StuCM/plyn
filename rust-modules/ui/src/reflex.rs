//! **Reflex: the pages this fork adds to the strip**, as one slot in upstream's alphabets. Upstream's
//! `AppArg`, `HomeTab` and `Pill` each hold a single `Reflex(OwnTab)`; which pages there are is said here
//! and in `plx_screens::registry::reflex`, so a page is added without another upstream edit.
use crate::dispatch::STRIP_BASE;

pub mod numbers;

/// Append only: a page's place is its strip key, its screen id and its recorded tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum OwnTab {
    Discover,
    Kids,
    Servers,
}

impl OwnTab {
    pub const ALL: [OwnTab; 3] = [OwnTab::Discover, OwnTab::Kids, OwnTab::Servers];

    /// Clear of the strip keys upstream allocates forward from `STRIP_BASE`.
    pub const FIRST_KEY: u32 = STRIP_BASE + 16;
    pub const LAST_KEY: u32 = Self::FIRST_KEY + Self::ALL.len() as u32 - 1;

    pub const fn key(self) -> u32 {
        Self::FIRST_KEY + self as u32
    }

    pub fn of_key(key: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|tab| tab.key() == key)
    }

    /// The page's screen id and recorded tag: clear of upstream's pages and of `Extension`'s 1000.
    pub const fn id(self) -> u32 {
        500 + self as u32
    }

    /// The route word, the heartbeat word and the strip's accessibility name.
    pub const fn word(self) -> &'static str {
        match self {
            OwnTab::Discover => "discover",
            OwnTab::Kids => "kids",
            OwnTab::Servers => "servers",
        }
    }
}

/// This fork's rows of `dispatch::STRIP_NAMES`.
pub(crate) const STRIP_NAMES: &[(u32, &str)] = &[
    (OwnTab::Discover.key(), OwnTab::Discover.word()),
    (OwnTab::Kids.key(), OwnTab::Kids.word()),
    (OwnTab::Servers.key(), OwnTab::Servers.word()),
];

/// A key or a name upstream comes to allocate itself fails the build here.
const _: () = {
    let mut i = 0;
    while i < crate::widgets::TAB_KEYS.len() {
        assert!(crate::widgets::TAB_KEYS[i] < OwnTab::FIRST_KEY || crate::widgets::TAB_KEYS[i] > OwnTab::LAST_KEY);
        i += 1;
    }
    assert!(STRIP_NAMES.len() == OwnTab::ALL.len());
};

#[cfg(test)]
mod tests {
    use super::*;

    /// The values the recordings and the television's saved state already carry.
    #[test]
    fn a_page_keeps_its_key_its_id_and_its_name() {
        let golden = [(OwnTab::Discover, STRIP_BASE + 16, 500, "discover"), (OwnTab::Kids, STRIP_BASE + 17, 501, "kids"),
            (OwnTab::Servers, STRIP_BASE + 18, 502, "servers")];
        assert_eq!(golden.map(|(tab, ..)| tab), OwnTab::ALL);
        for (tab, key, id, word) in golden {
            assert_eq!((tab.key(), tab.id(), tab.word()), (key, id, word));
            assert_eq!(OwnTab::of_key(key), Some(tab));
            assert!(STRIP_NAMES.contains(&(key, word)));
        }
        assert_eq!(OwnTab::of_key(OwnTab::LAST_KEY + 1), None);
    }
}
