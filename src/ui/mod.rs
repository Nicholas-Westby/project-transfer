//! The window: a session bar, the project list, the selected project, and
//! the sheets and confirmations over them. Every screen reads one snapshot
//! of `UiState` per frame and sends `Action`s back.

mod activity;
pub mod add_command;
mod appearance;
mod approval;
mod arrows;
mod batch_panel;
pub mod batch_preview;
mod batch_sheet;
mod between;
mod builtin_kinds;
mod card_line;
mod card_parts;
mod card_words;
mod chain_choices;
pub mod chain_editor;
mod chain_moves;
mod chain_outline;
mod chain_pick;
mod chain_reaches;
mod chain_remote;
pub mod chain_review;
mod chain_view;
mod changes;
mod changes_words;
mod collapse;
pub mod command_editor;
mod command_fields;
mod command_groups;
mod command_output;
mod command_search;
mod commands_view;
mod compact;
mod computers;
pub mod configuration;
mod confirmations;
mod continuous;
mod continuous_about;
mod continuous_all;
mod continuous_bar;
mod continuous_line;
pub mod continuous_sheet;
mod continuous_words;
mod control_api;
pub mod deleted_row;
mod description;
pub mod dialogs;
mod dock_menu;
mod explain;
mod file_both;
mod file_cards;
mod file_copies;
mod file_diffs;
mod file_fold;
mod file_foot;
mod file_header;
mod file_layout;
mod file_line;
mod file_marks;
mod file_notes;
mod file_pair;
mod file_panes;
mod file_place;
mod file_preview;
mod file_room;
mod file_steps;
mod file_strip;
mod file_view;
mod file_wrap;
mod find_hits;
mod find_sheet;
mod first_result;
mod focus;
mod fold;
mod folder_columns;
mod folders;
mod found_rows;
mod grant_words;
mod group_sheet;
mod group_title;
mod groups_sheet;
mod held;
pub mod help;
mod help_keys;
mod help_search;
pub mod history;
mod history_inputs;
mod history_output;
mod home;
mod home_groups;
mod home_rows;
mod home_words;
mod host_settings;
mod ignore_effect;
mod ignore_settings;
mod ignore_sheet;
mod ignoring;
mod inbox;
mod inbox_waiting;
mod input_files;
mod input_picker;
pub mod input_values;
mod links;
mod list_edge;
mod list_width;
mod listed_run;
mod marks;
mod menu;
mod new_project;
mod notifications;
pub mod organize;
mod output_keyboard;
mod output_reveal;
mod outputs;
mod page_viewer;
mod pair_again;
mod pair_prompt;
mod pair_time;
mod pairing;
mod path_cut;
mod path_suggestions;
mod patterns;
mod peer_folder;
mod peer_picker;
mod picker;
mod pictures;
mod preview;
mod preview_find;
mod preview_folders;
mod preview_keys;
mod preview_line;
mod preview_notes;
mod preview_row;
mod preview_view;
mod project_drag;
mod project_groups;
mod project_ignores;
mod project_menu;
pub mod project_order;
mod project_parts;
mod project_rows;
mod project_view;
mod projects_list;
pub mod proposal;
pub mod pull_files;
mod pull_offer;
mod push_caution;
mod recovery;
mod remote_box;
pub mod remote_projects;
mod remote_rows;
pub mod remote_sheet;
mod replies;
mod rows;
pub mod run_sheet;
mod run_slot;
mod run_status;
mod said;
pub mod scratchpad;
mod scroll;
mod scroll_bar;
mod scroll_pages;
mod scroll_pair;
mod scroll_reveal;
mod second_click;
mod secret_draft;
mod secret_sheet;
mod secrets_settings;
pub mod selection;
mod session_bar;
mod settings;
mod settings_name;
mod shared_list;
mod sheet_room;
mod sheets;
mod side_marks;
mod steady;
mod text_size;
pub mod theme;
pub mod theme_picker;
mod tick_mark;
mod tips;
mod title_field;
mod tour;
mod transfer_bar;
mod transfer_done;
mod transfer_failed;
mod transfer_grant;
mod transfer_running;
mod transfer_sheet;
pub mod type_editor;
pub mod types_settings;
mod unasked;
mod update;
mod value_box;
mod view;
pub mod widgets;
pub mod window;
mod window_focus;

pub use confirmations::Confirm;
pub use focus::{Ring, lit};
pub use picker::{FolderPicker, NativePicker};
pub use view::{Sheet, View};

use crate::core::{Action, AppCore, TransferState, UiState};
use crate::dock::Dock;
use std::path::PathBuf;
use std::sync::Arc;

/// Where the window gets its state and sends its requests. The app uses
/// `AppCore`; tests use a hand-built state.
pub trait Backend: Send + Sync {
    fn snapshot(&self) -> UiState;
    fn act(&self, a: Action);
    /// Whether the Computers dialog is open, told every frame; the app looks
    /// for computers more often while it is.
    fn looking(&self, _open: bool) {}
    /// Whether the window has the focus, told every frame; coming forward
    /// checks the starred projects for changes again.
    fn focused(&self, _focused: bool) {}
    /// Which project shows, told every frame; its files are looked at again
    /// as it comes to show.
    fn showing(&self, _project: Option<crate::model::ProjectId>) {}
}

impl Backend for AppCore {
    fn snapshot(&self) -> UiState {
        // A clone, so pickers and dialogs never hold the core's lock.
        self.state().clone()
    }

    fn act(&self, a: Action) {
        AppCore::act(self, a);
    }

    fn looking(&self, open: bool) {
        AppCore::looking(self, open);
    }

    fn focused(&self, focused: bool) {
        AppCore::focused(self, focused);
    }

    fn showing(&self, project: Option<crate::model::ProjectId>) {
        AppCore::showing(self, project);
    }
}

pub struct App {
    backend: Arc<dyn Backend>,
    picker: Box<dyn FolderPicker>,
    styled: bool,
    tour: tour::Tours,
    pub view: View,
    /// The Dock icon's menu: one that shows nothing until `with_dock`.
    pub dock: Dock,
}

impl App {
    pub fn new(backend: Arc<dyn Backend>, picker: Box<dyn FolderPicker>) -> App {
        App {
            backend,
            picker,
            styled: false,
            tour: Default::default(),
            view: View::default(),
            dock: Dock::default(),
        }
    }

    /// The first window offers a silent preview. Only Watch starts playback.
    pub fn offer_highlights(&mut self) {
        self.tour.highlights();
    }

    /// Only an actual window plays recordings. Headless copies always
    /// run the same clock and captions silently.
    pub fn with_narration(mut self) -> Self {
        self.tour.player.enable();
        self
    }

    /// The control an open tour points at, and the strip of the window its
    /// player takes. For the tests.
    pub fn tour_shows(&self, ctx: &egui::Context) -> Option<[egui::Rect; 2]> {
        self.tour.shows(ctx)
    }

    /// Fills and follows the Dock menu `main` installed.
    pub fn with_dock(mut self, dock: Dock) -> App {
        self.dock = dock;
        self
    }

    fn act(&self, a: Action) {
        self.backend.act(a);
    }

    /// Draws one frame.
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if !self.styled {
            // New fonts take effect from the next frame, and the styles
            // name a font family, so this frame draws nothing.
            theme::install(ui.ctx());
            self.styled = true;
            ui.ctx().request_repaint();
            return;
        }
        let mut s = self.backend.snapshot();
        if s.restore_on_restart {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        self.start_quietly(ui, &mut s);
        self.view.follow_output(ui);

        // Once another app was in front, the clipboard may hold anything.
        if !dialogs::in_front(ui) {
            self.view.copied_output = None;
            self.view.copied_backup = false;
        }
        self.view.replies.retain(|id, _| {
            s.command_runs
                .values()
                .any(|r| r.input.as_ref().is_some_and(|input| input.id == *id))
        });
        self.backend.focused(ui.input(|i| i.focused));
        // Again when the window moves to a screen of another density: some
        // widths are worked out in whole pixels.
        let applied = (s.me.theme, ui.ctx().pixels_per_point().to_bits());
        if self.view.applied_theme != Some(applied) {
            theme::apply(ui.ctx(), s.me.theme);
            self.view.applied_theme = Some(applied);
        }
        self.keep_text_size(ui.ctx(), &s);
        tips::fit(ui.ctx());
        if matches!(s.transfer, TransferState::Idle) {
            // Cancelled: the project kept its id.
            self.view.follow = None;
            self.view.batch_follow.clear();
        }
        if let TransferState::Batch(b) = &s.transfer {
            self.view.batch_follow = batch_panel::links(b);
        }
        if let TransferState::Ready(p) = &s.transfer {
            self.view.last_request = Some(p.request.clone());
            if let Some(l) = &p.link {
                self.view.follow = Some((l.from, l.to));
            }
        }
        self.settle_order(&s);
        self.settle_groups(&s);
        self.settle_width(&s);
        self.keep_selection(&s);
        self.backend.showing(self.view.selected);
        self.dock_menu(ui, &s);

        self.keep_waiting(&s);
        self.find_keys(ui, &s);
        sheets::begin(ui.ctx());
        self.tour.begin(ui, s.me.hide_tours);
        // In a low window a tour has the room of both.
        let bars = self.tour.show_bar(ui);
        if bars {
            self.session_bar(ui, &s);
        }
        let below = ui.available_rect_before_wrap();
        if bars {
            self.continuous_bar(ui, &s);
        }
        // The strip under the list and the project is made after them, so
        // that Tab and screen readers come to it last.
        let above = egui::UiBuilder::new().max_rect(self.tour.room(ui, activity::above(ui)));
        let mut body = ui.new_child(above);
        let edge = if self.tour.show_list(ui) {
            self.projects_list(&mut body, &s)
        } else {
            None
        };
        self.project_view(&mut body, &s);
        list_edge::paint(ui, edge);
        self.activity(ui, &s);
        self.continuous_settles(ui, below);

        // Later modals draw on top: sheets, then the transfer, then
        // confirmations, then anything another computer started.
        self.sheets(ui, &s);
        if s.file_view.is_none() {
            self.view.viewed.follow(ui.ctx(), None);
        }
        self.page_viewer(ui, &s);
        self.transfer_sheet(ui, &s);
        self.confirmations(ui, &s);
        self.pairing(ui, &s);
        self.proposals(ui, &s);
        self.approvals(ui, &s);
        s.previews.tidy(ui.ctx());
        self.tour.show(ui);
        sheets::end(ui.ctx());
        // Once everything is laid out: where the keyboard is is known.
        self.view.boards.paint(ui.ctx(), self.view.selected);
        theme::decor::finish(ui.ctx());
        window::edges(ui);
    }

    fn sheets(&mut self, ui: &mut egui::Ui, s: &UiState) {
        // Interfaces change when the network does; read them fresh per sheet.
        if self.view.sheet == Sheet::None {
            self.view.my_addresses = None;
        } else if self.view.my_addresses.is_none() {
            self.view.my_addresses = Some(crate::address::this_computer(s.port, s.ipv6));
        }
        let looking = matches!(self.view.sheet, Sheet::Computers | Sheet::PairSetup { .. });
        self.backend.looking(looking);
        if self.secret_sheet(ui, s) {
            return;
        }
        match self.view.sheet.clone() {
            Sheet::None => {}
            Sheet::NewProject { name, folder } => self.new_project_sheet(ui, s, name, folder),
            Sheet::ProjectGroup(draft) => self.group_sheet(ui, s, draft),
            Sheet::ProjectGroups(draft) => self.groups_sheet(ui, s, draft),
            Sheet::Computers => self.computers_sheet(ui, s),
            Sheet::Inbox => self.inbox_sheet(ui, s),
            Sheet::AllContinuous => self.all_continuous_sheet(ui, s),
            Sheet::Find(draft) => self.find_sheet(ui, s, draft),
            Sheet::PairSetup {
                target,
                requested,
                offered,
                listed,
            } => self.pair_setup_sheet(ui, s, target, requested, offered, listed),
            Sheet::Settings(draft) => self.settings_sheet(ui, s, draft),
            Sheet::ProjectIgnores(id, draft) => self.project_ignores_sheet(ui, s, id, draft),
            Sheet::Configuration(draft) => self.configuration_sheet(ui, draft),
            Sheet::EditConfiguration(draft) => self.edit_configuration(ui, draft),
            Sheet::Organize(draft) => self.organize_sheet(ui, s, draft),
            Sheet::AddCommand(draft) => self.add_command_sheet(ui, s, draft),
            Sheet::EditChain(draft) => self.edit_chain_sheet(ui, s, draft),
            Sheet::RunChain(draft) => self.chain_review_sheet(ui, s, draft),
            Sheet::EditCommand(draft) => self.edit_command_sheet(ui, s, draft),
            Sheet::PullFiles(draft) => self.pull_files_sheet(ui, s, draft),
            Sheet::Continuous(draft) => self.continuous_sheet(ui, s, draft),
            Sheet::RunCommand(draft) => self.run_command_sheet(ui, s, draft),
            Sheet::PeerFolder(draft) => self.peer_folder_sheet(ui, s, draft),
            Sheet::History(d) => self.history_sheet(ui, s, d),
            Sheet::RemoteCommands => self.remote_commands_sheet(ui, s),
            Sheet::RunRemote(draft) => self.run_remote_sheet(ui, s, draft),
            Sheet::Scratchpad(draft) => self.scratchpad_sheet(ui, s, draft),
            Sheet::Help(draft) => self.help_sheet(ui, s, draft),
        }
    }

    fn pick_folder(&self, title: &str) -> Option<PathBuf> {
        self.picker.pick_folder(title)
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        window_focus::ask(input);
    }

    /// Before each frame, and alone while the window is hidden.
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if window_focus::hidden(ctx) {
            self.tour.hide();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.show(ui);
    }
}

/// "Other computers can add this one at `192.168.1.20:47820`." for Settings
/// and the Computers sheet; draw it with `preview_view::ticks`. A container's
/// addresses work only inside it, so it gets no list.
pub(crate) fn reach_text(addresses: &Option<Vec<String>>, port: u16, in_container: bool) -> String {
    if in_container {
        return "This copy runs in a container, so other computers can't add it by address. \
                The computer the container runs on finds it by itself, and computers paired \
                with that one reach it through it."
            .to_string();
    }
    match addresses.as_deref() {
        Some([]) | None => format!(
            "This computer listens on port {port}, but no local network address was found. \
             Check that it is connected to a network."
        ),
        Some(list) => {
            let list: Vec<String> = list.iter().map(|a| format!("`{a}`")).collect();
            format!("Other computers can add this one at {}.", list.join(" or "))
        }
    }
}

/// The selected peer's name, or a stand-in for sentences when none is.
pub(crate) fn peer_name(s: &UiState) -> Option<String> {
    s.selected_peer
        .and_then(|id| s.peer(id))
        .map(|p| p.peer.name.clone())
}
