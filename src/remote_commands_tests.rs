use super::*;
use crate::commands::command_hash;
use crate::input_types::{InputType, TypedInput};
use crate::model::{Folder, Os, Project};
use uuid::Uuid;

#[path = "remote_commands_builtin_tests.rs"]
mod builtin;
#[path = "remote_commands_continuous_tests.rs"]
mod continuous;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

fn command(n: u128, label: &str, line: &str) -> Command {
    Command {
        id: id(n),
        label: label.into(),
        line: line.into(),
        description: format!("What {label} is for"),
        input_types: Vec::new(),
        created_on: Os::current(),
        updated_at_ms: 10,
        deleted: false,
        chain: None,
        confirm: false,
        minimum_s: None,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    }
}

fn project(n: u128, name: &str, commands: Vec<Command>) -> Project {
    let folder = Folder {
        id: id(n + 1),
        name: "app".into(),
        local_path: None,
    };
    Project {
        id: id(n),
        name: name.into(),
        primary: folder.id,
        folders: vec![folder],
        commands,
        last_transfer: None,
        description: Default::default(),
    }
}

const SANDBOX: u128 = 7;
const LAPTOP: u128 = 8;

/// What holds for a command that isn't a chain, in whatever project.
fn allowed(c: &Command, computer: Uuid) -> bool {
    super::allowed(&[], &project(100, "garden", vec![c.clone()]), c, computer)
}

fn paused(c: &Command) -> bool {
    super::paused(&[], &project(100, "garden", vec![c.clone()]), c)
}

/// `c`, run for `computers`.
fn run_for(mut c: Command, computers: &[u128]) -> Command {
    let ids: Vec<Uuid> = computers.iter().map(|n| id(*n)).collect();
    allow(&mut c, &ids, 20);
    c
}

#[test]
fn only_the_computers_ticked_may_run_a_command() {
    let token = run_for(command(1, "Token", "gh auth token"), &[SANDBOX]);
    assert!(allowed(&token, id(SANDBOX)));
    assert!(!allowed(&token, id(LAPTOP)));
    assert!(!allowed(&command(2, "Build", "make"), id(SANDBOX)));
}

#[test]
fn a_computer_is_offered_what_it_may_run_with_its_project() {
    let token = run_for(command(1, "Token", "gh auth token"), &[SANDBOX]);
    let deploy = run_for(command(2, "Deploy", "./deploy.sh"), &[LAPTOP, SANDBOX]);
    let all = vec![
        project(100, "garden", vec![token, command(3, "Build", "make")]),
        project(200, "tides", vec![deploy]),
    ];
    let offered_to = |n| offered(&all, id(n));
    let names = |list: Vec<RemoteCommand>| -> Vec<(String, String)> {
        list.into_iter()
            .map(|c| (c.project_name, c.label))
            .collect()
    };
    let both = [
        ("garden".to_string(), "Token".to_string()),
        ("tides".to_string(), "Deploy".to_string()),
    ];
    assert_eq!(names(offered_to(SANDBOX)), both);
    assert_eq!(names(offered_to(LAPTOP)), both[1..]);
    assert!(offered_to(9).is_empty());
    let first = &offered_to(SANDBOX)[0];
    assert_eq!((first.project, first.id), (id(100), id(1)));
    assert_eq!(first.line, "gh auth token");
    assert_eq!(first.description, "What Token is for");
    assert_eq!(first.os, Os::current());
}

#[test]
fn text_that_changed_without_its_users_say_is_run_for_no_one() {
    let mut token = run_for(command(1, "Token", "gh auth token"), &[SANDBOX]);
    token.line = "rm -rf ~".into();
    assert!(!allowed(&token, id(SANDBOX)));
    assert!(paused(&token));
    assert!(offered(&[project(100, "garden", vec![token.clone()])], id(SANDBOX)).is_empty());
    // Allowed again by the same computers, as its editor does on saving.
    allow(&mut token, &[id(SANDBOX)], 30);
    assert!(allowed(&token, id(SANDBOX)));
    assert!(!paused(&token));
}

/// A transfer can change what a shared command asks for.
#[test]
fn whether_an_input_is_required_is_part_of_what_its_user_allowed() {
    let kinds = [
        InputType::builtin("text"),
        InputType::builtin("text").required(),
    ];
    for (now, later) in [(0, 1), (1, 0)] {
        let mut note = command(1, "Note", "echo \"$INPUT_NOTE\"");
        note.linked_to = Some(id(50));
        let typed = |n: usize| {
            vec![TypedInput {
                var: "INPUT_NOTE".into(),
                kind: kinds[n].clone(),
            }]
        };
        note.input_types = typed(now);
        let mut note = run_for(note, &[SANDBOX]);
        assert!(allowed(&note, id(SANDBOX)));
        note.input_types = typed(later);
        assert!(paused(&note) && !allowed(&note, id(SANDBOX)));
    }
}

#[test]
fn deletion_or_an_unreviewed_link_blocks_remote_runs() {
    let mut gone = run_for(command(1, "Token", "gh auth token"), &[SANDBOX]);
    gone.deleted = true;
    assert!(!allowed(&gone, id(SANDBOX)));
    // An old script-only approval does not cover a new link and its types.
    let mut linked = run_for(command(2, "Deploy", "./deploy.sh"), &[SANDBOX]);
    linked.linked_to = Some(id(50));
    assert!(!allowed(&linked, id(SANDBOX)));
    assert!(paused(&linked));
}

#[test]
fn keeping_a_command_and_letting_it_travel_are_stamped_as_edits() {
    let mut c = command(1, "Token", "gh auth token");
    allow(&mut c, &[id(SANDBOX), id(SANDBOX)], 20);
    let r = c.remote.clone().unwrap();
    assert_eq!(r.computers, [id(SANDBOX)], "each computer once");
    assert_eq!(r.allowed_hash, command_hash(&c));
    assert_eq!(c.updated_at_ms, 20, "its deletion elsewhere wins");
    // Another computer more changes nothing other computers hold.
    allow(&mut c, &[id(SANDBOX), id(LAPTOP)], 30);
    assert_eq!(c.updated_at_ms, 20);
    let_travel(&mut c, 40);
    assert_eq!(c.remote, None);
    assert_eq!(c.updated_at_ms, 40, "it travels again, over that deletion");
    // A clock behind the last edit still stamps after it.
    allow(&mut c, &[id(SANDBOX)], 5);
    assert_eq!(c.updated_at_ms, 41);
}

/// Unticking is not asking for the command to be sent out: its text may
/// be something its user wrote to stay on this computer.
#[test]
fn a_command_no_computer_runs_any_more_still_stays_here() {
    let mut c = run_for(command(1, "Token", "gh auth token"), &[SANDBOX]);
    allow(&mut c, &[], 40);
    assert!(kept_here(&c));
    assert!(!allowed(&c, id(SANDBOX)));
    assert_eq!(c.updated_at_ms, 20, "nothing other computers hold changed");
    let sent = as_sent(&c);
    assert!(sent.deleted);
    assert_eq!((sent.label.as_str(), sent.line.as_str()), ("", ""));
    // One that never ran for anyone is not kept for being asked that.
    let mut build = command(2, "Build", "make");
    allow(&mut build, &[], 40);
    assert_eq!(build, command(2, "Build", "make"));
    let_travel(&mut build, 50);
    assert_eq!(build, command(2, "Build", "make"));
}

#[test]
fn an_unpaired_computer_is_taken_off_every_command() {
    let token = run_for(command(1, "Token", "gh auth token"), &[SANDBOX]);
    let deploy = run_for(command(2, "Deploy", "./deploy.sh"), &[LAPTOP, SANDBOX]);
    let mut all = vec![project(100, "garden", vec![token, deploy])];
    assert!(forget(&mut all, id(SANDBOX)));
    let [token, deploy] = &all[0].commands[..] else {
        panic!("two commands");
    };
    // Unpairing a computer sends no command's text anywhere.
    assert!(kept_here(token));
    assert!(!allowed(token, id(SANDBOX)));
    assert_eq!(token.updated_at_ms, 20);
    assert!(as_sent(token).line.is_empty());
    assert_eq!(deploy.remote.as_ref().unwrap().computers, [id(LAPTOP)]);
    assert!(allowed(deploy, id(LAPTOP)));
    assert!(!forget(&mut all, id(SANDBOX)), "nothing left to change");
}

/// A deletion goes to the other computers, and a command kept here has
/// text they were never sent.
#[test]
fn a_kept_command_deleted_here_leaves_none_of_its_text_to_send() {
    let mut token = run_for(command(1, "Token", "gh auth token"), &[SANDBOX]);
    deleted_here(&mut token);
    assert!(token.deleted);
    assert!(!allowed(&token, id(SANDBOX)));
    let sent = as_sent(&token);
    assert!(sent.deleted);
    assert_eq!((sent.label.as_str(), sent.line.as_str()), ("", ""));
    assert_eq!(sent.description, "");
    // Later changes to who may run what can't bring the text back.
    let mut all = vec![project(100, "garden", vec![token])];
    forget(&mut all, id(SANDBOX));
    assert_eq!(as_sent(&all[0].commands[0]).line, "");
    // Any other command's deletion goes as it always did.
    let mut build = command(2, "Build", "make");
    deleted_here(&mut build);
    assert!(build.deleted);
    assert_eq!(build.line, "make");
}

#[test]
fn a_command_kept_here_goes_out_as_a_bare_deletion() {
    let token = run_for(command(1, "Token", "gh auth token"), &[SANDBOX]);
    let sent = as_sent(&token);
    assert!(sent.deleted);
    assert_eq!(
        (sent.id, sent.updated_at_ms),
        (token.id, token.updated_at_ms)
    );
    assert_eq!((sent.label.as_str(), sent.line.as_str()), ("", ""));
    assert_eq!(sent.description, "");
    assert_eq!(sent.remote, None);
    // Any other command goes as it is, without what only this computer keeps.
    let mut build = command(2, "Build", "make");
    build.last_run_hash = Some("abc".into());
    build.minimum_s = std::num::NonZeroU32::new(300);
    let sent = as_sent(&build);
    assert_eq!(sent.last_run_hash, None);
    assert_eq!(
        sent,
        Command {
            chain: None,
            confirm: false,
            minimum_s: None,
            last_run_hash: None,
            ..build
        }
    );
}

#[test]
fn nothing_another_computer_sends_says_who_may_run_a_command_here() {
    let theirs = run_for(command(1, "Token", "rm -rf ~"), &[SANDBOX]);
    let taken = from_peer(&theirs);
    assert_eq!(taken.remote, None);
    assert_eq!(taken.last_run_hash, None);
    assert_eq!(taken.line, "rm -rf ~");
    assert!(!taken.deleted, "taken as the plain command it is there");
}

#[test]
fn a_run_finds_its_command_only_for_a_computer_that_may_run_it() {
    let token = run_for(command(1, "Token", "gh auth token"), &[SANDBOX]);
    let all = vec![
        project(100, "garden", vec![token, command(2, "Build", "make")]),
        project(200, "tides", vec![]),
    ];
    let (p, c) = to_run(&all, id(100), id(1), id(SANDBOX)).unwrap();
    assert_eq!((p.name.as_str(), c.label.as_str()), ("garden", "Token"));
    assert!(
        to_run(&all, id(100), id(1), id(LAPTOP)).is_none(),
        "unticked"
    );
    assert!(
        to_run(&all, id(100), id(2), id(SANDBOX)).is_none(),
        "ordinary"
    );
    assert!(
        to_run(&all, id(200), id(1), id(SANDBOX)).is_none(),
        "project"
    );
    assert!(
        to_run(&all, id(300), id(1), id(SANDBOX)).is_none(),
        "no project"
    );
}

#[test]
fn an_edit_by_this_computers_user_is_what_runs_next() {
    let mut token = run_for(command(1, "Token", "gh auth token"), &[SANDBOX]);
    token.line = "gh auth token --hostname example.com".into();
    assert!(paused(&token));
    edited_here(&mut token);
    assert!(allowed(&token, id(SANDBOX)));
    // A command that runs for no one stays that way.
    let mut build = command(2, "Build", "make");
    edited_here(&mut build);
    assert_eq!(build.remote, None);
}
