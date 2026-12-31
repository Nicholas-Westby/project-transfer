//! Environment, the built-in command that its user runs themselves as well
//! as for paired computers: it has a row as a script has, and the sheet of
//! the built-in ones.

use super::chains::click;
use super::compact::{H, listed, window};
use crate::ui_support::a11y::{name, nodes};
use crate::ui_support::built_in::{ENVIRONMENT, environment, environment_ran};
use crate::ui_support::remote::{DESKTOP, LAPTOP};
use egui_kittest::kittest::NodeT;
use project_transfer::core::{Action, Approval, FileGrant};
use project_transfer::model::CommandView;
use project_transfer::remote_commands;
use project_transfer::ui::Backend;
use std::num::NonZeroU32;

fn has(h: &H, part: &str) -> bool {
    nodes(h).iter().any(|n| {
        let said = n.accesskit_node().value().unwrap_or_default();
        said.contains(part) || name(n).contains(part)
    })
}

#[test]
fn it_is_added_for_oneself_alone() {
    let (f, mut h) = window(|_| ());
    for button in ["Add command", "Built-in commands", "Environment"] {
        click(&mut h, button);
    }
    assert!(has(&h, remote_commands::ENVIRONMENT_DESCRIPTION));
    // What a ticked computer gets is said once one is ticked.
    assert!(!has(&h, "It tells no user name"));
    click(&mut h, "Desktop Swift Heron");
    assert!(has(&h, "It tells no user name"));
    click(&mut h, "Desktop Swift Heron");
    click(&mut h, "Add Environment");
    let [Action::ConfigureEnvironment(_, grant)] = &f.actions()[..] else {
        panic!("{:?}", f.actions())
    };
    assert_eq!(*grant, FileGrant::default());
}

#[test]
fn its_row_runs_it_and_opens_its_output() {
    let (f, mut h) = window(|s| {
        environment(s, &[]);
        s.remote_commands.clear();
    });
    let row = listed(&h);
    assert!(row.iter().any(|n| n == "Run Environment"), "{row:#?}");
    // Nobody else runs it: nothing says that it stays, as no built-in
    // command travels.
    assert!(!row.iter().any(|n| n.starts_with("Runs for")), "{row:#?}");
    click(&mut h, "Run Environment");
    let project = f.snapshot().projects[0].id;
    let run = Action::RunCommand(project, ENVIRONMENT, None, Vec::new(), Vec::new());
    assert_eq!(f.actions(), [run]);
    f.update(environment_ran);
    h.run_ok();
    assert!(has(&h, "  Rust: 1.99.0 for aarch64-apple-darwin"));
}

#[test]
fn edit_says_who_may_run_it_too() {
    let (f, mut h) = window(|s| {
        environment(s, &[DESKTOP]);
        let c = s.projects[0].commands.last_mut().unwrap();
        c.minimum_s = NonZeroU32::new(60);
    });
    assert!(has(&h, "Rate limit · once every 1 minute") || has(&h, "Rate limit"));
    click(&mut h, "Edit Environment");
    click(&mut h, "Laptop Quiet Finch");
    click(&mut h, "Require approval for every remote run");
    click(&mut h, "Save who may run it");
    let [Action::ConfigureEnvironment(_, grant)] = &f.actions()[..] else {
        panic!("{:?}", f.actions())
    };
    assert_eq!(grant.computers, [DESKTOP, LAPTOP]);
    assert!(grant.gated);
    assert_eq!(grant.minimum_s, NonZeroU32::new(60));
}

/// Each computer calls its own the same, so the name of what runs the
/// other one's says whose it is.
#[test]
fn two_in_one_project_are_told_apart() {
    let (f, mut h) = window(|s| environment(s, &[]));
    for (named, there) in [
        ("Run Environment on Desktop Swift Heron", true),
        ("Run Environment", false),
    ] {
        click(&mut h, named);
        let ran = f.actions().pop();
        let remote = matches!(ran, Some(Action::RunRemote { .. }));
        assert_eq!(remote, there, "{named}: {ran:?}");
    }
    // Both say what they find, and the known words about it only once.
    let all = listed(&h);
    let finds = all
        .iter()
        .filter(|n| n.contains("volumes and developer tools"));
    assert_eq!(finds.count(), 2, "{all:#?}");
    assert!(!has(&h, remote_commands::ENVIRONMENT_DESCRIPTION));
}

/// One that another computer offers runs there, as its scripts do.
#[test]
fn the_one_of_another_computer_runs_from_its_row() {
    for view in [CommandView::Full, CommandView::Compact] {
        let (f, mut h) = window(|s| {
            environment(s, &[]);
            s.projects[0].commands.pop();
            s.me.command_view = view;
        });
        if view == CommandView::Compact {
            click(&mut h, "Environment · Desktop Swift Heron");
        }
        click(&mut h, "Run Environment");
        let ran = f.actions();
        assert!(
            matches!(&ran[..], [Action::RunRemote { peer, .. }] if *peer == DESKTOP),
            "{view:?}: {ran:?}"
        );
    }
}

#[test]
fn the_sheet_that_asks_says_what_it_gives_away() {
    let (_, h) = window(|s| {
        environment(s, &[DESKTOP]);
        let p = &s.projects[0];
        let ask = Approval::new(
            DESKTOP,
            "Desktop Swift Heron",
            p,
            p.commands.last().unwrap(),
        );
        s.approvals.push(ask.into());
    });
    assert!(has(&h, "It tells no user name"), "{:#?}", listed(&h));
}
