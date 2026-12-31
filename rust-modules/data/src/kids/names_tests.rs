use super::*;

fn of(list: &[&str]) -> Names {
    Names { list: list.iter().map(|name| (*name).to_owned()).collect(), ..Names::NEW }
}

#[test]
fn a_name_is_tidied_and_an_empty_or_second_one_is_refused() {
    let mut names = Names::NEW;
    assert_eq!(names.put(None, "  Ann \n Lee "), Ok(()));
    assert_eq!(names.list, ["Ann Lee"]);
    for empty in ["", "   ", "\n\0"] { assert_eq!(names.put(None, empty), Err(Refused::Empty)); }
    assert_eq!(names.put(None, "ANN  lee"), Err(Refused::Taken));
    assert_eq!(names.put(None, &"é".repeat(LONGEST + 5)), Ok(()));
    assert_eq!(names.list[1].chars().count(), LONGEST);
}

#[test]
fn a_full_list_takes_no_more_but_can_still_be_changed() {
    let mut names = of(&["a", "b", "c", "d", "e", "f"]);
    assert_eq!(names.list.len(), MOST);
    assert_eq!(names.put(None, "g"), Err(Refused::Full));
    assert!(!names.unsaved);
    assert_eq!(names.put(Some(5), "g"), Ok(()));
    assert_eq!(names.list[5], "g");
    assert!(names.unsaved);
}

#[test]
fn a_name_changes_in_place_and_may_keep_its_own_letters() {
    let mut names = of(&["Ann", "Bea"]);
    assert_eq!(names.put(Some(0), "ann"), Ok(()));
    assert_eq!(names.put(Some(0), "Bea"), Err(Refused::Taken));
    assert_eq!(names.list, ["ann", "Bea"]);
    names.remove(0);
    names.remove(7);
    assert_eq!(names.list, ["Bea"]);
}

#[test]
fn a_damaged_file_gives_what_can_be_read_of_it() {
    for bad in ["", "{", "[]", "null", r#"{"names":"Ann"}"#, r#"{"names":[1,null,"  "]}"#] {
        assert!(Names::read(bad.as_bytes()).is_empty(), "{bad}");
    }
    assert_eq!(Names::read(br#"{"names":["Ann",3," Bea ","ann"],"more":1}"#), ["Ann", "Bea"]);
    assert_eq!(Names::read(br#"{"names":["1","2","3","4","5","6","7","8"]}"#).len(), MOST);
    assert!(Names::read(&[0xff, 0xfe, 0x00]).is_empty());
}

struct Clean;
impl Drop for Clean { fn drop(&mut self) { load(None); } }

#[test]
fn a_change_is_written_once_and_read_back() {
    let _guard = plx_base::testlock::serial();
    let _clean = Clean;
    load(None);
    assert_eq!(unsaved(), None);
    add("Ann").unwrap();
    add("Bea").unwrap();
    let file = unsaved().expect("a change is saved");
    assert_eq!(unsaved(), None);
    load(Some(&file));
    assert_eq!((list(), unsaved()), (vec!["Ann".to_owned(), "Bea".to_owned()], None));
}

/// A session that is recorded starts with no names, saves none and hides one as it is typed.
#[test]
fn a_recorded_session_holds_no_name() {
    let _guard = plx_base::testlock::serial();
    let _clean = Clean;
    load(Some(br#"{"names":["Ann"]}"#));
    assert_eq!(recordable("Bea"), "Bea");
    withhold();
    assert!(list().is_empty());
    assert_eq!(recordable("a search"), "a search");
    typing(true);
    assert_eq!(recordable("Bea Lee"), "xxx xxx");
    add("xxx").unwrap();
    assert_eq!(unsaved(), None);
}
