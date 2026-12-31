//! Chains with commands of other projects: the menu that finds them, how
//! the editor, the sheets that run one and a run say whose a step is, and
//! what is said where one is edited or deleted. `UI_SHOTS_ONLY=55` renders
//! only these.

use super::{FakeBackend, shot, shot_at};
use crate::ui_support::SMALLEST;
use crate::ui_support::chains::RELEASE;
use crate::ui_support::elsewhere::{
    self, FORMAT, TOOLS, offered, with_gone, with_long_names, with_many, with_release,
};
use crate::ui_support::remote::{DESKTOP, LAPTOP};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Approval, CommandRun, Outcome, OutputLine, PastRun};
use project_transfer::core::{RunClock, RunStatus, UiState};
use project_transfer::model::groups::Row;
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

fn typed(h: &mut Window, text: &str) {
    h.event(egui::Event::Text(text.into()));
    h.run_ok();
}

pub fn all(dir: &Path) {
    menu(dir);
    steps(dir);
    runs(dir);
    edits(dir);
    proposed(dir);
}

fn menu(dir: &Path) {
    let add = |h: &mut Window| {
        click(h, "Edit Release");
        h.get_by_label("+ Add step for the chain").scroll_to_me();
        h.run_ok();
        click(h, "+ Add step for the chain");
    };
    let few = || with(|s| with_release(s, &[]));
    shot(dir, "55-pick-own", few(), add);
    shot(dir, "55b-pick-one-project", few(), |h| {
        add(h);
        click(h, "From another project");
    });
    let many = || with(with_many);
    shot(dir, "55c-pick-own-of-many", many(), add);
    shot(dir, "55d-pick-projects", many(), |h| {
        add(h);
        click(h, "From another project");
    });
    shot(dir, "55e-pick-typed", many(), |h| {
        add(h);
        typed(h, "publish");
    });
    shot(dir, "55f-pick-nothing", many(), |h| {
        add(h);
        typed(h, "bake");
    });
    // On a step that has one of another project already.
    shot(dir, "55g-pick-present", few(), |h| {
        click(h, "Edit Release");
        click(h, "Format · shared-tools for step 1");
    });
    shot_at(dir, "55h-pick-smallest", many(), SMALLEST, |h| {
        add(h);
        typed(h, "test");
    });
    let mut h = super::window_at(many(), [450.0, 300.0], 4.0);
    h.run_ok();
    add(&mut h);
    super::finish(dir, "55i-pick-smallest-doubled", &mut h);
    shot(dir, "55t-pick-long-names", with(with_long_names), |h| {
        add(h);
        typed(h, "format");
    });
}

fn steps(dir: &Path) {
    let edit = |h: &mut Window| click(h, "Edit Release");
    let tall = [1100.0, 1100.0];
    let mine = || with(|s| with_release(s, &[]));
    shot_at(dir, "55j-steps", mine(), tall, edit);
    shot_at(
        dir,
        "55k-steps-long-names",
        with(with_long_names),
        SMALLEST,
        edit,
    );
    shot_at(dir, "55l-steps-gone", with(with_gone), tall, edit);
    let shared = with(|s| with_release(s, &[LAPTOP]));
    shot_at(dir, "55m-steps-shared", shared, tall, edit);
}

fn runs(dir: &Path) {
    let tall = [1100.0, 1300.0];
    let run = |h: &mut Window| click(h, "Run Release");
    let mine = with(|s| with_release(s, &[]));
    shot_at(dir, "55n-review", mine, tall, run);
    shot_at(dir, "55o-review-there", with(offered), tall, run);
    let under_way = with(|s| {
        with_release(s, &[DESKTOP]);
        s.command_runs.insert(RELEASE, under_way());
    });
    shot_at(dir, "55p-under-way", under_way, tall, |_| {});
    let asked = with(|s| {
        with_release(s, &[DESKTOP]);
        let p = &s.projects[0];
        let c = &p.commands[0];
        let steps = c.chain.as_ref().and_then(|c| c.filled(&s.projects, p).ok());
        let ask = Approval::new(DESKTOP, "Desktop Swift Heron", p, c);
        s.approvals.push(ask.with_steps(steps.as_ref()).into());
    });
    shot_at(dir, "55u-approval", asked, tall, |_| {});
    // What the project whose command it is keeps of it.
    let ran = with(|s| {
        with_release(s, &[]);
        let source = "You · In chain “Release” in “garden-planner”";
        let mut run = PastRun::new(TOOLS, Row::Here(FORMAT), source.into());
        run.at_ms = 1_780_000_000_000;
        run.clock = RunClock::at(Duration::from_millis(1204));
        run.outcome = Outcome::Exited(0);
        s.history.start(run);
    });
    shot(dir, "55v-history", ran, |h| {
        click(h, "shared-tools");
        click(h, "History of Format");
    });
}

fn edits(dir: &Path) {
    let shared = || with(|s| with_release(s, &[LAPTOP]));
    let at_tools = |name: &str, then: &str, see: &str| {
        shot(dir, name, shared(), |h| {
            click(h, "shared-tools");
            click(h, then);
            h.get_by_label_contains(see).scroll_to_me();
        });
    };
    at_tools("55q-edit-command", "Edit Format", "uses this command");
    at_tools("55r-delete-command", "Delete Format", "in garden-planner");
    at_tools("55s-delete-project", "Delete project", "in garden-planner");
}

/// The same in the sheet that accepts one from another computer.
fn proposed(dir: &Path) {
    let tall = [1100.0, 1500.0];
    let new = || with(elsewhere::proposed);
    let release = |h: &mut Window| {
        click(h, "2. New chain: Release in garden-planner, Unreviewed");
        super::proposed::settled(h);
    };
    shot_at(dir, "55w-proposed-new", new(), tall, release);
    let change = with(elsewhere::proposed_change);
    shot_at(
        dir,
        "55x-proposed-change",
        change,
        tall,
        super::proposed::settled,
    );
    let mut h = super::window_at(new(), [900.0, 700.0], 1.5);
    h.run_ok();
    release(&mut h);
    super::finish(dir, "55y-proposed-new-larger", &mut h);
}

/// `Release` in its last step, which is of shared-tools.
fn under_way() -> CommandRun {
    let said = |text: &str| OutputLine::new(false, text);
    let lines = [
        "1 Format · shared-tools",
        "src/beds.ts 38ms",
        "src/seeds.ts 21ms",
        "Format passed in 1s204ms.",
        "2 Test · try 1 of at most 3",
        "test result: ok. 214 passed; 0 failed",
        "Test passed in 12s30ms.",
        "Group 3, Ship",
        "3.1 Build",
        "Build passed in 41s309ms.",
        "3.2 Deploy",
        "Deployed to staging",
        "Deploy passed in 18s77ms.",
        "3.3 Announce · shared-tools",
    ];
    CommandRun {
        id: uuid::Uuid::new_v4(),
        lines: lines.map(said).into(),
        status: RunStatus::Running,
        input: None,
        asked_by: None,
        by_program: false,
        waiting: false,
        gated: false,
        sending: None,
        at: Some("Running 3.3 Announce · shared-tools".into()),
        clock: RunClock::at(Duration::from_secs(74)),
        state: None,
    }
}
