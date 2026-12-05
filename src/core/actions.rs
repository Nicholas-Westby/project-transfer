//! Everything the UI can ask for, and where each request goes.

use super::Core;
use crate::discovery::Discovered;
use crate::model::{
    CommandId, FolderId, InstanceId, Permissions, ProjectId, ProjectSort, SharedCommandId,
    ThemeChoice,
};
use crate::transfer::{BatchRequest, TransferRequest};
use crate::viewer::FileAsk;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Rename(String),
    SetProjectsFolder(PathBuf),
    SetTheme(ThemeChoice),
    /// How the project list is sorted.
    SetProjectSort(ProjectSort),
    /// The project list as dragged into a new order, which also sorts it
    /// that way.
    SetProjectOrder(Vec<ProjectId>),
    SetIgnores {
        extra: Vec<String>,
        always_include: Vec<String>,
        removed_defaults: Vec<String>,
    },
    /// Adds one pattern to the ignore list, or turns a default back on, and
    /// compares an open preview again so it shows the difference.
    AddIgnore(String),
    OpenLogFolder,
    /// Asks GitHub whether there is a newer version (`UiState::update`).
    CheckForUpdate,
    /// Downloads and installs the newer version on offer. The installer
    /// closes this copy once it has built it and opens the new one.
    InstallUpdate,
    /// Whether the starred projects are checked for changes, and how many
    /// minutes apart.
    SetWatch {
        on: bool,
        every_min: u32,
    },
    /// Stars a project, so it is checked for changes, or takes the star away.
    Star(ProjectId, bool),
    /// Checks a starred project for changes now, or with None every one.
    CheckChanges(Option<ProjectId>),

    SelectPeer(InstanceId),
    /// `requested` is what we ask the target to allow us; `offered` is what
    /// we allow it.
    Pair {
        target: Discovered,
        requested: Permissions,
        offered: Permissions,
    },
    /// Answers "Does <name> show this code?" on the computer that started
    /// pairing.
    ConfirmPairCode(bool),
    /// Closes the outgoing pairing view, stopping the pairing if it is still
    /// running.
    DismissPairing,
    /// `ip` or `ip:port`, as typed.
    AddByAddress(String),
    /// Answers `UiState::pair_prompt`: what to allow the other computer, or
    /// None to decline.
    AnswerPair(Option<Permissions>),
    /// Closes the incoming pairing view, withdrawing an acceptance the other
    /// computer has not confirmed yet.
    DismissPairPrompt,
    Unpair(InstanceId),
    SetAllows(InstanceId, Permissions),

    CreateProject {
        name: String,
        folder: PathBuf,
    },
    RenameProject(ProjectId, String),
    /// Saves the project's description, as typed.
    SetDescription(ProjectId, String),
    /// Forgets the project here; its files stay on disk.
    DeleteProject(ProjectId),
    AddFolder(ProjectId, PathBuf),
    /// Forgets the folder here; its files stay on disk.
    RemoveFolder(ProjectId, FolderId),
    SetFolderPath(ProjectId, FolderId, PathBuf),
    SetPrimary(ProjectId, FolderId),
    /// Sends the project's folders, description and commands to the
    /// selected peer and takes in what it has; copies no files.
    SyncDetails(ProjectId),
    /// Where the selected peer keeps a folder, as typed; `~` is its home.
    SetPeerFolderPath(ProjectId, FolderId, String),

    Prepare(TransferRequest),
    /// Like `Prepare`, but the direction is whichever side has more files
    /// with newer changes; the request's own is ignored.
    PrepareSync(TransferRequest),
    /// Compares several projects with one computer, one after another, for
    /// one preview of them all (`TransferState::Batch`).
    PrepareBatch(BatchRequest),
    /// Runs the preview in `TransferState::Ready`, or the batch's.
    Execute,
    CancelTransfer,
    /// Returns to `TransferState::Idle` after a preview, result or failure.
    DismissTransfer,
    /// Ticks or unticks a line of the open preview, of one project or a
    /// batch. The transfer leaves an unticked line's path as it is, with
    /// everything under it.
    Tick {
        project: ProjectId,
        folder: FolderId,
        rel: String,
        ticked: bool,
    },
    /// Shows a file of the open preview, reading both computers' copies.
    OpenFile(FileAsk),
    /// Closes the file the viewer shows.
    CloseFile,

    /// Project, label, command line.
    AddCommand(ProjectId, String, String),
    /// Like `AddCommand`, and adds it to the shared commands, linked.
    AddSharedCommand(ProjectId, String, String),
    /// Edits a linked command's shared command, and so every command
    /// linked to it.
    EditCommand(ProjectId, CommandId, String, String),
    DeleteCommand(ProjectId, CommandId),
    /// Adds the command to the shared commands and links it.
    ShareCommand(ProjectId, CommandId),
    /// Stops the command following its shared command; it keeps its text.
    UnlinkCommand(ProjectId, CommandId),
    /// Adds the shared command to the project, linked.
    LinkSharedCommand(ProjectId, SharedCommandId),
    /// Adds a separate copy of the shared command to the project.
    CopySharedCommand(ProjectId, SharedCommandId),
    /// Shared command, label, command line.
    EditSharedCommand(SharedCommandId, String, String),
    /// The commands linked to it keep their text and become separate.
    DeleteSharedCommand(SharedCommandId),
    /// The hash of the command text the run sheet showed, or None when the
    /// command ran without one; the core refuses if the stored text no
    /// longer matches either way. Then the value typed for each input, by
    /// variable, which the core checks against the stored text too.
    RunCommand(ProjectId, CommandId, Option<String>, Vec<(String, String)>),
    StopCommand(CommandId),
}

impl Core {
    pub(super) async fn handle(&self, a: Action) -> anyhow::Result<()> {
        match a {
            Action::Rename(name) => self.rename(name).await,
            Action::SetProjectsFolder(p) => self.set_projects_folder(p).await,
            Action::SetTheme(t) => self.set_theme(t).await,
            Action::SetProjectSort(sort) => self.set_project_sort(sort).await,
            Action::SetProjectOrder(order) => self.set_project_order(order).await,
            Action::SetIgnores {
                extra,
                always_include,
                removed_defaults,
            } => {
                self.set_ignores(extra, always_include, removed_defaults)
                    .await
            }
            Action::AddIgnore(pattern) => self.add_ignore(pattern).await,
            Action::OpenLogFolder => self.open_log_folder(),
            Action::CheckForUpdate => {
                self.check_for_update();
                Ok(())
            }
            Action::InstallUpdate => {
                self.install_update();
                Ok(())
            }
            Action::SetWatch { on, every_min } => self.set_watch(on, every_min).await,
            Action::Star(id, on) => self.star(id, on).await,
            Action::CheckChanges(Some(id)) => {
                self.check_soon(id);
                Ok(())
            }
            Action::CheckChanges(None) => {
                self.check_all();
                Ok(())
            }

            Action::SelectPeer(id) => self.select_peer(id).await,
            Action::Pair {
                target,
                requested,
                offered,
            } => {
                self.start_pair(target, requested, offered);
                Ok(())
            }
            Action::ConfirmPairCode(matches) => {
                self.confirm_code(matches);
                Ok(())
            }
            Action::DismissPairing => {
                self.dismiss_pairing();
                Ok(())
            }
            Action::AddByAddress(text) => {
                tokio::spawn(self.clone().add_by_address(text));
                Ok(())
            }
            Action::AnswerPair(answer) => {
                self.answer_pair(answer);
                Ok(())
            }
            Action::DismissPairPrompt => {
                self.dismiss_prompt();
                Ok(())
            }
            Action::Unpair(id) => self.unpair(id).await,
            Action::SetAllows(id, p) => self.set_allows(id, p).await,

            Action::CreateProject { name, folder } => self.create_project(name, folder).await,
            Action::RenameProject(id, name) => self.rename_project(id, name).await,
            Action::SetDescription(id, text) => self.set_description(id, text).await,
            Action::DeleteProject(id) => self.delete_project(id).await,
            Action::AddFolder(id, path) => self.add_folder(id, path).await,
            Action::RemoveFolder(id, f) => self.remove_folder(id, f).await,
            Action::SetFolderPath(id, f, path) => self.set_folder_path(id, f, path).await,
            Action::SetPrimary(id, f) => self.set_primary(id, f).await,
            Action::SyncDetails(id) => self.sync_details(id),
            Action::SetPeerFolderPath(id, f, path) => self.set_peer_folder(id, f, path),

            Action::Prepare(req) => self.prepare(req, false),
            Action::PrepareSync(req) => self.prepare(req, true),
            Action::PrepareBatch(req) => self.prepare_batch(req),
            Action::Execute => self.execute(),
            Action::CancelTransfer => {
                self.cancel_transfer();
                Ok(())
            }
            Action::DismissTransfer => {
                self.dismiss_transfer();
                Ok(())
            }
            Action::Tick {
                project,
                folder,
                rel,
                ticked,
            } => {
                let c = super::transfer_slot::Choice {
                    project,
                    folder,
                    rel,
                    ticked,
                };
                self.choose(c);
                Ok(())
            }
            Action::OpenFile(ask) => {
                self.open_file(ask);
                Ok(())
            }
            Action::CloseFile => {
                self.close_file();
                Ok(())
            }

            Action::AddCommand(p, label, line) => self.add_command(p, label, line).await,
            Action::AddSharedCommand(p, label, line) => {
                self.add_shared_command(p, label, line).await
            }
            Action::EditCommand(p, c, label, line) => self.edit_command(p, c, label, line).await,
            Action::DeleteCommand(p, c) => self.delete_command(p, c).await,
            Action::ShareCommand(p, c) => self.share_command(p, c).await,
            Action::UnlinkCommand(p, c) => self.unlink_command(p, c).await,
            Action::LinkSharedCommand(p, s) => self.link_shared_command(p, s).await,
            Action::CopySharedCommand(p, s) => self.copy_shared_command(p, s).await,
            Action::EditSharedCommand(s, label, line) => {
                self.edit_shared_command(s, label, line).await
            }
            Action::DeleteSharedCommand(s) => self.delete_shared_command(s).await,
            Action::RunCommand(p, c, confirmed, values) => {
                self.run_command(p, c, confirmed, values).await
            }
            Action::StopCommand(c) => {
                self.stop_command(c);
                Ok(())
            }
        }
    }
}
