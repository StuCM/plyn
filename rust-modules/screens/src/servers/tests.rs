use super::*;
use crate::registry::{AppMsg, NoInit, PageMemory};
use plx_data::browse::view::{DirectorySnapshot, SectionView};
use plx_data::browse::{SecKind, SrcGroup, SrcRow};
use plx_data::stores::browse::{HubsView, ListingView};
use plx_machine::machine::{Chrome, FocusRead, Host, InputOwner, InstanceId, MachineId, PressRead, ScreenId, Source, Tick};
use plx_ui::fixture::FixtureMeasure;
use plx_ui::screen::{By, Focusable, ScreenArg};
use plx_ui::widgets::{TAB_KEY_CHIP, TAB_KEY_MOVIES};

const ENTRY: EntryId = EntryId(7);
const ONE: ServerId = ServerId::from_raw(1);
const TWO: ServerId = ServerId::from_raw(2);

#[derive(Clone, PartialEq, Eq)]
struct TestArg;
impl LogicalState for TestArg {
    fn write(&self, c: &mut Canon) { c.u32(0); }
    fn probe(&self, _: &mut String) {}
}
impl ScreenArg for TestArg {
    fn chrome(&self) -> Chrome { Chrome::TabBar }
    fn id(&self) -> ScreenId { ScreenId(802) }
    fn title(&self) -> Option<&str> { None }
    fn same_instance(&self, other: &Self) -> bool { self == other }
}

struct TestHost;
impl Host for TestHost {
    type Arg = TestArg;
    type Fx = AppFx;
    type Msg = AppMsg;
    type Elem = u32;
    type Views<'a> = DirectoryView<'a>;
    type Init = NoInit;
    type Memory = PageMemory;
}
impl crate::registry::ScreenInputsLike for TestHost {
    fn screen_inputs<'a>(_: &Cx<'a, Self>) -> &'a crate::registry::ScreenInputs { crate::registry::caption_fixture() }
}
/// The page may read the directory and nothing else.
impl LibraryLike for TestHost {
    fn clock_facts<'a>(_: &Cx<'a, Self>) -> Option<&'a plx_plex::plex::ClockFacts> { None }
    fn listing<'a>(_: &Cx<'a, Self>) -> ListingView<'a> { unreachable!("Servers reads no listing") }
    fn directory<'a>(cx: &Cx<'a, Self>) -> DirectoryView<'a> { cx.views }
    fn section_hubs<'a>(_: &Cx<'a, Self>) -> HubsView<'a> { unreachable!("Servers reads no hubs") }
}

fn library(sid: ServerId, key: i64, kind: SecKind, title: &str, pinned: bool) -> SectionView {
    SectionView { sid: Some(sid), key, kind, row: SrcRow { title: title.into(), pinned, count_line: "12 films".into(), ..Default::default() } }
}

fn directory(second: SourceState) -> DirectorySnapshot {
    let server = |name: &str, state| SrcGroup { name: name.into(), state, ..Default::default() };
    DirectorySnapshot::fixture_with_sources(3, 0,
        vec![(ONE, server("Server One", SourceState::Reachable)), (TWO, server("Server Two", second))],
        vec![library(ONE, 1, SecKind::Movie, "Films", true), library(TWO, 1, SecKind::Movie, "Their films", true),
            library(TWO, 4, SecKind::Show, "Old shows", false), library(TWO, 9, SecKind::Video, "Holiday tapes", false)])
}

struct Page { screen: ServersScreen, directory: DirectorySnapshot, focus: u32 }

impl Page {
    fn new(second: SourceState) -> Self {
        let mut page = Self { screen: ServersScreen::new(ENTRY, None), directory: directory(second), focus: 0 };
        page.step(ScreenEvent::Enter(Enter::Restored));
        page.focus = page.screen.selected();
        page
    }
    fn cx(&self) -> Cx<'_, TestHost> {
        static MEASURE: FixtureMeasure = FixtureMeasure;
        Cx { views: self.directory.view(), tick: Tick::default(), measure: &MEASURE, press: PressRead::default(),
            modal: Default::default(), page_image: Default::default(), hold_hint: Default::default(),
            focus: FocusRead { current: Some(FocusKey { entry: ENTRY, elem: self.focus }), ..Default::default() },
            owner: InputOwner::Entry(ENTRY) }
    }
    /// One event; a seat the page asks for is where focus then is, as the engine makes it.
    fn step(&mut self, ev: ScreenEvent<TestHost>) -> Vec<Fx<TestHost>> {
        let mut out = Vec::new();
        let mut present = plx_machine::present::Present::new();
        let mut screen = std::mem::replace(&mut self.screen, ServersScreen::new(ENTRY, None));
        screen.step(&ev, &self.cx(), &mut Effects::new(&mut out, MachineId::Instance(InstanceId(9)), &mut present));
        self.screen = screen;
        let said: Vec<_> = out.into_iter().map(|s| s.fx).collect();
        for fx in &said {
            if let Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::Elem(key) }))) = fx { self.focus = key.elem; }
        }
        said
    }
    fn press(&mut self, key: Key, at_edge: bool) -> Vec<Fx<TestHost>> {
        self.step(ScreenEvent::Input(InputEvent { at: Tick::default(), source: Source::Script,
            kind: InputKind::Key { key, sym: 0, wcode: 0, edge: Edge::Down, at_edge } }))
    }
    fn ok(&mut self) -> Vec<Fx<TestHost>> { let at = self.focus; self.step(ScreenEvent::Activate(at)) }
    fn go(&mut self, label: &str) {
        let nth = self.rows().iter().position(|(row, _)| row == label).unwrap_or_else(|| panic!("no row {label}"));
        let to = FocusKey { entry: ENTRY, elem: self.screen.form.key_at(nth).unwrap().0 };
        self.focus = to.elem;
        self.step(ScreenEvent::FocusMoved { from: None, to, by: By::Dir });
    }
    fn rows(&self) -> Vec<(String, String)> {
        self.screen.form.table.sections.iter().flat_map(|s| &s.rows).map(|row| (row.label.clone(), row.value.clone().unwrap_or_default())).collect()
    }
    fn on(&self) -> String { self.rows()[self.screen.form.index_of_key(RowKey(self.focus)).unwrap()].0.clone() }
}

fn labels(page: &Page) -> Vec<String> { page.rows().into_iter().map(|(label, _)| label).collect() }

pub(crate) fn servers_conforms() -> plx_ui::a11y::Namespaces {
    let _guard = plx_base::testlock::serial();
    let page = Page::new(SourceState::Reachable);
    vec![plx_ui::a11y::conform::<TestHost, _>(&page.screen, &page.cx())]
}

#[test]
fn a_server_then_its_libraries_and_back_to_that_server() {
    let mut page = Page::new(SourceState::Reachable);
    assert_eq!(labels(&page), ["Server One", "Server Two"], "servers only");
    page.go("Server Two");
    page.ok();
    assert_eq!(labels(&page), ["Their films", "Old shows", "Holiday tapes"], "that server's only, favourites or not");
    assert_eq!((page.screen.title.as_str(), page.on().as_str()), ("Server Two", "Their films"));
    page.go("Old shows");
    assert!(page.press(Key::Back, false).iter().all(|fx| !matches!(fx, Fx::App(_))), "BACK stays on the page");
    assert_eq!((labels(&page).len(), page.on().as_str()), (2, "Server Two"));
    assert!(page.press(Key::Back, false).iter().any(|fx| matches!(fx, Fx::App(AppFx::Home(HomeReq::Tab(HomeTab::Home))))));
}

#[test]
fn a_library_is_selected_then_its_grid_asked_for_and_only_a_stranger_is_a_visit() {
    for (label, key, visit) in [("Their films", 1, false), ("Holiday tapes", 9, true)] {
        let mut page = Page::new(SourceState::Reachable);
        page.go("Server Two");
        page.press(Key::Right, true);
        page.go(label);
        let said: Vec<_> = page.ok().into_iter().filter_map(|fx| match fx { Fx::App(fx) => Some(fx), _ => None }).collect();
        let [AppFx::Store(StoreId::Browse, StoreCmd::Browse(BrowseCmd::Addressed { target, work: LibraryWork::Commit { select: true, choice, query: None } })),
            AppFx::Library(LibraryReq::OpenListing { listing: Listing::All, section })] = said.as_slice() else { panic!("{label}") };
        assert_eq!((target.epoch, target.sid, target.section, *section, *choice), (3, TWO, key, key as u32, visit));
    }
}

#[test]
fn a_server_that_does_not_answer_says_so_and_still_opens() {
    let mut page = Page::new(SourceState::Unreachable);
    let rows = page.rows();
    assert_eq!((rows[0].1.as_str(), rows[1].1.as_str()), ("", "Not reachable"));
    page.go("Server Two");
    page.ok();
    assert_eq!(labels(&page).len(), 3);
}

/// Evicted under the grid: the page comes back on the library the reader left it by.
#[test]
fn a_page_mounted_again_opens_the_server_focus_was_in() {
    let mut page = Page::new(SourceState::Reachable);
    page.go("Server Two");
    page.ok();
    page.go("Old shows");
    page.screen = ServersScreen::new(ENTRY, Some(page.focus));
    page.step(ScreenEvent::Enter(Enter::Restored));
    let want = FocusKey { entry: ENTRY, elem: page.focus };
    assert_eq!(Focusable::<TestHost>::reconcile(&page.screen, want, &page.cx()), want);
    assert_eq!(page.on(), "Old shows");
    for elem in [0, TAB_KEY_CHIP, OwnTab::Servers.key()] { assert_eq!(server_of(elem), None); }
}

#[test]
fn the_bar_leaves_and_its_own_icon_returns_to_the_servers() {
    let mut page = Page::new(SourceState::Reachable);
    page.ok();
    assert_eq!(page.screen.open(), Some(ONE));
    let said = page.step(ScreenEvent::Activate(OwnTab::Servers.key()));
    assert!(page.screen.open().is_none() && said.iter().all(|fx| !matches!(fx, Fx::App(_))));
    let said = page.step(ScreenEvent::Activate(TAB_KEY_MOVIES));
    assert!(said.iter().any(|fx| matches!(fx, Fx::App(AppFx::Home(HomeReq::Tab(HomeTab::Movies))))));
}
