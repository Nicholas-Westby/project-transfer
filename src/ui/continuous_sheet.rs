//! What a Continuous push or pull is set to, in the sheet that adds one and
//! the one that changes it: the computer it works with, when it stops by
//! itself and what it is for.

use super::continuous_about as words;
use super::{App, Sheet, arrows, command_fields, dialogs, marks, tick_mark, widgets};
use crate::core::{Action, UiState};
use crate::model::{Command, CommandId, Direction, InstanceId, Project, ProjectId};
use crate::remote_commands::{Between, Continuous, Stops, continuous_label};
use egui::{Label, Ui};

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    project: ProjectId,
    /// The one that is changed. None for one to add.
    command: Option<CommandId>,
    set: Continuous,
    pub(super) description: String,
}

impl Draft {
    /// One to add: with the computer that the window works with, or else
    /// the first that the project has none for.
    pub(super) fn new(s: &UiState, p: &Project, direction: Direction) -> Draft {
        let paired = s.peers.iter().map(|v| v.peer.id);
        let all: Vec<InstanceId> = s.selected_peer.into_iter().chain(paired).collect();
        let free = |id: &&InstanceId| has(p, direction, **id).is_none();
        let with = all.iter().find(free).or(all.first()).copied();
        Draft {
            project: p.id,
            command: None,
            set: Continuous {
                direction,
                with,
                stops: Stops::default(),
            },
            description: String::new(),
        }
    }

    pub(super) fn of(project: ProjectId, c: &Command, set: Continuous) -> Draft {
        Draft {
            project,
            command: Some(c.id),
            set,
            description: c.description.clone(),
        }
    }

    pub(super) fn direction(&self) -> Direction {
        self.set.direction
    }

    pub(super) fn action(self) -> Action {
        Action::ContinuousCommand(self.project, self.command, self.set, self.description)
    }

    /// Whether another command of `p` does the same already.
    fn twice(&self, p: &Project) -> bool {
        let with = self.set.with;
        let other = with.and_then(|id| has(p, self.set.direction, id));
        other.is_some() && other != self.command
    }

    /// Whether it can be saved as it is.
    pub(super) fn fits(&self, p: &Project) -> bool {
        self.set.with.is_some() && !self.twice(p)
    }
}

/// The command of `p` that keeps files going in `direction` with `computer`.
fn has(p: &Project, direction: Direction, computer: InstanceId) -> Option<CommandId> {
    let same = |c: &&Command| {
        let set = Continuous::of(c).filter(|_| !c.deleted);
        set.is_some_and(|o| (o.direction, o.with) == (direction, Some(computer)))
    };
    p.commands.iter().find(same).map(|c| c.id)
}

/// What there is to choose of `d`.
pub(super) fn fields(ui: &mut Ui, s: &UiState, p: &Project, d: &mut Draft) {
    // One unpaired while the sheet was open is no longer there to choose.
    d.set.with = d.set.with.filter(|id| s.peer(*id).is_some());
    let ends = words::ends(s, d.set).or_else(|| {
        let between = Between::of(d.set.kind(), true)?;
        Some(between.said("the computer you choose"))
    });
    if let Some(ends) = ends {
        ui.add(Label::new(format!("{ends}, {}", words::when(d.set.direction))).wrap());
    }
    for text in words::does(d.set.direction) {
        widgets::small_muted(ui, text);
    }
    widgets::next_label(
        ui,
        match d.set.direction {
            Direction::Push => "Computer it pushes to",
            Direction::Pull => "Computer it pulls from",
        },
    );
    if s.peers.is_empty() {
        widgets::small_muted(
            ui,
            "Pair a computer first, so that it has one to work with.",
        );
    }
    arrows::group(ui, |ui| {
        for v in &s.peers {
            let id = Some(v.peer.id);
            if tick_mark::radio(ui, d.set.with == id, &v.peer.name).clicked() {
                d.set.with = id;
            }
        }
    });
    if d.twice(p) {
        let name = words::named(s, d.set);
        let text = format!("This project already has {name}. Choose Edit on its row.");
        widgets::caution(ui, &text);
    } else if let Some(text) = not_allowed(s, p, d.set) {
        widgets::caution(ui, &text);
    }
    let on = d.command.and_then(|id| s.ongoing(id));
    if on.is_some_and(|on| Some(on.peer) != d.set.with) {
        widgets::caution(
            ui,
            "It is on just now, and stops once you save this. Run it again to work with the \
             other computer.",
        );
    }
    widgets::next_label(ui, "Stops by itself once nothing changed for");
    arrows::row(ui, |ui| {
        for when in Stops::ALL {
            let text = when.time().unwrap_or_else(|| "Only when I stop it".into());
            if marks::choice(ui, d.set.stops == when, text).clicked() {
                d.set.stops = when;
            }
        }
    });
    if d.set.stops == Stops::Never {
        widgets::small_muted(
            ui,
            "It goes on for as long as the app is open. The bar over the window says that it is \
             on and has Stop.",
        );
    }
    let example = match d.set.direction {
        Direction::Push => "Shows the draft on the big screen while I write",
        Direction::Pull => "Brings the renders here as they are done",
    };
    command_fields::description_box(ui, &mut d.description, example);
}

/// What the other computer has to allow first, as far as it is known here.
fn not_allowed(s: &UiState, p: &Project, set: Continuous) -> Option<String> {
    let id = set.with?;
    let peer = &s.peer(id)?.peer;
    let (may, does, file_command) = match set.direction {
        Direction::Push => (
            peer.granted.may_push_to_me,
            "push to",
            crate::remote_commands::PUSH_FILES,
        ),
        Direction::Pull => (
            peer.granted.may_pull_from_me,
            "pull from",
            crate::remote_commands::PULL_FILES,
        ),
    };
    let mut offered = s.remote_commands.get(&id).into_iter().flatten();
    let by_command = offered
        .any(|c| c.project == p.id && c.builtin.as_deref() == Some(file_command) && !c.gated);
    (!may && !by_command).then(|| {
        let name = &peer.name;
        format!(
            "{name} doesn't let this computer {does} it yet. Its user can allow that there, \
             under Manage paired computers."
        )
    })
}

impl App {
    /// What a command that the project has already is set to.
    pub(super) fn continuous_sheet(&mut self, ui: &mut Ui, s: &UiState, mut d: Draft) {
        let p = s.project(d.project);
        // Deleted meanwhile: nothing is left to change.
        let c = p.and_then(|p| {
            let mut all = p.commands.iter();
            all.find(|c| Some(c.id) == d.command && !c.deleted)
        });
        let was = c.and_then(|c| Some(Draft::of(d.project, c, Continuous::of(c)?)));
        let (Some(p), Some(was)) = (p, was) else {
            self.view.sheet = Sheet::None;
            return;
        };
        let r = dialogs::sheet(ui, "continuous command", 520.0, d == was, |ui| {
            let title = format!("Edit {}", continuous_label(d.direction()));
            dialogs::sheet_title(ui, &title);
            dialogs::sheet_body(ui, |ui| fields(ui, s, p, &mut d));
            dialogs::button_row(ui, "Save command", false, d.fits(p))
        });
        self.view.sheet = match (r.dismissed, r.inner) {
            (true, _) | (_, Some(false)) => Sheet::None,
            (_, Some(true)) => {
                if d != was {
                    self.act(d.action());
                }
                Sheet::None
            }
            _ => Sheet::Continuous(d),
        };
    }
}
