//! Remote commands on the computer that asks for them: the ones the
//! selected computer keeps and runs for this one. Each shows under its
//! project as a row with nothing to edit, and `remote_sheet` lists them
//! all, with the ones whose project isn't on this computer.

use super::chain_editor::summary;
use super::chain_view::outlined;
use super::command_output::output_panel;
use super::input_values::Chosen;
use super::output_reveal::Panel;
use super::run_slot::{self, Last};
use super::said;
use super::theme::Palette;
use super::tips::Tips as _;
use super::widgets::{self, mono, plural};
use super::{App, Sheet, between, links, remote_sheet, rows, update};
use crate::command_inputs;
use crate::core::{Action, PeerView, UiState};
use crate::model::{Project, ProjectId};
use crate::protocol::{RemoteCommand, RunOf};
use crate::remote_commands::ENVIRONMENT_DESCRIPTION;
use egui::{Button, Label, RichText, Ui};

const CHAIN: &str = "Runs several commands there, one after another.";

/// In a row of Environment, in place of a script.
pub(super) const ENVIRONMENT_FINDS: &str = "System, shells, volumes and developer tools";

/// The selected computer and what it runs for this one, if anything.
pub(super) fn offered(s: &UiState) -> Option<(&PeerView, &[RemoteCommand])> {
    let peer = s.selected_peer.and_then(|id| s.peer(id))?;
    let list = s.remote_commands.get(&peer.peer.id)?;
    (!list.is_empty()).then_some((peer, list.as_slice()))
}

/// The part of `offered` that belongs to project `id`: what the other
/// computer runs in that project, or in its one of the same name where the
/// two were made apart and no transfer has joined them yet. As a transfer
/// would, only when the name means one project on each computer.
pub(super) fn for_project(s: &UiState, id: ProjectId) -> Option<(&PeerView, Vec<&RemoteCommand>)> {
    let (peer, all) = offered(s)?;
    let list = s.for_project(s.project(id)?, all);
    (!list.is_empty()).then_some((peer, list))
}

/// What the badges on the row of `c` go by. A project's list can hold one
/// of the same name that this computer keeps, so there it says whose it is.
pub(super) fn row_of(peer: &PeerView, c: &RemoteCommand, in_list: bool) -> String {
    match in_list {
        true => format!("{} in {}", c.label, c.project_name),
        false => format!("{} on {}", c.label, peer.peer.name),
    }
}

/// Whether this computer keeps a command of the same name in the project,
/// as each calls its Environment the same.
fn has_twin(s: &UiState, c: &RemoteCommand) -> bool {
    let same = |p: &&Project| p.id == c.project || p.name == c.project_name;
    let mut own = s.projects.iter().filter(same).flat_map(|p| &p.commands);
    own.any(|mine| !mine.deleted && mine.label == c.label)
}

impl App {
    /// One command `peer` runs for this computer. `in_list` says the row
    /// is in the sheet that lists them all, which a run sheet returns to.
    pub(super) fn remote_row(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        peer: &PeerView,
        c: &RemoteCommand,
        in_list: bool,
    ) {
        // One the app has built in has no text and nothing to run there.
        if c.builtin.is_some()
            && !matches!(
                c.builtin.as_deref(),
                Some(
                    crate::remote_commands::TRANSFER_STATUS
                        | crate::remote_commands::COMPARE_PROJECT
                )
            )
        {
            return self.offer_row(ui, s, peer, c, in_list);
        }
        let pal = Palette::of(ui.ctx());
        let (name, host) = (&peer.peer.name, peer.peer.id);
        let last = Last {
            run: s.remote_runs.get(&(host, c.project, c.id)),
            on: Some(name),
            panel: Panel::There(host, c.project, c.id, in_list),
        };
        let running = last.running();
        let wide = run_slot::width(ui);
        let waits = last.run.filter(|r| r.waiting).map(|r| match r.gated {
            true => "for approval",
            false => "to start",
        });
        // Only one the app has built in looks at both computers.
        let ends = between::there(peer, c);
        // The command line gives way to the button on the right.
        let row = match in_list || has_twin(s, c) {
            true => row_of(peer, c, in_list),
            false => c.label.clone(),
        };
        let (start, stop) = rows::command(
            ui,
            ("remote command", peer.peer.id, c.project, c.id),
            |ui, after| {
                let button = Button::new(format!("▶ {}", c.label));
                let r = super::held::button(ui, peer.online && !running, button);
                let r = said::named(r, &format!("Run {row}")).off(match (peer.online, waits) {
                    (false, _) => format!("{name} is offline."),
                    (true, Some(what)) => format!("It is waiting {what} on {name}."),
                    (true, None) => format!("It is running on {name}."),
                });
                if let (true, false, Some(ends)) = (peer.online, running, &ends) {
                    said::described(&r, ends);
                }
                // An off button takes no focus: its reason in words.
                if !peer.online {
                    super::tips::reason(ui, &format!("{name} is offline."));
                }
                // The list is of one computer's commands, and says so.
                if !in_list && ends.is_none() {
                    super::tips::row_badge(
                        ui,
                        &format!("Runs on {name}"),
                        &row,
                        format!(
                            "{name} keeps this command and runs it there. It can only be \
                             changed on {name}."
                        ),
                    );
                }
                if c.gated {
                    super::tips::row_badge(
                        ui,
                        "Gated",
                        &row_of(peer, c, in_list),
                        "Someone on that computer must approve each run.",
                    );
                }
                // In full on hover: there is no editor to read it in.
                match &c.chain {
                    // Its line is for a version that doesn't know it.
                    None if c.app.is_some() => {
                        let of = row_of(peer, c, in_list);
                        super::tips::row_badge(ui, "Built in", &of, ENVIRONMENT_DESCRIPTION);
                        let look = |t: &str| RichText::new(t).color(pal.muted());
                        rows::script(ui, ENVIRONMENT_FINDS, look, 0.0, after);
                    }
                    Some(outline) => {
                        super::tips::row_badge(ui, "Chain", &row_of(peer, c, in_list), CHAIN);
                        let look = |t: &str| RichText::new(t).color(pal.muted());
                        rows::script(ui, &summary(&outline.chain), look, 0.0, after)
                            .tip(outlined(&outline.chain));
                    }
                    None if c.builtin.is_some() => {
                        super::tips::row_badge(
                            ui,
                            "Built in",
                            &row_of(peer, c, in_list),
                            if c.builtin.as_deref() == Some(crate::remote_commands::COMPARE_PROJECT)
                            {
                                crate::remote_commands::COMPARE_DESCRIPTION
                            } else {
                                crate::remote_commands::STATUS_DESCRIPTION
                            },
                        );
                    }
                    None => {
                        let look = |t: &str| mono(t).color(pal.muted());
                        rows::script(ui, &c.line, look, 0.0, after).tip(mono(&c.line));
                    }
                }
                r.clicked()
            },
            |links| {
                // Before History, as in a row of this computer's own: that
                // has the keyboard once Stop is gone.
                let stop = run_slot::draw(links, &mut self.view.outputs, last, &row, wide);
                self.history_button(
                    links,
                    s,
                    c.project,
                    crate::model::groups::Row::There(host, c.id),
                    &format!("{} on {name}", c.label),
                    in_list,
                );
                stop
            },
        );
        if let Some(ends) = &ends {
            between::line(ui, ends);
        }
        let known = c.app.is_some() && c.description == ENVIRONMENT_DESCRIPTION;
        if !c.description.is_empty() && !known {
            let text = RichText::new(&c.description).small().color(pal.muted());
            ui.add(Label::new(text).wrap());
        }
        if start {
            self.request_remote(peer, c, in_list);
        }
        if stop {
            self.act(Action::StopRemote(host, c.project, c.id));
        }
        let of = match in_list {
            true => format!("{row} on {name}"),
            false => row_of(peer, c, false),
        };
        output_panel(ui, &mut self.view, last, &of);
    }

    /// Runs at once, or asks for the values of its inputs first. Its text
    /// needs no check here: it runs on the computer whose user wrote it.
    fn request_remote(&mut self, peer: &PeerView, c: &RemoteCommand, in_list: bool) {
        let asks = match &c.chain {
            Some(outline) => !outline.chain.inputs().is_empty(),
            None => !command_inputs::inputs(&c.line).is_empty(),
        };
        if !asks {
            self.run_remote_now(peer.peer.id, c, in_list, Vec::new(), Vec::new());
        } else {
            self.view.sheet = Sheet::RunRemote(remote_sheet::Draft::of(peer.peer.id, c, in_list));
        }
    }

    pub(super) fn run_remote_now(
        &mut self,
        peer: crate::model::InstanceId,
        c: &RemoteCommand,
        in_list: bool,
        inputs: Vec<(String, String)>,
        files: Chosen,
    ) {
        let panel = Panel::There(peer, c.project, c.id, in_list);
        self.view.show_output(panel);
        self.act(Action::RunRemote {
            peer,
            run: RunOf {
                project: c.project,
                command: c.id,
                chain: c.chain.as_ref().map(|o| o.stamp.clone()),
                inputs,
            },
            files,
        });
    }

    /// In the session bar: how many commands the selected computer runs
    /// for this one, which opens the list of them.
    pub(super) fn remote_link(&mut self, ui: &mut Ui, s: &UiState) {
        let Some((peer, list)) = offered(s) else {
            return;
        };
        let text = plural(list.len() as u64, "remote command", "remote commands");
        let tip = format!("Commands {} runs for this computer.", peer.peer.name);
        if self.bar_link(ui, s, &text, tip) {
            self.view.sheet = Sheet::RemoteCommands;
        }
    }

    /// A link after the selected computer in the session bar, and whether
    /// it was clicked. It gives way when the bar has no room; the
    /// computer's menu has the same.
    pub(super) fn bar_link(&self, ui: &mut Ui, s: &UiState, text: &str, tip: String) -> bool {
        // The gap before it, its text, and its backdrop past the text.
        let wide = links::gap(ui)
            + widgets::text_width(ui, RichText::new(text))
            + ui.spacing().button_padding.x;
        let room = self.view.bar_end_from - ui.cursor().left() - update::wanted(ui, s);
        if wide > room {
            return false;
        }
        links::room(ui);
        let route = Palette::of(ui.ctx()).route;
        widgets::quiet(ui, text, Some(route)).tip(tip).clicked()
    }
}
