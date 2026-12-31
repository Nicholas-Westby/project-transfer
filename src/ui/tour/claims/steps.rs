//! What each step of a tour says of the control it points at. A title goes
//! by the claims of its step, and every sentence names its own.

/// Hands every step to the macro `$then`: the control, the name of its
/// recording in `assets/tours`, its title and its sentences.
macro_rules! steps {
    ($then:ident) => { $then! {
        Home = "home", "See what differs" {
            "Home shows which projects differ from the other computer."
                => [HomeShowsWhatDiffers],
            "Find takes you to any project or command, and Inbox holds what other computers send."
                => [FindGoesByName, InboxHoldsWhatComes],
        }
        New = "new", "Start with a folder" {
            "New project starts with a folder on this computer."
                => [NewProjectTakesAFolder],
            "Give the project a name you'll recognize on both computers."
                => [ProjectNameTravels],
        }
        List = "list", "Arrange your projects" {
            "Choose a project in this list to see its folders."
                => [ListOpensProjects],
            "You can drag projects to put your favorites first."
                => [ListTakesDrags],
        }
        Peer = "peer", "Pair the computers" {
            "Open the computer menu and choose Pair another computer."
                => [ComputerMenuLeadsToPairing],
            "Check that both screens show the same pairing code."
                => [BothShowTheCode],
        }
        Settings = "settings", "Choose what to ignore" {
            "In Settings, choose which files to ignore."
                => [SettingsHasTheIgnoreList],
            "You can skip temporary files across all your projects."
                => [IgnoresHoldEverywhere],
        }
        Help = "help", "Get more help" {
            "Help has a searchable guide and a list of every tour."
                => [HelpGuideIsSearched, HelpListsEveryTour],
            "Choose the question mark whenever you need it."
                => [QuestionMarkOpensHelp],
        }

        ProjectName = "folders-name", "Name your project" {
            "Choose the project's name to change it."
                => [ProjectNameIsEdited],
            "Add a description underneath to remind yourself what it's for."
                => [DescriptionUnderTheName],
        }
        Star = "folders-star", "Watch for changes" {
            "Give a project a star to have the app check it for changes, even while its group is out of sight."
                => [StarredIsAlwaysChecked],
        }
        FolderTable = "folders-table", "Match the folders" {
            "Each row matches a folder here with its copy on the other computer."
                => [FolderRowHasBothPlaces],
            "The two can live in different places."
                => [FoldersMayLieApart],
        }
        AddFolder = "folders-add", "Add another folder" {
            "Choose Add folder when a project has files in more than one place."
                => [ProjectTakesMoreFolders],
            "They all move together in each transfer."
                => [TransferTakesEveryFolder],
        }

        Push = "push", "Send changes there" {
            "Push sends your copy to the other computer."
                => [PushSends],
            "Untick any file you want to leave alone."
                => [PushLeavesUnticked],
        }
        Pull = "pull", "Bring changes here" {
            "Pull brings files here."
                => [PullBrings],
            "Look at the list first, for files that would be replaced or deleted on this computer."
                => [PullListsWhatGoes],
        }
        Sync = "sync", "Check the direction" {
            "Sync picks one direction for the whole transfer."
                => [SyncGoesOneWay],
            "Check which way it goes before you continue."
                => [SyncSaysWhichWay],
        }
        Everything = "everything", "Include ignored files" {
            "Send everything includes ignored files for one transfer."
                => [EverythingSendsIgnored, EverythingHoldsOnce],
            "Leave it off to keep your usual exclusions."
                => [IgnoredStaysBehind],
        }
        Details = "details", "Share project details" {
            "Sync details exchanges folder information, descriptions and commands with the other computer."
                => [DetailsGoBothWays],
            "Use it when the files can stay where they are."
                => [DetailsMoveNoFile],
        }

        Counts = "preview-counts", "Read the summary" {
            "Nothing has moved yet."
                => [PreviewMovesNothing],
            "These counts show how many files would be added, changed or removed."
                => [PreviewCounts],
        }
        Lines = "preview-lines", "Leave a file alone" {
            "Untick a line to leave that file as it is this time."
                => [UntickedStaysThisTime],
            "Choose a changed file to compare both copies."
                => [ChangedFileShowsBothCopies],
        }
        Ignore = "preview-ignore", "Skip files every time" {
            "Ignore files leaves out files you never want to transfer."
                => [IgnoreFilesHoldsOn],
            "Explain a path tells you why a file is skipped."
                => [ExplainSaysWhy],
        }
        Go = "preview-go", "Start when you're ready" {
            "This button starts the transfer."
                => [GoStarts],
            "If anything looks wrong, choose Cancel and no files change."
                => [CancelChangesNothing],
        }

        Add = "add", "Save a script" {
            "Choose Add command to save a script you run often."
                => [AddCommandSaves],
            "It runs in the project's primary folder."
                => [RunsInPrimaryFolder],
        }
        Run = "run", "Run a command" {
            "Choose a command's name to run it here, with its output underneath."
                => [NameRunsHere, OwnRunShowsOutput],
            "When another computer runs it, choose the status beside its name to see the output."
                => [OthersRunStaysFolded, StatusShowsOutput],
        }
        History = "history", "Look back at a run" {
            "History keeps the output of runs since the app started."
                => [HistoryKeepsOutput],
            "Open it to see what a command printed earlier."
                => [HistoryShowsEarlierRuns],
        }
        Organize = "organize", "Group related tasks" {
            "Organize lets you group related commands."
                => [OrganizeMakesGroups],
            "Put your most frequent tasks together and move that group to the top."
                => [GroupsMoveToTheTop],
        }
        Search = "search", "Find a command" {
            "Type into the Search commands field to narrow the list."
                => [SearchNarrows],
            "Press Enter to go to the first command it finds."
                => [EnterGoesToTheFirst],
        }
        Compact = "compact", "Show names only" {
            "Turn on Compact to show just the names."
                => [CompactShowsNames],
            "Choose a name to see the command and its controls."
                => [CompactNameOpens],
        }

        Kinds = "command-kinds", "Choose a kind" {
            "Write a new command or pick one that's built in."
                => [KindsAreNewOrBuiltIn],
            "A chain runs several commands one after another."
                => [ChainRunsInTurn],
        }
        Script = "command-script", "Write the script" {
            "Type the script as you would in a terminal."
                => [ScriptIsTheShells],
            "All of its lines run together in the project's primary folder."
                => [LinesRunAsOneScript, RunsInPrimaryFolder],
        }
        Inputs = "command-inputs", "Ask for a value" {
            "A command can ask for a value each time it runs."
                => [InputsAreAskedEachTime],
            "This note shows how to write that in your script."
                => [NoteShowsHowToAsk],
        }
        Share = "command-share", "Use it elsewhere" {
            "Share a command to use it in other projects too."
                => [SharedCommandIsOffered],
            "Linked copies all change when you edit one of them."
                => [LinkedCopiesChangeTogether],
        }
        Remote = "command-remote", "Let another computer run it" {
            "To let a paired computer run this command here, tick its box."
                => [TickedComputerRuns],
            "You can ask to approve each run."
                => [EachRunCanNeedApproval],
        }

        Nearby = "computers-nearby", "Pair a computer" {
            "Open Project Transfer on your other computer and it shows up here."
                => [FoundComputersShow],
            "Choose Pair, then compare the code on both screens."
                => [PairStarts, BothShowTheCode],
        }
        Address = "computers-address", "Add one by address" {
            "If a computer isn't listed, type its address here."
                => [AddressReaches],
            "You can find the address in its Settings."
                => [SettingsShowTheAddress],
        }
        Allow = "computers-allow", "Let it push or pull" {
            "These boxes let a paired computer push or pull your projects."
                => [BoxesLetPushAndPull],
            "A push can replace or delete your files, and a pull only reads them."
                => [PushReplacesAndDeletes, PullOnlyReads],
        }

        Tabs = "settings-tabs", "Find your way" {
            "The tabs are General, Ignore list and Advanced."
                => [SettingsAreOnThreeTabs],
            "The search field finds a setting on any of them."
                => [SettingsSearchCoversAll],
        }
        ProjectsFolder = "settings-folder", "Choose where projects go" {
            "This is where projects from your other computers usually go."
                => [ArrivalsGoToProjectsFolder],
            "Choose another folder if you keep your work somewhere else."
                => [ProjectsFolderChanges],
        }
        Look = "settings-look", "Make it comfortable" {
            "Pick the theme and text size that suit you."
                => [ThemeAndTextSizeAreChosen],
            "These changes show right away."
                => [LookShowsAtOnce],
        }
        Checks = "settings-checks", "Check for changes" {
            "The app can look for changes in the projects you see, and in those with a star."
                => [ShownProjectsAreChecked, StarredIsAlwaysChecked],
            "Choose how often it checks."
                => [ChecksComeAsOftenAsSet],
        }
        Save = "settings-save", "Save your changes" {
            "Choose Save settings to keep your other changes."
                => [SaveKeepsChanges],
            "Cancel closes Settings without saving them."
                => [CancelDropsChanges],
        }

        NoteText = "note-text", "Write a note" {
            "Type or paste something you need for a while."
                => [NoteTakesText],
            "Notes stay in memory and are gone when you quit."
                => [NotesStayInMemory, NotesGoWithTheApp],
        }
        NoteSave = "note-save", "Keep it handy" {
            "Save note adds it to your list, so you can open it again."
                => [SavedNoteReopens],
            "Copy text puts all of it on the clipboard."
                => [CopyTextTakesAll],
        }
        NoteSend = "note-send", "Send a copy" {
            "Choose a paired computer and send it a copy."
                => [NoteCopyArrives],
            "Your own note stays here."
                => [SentNoteStays],
        }
    } };
}
pub(crate) use steps;
