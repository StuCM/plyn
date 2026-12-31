//! **Reflex: the PIN that keeps a child on the Kids page.** Off until a grown-up sets one there.
//! While it is on, leaving the page asks for it, and a restart comes back to the page. It keeps a
//! small child in, no more: four digits, kept as they are in the app's own files.
//!
//! One per television, read by the pages, the app and the detail worker alike.
use std::sync::{Mutex, MutexGuard};

pub const LEN: usize = 4;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Lock {
    pin: Option<String>,
    /// A child is on the page, or on a title opened from it.
    inside: bool,
    #[serde(skip)]
    was_here: bool,
    #[serde(skip)]
    unsaved: bool,
}

impl Lock {
    const NEW: Self = Self { pin: None, inside: false, was_here: false, unsaved: false };

    fn read(bytes: &[u8]) -> Self {
        let mut lock: Self = serde_json::from_slice(bytes).unwrap_or_default();
        lock.pin = lock.pin.filter(|pin| pin.len() == LEN && pin.bytes().all(|b| b.is_ascii_digit()));
        lock.inside &= lock.pin.is_some();
        lock
    }

    fn put(&mut self, pin: Option<String>, inside: bool) {
        if self.pin != pin || self.inside != inside { self.unsaved = true; }
        (self.pin, self.inside) = (pin, inside);
    }

    /// One frame of the app: is the Kids page on the stack? Arriving there closes the door.
    fn here(&mut self, here: bool) {
        if here && !self.was_here && self.pin.is_some() { self.put(self.pin.clone(), true); }
        self.was_here = here;
    }
}

static LOCK: Mutex<Lock> = Mutex::new(Lock::NEW);

fn lock() -> MutexGuard<'static, Lock> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// What boot found on disk, if anything.
pub fn load(bytes: Option<&[u8]>) {
    *lock() = bytes.map(Lock::read).unwrap_or(Lock::NEW);
}

/// What to write to disk, once after each change.
pub fn unsaved() -> Option<Vec<u8>> {
    let mut lock = lock();
    if !std::mem::take(&mut lock.unsaved) { return None; }
    serde_json::to_vec(&*lock).ok()
}

/// Is there a PIN?
pub fn on() -> bool {
    lock().pin.is_some()
}

/// Is a child being kept in?
pub fn holds() -> bool {
    lock().inside
}

pub fn opens(pin: &str) -> bool {
    lock().pin.as_deref() == Some(pin)
}

/// Set on the Kids page, so the child is inside from here.
pub fn set(pin: &str) {
    lock().put(Some(pin.to_owned()), true);
}

pub fn clear() {
    lock().put(None, false);
}

/// The PIN was right and the page is being left.
pub fn leave() {
    let mut lock = lock();
    let pin = lock.pin.clone();
    lock.put(pin, false);
}

pub fn here(here: bool) {
    lock().here(here);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arriving_closes_the_door_and_leaving_with_the_pin_opens_it() {
        let mut lock = Lock::NEW;
        lock.here(true);
        assert!(!lock.inside, "no PIN, no lock");
        lock.here(false);
        lock.put(Some("1234".into()), false);
        lock.here(true);
        assert!(lock.inside);
        lock.put(lock.pin.clone(), false);
        lock.here(true);
        assert!(!lock.inside, "the page is still up for the frames it takes to leave");
        lock.here(false);
        lock.here(true);
        assert!(lock.inside);
    }

    #[test]
    fn a_restart_keeps_the_child_in_and_a_bad_file_is_no_lock() {
        let mut lock = Lock::NEW;
        lock.put(Some("0042".into()), true);
        let read = Lock::read(&serde_json::to_vec(&lock).unwrap());
        assert!(read.inside && read.pin.as_deref() == Some("0042") && !read.unsaved);
        for bad in ["", "{", r#"{"pin":"12","inside":true}"#, r#"{"pin":"12a4","inside":true}"#, r#"{"inside":true}"#] {
            assert_eq!(Lock::read(bad.as_bytes()), Lock::NEW, "{bad}");
        }
    }
}
