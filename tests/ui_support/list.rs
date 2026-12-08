//! The project list's width in tests: choosing it, reading it back, and
//! finding the edge a resizable list is dragged by.

use super::{FakeBackend, NoPicker, build, drawn::leftmost};
use egui::accesskit::{Action as A11y, ActionData, ActionRequest, Role};
use egui::{Event, Pos2};
use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::{Harness, Node};
use project_transfer::core::Action;
use project_transfer::model::ListWidth;
use project_transfer::ui::App;
use std::sync::Arc;

/// What screen readers call the edge.
pub const EDGE: &str = "Project list width";

/// The seed with the list's width set to `width`.
pub fn with(width: ListWidth) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.me.list_width = width);
    fake
}

/// The app in a window `size` points big.
pub fn at(fake: Arc<FakeBackend>, size: [f32; 2]) -> Harness<'static, App> {
    build(fake, Box::new(NoPicker), size, 1.0, false)
}

/// The seed with the list's width set to `width`, and tide-tables, second
/// in the list and not shown, renamed `name`.
pub fn named(width: ListWidth, name: &str) -> Arc<FakeBackend> {
    let fake = with(width);
    fake.update(|s| s.projects[1].name = name.into());
    fake
}

/// Where the list ends: its rows stop at its inner margin.
pub fn list_width(h: &Harness<'static, App>) -> f32 {
    leftmost(h, "garden-planner").rect().right() + 12.0
}

pub fn edge<'a>(h: &'a Harness<'static, App>) -> Node<'a> {
    h.get_by_role_and_label(Role::Splitter, EDGE)
}

/// The widths asked of the settings, in order.
pub fn saved(fake: &FakeBackend) -> Vec<ListWidth> {
    let asked = fake.actions().into_iter();
    asked
        .filter_map(|a| match a {
            Action::SetListWidth(w) => Some(w),
            _ => None,
        })
        .collect()
}

/// What a screen reader sends to ask `action` of the edge.
pub fn request(h: &Harness<'static, App>, action: A11y, data: Option<ActionData>) -> Event {
    let (target_node, target_tree) = edge(h).accesskit_node().locate();
    Event::AccessKitActionRequest(ActionRequest {
        action,
        target_tree,
        target_node,
        data,
    })
}

/// Takes hold of the edge at `from` and moves it to `to`, not letting go.
pub fn drag(h: &mut Harness<'static, App>, from: Pos2, to: Pos2) {
    h.drag_at(from);
    h.run();
    h.hover_at(to);
    h.run();
}

pub fn let_go(h: &mut Harness<'static, App>, at: Pos2) {
    h.drop_at(at);
    h.run();
}
