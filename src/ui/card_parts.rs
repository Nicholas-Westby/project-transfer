//! What the cards on a project's page are made of (`file_cards`): the list
//! they show with its ticks, the box, title and lines of one, and the card
//! for files that changed on both computers.

use super::path_cut::path_cut;
use super::side_marks::{self, Whose};
use super::theme::{self, Palette, semibold};
use super::{App, focus, held, rows, said, tick_mark, transfer_bar, widgets};
use crate::core::UiState;
use crate::model::{Direction, FolderId, Project, ProjectId};
use crate::transfer::changed::Edit;
use crate::transfer::check::Side;
use crate::transfer::listed::{Listed, Listing};
use crate::transfer::seen::Seen;
use egui::{Align, FontId, Frame, Label, Layout, Margin, RichText, Stroke, Ui};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// How many lines a card shows before its user asks for the rest.
pub(super) const FEW: usize = 8;

/// A list that changed under the pointer takes no click for this long.
const SETTLE: Duration = Duration::from_secs(1);

/// How long a transfer from the list runs before a sheet shows it.
const QUIET: Duration = Duration::from_millis(500);

/// What a card's button does.
pub(super) struct Go {
    pub(super) dir: Direction,
    /// Everything it takes was in sight. Without it, the preview opens.
    pub(super) seen: Option<Seen>,
    pub(super) chosen: bool,
}

/// The list a project's page shows, and what its user did with it.
#[derive(Clone, Debug, Default)]
pub struct Cards {
    project: Option<ProjectId>,
    pub(super) list: Arc<Listing>,
    /// Where the description was edited later.
    description: Option<Side>,
    since: Option<Instant>,
    pub(super) unticked: HashSet<(FolderId, String)>,
    /// A transfer was started from this list.
    sent: bool,
    /// Which way it went, and when, if no preview comes first.
    went: Option<(Direction, Instant)>,
    /// It runs, and no sheet says so yet.
    pub(super) quiet: bool,
    /// The cards that show every line: this computer's, the other one's.
    pub(super) whole: [bool; 2],
    /// The other ways to transfer show too.
    pub(super) more: bool,
    /// The line that takes the keyboard off a button which went once it had
    /// brought it.
    pub(super) next: Option<(FolderId, String)>,
}

pub(super) fn key(l: &Listed) -> (FolderId, String) {
    (l.folder, l.rel.clone())
}

impl Cards {
    /// Takes in what the last check found. With ticks taken away the list
    /// stays until its user asks for the new one. Returns whether this one
    /// is out of date.
    pub(super) fn follow(
        &mut self,
        project: ProjectId,
        list: &Arc<Listing>,
        description: Option<Side>,
    ) -> bool {
        if self.project != Some(project) {
            *self = Cards {
                project: Some(project),
                list: list.clone(),
                description,
                ..Default::default()
            };
        }
        if std::mem::replace(&mut self.description, description) != description {
            self.since = Some(Instant::now());
        }
        if Arc::ptr_eq(&self.list, list) || self.list == *list {
            return false;
        }
        if self.unticked.is_empty() {
            self.renew(list);
            return false;
        }
        if !self.sent {
            return true;
        }
        // What its user sent from this list is why it changed. What they
        // left out stays unticked in the new one.
        let mut left = std::mem::take(&mut self.unticked);
        self.renew(list);
        let all = list.here.iter().chain(&list.there);
        let there: HashSet<_> = all.map(key).collect();
        left.retain(|k| there.contains(k));
        self.unticked = left;
        false
    }

    pub(super) fn renew(&mut self, list: &Arc<Listing>) {
        self.list = list.clone();
        self.since = Some(Instant::now());
        self.unticked.clear();
        self.sent = false;
        self.whole = [false; 2];
        self.next = None;
    }

    pub(super) fn settling(&self) -> Option<Duration> {
        SETTLE.checked_sub(self.since?.elapsed())
    }

    /// A transfer starts from this list, `at_once` or with a preview first.
    pub(super) fn start(&mut self, dir: Direction, at_once: bool) {
        self.sent = true;
        self.went = at_once.then(|| (dir, Instant::now()));
        if at_once {
            // A second click would find the first one still at work.
            self.since = Some(Instant::now());
        }
    }

    /// How long the card alone still says that it runs.
    pub(super) fn starting(&self) -> Option<Duration> {
        QUIET.checked_sub(self.went?.1.elapsed())
    }

    /// Whether it is this way that a transfer runs with no sheet yet.
    pub(super) fn going(&self, dir: Direction) -> bool {
        self.quiet && self.went.is_some_and(|(way, _)| way == dir)
    }
}

/// A file's path, after its folder's name where the project has several.
pub(super) fn full(list: &Listing, l: &Listed) -> String {
    let rel = crate::plain::line(&l.rel);
    match list.place(l.folder) {
        Some(place) => format!("{place}/{rel}"),
        None => rel.to_string(),
    }
}

pub(super) fn title_row(ui: &mut Ui, whose: Whose, title: &str) {
    let r = ui.horizontal_wrapped(|ui| {
        side_marks::show(ui, whose);
        let font = FontId::new(15.0, semibold());
        let color = whose.color(&Palette::of(ui.ctx()));
        ui.label(RichText::new(title).font(font).color(color))
    });
    said::heading(ui, &r.inner, title, 2);
}

pub(super) fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let pal = Palette::of(ui.ctx());
    let form = theme::form(ui.ctx());
    Frame::new()
        .fill(pal.ground)
        .stroke(Stroke::new(1.0, pal.border()))
        .corner_radius(form.sheet_radius)
        .inner_margin(Margin::symmetric(14, 12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Beside another card its text would be stretched to both edges.
            ui.with_layout(Layout::top_down(Align::Min), add).inner
        })
        .inner
}

impl App {
    /// A file with a box to tick, and what happened to it.
    pub(super) fn line(&mut self, ui: &mut Ui, list: &Listing, l: &Listed) {
        let pal = Palette::of(ui.ctx());
        let (word, color) = match l.edit {
            Edit::Added => ("new", pal.added),
            Edit::Changed => ("changed", pal.changed),
            Edit::Removed => ("removed", pal.removed),
        };
        let path = full(list, l);
        let mut on = !self.view.cards.unticked.contains(&key(l));
        // The next check may find a file that goes above it.
        let r = focus::keep(ui, ("file", l.folder, &l.rel), |ui| {
            let ends = rows::Ends::new(ui, ("file line", l.folder, &l.rel)).truncate();
            let line = |ui: &mut Ui| {
                let mark = ui.spacing().icon_width + ui.spacing().icon_spacing;
                let room = ui.available_width() - mark;
                let fits = |t: &str| widgets::text_width(ui, widgets::small_mono(t)) <= room;
                let cut = path_cut(&path, fits);
                tick_mark::checkbox(ui, &mut on, widgets::small_mono(cut))
            };
            ends.show(ui, line, |ui| {
                ui.label(RichText::new(word).small().color(color))
            })
            .0
        });
        if self.view.cards.next.take_if(|k| *k == key(l)).is_some() {
            r.request_focus();
        }
        said::checkbox(&r, on, &format!("{path}, {word}"));
        if r.changed() {
            match on {
                true => self.view.cards.unticked.remove(&key(l)),
                false => self.view.cards.unticked.insert(key(l)),
            };
        }
    }

    /// The files both computers changed: one copy replaces the other, so
    /// each goes by itself and always through the preview.
    pub(super) fn both_card(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        p: &Project,
        peer: &str,
        list: &Listing,
    ) -> Option<Go> {
        let mut go = None;
        card(ui, |ui| {
            title_row(ui, Whose::Both, "Changed on both");
            widgets::small_muted(
                ui,
                "One copy replaces the other. You see both before it does.",
            );
            for (l, _) in list.both.iter().take(FEW) {
                let path = full(list, l);
                ui.add_space(4.0);
                ui.add(Label::new(widgets::small_mono(&path)).wrap());
                focus::keep(ui, ("both", l.folder, &l.rel), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for (dir, words) in [
                            (Direction::Push, format!("Replace the copy on {peer}…")),
                            (Direction::Pull, "Replace the copy on this computer…".into()),
                        ] {
                            let on = transfer_bar::blocked(s, p, dir).is_none()
                                && self.view.cards.settling().is_none();
                            let r = held::button(ui, on, egui::Button::new(&words));
                            if said::named(r, &format!("{words} {path}")).clicked() {
                                let seen = Seen {
                                    files: vec![l.clone()],
                                    description: false,
                                    review: true,
                                };
                                go = Some(Go {
                                    dir,
                                    seen: Some(seen),
                                    chosen: true,
                                });
                            }
                        }
                    })
                });
            }
            let more = list.both.len().saturating_sub(FEW);
            if more > 0 {
                widgets::muted(ui, format!("And {more} more. Push or pull shows them all."));
            }
        });
        go
    }

    /// Folds away what the cards leave to do: Sync, choosing from a preview,
    /// sending everything and the details. It `takes` the keyboard from a
    /// card's button that went or is off: pressed once more, Enter only
    /// opens this.
    pub(super) fn more_ways(&mut self, ui: &mut Ui, s: &UiState, p: &Project, takes: bool) {
        let open = self.view.cards.more;
        let words = if open {
            "Fewer ways to transfer"
        } else {
            "More ways to transfer"
        };
        let r = widgets::quiet(ui, words, Some(Palette::of(ui.ctx()).route));
        if takes {
            r.request_focus();
        }
        let open = said::expansion(ui.ctx(), r.id).unwrap_or(open != r.clicked());
        said::expanded(&r, open);
        self.view.cards.more = open;
        if open {
            ui.add_space(8.0);
            focus::keep(ui, "all ways", |ui| self.transfer_bar(ui, s, p));
        }
    }
}
