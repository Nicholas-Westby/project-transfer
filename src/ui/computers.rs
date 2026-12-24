//! Computers on this network and paired ones: pair, unpair, permissions,
//! and adding one by address when discovery can't see it.

use super::said;
use super::session_bar::peer_status;
use super::theme::Palette;
use super::tick_mark;
use super::widgets::{self, dot};
use super::{App, Confirm, Sheet, dialogs, focus, pair_again, rows, tour};
use crate::core::{Action, PeerView, UiState};
use crate::model::{InstanceId, Permissions};
use crate::transfer::projects::now_ms;
use egui::{RichText, TextEdit, Ui};

pub const NO_PEERS: &str =
    "Open Project Transfer on another computer on this network. It will show up here.";

/// Pull only, both ways: overwriting files is something each side opts into.
const PULL_ONLY: Permissions = Permissions {
    may_push_to_me: false,
    may_pull_from_me: true,
};

impl App {
    pub(super) fn computers_sheet(&mut self, ui: &mut Ui, s: &UiState) {
        let r = dialogs::sheet(ui, "computers", 560.0, true, |ui| {
            dialogs::sheet_title(ui, "Computers");
            dialogs::sheet_body(ui, |ui| {
                // Room for the scroll bar, so right-aligned buttons stay clear of it.
                egui::Frame::new()
                    .inner_margin(egui::Margin {
                        right: 16,
                        ..Default::default()
                    })
                    .show(ui, |ui| {
                        let found = ui.scope(|ui| self.discovered_list(ui, s)).response;
                        tour::mark(ui, tour::Target::Nearby, &found);
                        ui.add_space(14.0);
                        focus::keep(ui, "by address", |ui| self.add_by_address(ui, s));
                        ui.add_space(18.0);
                        self.paired_list(ui, s);
                    });
            });
            ui.add_space(12.0);
            let offer = |ui: &mut Ui| tour::offer_beside(ui, tour::Topic::Computers);
            dialogs::status_row(ui, offer, |ui| ui.button("Close").clicked())
        });
        if (r.inner || r.dismissed) && self.view.sheet == Sheet::Computers {
            self.view.sheet = Sheet::None;
        }
    }

    fn discovered_list(&mut self, ui: &mut Ui, s: &UiState) {
        widgets::section(ui, "On this network");
        let new: Vec<_> = s
            .discovered
            .iter()
            .filter(|d| d.id != s.me.id && s.peer(d.id).is_none())
            .collect();
        if new.is_empty() {
            said::busy(ui, NO_PEERS);
            return;
        }
        for d in new {
            let about = |ui: &mut Ui| {
                ui.label(RichText::new(&d.name).color(Palette::of(ui.ctx()).ink));
                if let Some(relay) = d.via {
                    widgets::small_muted(ui, format!("through {}", relay_name(s, relay)));
                } else if let Some(a) = d.addrs.first() {
                    ui.label(
                        widgets::mono(a.to_string())
                            .small()
                            .color(Palette::of(ui.ctx()).muted()),
                    );
                } else {
                    // It parks connections here, from behind NAT.
                    widgets::small_muted(ui, "connected from behind NAT");
                }
            };
            // Another one can come to be found any time, listed before it.
            let (_, pair) = focus::keep(ui, ("found", d.id), |ui| {
                rows::Ends::new(ui, ("pair", d.id)).show(
                    ui,
                    |ui| ui.horizontal_wrapped(about),
                    |ui| {
                        let pair = widgets::primary(ui, "Pair");
                        said::named(pair, &format!("Pair {}", d.name)).clicked()
                    },
                )
            });
            if pair {
                self.view.sheet = Sheet::PairSetup {
                    target: d.clone(),
                    requested: PULL_ONLY,
                    offered: PULL_ONLY,
                    listed: true,
                };
            }
        }
    }

    fn paired_list(&mut self, ui: &mut Ui, s: &UiState) {
        widgets::section(ui, "Paired");
        if s.peers.is_empty() {
            widgets::muted(ui, "No paired computers yet. Pair one from the list above.");
            return;
        }
        widgets::small_muted(
            ui,
            "Each computer decides what it allows. Change these on the computer whose files are at stake.",
        );
        for p in &s.peers {
            ui.add_space(8.0);
            focus::keep(ui, ("paired", p.peer.id), |ui| self.paired_row(ui, s, p));
        }
    }

    fn paired_row(&mut self, ui: &mut Ui, s: &UiState, p: &PeerView) {
        let pal = Palette::of(ui.ctx());
        let name = &p.peer.name;
        let again = p.peer.must_pair_again();
        let about = |ui: &mut Ui| {
            dot(ui, if p.online { pal.added } else { pal.muted() });
            ui.label(RichText::new(name).strong().color(pal.ink));
            widgets::small_muted(ui, peer_status(p, now_ms()));
        };
        rows::Ends::new(ui, ("unpair", p.peer.id)).show(
            ui,
            |ui| ui.horizontal_wrapped(about),
            |ui| {
                if again {
                    let pair = widgets::primary(ui, pair_again::BUTTON);
                    let called = format!("{} with {name}", pair_again::BUTTON);
                    if said::named(pair, &called).clicked() {
                        self.view.sheet = pair_again::sheet(s, p, true);
                    }
                }
                let unpair = widgets::quiet(ui, "Unpair", Some(pal.removed));
                if said::named(unpair, &format!("Unpair {name}")).clicked() {
                    self.view.confirm = Some(Confirm::Unpair(p.peer.id));
                }
            },
        );
        let old = p.peer.allows;
        let mut new = old;
        let boxes = ui.indent(("allows", p.peer.id), |ui| {
            if again {
                widgets::small_muted(ui, pair_again::update_first(name));
            }
            if let Some(relay) = p.peer.via {
                let line = format!("Reached through {}.", relay_name(s, relay));
                widgets::small_muted(ui, line);
            }
            for (allowed, words) in [
                (
                    &mut new.may_push_to_me,
                    "Can push to this computer (overwrites files here)",
                ),
                (
                    &mut new.may_pull_from_me,
                    "Can pull from this computer (reads files here)",
                ),
            ] {
                let r = tick_mark::checkbox(ui, allowed, words);
                said::checkbox(&r, *allowed, &format!("{words}, {name}"));
            }
            // What it allowed before counts for nothing until then.
            if !again {
                let offer = super::pairing::offer_text(name, p.peer.granted);
                widgets::small_muted(ui, offer.trim_start_matches("In return, "));
            }
            if let Some(caution) = super::remote_box::permission_caution(s, p, old) {
                widgets::caution(ui, &caution);
            }
        });
        tour::mark(ui, tour::Target::Allow, &boxes.response);
        if new != old {
            let revokes = (old.may_push_to_me && !new.may_push_to_me)
                || (old.may_pull_from_me && !new.may_pull_from_me);
            if revokes {
                self.view.confirm = Some(Confirm::Revoke(p.peer.id, new));
            } else {
                self.act(Action::SetAllows(p.peer.id, new));
            }
        }
    }

    fn add_by_address(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        widgets::muted(ui, "Not listed? Add it by address");
        let here = super::reach_text(&self.view.my_addresses, s.port, s.in_container);
        let text = format!("Type the address the other computer shows in its Settings. {here}");
        ui.add(egui::Label::new(super::preview_view::ticks(&text, pal.muted())).wrap());
        let mut send = false;
        let mut field = None;
        let row = ui.horizontal(|ui| {
            let r = widgets::field(
                ui,
                TextEdit::singleline(&mut self.view.address)
                    .hint_text(widgets::hint("192.168.1.20"))
                    .font(egui::TextStyle::Monospace)
                    .desired_width(260.0),
            );
            said::field(ui, &r, "Address of the other computer");
            field = Some(r.clone());
            send |= widgets::entered(ui, &r);
            let ok = !self.view.address.trim().is_empty();
            send |= ui
                .add_enabled(ok, egui::Button::new("Add computer"))
                .clicked();
        });
        tour::mark(ui, tour::Target::Address, &row.response);
        if send && !self.view.address.trim().is_empty() {
            self.act(Action::AddByAddress(self.view.address.trim().to_string()));
        }
        if let Some(e) = &s.address_error {
            let error = widgets::error_text(ui, e);
            if let Some(field) = &field {
                said::error_of(ui, field, &error);
            }
        }
    }
}

/// The paired computer that passes connections along, by name. One no longer
/// paired is known by its id only, which means nothing to a person.
fn relay_name(s: &UiState, relay: InstanceId) -> String {
    s.peer(relay)
        .map_or_else(|| "another computer".into(), |p| p.peer.name.clone())
}
