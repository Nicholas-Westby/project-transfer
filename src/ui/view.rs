//! What the window keeps between frames and the core doesn't: the sheet
//! that is open, drafts, the selection, and work under way such as a drag.

use super::{
    Confirm, add_command, command_editor, description, dock_menu, help, ignore_sheet, list_edge,
    list_width, peer_folder, project_drag, project_order, pull_files, remote_sheet, run_sheet,
    selection, settings,
};
use crate::discovery::Discovered;
use crate::model::{Permissions, ProjectId, ThemeChoice};
use crate::transfer::TransferRequest;
use std::collections::HashSet;
use std::path::PathBuf;

/// A sheet opened from the window, at most one at a time.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Sheet {
    #[default]
    None,
    NewProject {
        name: String,
        folder: PathBuf,
    },
    ProjectGroup(super::group_sheet::Draft),
    ProjectGroups(super::groups_sheet::Draft),
    Computers,
    Inbox,
    Find(super::find_sheet::Draft),
    Scratchpad(super::scratchpad::Draft),
    PairSetup {
        target: Discovered,
        requested: Permissions,
        offered: Permissions,
        /// Opened from the list of computers, which Cancel goes back to.
        listed: bool,
    },
    Settings(settings::Draft),
    ProjectIgnores(ProjectId, super::patterns::Editor),
    Configuration(super::configuration::Draft),
    EditConfiguration(super::configuration::Edit),
    Organize(super::organize::Draft),
    AddCommand(add_command::Draft),
    EditCommand(command_editor::Draft),
    EditChain(super::chain_editor::Draft),
    RunChain(super::chain_review::Draft),
    /// Who may pull a project's files through its Pull files command.
    PullFiles(pull_files::Draft),
    /// What a Continuous push or pull works with, and when it stops.
    Continuous(super::continuous_sheet::Draft),
    /// Every one that is on, this computer's and those of others.
    AllContinuous,
    RunCommand(run_sheet::Draft),
    PeerFolder(peer_folder::PeerFolderDraft),
    /// Everything the selected computer runs for this one.
    RemoteCommands,
    History(super::history::Draft),
    RunRemote(remote_sheet::Draft),
    Help(help::Draft),
}

/// What only the window remembers: selection, open sheets, drafts.
#[derive(Default)]
pub struct View {
    pub selected: Option<ProjectId>,
    pub(super) boards: super::theme::decor::Boards,
    pub sheet: Sheet,
    /// A shared secret being made or changed, in place of `sheet`.
    pub(super) secret: Option<super::secret_draft::SecretDraft>,
    pub confirm: Option<Confirm>,
    pub rename_me: Option<String>,
    pub rename_project: Option<(ProjectId, String)>,
    /// The description being typed, until its box loses focus.
    pub description: Option<description::Draft>,
    pub send_everything: bool,
    /// The next transfer starts with nothing ticked, for its user to choose
    /// what goes.
    pub only_chosen: bool,
    /// What the open preview's lines are searched for.
    pub(super) preview_find: String,
    pub(super) cards: super::card_parts::Cards,
    /// The file the viewer showed last.
    pub(super) viewed: super::file_steps::Viewed,
    /// A file whose two copies show as soon as its preview is there.
    pub(super) compare: Option<super::listed_run::Compare>,
    /// Notes that were there when the scratchpad was opened last or that
    /// showed in it since, each with the number of its version.
    pub(super) notes_seen: HashSet<(uuid::Uuid, u32)>,
    /// What the open inbox shows, each since when by the window's clock: a
    /// note by the number of its version, and all else by 0.
    pub(super) inbox_shown: Option<std::collections::HashMap<(uuid::Uuid, u32), f64>>,
    pub activity_open: bool,
    pub address: String,
    pub(super) continuous: super::continuous_bar::Bar,
    pub(super) command_search: super::command_search::Search,
    pub(super) remote_search: super::command_search::Search,
    pub(super) outputs: super::outputs::Outputs,
    /// The run whose output was copied last, while that is surely still on
    /// the clipboard.
    pub(super) copied_output: Option<uuid::Uuid>,
    /// This program, for the command that backs up from a terminal, which
    /// Settings shows. None shows no command.
    pub program: Option<std::path::PathBuf>,
    /// Whether that command was copied last, as `copied_output` tells.
    pub(super) copied_backup: bool,
    /// The commands whose rows are open in the compact view, and the one
    /// just chosen there.
    pub(super) opened: HashSet<super::output_reveal::Panel>,
    pub(super) deleted: Option<super::deleted_row::Deleted>,
    pub(super) chosen: Option<super::compact::Chosen>,
    pub(super) replies: std::collections::HashMap<uuid::Uuid, super::replies::Draft>,
    pub(super) reveal_output: Option<super::output_reveal::Reveal>,
    pub(super) output_keyboard: Option<super::output_keyboard::On>,
    /// The request behind the current transfer, for the running sheet's
    /// wording after the preview is gone.
    pub last_request: Option<TransferRequest>,
    /// A project just asked for, selected once the core adds it.
    pub select_when_added: Option<ProjectId>,
    pub creating: Option<(String, PathBuf, Vec<ProjectId>)>,
    /// A project that takes the other computer's id when its transfer runs:
    /// (old, new), so the selection stays on it.
    pub follow: Option<(ProjectId, ProjectId)>,
    /// The same for each project of a batch, so their ticks stay too.
    pub batch_follow: Vec<(ProjectId, ProjectId)>,
    /// Several projects ticked to transfer together; while this is set the
    /// list shows boxes to tick and the main panel acts on all of them.
    pub selection: Option<selection::Selection>,
    /// What this computer will allow a computer asking to pair, as edited.
    pub prompt_allows: Option<(crate::model::InstanceId, String, Permissions)>,
    /// This computer's addresses, read when a sheet opens.
    pub my_addresses: Option<Vec<String>>,
    /// The ignore dialog over the open preview.
    pub ignore: Option<ignore_sheet::Draft>,
    /// A transfer picked in the Dock menu, waiting for its computer.
    pub dock_pending: Option<dock_menu::Pending>,
    /// The project being dragged in the list, and the order last asked for.
    pub drag: Option<project_drag::Drag>,
    pub order: Option<project_order::Asked>,
    /// The groups of the list as just changed, and in each the project that
    /// showed when the list last left it (None is Main).
    pub(super) groups_asked: Option<super::project_groups::Asked>,
    pub(super) last_in_group: std::collections::HashMap<Option<uuid::Uuid>, ProjectId>,
    /// The row the keyboard goes to, as the one it was on left the list.
    pub(super) row_focus: Option<ProjectId>,
    /// It goes to Home over the list.
    pub(super) home_focus: bool,
    /// A width for the list just asked for, shown until the settings have it.
    pub width_asked: Option<list_width::Asked>,
    /// The list's edge while it is dragged.
    pub(super) edge_drag: Option<list_edge::Drag>,
    /// Where keys still down have moved the list's edge, saved once they
    /// are let go.
    pub(super) edge_held: Option<f32>,
    /// The list's width last frame, where a list made resizable starts.
    pub(super) list_shown: f32,
    /// The theme last applied, and the pixels per point (as bits) it was
    /// applied at.
    pub(super) applied_theme: Option<(ThemeChoice, u32)>,
    /// The text size the settings had and the window has, as last seen.
    pub(super) text_size: Option<super::text_size::Sizes>,
    /// Where the top bar's right end begins: the version, Settings and
    /// Help. What the bar adds on the left stops short of it.
    pub(super) bar_end_from: f32,
    /// Whether the top bar took two rows last frame: too narrow for one.
    pub(super) bar_two_rows: bool,
    /// Proposals put off and replied to.
    pub(super) approval: Option<super::approval::Shown>,
    pub(super) later: HashSet<uuid::Uuid>,
    pub(super) pair_later: Option<(uuid::Uuid, String)>,
    pub proposals: super::proposal::Seen,
}
