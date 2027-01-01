//! Search the same paragraphs that Help displays. The guide also gives
//! common names for features people may not know by their menu labels.
use super::preview_view::ticks;
use super::theme::{self, Palette};
use super::{command_search::matches, help::Asked, help_keys, said, widgets};
use crate::control::help::{Info, instructions};
use crate::core::{ControlState, UiState};
use egui::{Frame, Label, Margin, Ui};

const RECOVER: &str = "Recover files after a transfer";
const TOURS: &str = "Tours";
/// What the guide says of the tours while they are hidden.
const NO_TOURS: &str = "Tours point out the controls by voice and in captions. They are hidden on this computer. To see them again, tick Show tours in Settings → Advanced.";
const GUIDE: &[(&str, &str, &str)] = &[
    (
        RECOVER,
        "rollback roll back undo revert deleted overwrite history",
        "On the computer that received the transfer, open Settings → Advanced → Recovery history. Search by project or file and choose a saved version. Restore puts it back in its original folder, adding (recovered) if the name is taken. Save copy lets you choose another folder. Recovery works one file at a time. It cannot undo an entire transfer or remove newly added files. Older versions expire at the size limit under File recovery.",
    ),
    (
        "Pair computers",
        "network address discovery",
        "Run Project Transfer on both computers. Open the menu at the top of the window, choose the other computer and pair it. If it isn't listed, choose Pair another computer… and add it by the address that Settings shows on that computer.",
    ),
    (
        TOURS,
        "walkthrough voice narration captions spoken learn start introduction hide disable turn off video film highlights watch welcome",
        "Choose Tour beside a heading, or at the bottom of Settings, Computers, Scratchpad, Add command or a transfer preview, to have the controls there pointed out by voice and in captions. A tour runs no commands and changes none of your files. Mute turns off the voice. Options sets the speed, a pause after each step and reduced motion. Help lists every tour under Tours, below a short film of two computers at work together. To hide the Tour buttons and that list, untick Show tours in Settings → Advanced.",
    ),
    (
        "Projects and folders",
        "finder explorer reveal file manager right-click context menu",
        "Choose New project and pick a folder. Use Add folder for additional folders. Right-click a project to show any of its folders in the file manager. Open the … menu on a folder row to show it in the file manager, change its location or make it the primary folder for commands.",
    ),
    (
        "Home and what differs",
        "overview dashboard status changed files cards out of date check star violet cyan square circle diff compare view",
        "Home shows how each project of the group you show stands with the other computer. A project's page lists the files that changed on each: a violet square is this computer, a cyan circle the other one. Choose Diff beside a file to see what changed in it, or View for one that is new or was removed, and Next file to go through the list. Untick what should stay and push or pull right there. That runs without a preview while the list is up to date and shows every file, and the bottom of the window says what it did. Otherwise the preview opens first. For a file that changed on both, you see the two copies side by side before one replaces the other. More ways to transfer has Sync and the other choices. A star has a project checked while another group shows too.",
    ),
    (
        "Find and Inbox",
        "search palette quick open jump command k messages arrivals decide later put off postpone dismiss clear all",
        "Press Ctrl+K or ⌘K, or choose Find, to go to a project, command, folder, group or setting. It opens the place and starts nothing itself. Inbox keeps messages, notes and pushes that arrived, from which you can go to Recovery history. A request or a proposal you put off with Decide later waits there too. A request shows how much time is left to answer it. Clear all removes messages and pushes and marks notes as read. It leaves what waits for your answer.",
    ),
    (
        "Archive and project groups",
        "hide projects archive unarchive restore focus screenshots group swap delete remove several multiple rename order manage",
        "Right-click a project to move it to Archive, to a group of your own or back to Main. The title of the project list and Home swap between them. Manage groups… renames, orders and deletes them, and moves ticked projects. To move several at once, choose Move several projects… there or Select beside it, tick them, then choose Move to group. Groups only decide what the list shows on this computer: no files, commands or permissions change, and deleting a group moves its projects to Main.",
    ),
    (
        "Send only a few files",
        "choose files partial selected some single cherry-pick without overwriting",
        "Tick Choose files before Push, Pull or Sync. The preview starts with nothing ticked, and only the files you tick go. Find files narrows the list, and Tick found ticks all it shows. Everything else stays as it is on both computers, and later transfers still show it.",
    ),
    (
        "Push, pull and sync",
        "mirror transfer preview newer diff changes marks scroll",
        "Push sends the selected project to the other computer. Pull brings its copy here. Sync suggests one direction. Review the preview before continuing. Click a file to compare copies or untick it to keep the destination version. The copies open at their first difference. What changed in a line is underlined. The strip beside them marks where they differ: click or drag on it to go there, or use Previous difference and Next difference. Long lines wrap, and a long part that is the same is folded: click it to open it, or untick Wrap lines to keep each line on one row. A transfer can replace or delete files.",
    ),
    (
        "Ignore rules and Explain a path",
        "include exclude skipped patterns",
        "Open Project ignores, Settings → Ignore list or a transfer preview and choose Explain a path. Start inside the selected folder, for example src/main.rs or build/. Type a file name to find matching paths. Choose a suggestion or press Check path to see which rule applies.",
    ),
    (
        "Pull files and Push files",
        "built-in grant permission direction from to whose",
        "Under Add command → Built-in commands, Pull files lets the computers you tick take this project's files from this computer, and Push files lets them send theirs to it. They start it, from its row in their own window. Under each row are both computers and which way the files go. A push can replace or delete files. Tick Require approval for every remote run to decide on each one.",
    ),
    (
        super::continuous_about::BOTH,
        super::continuous_about::ALSO,
        "To have files go to another computer as you save them, choose Add command → Built-in commands → Continuous push, pick the computer and choose Run on its row. Continuous pull brings files here as they change there. Push or pull the project once by hand first. While one is on, a bar at the top of the window says so on both computers. Stop in that bar ends it, on either of them, and so does Stop in its row. Only what changed on the computer it comes from goes, removals included: a file that changed on the other one too is left alone on both, and the project's page shows it. To work on both copies at once, run one of each. It stops by itself after an hour without a change, unless you choose another time under Edit. It also stops when you quit the app, and never starts by itself.",
    ),
    (
        "Compare project",
        "built-in differences status",
        "Under Add command → Built-in commands, choose Compare project and tick a paired computer. Run it on that computer to list file and description differences without copying anything. It reads every file, so it also lists one that changed while keeping its size and time, which a transfer leaves as it is. Transfer status gives just the likely direction.",
    ),
    (
        "Environment",
        "built-in system information os version ram memory cpu disk volumes shells tools node bun rust python git installed compatible doctor",
        "Under Add command → Built-in commands, Environment lists this computer's system, processor, memory, volumes, shells and developer tools with their versions. It changes nothing and takes a few seconds. Tick the paired computers that may run it, and they can check whether what they build fits this one.",
    ),
    (
        "Pictures and videos",
        "image photo screenshot png jpg gif animation heic pdf thumbnail still compare overlay slider heat map pixels zoom actual size",
        "Click a picture in a preview, or choose Diff or View beside it on the project's page. Two copies show side by side. Slider puts one over the other with a line to drag between them, and Difference lights up what differs, with a box round each place. Tick Actual size to see a large picture at its own size, then drag or scroll to move both copies, or press ‹ and › to go from one place that differs to the next. Of a GIF that moves the first frame shows, and of a video, a PDF or a HEIC picture a still, where the system of the computer that has it can make one.",
    ),
    (
        "Find a command",
        "compact view names list filter search groups organize",
        "Press Ctrl+F or ⌘F to search a project's commands, and Enter to go to the first one found. Tick Compact above them to list the groups and the commands by name only. Choose a name to open its command under it, and again to fold it. Choosing a name never runs anything. Use Organize to put commands in groups.",
    ),
    (
        "Find a setting",
        "search filter preferences options configuration look up where",
        "Open Settings and type in Search settings, or press Ctrl+F or ⌘F there. It finds settings on all three tabs, also by other common names, such as dark mode for the theme, undo for file recovery or font for the text size. What it finds can be changed right there. Enter goes to the first one found. Clear the search or choose a tab to see everything again.",
    ),
    (
        "Remote commands and approvals",
        "gated proposal revise script chain look inside files preview decide later put off",
        "Edit a command to choose who can run it. Tick Require approval for every remote run to review each request. In a request, tick Show input values and files to see what came with it: View opens a text, a picture or a still from a video before you decide. Decide later puts the request in Inbox, where its time goes on running out. For proposed Push files or Pull files, choose Revise before accepting. General push and pull permissions still apply independently.",
    ),
    (
        "Confirm your own runs",
        "ask before running review script accidental click every local run prompt",
        "Tick Confirm every local run when adding or editing a command or chain to see its script before each run you start on this computer. A chain shows all of its steps once. Without the tick, Run shows it only while it is new on this computer or changed since it last ran here. Runs that other computers start follow Require approval for every remote run instead.",
    ),
    (
        "Proposed commands",
        "suggested assistant ai reason why rate limit approve accept reject decline revise preferences new project folder rename description",
        "A program on a paired computer can propose commands, or changes to them. Nothing changes until you accept. Each proposed change says why the program wants it, in that computer's own words, and under the name are its rate limit and whether you approve each run. Revise changes anything before you accept. If you reject an item, you can write down why, and the program hears it. A program can also propose a new project, a new name or description for one, or one more folder for it. You choose where that folder is. Settings → General → Proposed commands has a place to write down how you like commands to be named and written, which those programs read first.",
    ),
    (
        "Command inputs",
        "required optional empty type validate variable value number date ip address file preview picture",
        "Write a variable that starts with INPUT_, such as \"$INPUT_NOTES\", in a command's script and the command asks for it each time it runs. In the command's editor, choose a type for each input under Asks when it runs. Tick Required for one that must not be left empty. Most types take no empty value, so their inputs are always required. The computer that runs the command checks every value before the script starts. Each file you choose shows with a small picture of it, and View opens a text or a picture in place.",
    ),
    (
        "Chains",
        "sequence several steps groups repeat retry condition other another project common central scripts CHAIN_FOLDER built-in push pull compare status backup environment",
        "Under Add command → Chain, choose commands to run one after another. Steps can stand in groups, repeat up to a limit and depend on how the ones before them went. A step can also run a command of another project: choose From another project in the step's menu, or type the command's name there. It runs in that project's folder, with the variable CHAIN_FOLDER set to the folder of the chain's own project, so scripts kept in one project can serve them all. Before a chain runs, you see each script, and the folder of each that runs elsewhere.",
    ),
    (
        "Built-in steps in a chain",
        "push files pull files compare project transfer status environment backup automatic deploy after build",
        "In the menu of a chain's step, choose Built-in commands to have the app do a step itself: push or pull the project's files, compare the two copies, check which way they differ, list the environment or save a backup. A push or pull shows no preview. If the computer the files go to has changes of its own, nothing is copied and the step fails. Tick Replace changes made on that computer to copy anyway. Compare project and Transfer status fail when the copies differ, so a later step can run for that case alone.",
    ),
    (
        "Rate limits",
        "throttle cooldown frequency interval minimum seconds",
        "Choose Rate limit when adding or editing a command or chain to set the time between starts. Your runs and all paired computers share the same limit in this project. A step or retry that hits its limit ends the chain. Transfer status and Compare project have separate limits. Quitting resets the timers.",
    ),
    (
        "Run history and run times",
        "log past runs output printed duration how long timer clock elapsed seconds milliseconds",
        "Choose History beside a command to see its runs since the app opened: who asked for each, when it started, how long it took and how it ended. The time is the command's own, without the wait for approval, for an earlier run or for files. The line under a command's output shows it too, with a clock while the command runs, and so does the entry in Activity once the run ended. Show inputs reveals the values of one run and small previews of its files, and Show output opens what it printed, which Copy output puts on the clipboard. Of a long output the end is kept, and older runs lose their previews first. Quitting the app clears the history.",
    ),
    (
        "Scratchpad",
        "notes text clipboard rename send clear links urls website browser attach files folders drop airdrop versions history diff compare undo replace restore",
        "Open Scratchpad beside Activity. Name a note, enter text and save it or send a copy to a paired computer. Attach files adds files and folders, which are copied as you send. On the other computer, open Files on the note and choose Save all to a folder…, as they go when the note is cleared. The web addresses in a note are listed under its text, and a click opens one in your browser. Open note lists a note from another computer as From and that computer's name. A note that was saved again, or replaced by a program or by the computer that sent it, keeps what it held before: Versions beside its name shows any two versions side by side with what changed between them, and Restore version brings the older one back. A note holds only what shows, and Remove hidden characters takes out what would not. Clear note removes the local copy. With several notes, save or discard edits first, then Clear all notes can empty this computer's scratchpad. Notes last until you quit. Programs can use the Control API to work with notes.",
    ),
    (
        "Sounds and notifications",
        "mute silent chime alert background minimized taskbar dock urgent",
        "The app makes a sound for a notification, for proposed commands, for a run that needs your approval and for a computer that asks to pair, also while its window is minimized or behind others. A computer that keeps asking to pair is heard less and less often. Open Settings → General → Sounds to hear only the urgent ones or none while you use another window, or to mute them all. Notifications below it sets how a notification sounds and whether paired computers can send them.",
    ),
    (
        "Configuration backups",
        "restore settings",
        "Open Settings → General → Backup and restore to save or restore configuration for all projects. Backups contain commands, saved values and shared secrets. Keep them private. Use Recovery history for project files.",
    ),
];

/// The parts of the guide, each its title, its other names and its text.
fn parts(s: &UiState) -> impl Iterator<Item = (&'static str, &'static str, &'static str)> {
    let hidden = s.me.hide_tours;
    GUIDE
        .iter()
        .map(move |&(title, aliases, text)| match title {
            TOURS if hidden => (title, aliases, NO_TOURS),
            _ => (title, aliases, text),
        })
}

pub(super) fn guide(ui: &mut Ui, s: &UiState, query: &str) -> Option<Asked> {
    let mut asked = None;
    for (title, aliases, text) in parts(s) {
        if matches(query, &[title, aliases, text]) {
            widgets::section(ui, title);
            ui.label(text);
            if title == RECOVER && ui.button("Open recovery history").clicked() {
                asked = Some(Asked::Recovery);
            }
            ui.add_space(10.);
        }
    }
    asked
}

/// A piece of the API's help as a search shows it.
enum Piece<'a> {
    /// A heading and how many `#` it has.
    Heading(usize, &'a str),
    Line(&'a str),
    /// An example, which the help sets apart by indenting it: its lines
    /// together, as it would run.
    Example(String),
}

fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut block: Vec<&str> = Vec::new();
    // `lines` also reads a file checked out with Windows line ends.
    for line in text.lines().chain([""]) {
        if !line.trim().is_empty() {
            block.push(line);
            continue;
        }
        let indent = |l: &&str| l.len() - l.trim_start().len();
        let least = block.iter().map(indent).min().unwrap_or(0);
        if least >= 4 {
            let code: Vec<&str> = block.iter().map(|l| &l[least..]).collect();
            out.push(Piece::Example(code.join("\n")));
        } else {
            out.extend(block.iter().map(|line| {
                let line = line.trim();
                let title = line.trim_start_matches('#');
                match line.len() - title.len() {
                    0 => Piece::Line(line),
                    level => Piece::Heading(level, title.trim()),
                }
            }));
        }
        block.clear();
    }
    out
}

pub(super) fn results(ui: &mut Ui, s: &UiState, query: &str) -> Option<Asked> {
    let asked = guide(ui, s, query);
    let mut found = parts(s).any(|(title, aliases, text)| matches(query, &[title, aliases, text]));
    let mut last = String::new();
    // A text is found by its own words or by those of the heading it
    // stands under.
    let mut show = |section: &str, under: &str, text: &str, example: bool| {
        if !matches(query, &[under, text]) {
            return;
        }
        found = true;
        if section != last {
            widgets::section(ui, section);
            last = section.to_owned();
        }
        let pal = Palette::of(ui.ctx());
        if example {
            let frame = Frame::new()
                .fill(pal.field)
                .corner_radius(theme::form(ui.ctx()).radius)
                .inner_margin(Margin::same(8));
            let shown = frame.show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.add(Label::new(widgets::mono(text).color(pal.ink)).wrap())
            });
            // An example starts with a bracket or a sign more often than
            // with a word.
            said::label(&shown.inner, &format!("Example: {text}"));
        } else {
            // The help marks names with backticks, which show as type.
            ui.label(ticks(text, ui.visuals().text_color()));
        }
        ui.add_space(8.);
    };
    for (title, text) in help_keys::paragraphs() {
        show(title, title, &text, false);
    }
    let (url, file) = match &s.control {
        ControlState::On { url, file } => (url.as_str(), file.as_path()),
        _ => (
            "the address in control-api.json when enabled",
            std::path::Path::new("control-api.json"),
        ),
    };
    let api = instructions(&Info {
        url,
        file,
        computer: &s.me.name,
    });
    // Each piece shows under its own heading of the API's help. Found by
    // the topic's name as well, every piece would be there for "api".
    let (mut section, mut under) = ("Control API".to_owned(), "");
    for piece in pieces(&api) {
        match piece {
            Piece::Heading(level, title) => {
                under = title;
                section = match level {
                    1 => "Control API".to_owned(),
                    _ => format!("Control API: {title}"),
                };
            }
            Piece::Line(line) => show(&section, under, line, false),
            Piece::Example(code) => show(&section, under, &code, true),
        }
    }
    if !found {
        let r = widgets::muted(
            ui,
            "No matching help. Try another word or clear the search.",
        );
        said::polite(ui, &r);
    }
    asked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_apis_help_comes_in_headings_lines_and_whole_examples() {
        let text = "# Title\r\n\r\nOne line.\r\n\r\n## Part\n\n- First\n- Second:\n\n      {\n        \"a\": 1\n      }\n\n  More of the second.\n";
        let seen: Vec<String> = pieces(text)
            .iter()
            .map(|p| match p {
                Piece::Heading(level, title) => format!("{level} {title}"),
                Piece::Line(line) => format!("line {line}"),
                Piece::Example(code) => format!("example {code}"),
            })
            .collect();
        assert_eq!(
            seen,
            [
                "1 Title",
                "line One line.",
                "2 Part",
                "line - First",
                "line - Second:",
                "example {\n  \"a\": 1\n}",
                "line More of the second.",
            ]
        );
    }
}
