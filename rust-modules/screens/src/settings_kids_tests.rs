//! Reflex: the names page, driven by keys through the real dispatcher.
use super::super::composed_tests::{consent_opened, frame, opened, path, settle_frames, walk_to, SurfaceRig};
use super::super::test_support::*;
use super::*;
use plx_machine::machine::Source;
use plx_ui::dispatch::Dispatcher;
use plx_ui::fixture::{key, tick};

struct Clean;
impl Clean {
    fn with(list: &[&str]) -> Self {
        plx_appkit::own_layout::show(true);
        names::load(None);
        for name in list { names::add(name).unwrap(); }
        Self
    }
}
impl Drop for Clean {
    fn drop(&mut self) {
        plx_appkit::own_layout::show(false);
        names::load(None);
    }
}

struct Page { d: Dispatcher<InnerHost>, rig: SurfaceRig, id: EntryId, ms: u32 }

impl Page {
    fn list() -> Self {
        let (mut d, mut rig, id) = consent_opened(SettingsPage::Kids(0));
        let ms = settle_frames(&mut d, &mut rig, 16);
        Self { d, rig, id, ms }
    }
    fn at(&self) -> Option<u32> { self.d.focus().map(|key| key.elem) }
    fn walk(&mut self, id: KidId) { self.ms = walk_to(&mut self.d, &mut self.rig, self.ms, id.key().0); }
    fn send(&mut self, input: InputEvent<u32>) {
        self.ms += 16;
        frame(&mut self.d, &mut self.rig, self.ms, vec![input]);
        self.ms = settle_frames(&mut self.d, &mut self.rig, self.ms);
    }
    fn press(&mut self, k: Key) { self.send(key(k, tick(self.ms + 16))); }
    fn type_in(&mut self, text: &str) {
        self.send(InputEvent { at: tick(self.ms + 16), source: Source::Sdl, kind: InputKind::Text(TextEdit::Commit(text.into())) });
    }
    fn clear(&mut self) {
        self.send(InputEvent { at: tick(self.ms + 16), source: Source::Sdl, kind: InputKind::Text(TextEdit::Clear) });
    }
    fn probe(&self) -> String { path(&self.d, self.id) }
}

#[test]
fn settings_has_the_row_only_with_our_layout_and_it_opens_the_page() {
    let _g = plx_base::testlock::serial();
    let _sess = seated_scratch_session("kids-names-row");
    let clean = Clean::with(&[]);
    let (mut d, mut rig, id) = opened();
    let ms = settle_frames(&mut d, &mut rig, 16);
    let ms = walk_to(&mut d, &mut rig, ms, RootId::Kids.key().0);
    frame(&mut d, &mut rig, ms + 16, vec![key(Key::Ok, tick(ms + 16))]);
    settle_frames(&mut d, &mut rig, ms + 16);
    assert!(path(&d, id).contains("/kids:"), "{}", path(&d, id));
    drop(clean);
    let (d, _, id) = opened();
    let root = |d: &Dispatcher<InnerHost>| d.nav.entry(id).unwrap().inst.as_ref().unwrap().screen.place(&RootId::Kids.key().0, &cx(None), At::Drawn).is_some();
    assert!(!root(&d), "upstream's Settings has no such row");
}

#[test]
fn a_name_is_typed_and_kept_and_no_state_tells_it() {
    let _g = plx_base::testlock::serial();
    let _sess = seated_scratch_session("kids-names-add");
    let _clean = Clean::with(&[]);
    let mut page = Page::list();
    assert_eq!(page.at(), Some(KidId::Add.key().0), "with no names, there is only adding one");
    page.press(Key::Ok);
    assert!(page.d.system_keyboard_up());
    page.type_in("Ann");
    assert!(names::list().is_empty(), "not until OK");
    assert!(!page.probe().contains("Ann"), "{}", page.probe());
    page.press(Key::Ok);
    assert!(!page.d.system_keyboard_up());
    assert_eq!(names::list(), ["Ann"]);
    assert_eq!(page.at(), Some(KidId::Add.key().0), "ready for the next");
    page.press(Key::Ok);
    page.type_in("ann");
    page.press(Key::Ok);
    page.press(Key::Ok);
    page.press(Key::Ok);
    assert_eq!(names::list(), ["Ann"], "neither the same name nor none");
    page.press(Key::Ok);
    page.type_in(&"b".repeat(30));
    page.press(Key::Ok);
    assert_eq!(names::list()[1].len(), names::LONGEST);
    assert!(!page.probe().contains("Ann") && !page.probe().contains("bbb"));
}

#[test]
fn back_puts_the_keyboard_down_and_stays() {
    let _g = plx_base::testlock::serial();
    let _sess = seated_scratch_session("kids-names-back");
    let _clean = Clean::with(&[]);
    let mut page = Page::list();
    page.press(Key::Ok);
    page.type_in("Ann");
    page.press(Key::Back);
    assert!(!page.d.system_keyboard_up() && page.probe().contains("kids_names page=0"));
    assert!(names::list().is_empty());
}

#[test]
fn a_name_is_changed_and_removed_on_its_own_page() {
    let _g = plx_base::testlock::serial();
    let _sess = seated_scratch_session("kids-names-edit");
    let _clean = Clean::with(&["Ann", "Bea"]);
    let mut page = Page::list();
    page.walk(KidId::Name(1));
    page.press(Key::Ok);
    assert!(page.probe().contains("page=2"), "{}", page.probe());
    page.press(Key::Ok);
    page.clear();
    page.type_in("Cal");
    page.press(Key::Ok);
    assert_eq!(names::list(), ["Ann", "Cal"]);
    assert_eq!((page.d.system_keyboard_up(), page.at()), (false, Some(KidId::Name(1).key().0)), "back on the list, on the name");

    page.press(Key::Ok);
    page.walk(KidId::Remove);
    page.press(Key::Ok);
    assert_eq!(names::list(), ["Ann"]);
    let at = page.at();
    assert!(at == Some(KidId::Name(0).key().0) || at == Some(KidId::Add.key().0), "the row is gone: {at:?}");
    page.press(Key::Up);
    page.press(Key::Up);
    assert_eq!(page.at(), Some(KidId::Name(0).key().0));
}

#[test]
fn a_full_list_says_so_and_raises_no_keyboard() {
    let _g = plx_base::testlock::serial();
    let _sess = seated_scratch_session("kids-names-full");
    let _clean = Clean::with(&["A", "B", "C", "D", "E", "F"]);
    let mut page = Page::list();
    page.walk(KidId::Add);
    page.press(Key::Ok);
    assert!(!page.d.system_keyboard_up());
    assert_eq!(names::list().len(), names::MOST);
}

/// The read-back answers a name's place; a session that is recorded sees no letter of it.
#[test]
fn neither_the_read_back_nor_a_recording_holds_a_name() {
    let _g = plx_base::testlock::serial();
    let _sess = seated_scratch_session("kids-names-private");
    let _clean = Clean::with(&["Ann"]);
    let page = KidsNamesPage::new(EntryId(0), 0);
    let row = page.a11y(&KidId::Name(0).key().0, &cx(None)).expect("the row is an element");
    assert!(row.label.is_none());
    assert!(page.a11y(&KidId::Add.key().0, &cx(None)).unwrap().label.is_some());

    names::withhold();
    let mut page = Page::list();
    page.press(Key::Ok);
    page.type_in("Bea");
    page.press(Key::Ok);
    assert_eq!(names::list(), ["xxx"]);
}

/// Upstream's census is of upstream's pages; ours are held to the same rules here.
#[test]
fn both_pages_conform_and_are_no_other_page() {
    let mut words: Vec<&str> = [SettingsPage::Kids(0), SettingsPage::Kids(1), SettingsPage::Root, SettingsPage::PlayerHud].into_iter()
        .flat_map(super::super::root_navigation_tests::settings_page_conforms).collect();
    words.dedup();
    assert_eq!(words, ["kids-names", "kids-name", "settings", "player-hud"]);
}
