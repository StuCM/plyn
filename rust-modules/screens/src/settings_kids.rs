//! **Reflex: Settings > Kids**: the names the Kids page says hello to. The list is page 0; a name's own
//! page, to change or remove it, is its place in the list plus one. The names themselves live in
//! `plx_data::kids::names`; what this page tells a log, a probe or a recording is how many there are.
//!
//! A name is typed the way the Player HUD page's address is: the row holds the draft, the television's
//! keyboard edits it.
use super::*;
use plx_data::kids::names::{self, Refused};
use plx_machine::machine::{Edge, InputEvent, InputKind, InputOwner, TextEdit};
use plx_os::i18n::msg;
use plx_ui::follow_copy::FollowCopy;
use plx_ui::text_buffer::TextBuffer;

/// The Settings root's own section for it, there while this fork's layout is.
pub(super) fn section(signed_in: bool) -> FormSection<RootId, Action, SettingsPage> {
    FormSection::new(msg::reflex_names_section()).visible(signed_in && plx_appkit::own_layout::on())
        .item(RootId::Kids, RowKind::Nav(SettingsPage::Kids(0)), Action::Door,
            Row::new(msg::reflex_names_row()).value(count()).chevron(true))
}

fn count() -> String {
    match names::list().len() {
        0 => msg::reflex_names_none().to_owned(),
        n => msg::reflex_names_count(n as i64),
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum KidId { Name(u8), Add, Change, Remove }

impl FormId for KidId {
    fn key(&self) -> RowKey {
        RowKey(match self {
            KidId::Name(at) => 1 + u32::from(*at),
            KidId::Add => 50,
            KidId::Change => 51,
            KidId::Remove => 52,
        })
    }
    fn a11y(&self) -> Option<&'static str> {
        match self {
            KidId::Name(_) => None,
            KidId::Add => Some("add"),
            KidId::Change => Some("change"),
            KidId::Remove => Some("remove"),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum KidAction { Door, Type, Remove }

pub(super) struct KidsNamesPage {
    entry: EntryId,
    /// The name this page is about; `None` on the list.
    about: Option<usize>,
    title: String,
    form: FormTable<KidId, KidAction, SettingsPage>,
    draft: TextBuffer,
    refused: Option<Refused>,
    follow: FollowCopy,
    state: KidsState,
}

/// Counts and places, never a name.
struct KidsState {
    page: u8,
    sel: u32,
    names: usize,
    editing: bool,
    version: u32,
}

impl LogicalState for KidsState {
    fn write(&self, w: &mut Canon) {
        w.u8(self.page).u32(self.sel).u32(self.names as u32).bool(self.editing);
    }
    fn probe(&self, out: &mut String) {
        out.push_str(&format!("kids_names page={} sel={} names={} editing={}", self.page, self.sel, self.names, self.editing));
    }
}

impl KidsNamesPage {
    pub(super) fn new(entry: EntryId, page: u8) -> Self {
        let about = page.checked_sub(1).map(usize::from);
        let title = about.map_or_else(|| msg::reflex_names_row().to_owned(), |at| names::list().get(at).cloned().unwrap_or_default());
        let mut made = Self {
            entry, about, title,
            form: FormTable::page(super::super::registry::BAND),
            draft: TextBuffer::new(String::new(), 0),
            refused: None,
            follow: FollowCopy::new(""),
            state: KidsState { page, sel: 0, names: 0, editing: false, version: 0 },
        };
        made.rebuild();
        made.follow = FollowCopy::new(made.sentence());
        made
    }

    /// The row that is typed into.
    fn field(&self) -> KidId {
        if self.about.is_some() { KidId::Change } else { KidId::Add }
    }

    fn rows(&self, list: &[String]) -> Form<KidId, KidAction, SettingsPage> {
        let field = |label: &str, hint: &str| {
            let row = Row::new(label);
            if self.state.editing { row.detail(self.draft.with_insertion_marker("|")).server_detail() } else { row.detail(hint) }
        };
        if self.about.is_some() {
            let change = FormSection::new("").item(KidId::Change, RowKind::Button, KidAction::Type,
                field(msg::reflex_names_change(), msg::reflex_names_hint()));
            let remove = FormSection::new("").item(KidId::Remove, RowKind::Button, KidAction::Remove, Row::new(msg::reflex_names_remove()));
            return Form::new().section(change).section(remove);
        }
        let saved = list.iter().zip(0u8..).fold(FormSection::new("").visible(!list.is_empty()), |rows, (name, at)| {
            rows.item(KidId::Name(at), RowKind::Nav(SettingsPage::Kids(at + 1)), KidAction::Door,
                Row::new(name).server_label().chevron(true))
        });
        let add = FormSection::new("").item(KidId::Add, RowKind::Button, KidAction::Type,
            field(msg::reflex_names_add(), msg::reflex_names_hint())).disabled(list.len() >= names::MOST);
        Form::new().section(saved).section(add)
    }

    /// The rows again from the list as it is, the cursor on the row it was on.
    fn rebuild(&mut self) {
        let list = names::list();
        (self.state.names, self.state.version) = (list.len(), names::version());
        let keep = self.form.selected_id().cloned();
        let rows = self.rows(&list);
        self.form.set(rows, keep.as_ref());
        self.form.table.list_focused = true;
        self.landed();
    }

    /// The cursor is where the table says: note the row, and say its sentence.
    fn landed(&mut self) {
        self.state.sel = self.form.key_at(self.form.table.sel.max(0) as usize).map_or(0, |key| key.0);
        self.follow.follow(self.sentence());
    }

    fn sentence(&self) -> &'static str {
        match self.refused {
            Some(Refused::Taken) => return msg::reflex_names_taken(),
            Some(Refused::Full) => return msg::reflex_names_full(),
            Some(Refused::Empty) | None => {}
        }
        match self.form.selected_id() {
            Some(KidId::Name(_)) => msg::reflex_names_open(),
            Some(KidId::Add) if self.state.names >= names::MOST => msg::reflex_names_full(),
            _ => msg::reflex_names_about(),
        }
    }

    /// The page BACK leads to.
    fn parent(&self) -> &'static str {
        if self.about.is_some() { msg::reflex_names_row() } else { msg::settings_title() }
    }

    fn view(&self) -> TableScreen<'_> {
        TableScreen::new(
            Header::new(RouteLayout::screen(), Some(self.parent()), &self.title, msg::reflex_names_about()).with_follow(&self.follow),
            &self.form.table, GroupId(0), self.entry,
        ).keyed(&self.form)
    }

    fn keyboard(&mut self, up: bool, fx: &mut Effects<'_, InnerHost>) {
        fx.push(Fx::Deliver(MachineId::Instance(InstanceId(0)), Delivery::Keyboard { up }));
        self.editing(up, fx);
    }

    fn editing(&mut self, on: bool, fx: &mut Effects<'_, InnerHost>) {
        self.state.editing = on;
        names::typing(on);
        self.rebuild();
        fx.invalidate(Provenance::Input);
    }

    fn leave_field(&mut self, fx: &mut Effects<'_, InnerHost>) {
        if self.state.editing { self.keyboard(false, fx); }
    }

    fn edit(&mut self, edit: &TextEdit, fx: &mut Effects<'_, InnerHost>) {
        match edit {
            TextEdit::Commit(text) => self.draft.commit(&names::recordable(text)),
            other => self.draft.edit(other),
        }
        if let Some((end, _)) = self.draft.text().char_indices().nth(names::LONGEST) {
            self.draft = TextBuffer::new(self.draft.text()[..end].to_owned(), self.draft.caret());
        }
        self.refused = None;
        self.rebuild();
        fx.invalidate(Provenance::Input);
    }

    /// OK on the keyboard. A name taken from its own page leads back to the list.
    fn submit(&mut self, fx: &mut Effects<'_, InnerHost>) {
        let said = match self.about {
            Some(at) => names::change(at, self.draft.text()),
            None => names::add(self.draft.text()),
        };
        self.refused = said.err();
        self.leave_field(fx);
        if self.about.is_some() && said.is_ok() { self.back_to_list(fx); }
    }

    fn back_to_list(&self, fx: &mut Effects<'_, InnerHost>) {
        fx.push(Fx::Nav(NavOp::PopToArg(SettingsPage::Kids(0))));
    }

    /// Input while the field has the keyboard: every key is the field's.
    fn typing(&mut self, kind: &InputKind<u32>, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match kind {
            // the television took its keyboard down by itself
            InputKind::SystemKeyboard(up) => {
                if !*up && self.state.editing { self.editing(false, fx); }
            }
            InputKind::Text(edit) if self.state.editing || matches!(cx.owner, InputOwner::System(_)) => self.edit(edit, fx),
            InputKind::Key { edge: Edge::Up, .. } if self.state.editing => {}
            InputKind::Key { key, sym, .. } if self.state.editing => match (*key, *sym) {
                (Key::Left, _) => self.edit(&TextEdit::Left, fx),
                (Key::Right, _) => self.edit(&TextEdit::Right, fx),
                (_, plx_ui::consts::SDLK_BACKSPACE) => self.edit(&TextEdit::Backspace, fx),
                (_, plx_ui::consts::SDLK_CLEAR) => self.edit(&TextEdit::Clear, fx),
                (Key::Back, _) => self.leave_field(fx),
                (Key::Ok, _) => self.submit(fx),
                _ => {}
            },
            _ => return Handled::No,
        }
        Handled::Yes
    }

    fn activate(&mut self, key: u32, fx: &mut Effects<'_, InnerHost>) {
        match form_activate(&self.form, key, fx) {
            Some(KidAction::Type) if !self.state.editing => {
                let text = self.about.and_then(|at| names::list().get(at).cloned()).unwrap_or_default();
                let end = text.len();
                self.draft = TextBuffer::new(text, end);
                self.refused = None;
                self.keyboard(true, fx);
            }
            Some(KidAction::Remove) => {
                if let Some(at) = self.about { names::remove(at); }
                self.back_to_list(fx);
            }
            _ => {}
        }
    }
}

impl Machine<InnerHost> for KidsNamesPage {
    type Ev = ScreenEvent<InnerHost>;
    fn step(&mut self, ev: &Self::Ev, cx: &Cx<'_, InnerHost>, fx: &mut Effects<'_, InnerHost>) -> Handled {
        match ev {
            ScreenEvent::Mount => {
                fx.push(Fx::Deliver(
                    MachineId::Instance(InstanceId(0)),
                    Delivery::Screen(ScreenEvent::Enter(Enter::Fresh {
                        focus: FocusTarget::Elem(FocusKey { entry: self.entry, elem: self.state.sel }),
                    })),
                ));
                Handled::Yes
            }
            ScreenEvent::Tick(t) => {
                if self.state.version != names::version() {
                    self.rebuild();
                    fx.invalidate(Provenance::Input);
                }
                self.form.table.update(t.dt(), RouteLayout::screen().sectioned_table().h);
                self.follow.update(t.dt());
                Handled::Yes
            }
            ScreenEvent::Input(InputEvent { kind, .. }) if self.state.editing || matches!(kind, InputKind::SystemKeyboard(_)) =>
                self.typing(kind, cx, fx),
            ScreenEvent::WillLeave(_) | ScreenEvent::Unmount | ScreenEvent::Cover | ScreenEvent::Suspend => {
                self.leave_field(fx);
                Handled::No
            }
            ScreenEvent::FocusMoved { to, .. } => {
                form_focus(&mut self.form, to.elem);
                if to.elem != self.field().key().0 { self.refused = None; }
                self.landed();
                Handled::Yes
            }
            ScreenEvent::Activate(key) => {
                self.activate(*key, fx);
                Handled::Yes
            }
            ScreenEvent::Input(InputEvent { kind: InputKind::Key { key: Key::Right, at_edge: true, .. }, .. }) => {
                if let Some(key) = cx.focus.current.and_then(|k| form_right_target(&self.form, k.elem)) { self.activate(key, fx); }
                Handled::Yes
            }
            _ => Handled::No,
        }
    }
}

impl Focusable<InnerHost> for KidsNamesPage {
    fn groups(&self, cx: &Cx<'_, InnerHost>, out: &mut Vec<GroupSpec>) { Focusable::<InnerHost>::groups(&self.view(), cx, out) }
    fn group_of(&self, key: &u32, cx: &Cx<'_, InnerHost>) -> Option<GroupId> { Focusable::<InnerHost>::group_of(&self.view(), key, cx) }
    fn neighbour(&self, key: FocusKey<u32>, dir: Dir, cx: &Cx<'_, InnerHost>) -> Step<u32> { Focusable::<InnerHost>::neighbour(&self.view(), key, dir, cx) }
    fn place(&self, key: &u32, cx: &Cx<'_, InnerHost>, at: At) -> Option<Placed> { Focusable::<InnerHost>::place(&self.view(), key, cx, at) }
    fn reconcile(&self, want: FocusKey<u32>, cx: &Cx<'_, InnerHost>) -> FocusKey<u32> { Focusable::<InnerHost>::reconcile(&self.view(), want, cx) }
    fn seat(&self, g: GroupId, from: Placed, cx: &Cx<'_, InnerHost>) -> FocusKey<u32> { Focusable::<InnerHost>::seat(&self.view(), g, from, cx) }
    /// The read-back a test asks for by id is a file: a row that is a name answers its place, not its label.
    fn a11y(&self, key: &u32, cx: &Cx<'_, InnerHost>) -> Option<A11y<'_>> {
        let row = Focusable::<InnerHost>::a11y(&self.view(), key, cx).map(A11y::into_owned)?;
        let named = self.form.index_of_key(RowKey(*key)).and_then(|at| self.form.id_at(at)).is_some_and(|id| matches!(id, KidId::Name(_)));
        Some(if named { A11y::new(row.path, row.role) } else { row })
    }
    fn a11y_elems(&self, g: GroupId, cx: &Cx<'_, InnerHost>, out: &mut Vec<u32>) { Focusable::<InnerHost>::a11y_elems(&self.view(), g, cx, out) }
    fn a11y_find(&self, path: &A11yPath, cx: &Cx<'_, InnerHost>) -> Option<u32> { Focusable::<InnerHost>::a11y_find(&self.view(), path, cx) }
}

impl Screen<InnerHost> for KidsNamesPage {
    fn name(&self) -> &'static str { if self.about.is_some() { "kids-name" } else { "kids-names" } }
    fn state(&self) -> &dyn LogicalState { &self.state }
    fn crumb(&self, _cx: &Cx<'_, InnerHost>) -> Option<Cow<'_, str>> { Some(Cow::Borrowed(self.parent())) }
    fn prepare(&mut self, _b: &mut Budget, _cx: &Cx<'_, InnerHost>) {}
    fn draw(&mut self, f: &mut DrawFrame<'_, '_, InnerHost>) {
        plx_ui::screen::Part::<InnerHost>::draw(&mut self.view(), f, Rect::FULL);
    }
    fn render(&self) -> RenderStrategy { RenderStrategy::Page }
    fn focus_source(&self) -> FocusSource { FocusSource::Engine }
    fn hit_source(&self) -> HitSource { HitSource::Engine }
}

#[cfg(test)]
#[path = "settings_kids_tests.rs"]
mod tests;
