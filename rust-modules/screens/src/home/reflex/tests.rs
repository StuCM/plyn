//! The page on its own: where rows rest, when the artwork follows, and that no billboard is left. The
//! walk through the application is `src/app/reflex_home_tests.rs`.
use super::*;
use plx_machine::machine::{FocusRead, Host, InputOwner, PressRead};
use plx_ui::fixture::FixtureMeasure;

struct TestHost;
impl Host for TestHost {
    type Arg = crate::registry::AppArg;
    type Fx = AppFx;
    type Msg = crate::registry::AppMsg;
    type Elem = u32;
    type Views<'a> = HubsView<'a>;
    type Init = crate::registry::NoInit;
    type Memory = PageMemory;
}
impl crate::registry::ScreenInputsLike for TestHost {
    fn screen_inputs<'a>(_: &Cx<'a, Self>) -> &'a crate::registry::ScreenInputs { crate::registry::empty_fixture() }
}
impl HomeLike for TestHost {
    fn clock_facts<'a>(_: &Cx<'a, Self>) -> Option<&'a plx_plex::plex::ClockFacts> { None }
    fn hubs<'a>(cx: &Cx<'a, Self>) -> HubsView<'a> { cx.views }
}

const ENTRY: EntryId = EntryId(7);

struct Rig {
    snap: plx_data::pms::HubsSnapshot,
    page: OwnHomeScreen,
    focus: Option<FocusKey<u32>>,
    ms: u32,
}

impl Rig {
    fn new(rows: usize, cols: usize) -> Self {
        let mut state = plx_data::pms::PmsState::default();
        let adapter = Arc::new(plx_data::pms::PmsAdapter::default());
        if rows == 0 {
            plx_data::pms::seed_for_test(&mut state, &adapter, 0, plx_data::pms::HubState::Failed);
        } else {
            plx_data::pms::seed_grid_for_test(&mut state, &adapter, rows, cols);
        }
        let snap = plx_data::pms::hubs_snapshot(&state);
        let mut rig = Self { snap, page: OwnHomeScreen::new(ENTRY, InstanceId(9)), focus: None, ms: 0 };
        rig.step(ScreenEvent::Mount);
        rig
    }

    fn step(&mut self, ev: ScreenEvent<TestHost>) -> Vec<Fx<TestHost>> {
        let cx = cx(&self.snap, self.focus, self.ms);
        let mut out = Vec::new();
        let mut present = plx_machine::present::Present::new();
        let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(9)), &mut present);
        self.page.step(&ev, &cx, &mut fx);
        out.into_iter().map(|stamped| stamped.fx).collect()
    }

    fn ticks(&mut self, n: u32) {
        for _ in 0..n {
            self.ms += 16;
            self.step(ScreenEvent::Tick(Tick { ms: self.ms, dt_us: 16_667 }));
        }
    }

    fn focus(&mut self, row: usize, col: usize, by: By) {
        let to = FocusKey { entry: ENTRY, elem: self.page.page.rows[row].elems[col] };
        let from = self.focus.replace(to);
        self.step(ScreenEvent::FocusMoved { from, to, by });
    }

    fn key(&mut self, key: Key) -> Vec<Fx<TestHost>> {
        self.step(ScreenEvent::Input(InputEvent { at: Tick { ms: self.ms, dt_us: 0 }, source: plx_machine::machine::Source::Sdl,
            kind: InputKind::Key { key, sym: 0, wcode: 0, edge: Edge::Down, at_edge: false } }))
    }

    fn showing(&self) -> Option<&str> { self.page.title.as_ref().map(|m| m.rk.as_str()) }
    fn focused(&self) -> String {
        self.page.focused_title(self.snap.view(), self.focus).expect("a card has focus").rk.clone()
    }
}

fn cx(snap: &plx_data::pms::HubsSnapshot, focus: Option<FocusKey<u32>>, ms: u32) -> Cx<'_, TestHost> {
    Cx { views: snap.view(), tick: Tick { ms, dt_us: 16_667 }, measure: &FixtureMeasure, modal: Default::default(),
        page_image: Default::default(), hold_hint: Default::default(), press: PressRead::default(),
        focus: FocusRead { current: focus, ..Default::default() }, owner: InputOwner::Entry(ENTRY) }
}

#[test]
fn every_focused_row_rests_on_the_one_line() {
    let _guard = plx_base::testlock::serial();
    let mut rig = Rig::new(4, 6);
    for row in [0, 1, 2, 3, 1, 0] {
        rig.focus(row, 0, By::Dir);
        rig.ticks(240);
        assert!((rig.page.page.grid.base_y(row) - ROW_LINE).abs() < 0.5, "row {row}: {}", rig.page.page.grid.base_y(row));
        for above in 0..row { assert_eq!(rig.page.row_alpha(above), 0.0, "row {above} is out of the text's way"); }
        for shown in row..4 { assert_eq!(rig.page.row_alpha(shown), 1.0); }
        let cx = cx(&rig.snap, rig.focus, rig.ms);
        let elem = rig.focus.unwrap().elem;
        let (drawn, settled) = [At::Drawn, At::SpringTarget].map(|at| Focusable::<TestHost>::place(&rig.page, &elem, &cx, at).unwrap().rect).into();
        assert!((drawn.y - settled.y).abs() < 1.0, "what a jump aims at is where it is drawn");
    }
}

#[test]
fn the_artwork_follows_focus_once_it_rests() {
    let _guard = plx_base::testlock::serial();
    let mut rig = Rig::new(2, 8);
    rig.focus(0, 0, By::Restore);
    rig.ticks(1);
    assert_eq!(rig.showing(), Some(rig.focused().as_str()), "the first title does not wait");
    rig.ticks(60);
    let first = rig.focused();
    for col in 1..5 {
        rig.focus(0, col, By::Dir);
        rig.ticks(6);
        assert_eq!(rig.showing(), Some(first.as_str()), "a run along the row turns nothing");
    }
    rig.ticks(REST_MS / 16 + 2);
    assert_eq!(rig.showing(), Some(rig.focused().as_str()));
    rig.ticks(60);
    assert_eq!(rig.page.text.as_ref().map(|m| m.rk.clone()), Some(rig.focused()));
    assert_eq!((rig.page.ink.pos, rig.page.ink.vel), (1.0, 0.0), "landed, so the page can go idle");
    let last = rig.focused();
    rig.focus = Some(FocusKey { entry: ENTRY, elem: STRIP_HOME_ELEM });
    rig.ticks(60);
    assert_eq!(rig.showing(), Some(last.as_str()), "the bar has no title: the last one stays");
}

#[test]
fn there_is_no_billboard_to_reach() {
    let _guard = plx_base::testlock::serial();
    let mut rig = Rig::new(3, 4);
    rig.focus(0, 0, By::Dir);
    rig.ticks(30);
    let cx = cx(&rig.snap, rig.focus, rig.ms);
    let first = rig.page.first_group().unwrap();
    let mut groups = Vec::new();
    Focusable::<TestHost>::groups(&rig.page, &cx, &mut groups);
    assert!(groups.iter().all(|group| group.id != HERO_GROUP) && groups.len() == 3);
    let mut links = Vec::new();
    Screen::<TestHost>::links(&rig.page, &mut links);
    assert!(links.iter().all(|link| link.from != HERO_GROUP && link.to != HERO_GROUP));
    assert!(links.iter().any(|link| (link.from, link.dir, link.to) == (STRIP, Dir::Down, first)));
    assert!(links.iter().any(|link| (link.from, link.dir, link.to) == (first, Dir::Up, STRIP)));
    let want = Focusable::<TestHost>::reconcile(&rig.page, FocusKey { entry: ENTRY, elem: HERO_PLAY_ELEM }, &cx);
    assert_eq!(Some(want.elem), rig.page.first_card());
    assert!(Screen::<TestHost>::strip_reachable(&rig.page));
    plx_ui::a11y::conform::<TestHost, _>(&rig.page, &cx);
}

#[test]
fn back_climbs_to_the_first_row_and_then_leaves() {
    let _guard = plx_base::testlock::serial();
    let mut rig = Rig::new(3, 4);
    rig.focus(2, 1, By::Dir);
    rig.ticks(30);
    let first = rig.page.first_group().unwrap();
    assert!(rig.key(Key::Back).iter().any(|fx| matches!(fx,
        Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(group) }))) if *group == first)));
    rig.focus(0, 1, By::Dir);
    assert!(rig.key(Key::Back).iter().any(|fx| matches!(fx, Fx::App(AppFx::Loop(LoopReq::BackAtRoot)))));
}

#[test]
fn with_no_rows_the_page_is_upstreams_read_out_and_its_button() {
    let _guard = plx_base::testlock::serial();
    let mut rig = Rig::new(0, 0);
    rig.ticks(5);
    let cx = cx(&rig.snap, None, rig.ms);
    let mut groups = Vec::new();
    Focusable::<TestHost>::groups(&rig.page, &cx, &mut groups);
    assert!(groups.iter().any(|group| group.id == HERO_GROUP && group.len == 1), "Retry");
    assert_eq!(rig.page.page.snap.pos, 0.0);
}

/// A still Home asks for no frames, whichever row it stands on: the panel holds the last one.
#[test]
fn a_page_at_rest_lets_the_frames_stop() {
    let _guard = plx_base::testlock::serial();
    let mut rig = Rig::new(3, 6);
    for (row, col) in [(0, 0), (1, 3), (2, 0)] {
        rig.focus(row, col, By::Dir);
        rig.ticks(300);
        let mut present = plx_machine::present::Present::new();
        present.take(0);
        present.acknowledge(0);
        let mut asked = 0;
        for _ in 0..120 {
            rig.ms += 16;
            let tick = Tick { ms: rig.ms, dt_us: 16_667 };
            let cx = cx(&rig.snap, rig.focus, rig.ms);
            let mut out = Vec::new();
            plx_machine::motion::report::frame_begin(0.016_667);
            let mut fx = Effects::new(&mut out, MachineId::Instance(InstanceId(9)), &mut present);
            rig.page.step(&ScreenEvent::Tick(tick), &cx, &mut fx);
            plx_machine::motion::report::collect_into(&mut present, 0);
            let wants = present.take(0);
            if wants { present.acknowledge(0); }
            asked += u32::from(wants);
        }
        assert_eq!(asked, 0, "row {row}");
    }
}

struct Ours;
impl Ours {
    fn on() -> Self { plx_appkit::own_layout::show(true); plx_data::one_title::show(true); Self }
}
impl Drop for Ours {
    fn drop(&mut self) { plx_appkit::own_layout::show(false); plx_data::one_title::show(false); plx_data::plex_lists::show_for_test(Vec::new(), Default::default()); }
}

fn card(kind: i32, n: usize, resume: bool) -> plx_data::pms::PmsMovie {
    plx_data::pms::PmsMovie { sid: plx_plex::plex::ServerId::from_raw(0), rk: format!("{kind}-{n}"), title: format!("Title {n}"), kind, thumb: "/show/poster".into(), still: "/episode/still".into(),
        show_rk: if kind == 3 { format!("s{n}") } else { String::new() }, show_title: "Show".into(), dur_ns: 100_000_000_000, resume_ms: if resume { 50_000 } else { 0 }, ..Default::default() }
}

/// Home with the deck's `episodes` and `films`, a Top 10 of ten shows, and one list under it.
fn own(episodes: usize, films: usize) -> Rig {
    let list = |id: &'static str, n: usize| plx_data::plex_lists::ListRow { id, title: id.into(), items: (0..n).map(|i| Arc::new(card(1, i, false))).collect() };
    plx_data::plex_lists::show_for_test(vec![list("reflex.top.shows", 10), list("reflex.trending.shows", 6)], Default::default());
    let mut state = plx_data::pms::PmsState::default();
    let adapter = Arc::new(plx_data::pms::PmsAdapter::default());
    let deck = (0..episodes).map(|n| card(3, n, n == 0)).chain((0..films).map(|n| card(0, n, true))).collect();
    plx_data::pms::own_rows::seed_deck_for_test(&mut state, &adapter, deck);
    let mut rig = Rig { snap: plx_data::pms::hubs_snapshot(&state), page: OwnHomeScreen::new(ENTRY, InstanceId(9)), focus: None, ms: 0 };
    rig.step(ScreenEvent::Mount);
    rig
}

fn title_of(rig: &Rig, row: usize) -> (String, String) {
    let hub = rig.page.page.hub(rig.snap.view(), row).unwrap();
    (hub.title.into(), hub.source.into())
}

#[test]
fn both_continue_watching_rows_show_together_and_every_other_row_alone() {
    let _guard = plx_base::testlock::serial();
    let _ours = Ours::on();
    let mut rig = own(3, 2);
    assert_eq!([title_of(&rig, 0).1, title_of(&rig, 1).1], ["TV shows", "Films"]);
    for row in [0, 1, 2, 3, 1, 0] {
        rig.focus(row, 0, By::Dir);
        rig.ticks(240);
        let grid = &rig.page.page.grid;
        let (top, next) = (grid.base_y(row) + CARD_DY, grid.base_y(row + 1));
        assert!((grid.base_y(row) - if row == 0 { PAIR_LINE } else { ROW_LINE }).abs() < 0.5);
        assert!(heading_y(grid.base_y(row), 40.0) > TEXT_FOOT - 30.0 && top + CARD_H < SCR_H);
        if row == 3 { continue; }
        let tiles = SCR_H - next - CARD_DY;
        if row == 0 { assert!((90.0..=100.0).contains(&tiles), "{tiles}: the tops of the films"); }
        else { assert!(tiles < 0.0 && heading_y(next, 0.0) + 28.0 < SCR_H, "{tiles}: a heading and no tile"); }
        for above in 0..row { assert_eq!(rig.page.row_alpha(above), 0.0); }
    }
}

#[test]
fn one_continue_watching_row_is_first_and_rests_where_any_row_does() {
    let _guard = plx_base::testlock::serial();
    let _ours = Ours::on();
    for (episodes, films, of) in [(3, 0, "TV shows"), (0, 2, "Films")] {
        let mut rig = own(episodes, films);
        assert_eq!(title_of(&rig, 0), ("Continue watching".into(), of.into()));
        rig.focus(0, 0, By::Dir);
        rig.ticks(240);
        assert!((rig.page.page.grid.base_y(0) - ROW_LINE).abs() < 0.5, "{of}");
    }
}

#[test]
fn our_tiles_are_posters_with_a_bar_where_there_is_one_to_show_and_no_words() {
    let _guard = plx_base::testlock::serial();
    let _ours = Ours::on();
    let rig = own(2, 1);
    let cx = cx(&rig.snap, None, 0);
    for row in 0..4 {
        let cards = rig.page.page.cards(rig.snap.view(), row);
        let label = CardSource::<TestHost>::label(&cards, 0);
        assert!(matches!(CardSource::<TestHost>::art(&cards, 0), Art::Poster(Some(_))) && label.title.is_none() && label.caption.is_none(), "row {row}");
        assert_eq!((rig.page.page.row_style(row).w, rig.page.page.row_style(row).h), (CARD_W, CARD_H));
    }
    let bar = |row, i| CardSource::<TestHost>::progress(&rig.page.page.cards(rig.snap.view(), row), i);
    assert_eq!((bar(0, 0), bar(0, 1), bar(1, 0)), (Some(0.5), None, Some(0.5)), "an episode not begun has none");
    plx_ui::a11y::conform::<TestHost, _>(&rig.page, &cx);
}

/// What is aimed at is where it is drawn, to the tenth; and nothing of a tile is under the next number.
#[test]
fn a_top_ten_leaves_room_for_its_numbers_and_reaches_the_tenth() {
    let _guard = plx_base::testlock::serial();
    let _ours = Ours::on();
    let mut rig = own(1, 1);
    for col in 0..10 {
        rig.focus(2, col, By::Dir);
        rig.ticks(200);
        let cx = cx(&rig.snap, rig.focus, rig.ms);
        let elem = rig.focus.unwrap().elem;
        let placed = Focusable::<TestHost>::place(&rig.page, &elem, &cx, At::Drawn).unwrap().rect;
        let shelf = &rig.page.page.grid.shelves[2];
        let tile = card_x(&NUMBERED, col, shelf.scroll());
        assert!((placed.x + placed.w / 2.0 - tile - CARD_W / 2.0).abs() < 1.0, "{placed:?} {tile}");
        let number = tile + plx_ui::reflex::numbers::before_tile(col + 1);
        assert!(number >= 0.0 && tile + CARD_W <= SCR_W - MARGIN_X + 1.0, "number {} is whole on screen", col + 1);
        assert!(number > tile - NUMBERED.gap, "clear of the tile before");
    }
}

/// Every row's title has a logo to ask for: an episode's is its show's.
#[test]
fn every_rows_title_names_a_logo() {
    let _guard = plx_base::testlock::serial();
    let _ours = Ours::on();
    let rig = own(1, 1);
    let of = |row: usize| hero_logo_source(&rig.page.page.hub(rig.snap.view(), row).unwrap().items[0]);
    assert!(format!("{:?}", of(0)).contains("s0") && format!("{:?}", of(1)).contains("0-0") && format!("{:?}", of(2)).contains("1-0"));
}

#[test]
fn either_half_of_the_deck_asks_for_more_of_the_deck() {
    let _guard = plx_base::testlock::serial();
    let _ours = Ours::on();
    let rig = own(1, 1);
    for row in [0, 1] {
        let hub = rig.page.page.hub(rig.snap.view(), row).unwrap();
        assert!(matches!(hub_page_cmd(&hub, |sid, id, key| HubsCmd::CancelPage { sid, id, key }), Some(HubsCmd::CancelPage { id, .. }) if id == "home.continue"), "row {row}");
    }
}

#[test]
fn the_wheel_goes_a_row_at_a_time() {
    let _guard = plx_base::testlock::serial();
    let _ours = Ours::on();
    let mut rig = own(1, 1);
    rig.focus(0, 0, By::Dir);
    rig.ticks(200);
    for row in [1, 2, 3, 4, 4] { rig.page.wheel(-1.0); assert_eq!(rig.page.page.grid.scroll_target, rig.page.scroll_of(row)); }
    for row in [3, 2, 1, 0, 0] { rig.page.wheel(1.0); assert_eq!(rig.page.page.grid.scroll_target, rig.page.scroll_of(row)); }
}

/// A second server's answer arrives after the page opened, with newer titles than the first's.
#[test]
fn until_it_is_touched_home_stays_on_its_first_title() {
    let _guard = plx_base::testlock::serial();
    let _ours = Ours::on();
    let sent = |rig: &mut Rig| {
        rig.ms += 16;
        rig.step(ScreenEvent::Tick(Tick { ms: rig.ms, dt_us: 16_667 })).into_iter().find_map(|fx| match fx {
            Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::Elem(key) }))) => Some(key.elem),
            _ => None,
        })
    };
    let mut rig = own(3, 2);
    let first = rig.page.first_card();
    assert_eq!(sent(&mut rig), None, "nothing has focus yet");
    rig.focus(0, 0, By::Restore);
    assert_eq!(sent(&mut rig), None, "it is there");
    rig.focus(0, 2, By::Reconcile);
    assert_eq!(sent(&mut rig), first, "newer titles came before it");
    rig.key(Key::Right);
    assert_eq!(sent(&mut rig), None, "whoever pressed a key chose where they are");
}
