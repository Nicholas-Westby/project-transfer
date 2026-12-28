//! The folders table: where each folder lives here and on the peer.

use super::folder_columns::{GAP, MORE, cell, column_widths, widest};
use super::path_cut::path_cut;
use super::said;
use super::side_marks::{self, Whose};
use super::theme::Palette;
use super::tips::Tips as _;
use super::widgets::{self, display_path};
use super::{App, Confirm, links, menu, peer_name, pull_offer, tour};
use crate::core::{Action, UiState};
use crate::model::{Folder, Project};
use crate::net::may_ask;
use crate::protocol::Request;
use egui::{Grid, RichText, Ui};

impl App {
    pub(super) fn folders(&mut self, ui: &mut Ui, s: &UiState, p: &Project) {
        let pal = Palette::of(ui.ctx());
        let peer = peer_name(s);
        let remote = s.remote_projects.get(&p.id);
        let selected = s.selected_peer.and_then(|id| s.peer(id));
        let online = selected.is_some_and(|v| v.online);
        let unknown = match selected.is_some_and(|v| v.peer.must_pair_again()) {
            true => "Unknown until paired again",
            false => "Unknown while offline",
        };
        // The status poll only asks for what the peer will share, so a
        // missing path may be one it keeps to itself rather than one it lacks.
        let shares = selected
            .is_some_and(|v| may_ask(&Request::ProjectInfo { project: p.id }, v.peer.granted))
            // Ticked for the project's Pull files, it is told as well.
            || pull_offer::for_local(s, p.id) || pull_offer::may_push(s,p.id);
        let head = |t: &str| RichText::new(t).small().color(pal.muted());
        let muted = |t: &str| RichText::new(t).color(pal.muted());
        let there_head = match &peer {
            Some(name) => format!("On {name}"),
            None => "On the other computer".into(),
        };
        // Worked out before drawing, so the columns can be measured.
        let here: Vec<Option<String>> = p
            .folders
            .iter()
            .map(|f| Some(display_path(f.local_path.as_ref()?)))
            .collect();
        // A path, or a note with the hover text it needs, if any.
        let there: Vec<Result<String, (&str, Option<String>)>> = p
            .folders
            .iter()
            .map(|f| {
                let path = remote
                    .and_then(|r| r.folders.iter().find(|rf| rf.id == f.id))
                    .and_then(|rf| rf.shown.clone().or_else(|| rf.path.clone()));
                match (path, peer.is_some(), online || remote.is_some()) {
                    (Some(path), _, _) => Ok(path),
                    (None, false, _) => Err(("No computer selected", None)),
                    (None, true, false) => Err((unknown, None)),
                    (None, true, true) if !shares => {
                        let name = peer.as_deref().unwrap_or_default();
                        let why = format!(
                            "{name} lets this computer neither push nor pull, so it \
                             doesn't say where its folders are."
                        );
                        Err(("Not shared with this computer", Some(why)))
                    }
                    (None, true, true) => Err(("Not set up", None)),
                }
            })
            .collect();
        let badge = widgets::text_width(ui, RichText::new("Primary").small())
            + 2.0 * f32::from(widgets::BADGE_PAD)
            + ui.spacing().item_spacing.x;
        let marked = side_marks::SIZE + ui.spacing().item_spacing.x;
        let natural = [
            widest(
                marked + widgets::text_width(ui, head("Here")),
                p.folders.iter().zip(&here).map(|(f, t)| {
                    let room = if f.id == p.primary { badge } else { 0.0 };
                    room + match t {
                        Some(path) => widgets::text_width(ui, widgets::mono(path)),
                        // It wraps, but gets one line when there is room.
                        None => widgets::text_width(ui, not_set_up_here(f)),
                    }
                }),
            ),
            widest(
                marked + widgets::text_width(ui, head(&there_head)),
                there.iter().map(|t| match t {
                    Ok(path) => widgets::text_width(ui, widgets::mono(path)),
                    Err((note, _)) => widgets::text_width(ui, muted(note)),
                }),
            ),
        ];
        let [here_w, there_w] = column_widths(ui.available_width(), natural);
        tour::heading(ui, "Folders", tour::Topic::Folders);
        let table = Grid::new(("folders", p.id))
            .num_columns(3)
            .spacing([GAP, 6.0])
            // Each cell sets its own column's width below; the last column
            // is only as wide as its button.
            .min_col_width(MORE)
            .max_col_width(here_w.max(there_w))
            .show(ui, |ui| {
                cell(ui, here_w, |ui| {
                    ui.horizontal(|ui| {
                        side_marks::show(ui, Whose::Here);
                        ui.label(head("Here"));
                    });
                });
                cell(ui, there_w, |ui| {
                    ui.horizontal(|ui| {
                        side_marks::show(ui, Whose::There);
                        ui.add(egui::Label::new(head(&there_head)).truncate());
                    });
                });
                // The last column's head is empty: a label would be heard.
                ui.allocate_space(egui::Vec2::ZERO);
                ui.end_row();

                for ((f, here), there) in p.folders.iter().zip(here).zip(there) {
                    let primary = f.id == p.primary;
                    cell(ui, here_w, |ui| match here {
                        Some(path) => {
                            ui.horizontal(|ui| {
                                // The badge stays whole; a long path gives way.
                                let room = if primary { badge } else { 0.0 };
                                let width = (ui.available_width() - room).max(0.0);
                                ui.scope(|ui| {
                                    ui.set_max_width(width);
                                    path_label(ui, &path, width);
                                });
                                if primary {
                                    primary_badge(ui);
                                }
                            });
                        }
                        None => {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 4.0;
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(not_set_up_here(f)).color(pal.changed),
                                    )
                                    .wrap(),
                                );
                                ui.horizontal(|ui| {
                                    let choose =
                                        widgets::quiet(ui, "Choose folder", Some(pal.route));
                                    let name = format!("Choose folder for {}", f.name);
                                    if said::named(choose, &name).clicked() {
                                        self.pick_path(p, f);
                                    }
                                    if primary {
                                        links::room(ui);
                                        primary_badge(ui);
                                    }
                                });
                            });
                        }
                    });
                    cell(ui, there_w, |ui| match there {
                        Ok(path) => {
                            path_label(ui, &path, there_w);
                        }
                        Err((note, why)) => {
                            let r = ui.label(muted(note));
                            if let Some(why) = why {
                                r.tip(why);
                            }
                        }
                    });
                    self.folder_actions(ui, s, p, f);
                    ui.end_row();
                }
            });
        tour::mark(ui, tour::Target::FolderTable, &table.response);
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            let add = widgets::quiet(ui, "Add folder", Some(pal.route));
            tour::mark(ui, tour::Target::AddFolder, &add);
            if add.clicked()
                && let Some(path) = self.pick_folder("Choose a folder to add to this project")
            {
                self.act(Action::AddFolder(p.id, path));
            }
            links::room(ui);
            self.project_ignores_button(ui, s, p.id);
        });
    }

    /// The one common fix stays visible; the rest sit in a small menu so
    /// the table keeps room for paths.
    fn folder_actions(&mut self, ui: &mut Ui, s: &UiState, p: &Project, f: &Folder) {
        let pal = Palette::of(ui.ctx());
        ui.horizontal(|ui| {
            let name = format!("More for {}", f.name);
            let more = widgets::more_button(ui, &name);
            menu::under(&more, &name).show(|ui| {
                if f.local_path.is_some() && ui.button("Change folder here…").clicked() {
                    self.pick_path(p, f);
                }
                let reveal = super::project_menu::reveal_words(None);
                if f.local_path.is_some() && ui.button(reveal).clicked() {
                    self.act(Action::RevealFolder(p.id, f.id));
                }
                self.peer_folder_entry(ui, s, p, f);
                if f.id != p.primary && ui.button("Make primary").clicked() {
                    self.act(Action::SetPrimary(p.id, f.id));
                }
                let can_remove = p.folders.len() > 1;
                let remove = ui
                    .add_enabled(
                        can_remove,
                        egui::Button::new(RichText::new("Remove from project").color(pal.removed)),
                    )
                    .off("A project needs at least one folder.");
                if remove.clicked() {
                    self.view.confirm = Some(Confirm::RemoveFolder(p.id, f.id));
                }
            });
        });
    }

    pub(super) fn pick_path(&mut self, p: &Project, f: &Folder) {
        if let Some(path) = self.pick_folder(&format!("Choose where {} lives", f.name)) {
            self.act(Action::SetFolderPath(p.id, f.id, path));
        }
    }
}

fn not_set_up_here(f: &Folder) -> String {
    format!("Choose where {} lives on this computer.", f.name)
}

fn primary_badge(ui: &mut Ui) {
    super::tips::badge(ui, "Primary", "Commands run in the primary folder.");
}

/// A path cut down to `width` from the middle, so its last folder stays;
/// hovering shows it whole.
fn path_label(ui: &mut Ui, path: &str, width: f32) {
    let shown = path_cut(path, |t| widgets::text_width(ui, widgets::mono(t)) <= width);
    let ink = Palette::of(ui.ctx()).ink;
    let r = ui.label(widgets::mono(&shown).color(ink));
    if shown != path {
        said::label(&r, path);
        r.tip(path);
    }
}
