//! Reflex: the children's names between the Settings page, the television's own files and the PIN.
use super::super::test_support::*;
use super::super::*;
use plx_data::kids::{lock, names};
use plx_ui::reflex::OwnTab;

struct Clean;
impl Drop for Clean {
    fn drop(&mut self) {
        plx_appkit::own_layout::show(false);
        lock::load(None);
        names::load(None);
    }
}

fn file() -> std::path::PathBuf {
    plx_base::paths::persistent_state_root().join("reflex-kids-names.json")
}

fn written(w: &mut World) -> String {
    for _ in 0..200 {
        w.frames(2);
        if let Ok(text) = std::fs::read_to_string(file()) { return text; }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the names were never written");
}

#[test]
fn names_are_saved_read_at_the_next_start_and_go_with_all_local_data() {
    let _clean = Clean;
    let mut w = World::new("own-kids-names");
    let _ = std::fs::remove_file(file());
    reflex::kids::load_names(false);
    assert!(names::list().is_empty());
    show_page(&mut w.d, AppArg::Home);
    names::add("Ann").unwrap();
    names::add("Bea").unwrap();
    let text = written(&mut w);
    assert_eq!(text, r#"{"names":["Ann","Bea"]}"#);

    names::load(None);
    reflex::kids::load_names(false);
    assert_eq!(names::list(), ["Ann", "Bea"]);

    std::fs::write(file(), &text.as_bytes()[..9]).unwrap();
    reflex::kids::load_names(false);
    assert!(names::list().is_empty(), "a damaged file is no names");

    std::fs::write(file(), &text).unwrap();
    reflex::kids::load_names(true);
    assert!(names::list().is_empty(), "a recorded session reads none");
    names::add("Cal").unwrap();
    w.frames(20);
    assert_eq!(std::fs::read_to_string(file()).unwrap(), text, "and writes none");

    reflex::kids::load_names(false);
    lock::load(Some(br#"{"pin":"1234","inside":true}"#));
    let files = reflex::kids::forget();
    assert!(names::list().is_empty() && names::unsaved().is_none());
    assert!(!lock::on() && lock::unsaved().is_none());
    let names: Vec<_> = files.iter().map(|f| f.file_name().unwrap().to_str().unwrap()).collect();
    assert_eq!(names, ["reflex-kids-names.json", "reflex-kids.json", "reflex-lists.json"]);
    std::fs::remove_file(file()).unwrap();
}

/// What is typed for a name is hidden in the text a recording keeps.
#[test]
fn a_recording_keeps_no_typed_name() {
    let _serial = plx_base::testlock::serial();
    let _clean = Clean;
    names::withhold();
    names::typing(true);
    let kept = crate::app::recorder::enc_text("Ann", true, Default::default(), plx_machine::machine::Source::Sdl);
    assert_eq!(kept["text"], "xxx");
    names::typing(false);
    let kept = crate::app::recorder::enc_text("a film", true, Default::default(), plx_machine::machine::Source::Sdl);
    assert_eq!(kept["text"], "a film");
}

fn settings_up(w: &World) -> bool {
    surface_up(&w.d, is_settings)
}

/// With a child kept in, Settings closes whatever opened it, at its root or straight at the names.
#[test]
fn the_pin_keeps_a_child_out_of_the_names() {
    let _clean = Clean;
    plx_appkit::own_layout::show(true);
    let mut w = World::new("own-kids-names-pin");
    show_page(&mut w.d, AppArg::Home);
    w.frames(40);
    nav_select_tab(&mut w.d, AppArg::Reflex(OwnTab::Kids));
    w.frames(60);
    open_settings_at(&mut w.d, SettingsPage::Kids(0));
    w.frames(60);
    assert!(settings_up(&w), "premise: with no PIN it opens");

    lock::load(Some(br#"{"pin":"1234","inside":true}"#));
    w.frames(90);
    assert!(!settings_up(&w), "one already open closes");
    for page in [SettingsPage::Root, SettingsPage::Kids(0), SettingsPage::Kids(1)] {
        open_settings_at(&mut w.d, page);
        w.frames(90);
        assert!(!settings_up(&w), "{page:?}");
        assert!(matches!(w.d.top_arg(), Some(AppArg::Reflex(OwnTab::Kids))));
    }

    lock::leave();
    open_settings_at(&mut w.d, SettingsPage::Kids(0));
    w.frames(60);
    assert!(settings_up(&w), "the PIN opens it");
    w.frames(200);
    assert!(settings_up(&w) && !lock::holds(), "for as long as it is open");

    dismiss_surfaces(&mut w.d);
    w.frames(90);
    assert!(!settings_up(&w) && lock::holds(), "closed, the child is kept in again");
}
