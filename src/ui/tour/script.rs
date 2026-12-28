//! What each tour says and points at. The words are recorded ahead of
//! time (`tts/tours.json`): an id there is a file name here.

use crate::narration::Clip;

/// A tour. Each is of the window itself or of one sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) enum Topic {
    Projects,
    Folders,
    Transfers,
    Preview,
    Commands,
    Editor,
    Computers,
    Settings,
    Scratchpad,
}

impl Topic {
    /// Every tour, in the order Help lists them.
    pub const ALL: [Topic; 9] = [
        Topic::Projects,
        Topic::Computers,
        Topic::Folders,
        Topic::Transfers,
        Topic::Preview,
        Topic::Commands,
        Topic::Editor,
        Topic::Scratchpad,
        Topic::Settings,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Projects => "Projects",
            Self::Folders => "Folders",
            Self::Transfers => "Transfers",
            Self::Preview => "Preview",
            Self::Commands => "Commands",
            Self::Editor => "Writing a command",
            Self::Computers => "Computers",
            Self::Settings => "Settings",
            Self::Scratchpad => "Scratchpad",
        }
    }

    /// What Help says it is about.
    pub fn about(self) -> &'static str {
        match self {
            Self::Projects => "Add a project, pair a computer and find your way around.",
            Self::Folders => "Name a project, add folders and see where they are.",
            Self::Transfers => "Pull, push or sync a project.",
            Self::Preview => "Check what a transfer would change before it starts.",
            Self::Commands => "Run saved commands, and find and group them.",
            Self::Editor => "Write a command, share it and let others run it.",
            Self::Computers => "Pair a computer and choose what it may do.",
            Self::Settings => "Choose a theme, your Projects folder and more.",
            Self::Scratchpad => "Keep notes and send them to another computer.",
        }
    }

    /// Whether it is of a sheet, and not of the window itself.
    pub fn of_a_sheet(self) -> bool {
        !matches!(
            self,
            Self::Projects | Self::Folders | Self::Transfers | Self::Commands
        )
    }

    /// Whether it is of the project that shows.
    pub fn of_a_project(self) -> bool {
        use Topic::*;
        matches!(self, Folders | Transfers | Commands | Editor)
    }

    pub fn steps(self) -> &'static [Target] {
        use Target::*;
        match self {
            Self::Projects => &[Home, New, List, Peer, Settings, Help],
            Self::Folders => &[ProjectName, Star, FolderTable, AddFolder],
            Self::Transfers => &[Push, Pull, Sync, Everything, Details],
            Self::Preview => &[Counts, Lines, Ignore, Go],
            Self::Commands => &[Add, Run, History, Organize, Search, Compact],
            Self::Editor => &[Kinds, Script, Inputs, Share, Remote],
            Self::Computers => &[Nearby, Address, Allow],
            Self::Settings => &[Tabs, ProjectsFolder, Look, Checks, Save],
            Self::Scratchpad => &[NoteText, NoteSave, NoteSend],
        }
    }
}

/// The steps of `topic` whose controls are among those `seen`.
pub(super) fn seen(topic: Topic, seen: u64) -> impl Iterator<Item = Target> {
    let steps = topic.steps().iter().copied();
    steps.filter(move |t| seen & (1 << *t as u64) != 0)
}

pub(super) struct Step {
    pub title: &'static str,
    pub clip: Clip,
}

/// Every control a tour points at, with its recording and its title.
macro_rules! targets {
    ($($target:ident = $name:literal, $title:literal;)*) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(in crate::ui) enum Target {
            $($target,)*
        }

        impl Target {
            pub(super) fn step(self) -> Step {
                match self {
                    $(Self::$target => Step {
                        title: $title,
                        clip: Clip::new(
                            include_bytes!(concat!("../../../assets/tours/", $name, ".opus")),
                            include_str!(concat!("../../../assets/tours/", $name, ".json")),
                        ),
                    },)*
                }
            }
        }
    };
}

targets! {
    Home = "home", "See what differs";
    New = "new", "Start with a folder";
    List = "list", "Arrange your projects";
    Peer = "peer", "Pair the computers";
    Settings = "settings", "Choose what to ignore";
    Help = "help", "Get more help";
    ProjectName = "folders-name", "Name your project";
    Star = "folders-star", "Watch for changes";
    FolderTable = "folders-table", "Match the folders";
    AddFolder = "folders-add", "Add another folder";
    Pull = "pull", "Bring changes here";
    Push = "push", "Send changes there";
    Sync = "sync", "Check the direction";
    Everything = "everything", "Include ignored files";
    Details = "details", "Share project details";
    Counts = "preview-counts", "Read the summary";
    Lines = "preview-lines", "Leave a file alone";
    Ignore = "preview-ignore", "Skip files every time";
    Go = "preview-go", "Start when you're ready";
    Add = "add", "Save a script";
    Run = "run", "Run a command";
    History = "history", "Look back at a run";
    Organize = "organize", "Group related tasks";
    Search = "search", "Find a command";
    Compact = "compact", "Show names only";
    Kinds = "command-kinds", "Choose a kind";
    Script = "command-script", "Write the script";
    Inputs = "command-inputs", "Ask for a value";
    Share = "command-share", "Use it elsewhere";
    Remote = "command-remote", "Let another computer run it";
    Nearby = "computers-nearby", "Pair a computer";
    Address = "computers-address", "Add one by address";
    Allow = "computers-allow", "Choose what it may do";
    Tabs = "settings-tabs", "Find your way";
    ProjectsFolder = "settings-folder", "Choose where projects go";
    Look = "settings-look", "Make it comfortable";
    Checks = "settings-checks", "Check for changes";
    Save = "settings-save", "Save your changes";
    NoteText = "note-text", "Write a note";
    NoteSave = "note-save", "Keep it handy";
    NoteSend = "note-send", "Send a copy";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_step_is_in_one_tour_and_its_caption_fits_its_recording() {
        let mut met = Vec::new();
        for topic in Topic::ALL {
            for target in topic.steps() {
                assert!(!met.contains(target), "{target:?} is in two tours");
                met.push(*target);
                let clip = target.step().clip;
                let mut last = 0.;
                let mut words = vec![];
                for w in &clip.caption.words {
                    assert!(
                        last <= w.s && w.s < w.e && w.e <= clip.duration(),
                        "{target:?} {}",
                        w.w
                    );
                    last = w.e;
                    words.push(w.w.as_str());
                }
                assert_eq!(words.join(" "), clip.caption.script);
            }
        }
        // Each is a bit in what a frame has seen.
        assert!(met.len() <= 64);
    }
}
