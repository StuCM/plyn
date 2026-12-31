//! **The Discover page** (Reflex): a peer of Home on the strip. The page is empty for now: it wears
//! the shared bar, says so, and routes the strip and BACK. Its rows arrive in a later change.
//!
//! It declares no focus group of its own, so focus stays on the strip (`Bridge::capture_chrome`
//! publishes this page's pill as the strip's fallback).
use plx_machine::machine::{
    Canon, Cx, Edge, Effects, EntryId, FocusKey, Fx, GroupId, Handled, InputEvent, InputKind, Key,
    LogicalState, Machine,
};
use plx_machine::present::Provenance;
use plx_ui::screen::{
    At, Dir, DrawFrame, FocusSource, Focusable, GroupSpec, HitSource, Placed, RenderStrategy, Screen,
    ScreenEvent, Step,
};
use plx_ui::reflex::OwnTab;
use plx_ui::theme;
use plx_ui::widgets::{StatusKind, StatusOverlay};
use plx_ui::Rect;

use crate::registry::{AppFx, AppLike, HomeReq, HomeTab};

pub struct DiscoverScreen {
    entry: EntryId,
}

impl DiscoverScreen {
    /// The heartbeat word, byte-identical to the route word.
    pub const WORD: &'static str = OwnTab::Discover.word();
    pub const SHAPE: &'static str = "DiscoverScreen{entry:u32}";

    pub fn new(entry: EntryId) -> Self {
        Self { entry }
    }

    fn route<H: AppLike>(out: HomeReq, fx: &mut Effects<'_, H>) {
        fx.push(Fx::App(AppFx::Home(out)));
        fx.invalidate(Provenance::Input);
    }

    /// A press on the shared bar: the other tabs and the chip are requests; the Discover pill is the
    /// page the reader is already on.
    fn activate<H: AppLike>(elem: u32, fx: &mut Effects<'_, H>) -> Handled {
        if let Some(req) = crate::registry::room_press(elem) {
            fx.push(Fx::App(AppFx::Loop(req)));
            return Handled::Yes;
        }
        match HomeTab::from_strip_key(elem) {
            Some(HomeTab::Reflex(OwnTab::Discover)) => {}
            Some(tab) => Self::route(HomeReq::Tab(tab), fx),
            None if elem == plx_ui::widgets::TAB_KEY_CHIP => Self::route(HomeReq::Account, fx),
            None => return Handled::No,
        }
        Handled::Yes
    }
}

impl LogicalState for DiscoverScreen {
    fn write(&self, c: &mut Canon) {
        c.u32(self.entry.0);
    }
    fn probe(&self, out: &mut String) {
        out.push_str(Self::WORD);
    }
}

impl<H: AppLike> Machine<H> for DiscoverScreen {
    type Ev = ScreenEvent<H>;

    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        match ev {
            ScreenEvent::Enter(_) => {
                fx.invalidate(Provenance::Nav);
                Handled::Yes
            }
            ScreenEvent::Activate(elem) => Self::activate(*elem, fx),
            // The strip is a `Control` group: the remote's OK on a pill arrives as a committed press.
            ScreenEvent::PressCommit(_) => match cx.focus.current.filter(|key| key.entry == self.entry) {
                Some(key) => Self::activate(key.elem, fx),
                None => Handled::No,
            },
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Back, edge: Edge::Down, .. }, .. }) => {
                Self::route(HomeReq::Tab(HomeTab::Home), fx);
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

impl<H: AppLike> Focusable<H> for DiscoverScreen {
    fn groups(&self, _: &Cx<'_, H>, _: &mut Vec<GroupSpec>) {}
    fn group_of(&self, _: &u32, _: &Cx<'_, H>) -> Option<GroupId> {
        None
    }
    fn neighbour(&self, _: FocusKey<u32>, _: Dir, _: &Cx<'_, H>) -> Step<u32> {
        Step::Edge
    }
    fn place(&self, _: &u32, _: &Cx<'_, H>, _: At) -> Option<Placed> {
        None
    }
    fn reconcile(&self, want: FocusKey<u32>, _: &Cx<'_, H>) -> FocusKey<u32> {
        want
    }
    fn seat(&self, _: GroupId, _: Placed, _: &Cx<'_, H>) -> FocusKey<u32> {
        FocusKey { entry: self.entry, elem: OwnTab::Discover.key() }
    }
}

impl<H: AppLike> Screen<H> for DiscoverScreen {
    fn name(&self) -> &'static str {
        Self::WORD
    }
    fn a11y_ns(&self) -> &'static str {
        Self::WORD
    }
    fn state(&self) -> &dyn LogicalState {
        self
    }
    fn crumb(&self, _: &Cx<'_, H>) -> Option<std::borrow::Cow<'_, str>> {
        None
    }
    fn prepare(&mut self, _: &mut plx_ui::frame::Budget, _: &Cx<'_, H>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        plx_gfx::gfx::frame_clear(theme::CLEAR_RGB.0, theme::CLEAR_RGB.1, theme::CLEAR_RGB.2);
        let p = f.painter.alpha(f.page_alpha);
        StatusOverlay::new(Rect::FULL, plx_os::i18n::msg::reflex_discover_pending_c(), StatusKind::Empty)
            .draw_measured(&plx_ui::Env::inert(), p, f.measure);
    }
    fn render(&self) -> RenderStrategy {
        RenderStrategy::Page
    }
    fn focus_source(&self) -> FocusSource {
        FocusSource::Engine
    }
    fn hit_source(&self) -> HitSource {
        HitSource::Engine
    }
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
pub(crate) mod tests;
