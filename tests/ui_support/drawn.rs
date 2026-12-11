//! What the last frame drew, beyond what screen readers are told.

use egui::Shape;
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, Node};
use project_transfer::ui::App;

/// Every text the last frame cut short with an ellipsis, in full.
pub fn cut(h: &Harness<'static, App>) -> Vec<String> {
    fn walk(shape: &Shape, out: &mut Vec<String>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
            Shape::Text(t) if t.galley.elided => out.push(t.galley.text().to_string()),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, &mut out);
    }
    out
}

/// Every text the last frame painted, and where: what no screen reader
/// is told, such as the numbers before a command's lines.
pub fn painted(h: &Harness<'static, App>) -> Vec<(String, egui::Rect)> {
    fn walk(shape: &Shape, out: &mut Vec<(String, egui::Rect)>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
            Shape::Text(t) => out.push((t.galley.text().to_string(), t.visual_bounding_rect())),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, &mut out);
    }
    out
}

/// The node labelled `label` nearest the window's left edge: a project's
/// row in the list rather than its name in the main view.
pub fn leftmost<'a>(h: &'a Harness<'static, App>, label: &'a str) -> Node<'a> {
    h.get_all_by_label(label)
        .min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .unwrap_or_else(|| panic!("nothing labelled {label}"))
}
