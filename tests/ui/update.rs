//! Updating, in the window: the top bar's button, the question before an
//! update starts, and the Updates part of Settings.

use crate::ui_support::{FakeBackend, NoPicker, SMALLEST, build, ui_harness};
use egui::accesskit::Role;
use egui_kittest::kittest::{By, Queryable};
use project_transfer::core::{Action, RunStatus, UpdateState, UpdateStep};
use project_transfer::transfer::projects::now_ms;

const ME: &str = env!("CARGO_PKG_VERSION");
const RUST: &str = "Updating needs Rust, which this computer doesn't have. Install it from \
                    rustup.rs, then reopen Project Transfer.";

fn with(update: UpdateState) -> std::sync::Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.update = update);
    fake
}

fn open_settings(h: &mut egui_kittest::Harness<'static, project_transfer::ui::App>) {
    // Its name says when an update waits behind it.
    use egui::accesskit::Role;
    let cog = h.query_by_role_and_label(Role::Button, "Settings");
    cog.unwrap_or_else(|| h.get_by_role_and_label(Role::Button, "Settings, update available"))
        .click();
    // A fixed number of frames: a spinner never stops asking for more.
    h.run_steps(4);
}

#[test]
fn an_available_update_shows_at_the_top_and_asks_first() {
    let fake = with(UpdateState::Available("0.1.95".into()));
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Update to v0.1.95").click();
    h.run();
    h.get_by_label("Update to version 0.1.95?");
    h.get_by_label_contains("builds it on this computer, which takes a few minutes");
    assert!(
        fake.actions().is_empty(),
        "nothing starts before the answer"
    );
    h.get_by_label("Update and restart").click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::InstallUpdate]);
    assert!(h.query_by_label("Update to version 0.1.95?").is_none());
}

/// The smallest window, with this computer called `me` and the selected
/// one offline for three hours under a long name.
fn crowded(me: &str) -> egui_kittest::Harness<'static, project_transfer::ui::App> {
    let fake = with(UpdateState::Available("0.1.95".into()));
    fake.update(|s| {
        s.me.name = me.into();
        let picked = s.selected_peer;
        let p = s.peers.iter_mut().find(|p| Some(p.peer.id) == picked);
        let p = p.expect("a selected computer");
        // The three window buttons occupy the same width on Windows
        // and Linux. The Mac's native traffic lights leave a little more
        // room. Keep both fixtures on one row to test the two thresholds.
        p.peer.name = if cfg!(target_os = "macos") {
            "Upstairs Windows PC"
        } else {
            "Upstairs Office PC"
        }
        .into();
        p.online = false;
        p.last_seen_ms = Some(now_ms() - 3 * 3_600_000);
    });
    let mut h = build(fake, Box::new(NoPicker), SMALLEST, 1.0, false);
    h.run();
    h
}

#[test]
fn the_smallest_window_has_room_for_the_whole_button() {
    let mut h = build(
        with(UpdateState::Available("0.1.95".into())),
        Box::new(NoPicker),
        SMALLEST,
        1.0,
        false,
    );
    h.run();
    h.get_by_label("Update to v0.1.95");
}

#[test]
fn a_crowded_top_bar_shortens_the_update_button() {
    let mut h = crowded("Workshop");
    let status = h.get_by_label("Offline, last seen 3 hours ago").rect();
    assert!(h.query_by_label("Update to v0.1.95").is_none());
    // The version is left to the tooltip and the question.
    let button = h.get_by_label("Update");
    let gap = button.rect().left() - status.right();
    assert!(
        gap >= 6.0,
        "the button starts {gap} points after the status"
    );
    button.click();
    h.run();
    h.get_by_label("Update to version 0.1.95?");
}

#[test]
fn a_top_bar_with_no_room_leaves_the_update_to_settings() {
    let mut h = crowded("Workshop MacBook Pro");
    let status = h.get_by_label("Offline, last seen 3 hours ago").rect();
    assert!(h.query_by_label("Update to v0.1.95").is_none());
    assert!(h.query_by_label("Update").is_none());
    let version = h.get_by_label(&format!("v{ME}")).rect();
    assert!(
        version.left() > status.right(),
        "the version overlaps the status"
    );
    open_settings(&mut h);
    h.get_by_label("Update to 0.1.95");
}

#[test]
fn cancel_leaves_the_update_on_offer() {
    let fake = with(UpdateState::Available("0.1.95".into()));
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Update to v0.1.95").click();
    h.run();
    h.get_by_label("Cancel").click();
    h.run();
    assert!(fake.actions().is_empty());
    assert!(h.query_by_label("Update to version 0.1.95?").is_none());
    h.get_by_label("Update to v0.1.95");
}

#[test]
fn no_update_controls_for_a_copy_that_does_not_update() {
    let mut h = ui_harness(FakeBackend::seeded());
    assert!(h.query_by_label_contains("Update to").is_none());
    open_settings(&mut h);
    assert!(h.query_by_label("Updates").is_none());
    assert!(h.query_by_label("Check for updates").is_none());
}

#[test]
fn settings_offers_a_check() {
    let fake = with(UpdateState::Ready);
    let mut h = ui_harness(fake.clone());
    assert!(h.query_by_label_contains("Update to").is_none());
    open_settings(&mut h);
    h.get_by_label("Updates");
    h.get_by_label(&format!("This computer has version {ME}."));
    h.get_by_label("Check for updates").click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::CheckForUpdate]);
}

#[test]
fn settings_says_when_this_is_the_newest() {
    let at_ms = project_transfer::transfer::projects::now_ms() - 3 * 60_000;
    let mut h = ui_harness(with(UpdateState::Latest { at_ms }));
    open_settings(&mut h);
    h.get_by_label(&format!("Version {ME} is the newest. Checked 3 min ago."));
}

#[test]
fn settings_says_why_it_cannot_update() {
    let mut h = ui_harness(with(UpdateState::Unable(RUST.into())));
    open_settings(&mut h);
    h.get_by_label("Updates");
    h.get_by_label(RUST);
    assert!(h.query_by_label("Check for updates").is_none());
}

#[test]
fn a_failed_check_says_why() {
    let why = "Could not reach api.github.com (timeout). Check the internet \
               connection and try again.";
    let fake = with(UpdateState::CheckFailed(why.into()));
    let mut h = ui_harness(fake.clone());
    open_settings(&mut h);
    h.get_by_label(&format!("Couldn't check for updates. {why}"));
    h.get_by_label("Check for updates").click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::CheckForUpdate]);
}

#[test]
fn a_running_update_shows_its_progress() {
    let updating = UpdateState::Updating {
        version: "0.1.95".into(),
        step: UpdateStep::Building,
        detail: "Compiling graviola v0.4.6".into(),
    };
    let fake = with(updating);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Updating to v0.1.95…");
    assert!(h.query_by_label("Update to v0.1.95").is_none());
    open_settings(&mut h);
    // Settings' line, by its role: the bar's spinner goes by the same words,
    // as egui names a widget that has no name by its hover text.
    let building = "Building version 0.1.95, which takes a few minutes.";
    h.get(By::new().role(Role::Label).label_contains(building));
    h.get_by_label("Compiling graviola v0.4.6");
    assert!(h.query_by_label("Check for updates").is_none());
}

#[test]
fn a_failed_update_offers_to_try_again() {
    let reason = "The installer stopped (error: could not compile `graviola`). Its output is in \
                  update.log in the log folder.";
    let failed = UpdateState::Failed {
        version: "0.1.95".into(),
        reason: reason.into(),
    };
    let fake = with(failed);
    let mut h = ui_harness(fake.clone());
    open_settings(&mut h);
    h.get_by_label(&format!("The update to 0.1.95 didn't install. {reason}"));
    h.get_by_label("Update to 0.1.95").click();
    h.run();
    h.get_by_label("Update to version 0.1.95?");
    h.get_by_label(&format!("The last try didn't install. {reason}"));
    h.get_by_label("Update and restart").click();
    h.run();
    assert_eq!(fake.actions(), vec![Action::InstallUpdate]);
}

#[test]
fn an_installed_update_asks_for_a_reopen() {
    let mut h = ui_harness(with(UpdateState::Installed("0.1.95".into())));
    h.get_by_label("Reopen to use v0.1.95");
    open_settings(&mut h);
    h.get_by_label("Version 0.1.95 is installed. Quit and reopen Project Transfer to use it.");
}

#[test]
fn the_question_says_what_happens_to_a_running_command() {
    // The seeded project has one command running.
    let fake = with(UpdateState::Available("0.1.95".into()));
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Update to v0.1.95").click();
    h.run();
    h.get_by_label(
        "A command is still running. The restart stops it, so wait until it ends if you need \
         it to finish.",
    );

    fake.update(|s| {
        let run = s
            .command_runs
            .values()
            .find(|r| r.status == RunStatus::Running);
        let run = run.unwrap().clone();
        s.command_runs.insert(uuid::Uuid::new_v4(), run);
    });
    h.run();
    h.get_by_label(
        "2 commands are still running. The restart stops them, so wait until they end if you \
         need them to finish.",
    );

    fake.update(|s| s.command_runs.clear());
    let mut h = ui_harness(fake);
    h.get_by_label("Update to v0.1.95").click();
    h.run();
    h.get_by_label("Update to version 0.1.95?");
    assert!(
        h.query_by_label_contains("A command is still running")
            .is_none()
    );
}
