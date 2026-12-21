//! The strip at the bottom: what the app has done this session.

use super::theme::Palette;
use super::theme::decor::{self, Part};
use super::widgets::{self, ago};
use super::{App, links, rows};
use crate::core::{ActivityKind, ActivityLine, UiState};
use crate::transfer::projects::now_ms;
use egui::emath::GuiRounding as _;
use egui::{
    Button, Frame, Margin, Panel, PanelState, Rect, RichText, Role, ScrollArea, Ui, WidgetInfo,
};

/// The strip shows the most recent lines; the log file keeps the rest.
const SHOWN: usize = 200;
/// What the strip's panel goes by.
const PANEL: &str = "activity";

/// How tall the strip's panel came out the pass before.
fn height(ui: &Ui) -> Option<f32> {
    let kept = PanelState::load(ui.ctx(), ui.scope_id().with(PANEL));
    kept.map(|k| k.size().y)
}

/// What `ui` has left above the strip, which is made after what goes
/// there. Its panel takes the height it had the pass before, and that
/// says where its top will be.
pub(super) fn above(ui: &Ui) -> Rect {
    let all = ui.available_rect_before_wrap();
    let tall = height(ui).unwrap_or(0.0).min(all.height());
    all.with_max_y((all.max.y - tall).round_ui())
}

impl App {
    pub(super) fn activity(&mut self, ui: &mut Ui, s: &UiState) {
        let pal = Palette::of(ui.ctx());
        let color = |k: ActivityKind| match k {
            ActivityKind::Info => pal.ink,
            ActivityKind::Warn => pal.changed,
            ActivityKind::Error => pal.removed,
        };
        let was = height(ui);
        // The look may keep room along the strip's foot to draw in.
        let mut margin = Margin::symmetric(16, 8);
        margin.bottom += super::theme::form(ui.ctx()).strip_room;
        Panel::bottom(PANEL)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::new().fill(pal.strip).inner_margin(margin))
            .show(ui, |ui| {
                decor::part(ui, Part::Strip, margin, |ui| {
                    let now = now_ms();
                    ui.horizontal_wrapped(|ui| {
                        let r = widgets::frameless(
                            ui,
                            Button::new(RichText::new("     Activity").color(pal.muted())),
                        );
                        let at = egui::pos2(r.rect.left() + 9.0, r.rect.center().y);
                        widgets::chevron(ui, at, self.view.activity_open, pal.muted());
                        // The spaces make room for the chevron, which says
                        // nothing to a screen reader: the node says it instead.
                        let r = super::said::named(r, "Activity");
                        if r.enabled()
                            && let Some(open) = super::said::expansion(ui.ctx(), r.id)
                        {
                            self.view.activity_open = open;
                        } else if r.clicked() {
                            self.view.activity_open = !self.view.activity_open;
                        }
                        super::said::expanded(&r, self.view.activity_open);
                        links::room(ui);
                        self.scratchpad_button(ui, s);
                        links::room(ui);
                        self.proposals_button(ui, s);
                        let showing_note = self.notification_button(ui, s);
                        if !self.view.activity_open
                            && !showing_note
                            && let Some(last) = s.activity.last()
                        {
                            links::room(ui);
                            let text = RichText::new(worded(last)).color(color(last.kind));
                            // Only buttons may wrap. Keep the summary on the
                            // remaining part of the line, even at high zoom.
                            let r = ui
                                .horizontal(|ui| ui.add(egui::Label::new(text).truncate()))
                                .inner;
                            super::said::polite(ui, &r);
                        }
                    });
                    if !self.view.activity_open {
                        return;
                    }
                    super::scroll::text(
                        ui,
                        "activity",
                        "Activity list",
                        ScrollArea::vertical()
                            .max_height(170.0)
                            .stick_to_bottom(true)
                            .auto_shrink([false, true]),
                        |ui| {
                            if s.activity.is_empty() {
                                widgets::small_muted(ui, "Nothing has happened yet this session.");
                            }
                            let start = s.activity.len().saturating_sub(SHOWN);
                            for line in &s.activity[start..] {
                                ui.horizontal(|ui| {
                                    let (rect, _) = ui.allocate_exact_size(
                                        egui::vec2(80.0, 16.0),
                                        egui::Sense::hover(),
                                    );
                                    ui.painter().text(
                                        rect.left_center(),
                                        egui::Align2::LEFT_CENTER,
                                        ago(now, line.at_ms),
                                        egui::FontId::proportional(12.0),
                                        pal.muted(),
                                    );
                                    let text = RichText::new(worded(line)).color(color(line.kind));
                                    let r = ui.add(egui::Label::new(text).wrap());
                                    // The time is painted: the line's name says it.
                                    let said =
                                        format!("{}: {}", ago(now, line.at_ms), worded(line));
                                    r.widget_info(|| WidgetInfo::labeled(Role::Label, true, &said));
                                });
                            }
                        },
                    );
                })
            });
        if height(ui) != was {
            // What is above the strip was laid out by the height it had.
            rows::again(ui.ctx(), "the activity strip changed height");
        }
    }
}

/// A line's text, after "Warning: " or "Error: " when it is one, so that
/// its colour is not the only thing that says so.
fn worded(line: &ActivityLine) -> String {
    match line.kind {
        ActivityKind::Info => line.text.clone(),
        ActivityKind::Warn => format!("Warning: {}", line.text),
        ActivityKind::Error => format!("Error: {}", line.text),
    }
}
