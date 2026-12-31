//! Updating, in the window: a button in the top bar while a newer version
//! is on offer, the Updates part of Settings, and the question before an
//! update starts. The work itself is the core's (`core::update`).

use super::said;
use super::theme::Palette;
use super::tips::Tips as _;
use super::widgets::{self, ago};
use super::{App, Confirm, dialogs};
use crate::core::{Action, RunStatus, UiState, UpdateState, UpdateStep};
use crate::transfer::projects::now_ms;
use egui::{Button, Label, Rect, RichText, Spinner, TextStyle, TextWrapMode, Ui, WidgetText, vec2};

/// This copy's version.
const ME: &str = env!("CARGO_PKG_VERSION");
/// Space between the version and what this adds left of it.
pub(super) const SPACE: f32 = 6.0;
/// Room kept clear of the selected computer's status.
pub(super) const CLEAR: f32 = 12.0;
const SPINNER: f32 = 12.0;

impl App {
    /// Left of the version in the top bar, in the `room` there is. A long
    /// name or status leaves less, so what shows shrinks. False when not
    /// even the least of it fits: the bar then puts a dot on the Settings
    /// button, whose Updates part has it all.
    pub(super) fn update_button(&mut self, ui: &mut Ui, s: &UiState, room: f32) -> bool {
        let pal = Palette::of(ui.ctx());
        match &s.update {
            // After a failed try too: Settings and the activity strip say why.
            UpdateState::Available(v) | UpdateState::Failed { version: v, .. } => {
                let full = format!("Update to v{v}");
                let fits = |t: &&str| button_width(ui, t) <= room;
                let Some(label) = [full.as_str(), "Update"].into_iter().find(fits) else {
                    return false;
                };
                let tip = format!("Version {v} is available. This computer has {ME}.");
                let r = widgets::filled(ui, true, label, pal.primary, false).tip(tip);
                if r.clicked() {
                    self.view.confirm = Some(Confirm::Update(v.clone()));
                }
            }
            UpdateState::Updating { version, step, .. } => {
                if SPINNER > room {
                    return false;
                }
                let text = format!("Updating to v{version}…");
                ui.add(Spinner::new().size(SPINNER))
                    .tip(progress(version, *step));
                // The spinner alone says it when the words don't fit.
                if small_width(ui, &text) + ui.spacing().item_spacing.x + SPINNER <= room {
                    widgets::small_muted_from_right(ui, text).tip(progress(version, *step));
                }
            }
            UpdateState::Installed(v) => {
                let text = format!("Reopen to use v{v}");
                if small_width(ui, &text) > room {
                    return false;
                }
                widgets::small_muted_from_right(ui, text).tip(installed(v));
            }
            _ => {}
        }
        true
    }

    /// Settings' Updates part, for a copy that updates itself.
    pub(super) fn updates_section(&mut self, ui: &mut Ui, s: &UiState) {
        let Some(text) = status(&s.update, ME, now_ms()) else {
            return;
        };
        let pal = Palette::of(ui.ctx());
        super::settings::section(ui, "Updates");
        let color = match s.update {
            UpdateState::Failed { .. } | UpdateState::CheckFailed(_) => pal.removed,
            _ => pal.ink,
        };
        ui.add(Label::new(RichText::new(text).color(color)).wrap());
        if let UpdateState::Updating { detail, .. } = &s.update
            && !detail.is_empty()
        {
            ui.label(widgets::small_mono(detail).color(pal.muted()));
        }
        let offer = match &s.update {
            UpdateState::Available(v) | UpdateState::Failed { version: v, .. } => Some(v.clone()),
            _ => None,
        };
        let checks = matches!(
            s.update,
            UpdateState::Ready
                | UpdateState::Checking
                | UpdateState::Latest { .. }
                | UpdateState::Available(_)
                | UpdateState::CheckFailed(_)
                | UpdateState::Failed { .. }
        );
        if checks {
            ui.horizontal(|ui| {
                if let Some(v) = &offer
                    && widgets::primary(ui, &format!("Update to {v}")).clicked()
                {
                    self.view.confirm = Some(Confirm::Update(v.clone()));
                }
                let checking = s.update == UpdateState::Checking;
                let check = Button::new("Check for updates");
                if super::held::button(ui, !checking, check).clicked() {
                    self.act(Action::CheckForUpdate);
                }
                if checking {
                    said::spinner(ui, 12.0, "Checking for updates");
                }
            });
        }
        if !matches!(s.update, UpdateState::Unable(_)) {
            widgets::small_muted(
                ui,
                "Updates come from GitHub and are built here with Rust, as the installer \
                 builds the app.",
            );
        }
    }
}

/// What Settings says about updates, or None for a copy that doesn't
/// update itself.
pub fn status(state: &UpdateState, me: &str, now_ms: i64) -> Option<String> {
    Some(match state {
        UpdateState::Off => return None,
        UpdateState::Unable(why) => why.clone(),
        UpdateState::Ready => format!("This computer has version {me}."),
        UpdateState::Checking => {
            format!("This computer has version {me}. Checking for a newer one…")
        }
        UpdateState::Latest { at_ms } => {
            let when = ago(now_ms, *at_ms);
            format!("Version {me} is the newest. Checked {when}.")
        }
        UpdateState::Available(v) => format!("Version {v} is available. This computer has {me}."),
        UpdateState::CheckFailed(why) => format!("Couldn't check for updates. {why}"),
        UpdateState::Updating { version, step, .. } => progress(version, *step),
        UpdateState::Failed { version, reason } => {
            format!("The update to {version} didn't install. {reason}")
        }
        UpdateState::Installed(v) => installed(v),
    })
}

fn progress(version: &str, step: UpdateStep) -> String {
    match step {
        UpdateStep::Downloading => format!("Downloading version {version} from GitHub…"),
        UpdateStep::Building => format!(
            "Building version {version}, which takes a few minutes. Project Transfer closes \
             and opens again when it's done."
        ),
    }
}

fn installed(version: &str) -> String {
    format!("Version {version} is installed. Quit and reopen Project Transfer to use it.")
}

/// How wide `widgets::filled` draws a button labelled `text`.
fn button_width(ui: &Ui, text: &str) -> f32 {
    let text = WidgetText::from(RichText::new(text).strong());
    let wrap = Some(TextWrapMode::Extend);
    let galley = text.into_galley(ui, wrap, f32::INFINITY, TextStyle::Button);
    galley.size().x + 2.0 * ui.spacing().button_padding.x
}

/// The room the top bar's update button takes at its fullest, with what
/// it keeps clear, so that nothing else in the bar squeezes it.
pub(super) fn wanted(ui: &Ui, s: &UiState) -> f32 {
    let wide = match &s.update {
        UpdateState::Available(v) | UpdateState::Failed { version: v, .. } => {
            button_width(ui, &format!("Update to v{v}"))
        }
        UpdateState::Updating { version, .. } => {
            let text = format!("Updating to v{version}…");
            small_width(ui, &text) + ui.spacing().item_spacing.x + SPINNER
        }
        UpdateState::Installed(v) => small_width(ui, &format!("Reopen to use v{v}")),
        _ => return CLEAR,
    };
    wide + SPACE + CLEAR + ui.spacing().item_spacing.x
}

/// How wide `widgets::small_muted` draws `text`.
fn small_width(ui: &Ui, text: &str) -> f32 {
    let text = WidgetText::from(RichText::new(text).small());
    let wrap = Some(TextWrapMode::Extend);
    text.into_galley(ui, wrap, f32::INFINITY, TextStyle::Small)
        .size()
        .x
}

/// Marks the Settings button when the top bar has no room for words.
pub(super) fn dot(ui: &Ui, cog: Rect) {
    let pal = Palette::of(ui.ctx());
    let at = cog.right_top() + vec2(-5.0, 6.0);
    ui.painter().circle_filled(at, 3.5, pal.route);
}

/// What the Settings button is called while it has that mark.
pub(super) fn told(s: &UiState) -> &'static str {
    match &s.update {
        UpdateState::Updating { .. } => "Settings, update under way",
        UpdateState::Installed(_) => "Settings, update installed",
        _ => "Settings, update available",
    }
}

/// Whether `version` is still the one on offer, so its question stands.
pub(super) fn on_offer(s: &UiState, version: &str) -> bool {
    matches!(
        &s.update,
        UpdateState::Available(v) | UpdateState::Failed { version: v, .. } if v == version
    )
}

/// Asks before an update starts: it takes minutes, then restarts the app.
pub(super) fn confirm(ui: &mut Ui, s: &UiState, version: &str) -> Option<bool> {
    let last = match &s.update {
        UpdateState::Failed { reason, .. } => {
            Some(format!("The last try didn't install. {reason}"))
        }
        _ => None,
    };
    let commands = running_commands(s);
    let body = format!(
        "Project Transfer downloads version {version} from GitHub and builds it on this \
         computer, which takes a few minutes. You can keep working meanwhile. Then it closes \
         and opens again on the new version, which stops a transfer that is still running."
    );
    let title = format!("Update to version {version}?");
    dialogs::confirm_with(
        ui,
        "confirm",
        &title,
        &body,
        "Update and restart",
        false,
        |ui| {
            if let Some(text) = &commands {
                ui.add_space(8.0);
                let amber = Palette::of(ui.ctx()).changed;
                ui.add(Label::new(RichText::new(text).color(amber)).wrap());
            }
            if let Some(text) = &last {
                ui.add_space(8.0);
                widgets::error_text(ui, text);
            }
        },
    )
}

/// What the restart means for commands still running: like any quit, it
/// ends them, also those that paired computers run here.
fn running_commands(s: &UiState) -> Option<String> {
    // A continuous one doesn't end by itself, so there is no waiting for it.
    let on = s.continuous.iter().filter(|on| on.own()).count();
    let running = s.command_runs.values();
    let ends = running.filter(|r| r.status == RunStatus::Running && r.state.is_none());
    let ends = match ends.count() {
        0 => None,
        1 => Some(
            "A command is still running. The restart stops it, so wait until it ends if you \
             need it to finish."
                .into(),
        ),
        n => Some(format!(
            "{n} commands are still running. The restart stops them, so wait until they end \
             if you need them to finish."
        )),
    };
    let on = match on {
        0 => None,
        1 => Some("A continuous push or pull is on. The restart stops it. Run it again after."),
        _ => {
            Some("Continuous pushes or pulls are on. The restart stops them. Run them again after.")
        }
    };
    let all: Vec<String> = ends.into_iter().chain(on.map(String::from)).collect();
    (!all.is_empty()).then(|| all.join(" "))
}
