//! What a command printed and how its run stands, under the command's row:
//! one run here, for this computer's user or for another computer, or one
//! on another computer.

use super::output_reveal::Panel;
use super::theme::{self, Palette};
use super::widgets::{self, mono};
use super::{links, rows};
use crate::core::{CommandRun, RunStatus};
use egui::{Frame, Margin, RichText, ScrollArea, Ui};

/// Room left of each output line for the mark of error output.
const GUTTER: i8 = 10;

/// Draws `run` of the command `label`, which happens on the computer
/// named `on` when it isn't this one. True when Hide output was clicked.
pub(super) fn output_panel(
    ui: &mut Ui,
    view: &mut super::View,
    panel: Panel,
    label: &str,
    run: &CommandRun,
    on: Option<&str>,
) -> bool {
    let pal = Palette::of(ui.ctx());
    let output = Frame::new()
        .fill(pal.field)
        .corner_radius(theme::form(ui.ctx()).radius)
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let ends = rows::Ends::new(ui, ("output", panel));
            super::scroll::text(
                ui,
                ("output", panel),
                &format!("Output of {label}"),
                ScrollArea::vertical()
                    .max_height(120.0)
                    .stick_to_bottom(true)
                    .auto_shrink([false, true]),
                |ui| {
                    for line in &run.lines {
                        let color = if line.stderr { pal.changed } else { pal.ink };
                        // A gutter on every line, where a bar marks what the
                        // command wrote as an error: its colour alone was
                        // all that told it.
                        let gutter = Margin {
                            left: GUTTER,
                            ..Margin::ZERO
                        };
                        Frame::new().inner_margin(gutter).show(ui, |ui| {
                            let r = ui.label(mono(&line.text).color(color));
                            if line.stderr {
                                super::marks::error_line(ui, r.rect);
                                let said = format!("Error output: {}", line.text);
                                super::said::label(&r, &said);
                            }
                        });
                    }
                },
            );
            ui.add_space(4.0);
            if let Some(input) = &run.input {
                view.replies
                    .entry(input.id)
                    .or_default()
                    .field(ui, input, label);
            }
            let color = match &run.status {
                RunStatus::Exited(Some(0)) => pal.added,
                RunStatus::Exited(Some(_)) | RunStatus::Failed(_) => pal.removed,
                RunStatus::Running | RunStatus::Exited(None) => pal.muted(),
            };
            let text = status(run, on);
            // A long failure wraps beside the button rather than past it.
            let (_, hide) = ends.wrap().spacing(links::gap(ui)).show(
                ui,
                |ui| ui.label(RichText::new(text).small().color(color)),
                |ui| {
                    run.status != RunStatus::Running
                        && widgets::quiet(ui, "Hide output", None).clicked()
                },
            );
            hide
        });
    view.reveal_panel(ui, panel, run, output.response.rect);
    output.inner
}

/// "Running…", "Copying files (4.2 MB)…", "Running for Laptop…",
/// "Waiting to start on Desktop…", "Finished with exit code 0 · asked by
/// Laptop" and so on. A chain says which step it is at, and which time.
pub(super) fn status(run: &CommandRun, on: Option<&str>) -> String {
    let asked = run.asked_by.as_deref();
    let ended = match &run.status {
        RunStatus::Running => {
            return match (on, asked) {
                (Some(name), _)
                    if let Some((done, total)) = run.sending
                        && done < total =>
                {
                    format!(
                        "Sending files to {name}: {} of {}…",
                        crate::units::size(done),
                        crate::units::size(total)
                    )
                }
                (Some(name), _) if run.waiting => format!("Waiting to start on {name}…"),
                (Some(name), _) if let Some(at) = &run.at => format!("{at} · on {name}…"),
                (Some(name), _) => format!("Running on {name}…"),
                // A run here whose files are being copied in. The count
                // moves a file at a time, so none is shown before the first.
                (None, _) if let Some((done, total)) = run.sending => match done {
                    0 => format!("Copying files ({})…", crate::units::size(total)),
                    _ => format!(
                        "Copying files: {} of {}…",
                        crate::units::size(done),
                        crate::units::size(total)
                    ),
                },
                (None, Some(name)) if let Some(at) = &run.at => format!("{at} · for {name}…"),
                (None, Some(name)) => format!("Running for {name}…"),
                (None, None) if let Some(at) = &run.at => format!("{at}…"),
                (None, None) => "Running…".into(),
            };
        }
        // The reason says it all, and can be long.
        RunStatus::Failed(e) => return e.clone(),
        RunStatus::Exited(Some(n)) => format!("Finished with exit code {n}"),
        RunStatus::Exited(None) => "Stopped".to_string(),
    };
    match asked {
        Some(name) => format!("{ended} · asked by {name}"),
        None => ended,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(status: RunStatus, asked_by: Option<&str>) -> CommandRun {
        CommandRun {
            lines: Vec::new(),
            status,
            input: None,
            asked_by: asked_by.map(str::to_string),
            waiting: false,
            sending: None,
            at: None,
        }
    }

    #[test]
    fn a_runs_status_says_where_it_runs_and_who_asked() {
        use RunStatus::{Exited, Failed, Running};
        let laptop = Some("Laptop");
        assert_eq!(status(&run(Running, None), None), "Running…");
        assert_eq!(status(&run(Running, laptop), None), "Running for Laptop…");
        assert_eq!(
            status(&run(Running, None), Some("Desktop")),
            "Running on Desktop…"
        );
        // Asked for, and not yet started there: an earlier run may be in
        // its way.
        let waiting = CommandRun {
            waiting: true,
            ..run(Running, None)
        };
        assert_eq!(
            status(&waiting, Some("Desktop")),
            "Waiting to start on Desktop…"
        );
        let sending = CommandRun {
            sending: Some((2_100_000, 4_200_000)),
            ..waiting.clone()
        };
        assert_eq!(
            status(&sending, Some("Desktop")),
            "Sending files to Desktop: 2.1 MB of 4.2 MB…"
        );
        // All of them there, and an earlier run of it still under way.
        let sent = CommandRun {
            sending: Some((4_200_000, 4_200_000)),
            ..waiting.clone()
        };
        assert_eq!(
            status(&sent, Some("Desktop")),
            "Waiting to start on Desktop…"
        );
        let mut copying = CommandRun::copying(4_200_000);
        assert_eq!(status(&copying, None), "Copying files (4.2 MB)…");
        copying.sending = Some((1_000_000, 4_200_000));
        assert_eq!(status(&copying, None), "Copying files: 1.0 MB of 4.2 MB…");
        assert_eq!(
            status(&run(Exited(Some(2)), None), None),
            "Finished with exit code 2"
        );
        assert_eq!(
            status(&run(Exited(None), laptop), None),
            "Stopped · asked by Laptop"
        );
        let failed = run(Failed("It could not start.".into()), laptop);
        assert_eq!(status(&failed, None), "It could not start.");
    }

    #[test]
    fn a_chain_says_which_step_it_is_at_until_it_ends() {
        let mut chain = CommandRun {
            at: Some("Running 2.1 Build · try 3 of at most 5".into()),
            ..run(RunStatus::Running, None)
        };
        assert_eq!(
            status(&chain, None),
            "Running 2.1 Build · try 3 of at most 5…"
        );
        assert_eq!(
            status(&chain, Some("Desktop")),
            "Running 2.1 Build · try 3 of at most 5 · on Desktop…"
        );
        chain.asked_by = Some("Laptop".into());
        assert_eq!(
            status(&chain, None),
            "Running 2.1 Build · try 3 of at most 5 · for Laptop…"
        );
        // The files a step takes are copied in before it starts.
        chain.sending = Some((0, 4_200_000));
        assert_eq!(status(&chain, None), "Copying files (4.2 MB)…");
        chain.sending = None;
        chain.status = RunStatus::Exited(Some(0));
        assert_eq!(
            status(&chain, None),
            "Finished with exit code 0 · asked by Laptop"
        );
    }
}
