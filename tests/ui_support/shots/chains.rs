//! Chains: the editor with groups in groups and steps that run again, its
//! menus, what it says of computers that may run one, the sheet that runs
//! one here and the one for a chain of another computer, and one under
//! way. `UI_SHOTS_ONLY=51` renders only these.

use super::{FakeBackend, shot, shot_at};
use crate::ui_support::chains::{BUILD, DEPLOY, RELEASE, offered, with_plain, with_release};
use crate::ui_support::remote::{DESKTOP, LAPTOP};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{CommandRun, OutputLine, RunClock, RunStatus, UiState};
use project_transfer::ui::App;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

type Window = Harness<'static, App>;

fn with(set: impl FnOnce(&mut UiState)) -> Arc<FakeBackend> {
    let f = FakeBackend::seeded();
    f.update(set);
    f
}

fn click(h: &mut Window, name: &str) {
    h.get_all_by_label(name)
        .last()
        .unwrap_or_else(|| panic!("missing {name}"))
        .click_accesskit();
    h.run_ok();
}

/// `shot` in a window tall enough for the whole sheet.
fn tall(dir: &Path, name: &str, fake: Arc<FakeBackend>, setup: impl FnOnce(&mut Window)) {
    shot_at(dir, name, fake, [1100.0, 1300.0], setup);
}

pub fn all(dir: &Path) {
    editor(dir);
    sharing(dir);
    runs(dir);
}

fn editor(dir: &Path) {
    let edit = |h: &mut Window| click(h, "Edit Release");
    shot(dir, "51-chain-add", FakeBackend::seeded(), |h| {
        click(h, "Add command");
        click(h, "Chain");
    });
    let mine = || with(|s| with_release(s, &[]));
    shot(dir, "51b-chain-editor", mine(), edit);
    tall(dir, "51c-chain-editor-whole", mine(), edit);
    shot(dir, "51d-chain-when-menu", mine(), |h| {
        edit(h);
        click(h, "If all earlier steps passed for group 2");
    });
    shot(dir, "51e-chain-repeat-menu", mine(), |h| {
        edit(h);
        click(h, "Runs once for group 2");
    });
    tall(dir, "51f-chain-add-step", mine(), |h| {
        edit(h);
        click(h, "+ Add step for group 2");
    });
    let mut h = super::window(mine(), crate::ui_support::SMALLEST);
    h.run_ok();
    edit(&mut h);
    super::finish(dir, "51g-chain-editor-smallest", &mut h);
    // Even the innermost command and group name need room beside the controls.
    let deep = with(|s| {
        use crate::chain_support::{chain, group, step};
        with_release(s, &[]);
        let mut nested = step(DEPLOY);
        for depth in (1..=project_transfer::chain::MAX_DEPTH).rev() {
            nested = group(&format!("Group at depth {depth}"), [nested]);
        }
        s.projects[0].commands[0].chain = Some(chain([nested]));
    });
    tall(dir, "51g2-chain-deep", deep, edit);
}

fn sharing(dir: &Path) {
    let edit = |h: &mut Window| click(h, "Edit Release");
    tall(
        dir,
        "51h-chain-shared",
        with(|s| with_release(s, &[LAPTOP])),
        edit,
    );
    // A step that the laptop can't run by itself, put in a chain it runs.
    let grown = with(|s| {
        with_release(s, &[LAPTOP]);
        let chain = s.projects[0].commands[0].chain.as_mut().unwrap();
        chain.steps.truncate(1);
    });
    tall(dir, "51i-chain-shared-new-step", grown, |h| {
        edit(h);
        click(h, "+ Add step for the chain");
        click(h, "Deploy");
    });
    // Its text came from another computer since: nobody can run it.
    let paused = with(|s| {
        with_release(s, &[LAPTOP]);
        let all = &mut s.projects[0].commands;
        let build = all.iter_mut().find(|c| c.id == BUILD).unwrap();
        build.line = "cargo build --release --features beta".into();
        let deploy = all.iter_mut().find(|c| c.id == DEPLOY).unwrap();
        deploy.input_types.clear();
    });
    tall(dir, "51j-chain-held-back", paused, edit);
    let used = || with(|s| with_release(s, &[LAPTOP]));
    shot(dir, "51k-command-of-a-chain", used(), |h| {
        click(h, "Edit Deploy");
        h.get_by_label_contains("uses this command").scroll_to_me();
    });
    shot(dir, "51l-delete-command-of-a-chain", used(), |h| {
        click(h, "Delete Deploy");
    });
}

fn runs(dir: &Path) {
    let missing = with(|s| {
        with_plain(s);
        s.projects[0].folders[0].local_path = None;
    });
    shot(dir, "51m2-chain-primary-folder", missing, |h| {
        click(h, "Run Prepare workspace");
    });
    let plain = with(|s| {
        with_plain(s);
    });
    shot(dir, "51m-chain-run", plain, |h| {
        click(h, "Run Prepare workspace");
    });
    tall(
        dir,
        "51n-chain-run-inputs",
        with(|s| with_release(s, &[])),
        |h| click(h, "Run Release"),
    );
    let there = with(offered);
    tall(dir, "51o-remote-chain-row", there.clone(), |h| {
        h.get_by_label("5 steps  ·  2 groups").hover();
    });
    tall(dir, "51p-remote-chain-run", there, |h| {
        click(h, "Run Release");
    });
    let under_way = with(|s| {
        with_release(s, &[DESKTOP]);
        s.command_runs.insert(RELEASE, run());
    });
    tall(dir, "51q-chain-under-way", under_way, |_| {});
}

/// `Release` on its third look whether the server is up.
fn run() -> CommandRun {
    let said = |text: &str| OutputLine::new(false, text);
    let lines = [
        "2.1 Build",
        "Build passed in 41s309ms.",
        "2.2 Deploy",
        "Deployed to staging",
        "Deploy passed in 18s77ms.",
        "Group 2.3, Wait until it's up",
        "2.3.1 Is it up · try 1 of at most 30",
        "Is it up failed with exit code 22 after 214ms.",
        "Runs again in 10 seconds.",
        "2.3.1 Is it up · try 2 of at most 30",
    ];
    CommandRun {
        id: uuid::Uuid::new_v4(),
        lines: lines.map(said).into(),
        status: RunStatus::Running,
        input: None,
        asked_by: Some("Desktop Swift Heron".into()),
        by_program: false,
        waiting: false,
        gated: false,
        sending: None,
        at: Some("Running 2.3.1 Is it up · try 2 of at most 30".into()),
        clock: RunClock::at(Duration::from_secs(74)),
        state: None,
    }
}
