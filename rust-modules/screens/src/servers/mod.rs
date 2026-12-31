//! **The Servers page** (Reflex): the way to every library the account reaches, by server, those that
//! are nobody's favourite and the types the bar hides included. Two lists on one page: the servers, then
//! the opened server's libraries; a library opens in upstream's own grid (`app::bridge::reflex::over_servers`).
//! Drawn from the directory the store already holds: the page asks a server for nothing.
use plx_data::browse::SourceState;
use plx_data::stores::browse::{BrowseCmd, DirectoryView, LibraryWork, SectionAddress};
use plx_data::stores::{StoreCmd, StoreId};
use plx_machine::machine::{
    Canon, Cx, Delivery, Edge, Effects, EntryId, FocusKey, FocusTarget, Fx, GroupId, Handled, InputEvent,
    InputKind, Key, LogicalState, Machine,
};
use plx_machine::present::Provenance;
use plx_os::i18n::msg;
use plx_plex::plex::ServerId;
use plx_ui::containers::tabs::STRIP;
use plx_ui::form::{Activation, Form, FormSection, FormTable, RowKey, RowKind};
use plx_ui::reflex::OwnTab;
use plx_ui::route_screen::RouteLayout;
use plx_ui::screen::{
    Dir, DrawFrame, Enter, FocusSource, HitSource, Link, Part, RenderStrategy, Screen, ScreenEvent,
};
use plx_ui::table::Row;
use plx_ui::table_screen::{Header, TableScreen};
use plx_ui::{theme, Rect};

use crate::registry::reflex::Listing;
use crate::registry::{AppFx, AppLike, HomeReq, HomeTab, LibraryLike, LibraryReq, BAND};

/// A row, by what it names: a directory that grows moves no selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Server(ServerId),
    Library(ServerId, i64),
}

const TABLE_GROUP: GroupId = GroupId(0);
/// Clear of the bar, which this page wears and the Settings pages this layout is made for do not.
const BELOW_BAR: f32 = theme::space::XL;
const LIBRARY_KEYS: u32 = 0x1_0000;
const PER_SERVER: u32 = 0x1000;

fn library_key(sid: ServerId, nth: usize) -> RowKey {
    RowKey(LIBRARY_KEYS + u32::from(sid.raw()) * PER_SERVER + nth as u32)
}

/// The server whose libraries were open when focus was on `elem`: what a page mounted again knows.
fn server_of(elem: u32) -> Option<ServerId> {
    let at = elem.checked_sub(LIBRARY_KEYS).filter(|_| elem < BAND)?;
    u16::try_from(at / PER_SERVER).ok().map(ServerId::from_raw)
}

pub struct ServersScreen {
    entry: EntryId,
    form: FormTable<Item, (), Item>,
    /// The server whose libraries are listed; `None` is the list of servers.
    open: Option<ServerId>,
    /// That server's name, as the title of its list.
    title: String,
    stamp: Option<(Option<u32>, u32, u32)>,
}

impl ServersScreen {
    pub const WORD: &'static str = OwnTab::Servers.word();
    pub const SHAPE: &'static str = "ServersScreen{entry:u32,open:Option<u32>,sel:u32}";

    pub fn new(entry: EntryId, returned_to: Option<u32>) -> Self {
        Self { entry, form: FormTable::page(BAND), open: returned_to.and_then(server_of), title: String::new(), stamp: None }
    }

    /// The server whose libraries are on screen.
    pub fn open(&self) -> Option<ServerId> { self.open }

    fn selected(&self) -> u32 {
        usize::try_from(self.form.table.sel).ok().and_then(|at| self.form.key_at(at)).map_or(0, |key| key.0)
    }

    fn layout() -> RouteLayout {
        let mut layout = RouteLayout::screen();
        for column in [&mut layout.narrative, &mut layout.content] {
            column.y += BELOW_BAR;
            column.h -= BELOW_BAR;
        }
        layout
    }

    fn list(&mut self, directory: DirectoryView<'_>, keep: Option<Item>) {
        self.stamp = Some((directory.epoch(), directory.source_list_gen(), directory.sections_gen()));
        let mut rows = FormSection::new("");
        let mut empty = msg::browse_library_empty();
        match self.open {
            None => {
                self.title = msg::reflex_tab_servers().into();
                if directory.sources().is_empty() { empty = msg::browse_library_loading(); }
                for (sid, server) in directory.sources() {
                    let mut row = Row::new(name(&server.name, &server.handle)).server_label().chevron(true);
                    if let Some(word) = trouble(server.state) { row = row.value(word).dim(true); }
                    let at = Item::Server(*sid);
                    rows = rows.item_keyed(at, RowKey(u32::from(sid.raw())), RowKind::Nav(at), (), row);
                }
            }
            Some(open) => {
                self.title = directory.sources().iter().find(|(sid, _)| *sid == open)
                    .map(|(_, server)| name(&server.name, &server.handle)).unwrap_or_default();
                let held = directory.sections().iter().filter(|library| library.sid == Some(open));
                for (nth, library) in held.enumerate() {
                    let at = Item::Library(open, library.key);
                    let row = Row::new(library.row.title.clone()).server_label()
                        .value(library.row.count_line.clone()).chevron(true);
                    rows = rows.item_keyed(at, library_key(open, nth), RowKind::Nav(at), (), row);
                }
            }
        }
        self.form.table.set_empty_text(Some(empty));
        self.form.set(Form::new().section(rows), keep.as_ref());
    }

    fn view<H: AppLike>(&self) -> TableScreen<'_> {
        let crumb = self.open.map(|_| msg::reflex_tab_servers());
        TableScreen::new(Header::new(Self::layout(), crumb, &self.title, ""), &self.form.table, TABLE_GROUP, self.entry)
            .keyed(&self.form)
            // LEFT is not BACK on a page that stands on the bar
            .uncommitted(true)
    }

    /// Show another list, with focus on `on`, or on its first row.
    fn turn<H: LibraryLike>(&mut self, open: Option<ServerId>, on: Option<Item>, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        self.open = open;
        self.list(H::directory(cx), on);
        let focus = FocusTarget::Elem(FocusKey { entry: self.entry, elem: self.selected() });
        if self.form.table.n_rows() > 0 {
            fx.push(Fx::Deliver(fx.from(), Delivery::Screen(ScreenEvent::Enter(Enter::Fresh { focus }))));
        }
        fx.invalidate(Provenance::Input);
    }

    /// Point the store at the library and ask for its grid over this page. One that is not a favourite is
    /// a visit, as upstream's Library menu makes it; a favourite leaves its tab's remembered library alone.
    fn open_library<H: LibraryLike>(sid: ServerId, key: i64, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) {
        let directory = H::directory(cx);
        let library = directory.sections().iter().find(|library| library.sid == Some(sid) && library.key == key);
        let (Some(library), Some(epoch), Ok(section)) = (library, directory.epoch(), u32::try_from(key)) else { return };
        fx.push(Fx::App(AppFx::Store(StoreId::Browse, StoreCmd::Browse(BrowseCmd::Addressed {
            target: SectionAddress { epoch, sid, section: key },
            work: LibraryWork::Commit { select: true, choice: !library.row.pinned, query: None },
        }))));
        fx.push(Fx::App(AppFx::Library(LibraryReq::OpenListing { listing: Listing::All, section })));
        fx.invalidate(Provenance::Input);
    }

    fn route<H: AppLike>(out: HomeReq, fx: &mut Effects<'_, H>) -> Handled {
        fx.push(Fx::App(AppFx::Home(out)));
        fx.invalidate(Provenance::Input);
        Handled::Yes
    }

    fn back<H: LibraryLike>(&mut self, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        match self.open {
            Some(sid) => { self.turn(None, Some(Item::Server(sid)), cx, fx); Handled::Yes }
            None => Self::route(HomeReq::Tab(HomeTab::Home), fx),
        }
    }

    fn activate<H: LibraryLike>(&mut self, elem: u32, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        if let Some(row) = self.form.index_of_key(RowKey(elem)) {
            match self.form.activate(row) {
                Some(Activation::Push(Item::Server(sid))) => self.turn(Some(sid), None, cx, fx),
                Some(Activation::Push(Item::Library(sid, key))) => Self::open_library(sid, key, cx, fx),
                _ => {}
            }
            return Handled::Yes;
        }
        if let Some(req) = crate::registry::room_press(elem) {
            fx.push(Fx::App(AppFx::Loop(req)));
            return Handled::Yes;
        }
        match HomeTab::from_strip_key(elem) {
            Some(HomeTab::Reflex(OwnTab::Servers)) => {
                if self.open.is_some() { return self.back(cx, fx); }
                Handled::Yes
            }
            Some(tab) => Self::route(HomeReq::Tab(tab), fx),
            None if elem == plx_ui::widgets::TAB_KEY_CHIP => Self::route(HomeReq::Account, fx),
            None => Handled::No,
        }
    }
}

fn name(name: &str, handle: &str) -> String {
    if name.is_empty() { handle.into() } else { name.into() }
}

fn trouble(state: SourceState) -> Option<&'static str> {
    match state {
        SourceState::NotProbed | SourceState::Reachable => None,
        SourceState::Unauthorized => Some(msg::widgets_source_unauthorized()),
        SourceState::Unreachable => Some(msg::widgets_source_unreachable()),
        SourceState::InsecureOnly => Some(msg::widgets_source_insecure()),
    }
}

impl LogicalState for ServersScreen {
    fn write(&self, c: &mut Canon) {
        c.u32(self.entry.0);
        c.option(self.open, |c, sid| { c.u32(sid.raw().into()); });
        c.u32(self.selected());
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("{} open={:?} sel={}", Self::WORD, self.open.map(|sid| sid.raw()), self.selected()));
    }
}

impl<H: LibraryLike> Machine<H> for ServersScreen {
    type Ev = ScreenEvent<H>;

    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        let directory = H::directory(cx);
        if self.stamp != Some((directory.epoch(), directory.source_list_gen(), directory.sections_gen())) {
            self.list(directory, self.form.selected_id().copied());
            fx.invalidate(Provenance::Landing(fx.from()));
        }
        match ev {
            ScreenEvent::Enter(_) => {
                fx.invalidate(Provenance::Nav);
                Handled::Yes
            }
            ScreenEvent::Tick(tick) => {
                self.form.table.update(tick.dt(), Self::layout().sectioned_table().h);
                Handled::Yes
            }
            ScreenEvent::FocusMoved { to, .. } => {
                let row = self.form.index_of_key(RowKey(to.elem));
                self.form.note_engine_key(row.map(|_| RowKey(to.elem)));
                self.form.table.list_focused = row.is_some();
                if let Some(row) = row { self.form.table.sel = row as i32; }
                Handled::Yes
            }
            ScreenEvent::Activate(elem) => self.activate(*elem, cx, fx),
            // The strip is a `Control` group: the remote's OK on a pill arrives as a committed press.
            ScreenEvent::PressCommit(_) => match cx.focus.current.filter(|key| key.entry == self.entry) {
                Some(key) => self.activate(key.elem, cx, fx),
                None => Handled::No,
            },
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Right, at_edge: true, .. }, .. }) => {
                match cx.focus.current.map(|key| key.elem).filter(|elem| self.form.index_of_key(RowKey(*elem)).is_some()) {
                    Some(elem) => self.activate(elem, cx, fx),
                    None => Handled::No,
                }
            }
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Back, edge: Edge::Down, .. }, .. }) => self.back(cx, fx),
            _ => Handled::No,
        }
    }
}

plx_ui::focusable_via_view!(ServersScreen, H: [AppLike], view);

impl<H: LibraryLike> Screen<H> for ServersScreen {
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
    fn links(&self, out: &mut Vec<Link>) {
        out.push(Link { from: STRIP, dir: Dir::Down, to: TABLE_GROUP });
        out.push(Link { from: TABLE_GROUP, dir: Dir::Up, to: STRIP });
    }
    fn prepare(&mut self, _: &mut plx_ui::frame::Budget, _: &Cx<'_, H>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, H>) {
        plx_gfx::gfx::frame_clear(theme::CLEAR_RGB.0, theme::CLEAR_RGB.1, theme::CLEAR_RGB.2);
        let whole = f.painter;
        f.painter = whole.alpha(f.page_alpha);
        Part::<H>::draw(&mut self.view::<H>(), f, Rect::FULL);
        f.painter = whole;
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
