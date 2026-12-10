//! Help's part on the keyboard and the text size: what the window does
//! for someone who doesn't use a mouse, or needs it larger.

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

pub(super) fn help(ui: &mut Ui) {
    widgets::section(ui, "Text size");
    paragraph(
        ui,
        &format!(
            "Choose a text size under Appearance in Settings: 100, 125, 150 or 200 percent. Or \
             press {key} and + to make everything larger, {key} and - to make it smaller, and \
             {key} and 0 to go back to 100 percent. The window keeps the size you leave it at, \
             also the next time it opens.",
            key = command()
        ),
    );
}

fn paragraph(ui: &mut Ui, text: &str) {
    let ink = Palette::of(ui.ctx()).ink;
    ui.add(Label::new(RichText::new(text).color(ink)).wrap());
    ui.add_space(8.0);
}
