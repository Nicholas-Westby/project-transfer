//! What the sheet tells of an item before what it would change: what became
//! of one that is decided, and why the program there proposes it.

use super::super::theme::Palette;
use super::super::widgets;
use super::item::{Asked, names};
use super::parts::theirs;
use super::words;
use crate::proposals::{Item, State, What};
use egui::{Label, RichText, Ui};

/// What became of an item decided already, in words and its colour.
pub fn decided(ui: &mut Ui, a: &Asked, item: &Item) {
    let (name, project) = names(a.s, item);
    let kind = item.kind();
    let Some(text) = words::decided(item.state, kind, &name, &project, a.from_name) else {
        return;
    };
    let mut text = text;
    let proposed = match &item.what {
        What::New(n) => Some(&n.label),
        What::NewChain(n) => Some(&n.label),
        _ => None,
    };
    if let State::Accepted { command } = item.state
        && !matches!(
            item.what,
            What::Delete { .. } | What::Groups(_) | What::Ignores(_)
        )
        && let Some(c) = crate::proposals::command(&a.s.projects, item, command)
        && (proposed.is_some_and(|label| *label != c.label)
            || !crate::remote_commands::ticked(c, a.from)
            || crate::remote_commands::gated(c))
    {
        let who = words::may_run(a.s, c, a.from, a.from_name);
        text = format!("Accepted and saved as {} in {project}. {who}.", c.label);
    }
    let pal = Palette::of(ui.ctx());
    let color = match item.state {
        State::Accepted { .. } | State::Applied => pal.added,
        State::Rejected => pal.removed,
        _ => pal.muted(),
    };
    ui.add(Label::new(RichText::new(text).strong().color(color)).wrap());
}

/// Why the program there proposes `item`, in its words. One on an older
/// version has only a short note for it, which may say only what changes.
pub fn why(ui: &mut Ui, a: &Asked, item: &Item) {
    let ink = Palette::of(ui.ctx()).ink;
    for (what, words) in [("Reason", &item.reason), ("Note", &item.note)] {
        if !words.is_empty() {
            theirs(ui, &format!("{what} from {}", a.from_name), |ui| {
                ui.add(Label::new(RichText::new(words).color(ink)).wrap());
            });
        }
    }
    let new = matches!(item.what, What::New(_) | What::NewChain(_));
    let new =
        new || item.what.built_in().is_some() || matches!(&item.what, What::Project(e) if e.create);
    if item.state.waiting() && item.reason.is_empty() && !new {
        let from = a.from_name;
        widgets::small_muted(
            ui,
            format!(
                "Project Transfer on {from} is an older version, which sends a short note in \
                 place of a reason."
            ),
        );
    }
}
