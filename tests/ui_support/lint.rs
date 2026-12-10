//! What every screen's tree must hold to for a screen reader, checked
//! over the whole screenshot set by tests/ui_lint.rs.

use super::a11y::{name, nodes, takes_focus};
use egui::accesskit::Role;
use egui_kittest::kittest::NodeT;
use egui_kittest::{Harness, Node};
use project_transfer::ui::App;
use std::collections::BTreeMap;

/// What is wrong with the tree of `h`, the screen called `screen`.
pub fn faults(h: &Harness<'static, App>, screen: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen: BTreeMap<(String, String, String), usize> = BTreeMap::new();
    for n in nodes(h) {
        let a = n.accesskit_node();
        let role = a.role();
        let called = name(&n);
        if takes_focus(&n) {
            if called.trim().is_empty() {
                out.push(format!("{screen}: a {role:?} takes focus without a name"));
            }
            if role == Role::Label {
                out.push(format!("{screen}: the label {called:?} takes focus"));
            }
            let key = (surface(&n), format!("{role:?}"), called.clone());
            *seen.entry(key).or_default() += 1;
        }
        if role == Role::ProgressIndicator && called.trim().is_empty() {
            out.push(format!(
                "{screen}: a spinner or progress bar without a name"
            ));
        }
        // A text run is a piece of a label's text, not a name of its own.
        if role != Role::TextRun && starts_badly(&called) {
            out.push(format!(
                "{screen}: {role:?} {called:?} starts with a symbol or a space"
            ));
        }
        if role == Role::Label && a.value().is_some_and(|v| v.is_empty()) && a.label().is_none() {
            out.push(format!("{screen}: an empty label"));
        }
        if a.is_dialog() && !titled(&n) {
            out.push(format!(
                "{screen}: the sheet {called:?} has no heading for a title"
            ));
        }
    }
    for ((_, role, called), count) in seen {
        if count > 1 {
            out.push(format!(
                "{screen}: {count} of {role} {called:?} in one place"
            ));
        }
    }
    out
}

/// A name a screen reader would start with a symbol, or with silence.
fn starts_badly(called: &str) -> bool {
    let Some(first) = called.chars().next() else {
        return false;
    };
    // Quotes, brackets, paths and a leading dot (".env") are read fine.
    !(first.is_alphanumeric() || "\"'(“‘./~$*#-_[<+".contains(first))
}

/// Whether a sheet is named by a heading.
fn titled(sheet: &Node<'_>) -> bool {
    let a = sheet.accesskit_node();
    let mut by = a.labelled_by();
    by.next().is_some_and(|t| t.role() == Role::Heading)
}

/// The sheet a node is in, or the window: controls repeat only within one.
fn surface(n: &Node<'_>) -> String {
    let mut at = Some(n.accesskit_node());
    while let Some(a) = at {
        if a.is_dialog() {
            return a.label().unwrap_or_default();
        }
        at = a.parent();
    }
    String::new()
}
