//! Everything the UI can ask for. `handle.rs` says where each request goes.

use super::ChainEdit;
use crate::command_text::CommandText;
use crate::discovery::Discovered;
use crate::input_types::CustomType;
use crate::model::{
    CommandId, FolderId, InstanceId, ListWidth, Permissions, ProjectId, ProjectSort,
    SharedCommandId, TextSize, ThemeChoice,
};
use crate::protocol::RunOf;
use crate::secrets::{Secret, SecretId};
use crate::transfer::seen::Seen;
use crate::transfer::{BatchRequest, TransferRequest};
use crate::viewer::FileAsk;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    RunConfiguration(
        ProjectId,
        CommandId,
        crate::backup::Operation,
        PathBuf,
        bool,
    ),
    Backup(PathBuf, bool),
    Restore(PathBuf, bool),
    ConfigurationCommand(
        ProjectId,
        Option<CommandId>,
        crate::backup::Operation,
        String,
    ),
    /// Adds a continuous push or pull to a project, or changes the one with
    /// this id, with its description.
    ContinuousCommand(
        ProjectId,
        Option<CommandId>,
        crate::remote_commands::Continuous,
        String,
    ),
    /// Turns one on. `StopCommand` ends it.
    RunContinuous(ProjectId, CommandId),
    /// Ends one that another computer has on with this one, by its id.
    StopTheirs(uuid::Uuid),
    Rename(String),
    SetProjectsFolder(PathBuf),
    SetTheme(ThemeChoice),
    SetRecovery(crate::recovery::Preferences),
    ShowRecovery,
    /// Paths in a folder for the text typed so far, under the ID the
    /// answer comes back with.
    SuggestPaths(uuid::Uuid, PathBuf, String),
    ExplainPath(Box<crate::ignore_rules::explain::Query>),
    ClearRecovery,
    RecoverFile(u64, Option<PathBuf>),
    /// Whether other programs on this computer can use the control API.
    SetControlApi(bool),
    /// Whether the control API pushes and pulls projects for a program.
    SetControlTransfers(bool),
    ClearHistory(ProjectId, crate::model::groups::Row),
    SetRemoteTimeout(crate::model::RemoteTimeout),
    /// How the project list is sorted.
    SetProjectSort(ProjectSort),
    SetListWidth(ListWidth),
    /// The text size, from Settings or as the zoom keys left it.
    SetTextSize(TextSize),
    /// Whether long lines of two copies go on in the next row.
    WrapLines(bool),
    /// The project list as dragged into a new order, which also sorts it
    /// that way.
    SetProjectOrder(Vec<ProjectId>),
    /// A change of the project list's groups, or of the one it shows.
    GroupProjects(crate::model::project_groups::GroupEdit),
    OrderCommands(ProjectId, crate::model::groups::CommandOrder),
    /// Folds what it says of the list of a project's commands, or opens it.
    FoldCommands(ProjectId, crate::model::groups::Fold, bool),
    /// Whether the lists of commands show them in full or by name.
    SetCommandView(crate::model::CommandView),
    SetIgnores {
        extra: Vec<String>,
        conditional: Vec<crate::ignore_rules::Conditional>,
        always_include: Vec<String>,
        removed_defaults: Vec<String>,
    },
    /// The types of input made on this computer, as they are from now on.
    /// A command that uses one of them follows it.
    SetInputTypes(Vec<CustomType>),
    /// Adds a shared secret or changes the one with its id. With a list of
    /// commands, those get it from now on and no others.
    SaveSecret(Secret, Option<Vec<(ProjectId, CommandId)>>),
    /// Takes it off every command too.
    DeleteSecret(SecretId),
    /// Adds one pattern to the ignore list, or turns a default back on, and
    /// compares an open preview again so it shows the difference.
    AddIgnore {
        project: Option<ProjectId>,
        pattern: String,
        alongside: Option<String>,
    },
    SetProjectIgnores(ProjectId, crate::ignore_rules::ProjectIgnores),
    OpenLogFolder,
    RevealFolder(ProjectId, FolderId),
    /// Asks GitHub whether there is a newer version (`UiState::update`).
    CheckForUpdate,
    /// Downloads and installs the newer version on offer. The installer
    /// closes this copy once it has built it and opens the new one.
    InstallUpdate,
    /// Whether projects are checked for changes, how many minutes apart,
    /// and whether that is every one of the group the list shows or the
    /// starred ones alone.
    SetWatch {
        on: bool,
        every_min: u32,
        shown_group: bool,
    },
    /// Stars a project, so it is checked for changes whichever group the
    /// list shows, or takes the star away.
    Star(ProjectId, bool),
    /// Checks a project for changes now, or with None every one that checks
    /// cover (`InstanceSettings::checks`).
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
    /// Gives this computer's user more time to answer the pairing waiting
    /// for them.
    MorePairTime,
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
    /// Starts a push or pull from a list of files its user had in front of
    /// them. It runs without a preview only if it would do just that;
    /// otherwise the preview shows (`transfer::seen`).
    Transfer(TransferRequest, Seen),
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
    /// `Tick` for several lines of a project, each its folder and path.
    TickLines {
        project: ProjectId,
        lines: Vec<(FolderId, String)>,
        ticked: bool,
    },
    /// Shows a file of the open preview or of a project's page, reading both
    /// computers' copies.
    OpenFile(FileAsk),
    /// Closes the file the viewer shows.
    CloseFile,

    AddCommand(ProjectId, CommandText),
    /// Like `AddCommand`, and lets these paired computers run it here from
    /// the start, as `AllowRemoteRuns` does.
    AddCommandFor(ProjectId, CommandText, Vec<InstanceId>, bool),
    /// Save the text and its remote policy together. Nobody can request
    /// the new script under its previous permissions.
    EditRemote(ProjectId, CommandId, CommandText, Vec<InstanceId>, bool),
    AnswerRun(uuid::Uuid, bool),
    /// Like `AddCommand`, and adds it to the shared commands, linked.
    AddSharedCommand(ProjectId, CommandText),
    AddSharedFor(ProjectId, CommandText, Vec<InstanceId>, bool),
    /// Edits a linked command's shared command, and so every command
    /// linked to it.
    EditCommand(ProjectId, CommandId, CommandText),
    DeleteCommand(ProjectId, CommandId),
    /// Adds a chain or changes one, with the computers that may run it.
    SaveChain(Box<ChainEdit>),
    /// With the hash of the chain as the sheet showed it (`Chain::review`),
    /// and what was given for each of its commands, in order.
    RunChain(ProjectId, CommandId, String, Vec<crate::chain::Args>),
    /// Adds the command to the shared commands and links it.
    ShareCommand(ProjectId, CommandId),
    /// Stops the command following its shared command; it keeps its text.
    UnlinkCommand(ProjectId, CommandId),
    /// Adds the shared command to the project, linked.
    LinkSharedCommand(ProjectId, SharedCommandId),
    /// Adds a separate copy of the shared command to the project.
    CopySharedCommand(ProjectId, SharedCommandId),
    EditSharedCommand(SharedCommandId, CommandText),
    /// The commands linked to it keep their text and become separate.
    DeleteSharedCommand(SharedCommandId),
    /// The hash of the command text the run sheet showed, or None when the
    /// command ran without one; the core refuses if the stored text no
    /// longer matches either way. Then the value typed for each input, by
    /// variable, which the core checks against the stored text too, and
    /// the files chosen for each input that takes files, by their full
    /// paths, which the command gets copies of.
    RunCommand(
        ProjectId,
        CommandId,
        Option<String>,
        Vec<(String, String)>,
        Vec<(String, Vec<PathBuf>)>,
    ),
    StopCommand(CommandId),
    /// Which paired computers may ask to run the command here, keeping
    /// its existing approval policy. None takes that
    /// back. From the first one on, the command stays on this computer.
    AllowRemoteRuns(ProjectId, CommandId, Vec<InstanceId>),
    /// Ends that: no computer runs the command here, and transfers send
    /// it again.
    LetCommandTravel(ProjectId, CommandId),
    /// Which paired computers may copy the project's files from this one
    /// through Pull files, the built-in command, whatever else they may
    /// do here. Adds the command to a project that doesn't have it yet.
    LetPullFiles(ProjectId, Vec<InstanceId>),
    ConfigureFiles(ProjectId, bool, super::FileGrant),
    ConfigureCompare(ProjectId, super::FileGrant),
    ConfigureStatus(ProjectId, super::FileGrant),
    /// Adds Environment, which its user can run too, or changes for whom
    /// else it runs.
    ConfigureEnvironment(ProjectId, super::FileGrant),
    LetPushFiles(ProjectId, Vec<InstanceId>),
    /// Runs a command another computer keeps for this one, there.
    RunRemote {
        peer: InstanceId,
        run: RunOf,
        /// The files chosen for each input that takes them, named as in
        /// `run`, by their full paths here.
        files: Vec<(String, Vec<PathBuf>)>,
    },
    /// Stops this computer's run of that command on that computer.
    StopRemote(InstanceId, ProjectId, CommandId),
    /// Accepts or rejects what a paired computer proposed (`proposals`).
    Proposal(crate::proposals::Decide),
    /// Whether paired computers may propose commands.
    SetTakeProposals(bool),
    /// How this computer's user likes proposed commands to be made.
    SetProposalPreferences(String),
    /// Whether the app makes sounds: false mutes them all.
    SetSounds(bool),
    /// Which sounds it makes while its user works in another window.
    SetAwaySounds(crate::model::AwaySounds),
    Scratchpad(uuid::Uuid, crate::scratchpad::Change),
    /// Stops sending the files of the note that was asked for by this id.
    StopNote(uuid::Uuid),
    /// Shows the folder with what came with a note.
    ShowNoteFiles(uuid::Uuid),
    SetReceiveNotes(bool),
    /// Whether the window offers its tours.
    SetTours(bool),
    SetNotifications(crate::notifications::Preferences),
    PreviewNotification(crate::notifications::Sound, crate::notifications::Kind),
    /// Takes transfers that arrived off the inbox.
    DismissArrivals(Vec<uuid::Uuid>),
    /// Dismiss only items seen in the snapshot the user acted on.
    DismissNotifications(Vec<uuid::Uuid>),
}
