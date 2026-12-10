//! The strip across the top: this computer, the selected peer with what it
//! runs for this one, and the way to Settings and Help. It is the one
//! place the window uses Route as a fill.

use super::command_fields::named;
use super::theme::{Palette, semibold};
use super::widgets::{self, ago, dot, this_computer};
use super::{App, Sheet, help, links, menu, remote_rows, rows, settings, update};
use crate::core::{Action, PeerView, UiState};
use crate::transfer::projects::now_ms;
use egui::{
    Atom, Button, FontId, Frame, Id, IdSalt, Key, Margin, NumExt as _, Panel, RichText, Role,
    Sense, TextEdit, Ui, Vec2, WidgetInfo,
};

/// "Online", "Offline, last seen 3 min ago" and so on.
pub fn peer_status(p: &PeerView, now: i64) -> String {
    if p.online {
        "Online".into()
    } else if let Some(seen) = p.last_seen_ms {
        format!("Offline, last seen {}", ago(now, seen))
    } else {
        "Offline".into()
    }
}

const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
/// The square a status dot takes, as `widgets::dot` draws it.
const DOT: f32 = 10.0;
/// How wide `widgets::chevron` draws, and how far it sits from the name.
const CHEVRON: f32 = 7.0;
const CHEVRON_GAP: f32 = 7.0;
/// What the version, Settings and Help at the bar's right end go by.
const TAIL: &str = "bar tail";
/// What the widths of the bar's two parts go by.
const PARTS: &str = "bar parts";

impl App {
    pub(super) fn session_bar(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        let frame = Frame::new()
            .fill(pal.bar())
            .inner_margin(Margin::symmetric(16, 10));
        Panel::top("session_bar")
            .frame(frame)
            .resizable(false)
            .show_separator_line(false)
            .show(ui, |ui| {
                // Zoomed in, or in a narrow window, the other computer goes
                // on a second row, so nothing runs off the window's edge.
                let two = self.two_rows(ui);
                let mut wide = [0.0; 2];
                ui.horizontal(|ui| {
                    ui.set_min_height(30.0);
                    wide[0] = ui.scope(|ui| self.my_name(ui, s)).response.rect.width();
                    if !two {
                        ui.add_space(14.0);
                        wide[1] = self.peer_part(ui, s);
                    }
                    self.bar_end(ui, s);
                });
                if two {
                    ui.horizontal(|ui| {
                        ui.set_min_height(30.0);
                        wide[1] = self.peer_part(ui, s);
                    });
                }
                ui.data_mut(|d| d.insert_temp(Id::unique(PARTS), wide));
            });
    }

    /// The other computer, and what it runs for this one. Returns how wide
    /// it came out.
    fn peer_part(&mut self, ui: &mut Ui, s: &UiState) -> f32 {
        let pal = Palette::of(ui.ctx());
        let part = ui.scope(|ui| {
            ui.horizontal(|ui| {
                widgets::swap_glyph(ui, pal.route);
                ui.add_space(14.0);
                self.peer_picker(ui, s);
                self.remote_link(ui, s);
            });
        });
        part.response.rect.width()
    }

    /// Whether the bar takes two rows: whether its parts, as wide as they
    /// came out the pass before, leave too little room for one.
    fn two_rows(&mut self, ui: &Ui) -> bool {
        let wide: Option<[f32; 2]> = ui.data(|d| d.get_temp(Id::unique(PARTS)));
        let tail = rows::width(ui, TAIL).unwrap_or(0.0);
        let room = ui.available_width() - tail - update::SPACE;
        let two = wide.is_some_and(|[me, peer]| me + 14.0 + peer > room);
        if two != self.view.bar_two_rows {
            self.view.bar_two_rows = two;
            rows::again(ui.ctx(), "the bar changed its rows");
        }
        two
    }

    /// The bar's right end, made in the order it reads: what an update
    /// has to show, the version, Settings and Help.
    fn bar_end(&mut self, ui: &mut Ui, s: &UiState) {
        let rest = ui.available_rect_before_wrap();
        // The update's part ends where the version starts, which is known
        // by how wide the version and the two buttons were the pass before.
        let wide = rows::width(ui, TAIL);
        let tail = rest.max.x - wide.unwrap_or(0.0);
        let end = tail - ui.spacing().item_spacing.x - update::SPACE;
        let room = end - rest.min.x - update::CLEAR;
        let part = rest.with_max_x(end.at_least(rest.min.x));
        let (fits, _) = rows::right_in(ui, "update", part, |ui| self.update_button(ui, s, room));
        let (cog, version) = rows::at_end(ui, TAIL, 0.0, |ui| {
            // Counts up with every commit, so a screenshot says which
            // build is running.
            let version = widgets::small_muted_from_right(ui, VERSION)
                .on_hover_text("The version of Project Transfer on this computer.");
            let cog = widgets::icon_button(ui, "⚙", "Settings");
            if cog.clicked() {
                self.view.sheet = Sheet::Settings(settings::Draft::from(&s.me));
            }
            if widgets::icon_button(ui, "?", "Help").clicked() {
                self.view.sheet = Sheet::Help(help::Draft::default());
            }
            (cog.rect, version.rect.left())
        });
        // Not from the unseen pass that measures it, past the bar's end.
        if wide.is_some() {
            self.bar_end_from(ui, version);
        }
        if !fits {
            update::dot(ui, cog);
        }
    }

    /// Remembers where the bar's right end begins, and draws again when
    /// that moved: what gives way to it was laid out before it was known.
    fn bar_end_from(&mut self, ui: &Ui, x: f32) {
        if (self.view.bar_end_from - x).abs() > 0.5 {
            self.view.bar_end_from = x;
            ui.ctx().request_repaint();
        }
    }

    fn my_name(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        let name_font = FontId::new(15.0, semibold());
        if let Some(mut draft) = self.view.rename_me.take() {
            let r = widgets::field(
                ui,
                TextEdit::singleline(&mut draft)
                    .font(name_font)
                    .desired_width(220.0),
            );
            named(&r, "Name of this computer", &draft);
            r.request_focus();
            let enter = ui.input(|i| i.key_pressed(Key::Enter));
            let escape = ui.input(|i| i.key_pressed(Key::Escape));
            if escape {
                return;
            }
            if enter || r.lost_focus() {
                if draft.trim() != s.me.name && !draft.trim().is_empty() {
                    self.act(Action::Rename(draft.trim().to_string()));
                }
                return;
            }
            self.view.rename_me = Some(draft);
            return;
        }
        let r = ui
            .add(
                egui::Label::new(RichText::new(&s.me.name).font(name_font).color(pal.ink))
                    .sense(Sense::click()),
            )
            .on_hover_cursor(egui::CursorIcon::Text)
            .on_hover_text("Click to rename this computer");
        if r.clicked() {
            self.view.rename_me = Some(s.me.name.clone());
        }
        widgets::muted(ui, format!("({})", this_computer()));
    }

    fn peer_picker(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        let selected = s.selected_peer.and_then(|id| s.peer(id));
        let (dot_color, label) = match selected {
            Some(p) if p.online => (pal.added, p.peer.name.clone()),
            Some(p) => (pal.muted(), p.peer.name.clone()),
            None if s.peers.is_empty() => (pal.muted(), "Pair a computer".to_string()),
            None => (pal.muted(), "Choose a computer".to_string()),
        };
        let text = RichText::new(label)
            .font(FontId::new(15.0, semibold()))
            .color(pal.ink);
        // The dot and the chevron are drawn inside the button, so its
        // highlight and its click take in the whole control. The name keeps
        // the place a dot beside it gave it.
        let spacing = ui.spacing();
        let dot_room = Vec2::new(DOT + spacing.item_spacing.x - spacing.icon_spacing, DOT);
        let chevron_room = Vec2::new(CHEVRON_GAP - spacing.icon_spacing + CHEVRON, CHEVRON);
        let atoms = (
            Atom::custom(IdSalt::new("peer dot"), dot_room),
            text,
            Atom::custom(IdSalt::new("peer chevron"), chevron_room),
        );
        let button = widgets::frameless(ui, Button::new(atoms));
        let (rect, mid) = (button.rect, button.rect.center().y);
        let dot_at = egui::pos2(rect.left() + DOT / 2.0, mid);
        ui.painter()
            .circle_filled(dot_at, DOT / 2.0 - 1.0, dot_color);
        let chevron_at = egui::pos2(rect.right() - CHEVRON / 2.0, mid);
        widgets::chevron(ui, chevron_at, true, pal.muted());
        button.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, "Choose a computer"));
        let now = now_ms();
        let status = match selected {
            Some(p) => peer_status(p, now),
            None if s.peers.is_empty() => "Not paired yet".into(),
            None => "No computer selected".into(),
        };
        links::room(ui);
        widgets::muted(ui, status);

        menu::under(&button, "Choose a computer")
            .width(300.0)
            .show(|ui| {
                ui.set_min_width(280.0);
                if s.peers.is_empty() {
                    menu::note(ui, "No paired computers yet.");
                }
                for p in &s.peers {
                    let is_selected = Some(p.peer.id) == s.selected_peer;
                    let r = ui
                        .horizontal(|ui| {
                            dot(ui, if p.online { pal.added } else { pal.muted() });
                            let text = RichText::new(&p.peer.name).color(pal.ink);
                            let r = ui.add(Button::selectable(is_selected, text));
                            widgets::small_muted(ui, peer_status(p, now));
                            r
                        })
                        .inner;
                    if r.clicked() && !is_selected {
                        // A computer chosen by hand replaces a Dock pick still
                        // waiting for another.
                        self.view.dock_pending = None;
                        self.act(Action::SelectPeer(p.peer.id));
                    }
                }
                ui.separator();
                // Here too: the bar's own link gives way when it is crowded.
                if let Some((peer, _)) = remote_rows::offered(s) {
                    let item = format!("Remote commands on {}…", peer.peer.name);
                    if ui.button(item).clicked() {
                        self.view.sheet = Sheet::RemoteCommands;
                    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Peer, Permissions};

    fn view(online: bool, seen: Option<i64>) -> PeerView {
        PeerView {
            peer: Peer {
                id: uuid::Uuid::nil(),
                name: "Desktop".into(),
                fingerprint: String::new(),
                allows: Permissions::default(),
                granted: Permissions::default(),
                last_address: None,
                via: None,
            },
            online,
            address: None,
            last_seen_ms: seen,
        }
    }

    #[test]
    fn status_says_when_the_peer_was_last_seen() {
        let now = 1_000_000_000;
        assert_eq!(peer_status(&view(true, Some(now)), now), "Online");
        assert_eq!(
            peer_status(&view(false, Some(now - 180_000)), now),
            "Offline, last seen 3 min ago"
        );
        assert_eq!(peer_status(&view(false, None), now), "Offline");
    }
}
