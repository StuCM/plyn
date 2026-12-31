//! **Reflex: the switch for its own page layout**: the shorter top bar and the library pages' tabs.
//! Off until boot turns it on, so upstream's tests grade upstream's layout. The UI thread's own:
//! boot, the bar and the pages all run on it, and a test's switch cannot reach another test.
use std::cell::Cell;

thread_local!(static ON: Cell<bool> = const { Cell::new(false) });

pub fn show(on: bool) {
    ON.set(on);
}

pub fn on() -> bool {
    ON.get()
}
