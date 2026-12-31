use super::*;
use crate::library::kids::KidsScreen;
use crate::library::toolbar;
use crate::registry::HomeTab;
use plx_data::kids::{asking, Tab};
use super::recommended_tests::{Fixture, HostFixture, ENTRY};
use plx_ui::widgets::{TAB_KEY_DISCOVER, TAB_KEY_KIDS};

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
    assert!(asked(&step(&mut page, &fixture, &ScreenEvent::Activate(TAB_KEY_KIDS))).is_empty());
    let said = step(&mut page, &fixture, &ScreenEvent::Activate(TAB_KEY_DISCOVER));
    assert!(matches!(asked(&said)[..], [LibraryReq::Tab(HomeTab::Discover)]));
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

pub(crate) fn kids_conforms() -> plx_ui::a11y::Namespaces {
    let _guard = plx_base::testlock::serial();
    let fixture = Fixture::shelves(&["New films", "New shows"], 3);
    let mut page = KidsScreen::new(ENTRY, InstanceId(19));
    step(&mut page, &fixture, &ScreenEvent::StoreChanged(StoreId::Browse.ord(), 1));
    vec![plx_ui::a11y::conform::<HostFixture, _>(&page, &fixture.cx(None))]
}
