//! What a copy shows, as a screen reader is told it: the names a driver
//! finds controls by, and where each one is.

use super::super::a11y;
use egui::accesskit::{Role, Toggled};
use egui::{Rect, pos2};
use egui_kittest::kittest::NodeT;
use egui_kittest::{Harness, Node};
use project_transfer::ui::App;

/// As much of a name or a value as a line of the tree shows.
const SHOWN: usize = 120;

/// What a node is called: its label, or its value where it has none.
pub fn name(n: &Node<'_>) -> String {
    a11y::name(n)
}

/// Every node with a name or a value, with how many of those hold it.
fn named<'a>(h: &'a Harness<'static, App>) -> Vec<(usize, Node<'a>)> {
    let mut out = Vec::new();
    let mut stack = vec![(0, h.root())];
    while let Some((depth, n)) = stack.pop() {
        let kids: Vec<_> = n.children().collect();
        // The root is the window, not something drawn, and a run of text
        // says again what the label it is in says.
        let node = n.accesskit_node();
        let part = node.parent().is_none() || node.role() == Role::TextRun;
        let shown = !part && !name(&n).is_empty();
        let below = depth + usize::from(shown);
        if shown {
            out.push((depth, n));
        }
        stack.extend(kids.into_iter().rev().map(|k| (below, k)));
    }
    out
}

/// The tree a line a node, each under what holds it; with `part`, only
/// the nodes whose name or role has it, whatever its case.
pub fn lines(h: &Harness<'static, App>, part: Option<&str>) -> Vec<String> {
    let part = part.map(str::to_lowercase);
    let wanted = |n: &Node<'_>| {
        let role = format!("{:?}", n.accesskit_node().role()).to_lowercase();
        part.as_ref()
            .is_none_or(|p| name(n).to_lowercase().contains(p) || role.contains(p))
    };
    let ppp = h.ctx.pixels_per_point();
    let all = named(h);
    let all = all.iter().filter(|(_, n)| wanted(n));
    all.map(|(depth, n)| {
        let indent = if part.is_some() { 0 } else { depth * 2 };
        format!("{:indent$}{}", "", line(n, ppp))
    })
    .collect()
}

/// `text`, cut where a line of the tree would run on, with how long it is.
fn cut(text: &str) -> String {
    match text.chars().count() {
        n if n > SHOWN => {
            let start: String = text.chars().take(SHOWN).collect();
            format!("{start:?}… ({n} characters)")
        }
        _ => format!("{text:?}"),
    }
}

/// Where a node is, in points from the window's top left, if it has a
/// place at all. Its own tree keeps that in pixels.
pub fn rect(n: &Node<'_>, ppp: f32) -> Option<Rect> {
    let b = n.accesskit_node().bounding_box()?;
    let point = |x: f64, y: f64| pos2(x as f32 / ppp, y as f32 / ppp);
    Some(Rect::from_min_max(point(b.x0, b.y0), point(b.x1, b.y1)))
}

/// A node on a line: its role, name, value, state and place.
pub fn line(n: &Node<'_>, ppp: f32) -> String {
    let node = n.accesskit_node();
    let mut out = format!("{:?}", node.role());
    let label = node.label().filter(|l| !l.is_empty());
    let value = node.value().filter(|v| !v.is_empty());
    match (&label, &value) {
        (Some(label), Some(value)) => out += &format!(" {} = {}", cut(label), cut(value)),
        (Some(text), None) | (None, Some(text)) => out += &format!(" {}", cut(text)),
        (None, None) => {}
    }
    let mut states = Vec::new();
    if n.is_focused() {
        states.push("focused");
    }
    if node.is_disabled() {
        states.push("disabled");
    }
    match node.toggled() {
        Some(Toggled::True) => states.push("ticked"),
        Some(Toggled::False) => states.push("unticked"),
        Some(Toggled::Mixed) => states.push("partly ticked"),
        None => {}
    }
    match node.data().is_expanded() {
        Some(true) => states.push("open"),
        Some(false) => states.push("closed"),
        None => {}
    }
    if node.is_selected() == Some(true) {
        states.push("chosen");
    }
    if !states.is_empty() {
        out += &format!(" [{}]", states.join(", "));
    }
    match rect(n, ppp) {
        Some(r) => {
            let (at, size) = (r.min, r.size());
            out + &format!(" at {:.0},{:.0} {:.0}x{:.0}", at.x, at.y, size.x, size.y)
        }
        None => out,
    }
}

/// Whether `n` is text to read, not a control: egui lets a click select
/// a label's text, so a label says it takes clicks as a button does.
fn reading(n: &Node<'_>) -> bool {
    matches!(n.accesskit_node().role(), Role::Label | Role::Heading)
}

/// `wanted` without the quotes that ask for that very name, and whether
/// it had them: `"Pair"` is not "Pair a computer".
fn quoted(wanted: &str) -> (&str, bool) {
    let inner = wanted.strip_prefix('"').and_then(|w| w.strip_suffix('"'));
    match inner {
        Some(inner) if !inner.is_empty() => (inner, true),
        _ => (wanted, false),
    }
}

/// The nodes `wanted` names: those called exactly so, or failing that,
/// and unless it is in quotes, those whose name has it, whatever its
/// case. A control comes before a text that reads the same, as a field's
/// label does.
pub fn find<'a>(h: &'a Harness<'static, App>, wanted: &str) -> Vec<Node<'a>> {
    let (wanted, whole) = quoted(wanted);
    let all: Vec<Node<'a>> = named(h).into_iter().map(|(_, n)| n).collect();
    let exact = |n: &Node<'_>| name(n) == wanted;
    let lower = wanted.to_lowercase();
    let loose = |n: &Node<'_>| name(n).to_lowercase().contains(&lower);
    let mut found: Vec<Node<'a>> = match whole || all.iter().any(exact) {
        true => all.into_iter().filter(exact).collect(),
        false => all.into_iter().filter(loose).collect(),
    };
    if !found.iter().all(reading) {
        found.retain(|n| !reading(n));
    }
    found
}

/// The one node `wanted` names, or the `nth` of them; else what to ask
/// for instead.
pub fn one<'a>(
    h: &'a Harness<'static, App>,
    wanted: &str,
    nth: Option<usize>,
) -> Result<Node<'a>, String> {
    let mut found = find(h, wanted);
    let count = found.len();
    match (count, nth) {
        (0, _) => Err(format!(
            "Nothing here is named {wanted:?}. List what is with: tree"
        )),
        (_, Some(n)) if n <= count => Ok(found.swap_remove(n - 1)),
        (_, Some(n)) => Err(format!("There is no #{n}: {count} are named {wanted:?}.")),
        (1, None) => Ok(found.swap_remove(0)),
        (_, None) => {
            let ppp = h.ctx.pixels_per_point();
            let each = found.iter().enumerate();
            let list: Vec<String> = each
                .map(|(i, n)| format!("  #{} {}", i + 1, line(n, ppp)))
                .collect();
            Err(format!(
                "{count} are named {wanted:?}. Say which with #1, #2…:\n{}",
                list.join("\n")
            ))
        }
    }
}

/// The node the keyboard is on, if it is on one.
pub fn focused<'a>(h: &'a Harness<'static, App>) -> Option<Node<'a>> {
    named(h).into_iter().map(|(_, n)| n).find(Node::is_focused)
}

/// Whether typing goes anywhere: the keyboard is on a field.
pub fn takes_text(h: &Harness<'static, App>) -> bool {
    let field = |n: Node<'_>| {
        let role = n.accesskit_node().role();
        matches!(
            role,
            Role::TextInput | Role::MultilineTextInput | Role::PasswordInput
        )
    };
    focused(h).is_some_and(field)
}

/// Every named node, in the order a screen reader meets them.
pub fn all<'a>(h: &'a Harness<'static, App>) -> Vec<Node<'a>> {
    named(h).into_iter().map(|(_, n)| n).collect()
}

/// The number the window knows `n` by: the one its widget has in egui.
pub fn widget(n: &Node<'_>) -> u64 {
    n.accesskit_node().locate().0.0
}

/// The node `id` and every node in it, by those numbers: a click on a
/// row lands on the row or on a part of it.
pub fn within(h: &Harness<'static, App>, id: u64) -> Vec<u64> {
    let mut stack = vec![h.root()];
    let mut top = None;
    while let Some(n) = stack.pop() {
        if widget(&n) == id {
            top = Some(n);
            break;
        }
        stack.extend(n.children());
    }
    let mut out = Vec::new();
    let mut stack: Vec<_> = top.into_iter().collect();
    while let Some(n) = stack.pop() {
        out.push(widget(&n));
        stack.extend(n.children());
    }
    out
}

/// The title of the sheet that is open over the node `id`: the last one
/// the window drew that the node isn't in.
pub fn sheet_over(h: &Harness<'static, App>, id: u64) -> Option<String> {
    let mut stack = vec![h.root()];
    let mut sheets = Vec::new();
    while let Some(n) = stack.pop() {
        if n.accesskit_node().is_dialog() {
            sheets.push(n);
        }
        let kids: Vec<_> = n.children().collect();
        stack.extend(kids.into_iter().rev());
    }
    let top = sheets.pop()?;
    let inside = within(h, widget(&top)).contains(&id);
    (!inside).then(|| name(&top))
}
