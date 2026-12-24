//! The computer picker at the top: which paired computer transfers go to,
//! and the way to pair or manage computers.

use super::session_bar::peer_status;
use super::theme::{Palette, semibold};
use super::tips::Tips as _;
use super::widgets::{self, dot};
use super::{App, Sheet, links, menu, pair_again, remote_rows, rows};
use crate::core::{Action, PeerView, UiState};
use crate::transfer::projects::now_ms;
use egui::{Atom, Button, FontId, IdSalt, Response, RichText, Role, Ui, Vec2, WidgetInfo};

/// The square a status dot takes, as `widgets::dot` draws it.
const DOT: f32 = 10.0;
/// How wide `widgets::chevron` draws, and how far it sits from the name.
const CHEVRON: f32 = 7.0;
const CHEVRON_GAP: f32 = 7.0;
/// The least a long name is cut to, with its dot and chevron: enough to
/// tell by and to click.
const LEAST: f32 = 120.0;

fn selected(s: &UiState) -> Option<&PeerView> {
    s.selected_peer.and_then(|id| s.peer(id))
}

/// What the picker says, and the status after it.
fn said(s: &UiState) -> (String, String) {
    match selected(s) {
        Some(p) => (p.peer.name.clone(), peer_status(p, now_ms())),
        None if s.peers.is_empty() => ("Pair a computer".into(), "Not paired yet".into()),
        None => ("Choose a computer".into(), "No computer selected".into()),
    }
}

fn named(label: &str) -> RichText {
    RichText::new(label).font(FontId::new(15.0, semibold()))
}

/// How wide the picker and its status are with nothing cut short.
pub(super) fn width(ui: &Ui, s: &UiState) -> f32 {
    let (label, status) = said(s);
    let name = widgets::text_width(ui, named(&label));
    let picker = DOT + ui.spacing().item_spacing.x + name + CHEVRON_GAP + CHEVRON;
    picker + links::gap(ui) + widgets::text_width(ui, RichText::new(status))
}

impl App {
    pub(super) fn peer_picker(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        let selected = selected(s);
        let dot_color = match selected {
            Some(p) if p.online => pal.added,
            _ => pal.muted(),
        };
        let (label, status) = said(s);
        // The dot and the chevron are drawn inside the button, so its
        // highlight and its click take in the whole control. The name keeps
        // the place a dot beside it gave it.
        let spacing = ui.spacing();
        let dot_room = Vec2::new(DOT + spacing.item_spacing.x - spacing.icon_spacing, DOT);
        let chevron_room = Vec2::new(CHEVRON_GAP - spacing.icon_spacing + CHEVRON, CHEVRON);
        let atoms = (
            Atom::custom(IdSalt::new("peer dot"), dot_room),
            named(&label).color(pal.ink),
            Atom::custom(IdSalt::new("peer chevron"), chevron_room),
        );
        // A long name gives way to the status after it.
        let after = links::gap(ui) + widgets::text_width(ui, RichText::new(&status));
        let room = (ui.available_width() - after).max(LEAST);
        let button = ui.scope(|ui| {
            ui.set_max_width(room);
            widgets::frameless(ui, Button::new(atoms).truncate())
        });
        let mut button = button.inner;
        let whole = button.intrinsic_size().unwrap_or_default().x;
        if whole > button.rect.width() + 0.5 {
            button = button.tip(&label);
        }
        super::tour::mark(ui, super::tour::Target::Peer, &button);
        let (rect, mid) = (button.rect, button.rect.center().y);
        let dot_at = egui::pos2(rect.left() + DOT / 2.0, mid);
        ui.painter()
            .circle_filled(dot_at, DOT / 2.0 - 1.0, dot_color);
        let chevron_at = egui::pos2(rect.right() - CHEVRON / 2.0, mid);
        widgets::chevron(ui, chevron_at, true, pal.muted());
        // Its name starts with the words it shows, which voice control
        // goes by; its value is the computer chosen.
        let called = match selected {
            Some(_) => format!("{label}, choose a computer"),
            None => label.clone(),
        };
        button.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, &called));
        if let Some(p) = selected {
            let value = p.peer.name.clone();
            ui.ctx()
                .accesskit_node_builder(button.id, |n| n.set_value(value));
        }
        links::room(ui);
        widgets::muted(ui, status);

        let start = s
            .peers
            .iter()
            .position(|p| Some(p.peer.id) == s.selected_peer);
        // With room for the bar that scrolls it, which the smallest window
        // needs for a few computers already.
        let most = menu::room(ui, &button).x - ui.spacing().scroll.allocated_width();
        let menu = menu::under(&button, &called).width(300.0);
        menu.start(start.unwrap_or_default()).show(|ui| {
            ui.set_min_width(most.min(280.0));
            if s.peers.is_empty() {
                menu::note(ui, "No paired computers yet.");
            }
            for p in &s.peers {
                let is_selected = Some(p.peer.id) == s.selected_peer;
                let r = computer(ui, p, is_selected, most);
                if r.clicked() && !is_selected {
                    // A computer chosen by hand replaces a Dock pick still
                    // waiting for another.
                    self.view.dock_pending = None;
                    self.act(Action::SelectPeer(p.peer.id));
                }
            }
            ui.separator();
            // Here too: the bar's own links give way when it is crowded.
            if let Some((peer, _)) = remote_rows::offered(s) {
                let item = format!("Remote commands on {}…", peer.peer.name);
                if ui.button(item).clicked() {
                    self.view.sheet = Sheet::RemoteCommands;
                }
            }
            if let Some(p) = selected.filter(|p| p.peer.must_pair_again())
                && ui.button(format!("Pair {} again…", p.peer.name)).clicked()
            {
                self.view.sheet = pair_again::sheet(s, p, false);
            }
            if ui.button("Pair another computer…").clicked() {
                self.view.sheet = Sheet::Computers;
            }
            if !s.peers.is_empty() && ui.button("Manage paired computers…").clicked() {
                self.view.sheet = Sheet::Computers;
            }
        });
    }
}

/// `p` in the menu of computers, which has `most` points of room. A name
/// that is long for that has the status under it instead of beside it, and
/// goes on to more lines: names that differ at their ends must show whole.
fn computer(ui: &mut Ui, p: &PeerView, chosen: bool, most: f32) -> Response {
    let pal = Palette::of(ui.ctx());
    let status = RichText::new(peer_status(p, now_ms())).small();
    let (gap, pad) = (ui.spacing().item_spacing.x, ui.spacing().button_padding.x);
    let room = most - DOT - gap;
    let button = 2.0 * pad + widgets::text_width(ui, p.peer.name.as_str());
    let beside = button + gap + widgets::text_width(ui, status.clone()) <= room;
    let status = status.color(pal.muted());
    let name = |ui: &mut Ui| {
        let text = RichText::new(&p.peer.name).color(pal.ink);
        super::marks::choice(ui, chosen, text)
    };
    let row = ui.horizontal(|ui| {
        dot(ui, if p.online { pal.added } else { pal.muted() });
        if beside {
            let r = name(ui);
            ui.label(status);
            return r;
        }
        let both = ui.vertical(|ui| {
            ui.set_max_width(room);
            let r = name(ui);
            // Under the words of the name, not the edge of its box.
            rows::text(ui, |ui| {
                ui.add_space(pad);
                ui.label(status);
            });
            // Nearer its own name than the next one.
            ui.add_space(6.0);
            r
        });
        both.inner
    });
    row.inner
}
