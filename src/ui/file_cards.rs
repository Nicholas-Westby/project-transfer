//! The files the last check found, on a project's page: a card for what
//! this computer changed, one for what the other one did and one for what
//! both did, each with what moves them. A transfer from here runs without a
//! preview only while every line it takes is in sight and still true
//! (`transfer::seen`); anything else opens the preview as always.

use super::card_parts::{FEW, Go, card, key, title_row};
use super::side_marks::Whose;
use super::theme::Palette;
use super::tour::{self, Target};
use super::widgets::{self, plural};
use super::{App, focus, links, rows, transfer_bar};
use crate::core::{Action, Checked, UiState};
use crate::model::{Direction, Project, ProjectId};
use crate::transfer::TransferRequest;
use crate::transfer::changed::Edit;
use crate::transfer::check::{Found, Side};
use crate::transfer::listed::Listed;
use crate::transfer::seen::Seen;
use egui::{Label, RichText, Ui};
use std::path::Path;

/// The cards stand beside each other from this width on.
const BESIDE: f32 = 700.0;

impl App {
    /// The cards for `p`, if its last check can say which computer changed
    /// what: None where the plain buttons are all there is. Else whether
    /// the keyboard was on a button in them that went or is off.
    pub(super) fn file_cards(&mut self, ui: &mut Ui, s: &UiState, p: &Project) -> Option<bool> {
        let checked = s.changes.checked.get(&p.id).filter(|_| s.me.checks(p.id));
        let c = checked.filter(|c| c.list.recorded)?;
        let description = match &c.found {
            Ok(Found::Same) => None,
            Ok(Found::Newer(n)) => n.description,
            _ => return None,
        };
        let peer = s.selected_peer.and_then(|id| s.peer(id))?;
        let part = |ui: &mut Ui| self.cards(ui, s, p, (&peer.peer.name, c, description));
        Some(focus::watch(ui, "cards", part).1)
    }

    fn cards(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        p: &Project,
        (name, c, description): (&str, &Checked, Option<Side>),
    ) {
        let old = self.view.cards.follow(p.id, &c.list, description);
        let list = self.view.cards.list.clone();
        if old {
            rows::text(ui, |ui| {
                widgets::caution(ui, "The files have changed since this list.");
                links::room(ui);
                let route = Palette::of(ui.ctx()).route;
                let r = widgets::quiet(ui, "Show the new list", Some(route));
                if r.clicked() {
                    self.view.cards.renew(&c.list);
                    let first = c.list.here.first().or(c.list.there.first());
                    self.view.cards.next = first.filter(|_| r.has_focus()).map(key);
                }
            });
            ui.add_space(6.0);
        }
        let sides = [
            (Whose::Here, &list.here, description == Some(Side::Here)),
            (Whose::There, &list.there, description == Some(Side::There)),
        ];
        let any = |(_, files, words): &(Whose, &Vec<Listed>, bool)| !files.is_empty() || *words;
        let shown: Vec<_> = sides.into_iter().filter(any).collect();
        let mut go = None;
        let mut one = |app: &mut App, ui: &mut Ui, i: usize| {
            let (whose, files, words) = shown[i];
            let part = |ui: &mut Ui| app.side_card(ui, s, p, (name, old), (whose, files, words));
            if let Some(g) = focus::keep(ui, ("card", i), part) {
                go = Some(g);
            }
        };
        if shown.len() == 2 && ui.available_width() >= BESIDE {
            ui.columns(2, |cols| (0..2).for_each(|i| one(self, &mut cols[i], i)));
        } else {
            (0..shown.len()).for_each(|i| one(self, ui, i));
        }
        if !list.both.is_empty() {
            let part = |ui: &mut Ui| self.both_card(ui, s, p, name, &list);
            go = focus::keep(ui, "card of both", part).or(go);
        }
        if let Some(go) = go {
            self.go(s, p.id, go);
        }
    }

    fn side_card(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        p: &Project,
        (peer, old): (&str, bool),
        (whose, files, description): (Whose, &[Listed], bool),
    ) -> Option<Go> {
        let at = usize::from(whose == Whose::There);
        // Where what it takes away goes from.
        let on_it = match whose {
            Whose::There => format!("on {}", widgets::this_computer()),
            _ => format!("on {peer}"),
        };
        let (dir, title, verb, to) = match whose {
            Whose::There => (
                Direction::Pull,
                format!("Changed on {peer}"),
                "Pull",
                format!("from {peer}"),
            ),
            _ => (
                Direction::Push,
                format!("Changed on {}", widgets::this_computer()),
                "Push",
                format!("to {peer}"),
            ),
        };
        card(ui, |ui| {
            title_row(ui, whose, &title);
            let whole = self.view.cards.whole[at] || files.len() <= FEW;
            let lines = if whole { files.len() } else { FEW };
            let list = self.view.cards.list.clone();
            for l in &files[..lines] {
                self.line(ui, &list, l);
            }
            if description {
                let other = match whose {
                    Whose::There => format!("the one on {}", widgets::this_computer()),
                    _ => format!("the one on {peer}"),
                };
                let text = format!("The project's description. It replaces {other}.");
                ui.add(Label::new(text).wrap());
            }
            if !whole {
                let all = format!("Show all {}", files.len());
                let route = Palette::of(ui.ctx()).route;
                let r = focus::keep(ui, "all", |ui| widgets::quiet(ui, &all, Some(route)));
                if r.clicked() {
                    self.view.cards.whole[at] = true;
                    self.view.cards.next = r.has_focus().then(|| key(&files[lines]));
                }
            }
            ui.add_space(6.0);
            let unticked = &self.view.cards.unticked;
            let ticked: Vec<Listed> = files
                .iter()
                .filter(|l| !unticked.contains(&key(l)))
                .cloned()
                .collect();
            // Files changed on both are chosen one by one, so they stay out.
            let apart = !files.is_empty() && !list.both.is_empty();
            let some = ticked.len() < files.len();
            let chosen = some || apart;
            let gone = ticked.iter().filter(|l| l.edit == Edit::Removed).count() as u64;
            let kept = ticked.len() as u64 - gone;
            let mixed = files.is_empty() && !list.both.is_empty();
            // A repository goes with all its history, which this can't show.
            let repo = |l: &Listed| l.edit == Edit::Removed && Path::new(&l.rel).ends_with(".git");
            let sure = whole && !list.cut && !old && !mixed && !ticked.iter().any(repo);
            let label = match (sure, kept, gone) {
                (false, 0, 0) if mixed => "Review the description…".into(),
                (false, 0, 0) => "Nothing ticked".into(),
                (false, ..) => format!(
                    "Review {}…",
                    plural(ticked.len() as u64, "change", "changes")
                ),
                (true, 0, 0) if description && !chosen => format!("{verb} description {to}"),
                (true, 0, 0) => "Nothing ticked".into(),
                (true, n, 0) => format!("{verb} {} {to}", plural(n, "change", "changes")),
                (true, 0, n) => format!("Delete {} {on_it}", plural(n, "file", "files")),
                (true, n, r) => format!(
                    "{verb} {}, delete {} {on_it}",
                    plural(n, "change", "changes"),
                    plural(r, "file", "files")
                ),
            };
            let deletes = sure && gone > 0;
            let why = transfer_bar::blocked(s, p, dir);
            let settling = self.view.cards.settling();
            if let Some(left) = settling {
                ui.ctx().request_repaint_after(left);
            }
            let something = !ticked.is_empty() || (description && !chosen);
            let on = why.is_none() && settling.is_none() && something;
            let pal = Palette::of(ui.ctx());
            let paint = if deletes { pal.danger } else { pal.primary };
            let r = focus::keep(ui, "go", |ui| widgets::held(ui, on, &label, paint));
            if !self.view.cards.more {
                let target = match dir {
                    Direction::Push => Target::Push,
                    Direction::Pull => Target::Pull,
                };
                tour::mark(ui, target, &r);
            }
            let note = match (&why, some) {
                _ if self.view.cards.going(dir) => match dir {
                    Direction::Push => "Pushing…",
                    Direction::Pull => "Pulling…",
                },
                (Some(why), _) => why.as_str(),
                (None, true) if list.cut => {
                    "Only the ticked files go. More changed than fit here: the review has them \
                     all, those unticked."
                }
                (None, true) => "Only the ticked files go. Everything else stays as it is.",
                (None, false) if apart => {
                    "Files changed on both stay as they are, and so do the description and \
                     commands."
                }
                (None, false) => "Commands are brought in line on both computers.",
            };
            let muted = Palette::of(ui.ctx()).muted();
            ui.add(Label::new(RichText::new(note).small().color(muted)).wrap());
            r.clicked().then(|| Go {
                dir,
                seen: (sure || chosen).then_some(Seen {
                    files: ticked,
                    description: description && !chosen,
                    review: !sure,
                }),
                chosen,
            })
        })
    }

    fn go(&mut self, s: &UiState, project: ProjectId, go: Go) {
        let Some(peer) = s.selected_peer else {
            return;
        };
        let req = TransferRequest {
            peer,
            project,
            direction: go.dir,
            send_everything: false,
            only_chosen: go.chosen,
        };
        self.view.last_request = Some(req.clone());
        self.view.preview_find.clear();
        let seen = go.seen.as_ref();
        // Which copy stays is a question only both copies can answer.
        let both = &self.view.cards.list.both;
        self.view.compare = seen.and_then(|s| match &s.files[..] {
            [one] if both.iter().any(|(l, _)| l == one) => Some((req.clone(), one.clone())),
            _ => None,
        });
        self.view
            .cards
            .start(go.dir, seen.is_some_and(|s| !s.review));
        self.act(match go.seen {
            Some(seen) => Action::Transfer(req, seen),
            None => Action::Prepare(req),
        });
    }
}
