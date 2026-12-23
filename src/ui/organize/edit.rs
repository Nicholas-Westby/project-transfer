//! The groups in the Organize sheet, and what moves them and their rows.

use super::{List, card};
use crate::model::groups::{CommandOrder, Row};
use crate::ui::command_fields::named;
use crate::ui::{between, marks, menu, rows, said, widgets};
use egui::style::ScrollAnimation;
use egui::{TextEdit, TextStyle, Ui};

enum Change {
    Assign(Row, usize),
    Swap(usize, Row, Row),
    Move(usize, usize),
    Remove(usize),
}

/// The groups and what is in them, with what moves each. `added` is the
/// place of a group that is new in this pass.
pub(super) fn edit(ui: &mut Ui, list: &List<'_>, order: &mut CommandOrder, added: Option<usize>) {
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
                    if let Some(i) = moves(ui, &tag, index, count) {
                        change = Some(Change::Move(index, i));
                    }
                    if said::named(widgets::quiet(ui, "Remove", None), &format!("Remove {tag}"))
                        .clicked()
                    {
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
                            if !alpha && let Some(n) = moves(ui, &label, i, items.len()) {
                                change = Some(Change::Swap(index, item.key(), items[n].key()));
                            }
                            let r = said::named(
                                ui.button("Move to…"),
                                &format!("Move to… for {label}"),
                            );
                            menu::under(&r, &format!("Group for {label}"))
                                .start(index)
                                .show(|ui| {
                                    for (n, name) in names.iter().enumerate() {
                                        if marks::choice(ui, n == index, name).clicked()
                                            && n != index
                                        {
                                            change = Some(Change::Assign(item.key(), n));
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
    match change {
        Some(Change::Assign(row, to)) => order.move_to(row, to),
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

fn moves(ui: &mut Ui, label: &str, i: usize, count: usize) -> Option<usize> {
    let mut to = None;
    for (up, icon, word) in [(true, "↑", "up"), (false, "↓", "down")] {
        let on = if up { i > 0 } else { i + 1 < count };
        if ui
            .add_enabled_ui(on, |ui| {
                widgets::icon_button(ui, icon, &format!("Move {label} {word}"))
            })
            .inner
            .clicked()
        {
            to = Some(if up { i - 1 } else { i + 1 });
        }
    }
    to
}
