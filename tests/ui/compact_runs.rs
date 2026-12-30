//! What a name in the compact view says of its command's last run: that it
//! goes on, or how it ended.

use super::chains::click;
use super::compact::{H, listed, window};
use crate::ui_support::FakeBackend;
use crate::ui_support::compact::{compact, ended};
use crate::ui_support::drawn::{cut, painted};
use crate::ui_support::nested::nested;
use crate::ui_support::remote::{self, DESKTOP, HOOKS, TOKEN};
use egui_kittest::kittest::Queryable;
use project_transfer::core::{CommandRun, RunStatus, UiState};
use project_transfer::model::CommandView;
use project_transfer::ui::window::draw_buttons;
use uuid::Uuid;

const HOOKS_NAME: &str = "Install git hooks";
const TOKENS: &str = "API token · Desktop Swift Heron";

/// Changes the run of Install git hooks here.
fn hooks(f: &FakeBackend, change: impl Fn(&mut CommandRun)) {
    f.update(|s| change(s.command_runs.get_mut(&HOOKS).unwrap()));
}

/// Changes a run of API token on Desktop Swift Heron.
fn token(f: &FakeBackend, change: impl Fn(&mut CommandRun)) {
    f.update(|s| {
        remote::token_run(s, &["tok_live"], RunStatus::Running);
        change(
            s.remote_runs
                .get_mut(&(DESKTOP, s.projects[0].id, TOKEN))
                .unwrap(),
        );
    });
}

/// Fails unless the name in the list now reads `name`, and `words` after it.
fn says(h: &mut H, name: &str, words: &str) {
    h.run_ok();
    match words {
        "" => h.get_by_label(name),
        _ => h.get_by_label(&format!("{name}. {words}")),
    };
}

#[test]
fn a_folded_command_says_that_it_runs() {
    let (fake, mut h) = window(compact);
    says(&mut h, HOOKS_NAME, "Running…");
    hooks(&fake, |r| r.asked_by = Some("Laptop Quiet Finch".into()));
    says(&mut h, HOOKS_NAME, "Running for Laptop Quiet Finch…");
    // What it copies and which step it is at change all the time: the
    // names under it would move with them.
    hooks(&fake, |r| {
        (r.asked_by, r.at) = (None, Some("Running 2.1 Build · try 3".into()));
    });
    says(&mut h, HOOKS_NAME, "Running…");
    hooks(&fake, |r| r.sending = Some((1, 4_200_000)));
    says(&mut h, HOOKS_NAME, "Copying files…");
    token(&fake, |_| ());
    says(&mut h, TOKENS, "Running…");
    token(&fake, |r| r.waiting = true);
    says(&mut h, TOKENS, "Waiting to start…");
    token(&fake, |r| (r.waiting, r.gated) = (true, true));
    says(&mut h, TOKENS, "Waiting for approval…");
    token(&fake, |r| (r.waiting, r.sending) = (true, Some((1, 2))));
    says(&mut h, TOKENS, "Sending files…");
}

#[test]
fn a_folded_command_says_how_its_run_ended() {
    let (fake, mut h) = window(compact);
    // Why it failed can be long, and shows in the row.
    let why = "No such file or directory (os error 2)";
    for (status, words, short) in [
        (RunStatus::Exited(Some(0)), "Finished", "Finished"),
        (
            RunStatus::Exited(Some(3)),
            "Failed with exit code 3",
            "Failed",
        ),
        (RunStatus::Exited(None), "Stopped", "Stopped"),
        (RunStatus::Failed(why.into()), "Failed", "Failed"),
    ] {
        hooks(&fake, |r| {
            (r.status, r.asked_by) = (status.clone(), None);
        });
        says(&mut h, HOOKS_NAME, words);
        token(&fake, |r| r.status = status.clone());
        says(&mut h, TOKENS, words);
        // The same words as the row has for who asked.
        hooks(&fake, |r| r.asked_by = Some("Laptop Quiet Finch".into()));
        let asked = format!("{short} for Laptop Quiet Finch");
        says(&mut h, HOOKS_NAME, &asked);
    }
    assert!(!listed(&h).iter().any(|n| n.contains(why)));
}

/// Also with the output put away in the open row.
#[test]
fn a_name_says_so_until_the_command_runs_again() {
    let (fake, mut h) = window(compact);
    hooks(&fake, |r| r.status = RunStatus::Exited(Some(3)));
    says(&mut h, HOOKS_NAME, "Failed with exit code 3");
    let failed = "Install git hooks. Failed with exit code 3";
    click(&mut h, failed);
    click(&mut h, "Hide output of Install git hooks");
    says(&mut h, HOOKS_NAME, "Failed with exit code 3");
    click(&mut h, failed);
    says(&mut h, HOOKS_NAME, "Failed with exit code 3");
    hooks(&fake, |r| {
        (r.id, r.status) = (Uuid::from_u128(500), RunStatus::Running);
    });
    says(&mut h, HOOKS_NAME, "Running…");
}

/// The list of one computer's commands shows the same runs.
#[test]
fn a_computers_list_says_how_a_run_ended_too() {
    let (fake, mut h) = window(|s: &mut UiState| {
        compact(s);
        remote::token_run(s, &["tok_live"], RunStatus::Running);
    });
    click(&mut h, "2 remote commands");
    says(&mut h, "API token in garden-planner", "Running…");
    token(&fake, |r| r.status = RunStatus::Exited(Some(1)));
    let name = "API token in garden-planner";
    says(&mut h, name, "Failed with exit code 1");
}

/// Words would make the names in it go on to another line as a run starts.
#[test]
fn in_a_narrow_list_a_sign_tells_how_a_run_ended() {
    let (_, mut h) = window(|s| {
        compact(s);
        ended(s);
    });
    draw_buttons(&h.ctx);
    h.set_size(egui::vec2(560.0, 2600.0));
    h.run_ok();
    let all = painted(&h);
    // Another × closes the window, which macOS would draw itself.
    for (sign, times) in [("×", 3), ("✓", 1), ("■", 1)] {
        let found = all.iter().filter(|(t, _)| t == sign).count();
        assert_eq!(found, times, "{sign} in {all:?}");
    }
    // Its words are there for whoever can't see it.
    says(&mut h, HOOKS_NAME, "Failed with exit code 3");
    says(
        &mut h,
        "Fetch dependencies",
        "Finished for Laptop Quiet Finch",
    );
}

/// They are a column of their own, also over groups in groups and beside
/// the rows that are in none, and say whole who asked.
#[test]
fn the_words_on_runs_stand_under_each_other() {
    let (_, h) = window(|s| {
        nested(s);
        s.me.command_view = CommandView::Compact;
        let run = s.command_runs[&HOOKS].clone();
        let ids: Vec<_> = s.projects[0].commands.iter().map(|c| c.id).collect();
        for id in ids {
            let mut run = run.clone();
            run.status = RunStatus::Exited(Some(0));
            run.asked_by = Some("Desktop Swift Heron".into());
            s.command_runs.insert(id, run);
        }
    });
    let words = painted(&h);
    let words = words.iter().filter(|(t, _)| t.starts_with("Finished"));
    let starts: Vec<(&str, f32)> = words.map(|(t, r)| (t.as_str(), r.left())).collect();
    assert!(starts.len() > 3, "{starts:?}");
    assert_eq!(cut(&h), Vec::<String>::new());
    for (said, left) in &starts {
        assert_eq!(*said, "Finished for Desktop Swift Heron");
        assert!((left - starts[0].1).abs() < 0.6, "{starts:?}");
    }
}
