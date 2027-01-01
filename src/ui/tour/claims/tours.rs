//! The tours, what Help says each is about, and what is said of all of them
//! before one starts.

use super::{Claim, Said, Target};

/// Every tour with its name, what Help says of it and its steps.
macro_rules! tours {
    ($($tour:ident = $name:literal {
        $about:literal $(=> [$($claim:ident),* $(,)?])?
    } [$($step:ident),+ $(,)?])+) => {
        /// A tour. Each is of the window itself or of one sheet.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Topic {
            $($tour,)+
        }

        impl Topic {
            /// Every tour, in the order Help lists them.
            pub const ALL: &[Topic] = &[$(Topic::$tour),+];

            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$tour => $name,)+
                }
            }

            /// What Help says it is about.
            pub const fn about(self) -> &'static Said {
                match self {
                    $(Self::$tour => &said!($about $(=> [$($claim),*])?),)+
                }
            }

            pub const fn steps(self) -> &'static [Target] {
                match self {
                    $(Self::$tour => &[$(Target::$step),+],)+
                }
            }
        }
    };
}

tours! {
    Projects = "Projects" {
        "Add a project, pair a computer and find your way around."
            => [NewProjectTakesAFolder, ComputerMenuLeadsToPairing, FindGoesByName]
    } [Home, New, List, Peer, Settings, Help]

    Computers = "Computers" {
        "Pair a computer and let it push or pull."
            => [PairStarts, BoxesLetPushAndPull]
    } [Nearby, Address, Allow]

    Folders = "Folders" {
        "Name a project, add folders and see where they are."
            => [ProjectNameIsEdited, ProjectTakesMoreFolders, FolderRowHasBothPlaces]
    } [ProjectName, Star, FolderTable, AddFolder]

    Transfers = "Transfers" {
        "Pull, push or sync a project."
            => [PullBrings, PushSends, SyncGoesOneWay]
    } [Push, Pull, Sync, Everything, Details]

    Preview = "Preview" {
        "Check what a transfer would change before it starts."
            => [PreviewMovesNothing, PreviewCounts]
    } [Counts, Lines, Ignore, Go]

    Commands = "Commands" {
        "Run saved commands, and find and group them."
            => [NameRunsHere, SearchNarrows, OrganizeMakesGroups]
    } [Add, Run, History, Organize, Search, Compact]

    Editor = "Writing a command" {
        "Write a command, share it and let others run it."
            => [AddCommandSaves, SharedCommandIsOffered, TickedComputerRuns]
    } [Kinds, Script, Inputs, Share, Remote]

    Scratchpad = "Scratchpad" {
        "Keep notes and send them to another computer."
            => [SavedNoteReopens, NoteCopyArrives]
    } [NoteText, NoteSave, NoteSend]

    Settings = "Settings" {
        "Choose a theme, your Projects folder and more."
            => [ThemeAndTextSizeAreChosen, ProjectsFolderChanges, SettingsAreOnThreeTabs]
    } [Tabs, ProjectsFolder, Look, Checks, Save]
}

/// What the player says before a tour starts.
pub const START: &Said = &said!(
    "Listen or read along. The tour only points things out. It runs no commands and changes none \
     of your files." => [StepsCanBeRead, TourOnlyPoints]
);

/// What Help says of the highlights.
pub const FILM: &Said = &said!(
    "A short film of two computers at work together, with sample projects. Watch it with \
     narration or read along." => [FilmPlaysThrough]
);

/// What Help says over its list of tours.
pub const LIST: &Said = &said!(
    "A tour points at a few controls and says what each is for. Listen or read along. You'll find \
     the same tours under Tour in the window."
        => [TourOnlyPoints, StepsCanBeRead, ToursAreInTheWindow]
);

/// What Help says where the tour of a preview would have its Start: only a
/// transfer opens one.
pub const IN_A_PREVIEW: &Said = &said!("Choose Tour in a preview." => [ToursAreInTheWindow]);
