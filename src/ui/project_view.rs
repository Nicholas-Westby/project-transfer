//! The selected project on a Surface panel: title, folders, push and pull,
//! commands, and when it last moved. While several are ticked, the panel
//! is theirs instead (`batch_panel`).

use super::said;
use super::theme::decor::{self, Part};
use super::theme::{Palette, title_style};
use super::title_field::{self, Typed};
use super::widgets::{self, ago, plural};
use super::{App, Confirm, changes, focus, peer_name, rows, scroll};
use crate::core::{Action, UiState};
use crate::model::{Direction, Project};
use crate::proposals::long_label;
use crate::transfer::projects::now_ms;
use egui::{CentralPanel, Frame, Margin, RichText, ScrollArea, Ui};

/// The least of a project's name its title row shows beside the buttons.
const LEAST_TITLE: f32 = 120.0;
const FIELD: &str = "Name of the project";

pub const NO_PROJECTS: &str = "Add a project to start. Pick its folder on this computer first.";

impl App {
    pub(super) fn project_view(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        CentralPanel::default()
            .frame(Frame::new().fill(pal.ground).inner_margin(Margin {
                left: 0,
                right: 16,
                top: 16,
                bottom: 16,
            }))
            .show(ui, |ui| {
                Frame::new()
                    .fill(pal.surface)
                    .corner_radius(super::theme::form(ui.ctx()).sheet_radius)
                    .inner_margin(Margin::symmetric(28, 20))
                    .show(ui, |ui| {
                        decor::part(ui, Part::Main, Margin::symmetric(28, 20), |ui| {
                            ui.set_min_size(ui.available_size());
                            let project = self.view.selected.and_then(|id| s.project(id));
                            if self.view.selection.is_some() {
                                let area = ScrollArea::vertical().auto_shrink([false, false]);
                                let area = scroll::in_margin(area);
                                scroll::show(ui, area, |ui| self.batch_panel(ui, s));
                                return;
                            }
                            match project {
                                Some(p) => {
                                    let mut area =
                                        ScrollArea::vertical().auto_shrink([false, false]);
                                    if self.tour.playing() {
                                        area = area.id_salt("tour project");
                                    }
                                    let area = scroll::in_margin(area);
                                    scroll::show(ui, area, |ui| self.project_body(ui, s, p));
                                }
                                None => {
                                    let area = ScrollArea::vertical().auto_shrink([false, false]);
                                    let area = scroll::in_margin(area.id_salt("home"));
                                    scroll::show(ui, area, |ui| self.home(ui, s));
                                }
                            }
                        })
                    });
            });
    }

    pub(super) fn no_projects(&mut self, ui: &mut Ui, alone: bool) {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.32);
            widgets::heading(ui, "No projects yet");
            ui.add_space(4.0);
            widgets::muted(ui, NO_PROJECTS);
            ui.add_space(14.0);
            if widgets::primary(ui, "Add a project").clicked() {
                self.start_new_project();
            }
            // With both computers new to it, either step can come first.
            if alone {
                ui.add_space(6.0);
                let route = Palette::of(ui.ctx()).route;
                if widgets::quiet(ui, "Or pair another computer first", Some(route)).clicked() {
                    self.view.sheet = super::Sheet::Computers;
                }
            }
        });
    }

    fn project_body(&mut self, ui: &mut Ui, s: &UiState, p: &Project) {
        let width = ui.available_width();
        self.title_row(ui, s, p);
        ui.add_space(6.0);
        self.description(ui, p);
        ui.add_space(12.0);
        // The folders come last: they are set up once. One that still needs
        // a place says so here, as its files stay out until then.
        let homeless: Vec<&str> = p
            .folders
            .iter()
            .filter(|f| f.local_path.is_none())
            .map(|f| f.name.as_str())
            .collect();
        if !homeless.is_empty() {
            let verb = if homeless.len() == 1 { "has" } else { "have" };
            let text = format!(
                "`{}` {verb} no folder on this computer yet. Choose one under Folders below.",
                homeless.join("`, `")
            );
            widgets::caution(ui, &text);
            ui.add_space(6.0);
        }
        if self.changes_line(ui, s, p) {
            ui.add_space(6.0);
        }
        focus::keep(ui, "transfer", |ui| {
            if !self.tour.transfers()
                && let Some(lost) = self.file_cards(ui, s, p)
            {
                ui.add_space(6.0);
                self.more_ways(ui, s, p, lost);
            } else {
                self.transfer_bar(ui, s, p);
            }
        });
        ui.add_space(16.0);
        // A wide path or transfer above can stretch the scrolling area.
        // Keep search and the row actions inside the visible panel.
        focus::keep(ui, "commands", |ui| {
            ui.set_max_width(width);
            self.commands_section(ui, s, p);
        });
        ui.add_space(16.0);
        focus::keep(ui, "folders", |ui| self.folders(ui, s, p));
        ui.add_space(16.0);
        last_transfer(ui, s, p);
    }

    fn title_row(&mut self, ui: &mut Ui, s: &UiState, p: &Project) {
        let pal = Palette::of(ui.ctx());
        // A long name gives way to the buttons.
        let sides = rows::Ends::new(ui, "project title")
            .height(ui.text_style_height(&title_style()))
            .truncate()
            // Zoomed in, the name keeps room to be read and clicked.
            .least(LEAST_TITLE);
        let buttons = |ui: &mut Ui| {
            let star = changes::star(ui, s, p);
            // Apart, so a star isn't clicked for Delete or the other way.
            ui.add_space(12.0);
            (
                star,
                widgets::quiet(ui, "Delete project", Some(pal.removed)).clicked(),
            )
        };
        let (_, (star, delete)) = sides.show(
            ui,
            |ui| {
                let editing = self
                    .view
                    .rename_project
                    .take()
                    .filter(|(id, _)| *id == p.id);
                if let Some((id, mut draft)) = editing {
                    let mut open = false;
                    match title_field::show(ui, FIELD, title_style(), 360.0, &mut draft) {
                        Typed::Open => open = true,
                        Typed::Done { enter } => {
                            let name = draft.trim();
                            if !name.is_empty() && name != p.name {
                                self.act(Action::RenameProject(id, name.to_string()));
                                // The activity says why it won't do. What
                                // was typed stays, to be made shorter.
                                open = enter && long_label(name).is_some();
                            }
                        }
                        Typed::Dropped => {}
                    }
                    self.view.rename_project = open.then_some((id, draft));
                } else {
                    let name = RichText::new(&p.name).text_style(title_style());
                    let name = egui::Label::new(name.color(pal.ink));
                    let how = "Click or press Enter to rename this project";
                    let r = title_field::title(ui, name, how);
                    let r = said::named(r, &format!("{}, rename project", p.name));
                    super::tour::mark(ui, super::tour::Target::ProjectName, &r);
                    title_field::back(ui, FIELD, &r);
                    if r.clicked() {
                        self.view.rename_project = Some((p.id, p.name.clone()));
                    }
                }
            },
            buttons,
        );
        if delete {
            self.view.confirm = Some(Confirm::DeleteProject(p.id));
        }
        if star {
            let starred = s.me.watch.starred.contains(&p.id);
            self.act(Action::Star(p.id, !starred));
        }
    }
}

fn last_transfer(ui: &mut Ui, s: &UiState, p: &Project) {
    widgets::small_muted(ui, last_words(s, p));
}

/// "Last pushed to Desktop yesterday, 5 files."
pub(super) fn last_words(s: &UiState, p: &Project) -> String {
    let Some(t) = &p.last_transfer else {
        return "Not transferred yet.".into();
    };
    let who = s
        .peer(t.peer)
        .map(|v| v.peer.name.clone())
        .or_else(|| peer_name(s))
        .unwrap_or_else(|| "a computer that is no longer paired".into());
    let verb = match (t.by_peer, t.direction) {
        (false, Direction::Push) => format!("Last pushed to {who}"),
        (false, Direction::Pull) => format!("Last pulled from {who}"),
        (true, Direction::Push) => format!("{who} last pushed here"),
        (true, Direction::Pull) => format!("{who} last pulled from here"),
    };
    let files = match t.files {
        // It made or removed folders, or brought the description alone.
        0 => String::new(),
        n => format!(", {}", plural(n, "file", "files")),
    };
    let when = ago(now_ms(), t.at_ms);
    format!("{verb} {when}{files}.")
}
