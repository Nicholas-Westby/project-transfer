//! What the last frame drew, beyond what screen readers are told.

use egui::epaint::TextShape;
use egui::{Rect, Shape};
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, Node};
use project_transfer::ui::App;

fn texts<'a>(h: &'a Harness<'static, App>) -> Vec<&'a TextShape> {
    fn walk<'a>(shape: &'a Shape, out: &mut Vec<&'a TextShape>) {
        match shape {
            Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
            Shape::Text(t) => out.push(t),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in &h.output().shapes {
        walk(&c.shape, &mut out);
    }
    out
}

/// Every text the last frame cut short with an ellipsis, in full.
pub fn cut(h: &Harness<'static, App>) -> Vec<String> {
    let cut = texts(h).into_iter().filter(|t| t.galley.elided);
    cut.map(|t| t.galley.text().to_string()).collect()
}

/// Every text the last frame painted, and where: what no screen reader
/// is told, such as the numbers before a command's lines.
pub fn painted(h: &Harness<'static, App>) -> Vec<(String, Rect)> {
    let each = |t: &TextShape| (t.galley.text().to_string(), t.visual_bounding_rect());
    texts(h).into_iter().map(each).collect()
}

/// The lines of the text painted on top inside `at`, such as a button's,
/// as they show: what was cut off isn't there.
pub fn lines(h: &Harness<'static, App>, at: Rect) -> Vec<String> {
    // An underline reaches a little past the text's own box.
    let inside = |t: &&TextShape| at.expand(2.0).contains_rect(t.visual_bounding_rect());
    let top = texts(h).into_iter().rfind(inside);
    let rows = top.into_iter().flat_map(|t| &t.galley.rows);
    rows.map(|r| r.text()).collect()
}

/// The node labelled `label` nearest the window's left edge: a project's
/// row in the list rather than its name in the main view.
pub fn leftmost<'a>(h: &'a Harness<'static, App>, label: &'a str) -> Node<'a> {
    h.get_all_by_label(label)
        .min_by(|a, b| a.rect().left().total_cmp(&b.rect().left()))
        .unwrap_or_else(|| panic!("nothing labelled {label}"))
}
