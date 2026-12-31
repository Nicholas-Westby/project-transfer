//! One continuous push or pull that is on, in the bar over the window: its
//! mark, its words in one row or two, and the ways to its project and to
//! end it, which the sheet of all of them has too.

use super::continuous_about as about;
use super::continuous_words::{self as words, LOOP};
use super::output_reveal::Panel as Output;
use super::theme::Palette;
use super::tips::Tips as _;
use super::{App, links, organize, run_status, said, widgets};
use crate::core::{Action, Ongoing, UiState};
use crate::model::groups::Row;
use egui::text::LayoutJob;
use egui::{
    Align, Align2, Color32, FontId, Label, Layout, Rect, Response, Sense, TextFormat, TextStyle,
    Ui, UiBuilder, vec2,
};
use std::time::Instant;

/// In a window lower than this each has one row, cut short at its end.
const LOW: f32 = 400.0;

/// Room for the mark before a line.
pub(super) const MARK: f32 = 20.0;

impl App {
    /// Open and Stop, in that order. Returns Open.
    pub(super) fn continuous_links(&mut self, ui: &mut Ui, s: &UiState, on: &Ongoing) -> Response {
        let name = s.project(on.project).map_or("the project", |p| &p.name);
        let doing = words::said(s, on, Instant::now()).what;
        ui.spacing_mut().item_spacing.x = links::gap(ui);
        let pal = Palette::of(ui.ctx());
        let open = widgets::quiet(ui, "Open", Some(pal.route));
        let open = said::named(open, &format!("Open {name}: {doing}"));
        let ends_it = widgets::quiet(ui, "Stop", Some(pal.removed));
        let ends_it = said::named(ends_it, &format!("Stop: {doing}"));
        let (see, ends) = match on.own() {
            true => (
                "See its command, with what went so far.",
                "Stop ends it. Run its command to go on.",
            ),
            false => (
                "See the project.",
                "Stop ends it on both computers. That computer can start it again as long as it \
                 is allowed to under Manage paired computers…, or by Push files or Pull files in \
                 the project.",
            ),
        };
        if open.clone().tip(see).clicked() {
            let by_key = open.has_focus();
            self.open_continuous(s, on);
            // The row's tooltip would lie over the page a pointer opened.
            self.view.row_focus.take_if(|_| !by_key);
        }
        if ends_it.tip(format!("{doing}. {ends}")).clicked() {
            self.act(stop(on));
        }
        open
    }

    /// The page of its project, with the computer it goes to or comes from,
    /// and for one of this computer the output of its command there.
    fn open_continuous(&mut self, s: &UiState, on: &Ongoing) {
        if s.selected_peer != Some(on.peer) {
            self.act(Action::SelectPeer(on.peer));
        }
        self.show_project(Some(on.project));
        let (Some(command), Some(p)) = (on.command, s.project(on.project)) else {
            return;
        };
        let order = organize::List::new(s, p).order(s, p);
        let mut rows = order.unfolded().into_iter().flatten();
        let query = match rows.any(|row| *row == Row::Here(command)) {
            true => String::new(),
            // A search shows it, whatever is folded around it.
            false => about::command(s, on),
        };
        self.view.command_search.show(on.project, query);
        self.view.opened.insert(Output::Here(command));
        self.view.show_output(Output::Here(command));
    }
}

/// What ends `on`, whoever started it.
pub(super) fn stop(on: &Ongoing) -> Action {
    match on.command {
        Some(command) => Action::StopCommand(command),
        None => Action::StopTheirs(on.id),
    }
}

fn low(ui: &Ui) -> bool {
    ui.ctx().content_rect().height() < LOW
}

pub(super) fn two_tall(ui: &Ui) -> f32 {
    2.0 * ui.text_style_height(&TextStyle::Body)
}

/// Whether the words on `on` take two rows. That goes by the room there is
/// and by nothing they say: whatever comes in its way or goes, the page
/// under the bar stays where it is.
pub(super) fn two_rows(ui: &Ui, s: &UiState, on: &Ongoing) -> bool {
    if low(ui) {
        return false;
    }
    let words::Said { what, goes, .. } = words::longest(s, on);
    let words = format!("{what} · {}", goes.unwrap_or_default());
    let links = widgets::text_width(ui, "Open") + widgets::text_width(ui, "Stop");
    let gaps = 2.0 * links::gap(ui) + ui.spacing().item_spacing.x;
    MARK + widgets::text_width(ui, &words) + links + gaps > ui.available_width()
}

/// All that is said of `on`, in the bar.
pub(super) fn words(ui: &mut Ui, s: &UiState, on: &Ongoing, two: bool) {
    let pal = Palette::of(ui.ctx());
    mark(ui, on.needs_a_look(), true);
    let now = words::said(s, on, Instant::now());
    let what = (now.what.as_str(), pal.ink);
    let look = (now.trouble.as_deref().unwrap_or_default(), pal.changed);
    let goes = (now.goes.as_deref().unwrap_or_default(), pal.muted());
    let shown = if two {
        let size = vec2(ui.available_width(), two_tall(ui));
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let below = Layout::top_down(Align::Min);
        let mut both = ui.new_child(UiBuilder::new().max_rect(rect).layout(below));
        both.spacing_mut().item_spacing.y = 0.0;
        cut(&mut both, &[what]);
        cut(&mut both, &[look, goes])
    } else if low(ui) {
        // Where only a part shows, what is in its way comes first.
        cut(ui, &[look, what, goes])
    } else {
        cut(ui, &[what, look, goes])
    };
    counts(ui, on, shown);
}

/// Draws the window again once the time that `shown` tells of `on` reads
/// otherwise, while it is in sight.
pub(super) fn counts(ui: &Ui, on: &Ongoing, shown: Rect) {
    if let Some(at) = on.last
        && ui.is_rect_visible(shown)
    {
        run_status::draw_after(ui, words::reads_so_for(at.elapsed()));
    }
}

/// The sign that one is on, or only its room.
pub(super) fn mark(ui: &mut Ui, look: bool, shown: bool) {
    let pal = Palette::of(ui.ctx());
    let color = if look { pal.changed } else { pal.route };
    let tall = ui.text_style_height(&TextStyle::Body);
    let (rect, _) = ui.allocate_exact_size(vec2(MARK, tall), Sense::hover());
    if shown {
        // Painted: to a screen reader it would be a name that is no word.
        let font = FontId::proportional(16.0);
        let at = rect.center();
        ui.painter()
            .text(at, Align2::CENTER_CENTER, LOOP, font, color);
    }
}

/// `parts` in one row, cut short where they have no room.
pub(super) fn cut(ui: &mut Ui, parts: &[(&str, Color32)]) -> Rect {
    let font = TextStyle::Body.resolve(ui.style());
    let muted = Palette::of(ui.ctx()).muted();
    let mut job = LayoutJob::default();
    for (text, color) in parts.iter().filter(|(text, _)| !text.is_empty()) {
        if !job.is_empty() {
            job.append(" · ", 0.0, TextFormat::simple(font.clone(), muted));
        }
        job.append(text, 0.0, TextFormat::simple(font.clone(), *color));
    }
    ui.add(Label::new(job).selectable(false).truncate()).rect
}
