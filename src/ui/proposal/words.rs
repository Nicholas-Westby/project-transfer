//! What the proposal sheet says around the items: its title, what comes
//! first, the reply and the notice of one that waits behind another sheet.

use super::super::theme::Palette;
use super::super::{said, widgets};
use crate::core::UiState;
use crate::model::{Command, InstanceId};
use crate::proposals::{
    Item, Kind, MAX_REPLY_CHARS, Received, State, What, command_name, kinds_said, projects_run_in,
};
use crate::remote_commands::{self, PULL_FILES, PUSH_FILES, may_anyway};
use crate::transfer::projects::now_ms;
use egui::{Align2, Frame, Id, Label, Margin, Order, RichText, TextEdit, TextStyle, Ui};

/// What `p` holds, by kind: "2 new commands and 1 change".
pub fn kinds(p: &Received) -> String {
    let kinds: Vec<Kind> = p.items.iter().map(|i| i.kind()).collect();
    kinds_said(&kinds)
}

/// What became of an item decided already, as what it did here: `name`
/// is the command's, `project` its project's and `from` the computer that
/// proposed it. Nothing while it waits.
pub fn decided(state: State, kind: Kind, name: &str, project: &str, from: &str) -> Option<String> {
    Some(match (state, kind) {
        (State::Waiting, _) => return None,
        (State::Accepted { .. }, Kind::New | Kind::NewChain) => {
            format!("Accepted: {name} is saved in {project} and runs for {from}.")
        }
        (State::Accepted { .. }, Kind::Change | Kind::ChangeChain) => {
            format!("Accepted: {name} in {project} is changed.")
        }
        (State::Accepted { .. }, Kind::Delete) => format!("Deleted {name} from {project}."),
        (State::Accepted { .. }, Kind::PushFiles) => {
            format!("Accepted: {from} may push files to {project} on this computer.")
        }
        (State::Accepted { .. }, Kind::PullFiles) => {
            format!("Accepted: {from} may pull the files of {project} from this computer.")
        }
        (State::Accepted { .. }, Kind::Environment) => {
            format!("Accepted: {name} is added to {project} and runs for {from}.")
        }
        (State::Applied | State::Accepted { .. }, Kind::CreateProject) => {
            format!("Accepted: {project} is a project on this computer.")
        }
        (State::Applied | State::Accepted { .. }, Kind::EditProject) => {
            format!("Accepted: {project} is changed.")
        }
        (State::Applied | State::Accepted { .. }, Kind::Ignores) => {
            format!("Updated the ignore rules of {project}.")
        }
        (State::Applied, _) | (State::Accepted { .. }, Kind::Groups) => {
            format!("Updated command groups in {project}.")
        }
        (State::Rejected, _) => "Rejected: nothing of it changed on this computer.".into(),
        (State::Withdrawn, _) => format!("Withdrawn: {from} took this back."),
        (State::TurnedAway, _) => "Turned away: proposals were turned off.".into(),
    })
}

/// What `c`, saved from a proposal, lets `from`, called `name`, do.
pub fn may_run(s: &UiState, c: &Command, from: InstanceId, name: &str) -> String {
    let gated = remote_commands::gated(c);
    // Pull files and Push files run nothing: they transfer.
    let files = remote_commands::builtin(c).filter(|k| matches!(*k, PULL_FILES | PUSH_FILES));
    if !remote_commands::ticked(c, from) {
        return format!("{name} cannot run it directly");
    }
    match files {
        Some(kind) if gated && (s.peer(from)).is_some_and(|p| may_anyway(p.peer.allows, kind)) => {
            remote_commands::anyway(&[name.to_string()], kind)
        }
        Some(_) if gated => format!("{name} needs your approval for each transfer"),
        _ if gated => format!("{name} can request a run with your approval"),
        _ => format!("{name} can run it directly"),
    }
}

/// "Laptop proposes a new command: Tag release", "Laptop proposes 2 new
/// commands and 1 change".
pub fn title(p: &Received, s: &UiState) -> String {
    let from = &p.from_name;
    match &p.items[..] {
        [one] => match &one.what {
            What::Project(e) => {
                let name = command_name(one, &s.projects);
                match e.create {
                    true => format!("{from} proposes a new project: {name}"),
                    false => format!("{from} proposes changes to project {name}"),
                }
            }
            What::New(n) => format!("{from} proposes a new command: {}", n.label),
            What::NewChain(n) => format!("{from} proposes a new chain: {}", n.label),
            What::Change(_) | What::ChangeChain(_) => {
                let name = command_name(one, &s.projects);
                format!("{from} proposes a change to {name}")
            }
            What::Delete { .. } => format!(
                "{from} proposes deleting {}",
                command_name(one, &s.projects)
            ),
            What::PullFiles
            | What::PushFiles
            | What::Environment
            | What::Groups(_)
            | What::Ignores(_) => {
                let project = s.projects.iter().find(|x| x.id == one.project);
                let name = project.map_or("a project", |x| x.name.as_str());
                match one.what {
                    What::Groups(_) => {
                        format!("{from} proposes organizing commands in {name}")
                    }
                    What::Ignores(_) => format!("{from} proposes ignore rules for {name}"),
                    _ => {
                        let what = command_name(one, &s.projects);
                        format!("{from} proposes {what} for {name}")
                    }
                }
            }
        },
        _ => format!("{from} proposes {}", kinds(p)),
    }
}

/// What the last decision did, which a screen reader says by itself.
pub fn just_done(ui: &mut Ui, words: &str) {
    let r = widgets::small_muted(ui, words);
    said::polite(ui, &r);
}

pub fn intro(ui: &mut Ui, s: &UiState, p: &Received) {
    let from = &p.from_name;
    let when = widgets::ago(now_ms(), p.at_ms);
    let ink = Palette::of(ui.ctx()).ink;
    let some = match p.items.len() {
        1 => "",
        _ => " Open each item to review it. You can accept some and reject others.",
    };
    let said = format!(
        "A program on {from} proposed this {when}. Nothing changes on this computer until you \
         accept it.{some} Accept only what you trust."
    );
    ui.add(Label::new(RichText::new(said).color(ink)).wrap());
    // Said once for every command it proposes: what one does is only as
    // fixed as the files it uses.
    let pushes = s.peer(p.from).is_some_and(|v| v.peer.allows.may_push_to_me);
    let commands = p.items.iter().any(|i| {
        !matches!(
            i.what,
            What::Delete { .. }
                | What::PullFiles
                | What::PushFiles
                | What::Environment
                | What::Groups(_)
                | What::Project(_)
                | What::Ignores(_)
        )
    });
    if pushes && commands {
        widgets::caution(
            ui,
            &format!(
                "{from} may push to this computer, so it can change a project's files and, \
                 through them, what a command that uses them does. To rule that out, turn off \
                 its pushes under Manage paired computers."
            ),
        );
    }
    // A chain runs commands of other projects too, by files there.
    let pushes_where = |i: &Item| {
        let mut run_in = projects_run_in(p, i, &s.projects).into_iter();
        run_in.any(|of| remote_commands::may_push(&s.projects, of, p.from))
    };
    if commands && p.items.iter().any(pushes_where) {
        widgets::caution(
            ui,
            &format!(
                "{from} can also use Push files for a project here. It can replace scripts that \
                 commands run. Review Push files to remove that permission."
            ),
        );
    }
    let more = s.proposals.len() - 1;
    if more > 0 {
        let others = match more {
            1 => "Another proposal waits after this one.".to_string(),
            n => format!("{n} more proposals wait after this one."),
        };
        let r = widgets::small_muted(ui, others);
        said::polite(ui, &r);
    }
}

/// Why its user rejects the item called `about`, for the program on `from`.
/// Beside its label where that leaves it room: each of ten items has one,
/// and the next should stay in sight.
pub fn reason_field(ui: &mut Ui, from: &str, about: &str, draft: &mut String) {
    let label = "Reason if you reject this";
    let mut field = |ui: &mut Ui| {
        let edit = TextEdit::singleline(draft)
            .hint_text(format!("Optional, sent to the program on {from}"))
            .char_limit(MAX_REPLY_CHARS)
            .desired_width(f32::INFINITY);
        let r = widgets::field(ui, edit);
        said::field(ui, &r, &format!("{label}: {about}"));
    };
    if ui.available_width() < 480.0 {
        widgets::next_label(ui, label);
        return field(ui);
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        widgets::muted(ui, label);
        field(ui);
    });
}

pub fn reply_field(ui: &mut Ui, from: &str, reply: &mut String) {
    ui.add_space(8.0);
    let label = format!("Reply to {from}");
    widgets::muted(
        ui,
        format!("{label} (optional, sent to the program with each decision)"),
    );
    let edit = TextEdit::singleline(reply)
        .hint_text(widgets::hint("Use the staging token instead"))
        .char_limit(MAX_REPLY_CHARS)
        .desired_width(f32::INFINITY);
    let r = widgets::field(ui, edit);
    said::field(ui, &r, &label);
}

/// Over the sheet that is open: a proposal waits for it to close. On the
/// window's bar, between the buttons macOS draws there, as a sheet has
/// buttons at both ends of its foot. The pointer passes through it.
pub fn waiting_notice(ui: &Ui, p: &Received) {
    let then = "It shows once you close this.";
    let whole = format!("{} proposed {}. {then}", p.from_name, kinds(p));
    let pal = Palette::of(ui.ctx());
    let radius = super::super::theme::form(ui.ctx()).radius;
    let window = ui.ctx().content_rect().size();
    // In the middle, or as near to that as the window's buttons leave it.
    let end = window.x - super::super::window::controls_take(ui.ctx()) - 8.0;
    let wide = (window.x - 150.0).clamp(200.0, 560.0).min(end - 8.0);
    let aside = (end - (window.x + wide) / 2.0).min(0.0);
    let top = (window.y * 0.008).clamp(2.0, 6.0);
    // In a low window a sheet's title begins close under two lines.
    let pad = if window.y < 400.0 { 5 } else { 8 };
    egui::Area::new(Id::unique("proposal waits"))
        .order(Order::Tooltip)
        .anchor(Align2::CENTER_TOP, egui::vec2(aside, top))
        .interactable(false)
        .show(ui.ctx(), |ui| {
            ui.set_max_width(wide);
            Frame::new()
                .fill(pal.surface)
                .stroke(egui::Stroke::new(1.0, pal.sheet_edge))
                .corner_radius(radius)
                .inner_margin(Margin::symmetric(12, pad))
                .show(ui, |ui| {
                    let font = TextStyle::Body.resolve(ui.style());
                    let width = ui.available_width();
                    let lines = { ui.painter() }.layout(whole.clone(), font, pal.ink, width);
                    // A third line would lie over the sheet's title.
                    let text = match lines.rows.len() {
                        ..=2 => whole.clone(),
                        _ => format!("A proposal waits. {then}"),
                    };
                    let r = ui.add(Label::new(RichText::new(text).color(pal.ink)).wrap());
                    said::label(&r, &whole);
                    said::polite(ui, &r);
                });
        });
}

#[cfg(test)]
#[path = "words_tests.rs"]
mod tests;
