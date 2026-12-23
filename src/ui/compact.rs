//! The compact view of a list of commands: its groups and the commands by
//! name, to find one without reading past scripts and buttons. Choosing a
//! name opens the command's own row under it, and choosing it again folds
//! it. The name stays where it is: a row in its place would have its Run
//! button under the second click of a double click.

use super::organize::Item;
use super::output_reveal::Panel;
use super::theme::Palette;
use super::tips::Tips as _;
use super::{App, said, tick_mark, widgets};
use crate::core::{Action, CommandRun, RunStatus, UiState};
use crate::model::CommandView;
use egui::text::LayoutJob;
use egui::{Atom, Button, Id, IdSalt, TextFormat, TextStyle, Ui, UiBuilder, Vec2, vec2};

/// The least height of a name, which a shaky hand still meets.
const TALL: f32 = 24.0;

/// Room between one name and the next.
const GAP: f32 = 2.0;

/// Room around a name in its button, and the mark before it.
const PAD: Vec2 = vec2(8.0, 3.0);
const MARK: f32 = 9.0;

/// How wide a list has to be to set an opened row in under its name. A
/// narrower one gives the row all of its width.
const SPARE: f32 = 300.0;

/// The box over a list that turns the compact view on and off. Returns
/// the view it asks for once it is clicked.
pub(super) fn toggle(ui: &mut Ui, view: CommandView) -> Option<CommandView> {
    // An id of its own: what comes before it on the line goes as the view
    // changes, and would take the keyboard from the box that changed it.
    let id = Id::unique(("compact view", ui.layer_id()));
    let mut on = view == CommandView::Compact;
    let r = ui
        .scope_builder(UiBuilder::new().scope_id(id), |ui| {
            tick_mark::checkbox(ui, &mut on, "Compact")
        })
        .inner
        .tip("List the groups and the commands by name only. Choose a name to see its command.");
    r.changed().then_some(match on {
        true => CommandView::Compact,
        false => CommandView::Full,
    })
}

/// What a folded command says of its run while there is one, `there` for
/// one on another computer. Always the same few words: what it is at
/// changes all the time, and the names under it would move with it.
fn under_way(run: &CommandRun, there: bool) -> Option<String> {
    if run.status != RunStatus::Running {
        return None;
    }
    let copies = run.sending.is_some_and(|(done, total)| done < total);
    Some(match &run.asked_by {
        _ if copies && there => "Sending files…".into(),
        _ if copies => "Copying files…".into(),
        _ if run.waiting => "Waiting to start…".into(),
        Some(name) => format!("Running for {name}…"),
        None => "Running…".into(),
    })
}

impl App {
    /// Shows the lists as `view`, if one was asked for, with every command
    /// folded.
    pub(super) fn set_command_view(&mut self, view: Option<CommandView>) {
        if let Some(view) = view {
            self.view.opened.clear();
            self.act(Action::SetCommandView(view));
        }
    }

    /// `item` by its name, and while that is open its row under it, which
    /// `row` draws. `in_list` is as for `remote_row`: that list is of one
    /// computer's commands, by project.
    pub(super) fn compact_row(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        item: Item<'_>,
        in_list: bool,
        row: impl FnOnce(&mut App, &mut Ui),
    ) {
        let panel = match item {
            Item::Here(c) => Panel::Here(c.id),
            Item::There(peer, c) => Panel::There(peer.peer.id, c.id, in_list),
        };
        // Rows open and grow above it: its id stays the same through that,
        // or the keyboard would drop off it.
        let id = ui.scope_id().with(("compact", panel));
        if !self.command_name(ui, s, item, panel, id) {
            return;
        }
        let mut at = ui.available_rect_before_wrap();
        if at.width() >= SPARE {
            // As far in as the words of the name, which it belongs to.
            at.min.x += PAD.x + MARK + ui.spacing().icon_spacing;
        }
        let within = UiBuilder::new().scope_id(id.with("row")).max_rect(at);
        ui.scope_builder(within, |ui| row(self, ui));
        ui.add_space(6.0);
    }

    /// The name, which opens and folds its command. Returns whether it is
    /// open now.
    fn command_name(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        item: Item<'_>,
        panel: Panel,
        id: Id,
    ) -> bool {
        let pal = Palette::of(ui.ctx());
        let format = |style: TextStyle, color| TextFormat::simple(style.resolve(ui.style()), color);
        let mut text = LayoutJob::default();
        let label = format(TextStyle::Button, pal.ink);
        let (mut said, words) = match item {
            Item::Here(c) => {
                text.append(&c.label, 0.0, label);
                let run = s.command_runs.get(&c.id);
                let words = run.and_then(|r| under_way(r, false));
                (c.label.clone(), words)
            }
            Item::There(peer, c) => {
                let (id, computer) = (peer.peer.id, &peer.peer.name);
                text.append(&c.label, 0.0, label);
                let said = match panel {
                    Panel::There(.., true) => format!("{} in {}", c.label, c.project_name),
                    _ => {
                        let from = format(TextStyle::Button, pal.muted());
                        text.append(&format!(" · {computer}"), 0.0, from);
                        format!("{} · {computer}", c.label)
                    }
                };
                let run = s.remote_runs.get(&(id, c.id));
                let words = run.and_then(|r| under_way(r, true));
                (said, words)
            }
        };
        if let Some(words) = words {
            text.append(&words, 10.0, format(TextStyle::Small, pal.muted()));
            said = format!("{said}. {words}");
        }
        let usual = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, GAP);
        let mark = IdSalt::new("open or folded");
        let laid = ui
            .scope_builder(UiBuilder::new().scope_id(id), |ui| {
                ui.spacing_mut().button_padding = PAD;
                let width = ui.available_width();
                // A long name goes on under itself: nothing else says it.
                Button::new((Atom::custom(mark, Vec2::splat(MARK)), text, Atom::grow()))
                    .frame_when_inactive(false)
                    .min_size(vec2(width, TALL))
                    .wrap()
                    .atom_ui(ui)
            })
            .inner;
        ui.spacing_mut().item_spacing.y = usual;
        let at = laid.rect(mark);
        let r = said::named(laid.response, &said);
        let was = self.view.opened.contains(&panel);
        let open = said::expansion(ui.ctx(), r.id).unwrap_or(was != r.clicked());
        said::expanded(&r, open);
        if let Some(at) = at {
            widgets::chevron(ui, at.center(), open, pal.muted());
        }
        match open {
            true => self.view.opened.insert(panel),
            false => self.view.opened.remove(&panel),
        };
        open
    }
}
