use super::*;
use crate::library::kids::KidsScreen;
use crate::library::toolbar;
use crate::registry::HomeTab;
use plx_data::kids::{asking, lock, Tab};
use super::recommended_tests::{Fixture, HostFixture, ENTRY};
use plx_ui::reflex::OwnTab;

fn step(page: &mut KidsScreen, fixture: &Fixture, ev: &ScreenEvent<HostFixture>) -> Vec<Fx<HostFixture>> {
    let mut out = Vec::new();
    let mut present = plx_machine::present::Present::new();
    let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(19)), &mut present);
    page.step(ev, &fixture.cx(None), &mut fx);
    out.into_iter().map(|s| s.fx).collect()
}

fn asked(said: &[Fx<HostFixture>]) -> Vec<&LibraryReq> {
    said.iter().filter_map(|fx| match fx { Fx::App(AppFx::Library(req)) => Some(req), _ => None }).collect()
}

#[test]
fn a_tab_press_changes_the_rows_and_stays_on_the_page() {
    let _guard = plx_base::testlock::serial();
    let fixture = Fixture::shelves(&["New films"], 3);
    let mut page = KidsScreen::new(ENTRY, InstanceId(19));
    assert_eq!(page.tab(), Tab::Watch);
    let said = step(&mut page, &fixture, &ScreenEvent::Activate(toolbar::COLLECTIONS));
    assert!(asked(&said).is_empty());
    assert_eq!(page.tab(), Tab::Collections);
    step(&mut page, &fixture, &ScreenEvent::Activate(toolbar::RECOMMENDED));
    assert_eq!(page.tab(), Tab::Watch);
    assert_eq!(asking(), None);
}

#[test]
fn the_strip_leaves_and_its_own_pill_does_not() {
    let _guard = plx_base::testlock::serial();
    let fixture = Fixture::shelves(&["New films"], 3);
    let mut page = KidsScreen::new(ENTRY, InstanceId(19));
    assert!(asked(&step(&mut page, &fixture, &ScreenEvent::Activate(OwnTab::Kids.key()))).is_empty());
    let said = step(&mut page, &fixture, &ScreenEvent::Activate(OwnTab::Discover.key()));
    assert!(matches!(asked(&said)[..], [LibraryReq::Tab(HomeTab::Reflex(OwnTab::Discover))]));
}

/// The rows are not a library's, so nothing the page would tell that library's store gets out.
#[test]
fn a_frame_tells_no_library_anything() {
    let _guard = plx_base::testlock::serial();
    let fixture = Fixture::shelves(&["New films", "New shows"], 3);
    let mut page = KidsScreen::new(ENTRY, InstanceId(19));
    for ms in [16, 32, 48] {
        let said = step(&mut page, &fixture, &ScreenEvent::Tick(plx_machine::machine::Tick { ms, dt_us: 16_667 }));
        assert!(asked(&said).is_empty());
        assert!(!said.iter().any(|fx| matches!(fx, Fx::App(AppFx::Store(StoreId::Browse, _)))));
    }
}

fn key(key: Key, sym: u32) -> ScreenEvent<HostFixture> {
    ScreenEvent::Input(plx_machine::machine::InputEvent { at: Default::default(), source: plx_machine::machine::Source::Script,
        kind: InputKind::Key { key, sym, wcode: 0, edge: Edge::Down, at_edge: false } })
}

fn type_in(page: &mut KidsScreen, fixture: &Fixture, digits: &str) -> bool {
    digits.bytes().any(|d| !asked(&step(page, fixture, &key(Key::Other, u32::from(d)))).is_empty())
}

struct NoPin;
impl Drop for NoPin { fn drop(&mut self) { lock::load(None); } }

#[test]
fn a_pin_is_typed_twice_and_then_every_way_out_asks_for_it() {
    let _guard = plx_base::testlock::serial();
    let _no_pin = NoPin;
    lock::load(None);
    let fixture = Fixture::shelves(&["New films"], 3);
    let mut page = KidsScreen::new(ENTRY, InstanceId(19));
    let set = ScreenEvent::Activate(crate::library::tabs::ALL);
    step(&mut page, &fixture, &set);
    type_in(&mut page, &fixture, "12341235");
    assert!(!lock::on(), "the two differ");
    type_in(&mut page, &fixture, "12341234");
    assert!(lock::on() && lock::opens("1234"));
    let label = Focusable::<HostFixture>::a11y(&page, &crate::library::tabs::ALL, &fixture.cx(None)).unwrap().label.unwrap().into_owned();
    assert_eq!(label, plx_os::i18n::msg::reflex_kids_unlock(), "the button says what it does now");

    for way_out in [ScreenEvent::Activate(OwnTab::Discover.key()), ScreenEvent::Activate(plx_ui::widgets::TAB_KEY_CHIP), key(Key::Back, 0)] {
        assert!(asked(&step(&mut page, &fixture, &way_out)).is_empty());
        assert!(!type_in(&mut page, &fixture, "9999"), "a wrong PIN");
        assert!(asked(&step(&mut page, &fixture, &ScreenEvent::Activate(OwnTab::Discover.key()))).is_empty(), "no press gets past the panel");
        step(&mut page, &fixture, &key(Key::Back, 0));
        assert!(!type_in(&mut page, &fixture, "1234"), "Back stays, and the panel is gone");
    }

    step(&mut page, &fixture, &ScreenEvent::Activate(OwnTab::Discover.key()));
    assert!(lock::holds());
    assert!(type_in(&mut page, &fixture, "1234"));
    assert!(!lock::holds() && lock::on(), "out, with the PIN still set");

    step(&mut page, &fixture, &set);
    type_in(&mut page, &fixture, "1234");
    assert!(!lock::on(), "turned off");
    assert_eq!(asked(&step(&mut page, &fixture, &ScreenEvent::Activate(OwnTab::Discover.key()))).len(), 1);
}

pub(crate) fn kids_conforms() -> plx_ui::a11y::Namespaces {
    let _guard = plx_base::testlock::serial();
    let fixture = Fixture::shelves(&["New films", "New shows"], 3);
    let mut page = KidsScreen::new(ENTRY, InstanceId(19));
    step(&mut page, &fixture, &ScreenEvent::StoreChanged(StoreId::Browse.ord(), 1));
    vec![plx_ui::a11y::conform::<HostFixture, _>(&page, &fixture.cx(None))]
}
