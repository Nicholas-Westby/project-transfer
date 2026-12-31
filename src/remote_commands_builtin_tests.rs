//! The built-in command that runs nothing and lets the computers ticked
//! for it pull its project's files.

use super::{LAPTOP, SANDBOX, command, id, paused, project, run_for};
use crate::remote_commands::*;

fn pulled_by(computers: &[u128]) -> Command {
    let ids: Vec<InstanceId> = computers.iter().map(|n| id(*n)).collect();
    pull_files(&ids, 20)
}

#[test]
fn the_built_in_has_nothing_to_run_and_stays_on_this_computer() {
    let c = pulled_by(&[SANDBOX, SANDBOX]);
    assert_eq!((c.label.as_str(), c.line.as_str()), ("Pull files", ""));
    assert_eq!(builtin(&c), Some(PULL_FILES));
    assert_eq!(c.remote.as_ref().unwrap().computers, [id(SANDBOX)]);
    assert!(kept_here(&c) && !paused(&c));
    assert_eq!(builtin(&command(1, "Build", "make")), None);
}

#[test]
fn a_computer_pulls_a_projects_files_only_while_it_is_ticked_for_them() {
    let token = run_for(command(1, "Token", "gh auth token"), &[LAPTOP]);
    let mut all = vec![
        project(100, "garden", vec![pulled_by(&[SANDBOX]), token]),
        project(200, "tides", Vec::new()),
    ];
    assert!(may_pull(&all, id(100), id(SANDBOX)));
    // Running a command there is not reading its files.
    assert!(!may_pull(&all, id(100), id(LAPTOP)));
    assert!(!may_pull(&all, id(200), id(SANDBOX)));
    assert!(!may_pull(&all, id(300), id(SANDBOX)));
    assert!(pulled_by_others(&all[0]) && !pulled_by_others(&all[1]));

    assert!(forget(&mut all, id(SANDBOX)));
    assert!(!may_pull(&all, id(100), id(SANDBOX)));
    assert!(!pulled_by_others(&all[0]));
}

#[test]
fn a_deleted_built_in_lets_no_one_pull() {
    let mut c = pulled_by(&[SANDBOX]);
    deleted_here(&mut c);
    let all = [project(100, "garden", vec![c])];
    assert!(!may_pull(&all, id(100), id(SANDBOX)));
    assert!(offered(&all, id(SANDBOX)).is_empty());
}

#[test]
fn ticking_other_computers_leaves_it_the_built_in() {
    let mut c = pulled_by(&[SANDBOX]);
    allow(&mut c, &[id(LAPTOP)], 30);
    assert_eq!(builtin(&c), Some(PULL_FILES));
    let all = [project(100, "garden", vec![c.clone()])];
    assert!(may_pull(&all, id(100), id(LAPTOP)));
    assert!(!may_pull(&all, id(100), id(SANDBOX)));
    // With nobody ticked it stays, for its user to tick someone again.
    allow(&mut c, &[], 40);
    assert_eq!(builtin(&c), Some(PULL_FILES));
    assert!(!pulled_by_others(&project(100, "garden", vec![c])));
}

#[test]
fn it_is_offered_by_what_it_is_with_words_for_a_version_that_cannot_use_it() {
    let all = [project(100, "garden", vec![pulled_by(&[SANDBOX])])];
    let list = offered(&all, id(SANDBOX));
    assert_eq!(list.len(), 1);
    let c = &list[0];
    assert_eq!(c.builtin.as_deref(), Some(PULL_FILES));
    assert_eq!((c.label.as_str(), c.line.as_str()), ("Pull files", ""));
    assert_eq!((c.project, c.project_name.as_str()), (id(100), "garden"));
    // An older version shows it as a command, with this for its user.
    assert!(
        c.description
            .contains("Update Project Transfer on this computer")
    );
    assert!(offered(&all, id(LAPTOP)).is_empty());
}

#[test]
fn a_built_in_this_version_does_not_know_is_offered_to_no_one() {
    let mut c = pulled_by(&[SANDBOX]);
    c.remote.as_mut().unwrap().builtin = Some("phase_of_the_moon".into());
    let all = [project(100, "garden", vec![c])];
    assert!(offered(&all, id(SANDBOX)).is_empty());
    assert!(!may_pull(&all, id(100), id(SANDBOX)));
}

#[test]
fn nothing_of_it_goes_to_another_computer_and_none_can_send_one() {
    let c = pulled_by(&[SANDBOX]);
    let sent = as_sent(&c);
    assert!(sent.deleted && sent.remote.is_none() && sent.label.is_empty());
    // A peer's copy that claims to be one is a plain command here.
    assert_eq!(builtin(&from_peer(&c)), None);
}

#[test]
fn a_plain_command_is_offered_as_no_built_in() {
    let token = run_for(command(1, "Token", "gh auth token"), &[SANDBOX]);
    let all = [project(100, "garden", vec![token])];
    assert_eq!(offered(&all, id(SANDBOX))[0].builtin, None);
}

/// A version from before it takes any `builtin` it doesn't know for Pull
/// files, and so gets this one as a command that prints something.
#[test]
fn environment_is_offered_as_a_command_an_older_version_can_run() {
    let mut c = environment(&[id(SANDBOX)], 20);
    assert!(runs_app(&c) && kept_here(&c) && !paused(&c));
    assert!(!runs_app(&pulled_by(&[SANDBOX])));
    let sent = |c: &Command| {
        let all = [project(100, "garden", vec![c.clone()])];
        offered(&all, id(SANDBOX)).remove(0)
    };
    let one = sent(&c);
    assert_eq!(
        (one.builtin.as_deref(), one.built_in()),
        (None, Some(ENVIRONMENT))
    );
    assert_eq!(one.line, ENVIRONMENT_LINE);
    assert_eq!(one.description, ENVIRONMENT_DESCRIPTION);
    c.description = "Read it before you build".into();
    assert_eq!(sent(&c).description, "Read it before you build");
    // It is no leave to copy anything.
    let all = [project(100, "garden", vec![c])];
    assert!(!may_pull(&all, id(100), id(SANDBOX)));
    assert!(!may_push(&all, id(100), id(SANDBOX)));
    assert!(pull_offers(&offered(&all, id(SANDBOX))).is_empty());
}
