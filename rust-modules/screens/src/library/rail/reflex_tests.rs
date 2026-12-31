use super::{places, UNKNOWN};
use crate::library::tests::{Fixture, HostFixture};
use crate::library::LibraryScreen;
use crate::registry::AppFx;
use plx_data::stores::StoreCmd;
use plx_data::browse::reflex::letters::{self, Rail};
use plx_data::stores::browse::{BrowseCmd, LibraryWork, QueryEdit};
use plx_machine::machine::{Delivery, Effects, Enter, Fx, InstanceId, Machine, MachineId, ScreenEvent};
use plx_plex::plex::ServerId;

fn rail(from: Option<&str>, reached: &[(&str, usize)]) -> Rail {
    let own = |list: &[(&str, usize)]| list.iter().map(|(l, n)| ((*l).to_owned(), *n)).collect::<Vec<_>>();
    Rail { letters: [("#", 2), ("A", 9), ("C", 30), ("M", 12)].iter().map(|(l, n)| ((*l).to_owned(), *n)).collect(),
        reached: own(reached), end: 36, from: from.map(str::to_owned) }
}

struct Seeded;
impl Seeded {
    fn new(rail: Rail) -> Self { letters::seed_for_test(ServerId::from_raw(0), 1, rail); Self }
}
impl Drop for Seeded {
    fn drop(&mut self) { letters::unseed_for_test(ServerId::from_raw(0), 1); }
}

#[test]
fn a_letter_not_read_to_is_neither_empty_nor_a_place() {
    let (names, starts) = places(&rail(None, &[("#", 0), ("A", 2), ("C", 10)]));
    let at = |l: &str| names.iter().position(|n| n == l).unwrap();
    assert_eq!((names.len(), starts.len()), (27, 28));
    assert_eq!([starts[at("#")], starts[at("A")], starts[at("C")]], [0, 2, 10]);
    assert_eq!(starts[at("B")], starts[at("C")], "nothing under B: dimmed");
    assert!(starts[at("M")] >= UNKNOWN && starts[at("M")] != starts[at("N")]);
    assert_eq!(starts[at("Z")], starts[27], "nothing under Z either");
    // started at C: the letters before it can still be chosen
    let (_, starts) = places(&rail(Some("C"), &[("C", 0)]));
    assert!(starts[at("A")] >= UNKNOWN && starts[at("A")] != starts[at("B")]);
    assert_eq!((starts[at("B")], starts[at("C")]), (0, 0));
}

/// What OK on `label` asks the store for, or `None` when it is upstream's to answer.
fn press(page: &mut LibraryScreen, fixture: &Fixture, label: &str) -> Option<QueryEdit> {
    let at = page.pair.master.labels.iter().position(|l| l.to_str() == Ok(label)).expect("on the rail");
    let elem = page.pair.master.elems[at];
    run(page, fixture, elem, |page, cx, fx| page.reflex_start_at(elem, cx, fx))
}

fn run(page: &mut LibraryScreen, fixture: &Fixture, focus: u32,
    act: impl FnOnce(&mut LibraryScreen, &plx_machine::machine::Cx<'_, HostFixture>, &mut Effects<'_, HostFixture>) -> bool) -> Option<QueryEdit> {
    let (mut out, mut present) = (Vec::new(), plx_machine::present::Present::new());
    let cx = fixture.cx(Some(page.key(focus)));
    let taken = act(page, &cx, &mut Effects::new(&mut out, MachineId::Instance(InstanceId(19)), &mut present));
    let edit = out.into_iter().find_map(|effect| match effect.fx {
        Fx::App(AppFx::Store(_, StoreCmd::Browse(BrowseCmd::Addressed { work: LibraryWork::Commit { query, .. }, .. }))) => query,
        _ => None,
    });
    assert_eq!(taken, edit.is_some());
    edit
}

#[test]
fn ok_starts_the_list_at_a_letter_not_read_to_and_back_at_the_top_returns() {
    let _guard = plx_base::testlock::serial();
    let fixture = Fixture::new();
    let _rail = Seeded::new(rail(None, &[("#", 0), ("A", 2), ("C", 10)]));
    let mut page = fixture.screen();
    assert!(press(&mut page, &fixture, "A").is_none(), "already in the grid");
    assert!(press(&mut page, &fixture, "B").is_none(), "nothing there");
    assert!(matches!(press(&mut page, &fixture, "M"), Some(QueryEdit::Sort { key, desc: false }) if key == "titleSort"));
    let first = page.pair.detail.elem_at(0).unwrap();
    assert!(run(&mut page, &fixture, first, |page, cx, fx| page.reflex_start_over(cx, fx)).is_none(), "it is at the beginning");

    let _rail = Seeded::new(rail(Some("M"), &[("M", 0)]));
    let mut page = fixture.screen();
    assert_eq!(page.pair.master.letter_for_item(5), page.pair.master.labels.iter().position(|l| l.to_str() == Ok("M")).unwrap());
    assert!(press(&mut page, &fixture, "#").is_some(), "the first letter is the beginning");
    let first = page.pair.detail.elem_at(0).unwrap();
    assert!(run(&mut page, &fixture, first, |page, cx, fx| page.reflex_start_over(cx, fx)).is_some());
    page.scroll_target = 900.0;
    assert!(run(&mut page, &fixture, first, |page, cx, fx| page.reflex_start_over(cx, fx)).is_none(), "the first press goes to the top");
}

#[test]
fn focus_goes_to_the_first_title_of_the_list_started_and_only_then() {
    let _guard = plx_base::testlock::serial();
    let fixture = Fixture::new();
    let _rail = Seeded::new(rail(None, &[("#", 0)]));
    let mut page = fixture.screen();
    let mut seated = || {
        let (mut out, mut present) = (Vec::new(), plx_machine::present::Present::new());
        page.initial = false;
        page.grid_reset_pending = true;
        let cx = fixture.cx(Some(page.key(crate::library::SORTFILTER)));
        page.step(&ScreenEvent::Tick(Default::default()), &cx,
            &mut Effects::new(&mut out, MachineId::Instance(InstanceId(19)), &mut present));
        out.iter().any(|effect| matches!(effect.fx, Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { .. })))))
    };
    assert!(!seated(), "another sort leaves focus on its button");
    letters::seat_for_test(ServerId::from_raw(0), 1);
    assert!(seated());
    assert!(!seated(), "once");
}

#[test]
fn the_page_says_which_letter_the_list_starts_at() {
    struct Off;
    impl Drop for Off { fn drop(&mut self) { plx_appkit::own_layout::show(false); } }
    let _guard = plx_base::testlock::serial();
    let _off = Off;
    plx_appkit::own_layout::show(true);
    let fixture = Fixture::new();
    let _rail = Seeded::new(rail(None, &[("#", 0)]));
    assert_eq!(fixture.screen().reflex_from(), "");
    let _rail = Seeded::new(rail(Some("M"), &[("M", 0)]));
    assert_eq!(fixture.screen().reflex_from(), "From M");
}
