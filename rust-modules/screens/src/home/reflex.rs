//! **Reflex: its own Home page.** One layout: the focused title's artwork, logo, facts and summary over
//! rows of slim tiles. The focused row rests on one line ([`ROW_LINE`]) with the next heading under it; the
//! first of the two Continue watching rows rests higher, so that the second shows with it.
//!
//! The rows are upstream's [`HomeScreen`], held inside and kept on its shelves (`snap` at 1): keys, paging,
//! item menus, landings and page memory are all its own. What is ours is where the rows rest, the artwork
//! and text over them, and that there is no billboard: a target upstream sends there goes to the first row.
//! With no rows to show (loading, failed, empty) the page is upstream's whole.
use super::*;
use plx_machine::machine::Stamped;
use plx_ui::containers::tabs::STRIP;

/// The base line of the focused row: its heading stands above it, the next row's at the screen's foot.
const ROW_LINE: f32 = 584.0;
/// How much of the second Continue watching row's tiles shows under the first.
const PAIR_PEEK: f32 = 96.0;
/// The first one's line, for that.
const PAIR_LINE: f32 = SCR_H - PAIR_PEEK - CARD_DY - ROW_STEP;
const ROW_STEP: f32 = RowStyle::HOME.pitch_fixed() + ui_cards::LABEL_BAND_COLLAPSED;
/// A row that has gone above its line is gone this many px up, before it reaches the text.
const ROW_GONE: f32 = 110.0;
const PAIR_GONE: f32 = 40.0;
/// The foot of the text block: one place for every row, clear of the highest heading.
const TEXT_FOOT: f32 = 424.0;
/// A figure's top from its tile's.
const NUMBER_DY: f32 = 110.0;
/// How long focus rests on a title before the page turns to it: no artwork is asked for before then.
const REST_MS: u32 = 300;
/// The text's fade, out and in.
const K_TEXT: f32 = 260.0;

/// Our rows' tiles: posters at upstream's size with nothing under them, and a Top 10's with room for its
/// numbers between.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum OwnRow {
    Slim,
    Numbered,
}

const NUMBERED: RowStyle = RowStyle { gap: 192.0, margin_x: MARGIN_X + 162.0, ..RowStyle::HOME };

impl OwnRow {
    /// `None` while this page is off, and for a row that is upstream's.
    pub(super) fn of(identity: &HomeHubIdentity) -> Option<Self> {
        if !plx_appkit::own_layout::on() { return None; }
        match identity {
            HomeHubIdentity::ContinueWatching => Some(Self::Slim),
            HomeHubIdentity::Identifier { id, .. } if id.starts_with(plx_data::plex_lists::TOP) => Some(Self::Numbered),
            HomeHubIdentity::Identifier { id, .. } => id.starts_with("reflex.").then_some(Self::Slim),
            _ => None,
        }
    }

    pub(super) fn style(self) -> &'static RowStyle {
        match self {
            Self::Slim => &RowStyle::HOME,
            Self::Numbered => &NUMBERED,
        }
    }
}

/// The films row is half of the deck, so its ask for more is the deck's.
pub(super) fn films_page(hub: &HubRef<'_>, make: impl FnOnce(plx_plex::plex::ServerId, String, String) -> HubsCmd) -> Option<HubsCmd> {
    hub_page_cmd(&HubRef { identity: Some(HubIdentity::ContinueWatching), ..*hub }, make)
}

pub struct OwnHomeScreen {
    page: HomeScreen,
    backdrop: Backdrop,
    /// The title the artwork is of.
    title: Option<Arc<PmsMovie>>,
    /// The title the text is of: it follows once the old text has faded.
    text: Option<Arc<PmsMovie>>,
    ink: Spring,
    /// The tile focus is on, and since when (ms).
    rest: (Option<u32>, u32),
    /// Nobody has touched the page since it opened: it stays on its first title as the servers answer.
    opening: bool,
}

fn same(a: Option<&Arc<PmsMovie>>, b: Option<&Arc<PmsMovie>>) -> bool {
    a.map(|m| (m.sid, &m.rk)) == b.map(|m| (m.sid, &m.rk))
}

fn is_hero(elem: u32) -> bool {
    matches!(elem, HERO_PLAY_ELEM | HERO_INFO_ELEM | HERO_WATCHLIST_ELEM)
}

impl OwnHomeScreen {
    pub fn new(entry: EntryId, id: InstanceId) -> Self {
        let mut page = HomeScreen::new(entry, id);
        page.grid.scroll_target = GRID_TOP_Y - PAIR_LINE;
        page.grid.scroll_y.jump(page.grid.scroll_target);
        Self { page, backdrop: Backdrop::new(), title: None, text: None, ink: Spring::at(0.0), rest: (None, 0), opening: true }
    }

    pub fn restore(&mut self, memory: &HomeMemory) {
        self.opening = false;
        self.page.restore(memory);
    }

    /// Are there rows? Without them the page, its read-out and its button are upstream's.
    fn stands(&self) -> bool {
        !self.page.rows.is_empty()
    }

    fn first_group(&self) -> Option<GroupId> {
        self.page.rows.first().map(|row| row.group)
    }

    fn first_card(&self) -> Option<u32> {
        self.page.rows.iter().find_map(|row| row.elems.first().copied())
    }

    /// Is `row` the first of both Continue watching rows?
    fn leads_pair(&self, row: usize) -> bool {
        row == 0 && self.page.rows.len() > 1 && self.page.rows[..2].iter().all(|row| row.identity.is_deck())
    }

    fn line_of(&self, row: usize) -> f32 {
        if self.leads_pair(row) { PAIR_LINE } else { ROW_LINE }
    }

    /// The scroll that rests `row` on its line.
    fn scroll_of(&self, row: usize) -> f32 {
        GRID_TOP_Y + self.page.shelf_top(row, None, 0.0) - self.line_of(row)
    }

    /// Hold upstream's page on its shelves.
    fn hold(&mut self) {
        if self.stands() && (self.page.snap_target, self.page.snap.pos, self.page.snap.vel) != (1.0, 1.0, 0.0) {
            self.page.snap_target = 1.0;
            self.page.snap.jump(1.0);
            self.page.layout_grid();
        }
    }

    /// Aim the page at the focused row, unless the pointer has moved it.
    fn aim(&mut self, focus: Option<FocusKey<u32>>) {
        if self.page.free { return; }
        if let Some(row) = self.page.rest_row(focus).filter(|row| *row < self.page.rows.len()) {
            self.page.grid.scroll_target = self.scroll_of(row);
        }
    }

    fn seat_first<H: HomeLike>(&self, fx: &mut Effects<'_, H>) {
        if let Some(group) = self.first_group() {
            fx.push(Fx::Deliver(MachineId::Instance(self.page.instance),
                Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(group) }))));
        }
    }

    /// Hand `ev` to upstream's page. A seat it asks for on the billboard is the first row's.
    fn pass<H: HomeLike>(&mut self, ev: &ScreenEvent<H>, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        let mut said: Vec<Stamped<H>> = Vec::new();
        let from = fx.from();
        let handled = {
            let mut inner = Effects::from_handle(&mut said, from, fx.present());
            self.page.step(ev, cx, &mut inner)
        };
        for stamped in said {
            match stamped.fx {
                Fx::Deliver(_, Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::ContainerGroup(HERO_GROUP) })))
                    if self.stands() => self.seat_first(fx),
                other => fx.push(other),
            }
        }
        handled
    }

    /// A server that answers late puts newer titles before the one focus opened on.
    fn hold_first<H: HomeLike>(&self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        let Some(elem) = self.first_card().filter(|_| self.opening) else { return };
        let Some(at) = cx.focus.current.filter(|key| key.entry == self.page.entry) else { return };
        if at.elem != elem && self.page.focused_grid(Some(at)).is_some() {
            fx.push(Fx::Deliver(MachineId::Instance(self.page.instance),
                Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus: FocusTarget::Elem(FocusKey { elem, ..at }) }))));
        }
    }

    fn focused_title(&self, view: HubsView<'_>, focus: Option<FocusKey<u32>>) -> Option<Arc<PmsMovie>> {
        let (row, col) = self.page.focused_grid(focus)?;
        self.page.hub(view, row)?.items.get(col).filter(|m| !m.rk.is_empty()).cloned()
    }

    /// Turn the page to the focused title once focus has rested on it.
    fn follow<H: HomeLike>(&mut self, t: Tick, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        let focus = cx.focus.current.filter(|key| key.entry == self.page.entry);
        let elem = focus.map(|key| key.elem);
        if self.rest.0 != elem { self.rest = (elem, t.ms); }
        let rested = self.title.is_none() || t.ms.wrapping_sub(self.rest.1) >= REST_MS;
        if let Some(title) = self.focused_title(H::hubs(cx), focus).filter(|_| rested) {
            if self.title.as_ref().is_none_or(|held| !Arc::ptr_eq(held, &title)) {
                if same(self.text.as_ref(), Some(&title)) { self.text = Some(Arc::clone(&title)); }
                self.title = Some(title);
                fx.invalidate(Provenance::Input);
            }
        }
        let dt = t.dt();
        plx_machine::motion::report::decorative(|| {
            let current = same(self.text.as_ref(), self.title.as_ref());
            let to = f32::from(current && self.text.is_some());
            self.ink.step(to, K_TEXT, dt);
            self.ink.land(to, dt);
            if !current && (self.text.is_none() || self.ink.pos < 0.03) {
                self.ink.jump(0.0);
                self.text = self.title.clone();
            }
        });
        let title = self.title.clone();
        let key = title.as_ref().map(|m| (m.sid, m.rk.clone()));
        self.backdrop.update(hero(title.as_ref()), None, None, key.as_ref(), 0.0, dt, t.ms);
    }

    fn scrim(&self) -> Option<plx_ui::widgets::WashScrim> {
        let art = reveal(self.backdrop.tex.0, &self.backdrop.art)
            .max(reveal(self.backdrop.outgoing_tex.0, &self.backdrop.outgoing_art));
        (art > 0.01).then(|| home_shade(shelf_fade(ROW_LINE + CARD_DY, art), art))
    }

    /// How much of `row` is drawn (whole within a pixel of its line, where the scroll comes to rest): rows above it are gone before they reach the text.
    fn row_alpha(&self, row: usize) -> f32 {
        let gone = if self.leads_pair(row) { PAIR_GONE } else { ROW_GONE };
        (1.0 - (self.line_of(row) - 1.0 - self.page.grid.base_y(row)) / gone).clamp(0.0, 1.0)
    }

    fn row_shows(&self, row: usize) -> bool {
        self.row_alpha(row) > 0.0 && self.page.shelf_on_screen(row)
    }

    fn draw_rows<H: HomeLike>(&self, f: &DrawFrame<'_, '_, H>, view: HubsView<'_>, p: Painter) {
        let focus = f.focus.current;
        let heading = self.page.focused_heading(focus);
        for row in (0..self.page.rows.len()).filter(|row| self.row_shows(*row)) {
            let (Some(hub), Some(shelf)) = (self.page.hub(view, row), self.page.grid.shelves.get(row)) else { continue };
            let p = p.alpha(self.row_alpha(row));
            let y = heading_y(shelf.base_y(), shelf.heading_lift());
            if ui_cards::heading_visible(p, y) {
                match self.page.heading_widget(view, row) {
                    Some(linked) => linked.draw(p, MARGIN_X, y, f32::from(heading == Some(row)), &linked.measure(f.measure), f.measure),
                    None => { ui_cards::draw_heading(p, hub.title, hub.source, MARGIN_X, y, f32::INFINITY, f.measure); }
                }
            }
            if self.page.row_style(row).gap == NUMBERED.gap { draw_numbers(p, shelf, hub.items.len()); }
            if shelf.has_ghosts() {
                shelf.paint_ghosts(f, p, &self.page.ghost_source(shelf), self.page.section(row));
            }
            shelf.paint_resting(f, p, &self.page.cards_with(f.cx, view, row), self.page.section(row));
        }
        // last, so its glow lies over the rows beside it
        if let Some((row, _)) = self.page.focused_grid(focus) {
            if let (Some(shelf), Some(_)) = (self.page.grid.shelves.get(row), self.page.hub(view, row)) {
                shelf.paint_focused(f, p.alpha(self.row_alpha(row)), &self.page.cards_with(f.cx, view, row), self.page.section(row));
            }
        }
    }

    /// The pointer's targets: the rows that are drawn, and nothing of those gone above the line.
    fn record_stops<H: HomeLike>(&self, f: &mut DrawFrame<'_, '_, H>, view: HubsView<'_>) {
        if !f.records_stops() { return; }
        let focus = f.focus.current;
        let focused = self.page.focused_grid(focus).map(|(row, _)| row);
        for row in (0..self.page.rows.len()).filter(|row| self.row_shows(*row)) {
            let style = self.page.row_style(row);
            let top = self.page.grid.base_y(row) + CARD_DY;
            let takes = focused == Some(row) || (self.row_alpha(row) == 1.0 && top + style.h * POINTER_REACH <= SCR_H - 20.0);
            let cards = HomeCards {
                hover: if takes { Hover::Focus } else { Hover::OnlyIfFocused },
                ..self.page.cards_with(f.cx, view, row)
            };
            if let Some(shelf) = self.page.grid.shelves.get(row) {
                shelf.record_stops(f, f.painter, &cards, self.page.section(row));
            }
            if let (Some(heading), Some(rect)) =
                (self.page.heading_widget(view, row), self.page.heading_rect(view, row, f.measure, At::Drawn, focus)) {
                heading.stop(f, rect, FocusKey { entry: self.page.entry, elem: heading_elem(self.page.rows[row].group) });
            }
        }
    }

    /// The wheel moves the page a row at a time and leaves focus where it is.
    fn wheel(&mut self, dy: f32) {
        let at = self.page.grid.scroll_target;
        let mut rests = (0..self.page.rows.len()).map(|row| self.scroll_of(row));
        let to = if dy < 0.0 { rests.find(|y| *y > at + 1.0) } else { rests.rfind(|y| *y < at - 1.0) };
        self.page.free = true;
        if let Some(to) = to.filter(|_| dy != 0.0) { self.page.grid.scroll_target = to; }
    }
}

fn hero(title: Option<&Arc<PmsMovie>>) -> Option<HeroRef<'_>> {
    title.map(|item| HeroRef { item, source: "" })
}

/// A Top 10's numbers, under its tiles.
fn draw_numbers(p: Painter, shelf: &Shelf, count: usize) {
    use plx_ui::reflex::numbers;
    for number in 1..=count {
        let tile = card_x(&NUMBERED, number - 1, shelf.scroll());
        let x = tile + numbers::before_tile(number);
        if on_axis(x, numbers::W, SCR_W, 0.0) { numbers::draw(p, number, x, shelf.base_y() + CARD_DY + NUMBER_DY); }
    }
}

/// The title's logo (or name), its facts, and two lines of what it is about, standing on [`TEXT_FOOT`].
fn draw_text(m: &PmsMovie, p: Painter, measure: &dyn Measure) {
    let synopsis = Some(m.summary.trim()).filter(|s| !s.is_empty()).map(home_synopsis);
    // always two lines' room, so the facts stand still from one title to the next
    let summary_y = TEXT_FOOT - 2.0 * plx_ui::HERO_SYN_LEAD;
    let facts = Rect::new(MARGIN_X, summary_y - theme::space::SM - HOME_LABEL_H, HERO_COL_W, HOME_LABEL_H);
    let logo_h = hero_logo::band_h(LogoRung::Hero);
    HeroLogo::new(m.sid.raw(), hero_logo_source(m), hero_title(m), LogoRung::Hero)
        .draw(p, Rect::new(MARGIN_X, facts.y - theme::hero::HOME_TITLE_GAP - logo_h, HERO_COL_W, logo_h), measure);
    if let Some(HeroLine::Metadata { identity, date, length, genres, quality, range, rating }) = hero_line(m) {
        let episode = if m.kind == plx_data::pms::KIND_EPISODE && m.title.trim() != identity { m.title.trim() } else { "" };
        plx_ui::widgets::hero_metadata(p, facts, &[&identity, episode, &date, &length, &genres], quality.as_deref(), range, rating, measure);
    }
    if let Some(text) = synopsis {
        text.draw(p, Rect::new(MARGIN_X, summary_y, theme::hero::HOME_SYNOPSIS_W, 0.0));
    }
}

impl<H: HomeLike> Machine<H> for OwnHomeScreen {
    type Ev = ScreenEvent<H>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        if matches!(ev, ScreenEvent::Input(_)) { self.opening = false; }
        if self.stands() {
            match ev {
                ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Back, edge: Edge::Down, .. }, .. }) => {
                    match self.page.rest_row(cx.focus.current) {
                        Some(row) if row > 0 => self.seat_first(fx),
                        _ => fx.push(Fx::App(AppFx::Loop(LoopReq::BackAtRoot))),
                    }
                    fx.invalidate(Provenance::Input);
                    return Handled::Yes;
                }
                ScreenEvent::Input(InputEvent { kind: InputKind::Wheel { dy }, .. }) => {
                    if dy.is_finite() { self.wheel(*dy); }
                    fx.invalidate(Provenance::Input);
                    return Handled::Yes;
                }
                _ => {}
            }
        }
        self.hold();
        let ScreenEvent::Tick(tick) = ev else {
            let restoring = self.page.restore_reveal;
            let handled = self.pass(ev, cx, fx);
            self.hold();
            if let ScreenEvent::FocusMoved { to, .. } = ev {
                // upstream's restore put the page on ITS resting place for the row
                if restoring && !self.page.restore_reveal && self.stands() {
                    self.aim(Some(*to));
                    self.page.grid.scroll_y.jump(self.page.grid.scroll_target);
                    self.page.layout_grid();
                }
            }
            return handled;
        };
        // the tick aims the page itself unless it is `free`; ours is the aim
        self.aim(cx.focus.current);
        let free = std::mem::replace(&mut self.page.free, true);
        let handled = self.pass(ev, cx, fx);
        self.page.free = free;
        self.hold();
        // there is no disc, so nobody need read the Watchlist for one
        if self.stands() { self.page.disc.shown = None; }
        self.hold_first(cx, fx);
        self.follow(*tick, cx, fx);
        handled
    }
}

impl LogicalState for OwnHomeScreen {
    fn write(&self, c: &mut Canon) {
        let Self { page, backdrop: _, title: _, text: _, ink: _, rest: _, opening: _ } = self;
        page.write(c);
    }
    fn probe(&self, out: &mut String) { self.page.probe(out); }
}

impl<H: HomeLike> Focusable<H> for OwnHomeScreen {
    fn groups(&self, cx: &Cx<'_, H>, out: &mut Vec<GroupSpec>) {
        self.page.groups(cx, out);
        if self.stands() { out.retain(|group| group.id != HERO_GROUP); }
    }
    fn group_of(&self, key: &u32, cx: &Cx<'_, H>) -> Option<GroupId> {
        if self.stands() && is_hero(*key) { return None; }
        self.page.group_of(key, cx)
    }
    fn neighbour(&self, key: FocusKey<u32>, dir: Dir, cx: &Cx<'_, H>) -> Step<u32> { self.page.neighbour(key, dir, cx) }
    fn place(&self, key: &u32, cx: &Cx<'_, H>, at: At) -> Option<Placed> {
        if self.stands() && is_hero(*key) { return None; }
        Focusable::<H>::place(&self.page, key, cx, at)
    }
    fn reconcile(&self, want: FocusKey<u32>, cx: &Cx<'_, H>) -> FocusKey<u32> {
        match self.first_card().filter(|_| is_hero(want.elem)) {
            Some(elem) => FocusKey { entry: want.entry, elem },
            None => self.page.reconcile(want, cx),
        }
    }
    fn seat(&self, group: GroupId, from: Placed, cx: &Cx<'_, H>) -> FocusKey<u32> {
        let group = self.first_group().filter(|_| group == HERO_GROUP).unwrap_or(group);
        self.page.seat(group, from, cx)
    }
    fn a11y(&self, key: &u32, cx: &Cx<'_, H>) -> Option<A11y<'_>> {
        if self.stands() && is_hero(*key) { return None; }
        self.page.a11y(key, cx)
    }
    fn a11y_elems(&self, g: GroupId, cx: &Cx<'_, H>, out: &mut Vec<u32>) {
        if self.stands() && g == HERO_GROUP { return; }
        self.page.a11y_elems(g, cx, out);
    }
    fn a11y_find(&self, path: &A11yPath, cx: &Cx<'_, H>) -> Option<u32> {
        self.page.a11y_find(path, cx).filter(|elem| !(self.stands() && is_hero(*elem)))
    }
}

impl<H: HomeLike> Screen<H> for OwnHomeScreen {
    fn focused_card<'a>(&self, cx: &Cx<'a, H>, focus: Option<FocusKey<u32>>, at: Option<At>) -> Option<plx_ui::screen::FocusedCard<'a>> {
        self.page.focused_card(cx, focus, at)
    }
    fn focused_card_rect(&self, cx: &Cx<'_, H>, focus: Option<FocusKey<u32>>, at: At) -> Option<Rect> {
        self.page.focused_card_rect(cx, focus, at)
    }
    fn redraw_focused(&self, f: &mut DrawFrame<'_, '_, H>, focus: Option<FocusKey<u32>>) {
        Screen::<H>::redraw_focused(&self.page, f, focus);
    }
    fn glides(&self) -> bool { true }
    fn held_step_ms(&self) -> Option<u32> { Screen::<H>::held_step_ms(&self.page) }
    fn name(&self) -> &'static str { Screen::<H>::name(&self.page) }
    fn state(&self) -> &dyn LogicalState { self }
    fn crumb(&self, _: &Cx<'_, H>) -> Option<Cow<'_, str>> { None }
    fn prepare(&mut self, _: &mut Budget, _: &Cx<'_, H>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        if !self.stands() { return Screen::<H>::draw(&mut self.page, f); }
        plx_gfx::gfx::frame_clear(theme::CLEAR_RGB.0, theme::CLEAR_RGB.1, theme::CLEAR_RGB.2);
        let view = H::hubs(f.cx);
        let p = f.painter.alpha(f.page_alpha);
        let mut env = Env::inert();
        env.hero_a = 1.0;
        self.backdrop.draw(p, &env, None, self.scrim(), true);
        if let Some(text) = self.text.as_ref().filter(|_| self.ink.pos > 0.01) {
            draw_text(text, p.alpha(self.ink.pos), f.measure);
        }
        self.draw_rows(f, view, p);
        self.page.hold_hint.draw(p, f.measure);
        self.record_stops(f, view);
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn links(&self, out: &mut Vec<Link>) {
        let mut links = Vec::new();
        Screen::<H>::links(&self.page, &mut links);
        if self.stands() {
            // what led to the billboard leads to the bar, and what led from it leads from the bar
            let past = |group| if group == HERO_GROUP { STRIP } else { group };
            for link in &mut links { (link.from, link.to) = (past(link.from), past(link.to)); }
            links.retain(|link| link.from != link.to);
        }
        out.append(&mut links);
    }
    fn memory(&self) -> H::Memory { Screen::<H>::memory(&self.page) }
    fn memory_at(&self, focus: Option<FocusKey<u32>>) -> H::Memory { Screen::<H>::memory_at(&self.page, focus) }
    /// Upstream's page inside: what the application asks of Home it asks of that one.
    fn as_any(&self) -> Option<&dyn std::any::Any> { Some(&self.page) }
    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> { Some(&mut self.page) }
}

#[cfg(test)]
#[path = "reflex/tests.rs"]
mod tests;
