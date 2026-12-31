//! **Reflex: the children the Kids page says hello to**, as a grown-up typed them in Settings. One list
//! per television, kept in the app's own files and nowhere else: no log line, probe or state names one,
//! only how many there are.
use std::borrow::Cow;
use std::sync::{Mutex, MutexGuard};

/// The longest name, in characters.
pub const LONGEST: usize = 20;
/// The most names.
pub const MOST: usize = 6;

/// Why a name was not taken.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused { Empty, Taken, Full }

#[derive(Default)]
struct Names {
    list: Vec<String>,
    /// Counts the changes, for a page that shows the list.
    version: u32,
    /// The app is recording itself: nothing is read, written or let through as typed.
    withheld: bool,
    /// The keyboard is up for a name.
    typing: bool,
    unsaved: bool,
}

/// `text` as a name: one line, single spaces, no longer than [`LONGEST`].
fn tidy(text: &str) -> String {
    let words: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let line = words.split_whitespace().collect::<Vec<_>>().join(" ");
    line.chars().take(LONGEST).collect::<String>().trim_end().to_owned()
}

impl Names {
    const NEW: Self = Self { list: Vec::new(), version: 0, withheld: false, typing: false, unsaved: false };

    /// The names in a file, as many of them as can be read.
    fn read(bytes: &[u8]) -> Vec<String> {
        let file: serde_json::Value = serde_json::from_slice(bytes).unwrap_or_default();
        let mut names = Self::NEW;
        for name in file["names"].as_array().into_iter().flatten().filter_map(|name| name.as_str()) {
            let _ = names.put(None, name);
        }
        names.list
    }

    /// `text` in place of the name at `at`, or as one more.
    fn put(&mut self, at: Option<usize>, text: &str) -> Result<(), Refused> {
        let name = tidy(text);
        if name.is_empty() { return Err(Refused::Empty); }
        let same = |other: &String| other.to_lowercase() == name.to_lowercase();
        if self.list.iter().enumerate().any(|(i, other)| Some(i) != at && same(other)) { return Err(Refused::Taken); }
        match at.filter(|at| *at < self.list.len()) {
            Some(at) if self.list[at] == name => return Ok(()),
            Some(at) => self.list[at] = name,
            None if self.list.len() >= MOST => return Err(Refused::Full),
            None => self.list.push(name),
        }
        self.changed();
        Ok(())
    }

    fn remove(&mut self, at: usize) {
        if at < self.list.len() {
            self.list.remove(at);
            self.changed();
        }
    }

    fn changed(&mut self) {
        self.version = self.version.wrapping_add(1);
        self.unsaved = true;
    }
}

static NAMES: Mutex<Names> = Mutex::new(Names::NEW);

fn names() -> MutexGuard<'static, Names> {
    NAMES.lock().unwrap_or_else(|e| e.into_inner())
}

/// What boot found on disk, if anything.
pub fn load(bytes: Option<&[u8]>) {
    let mut names = names();
    let version = names.version.wrapping_add(1);
    *names = Names { list: bytes.map(Names::read).unwrap_or_default(), version, ..Names::NEW };
}

/// The app is recording itself, or playing a recording: start with no names and keep none.
pub fn withhold() {
    load(None);
    names().withheld = true;
}

/// What to write to disk, once after each change.
pub fn unsaved() -> Option<Vec<u8>> {
    let mut names = names();
    if !std::mem::take(&mut names.unsaved) || names.withheld { return None; }
    serde_json::to_vec(&serde_json::json!({ "names": names.list })).ok()
}

pub fn list() -> Vec<String> {
    names().list.clone()
}

pub fn version() -> u32 {
    names().version
}

pub fn add(text: &str) -> Result<(), Refused> {
    names().put(None, text)
}

/// The name at `at` becomes `text`; one that is gone is not brought back.
pub fn change(at: usize, text: &str) -> Result<(), Refused> {
    let mut names = names();
    if at < names.list.len() { names.put(Some(at), text) } else { Ok(()) }
}

pub fn remove(at: usize) {
    names().remove(at);
}

/// The keyboard goes up, or down, for a name.
pub fn typing(up: bool) {
    names().typing = up;
}

/// `text` as it may be recorded: its letters are hidden while a name is typed in a recorded session.
pub fn recordable(text: &str) -> Cow<'_, str> {
    let names = names();
    if !(names.withheld && names.typing) { return Cow::Borrowed(text); }
    Cow::Owned(text.chars().map(|c| if c.is_whitespace() { c } else { 'x' }).collect())
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
