//! The compact view of a list of commands: its groups and the commands by
//! name, to find one without reading past scripts and buttons. Choosing a
//! name opens the command's own row under it, and choosing it again folds
//! it. The name stays where it is: a row in its place would have its Run
//! button under the second click of a double click.

use super::organize::Item;
use super::output_reveal::Panel;
use super::theme::Palette;
use super::tips::Tips as _;
use super::{App, between, focus, links, rows, run_slot, run_status, said, tick_mark, widgets};
use crate::core::{Action, UiState};
use crate::model::CommandView;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Atom, Atoms, Button, Id, IdSalt, Rangef, Rect, TextFormat, TextStyle, Ui, UiBuilder, Vec2, vec2,
};

mod chosen;
pub(super) use chosen::Chosen;

/// The least height of a name, which a shaky hand still meets.
const TALL: f32 = 24.0;

/// Room between one name and the next.
const GAP: f32 = 2.0;

/// Room around a name in its button, and the mark before it.
const PAD: Vec2 = vec2(8.0, 3.0);
const MARK: f32 = 9.0;

/// The most of the list's width that the words on a command's last run
/// get, which every name leaves to them so that none wraps anew as a run
/// starts or ends, and how far from the start of the list they begin at
/// most: past that they would stand too far from the name.
const WORDS: f32 = 0.36;
const NAME: f32 = 560.0;

/// How wide a list has to be to do that, and to set an opened row in under
/// its name. In a narrower one a run has the room of a `run_status::sign`,
/// and the row has all of the list's width.
const SPARE: f32 = 300.0;
const SIGN: f32 = 14.0;

/// The line over a list of commands: what finds one and folds them, which
/// `search` draws, and at its end the compact view. Returns the view asked
/// for once that box is clicked.
pub(super) fn over_list(
    ui: &mut Ui,
    view: CommandView,
    search: impl FnOnce(&mut Ui),
) -> Option<CommandView> {
    // What `search` can come to, with a query typed, and the box.
    if ui.available_width() < 470.0 {
        let line = ui.horizontal_wrapped(|ui| {
            search(ui);
            links::room(ui);
            rows::room_for(ui, widgets::text_width(ui, "Compact") + 24.0);
            toggle(ui, view)
        });
        return line.inner;
    }
    ui.horizontal(|ui| {
        search(ui);
        rows::at_end(ui, "compact view", 0.0, |ui| toggle(ui, view))
    })
    .inner
}

/// The mark of what folds, at `at` in a button at `within`: beside the
/// first line, `tall` points high, of words that go on under themselves.
pub(super) fn mark(ui: &Ui, at: Rect, within: Rect, open: bool, tall: f32) {
    let more = ((within.height() - 2.0 * PAD.y) / tall).floor() - 1.0;
    let up = vec2(0.0, more.max(0.0) * tall / 2.0);
    let muted = Palette::of(ui.ctx()).muted();
    widgets::chevron(ui, at.center() - up, open, muted);
}

/// Where the output of `item` shows, in a list as for `remote_row`.
pub(super) fn panel(item: Item<'_>, in_list: bool) -> Panel {
    match item {
        Item::Here(c) => Panel::Here(c.id),
        Item::There(peer, c) => Panel::There(peer.peer.id, c.project, c.id, in_list),
    }
}

/// The box that turns the compact view on and off.
fn toggle(ui: &mut Ui, view: CommandView) -> Option<CommandView> {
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
    super::tour::mark(ui, super::tour::Target::Compact, &r);
    r.changed().then_some(match on {
        true => CommandView::Compact,
        false => CommandView::Full,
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
    /// `row` draws: then it returns true, and what comes next stands apart
    /// from it. `in_list` is as for `remote_row`: that list is of one
    /// computer's commands, by project. The words on runs stand under each
    /// other in the whole list, which begins at the left of `list` and has
    /// room for them up to its right.
    pub(super) fn compact_row(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        item: Item<'_>,
        (in_list, list): (bool, Rangef),
        row: impl FnOnce(&mut App, &mut Ui),
    ) -> bool {
        let panel = panel(item, in_list);
        // Rows open and grow above it: its id stays the same through that,
        // or the keyboard would drop off it.
        let id = ui.scope_id().with(("compact", panel));
        let Some(name) = self.command_name(ui, s, item, (panel, id), list) else {
            return false;
        };
        // As far from its row as one row is from the next.
        ui.add_space(ui.spacing().item_spacing.y - GAP);
        let mut at = ui.available_rect_before_wrap();
        if at.width() >= SPARE {
            // As far in as the words of the name, which it belongs to.
            at.min.x += PAD.x + MARK + ui.spacing().icon_spacing;
        }
        let within = UiBuilder::new().scope_id(id.with("row")).max_rect(at);
        let row = ui.scope_builder(within, |ui| row(self, ui)).response.rect;
        if let Some(chosen) = &mut self.view.chosen
            && chosen.is(panel)
            && chosen.settle(ui, id.with("second click"), name, row)
        {
            self.view.chosen = None;
        }
        true
    }

    /// The name, which opens and folds its command. Returns where it is
    /// while that is open.
    fn command_name(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        item: Item<'_>,
        (panel, id): (Panel, Id),
        list: Rangef,
    ) -> Option<Rect> {
        let pal = Palette::of(ui.ctx());
        let (label, project) = match item {
            Item::Here(c) => (&c.label, None),
            Item::There(_, c) => {
                let in_list = matches!(panel, Panel::There(.., true));
                (&c.label, in_list.then_some(&c.project_name))
            }
        };
        // The list of one computer's commands names that computer above.
        let apart = match project {
            Some(_) => item.ends(s),
            None => item.apart(s),
        };
        let text = between::after(ui, TextStyle::Button, label, apart.as_deref());
        let mut said = text.text.clone();
        if let Some(project) = project {
            let comma = if apart.is_some() { "," } else { "" };
            said = format!("{said}{comma} in {project}");
        }
        let width = ui.available_width();
        let mut tip = None;
        let went = item.run(s).map(|run| {
            let words = run_status::brief(run, matches!(item, Item::There(..)));
            said = format!("{said}. {words}");
            let color = run_status::color(run, pal);
            if width >= SPARE {
                return (words, color);
            }
            tip = Some(words);
            (run_status::sign(run).into(), color)
        });
        let usual = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, GAP);
        let (shut, words) = (IdSalt::new("open or folded"), IdSalt::new("how it ran"));
        let laid = ui
            .scope_builder(UiBuilder::new().scope_id(id), |ui| {
                ui.spacing_mut().button_padding = PAD;
                let shut = Atom::custom(shut, Vec2::splat(MARK));
                let mut parts = Atoms::new((shut, text, Atom::grow()));
                if width >= SPARE {
                    let room = run_slot::WIDE.min((list.span() * WORDS).round());
                    parts.push_right(Atom::custom(words, vec2(room, MARK)));
                    let end = (list.min + NAME + room).min(list.max - PAD.x);
                    let past = ui.max_rect().right() - PAD.x - end;
                    let past = vec2(past.max(0.0), 0.0);
                    parts.push_right(Atom::custom(IdSalt::new("past them"), past));
                } else {
                    parts.push_right(Atom::custom(words, vec2(SIGN, MARK)));
                }
                // A long name goes on under itself: nothing else says it.
                Button::new(parts)
                    .frame_when_inactive(false)
                    .min_size(vec2(width, TALL))
                    .wrap()
                    .atom_ui(ui)
            })
            .inner;
        ui.spacing_mut().item_spacing.y = usual;
        let at = laid.rect(shut);
        if let (Some((words, color)), Some(room)) = (went, laid.rect(words)) {
            // A sign is all there is to see of a run, and so is larger.
            let size = match tip {
                Some(_) => TextStyle::Button,
                None => TextStyle::Small,
            };
            let look = TextFormat::simple(size.resolve(ui.style()), color);
            let mut job = LayoutJob::single_section(words, look);
            job.wrap = TextWrapping::truncate_at_width(room.width());
            let words = ui.fonts_mut(|f| f.layout_job(job));
            let up = words.size().y / 2.0;
            let from = room.left_center() - vec2(0.0, up);
            ui.painter().galley(from, words, color);
        }
        let r = said::named(laid.response, &said);
        let r = match tip {
            Some(words) => r.tip(words),
            None => r,
        };
        focus::note(ui, r.id, r.rect);
        let was = self.view.opened.contains(&panel);
        let open = said::expansion(ui.ctx(), r.id).unwrap_or(was != r.clicked());
        said::expanded(&r, open);
        if let Some(at) = at {
            mark(
                ui,
                at,
                r.rect,
                open,
                ui.text_style_height(&TextStyle::Button),
            );
        }
        if !open {
            self.view.opened.remove(&panel);
            return None;
        }
        if self.view.opened.insert(panel) {
            self.view.chosen = Some(Chosen::new(panel, &r));
        }
        Some(r.rect)
    }
}
