//! The files the last check found, on a project's page: a card for what
//! this computer changed, one for what the other one did and one for what
//! both did, each with what moves its own files and nothing that another
//! card has. A transfer from here runs without a preview only while every
//! line it takes is in sight and still true (`transfer::seen`); anything
//! else opens the preview.

use super::card_parts::{FEW, Go, card, key, title_row};
use super::card_words::Moves;
use super::side_marks::Whose;
use super::theme::Palette;
use super::tour::{self, Target};
use super::{App, focus, links, rows, transfer_bar, widgets};
use crate::core::{Action, Checked, UiState};
use crate::model::{Direction, Peer, Project, ProjectId};
use crate::transfer::TransferRequest;
use crate::transfer::changed::Edit;
use crate::transfer::check::{Found, Side};
use crate::transfer::listed::Listed;
use crate::transfer::seen::Seen;
use egui::{Label, RichText, Ui};
use std::path::Path;

/// The cards stand beside each other from this width on.
const BESIDE: f32 = 700.0;

/// What one computer changed, for its card.
struct Changed<'a> {
    whose: Whose,
    files: &'a [Listed],
    /// It edited the project's description later.
    description: bool,
    /// How many files it changed, where they are more than `files` has.
    counted: Option<u64>,
    /// The other computer changed something too, or both did.
    apart: bool,
}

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
        let part = |ui: &mut Ui| self.cards(ui, s, p, (&peer.peer, c, description));
        Some(focus::watch(ui, "cards", part).1)
    }

    fn cards(
        &mut self,
        ui: &mut Ui,
        s: &UiState,
        p: &Project,
        (peer, c, description): (&Peer, &Checked, Option<Side>),
    ) {
        let name = peer.name.as_str();
        let of = (p.id, peer.id);
        let old = self.view.cards.follow(of, &c.list, description);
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
        let counted = c.counts().unwrap_or_default();
        let sides = [
            Changed {
                whose: Whose::Here,
                files: &list.here,
                description: description == Some(Side::Here),
                counted: list.cut_here.then_some(counted.here),
                apart: !list.there.is_empty() || !list.both.is_empty() || list.cut_there,
            },
            Changed {
                whose: Whose::There,
                files: &list.there,
                description: description == Some(Side::There),
                counted: list.cut_there.then_some(counted.there),
                apart: !list.here.is_empty() || !list.both.is_empty() || list.cut_here,
            },
        ];
        let any = |c: &Changed| !c.files.is_empty() || c.description;
        let shown: Vec<_> = sides.into_iter().filter(any).collect();
        let mut go = None;
        let mut one = |app: &mut App, ui: &mut Ui, i: usize| {
            let part = |ui: &mut Ui| app.side_card(ui, s, p, (name, old), &shown[i]);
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
        changed: &Changed,
    ) -> Option<Go> {
        let files = changed.files;
        let at = usize::from(changed.whose == Whose::There);
        let (dir, title) = match changed.whose {
            Whose::There => (Direction::Pull, format!("Changed on {peer}")),
            _ => {
                let title = format!("Changed on {}", widgets::this_computer());
                (Direction::Push, title)
            }
        };
        card(ui, |ui| {
            title_row(ui, changed.whose, &title);
            if changed.description {
                self.description_line(ui);
            }
            let whole = self.view.cards.whole[at] || files.len() <= FEW;
            let lines = if whole { files.len() } else { FEW };
            let by = [Side::Here, Side::There][at];
            for l in &files[..lines] {
                if self.line(ui, p, l, by) {
                    self.open_listed(s, p, l, Some(by));
                }
            }
            if !whole {
                let all = match changed.counted {
                    Some(_) => format!("Show the first {}", files.len()),
                    None => format!("Show all {}", files.len()),
                };
                let route = Palette::of(ui.ctx()).route;
                let r = focus::keep(ui, "all", |ui| widgets::quiet(ui, &all, Some(route)));
                if r.clicked() {
                    self.view.cards.whole[at] = true;
                    self.view.cards.next = r.has_focus().then(|| key(&files[lines]));
                }
            }
            ui.add_space(6.0);
            let cards = &self.view.cards;
            let off = |l: &Listed| cards.unticked.contains(&key(l));
            let ticked = || files.iter().filter(|l| !off(l));
            let (listed, on) = (files.len() as u64, ticked().count() as u64);
            let gone = ticked().filter(|l| l.edit == Edit::Removed).count() as u64;
            let unlisted = changed.counted.map_or(0, |n| n.saturating_sub(listed));
            let description = changed.description && !cards.no_description;
            // A repository goes with all its history, which this can't show.
            let repo = |l: &Listed| l.edit == Edit::Removed && Path::new(&l.rel).ends_with(".git");
            let cut = changed.counted.is_some();
            let moves = Moves {
                dir,
                peer,
                files: [on - gone + unlisted, gone],
                description,
                sure: whole && !cut && !old && !ticked().any(repo),
                some: on < listed || description != changed.description,
                apart: changed.apart,
                cut,
            };
            let label = moves.label();
            let deletes = moves.sure && gone > 0;
            let why = transfer_bar::blocked(s, p, dir);
            let settling = self.view.cards.settling();
            if let Some(left) = settling {
                ui.ctx().request_repaint_after(left);
            }
            let something = moves.files != [0, 0] || description;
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
            let note = match (&why, dir) {
                (_, Direction::Push) if self.view.cards.going(dir) => "Pushing…",
                (_, Direction::Pull) if self.view.cards.going(dir) => "Pulling…",
                (Some(why), _) => why.as_str(),
                (None, _) => moves.note(),
            };
            let muted = Palette::of(ui.ctx()).muted();
            ui.add(Label::new(RichText::new(note).small().color(muted)).wrap());
            r.clicked().then(|| {
                let left = files.iter().filter(|l| off(l));
                let seen = Seen {
                    files: ticked().cloned().collect(),
                    left: left.cloned().collect(),
                    description,
                    review: !moves.sure,
                    cut,
                    over: false,
                };
                let chosen = moves.chosen();
                Go { dir, seen, chosen }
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
        // Which copy stays is a question only both copies can answer.
        let one = go.seen.files.first().filter(|_| go.seen.over);
        self.view.compare = one.map(|l| (req.clone(), l.clone()));
        self.view.cards.start(go.dir, !go.seen.review);
        self.act(Action::Transfer(req, go.seen));
    }
}
