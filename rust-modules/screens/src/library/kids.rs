//! **Reflex: the Kids page**, a peer of Home on the strip. It is upstream's Recommended page (tabs,
//! a wide row of what is in progress, rows of posters) reading `plx_data::kids`' rows in place of a
//! library's, with its own two tabs, greeting and colours.
//!
//! Every call into the page is made while `kids::Asking` is held, which is how the page's questions
//! to the host find these rows. What the page tells a library's store is dropped on the way out: the
//! rows are not that library's.
use super::*;
mod greeting;
mod pin;

use pin::{Pad, Then};
use plx_data::kids::{asking, lock, Asking, Tab};
use plx_machine::machine::Stamped;
use plx_os::i18n::msg;
use plx_ui::page_header::{item, HeaderItem};

/// The sunny ground: night blue with the sun at the top right and the sea at the bottom left.
const SUNNY: [[f32; 3]; 4] = [[0.16, 0.12, 0.38], [0.80, 0.42, 0.30], [0.16, 0.46, 0.58], [0.22, 0.14, 0.40]];
const SUN: [f32; 4] = [1.0, 0.839, 0.42, 1.0];
/// The room for the greeting, to the right of the tabs.
const HELLO_W: f32 = 1200.0;

/// The page's ground, `None` on any other page.
pub(super) fn ground() -> Option<[[f32; 3]; 4]> {
    asking().map(|_| SUNNY)
}

/// How far the ground leans to its colours: upstream's faint lean anywhere but here.
pub(super) fn ground_weights() -> [f32; 4] {
    if asking().is_some() { [0.9; 4] } else { plx_ui::widgets::PageGround::CARD_W }
}

/// The page's tabs, `None` on any other page.
pub(super) fn tabs() -> Option<Vec<HeaderItem>> {
    let now = asking()?;
    let pin = if lock::on() { msg::reflex_kids_unlock() } else { msg::reflex_kids_lock() };
    Some([(Some(Tab::Watch), msg::reflex_kids_watch()), (Some(Tab::Collections), msg::library_header_collections()), (None, pin)].into_iter()
        .map(|(tab, label)| HeaderItem { selected_plate: tab == Some(now), ..item(label) }).collect())
}

pub struct KidsScreen {
    page: RecommendedScreen,
    entry: EntryId,
    tab: Tab,
    pad: Option<Pad>,
}

impl KidsScreen {
    pub const WORD: &'static str = plx_ui::reflex::OwnTab::Kids.word();
    pub const SHAPE: &'static str = "KidsScreen{tab:u32,pad:Option<{then:u32,typed:u32}>,page:RecommendedScreen}";

    pub fn new(entry: EntryId, instance: InstanceId) -> Self {
        Self { page: RecommendedScreen::new(entry, instance, SecKind::Movie), entry, tab: Tab::Watch, pad: None }
    }

    pub fn restore(&mut self, memory: &LibraryMemory) {
        self.page.restore(memory);
    }

    /// The tab whose rows the page is showing.
    pub fn tab(&self) -> Tab {
        self.tab
    }

    /// The PIN panel has every press while it is open. `None`: an event it has no part in.
    fn step_pad<H: LibraryLike>(&mut self, ev: &ScreenEvent<H>, fx: &mut Effects<'_, H>) -> Option<Handled> {
        let pressed = match ev {
            ScreenEvent::Input(input) => match input.kind {
                InputKind::Key { key: Key::Back, edge: Edge::Down, .. } => { self.pad = None; true }
                InputKind::Key { sym, wcode, edge: Edge::Down, .. } => match plx_ui::consts::pin_digit(sym, wcode) {
                    Some(digit) => {
                        if let Some(then) = self.pad.as_mut()?.typed(char::from(digit)) {
                            self.pad = None;
                            if let Then::Leave(req) = then { fx.push(Fx::App(AppFx::Library(req))); }
                        }
                        true
                    }
                    None => false,
                },
                _ => false,
            },
            ScreenEvent::Activate(_) | ScreenEvent::PressCommit(_) | ScreenEvent::PressHold(_) => false,
            _ => return None,
        };
        if pressed { fx.invalidate(Provenance::Input); }
        Some(Handled::Yes)
    }

    /// The element an event presses, if it presses one.
    fn pressed<H: LibraryLike>(&self, ev: &ScreenEvent<H>, cx: &Cx<'_, H>) -> Option<u32> {
        match ev {
            ScreenEvent::Activate(elem) => Some(*elem),
            ScreenEvent::PressCommit(_) => cx.focus.current.filter(|key| key.entry == self.entry).map(|key| key.elem),
            _ => None,
        }
    }
}

/// What leaves the page of what its inner page said.
fn passes<H: LibraryLike>(fx: Fx<H>) -> Option<Fx<H>> {
    match fx {
        Fx::App(AppFx::Store(StoreId::Browse, _))
        | Fx::App(AppFx::Library(LibraryReq::PublishShelves { .. } | LibraryReq::OpenListing { .. })) => None,
        Fx::App(AppFx::Library(LibraryReq::BackToHome { .. })) => Some(Fx::App(AppFx::Library(LibraryReq::Tab(HomeTab::Home)))),
        other => Some(other),
    }
}

impl<H: LibraryLike> Machine<H> for KidsScreen {
    type Ev = ScreenEvent<H>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        if self.pad.is_some() {
            if let Some(handled) = self.step_pad(ev, fx) { return handled; }
        }
        if let Some(elem) = self.pressed(ev, cx) {
            if HomeTab::from_strip_key(elem) == Some(HomeTab::Reflex(plx_ui::reflex::OwnTab::Kids)) { return Handled::Yes; }
            let _asking = Asking::on(self.tab);
            if let Some(listing) = tabs::listing_of(elem) {
                if listing == Listing::All {
                    self.pad = Some(Pad::new(if lock::on() { Then::TurnOff } else { Then::Choose }));
                    fx.invalidate(Provenance::Input);
                    return Handled::Yes;
                }
                self.tab = if listing == Listing::Collections { Tab::Collections } else { Tab::Watch };
                fx.invalidate(Provenance::Input);
                return Handled::Yes;
            }
        }
        let _asking = Asking::on(self.tab);
        let mut said: Vec<Stamped<H>> = Vec::new();
        let from = fx.from();
        let handled = {
            let mut inner = Effects::from_handle(&mut said, from, fx.present());
            self.page.step(ev, cx, &mut inner)
        };
        for stamped in said {
            match passes(stamped.fx) {
                Some(Fx::App(AppFx::Library(req @ (LibraryReq::Tab(_) | LibraryReq::Account)))) if lock::on() => {
                    self.pad = Some(Pad::new(Then::Leave(req)));
                    fx.invalidate(Provenance::Input);
                }
                Some(out) => fx.push(out),
                None => {}
            }
        }
        handled
    }
}

impl LogicalState for KidsScreen {
    fn write(&self, c: &mut Canon) {
        c.u32(self.tab as u32);
        match &self.pad {
            Some(pad) => pad.write(c),
            None => { c.u32(0); }
        }
        self.page.write(c);
    }
    fn probe(&self, out: &mut String) {
        out.push_str(Self::WORD);
    }
}

impl<H: LibraryLike> Focusable<H> for KidsScreen {
    fn groups(&self, cx: &Cx<'_, H>, out: &mut Vec<GroupSpec>) {
        let _asking = Asking::on(self.tab);
        self.page.groups(cx, out);
    }
    fn group_of(&self, elem: &u32, cx: &Cx<'_, H>) -> Option<GroupId> {
        let _asking = Asking::on(self.tab);
        self.page.group_of(elem, cx)
    }
    fn neighbour(&self, key: FocusKey<u32>, dir: Dir, cx: &Cx<'_, H>) -> Step<u32> {
        let _asking = Asking::on(self.tab);
        self.page.neighbour(key, dir, cx)
    }
    fn place(&self, elem: &u32, cx: &Cx<'_, H>, at: At) -> Option<Placed> {
        let _asking = Asking::on(self.tab);
        self.page.place(elem, cx, at)
    }
    fn reconcile(&self, want: FocusKey<u32>, cx: &Cx<'_, H>) -> FocusKey<u32> {
        let _asking = Asking::on(self.tab);
        self.page.reconcile(want, cx)
    }
    fn seat(&self, group: GroupId, from: Placed, cx: &Cx<'_, H>) -> FocusKey<u32> {
        let _asking = Asking::on(self.tab);
        self.page.seat(group, from, cx)
    }
    fn a11y(&self, key: &u32, cx: &Cx<'_, H>) -> Option<A11y<'_>> {
        let _asking = Asking::on(self.tab);
        self.page.a11y(key, cx)
    }
    fn a11y_elems(&self, g: GroupId, cx: &Cx<'_, H>, out: &mut Vec<u32>) {
        let _asking = Asking::on(self.tab);
        self.page.a11y_elems(g, cx, out);
    }
    fn a11y_find(&self, path: &A11yPath, cx: &Cx<'_, H>) -> Option<u32> {
        let _asking = Asking::on(self.tab);
        self.page.a11y_find(path, cx)
    }
}

impl<H: LibraryLike> Screen<H> for KidsScreen {
    fn focused_card<'a>(&self, cx: &Cx<'a, H>, focus: Option<FocusKey<u32>>, at: Option<At>) -> Option<plx_ui::screen::FocusedCard<'a>> {
        let _asking = Asking::on(self.tab);
        self.page.focused_card(cx, focus, at)
    }
    fn redraw_focused(&self, f: &mut DrawFrame<'_, '_, H>, focus: Option<FocusKey<u32>>) {
        let _asking = Asking::on(self.tab);
        Screen::<H>::redraw_focused(&self.page, f, focus);
    }
    fn glides(&self) -> bool { Screen::<H>::glides(&self.page) }
    fn held_step_ms(&self) -> Option<u32> { Screen::<H>::held_step_ms(&self.page) }
    fn name(&self) -> &'static str { Self::WORD }
    fn a11y_ns(&self) -> &'static str { Self::WORD }
    fn state(&self) -> &dyn LogicalState { self }
    fn crumb(&self, _: &Cx<'_, H>) -> Option<Cow<'_, str>> { None }
    fn prepare(&mut self, b: &mut Budget, cx: &Cx<'_, H>) {
        let _asking = Asking::on(self.tab);
        self.page.prepare(b, cx);
    }
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        let _asking = Asking::on(self.tab);
        Screen::<H>::draw(&mut self.page, f);
        let hello = greeting::greeting(&plx_data::kids::names::list(), |way| f.cx.measure.width_str(way, RecommendedScreen::BESIDE_TITLE, true) <= HELLO_W);
        self.page.draw_beside_title(f, &hello, SUN);
        if let Some(pad) = &self.pad { pad.draw(f.painter.alpha(f.page_alpha)); }
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn memory(&self) -> PageMemory { Screen::<H>::memory(&self.page) }
    fn links(&self, out: &mut Vec<Link>) { Screen::<H>::links(&self.page, out); }
    fn holds_arrival(&self, dir: Dir) -> bool { Screen::<H>::holds_arrival(&self.page, dir) }
    fn as_any(&self) -> Option<&dyn std::any::Any> { Some(self) }
}
