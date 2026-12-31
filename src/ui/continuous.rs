//! The row of a Continuous push or pull in a project's list: Run turns it
//! on, and Stop ends it, until when its words tell how it goes on.

use super::continuous_about::{self as words, NOBODY};
use super::output_reveal::Panel;
use super::run_slot::{self, Last};
use super::theme::Palette;
use super::{
    App, Confirm, Sheet, between, command_output, continuous_sheet, held, rows, said, tips, widgets,
};
use crate::core::{Action, UiState};
use crate::model::groups::Row;
use crate::model::{Command, Project};
use crate::remote_commands::Continuous;
use egui::{Button, Ui};

impl App {
    pub(super) fn continuous_row(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        p: &Project,
        (c, set): (&Command, Continuous),
    ) {
        let removed = Palette::of(ui.ctx()).removed;
        let last = Last {
            run: s.command_runs.get(&c.id),
            on: None,
            panel: Panel::Here(c.id),
        };
        let wide = run_slot::width(ui);
        let ends = words::ends(s, set);
        // A project can have one for each computer, all of one name.
        let of = words::named(s, set);
        let (start, (stop, edit, delete)) = rows::command(
            ui,
            ("command", c.id),
            |ui, _| {
                let runs = ends.is_some() && !last.running();
                let button = Button::new(format!("▶ {}", c.label));
                let r = held::button(ui, runs, button);
                let r = said::named(r, &format!("Run {of}"));
                let about = words::does(set.direction).join(" ");
                tips::row_badge(ui, "Built in", &of, about);
                r.clicked()
            },
            |links| {
                let stop = run_slot::draw(links, &mut self.view.outputs, last, &of, wide);
                self.history_button(links, s, p.id, Row::Here(c.id), &of, false);
                let edit = links.pressed(true, "Edit", &of, None);
                let delete = links.pressed(true, "Delete", &of, Some(removed));
                (stop, edit, delete)
            },
        );
        match &ends {
            Some(ends) => {
                let when = words::when(set.direction);
                between::line(ui, &format!("{ends}, {when}. {}", words::stops(set.stops)));
            }
            None => _ = widgets::caution(ui, NOBODY),
        }
        if !c.description.is_empty() {
            widgets::small_muted(ui, &c.description);
        }
        if start {
            self.view.show_output(Panel::Here(c.id));
            self.act(Action::RunContinuous(p.id, c.id));
        }
        if stop {
            self.act(Action::StopCommand(c.id));
        }
        if edit {
            let draft = continuous_sheet::Draft::of(p.id, c, set);
            self.view.sheet = Sheet::Continuous(draft);
        }
        if delete {
            self.view.confirm = Some(Confirm::DeleteCommand(p.id, c.id));
        }
        command_output::output_panel(ui, &mut self.view, last, &of);
    }
}
