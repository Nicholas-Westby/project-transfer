//! The groups in the Organize sheet, and what moves them and their rows.

use super::draft::TAKEN;
use super::{Item, List, card};
use crate::chain::number;
use crate::model::groups::{CommandOrder, MAX_NAME, NAME, Row};
use crate::model::outline::{self, known_by_way};
use crate::ui::command_fields::named;
use crate::ui::proposal::pressed;
use crate::ui::{between, focus, links, marks, menu, rows, said, tips::Tips as _, widgets};
use egui::style::ScrollAnimation;
use egui::{TextEdit, TextStyle, Ui};

enum Change {
    /// A row's new group, and the row to go on with where it was.
    Assign(Row, usize, Row),
    Swap(usize, Row, Row),
    /// The group there takes this place among the ones beside it.
    Shift(usize, usize),
    /// The group there goes into another, or into none.
    Put(usize, Option<usize>),
    Remove(usize),
}

/// Where the keyboard goes in the next pass, as what it was on went
/// elsewhere with its row or group, or away. Left in its place it would be
/// on another row's button, and Enter again would undo the move.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Next {
    /// The button that moves the row on, up or not.
    Row(Row, bool),
    /// The button that gives the row another group.
    Menu(Row),
    /// The button that moves the group there on, up or not.
    Group(usize, bool),
    /// The button that puts the group there into another.
    Into(usize),
    /// The button that removes the group there.
    Remove(usize),
    /// The name for a new group.
    New,
    /// The choice of how all is sorted, which the sheet begins with.
    Sort,
}

/// What draws the groups in one pass.
struct Editor<'a> {
    list: &'a List<'a>,
    order: &'a mut CommandOrder,
    /// What each place a row can go to is called, Ungrouped last.
    names: Vec<String>,
    /// The same as they are told apart by.
    ways: Vec<String>,
    /// The place of a group that is new in this pass.
    added: Option<usize>,
    to: Option<Next>,
    change: Option<Change>,
}

/// The groups and what is in them, with what moves each. `added` is the
/// place of a group that is new in this pass, `next` what the keyboard
/// goes to in it and then in the one after.
pub(super) fn edit(
    ui: &mut Ui,
    list: &List<'_>,
    order: &mut CommandOrder,
    added: Option<usize>,
    next: &mut Option<Next>,
) {
    let groups = 0..order.groups.len();
    let names = groups.map(|i| outline::full_name(&order.groups, i));
    let names: Vec<String> = names.chain(["Ungrouped".into()]).collect();
    let mut editor = Editor {
        list,
        ways: names.iter().map(|name| known_by_way(name)).collect(),
        names,
        order,
        added,
        to: next.take(),
        change: None,
    };
    let outermost = outline::children(&editor.order.groups, None);
    for (n, at) in outermost.into_iter().enumerate() {
        editor.group(ui, at, &number("", n));
    }
    widgets::section(ui, "Ungrouped");
    editor.rows(ui, editor.order.groups.len());
    let change = editor.change;
    // A pointer leaves the keyboard where it is, except to what it moves.
    let by_key = !ui.input(|i| i.pointer.any_click());
    *next = change.and_then(|change| made(order, change, by_key));
    if next.is_some() {
        ui.ctx().request_repaint();
    }
}

/// Makes the change, and says where the keyboard goes after it.
fn made(order: &mut CommandOrder, change: Change, by_key: bool) -> Option<Next> {
    match change {
        Change::Assign(row, to, on) => {
            order.move_to(row, to);
            by_key.then_some(Next::Menu(on))
        }
        Change::Swap(group, a, b) => {
            let rows = order.list(group);
            let at = |key| rows.iter().position(|r| *r == key).unwrap();
            let (from, to) = (at(a), at(b));
            rows.swap(from, to);
            Some(Next::Row(a, to < from))
        }
        Change::Shift(at, place) => {
            let to = outline::reorder(&mut order.groups, at, place);
            Some(Next::Group(to, to < at))
        }
        Change::Put(at, to) => outline::put(&mut order.groups, at, to).map(Next::Into),
        Change::Remove(at) => {
            order.remove(at);
            let last = order.groups.len().checked_sub(1);
            by_key.then(|| last.map_or(Next::New, |last| Next::Remove(at.min(last))))
        }
    }
}

impl Editor<'_> {
    /// The group at `at`, numbered `numbered`, with the ones in it.
    fn group(&mut self, ui: &mut Ui, at: usize, numbered: &str) {
        let g = &self.order.groups[at];
        let (color, inner) = (g.color, g.depth > 0);
        let place = card(ui, color, inner, |ui| {
            self.controls(ui, at, &format!("group {numbered}"));
            self.rows(ui, at);
            let inside = outline::children(&self.order.groups, Some(at));
            for (n, inner) in inside.into_iter().enumerate() {
                ui.add_space(6.0);
                self.group(ui, inner, &number(numbered, n));
            }
        });
        if self.added == Some(at) {
            ui.scroll_to_rect_animation(place, None, ScrollAnimation::none());
        }
    }

    /// The name of the group at `at`, which `tag` tells apart, and what
    /// moves and removes it.
    fn controls(&mut self, ui: &mut Ui, at: usize, tag: &str) {
        let up = outline::parent(&self.order.groups, at);
        let beside = outline::children(&self.order.groups, up);
        let place = beside.iter().position(|i| *i == at).unwrap_or_default();
        let flaw = self.flaw(at);
        let row = ui.horizontal_wrapped(|ui| {
            // With room for what comes after it on the same line.
            let wide = (ui.available_width() - 268.0).clamp(140.0, 300.0);
            let name = &mut self.order.groups[at].name;
            let edit = TextEdit::singleline(name).desired_width(wide);
            let r = widgets::field(ui, edit);
            named(&r, &format!("Name of {tag}"), name);
            let field = r.clone();
            if self.added == Some(at) {
                r.request_focus();
            }
            let went = match self.to {
                Some(Next::Group(i, up)) if i == at => Some(up),
                _ => None,
            };
            if let Some(to) = moves(ui, tag, (place, beside.len()), went) {
                self.change = Some(Change::Shift(at, to));
            }
            self.move_menu(ui, at, up, tag);
            links::room(ui);
            let r = widgets::quiet(ui, "Remove", None);
            let r = said::named(r, &format!("Remove {tag}"));
            if self.to == Some(Next::Remove(at)) {
                r.request_focus();
            }
            if pressed(&r) {
                self.change = Some(Change::Remove(at));
            }
            field
        });
        if let Some(why) = flaw {
            let error = widgets::error_text(ui, why);
            said::error_of(ui, &row.inner, &error);
        }
    }

    /// What is wrong with the name of the group at `at`, if anything
    /// (`CommandOrder::valid`).
    fn flaw(&self, at: usize) -> Option<&'static str> {
        let name = self.order.groups[at].name.trim();
        if name.is_empty() || name.chars().count() > MAX_NAME {
            return Some(NAME);
        }
        let mut others = self.ways.iter().enumerate();
        let taken = others.any(|(n, way)| n != at && *way == self.ways[at]);
        taken.then_some(TAKEN)
    }

    /// The button that puts the group at `at`, which is in `up`, into
    /// another one or into none.
    fn move_menu(&mut self, ui: &mut Ui, at: usize, up: Option<usize>, tag: &str) {
        let groups = &self.order.groups;
        let fits = |to: &Option<usize>| *to == up || outline::fits(groups, at, *to);
        let all = std::iter::once(None).chain((0..groups.len()).map(Some));
        let places: Vec<Option<usize>> = all.filter(fits).collect();
        let r = ui.add_enabled(places.len() > 1, egui::Button::new("Move to…"));
        let r = said::named(r, &format!("Move to… for {tag}"));
        let r = r.off("There is no other group it can go into.");
        if self.to == Some(Next::Into(at)) {
            r.request_focus();
        }
        let start = places.iter().position(|to| *to == up).unwrap_or_default();
        menu::under(&r, &format!("Where {tag} goes"))
            .start(start)
            .show(|ui| {
                for to in places {
                    let name = to.map_or("Top level", |to| &self.names[to][..]);
                    if marks::choice(ui, to == up, name).clicked() && to != up {
                        self.change = Some(Change::Put(at, to));
                    }
                }
            });
    }

    /// The rows of the group at `at`, or the ones in none.
    fn rows(&mut self, ui: &mut Ui, at: usize) {
        let alphabetical = self.order.alphabetical;
        let items = self.list.visible(self.order.list(at), alphabetical);
        let holds_groups = self.order.groups.get(at + 1).is_some_and(|g| {
            let own = self.order.groups[at].depth;
            g.depth > own
        });
        if items.is_empty() && !holds_groups {
            widgets::small_muted(ui, "No commands in this group.");
        }
        for i in 0..items.len() {
            focus::keep(ui, items[i].key(), |ui| self.row(ui, at, &items, i));
        }
    }

    fn row(&mut self, ui: &mut Ui, at: usize, items: &[Item<'_>], i: usize) {
        let item = items[i];
        let label = item.name();
        let line = rows::Ends::new(ui, ("organize", item.key()))
            .wrap()
            .least(115.0);
        line.show(
            ui,
            |ui| {
                let apart = item.apart(self.list.s);
                let style = TextStyle::Body;
                ui.label(between::after(ui, style, item.label(), apart.as_deref()))
            },
            |ui| {
                let went = match self.to {
                    Some(Next::Row(row, up)) if row == item.key() => Some(up),
                    _ => None,
                };
                let place = (i, items.len());
                if !self.order.alphabetical
                    && let Some(n) = moves(ui, &label, place, went)
                {
                    self.change = Some(Change::Swap(at, item.key(), items[n].key()));
                }
                let r = said::named(ui.button("Move to…"), &format!("Move to… for {label}"));
                if self.to == Some(Next::Menu(item.key())) {
                    r.request_focus();
                }
                menu::under(&r, &format!("Group for {label}"))
                    .start(at)
                    .show(|ui| {
                        for (n, name) in self.names.iter().enumerate() {
                            if marks::choice(ui, n == at, name).clicked() && n != at {
                                // The one that takes its place, or the
                                // last one now, or itself.
                                let on = items.get(i + 1);
                                let on = on.or(items[..i].last()).unwrap_or(&item);
                                let (row, on) = (item.key(), on.key());
                                self.change = Some(Change::Assign(row, n, on));
                            }
                        }
                    });
            },
        );
    }
}

/// The buttons that move what is at `i` of `count`, and where to if one
/// was pressed. `went` is the way they just moved it, up or not, for the
/// keyboard to go on with, or back once it can't go further.
fn moves(
    ui: &mut Ui,
    label: &str,
    (i, count): (usize, usize),
    went: Option<bool>,
) -> Option<usize> {
    let can = |up| if up { i > 0 } else { i + 1 < count };
    let on = went.map(|up| if can(up) { up } else { !up });
    let mut to = None;
    for (up, icon, word) in [(true, "↑", "up"), (false, "↓", "down")] {
        let r = ui
            .add_enabled_ui(can(up), |ui| {
                widgets::icon_button(ui, icon, &format!("Move {label} {word}"))
            })
            .inner;
        if on == Some(up) {
            r.request_focus();
        }
        if r.clicked() {
            to = Some(if up { i - 1 } else { i + 1 });
        }
    }
    to
}
