//! The groups in a project's list of commands: groups in groups, what
//! folds them, and that no run moves a row.

use super::chains::{click, enter};
use super::compact::{H, at, is_open, window};
use crate::ui_support::FakeBackend;
use crate::ui_support::nested::nested;
use crate::ui_support::remote::{self, DEPS, DESKTOP, HOOKS, TOKEN};
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Action, CommandRun, OutputLine, RunStatus, UiState};
use project_transfer::model::CommandView;
use project_transfer::model::groups::Fold;

const BUILD: &str = "1 · Build, 3 commands, 1 running";
const RELEASE: &str = "1.1 · Release, 2 commands";
const CHECKS: &str = "1.1.1 · Checks, 1 command";
const DAILY: &str = "2 · Daily, 1 command";
const LOOSE: &str = "Ungrouped, 2 commands";

fn compact(s: &mut UiState) {
    nested(s);
    s.me.command_view = CommandView::Compact;
}

/// Does what the core does once a group is to fold or to open.
fn folds(fake: &FakeBackend, h: &mut H) -> Fold {
    let last = fake.actions().last().cloned();
    let Some(Action::FoldCommands(project, fold, folded)) = last else {
        panic!("{last:?}");
    };
    fake.update(|s| {
        let order = s.me.command_order.get_mut(&project).unwrap();
        order.fold(&fold, folded);
    });
    h.run_ok();
    fold
}

fn there(h: &H, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

#[test]
fn a_group_folds_with_the_groups_in_it() {
    for (set, deps) in [
        (nested as fn(&mut UiState), "Run Fetch dependencies"),
        (compact, "Fetch dependencies"),
    ] {
        let (fake, mut h) = window(set);
        for heading in [BUILD, RELEASE, CHECKS, DAILY] {
            assert!(is_open(&h, heading), "{heading}");
        }
        click(&mut h, RELEASE);
        let release = Fold::Group("Build > Release".into());
        assert_eq!(folds(&fake, &mut h), release);
        assert!(!is_open(&h, RELEASE));
        assert!(!there(&h, deps) && !there(&h, CHECKS));
        assert!(is_open(&h, BUILD) && is_open(&h, DAILY));
        click(&mut h, BUILD);
        folds(&fake, &mut h);
        assert!(!there(&h, RELEASE));
        // As it was left.
        click(&mut h, BUILD);
        folds(&fake, &mut h);
        assert!(!is_open(&h, RELEASE) && !there(&h, deps));
        click(&mut h, RELEASE);
        folds(&fake, &mut h);
        assert!(there(&h, deps) && there(&h, CHECKS));
        click(&mut h, LOOSE);
        assert_eq!(folds(&fake, &mut h), Fold::Ungrouped);
        assert!(!there(&h, "Backup") && !there(&h, "Run Backup"));
    }
}

/// The compact view has what the full one has: first what is open goes,
/// then the groups.
#[test]
fn one_link_puts_away_what_shows_and_then_the_groups() {
    for (set, open, away) in [
        (
            nested as fn(&mut UiState),
            "Hide output of Install git hooks",
            "Collapse all command output",
        ),
        (compact, "Run Install git hooks", "Collapse all commands"),
    ] {
        let (fake, mut h) = window(set);
        if away.ends_with("commands") {
            click(&mut h, "Install git hooks. Running…");
        }
        h.get_by_label(open);
        let before = at(&h, away).left_top();
        click(&mut h, away);
        assert!(!there(&h, open), "{open}");
        assert!(fake.actions().is_empty());
        assert_eq!(at(&h, "Collapse groups").left_top(), before);
        click(&mut h, "Collapse groups");
        assert_eq!(folds(&fake, &mut h), Fold::All);
        for heading in [BUILD, DAILY, LOOSE] {
            assert!(!is_open(&h, heading), "{heading}");
        }
        assert!(!there(&h, RELEASE));
        click(&mut h, "Expand groups");
        folds(&fake, &mut h);
        assert!(is_open(&h, RELEASE) && is_open(&h, LOOSE));
        h.get_by_label("Collapse groups");
    }
}

/// What is found shows, in the groups it is in, whether they are folded or
/// not, and a heading there folds nothing.
#[test]
fn a_search_finds_commands_in_folded_groups() {
    let (fake, mut h) = window(|s| {
        nested(s);
        let order = s.me.command_order.values_mut().next().unwrap();
        order.fold(&Fold::All, true);
    });
    assert!(!there(&h, "Run Fetch dependencies"));
    enter(&mut h, "Search commands", "packages");
    h.get_by_label("Run Fetch dependencies");
    for heading in ["1 · Build", "1.1 · Release"] {
        h.get_by_role_and_label(Role::Heading, heading);
        assert!(h.query_by_role_and_label(Role::Button, heading).is_none());
    }
    // By the name of a group: all that is in it.
    enter(&mut h, "Search commands", "build");
    h.get_by_label("Run Install git hooks");
    h.get_by_label("Run Fetch dependencies");
    assert!(!there(&h, "Run API token"));
    click(&mut h, "Clear search commands");
    assert!(!there(&h, "Run Fetch dependencies") && !is_open(&h, BUILD));
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

/// Where every row of the list and what is under it stands.
fn places(h: &H) -> Vec<(String, egui::Rect)> {
    let rows = ["Install git hooks", "Fetch dependencies", "API token"];
    let runs = rows.iter().map(|row| format!("Run {row}"));
    let more = ["Edit Pull files", "Edit Backup", "Edit Fetch dependencies"];
    let headings = ["2 · Daily", "Ungrouped", "Folders"];
    let all = runs.chain(more.into_iter().chain(headings).map(String::from));
    let at = |name: String| {
        let at = h.get_all_by_label(&name).last();
        let at = at.unwrap_or_else(|| panic!("{name}")).rect();
        (name, at)
    };
    all.map(at).collect()
}

/// A run that another computer or a program asked for.
fn asked(by: Option<&str>, lines: usize, status: RunStatus) -> CommandRun {
    let line = |n| OutputLine::new(false, format!("line {n}"));
    CommandRun {
        by_program: by.is_none(),
        lines: (0..lines).map(line).collect(),
        status,
        ..CommandRun::started(by.map(Into::into))
    }
}

/// Computers and programs can run commands one right after the other. Here
/// is what the window's user reads or is about to click.
#[test]
fn no_run_that_others_ask_for_moves_a_row() {
    let done = RunStatus::Exited(Some(0));
    let failed = RunStatus::Failed("No such file or directory (os error 2)".into());
    // With an output shown or not.
    for shown in [false, true] {
        let (fake, mut h) = window(|s| {
            nested(s);
            s.command_runs.clear();
            s.command_runs.insert(HOOKS, asked(None, 6, done.clone()));
            s.command_runs.insert(DEPS, asked(None, 1, done.clone()));
            remote::token_run(s, &[], done.clone());
            let token = (DESKTOP, s.projects[0].id, TOKEN);
            s.remote_runs.get_mut(&token).unwrap().by_program = true;
        });
        if shown {
            click(&mut h, "Finished. Output of Install git hooks");
        }
        let before = places(&h);
        for by in [
            None,
            Some("Laptop Quiet Finch"),
            Some("Desktop Swift Heron"),
        ] {
            for (lines, status) in [
                (0, RunStatus::Running),
                (3, RunStatus::Running),
                (3, done.clone()),
                (0, RunStatus::Running),
                (1, failed.clone()),
                (0, RunStatus::Exited(None)),
            ] {
                fake.update(|s| {
                    for id in [HOOKS, DEPS] {
                        let run = asked(by, lines, status.clone());
                        s.command_runs.insert(id, run);
                    }
                    remote::token_run(s, &["tok"][..lines.min(1)], status.clone());
                    let token = (DESKTOP, s.projects[0].id, TOKEN);
                    s.remote_runs.get_mut(&token).unwrap().by_program = true;
                });
                h.run_ok();
                assert_eq!(places(&h), before, "{by:?} {lines} {status:?}");
            }
        }
        assert!(fake.actions().is_empty());
    }
}

/// Nor does one move a name in the compact view.
#[test]
fn no_run_moves_a_name_in_the_compact_view() {
    let (fake, mut h) = window(|s| {
        compact(s);
        s.command_runs.clear();
    });
    let named = |h: &H| -> Vec<egui::Rect> {
        let all = h.get_all_by_role(Role::Button);
        let names = ["Install git hooks", "Fetch dependencies", "Backup"];
        all.filter(|n| {
            let label = n.accesskit_node().label().unwrap_or_default();
            names.iter().any(|name| label.starts_with(name))
        })
        .map(|n| n.rect())
        .collect()
    };
    let before = named(&h);
    assert_eq!(before.len(), 3);
    for status in [RunStatus::Running, RunStatus::Exited(Some(3))] {
        fake.update(|s| {
            let by = Some("A computer with a name that is rather long");
            s.command_runs.insert(HOOKS, asked(by, 4, status.clone()));
        });
        h.run_ok();
        assert_eq!(named(&h), before);
    }
}

/// The groups in it count too.
#[test]
fn a_folded_group_says_what_goes_on_in_it() {
    let (fake, mut h) = window(|s| {
        nested(s);
        let order = s.me.command_order.values_mut().next().unwrap();
        order.fold(&Fold::Group("Build".into()), true);
    });
    assert!(!is_open(&h, BUILD));
    fake.update(|s| s.command_runs.clear());
    h.run_ok();
    assert!(!is_open(&h, "1 · Build, 3 commands"));
}
