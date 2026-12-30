//! What a screen reader is told: the AccessKit tree of the last frame.

use egui::accesskit::{Action, Role};
use egui_kittest::kittest::{By, NodeT, Queryable};
use egui_kittest::{Harness, Node};
use project_transfer::ui::App;

/// Whether Tab stops at `n`.
pub fn takes_focus(n: &Node<'_>) -> bool {
    n.accesskit_node().data().supports_action(Action::Focus)
}

/// Every node of the tree, in the order a screen reader meets them.
pub fn nodes<'a>(h: &'a Harness<'static, App>) -> Vec<Node<'a>> {
    let mut out = Vec::new();
    let mut stack = vec![h.root()];
    while let Some(n) = stack.pop() {
        let kids: Vec<_> = n.children().collect();
        // The root is the window, not something drawn.
        if n.accesskit_node().parent().is_some() {
            out.push(n);
        }
        stack.extend(kids.into_iter().rev());
    }
    out
}

/// The node that has keyboard focus.
pub fn focused<'a>(h: &'a Harness<'static, App>) -> Option<Node<'a>> {
    nodes(h).into_iter().find(|n| n.is_focused())
}

/// The focused node's name, or the text it shows; empty with no focus.
pub fn focused_name(h: &Harness<'static, App>) -> String {
    focused(h).map(|n| name(&n)).unwrap_or_default()
}

/// What a node is called: its label, or failing that its value.
pub fn name(n: &Node<'_>) -> String {
    let n = n.accesskit_node();
    n.label()
        .filter(|l| !l.is_empty())
        .or_else(|| n.value())
        .unwrap_or_default()
}

/// The dialogs in the tree, lowest first.
pub fn dialogs<'a>(h: &'a Harness<'static, App>) -> Vec<Node<'a>> {
    let dialog = |n: &Node<'_>| n.accesskit_node().is_dialog();
    nodes(h).into_iter().filter(dialog).collect()
}

/// Where the bars are that scroll the sheet on top, or a part of it, up
/// and down; the window's, without a sheet.
pub fn upright_bars(h: &Harness<'static, App>) -> Vec<egui::Rect> {
    let mut bars = bars(h);
    bars.retain(|r| r.height() > r.width());
    bars
}

/// The same for the ones that scroll sideways.
pub fn level_bars(h: &Harness<'static, App>) -> Vec<egui::Rect> {
    let mut bars = bars(h);
    bars.retain(|r| r.width() > r.height());
    bars
}

fn bars(h: &Harness<'static, App>) -> Vec<egui::Rect> {
    let top = dialogs(h).pop();
    let within = |n: &Node<'_>| match &top {
        Some(d) => n.accesskit_node().is_descendant_of(&d.accesskit_node()),
        None => true,
    };
    nodes(h)
        .into_iter()
        .filter(|n| n.accesskit_node().role() == Role::ScrollBar && within(n))
        .map(|n| n.rect())
        .collect()
}

/// Whether `n` is part of a dialog named `title`.
pub fn in_dialog(n: &Node<'_>, title: &str) -> bool {
    let mut at = Some(n.accesskit_node());
    while let Some(a) = at {
        if a.is_dialog() && a.label().as_deref() == Some(title) {
            return true;
        }
        at = a.parent();
    }
    false
}

/// Whether `n` is part of something with the role `role`.
pub fn inside(n: &Node<'_>, role: Role) -> bool {
    let mut at = n.accesskit_node().parent();
    while let Some(a) = at {
        if a.role() == role {
            return true;
        }
        at = a.parent();
    }
    false
}

/// Whether the keyboard is in the dialog named `title`.
pub fn focus_in_dialog(h: &Harness<'static, App>, title: &str) -> bool {
    focused(h).is_some_and(|n| in_dialog(&n, title))
}

/// The text of the line of a preview's list that reads `text` in part.
/// Its box and its buttons are named after it, so the text alone would
/// find them all.
pub fn line<'a>(h: &'a Harness<'static, App>, text: &'a str) -> Node<'a> {
    h.get(By::new().role(Role::Label).label_contains(text))
}

/// The "Ignore…" buttons of a preview's lines, each named after its
/// file: "Ignore files…" is not one of them.
pub fn ignores<'a>(h: &'a Harness<'static, App>) -> Vec<Node<'a>> {
    let of_a_line = |n: &Node<'_>| {
        let name = name(n);
        name.starts_with("Ignore ") && name != "Ignore files…"
    };
    h.get_all_by_role(Role::Button).filter(of_a_line).collect()
}
