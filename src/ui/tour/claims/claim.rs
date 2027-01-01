//! What the tours claim of the app: each line says what is held true. The
//! test of the same name fails once it no longer is.

/// The claims, and all of them in one list.
macro_rules! claims {
    ($($(#[$held:meta])+ $claim:ident,)+) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Claim {
            $($(#[$held])+ $claim,)+
        }

        impl Claim {
            pub const ALL: &[Claim] = &[$(Claim::$claim),+];

            /// What the build says of one that no text of a tour stands on.
            pub const fn unused(self) -> &'static str {
                match self {
                    $(Self::$claim => concat!(
                        "No tour says what the claim ",
                        stringify!($claim),
                        " holds true. Remove it and its test."
                    ),)+
                }
            }
        }
    };
}

claims! {
    // The window.
    /// Home names what the last check found: a project whose copies differ
    /// says so, one that matches is told as matching.
    HomeShowsWhatDiffers,
    /// A project's or a command's name typed into Find opens the project it
    /// is of, and runs nothing.
    FindGoesByName,
    /// A note, a message and a push from another computer are in Inbox.
    InboxHoldsWhatComes,
    /// New project asks for a folder on this computer first, and the project
    /// is made of it.
    NewProjectTakesAFolder,
    /// The name a project gets here is its name on the other computer.
    ProjectNameTravels,
    /// Choosing a project in the list shows its folders.
    ListOpensProjects,
    /// A project dragged to the top of the list stays there.
    ListTakesDrags,
    /// Pair another computer… in the menu of computers leads to the sheet
    /// that pairs one.
    ComputerMenuLeadsToPairing,
    /// While two computers pair, the windows of both show the same code.
    BothShowTheCode,
    /// Settings, from the window's bar, has a list of the files to ignore.
    SettingsHasTheIgnoreList,
    /// A pattern saved in Settings leaves matching files out of transfers of
    /// every project.
    IgnoresHoldEverywhere,
    /// The question mark in the window's bar opens Help.
    QuestionMarkOpensHelp,
    /// The project guide is in Help, and a word typed there leaves the parts
    /// of it that have the word.
    HelpGuideIsSearched,
    /// Help lists every tour there is.
    HelpListsEveryTour,
    /// While a tour is open nothing under it can be pressed: no command
    /// runs and nothing changes.
    TourOnlyPoints,
    /// What a step says shows as text while its recording plays, and as long
    /// with the voice off.
    StepsCanBeRead,
    /// What Help lists is offered in the window too, by a Tour button where
    /// each tour is of.
    ToursAreInTheWindow,
    /// The highlights play their scenes to the end by themselves, each with
    /// its words, over a window that has no project, and change nothing.
    FilmPlaysThrough,

    // A project's page.
    /// Choosing a project's name turns it into a field, and what is typed
    /// there is its new name.
    ProjectNameIsEdited,
    /// The project's description is typed right under its name, and kept.
    DescriptionUnderTheName,
    /// A project with a star is checked for changes while a group that
    /// doesn't have it shows. One without isn't.
    StarredIsAlwaysChecked,
    /// A row of the folder table has where the folder is on this computer and
    /// where it is on the other one.
    FolderRowHasBothPlaces,
    /// The copies of a folder have places of their own on the two computers,
    /// under other names too, and a transfer goes between those.
    FoldersMayLieApart,
    /// Add folder makes another folder a part of the project.
    ProjectTakesMoreFolders,
    /// One transfer takes the files of every folder of the project.
    TransferTakesEveryFolder,

    // Transfers.
    /// After a push the other computer has this computer's copy.
    PushSends,
    /// A file unticked in a push stays as it is on the other computer.
    PushLeavesUnticked,
    /// After a pull this computer has the other one's copy.
    PullBrings,
    /// Before a pull changes anything, its list names each file that it would
    /// replace or delete on this computer.
    PullListsWhatGoes,
    /// Sync makes one push or one pull, also where both computers have
    /// changes.
    SyncGoesOneWay,
    /// Before Sync changes anything it says which way it goes.
    SyncSaysWhichWay,
    /// With Send everything ticked, ignored files go too.
    EverythingSendsIgnored,
    /// Send everything is unticked again once its transfer is over.
    EverythingHoldsOnce,
    /// Without Send everything, ignored files stay behind.
    IgnoredStaysBehind,
    /// Sync details gives each of the two computers what the other one has of
    /// the project's folders and commands, and the newer description. Chains
    /// and commands that other computers may run stay where they are.
    DetailsGoBothWays,
    /// Sync details moves no file, either way.
    DetailsMoveNoFile,

    // A preview.
    /// While a preview is open the files of both computers are as they were.
    PreviewMovesNothing,
    /// The counts of a preview are how many files its transfer then adds,
    /// changes and removes.
    PreviewCounts,
    /// A file whose line is unticked stays as it is, and the next preview has
    /// it again.
    UntickedStaysThisTime,
    /// Choosing a changed file in a preview shows both of its copies.
    ChangedFileShowsBothCopies,
    /// What Ignore files leaves out stays out of later transfers.
    IgnoreFilesHoldsOn,
    /// Explain a path names the rule that a file is skipped by.
    ExplainSaysWhy,
    /// The button at the end of a preview starts its transfer.
    GoStarts,
    /// After Cancel in a preview no file of either computer has changed.
    CancelChangesNothing,

    // Commands.
    /// Add command saves a script, which is then a row of the project's
    /// commands.
    AddCommandSaves,
    /// A command runs in the primary folder of its project, also once that
    /// is another one.
    RunsInPrimaryFolder,
    /// Choosing a command's name runs it on this computer.
    NameRunsHere,
    /// What a run prints that was started in this window shows under its row
    /// while it runs.
    OwnRunShowsOutput,
    /// The output of a run that another computer started doesn't open by
    /// itself: the row says that it runs, and for whom.
    OthersRunStaysFolded,
    /// Choosing the status in a command's row shows what the run printed.
    StatusShowsOutput,
    /// The history has what the last 512 runs printed since the app was
    /// started, 50 of a command at most and as long as they fit in its 16 MiB.
    /// It has nothing from before.
    HistoryKeepsOutput,
    /// History shows what an earlier run printed, also after later runs.
    HistoryShowsEarlierRuns,
    /// In Organize commands can be put into a group, which the list then has.
    OrganizeMakesGroups,
    /// In Organize a group can be moved to the top, where the list then has
    /// it.
    GroupsMoveToTheTop,
    /// What is typed into Search commands leaves the commands that have it in
    /// their name, their description or their group.
    SearchNarrows,
    /// Enter in Search commands moves the keyboard to the first command found
    /// and runs nothing.
    EnterGoesToTheFirst,
    /// In the compact view the list has the commands' names without scripts
    /// and buttons.
    CompactShowsNames,
    /// Choosing a name in the compact view shows the command's script and its
    /// buttons under it.
    CompactNameOpens,

    // A command's sheet.
    /// Add command makes a new command or takes a built-in one.
    KindsAreNewOrBuiltIn,
    /// A chain runs its commands in order, each once the one before it has
    /// ended.
    ChainRunsInTurn,
    /// A script is run by a shell, as in a terminal: its pipes and variables
    /// work.
    ScriptIsTheShells,
    /// The lines of a script run as one: a later line runs in the folder that
    /// an earlier one went to.
    LinesRunAsOneScript,
    /// A command whose script names an input asks for its value before each
    /// run, and the run gets what was typed.
    InputsAreAskedEachTime,
    /// The example in the note under the script, typed into it, makes the
    /// command ask for a value.
    NoteShowsHowToAsk,
    /// A command that is shared can be added to other projects.
    SharedCommandIsOffered,
    /// Linked copies of a shared command all have what was changed in one of
    /// them.
    LinkedCopiesChangeTogether,
    /// A ticked computer can run the command, which runs on this computer,
    /// and one that isn't ticked is refused when it asks to.
    TickedComputerRuns,
    /// With approval required, each run another computer asks for waits for a
    /// yes here.
    EachRunCanNeedApproval,

    // Computers.
    /// A computer that was found on the network is listed with a Pair button.
    FoundComputersShow,
    /// Pair starts pairing with that computer, which then asks its user.
    PairStarts,
    /// A computer that isn't listed is found by its address.
    AddressReaches,
    /// Settings shows the address at which this computer is reached.
    SettingsShowTheAddress,
    /// Ticking the box for pushes lets a paired computer push to this one,
    /// and unticking it takes that away. The box for pulls does the same for
    /// pulls.
    BoxesLetPushAndPull,
    /// A push from another computer replaces files here that differ and
    /// deletes those that are gone there.
    PushReplacesAndDeletes,
    /// A pull by another computer changes no file here.
    PullOnlyReads,

    // Settings.
    /// Settings has the tabs General, Ignore list and Advanced, and shows
    /// what is on the chosen one.
    SettingsAreOnThreeTabs,
    /// The search in Settings finds settings of every tab from any of them.
    SettingsSearchCoversAll,
    /// A project that is new to this computer comes into its Projects folder,
    /// unless it lies under the home of the other computer's user and outside
    /// the Projects folder there: then it comes to the same place under this
    /// user's home, where that is free.
    ArrivalsGoToProjectsFolder,
    /// Another Projects folder can be chosen, and what would have come into
    /// the old one then comes into that one.
    ProjectsFolderChanges,
    /// A theme and a text size can be chosen in Settings.
    ThemeAndTextSizeAreChosen,
    /// Both change the window at once, without Save settings.
    LookShowsAtOnce,
    /// The projects of the group that shows are checked for changes.
    ShownProjectsAreChecked,
    /// The next check comes after the time chosen in Settings.
    ChecksComeAsOftenAsSet,
    /// Save settings keeps what was changed there.
    SaveKeepsChanges,
    /// Cancel closes Settings and keeps nothing that was changed there.
    CancelDropsChanges,

    // The scratchpad.
    /// The field for a note's text takes what is typed and what is pasted.
    NoteTakesText,
    /// The text of a note is in no file of the app.
    NotesStayInMemory,
    /// After the app quits and starts again its notes are gone.
    NotesGoWithTheApp,
    /// A saved note is in the list of notes, and opens again from there.
    SavedNoteReopens,
    /// Copy text puts the whole text of a note on the clipboard.
    CopyTextTakesAll,
    /// A copy of a note comes to the paired computer it is sent to.
    NoteCopyArrives,
    /// The note here stays as it was once a copy is sent.
    SentNoteStays,
}
