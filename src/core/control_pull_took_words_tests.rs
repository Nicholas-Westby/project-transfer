//! What the activity strip's line says a pull took from this computer.

use super::tests::{failed, said};
use super::*;
use crate::control::pull::Gone;
use crate::transfer::{Failure, OnlyHere};

fn gone(rel: &str) -> Gone {
    Gone {
        folder: "garden".into(),
        rel: rel.into(),
        line: rel.into(),
        ..Default::default()
    }
}

fn only(rel: &str) -> OnlyHere {
    OnlyHere {
        folder: "garden".into(),
        rel: rel.into(),
        line: rel.into(),
        is_dir: false,
        removed: false,
        in_part: false,
    }
}

#[test]
fn a_finished_pull_says_what_came_and_what_it_took_from_here() {
    let s = Summary {
        files: 3,
        removed: 2,
        took_ms: 2500,
        ..Default::default()
    };
    let mut plan = Planned {
        removes: vec![gone("old.txt"), gone("drafts")],
        differs: true,
        ..Default::default()
    };
    let told = |plan: &Planned, s: &Summary| {
        said(Went::Ended(plan.clone().into(), PullEnd::Done(s.clone())))
    };
    assert_eq!(
        told(&plan, &s),
        (
            false,
            "A program on this computer pulled 3 files of `Garden` from Host in 2.5 s. Removed \
             2 items."
                .to_string()
        )
    );
    // What it took with no record that the other computer ever had it
    // is worth a look: nobody was shown those lines.
    plan.only_here = vec![only("plan.txt")];
    let (warning, text) = told(&plan, &s);
    assert!(warning);
    assert!(
        text.ends_with(
            " Removed 2 items. It replaced or removed 1 with no record that Host ever had it."
        ),
        "{text}"
    );
    plan.only_here.push(only("notes.md"));
    let text = told(&plan, &s).1;
    assert!(
        text.ends_with(" It replaced or removed 2 with no record that Host ever had them."),
        "{text}"
    );
    // A repository is one of them, however many of its files changed.
    plan.only_here = vec![only(".git/index"), only(".git/HEAD")];
    let text = told(&plan, &s).1;
    assert!(
        text.ends_with(" It replaced or removed 1 with no record that Host ever had it."),
        "{text}"
    );
    // Neither is said of what a failure kept.
    let mut kept = s.clone();
    kept.failures = vec![failed(".git/index"), failed(".git/HEAD"), failed("drafts")];
    let text = told(&plan, &kept).1;
    assert!(text.contains(" Removed 1 item. 3 could not be"), "{text}");
}

/// Removing a folder goes file by file, so one that failed may be gone
/// in part, which "nothing was pulled" would hide.
#[test]
fn a_folder_it_could_not_remove_whole_is_said_and_is_a_warning() {
    let drafts = Gone {
        is_dir: true,
        ..gone("drafts")
    };
    let mut plan = Planned {
        removes: vec![drafts],
        differs: true,
        ..Default::default()
    };
    let s = Summary {
        took_ms: 100,
        failures: vec![Failure {
            part_gone: true,
            ..failed("drafts")
        }],
        ..Default::default()
    };
    let told = |plan: &Planned| said(Went::Ended(plan.clone().into(), PullEnd::Done(s.clone())));
    assert_eq!(
        told(&plan),
        (
            true,
            "A program on this computer pulled no files of `Garden` from Host in 0.1 s. Could \
             not remove 1 folder whole, and some of what was in it may be gone. 1 could not be \
             copied or removed; open the log folder in Settings to see why."
                .to_string()
        )
    );
    // With no record that the other computer ever had what was in it.
    plan.only_here = vec![OnlyHere {
        is_dir: true,
        removed: true,
        ..only("drafts")
    }];
    let text = told(&plan).1;
    assert!(
        text.contains(
            " may be gone. It replaced or removed 1, in whole or in part, with no record that \
             Host ever had it. 1 could not be"
        ),
        "{text}"
    );
}
