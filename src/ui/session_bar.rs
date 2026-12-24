//! The strip across the top: this computer, the selected peer with what it
//! runs for this one, and the way to Settings and Help. It is the one
//! place the window uses Route as a fill.

use super::said;
use super::theme::decor::{self, Part};
use super::theme::{Palette, semibold};
use super::tips::Tips as _;
use super::title_field::{self, Typed};
use super::widgets::{self, ago};
use super::{App, Sheet, focus, help, pair_again, rows, settings, update};
use crate::core::{Action, PeerView, UiState};
use egui::{FontId, Frame, Id, Label, Margin, NumExt as _, Panel, RichText, Ui};

/// "Online", "Offline, last seen 3 min ago" and so on.
pub fn peer_status(p: &PeerView, now: i64) -> String {
    if p.peer.must_pair_again() {
        pair_again::STATUS.into()
    } else if p.online {
        "Online".into()
    } else if let Some(seen) = p.last_seen_ms {
        format!("Offline, last seen {}", ago(now, seen))
    } else {
        "Offline".into()
    }
}

const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));
/// What the version, Settings and Help at the bar's right end go by.
const TAIL: &str = "bar tail";
/// What the widths of the bar's two parts go by.
const PARTS: &str = "bar parts";
const FIELD: &str = "Name of this computer";

impl App {
    pub(super) fn session_bar(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        // The look may keep room along the bar's foot to draw in.
        let mut margin = Margin::symmetric(16, 7);
        if super::window::has_buttons(ui.ctx()) {
            // The native traffic lights do not scale with the app's text.
            margin.left = (82.0 / ui.ctx().zoom_factor()).ceil().min(127.0) as i8;
        }
        let form = super::theme::form(ui.ctx());
        // A heavy look's ring goes round this computer's name, under the
        // app's own, in as high a bar.
        let apart = if form.heavy { 6 } else { 0 };
        margin.top -= apart / 2;
        margin.bottom += form.bar_room - apart / 2;
        let frame = Frame::new().fill(pal.bar()).inner_margin(margin);
        let bar = Panel::top("session_bar")
            .frame(frame)
            .resizable(false)
            .show_separator_line(false)
            .show(ui, |ui| {
                let area = ui.max_rect().expand2(egui::vec2(10.0, 2.0));
                super::window::drag(ui, area);
                decor::part(ui, Part::Bar, margin, |ui| {
                    // Zoomed in, or in a narrow window, the other computer goes
                    // on a second row, so nothing runs off the window's edge.
                    let room = room(ui);
                    let two = self.two_rows(ui, room);
                    let mut wide = [0.0; 2];
                    ui.horizontal(|ui| {
                        ui.set_min_height(30.0);
                        wide[0] = ui
                            .vertical(|ui| {
                                // A long name gives way to the bar's end.
                                let most = room - ui.spacing().item_spacing.x;
                                ui.set_max_width(most.at_least(0.0));
                                ui.spacing_mut().item_spacing.y = f32::from(apart);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("Project Transfer").small().color(pal.route),
                                    )
                                    .selectable(false),
                                );
                                self.my_name(ui, s);
                            })
                            .response
                            .rect
                            .width();
                        if !two {
                            ui.add_space(14.0);
                            wide[1] = self.peer_part(ui, s);
                        }
                        // By a name, as what stands before it can go on to
                        // the second row: Maximize, pressed by key, would
                        // take the keyboard off itself.
                        focus::keep(ui, "bar end", |ui| self.bar_end(ui, s));
                    });
                    if two {
                        ui.horizontal(|ui| {
                            ui.set_min_height(30.0);
                            wide[1] = self.peer_part(ui, s);
                        });
                    }
                    ui.data_mut(|d| d.insert_temp(Id::unique(PARTS), wide));
                })
            });
        super::window::bar(ui.ctx(), bar.response.rect);
    }

    /// The other computer, and what it runs for this one. Returns how wide
    /// it came out.
    fn peer_part(&mut self, ui: &mut Ui, s: &UiState) -> f32 {
        let pal = Palette::of(ui.ctx());
        focus::keep(ui, "other computer", |ui| {
            let part = ui.horizontal(|ui| {
                widgets::swap_glyph(ui, pal.route);
                ui.add_space(14.0);
                self.peer_picker(ui, s);
                self.remote_link(ui, s);
                self.pair_again_link(ui, s);
            });
            part.response.rect.width()
        })
    }

    /// Whether the bar takes two rows: whether its parts, as wide as they
    /// came out the pass before, have too little `room` in one.
    fn two_rows(&mut self, ui: &Ui, room: f32) -> bool {
        let wide: Option<[f32; 2]> = ui.data(|d| d.get_temp(Id::unique(PARTS)));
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
                .tip("The version of Project Transfer on this computer.");
            // When the update's button gives way, a dot on the cog says
            // there is one, and so does its name.
            let called = if fits {
                "Settings"
            } else {
                "Settings, update available"
            };
            let cog = widgets::icon_button(ui, "⚙", called);
            super::tour::mark(ui, super::tour::Target::Settings, &cog);
            if cog.clicked() {
                self.view.sheet = Sheet::Settings(settings::Draft::from(&s.me));
            }
            let help = widgets::icon_button(ui, "?", "Help");
            super::tour::mark(ui, super::tour::Target::Help, &help);
            if help.clicked() {
                self.view.sheet = Sheet::Help(help::Draft::default());
            }
            super::window::controls(ui);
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
            let mut open = false;
            match title_field::show(ui, FIELD, name_font, 220.0, &mut draft) {
                Typed::Open => open = true,
                Typed::Done { enter } => {
                    let name = draft.trim();
                    if name != s.me.name && !name.is_empty() {
                        self.act(Action::Rename(name.to_string()));
                        // The activity says why it won't do. What was
                        // typed stays, to be mended.
                        open = enter && crate::plain::refused(name).is_some();
                    }
                }
                Typed::Dropped => {}
            }
            self.view.rename_me = open.then_some(draft);
            return;
        }
        let name = RichText::new(&s.me.name).font(name_font).color(pal.ink);
        let how = "Click or press Enter to rename this computer";
        let r = title_field::title(ui, Label::new(name).truncate(), how);
        // A button to the keyboard and a screen reader, which a label is not.
        let r = said::named(r, &format!("{}, rename this computer", s.me.name));
        title_field::back(ui, FIELD, &r);
        if r.clicked() {
            self.view.rename_me = Some(s.me.name.clone());
        }
    }
}

/// The room the bar has before its right end, which goes by how wide that
/// was the pass before.
fn room(ui: &Ui) -> f32 {
    let tail = rows::width(ui, TAIL).unwrap_or(0.0);
    ui.available_width() - tail - update::SPACE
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
