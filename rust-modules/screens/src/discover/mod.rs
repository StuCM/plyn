//! **The Discover page** (Reflex): a peer of Home on the strip.
//! Temporary: until its layout is built it is a plain read-out of the lists Plex sends (`plx_data::plex_lists`).
use plx_data::plex_lists::{report, Report};
use plx_machine::machine::{
    Canon, Cx, Edge, Effects, EntryId, Fx, GroupId, Handled, InputEvent, InputKind, Key, LogicalState,
    Machine,
};
use plx_machine::present::Provenance;
use plx_os::i18n::msg;
use plx_plex::plex::reflex::{Sort, Trouble};
use plx_ui::containers::tabs::STRIP;
use plx_ui::form::{Form, FormSection, FormTable, RowKey, RowKind};
use plx_ui::reflex::OwnTab;
use plx_ui::screen::{Dir, DrawFrame, FocusSource, HitSource, Link, Part, RenderStrategy, Screen, ScreenEvent};
use plx_ui::table::Row;
use plx_ui::table_screen::{Header, TableScreen};
use plx_ui::{theme, Rect};

use crate::registry::reflex::under_bar;
use crate::registry::{AppFx, AppLike, HomeReq, HomeTab, BAND};

const TABLE_GROUP: GroupId = GroupId(0);

pub struct DiscoverScreen {
    entry: EntryId,
    /// One row a list, by its place in the report.
    form: FormTable<usize, (), ()>,
    about: String,
    /// What stands in for no rows.
    empty: &'static str,
    shown: Option<std::rc::Rc<Report>>,
}

impl DiscoverScreen {
    /// The heartbeat word, byte-identical to the route word.
    pub const WORD: &'static str = OwnTab::Discover.word();
    pub const SHAPE: &'static str = "DiscoverScreen{entry:u32,sel:u32}";

    pub fn new(entry: EntryId) -> Self {
        Self { entry, form: FormTable::page(BAND), about: String::new(), empty: "", shown: None }
    }

    fn list(&mut self, told: std::rc::Rc<Report>) {
        let mut about = vec![msg::reflex_discover_about().to_owned()];
        // with no rows the reason stands in their place
        if !told.lists.is_empty() { about.extend(told.trouble.iter().map(|why| format!("{}.", reason(*why)))); }
        if told.silent > 0 && !told.lists.is_empty() { about.push(format!("{}.", msg::reflex_discover_silent(told.silent as i64))); }
        self.about = about.join("\n\n");
        let mut rows = FormSection::new("");
        for (nth, list) in told.lists.iter().enumerate() {
            let kind = match list.sort {
                Sort::Films => msg::reflex_discover_films(),
                Sort::Shows => msg::reflex_discover_shows(),
                Sort::Both => msg::reflex_discover_both(),
                Sort::Other => msg::reflex_discover_other(),
            };
            let mut row = Row::new(list.title.clone()).server_label();
            row = match list.trouble {
                Some(why) => row.detail(reason(why)).dim(true),
                None => row.detail(msg::reflex_discover_came(list.came as i64, kind)),
            };
            if list.looked_up > 0 { row = row.value(msg::reflex_discover_held(list.held as i64, list.looked_up as i64)); }
            rows = rows.item_keyed(nth, RowKey(nth as u32), RowKind::Button, (), row);
        }
        self.empty = match (told.waiting, told.trouble.first()) {
            (true, _) => msg::reflex_discover_reading(),
            (_, Some(why)) => reason(*why),
            _ => msg::reflex_discover_none(),
        };
        self.form.table.set_empty_text(Some(self.empty));
        let keep = self.form.selected_id().copied();
        self.form.set(Form::new().section(rows), keep.as_ref());
        self.shown = Some(told);
    }

    fn view<H: AppLike>(&self) -> TableScreen<'_> {
        TableScreen::new(Header::new(under_bar(), None, msg::reflex_tab_discover(), &self.about), &self.form.table, TABLE_GROUP, self.entry)
            .keyed(&self.form)
            // LEFT is not BACK on a page that stands on the bar
            .uncommitted(true)
    }

    fn route<H: AppLike>(out: HomeReq, fx: &mut Effects<'_, H>) {
        fx.push(Fx::App(AppFx::Home(out)));
        fx.invalidate(Provenance::Input);
    }

    /// A press on the shared bar: the other tabs and the chip are requests; the Discover pill is the
    /// page the reader is already on.
    fn activate<H: AppLike>(elem: u32, fx: &mut Effects<'_, H>) -> Handled {
        if elem < BAND { return Handled::Yes; } // a list opens nothing yet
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

fn reason(why: Trouble) -> &'static str {
    match why {
        Trouble::SignedOut => msg::reflex_discover_signed_out(),
        Trouble::Refused => msg::reflex_discover_refused(),
        Trouble::Unreachable => msg::reflex_discover_unreachable(),
        Trouble::Unreadable => msg::reflex_discover_unreadable(),
    }
}

impl LogicalState for DiscoverScreen {
    fn write(&self, c: &mut Canon) {
        c.u32(self.entry.0);
        c.u32(self.form.table.sel.max(0) as u32);
    }
    fn probe(&self, out: &mut String) {
        out.push_str(Self::WORD);
    }
}

impl<H: AppLike> Machine<H> for DiscoverScreen {
    type Ev = ScreenEvent<H>;

    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, H>, fx: &mut Effects<'_, H>) -> Handled {
        let told = report();
        if self.shown.as_ref().is_none_or(|shown| !std::rc::Rc::ptr_eq(shown, &told)) {
            self.list(told);
            fx.invalidate(Provenance::Landing(fx.from()));
        }
        match ev {
            ScreenEvent::Enter(_) => {
                fx.invalidate(Provenance::Nav);
                Handled::Yes
            }
            ScreenEvent::Tick(tick) => {
                self.form.table.update(tick.dt(), under_bar().sectioned_table().h);
                Handled::Yes
            }
            ScreenEvent::FocusMoved { to, .. } => {
                let row = self.form.index_of_key(RowKey(to.elem));
                self.form.note_engine_key(row.map(|_| RowKey(to.elem)));
                self.form.table.list_focused = row.is_some();
                if let Some(row) = row { self.form.table.sel = row as i32; }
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

plx_ui::focusable_via_view!(DiscoverScreen, H: [AppLike], view);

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
