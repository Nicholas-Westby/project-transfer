//! The groups in the Organize sheet, and what moves them and their rows.

use super::{List, card};
use crate::model::groups::{CommandOrder, Row};
use crate::ui::command_fields::named;
use crate::ui::proposal::pressed;
use crate::ui::{between, links, marks, menu, rows, said, widgets};
use egui::style::ScrollAnimation;
use egui::{TextEdit, TextStyle, Ui};

enum Change {
    /// A row's new group, and the row to go on with where it was.
    Assign(Row, usize, Row),
    Swap(usize, Row, Row),
    Move(usize, usize),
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
    /// The button that removes the group there.
    Remove(usize),
    /// The name for a new group.
    New,
    /// The choice of how all is sorted, which the sheet begins with.
    Sort,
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
    let to = next.take();
    let mut change = None;
    let count = order.groups.len();
    let mut names: Vec<_> = order.groups.iter().map(|g| g.name.clone()).collect();
    names.push("Ungrouped".into());
    for index in 0..=count {
        let color = order.groups.get(index).map(|g| g.color);
        let mut body = |ui: &mut Ui| {
            if let Some(g) = order.groups.get_mut(index) {
                ui.horizontal_wrapped(|ui| {
                    let tag = format!("group {}", index + 1);
                    let r = widgets::field(
                        ui,
                        TextEdit::singleline(&mut g.name)
                            .char_limit(60)
                            .desired_width(230.0),
                    );
                    named(&r, &format!("Name of {tag}"), &g.name);
                    if added == Some(index) {
                        r.request_focus();
                    }
                    let went = match to {
                        Some(Next::Group(at, up)) if at == index => Some(up),
                        _ => None,
                    };
                    if let Some(i) = moves(ui, &tag, (index, count), went) {
                        change = Some(Change::Move(index, i));
                    }
                    links::room(ui);
                    let r = widgets::quiet(ui, "Remove", None);
                    let r = said::named(r, &format!("Remove {tag}"));
                    if to == Some(Next::Remove(index)) {
                        r.request_focus();
                    }
                    if pressed(&r) {
                        change = Some(Change::Remove(index));
                    }
                });
            } else {
                widgets::section(ui, "Ungrouped");
            }
            let alpha = order.alphabetical;
            let items = list.visible(order.list(index), alpha);
            if items.is_empty() {
                widgets::small_muted(ui, "No commands in this group.");
            }
            for (i, item) in items.iter().enumerate() {
                let label = item.name();
                rows::Ends::new(ui, ("organize", item.key()))
                    .wrap()
                    .least(115.0)
                    .show(
                        ui,
                        |ui| {
                            let apart = item.apart(list.s);
                            let style = TextStyle::Body;
                            ui.label(between::after(ui, style, item.label(), apart.as_deref()))
                        },
                        |ui| {
                            let went = match to {
                                Some(Next::Row(row, up)) if row == item.key() => Some(up),
                                _ => None,
                            };
                            let at = (i, items.len());
                            if !alpha && let Some(n) = moves(ui, &label, at, went) {
                                change = Some(Change::Swap(index, item.key(), items[n].key()));
                            }
                            let r = said::named(
                                ui.button("Move to…"),
                                &format!("Move to… for {label}"),
                            );
                            if to == Some(Next::Menu(item.key())) {
                                r.request_focus();
                            }
                            menu::under(&r, &format!("Group for {label}"))
                                .start(index)
                                .show(|ui| {
                                    for (n, name) in names.iter().enumerate() {
                                        if marks::choice(ui, n == index, name).clicked()
                                            && n != index
                                        {
                                            // The one that takes its place, or the
                                            // last one now, or itself.
                                            let on = items.get(i + 1);
                                            let on = on.or(items[..i].last()).unwrap_or(item);
                                            let (row, on) = (item.key(), on.key());
                                            change = Some(Change::Assign(row, n, on));
                                        }
                                    }
                                });
                        },
                    );
            }
        };
        if let Some(color) = color {
            let place = card(ui, color, body);
            if added == Some(index) {
                ui.scroll_to_rect_animation(place, None, ScrollAnimation::none());
            }
        } else {
            body(ui);
        }
    }
    // A pointer leaves the keyboard where it is, except to what it moves.
    let by_key = !ui.input(|i| i.pointer.any_click());
    *next = match &change {
        Some(Change::Swap(group, a, b)) => {
            let rows = order.list(*group);
            let at = |key| rows.iter().position(|r| r == key);
            Some(Next::Row(*a, at(b) < at(a)))
        }
        Some(Change::Move(from, to)) => Some(Next::Group(*to, to < from)),
        Some(Change::Assign(.., on)) if by_key => Some(Next::Menu(*on)),
        Some(Change::Remove(_)) if by_key && count == 1 => Some(Next::New),
        Some(Change::Remove(i)) if by_key => Some(Next::Remove((*i).min(count - 2))),
        _ => None,
    };
    if next.is_some() {
        ui.ctx().request_repaint();
    }
    match change {
        Some(Change::Assign(row, to, _)) => order.move_to(row, to),
        Some(Change::Swap(group, a, b)) => {
            let rows = order.list(group);
            let at = |key| rows.iter().position(|r| *r == key).unwrap();
            let pair = (at(a), at(b));
            rows.swap(pair.0, pair.1);
        }
        Some(Change::Move(from, to)) => order.groups.swap(from, to),
        Some(Change::Remove(i)) => order.loose.extend(order.groups.remove(i).rows),
        None => (),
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
