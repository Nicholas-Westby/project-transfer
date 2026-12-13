//! Build a sequence from the project's existing commands. A new step
//! defaults to success so a failed build doesn't lead to a deployment.
use super::command_fields::named;
use super::theme::{self, Palette};
use super::tips::Tips as _;
use super::{App, Sheet, dialogs, marks, menu, rows, said, widgets};
use crate::chain::{Chain, Group, Step, When, eligible, member};
use crate::core::{Action, UiState};
use crate::model::{Command, CommandId, Project, ProjectId};
use egui::{Atom, Button, Frame, IdSalt, Margin, RichText, TextEdit, Ui, vec2};

#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub project: ProjectId,
    pub id: Option<CommandId>,
    pub name: String,
    pub chain: Chain,
}

impl Draft {
    pub fn new(project: ProjectId) -> Self {
        let group = Group {
            name: "Main".into(),
            ..Default::default()
        };
        Self {
            project,
            id: None,
            name: String::new(),
            chain: Chain {
                groups: vec![group],
            },
        }
    }

    pub fn edit(project: ProjectId, c: &Command, chain: &Chain) -> Self {
        Self {
            project,
            id: Some(c.id),
            name: c.label.clone(),
            chain: chain.clone(),
        }
    }

    pub(super) fn save(&self) -> Action {
        Action::SaveChain(self.project, self.id, self.name.clone(), self.chain.clone())
    }
}

impl App {
    pub(super) fn edit_chain_sheet(&mut self, ui: &Ui, s: &UiState, mut d: Draft) {
        let live = s.project(d.project).and_then(|p| {
            let c = p
                .commands
                .iter()
                .find(|c| Some(c.id) == d.id && c.chain.is_some() && !c.deleted)?;
            Some((p, c))
        });
        let Some((p, c)) = live else {
            self.view.sheet = Sheet::None;
            return;
        };
        let clean = c.label == d.name && c.chain.as_ref() == Some(&d.chain);
        let r = dialogs::sheet(ui, "edit chain", 560.0, clean, |ui| {
            dialogs::sheet_title(ui, "Edit chain");
            body(ui, p, &mut d, "Save chain")
        });
        self.view.sheet = match (r.dismissed, r.inner) {
            (false, Some(true)) => {
                self.act(d.save());
                Sheet::None
            }
            (false, None) => Sheet::EditChain(d),
            _ => Sheet::None,
        };
    }
}

pub(super) fn summary(chain: &Chain) -> String {
    let (groups, steps) = (chain.groups.len(), chain.len_steps());
    format!(
        "{}  ·  {}",
        widgets::plural(groups as u64, "group", "groups"),
        widgets::plural(steps as u64, "step", "steps")
    )
}

pub(super) fn body(ui: &mut Ui, p: &Project, d: &mut Draft, save: &str) -> Option<bool> {
    dialogs::sheet_body(ui, |ui| {
        widgets::muted(ui, "Chain name");
        let r = widgets::field(
            ui,
            TextEdit::singleline(&mut d.name)
                .hint_text(widgets::hint("Build and publish"))
                .desired_width(f32::INFINITY),
        );
        named(&r, "Chain name", &d.name);
        ui.add_space(4.0);
        widgets::small_muted(
            ui,
            "Steps run here in order. On success and On failure check the last step that ran. All passed and Any failed check the whole group. Group conditions check earlier groups.",
        );
        if !p.commands.iter().any(eligible) {
            widgets::muted(
                ui,
                "Add a command to this project first. Chains can use local and linked commands.",
            );
            return;
        }
        let groups = &mut d.chain.groups;
        let len = groups.len();
        let mut change = None;
        for (i, g) in groups.iter_mut().enumerate() {
            ui.add_space(8.0);
            ui.push_id(("group", i), |ui| {
                frame(ui).show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    let n = i + 1;
                    let (_, edit) = rows::Ends::new(ui, ("group", i)).show(
                        ui,
                        |ui| {
                            widgets::badge(ui, &format!("Group {n}"));
                            let r = widgets::field(
                                ui,
                                TextEdit::singleline(&mut g.name)
                                    .desired_width(ui.available_width()),
                            );
                            named(&r, &format!("Group {n} name"), &g.name);
                        },
                        |ui| controls(ui, i, len, &format!("group {n}"), len > 1),
                    );
                    if edit.is_some() {
                        change = edit;
                    }
                    if i > 0 {
                        ui.horizontal_wrapped(|ui| {
                            widgets::small_muted(ui, "Run this group");
                            when(ui, &mut g.when, &format!("group {n}"));
                        });
                    }
                    ui.separator();
                    steps(ui, p, i, g);
                });
            });
        }
        apply(groups, change, |g| &mut g.when);
        let totals = summary(&d.chain);
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Add group").clicked() {
                d.chain.groups.push(Group {
                    name: format!("Group {}", d.chain.groups.len() + 1),
                    when: When::AllPassed,
                    steps: Vec::new(),
                });
            }
            widgets::small_muted(ui, totals);
        });
        if let Err(why) = d.chain.check(p) {
            widgets::small_muted(ui, why);
        }
    });
    let ready = !d.name.trim().is_empty() && d.chain.check(p).is_ok();
    dialogs::button_row(ui, save, false, ready)
}

pub(super) fn frame(ui: &Ui) -> Frame {
    let pal = Palette::of(ui.ctx());
    Frame::new()
        .fill(pal.ground)
        .inner_margin(Margin::same(12))
        .corner_radius(theme::form(ui.ctx()).radius)
        .stroke((1., pal.border()))
}

fn steps(ui: &mut Ui, p: &Project, i: usize, g: &mut Group) {
    let mut change = None;
    let len = g.steps.len();
    for (j, step) in g.steps.iter_mut().enumerate() {
        ui.push_id(("step", j), |ui| {
            let tag = format!("step {}.{}", i + 1, j + 1);
            let (picked, edit) = rows::Ends::new(ui, ("step", i, j)).truncate().show(
                ui,
                |ui| {
                    widgets::muted(ui, format!("{}.", j + 1));
                    let label =
                        member(p, step.command).map_or("Missing command", |c| c.label.as_str());
                    pick(ui, p, Some(step.command), label, &tag)
                },
                |ui| {
                    if j > 0 {
                        when(ui, &mut step.when, &tag);
                    }
                    controls(ui, j, len, &tag, true)
                },
            );
            if let Some(id) = picked {
                step.command = id;
            }
            if edit.is_some() {
                change = edit;
            }
        });
    }
    apply(&mut g.steps, change, |s| &mut s.when);
    let tag = format!("group {}", i + 1);
    if let Some(command) = pick(ui, p, None, "+ Add step", &tag) {
        let when = if g.steps.is_empty() {
            When::Always
        } else {
            When::AllPassed
        };
        g.steps.push(Step { command, when });
    }
}

fn dropdown(ui: &mut Ui, text: &str) -> egui::Response {
    let arrow = Atom::custom(IdSalt::new("chain chevron"), vec2(9., 7.));
    let r = ui.add(Button::new((text, arrow)).truncate());
    let at = egui::pos2(
        r.rect.right() - ui.spacing().button_padding.x - 3.5,
        r.rect.center().y,
    );
    widgets::chevron(ui, at, true, Palette::of(ui.ctx()).muted());
    r
}

fn when(ui: &mut Ui, when: &mut When, tag: &str) {
    let words = when.label();
    let r = said::named(dropdown(ui, words), &format!("{words} for {tag}"));
    menu::under(&r, &format!("Condition for {tag}")).show(|ui| {
        for option in [
            When::AllPassed,
            When::AnyFailed,
            When::Success,
            When::Failure,
            When::Always,
        ] {
            if marks::choice(ui, *when == option, option.label()).clicked() {
                *when = option;
            }
        }
    });
}

fn pick(
    ui: &mut Ui,
    p: &Project,
    selected: Option<CommandId>,
    label: &str,
    tag: &str,
) -> Option<CommandId> {
    let r = dropdown(ui, label);
    let r = said::named(r, &format!("{label} for {tag}"));
    let mut picked = None;
    menu::under(&r, &format!("Choose a command for {tag}"))
        .width(300.)
        .show(|ui| {
            for c in p.commands.iter().filter(|c| eligible(c)) {
                let r =
                    marks::choice(ui, Some(c.id) == selected, &c.label).tip(widgets::mono(&c.line));
                if r.clicked() {
                    picked = Some(c.id);
                }
            }
        });
    picked
}

enum Edit {
    Move(usize, usize),
    Remove(usize),
}

fn controls(ui: &mut Ui, i: usize, len: usize, tag: &str, remove: bool) -> Option<Edit> {
    let mut edit = None;
    let pal = Palette::of(ui.ctx());
    let mut button = |symbol: &str, verb: &str, enabled: bool, color| {
        let label = format!("{verb} {tag}");
        let b = Button::new(RichText::new(symbol).color(color)).min_size(vec2(26., 26.));
        said::named(ui.add_enabled(enabled, b), &label)
            .tip(&label)
            .clicked()
    };
    if len > 1 {
        if button("↑", "Move up", i > 0, pal.ink) {
            edit = Some(Edit::Move(i, i - 1));
        }
        if button("↓", "Move down", i + 1 < len, pal.ink) {
            edit = Some(Edit::Move(i, i + 1));
        }
    }
    if remove && button("×", "Remove", true, pal.removed) {
        edit = Some(Edit::Remove(i));
    }
    edit
}

fn apply<T>(items: &mut Vec<T>, edit: Option<Edit>, when: impl Fn(&mut T) -> &mut When) {
    match edit {
        Some(Edit::Move(i, j)) => {
            // The first row had no condition to choose. Give it the
            // safe default if it becomes dependent on another row.
            if i == 0 || j == 0 {
                *when(&mut items[0]) = When::AllPassed;
            }
            items.swap(i, j);
        }
        Some(Edit::Remove(i)) => {
            items.remove(i);
        }
        None => return,
    }
    if let Some(first) = items.first_mut() {
        *when(first) = When::Always;
    }
}
