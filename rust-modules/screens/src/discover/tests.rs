use super::*;
use plx_machine::machine::{
    Chrome, FocusKey, FocusRead, Host, InputOwner, InstanceId, MachineId, PressRead, ScreenId, Source, Stamped, Tick,
};
use plx_ui::fixture::FixtureMeasure;
use plx_ui::screen::ScreenArg;
use plx_ui::widgets::{TAB_KEY_CHIP, TAB_KEY_HOME, TAB_KEY_ROOM, TAB_KEY_WATCHLIST};

const ENTRY: EntryId = EntryId(7);

#[derive(Clone, PartialEq, Eq)]
struct TestArg;

impl LogicalState for TestArg {
    fn write(&self, c: &mut Canon) {
        c.u32(0);
    }
    fn probe(&self, _: &mut String) {}
}

impl ScreenArg for TestArg {
    fn chrome(&self) -> Chrome {
        Chrome::TabBar
    }
    fn id(&self) -> ScreenId {
        ScreenId(801)
    }
    fn title(&self) -> Option<&str> {
        None
    }
    fn same_instance(&self, other: &Self) -> bool {
        self == other
    }
}

struct TestHost;

impl Host for TestHost {
    type Arg = TestArg;
    type Fx = AppFx;
    type Msg = crate::registry::AppMsg;
    type Elem = u32;
    type Views<'a> = ();
    type Init = crate::registry::NoInit;
    type Memory = crate::registry::PageMemory;
}

fn cx(focus: Option<u32>) -> Cx<'static, TestHost> {
    static MEASURE: FixtureMeasure = FixtureMeasure;
    Cx {
        views: (),
        tick: Tick::default(),
        measure: &MEASURE,
        press: PressRead::default(),
        modal: Default::default(),
        page_image: Default::default(),
        hold_hint: Default::default(),
        focus: FocusRead { current: focus.map(|elem| FocusKey { entry: ENTRY, elem }), ..Default::default() },
        owner: InputOwner::Entry(ENTRY),
    }
}

fn step(focus: Option<u32>, ev: &ScreenEvent<TestHost>) -> (Handled, Vec<Stamped<TestHost>>) {
    let mut out = Vec::new();
    let mut present = plx_machine::present::Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(9)), &mut present);
    let handled = Machine::<TestHost>::step(&mut DiscoverScreen::new(ENTRY), ev, &cx(focus), &mut fx);
    (handled, out)
}

fn home_requests(out: &[Stamped<TestHost>]) -> Vec<&HomeReq> {
    out.iter().filter_map(|s| match &s.fx { Fx::App(AppFx::Home(req)) => Some(req), _ => None }).collect()
}

pub(crate) fn discover_conforms() -> plx_ui::a11y::Namespaces {
    let _guard = plx_base::testlock::serial();
    vec![plx_ui::a11y::conform::<TestHost, _>(&DiscoverScreen::new(ENTRY), &cx(None))]
}

#[test]
fn strip_presses_leave_for_the_other_tabs_and_the_account() {
    for (elem, expected) in [
        (TAB_KEY_HOME, HomeReq::Tab(HomeTab::Home)),
        (TAB_KEY_WATCHLIST, HomeReq::Tab(HomeTab::Watchlist)),
        (TAB_KEY_CHIP, HomeReq::Account),
    ] {
        let (_, out) = step(Some(elem), &ScreenEvent::Activate(elem));
        assert!(home_requests(&out) == [&expected], "strip key {elem}");
    }
    let (_, out) = step(Some(TAB_KEY_ROOM), &ScreenEvent::Activate(TAB_KEY_ROOM));
    assert!(out.iter().any(|s| matches!(&s.fx, Fx::App(AppFx::Loop(_)))));
}

#[test]
fn its_own_pill_is_taken_and_goes_nowhere() {
    let (handled, out) = step(Some(OwnTab::Discover.key()), &ScreenEvent::Activate(OwnTab::Discover.key()));
    assert!(matches!(handled, Handled::Yes));
    assert!(home_requests(&out).is_empty());
}

#[test]
fn back_selects_home() {
    let back = ScreenEvent::Input(InputEvent {
        at: Tick::default(),
        source: Source::Script,
        kind: InputKind::Key { key: Key::Back, sym: 0, wcode: 0, edge: Edge::Down, at_edge: false },
    });
    let (_, out) = step(Some(OwnTab::Discover.key()), &back);
    assert!(home_requests(&out) == [&HomeReq::Tab(HomeTab::Home)]);
}

/// What the page says for a report: its rows as (title, detail, value), its text, and what stands in for no rows.
fn told(report: Report) -> (Vec<(String, String, String)>, String, &'static str) {
    let _guard = plx_base::testlock::serial();
    plx_data::plex_lists::show_for_test(Vec::new(), report);
    let mut screen = DiscoverScreen::new(ENTRY);
    let (mut out, mut present) = (Vec::new(), plx_machine::present::Present::new());
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(9)), &mut present);
    Machine::<TestHost>::step(&mut screen, &ScreenEvent::Enter(plx_ui::screen::Enter::Restored), &cx(None), &mut fx);
    plx_data::plex_lists::show_for_test(Vec::new(), Report::default());
    let rows = screen.form.table.sections.iter().flat_map(|s| &s.rows)
        .map(|r| (r.label.clone(), r.detail.clone(), r.value.clone().unwrap_or_default())).collect();
    (rows, screen.about, screen.empty)
}

#[test]
fn each_list_says_what_came_and_how_much_of_it_is_ours() {
    let list = |title: &str, looked_up, trouble| plx_data::plex_lists::Told { title: title.into(), sort: Sort::Films, came: 40, looked_up, held: 12, trouble };
    let (rows, about, _) = told(Report { lists: vec![list("Trending", 20, None), list("New", 0, Some(Trouble::Refused))], silent: 1, trouble: vec![Trouble::Unreadable], ..Report::default() });
    let said = |a: &str, b: &str, c: &str| (a.to_owned(), b.to_owned(), c.to_owned());
    assert_eq!(rows, [said("Trending", "Films · 40 from Plex", "12 of 20 yours"), said("New", "Plex refused", "")]);
    assert!(about.ends_with("Plex sent something unexpected.\n\n1 server has not answered."), "{about}");
}

#[test]
fn with_no_lists_it_says_why() {
    for (report, says) in [
        (Report { waiting: true, ..Report::default() }, "Asking Plex for its lists"),
        (Report::default(), "Plex sent no lists"),
        (Report { trouble: vec![Trouble::SignedOut], ..Report::default() }, "Plex says you are signed out"),
        (Report { trouble: vec![Trouble::Unreachable], ..Report::default() }, "Plex could not be reached"),
        (Report { trouble: vec![Trouble::Unreadable], ..Report::default() }, "Plex sent something unexpected"),
    ] {
        let (rows, _, empty) = told(report);
        assert_eq!((rows.len(), empty), (0, says));
    }
}
