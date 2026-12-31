use super::*;
use plx_machine::machine::{
    Chrome, FocusRead, Host, InputOwner, InstanceId, MachineId, PressRead, ScreenId, Source, Stamped, Tick,
};
use plx_ui::fixture::FixtureMeasure;
use plx_ui::screen::ScreenArg;
use plx_ui::widgets::{TAB_KEY_CHIP, TAB_KEY_DISCOVER, TAB_KEY_HOME, TAB_KEY_ROOM, TAB_KEY_WATCHLIST};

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
    let (handled, out) = step(Some(TAB_KEY_DISCOVER), &ScreenEvent::Activate(TAB_KEY_DISCOVER));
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
    let (_, out) = step(Some(TAB_KEY_DISCOVER), &back);
    assert!(home_requests(&out) == [&HomeReq::Tab(HomeTab::Home)]);
}
