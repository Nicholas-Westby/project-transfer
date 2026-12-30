//! Help's part on the keyboard, screen readers and the text size: what the
//! window does for someone who doesn't use a mouse, can't see it, or needs
//! it larger.

use super::theme::Palette;
use super::widgets;
use crate::model::Os;
use egui::{Label, RichText, Ui};

/// The key that goes with + and - for the zoom: Command on a Mac.
fn command() -> &'static str {
    match Os::current() {
        Os::MacOs => "Command",
        Os::Windows | Os::Linux => "Ctrl",
    }
}

pub(super) fn paragraphs() -> [(&'static str, String); 8] {
    [
        ("Keyboard", "Tab moves to the next control and Shift and Tab to the one before, in the order \
         they read. Space or Enter presses a button, ticks a box or opens a menu; in a menu, \
         Up and Down move and Escape closes it. Escape also closes a sheet with no work under \
         way, and the keyboard goes back to where it was. In a group of choices, such as the \
         themes or the text sizes in Settings, the arrow keys move from one to another and stop \
         at the group's edge; Tab leaves it.".into()),
        ("Keyboard", "In a list that scrolls, the arrow keys, Page Up, Page Down, Home and End scroll it. Page \
         Up and Page Down also read on in a sheet with more than fits the window. On the \
         header of a list that folds, Right opens it and Left shuts it. In a transfer's \
         preview, Up and Down move through the lines, Space ticks or unticks one, Enter opens \
         its file, and Right goes to its Ignore… and Left back. The arrow keys, Page Up, Page \
         Down, Home and End also move the line between two pictures.".into()),
        ("Keyboard", format!(
            "To move a project in the list, press {alt} and Up or Down on its row. The Menu key, or \
             Shift and F10, opens the row's menu, with its folders and groups. When the \
             project list's width is Resizable in Settings, Tab to its edge and press Left or \
             Right to make it wider or narrower; Home and End make it narrowest or widest.",
            alt = alt()
        )),
        ("Keyboard", format!(
            "Press {} and K to find a project, command, folder or setting. Up and Down choose a result, Enter goes to it.",
            command()
        )),
        ("Screen readers", "Every control has a name and says what it is: a button, a box to tick, a list, a \
         heading. A sheet is a dialog named by its title. Buttons that repeat on every row \
         are named after their row, such as \"Edit Fetch dependencies\". A screen reader \
         says without being asked the latest line of the activity, an error under a field \
         and when a pairing request has less than 30 seconds left.".into()),
        ("Screen readers", "A pairing request waits 2 minutes for an answer, and More time adds 2 minutes as \
         often as you need. An older copy of the app on the other computer still stops \
         after 2 minutes.".into()),
        ("Screen readers", format!(
            "Press {} and F to search Settings, Help, the project's commands or the open list of remote commands. Enter goes to the first result, and Escape clears the search while you type. Collapse all hides the output for this list without stopping any runs.",
            command()
        )),
        ("Text size", format!(
            "Choose a text size under Appearance in Settings: 100, 125, 150 or 200 percent. Or \
             press {key} and + to make everything larger, {key} and - to make it smaller, and \
             {key} and 0 to go back to 100 percent. The window keeps the size you leave it at, \
             also the next time it opens.",
            key = command()
        )),
    ]
}

pub(super) fn help(ui: &mut Ui) {
    let mut last = "";
    for (section, text) in paragraphs() {
        match last {
            "" => _ = widgets::section(ui, section),
            _ if last == section => ui.add_space(8.0),
            _ => _ = widgets::next_section(ui, section),
        }
        last = section;
        paragraph(ui, &text);
    }
}

/// The key that moves a project with Up and Down: Option on a Mac.
fn alt() -> &'static str {
    match Os::current() {
        Os::MacOs => "Option",
        Os::Windows | Os::Linux => "Alt",
    }
}

fn paragraph(ui: &mut Ui, text: &str) {
    let ink = Palette::of(ui.ctx()).ink;
    ui.add(Label::new(RichText::new(text).color(ink)).wrap());
}
