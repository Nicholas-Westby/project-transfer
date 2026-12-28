//! Home: how every project of the group that shows stands with the other
//! computer, and the groups to swap between. A row opens its project, where
//! the files and what moves them are.

use super::home_words::{Standing, heading};
use super::side_marks;
use super::theme::{Palette, semibold};
use super::tips::Tips as _;
use super::widgets::{self, ago};
use super::{App, Sheet, changes, focus, links, marks, pair_again, project_view, rows, said};
use crate::core::{Action, PeerView, UiState};
use crate::model::Project;
use crate::model::project_groups::MAIN;
use crate::transfer::projects::now_ms;
use egui::text::LayoutJob;
use egui::{Atom, Atoms, Button, FontId, IdSalt, Rect, Response, RichText};
use egui::{TextFormat, TextStyle, Ui, Vec2};

/// With less room than this, how a project stands goes under its name.
const BESIDE: f32 = 520.0;

impl App {
    pub(super) fn home(&mut self, ui: &mut Ui, s: &UiState) {
        let only_there = super::remote_projects::showing(s);
        if s.projects.is_empty() && only_there.is_empty() {
            return self.no_projects(ui, s.peers.is_empty());
        }
        let shown: Vec<Project> = self.shown(s).into_iter().cloned().collect();
        let peer = s.selected_peer.and_then(|id| s.peer(id));
        let name = peer.map_or("", |p| p.peer.name.as_str());
        let checks = s.me.watch.on && peer.is_some();
        let all: Vec<Standing> = shown
            .iter()
            .map(|p| Standing::of(s.changes.checked.get(&p.id), name))
            .collect();
        let title = match peer {
            None if s.peers.is_empty() => "Pair a computer to begin".to_string(),
            None => "Choose a computer".into(),
            Some(p) if !p.online => format!("{name} is offline"),
            Some(_) if s.projects.is_empty() => "No projects here yet".into(),
            Some(_) if !checks => "Your projects".into(),
            Some(_) if shown.is_empty() => {
                let group = self.groups(s).showing().map_or(MAIN, |g| g.name.as_str());
                format!("{group} is empty")
            }
            Some(_) => heading(&all, name),
        };
        let r = widgets::heading(ui, title);
        said::polite(ui, &r);
        ui.add_space(2.0);
        let nothing = shown.is_empty() && (checks || s.projects.is_empty());
        focus::keep(ui, "home checks", |ui| match nothing {
            // Nothing here to check.
            true => {}
            false => self.home_checks(ui, s, peer, checks),
        });
        // Without a project there is nothing to group or to move either.
        if !(s.projects.is_empty() && self.groups(s).groups.is_empty()) {
            ui.add_space(12.0);
            focus::keep(ui, "home groups", |ui| self.group_tabs(ui, s));
        }
        ui.add_space(8.0);
        let online = peer.is_some_and(|p| p.online);
        let mut open = None;
        let mut first = None;
        let part = |ui: &mut Ui| {
            if shown.is_empty() {
                widgets::muted(ui, "Move projects here from the group they are in.");
                ui.add_space(6.0);
                if ui.button("Choose projects to move…").clicked() {
                    let draft = super::groups_sheet::Draft::to_move(self.groups(s));
                    self.view.sheet = Sheet::ProjectGroups(draft);
                }
            }
            for (p, standing) in shown.iter().zip(&all) {
                let standing = checks.then_some(standing);
                let one = |ui: &mut Ui| row(ui, s, p, standing, (name, online));
                let r = focus::keep(ui, ("home row", p.id), one);
                if r.clicked() {
                    open = Some((p.id, r.has_focus()));
                }
                first.get_or_insert(r);
            }
        };
        // With nothing in it, the part would still take room.
        let lost = !s.projects.is_empty() && focus::watch(ui, "home projects", part).1;
        // The first ones came where the button to choose them was.
        if let Some(r) = first.filter(|_| lost) {
            r.request_focus();
        }
        if !only_there.is_empty() {
            let count = widgets::plural(only_there.len() as u64, "project is", "projects are");
            let names: Vec<&str> = only_there.iter().take(5).map(|(_, n)| n.as_str()).collect();
            let more = match only_there.len() - names.len() {
                0 => String::new(),
                n => format!(" and {n} more"),
            };
            ui.add_space(8.0);
            rows::text(ui, |ui| {
                side_marks::show(ui, side_marks::Whose::There);
                widgets::muted(
                    ui,
                    format!(
                        "{count} only on {name}: {}{more}. Pull in the list on the left copies {} \
                         here.",
                        names.join(", "),
                        if only_there.len() == 1 { "it" } else { "one" }
                    ),
                );
            });
        }
        if let Some((id, by_key)) = open {
            self.show_project(Some(id));
            self.view.row_focus.take_if(|_| !by_key);
        }
    }

    /// The line under the heading: what comes next, or when it was checked.
    fn home_checks(&mut self, ui: &mut Ui, s: &UiState, peer: Option<&PeerView>, checks: bool) {
        let Some(peer) = peer else {
            if s.peers.is_empty() {
                widgets::muted(
                    ui,
                    "Projects are copied between two computers on your network.",
                );
                ui.add_space(8.0);
                if widgets::primary(ui, "Pair a computer").clicked() {
                    self.view.sheet = Sheet::Computers;
                }
            } else {
                widgets::muted(ui, "Pick one in the bar above to see what differs.");
            }
            return;
        };
        // The oldest: nothing shown here is older than what it says.
        let shown = self.shown(s);
        let times = shown.iter().filter_map(|p| s.changes.checked.get(&p.id));
        let oldest = times.map(|c| c.at_ms).min();
        if !peer.online {
            let then = "Open Project Transfer there to continue.";
            widgets::muted(ui, pair_again::out_of_reach(peer, then));
            if let Some(at) = oldest.filter(|_| checks) {
                let when = ago(now_ms(), at);
                widgets::muted(ui, format!("What shows here is from {when}."));
            }
            return;
        }
        if !checks {
            widgets::muted(ui, "Checks for changes are off. Settings turns them on.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            let checking = s.changes.checking;
            if let Some(id) = checking {
                let what = s.project(id).map_or("a project", |p| p.name.as_str());
                said::spinner(ui, 12.0, "Working");
                widgets::muted(ui, format!("Checking {what}…"));
            } else if let Some(at) = oldest {
                widgets::muted(ui, format!("Checked {}.", ago(now_ms(), at)));
                links::room(ui);
                rows::room_for(ui, widgets::text_width(ui, changes::CHECK_NOW));
            }
            let route = Palette::of(ui.ctx()).route;
            let now = |ui: &mut Ui| widgets::quiet(ui, changes::CHECK_NOW, Some(route));
            let now = checking.is_none().then_some(now);
            if focus::comes_back(ui, "check now", now).is_some_and(|r| r.clicked()) {
                self.act(Action::CheckChanges(None));
            }
        });
    }

    /// The groups side by side, and the way to manage them.
    fn group_tabs(&mut self, ui: &mut Ui, s: &UiState) {
        let groups = self.groups(s).clone();
        let now = groups.showing().map(|g| g.id);
        let count = |id| s.projects.iter().filter(|p| groups.of(p.id) == id).count();
        let mut show = None;
        ui.horizontal_wrapped(|ui| {
            let named = groups.groups.iter().map(|g| (Some(g.id), g.name.as_str()));
            for (id, name) in std::iter::once((None, MAIN)).chain(named) {
                let text = format!("{name} ({})", count(id));
                let pad = 2.0 * ui.spacing().button_padding.x;
                rows::room_for(ui, widgets::text_width(ui, text.as_str()) + pad);
                let choice = |ui: &mut Ui| marks::choice(ui, id == now, text);
                if focus::keep(ui, ("home group", id), choice).clicked() {
                    show = Some(id);
                }
            }
            // The last two stay themselves however many groups come first.
            let mut link = |words| {
                links::room(ui);
                rows::room_for(ui, widgets::text_width(ui, words));
                focus::keep(ui, words, |ui| widgets::quiet(ui, words, None))
            };
            let new = link("New group…")
                .tip("Keep some projects out of sight until you show their group.");
            if new.clicked() {
                self.view.sheet = Sheet::ProjectGroup(super::group_sheet::Draft::new(vec![]));
            }
            if link("Manage groups…").clicked() {
                let draft = super::groups_sheet::Draft::new(&groups);
                self.view.sheet = Sheet::ProjectGroups(draft);
            }
        });
        if let Some(to) = show {
            self.show_group(s, to);
        }
    }
}

/// One project.
/// Offline, how it stands is from the last check, so it shows without colour.
fn row(
    ui: &mut Ui,
    s: &UiState,
    p: &Project,
    standing: Option<&Standing>,
    (peer, online): (&str, bool),
) -> Response {
    let pal = Palette::of(ui.ctx());
    let color = |whose: side_marks::Whose| match online {
        true => whose.color(&pal),
        false => pal.muted(),
    };
    let width = ui.available_width();
    let beside = width >= BESIDE;
    let small = TextStyle::Small.resolve(ui.style());
    let last = project_view::last_words(s, p);
    let mut name = LayoutJob::default();
    let strong = TextFormat::simple(FontId::new(15.0, semibold()), pal.ink);
    name.append(&p.name, 0.0, strong);
    name.append(
        &format!("\n{last}"),
        0.0,
        TextFormat::simple(small, pal.muted()),
    );
    let mut atoms = Atoms::new((name, Atom::grow()));
    let mut drawn = Vec::new();
    if let (Some(standing), true) = (standing, beside) {
        match standing {
            Standing::Differs(parts) => {
                for (i, (whose, words)) in parts.iter().enumerate() {
                    let mark = IdSalt::new(("mark", i));
                    let mut room = side_marks::room(*whose);
                    // Between what goes one way and what goes the other.
                    room.x += if i > 0 { 14.0 } else { 0.0 };
                    atoms.push_right(Atom::custom(mark, room));
                    atoms.push_right(RichText::new(words).color(color(*whose)));
                    drawn.push((mark, *whose));
                }
            }
            Standing::Same => {
                atoms.push_right(RichText::new("✓").color(pal.added));
                atoms.push_right(RichText::new(standing.words(peer)).color(pal.muted()));
            }
            _ => atoms.push_right(RichText::new(standing.words(peer)).color(pal.muted())),
        }
    }
    let laid = Button::new(atoms)
        .min_size(Vec2::new(width, 46.0))
        .wrap()
        .atom_ui(ui);
    for (mark, whose) in drawn {
        if let Some(rect) = laid.rect(mark) {
            let wide = Vec2::new(side_marks::room(whose).x, 0.0);
            let at = Rect::from_min_max(rect.right_top() - wide, rect.max);
            side_marks::draw(ui.painter(), at, whose, color(whose));
        }
    }
    let how = standing
        .map(|w| format!("{}. ", w.words(peer)))
        .unwrap_or_default();
    let r = said::named(laid.response, &format!("{}. {how}{last}", p.name));
    focus::note(ui, r.id, r.rect);
    if let (Some(standing), false) = (standing, beside) {
        rows::text(ui, |ui| match standing {
            Standing::Differs(parts) => {
                for (whose, words) in parts {
                    side_marks::show(ui, *whose);
                    widgets::colored(ui, words, color(*whose));
                }
            }
            _ => {
                widgets::muted(ui, standing.words(peer));
            }
        });
    }
    r
}
