use super::*;
use crate::control::commands::Offered;
use crate::model::Os;
use crate::net::Place;
use crate::protocol::RemoteCommand;
use crate::remote_commands::PULL_FILES;
use crate::transfer::{Failure, LeftOut, OnlyHere};

pub(in crate::control) fn pull_files() -> Offered {
    Offered {
        computer: uuid::Uuid::from_u128(7),
        computer_name: "Host".into(),
        command: RemoteCommand {
            gated: false,
            id: uuid::Uuid::from_u128(1),
            label: "Pull files".into(),
            line: String::new(),
            description: String::new(),
            input_types: Vec::new(),
            project: uuid::Uuid::from_u128(2),
            project_name: "Garden".into(),
            os: Os::current(),
            builtin: Some(PULL_FILES.into()),
            app: None,
            chain: None,
        },
    }
}

pub(super) fn plan() -> Planned {
    Planned {
        folders: vec![("garden".into(), "/home/sam/Dev/garden".into())],
        ..Default::default()
    }
}

/// A path of `garden` that only this computer had: a folder's ends in a
/// slash.
pub(super) fn only(rel: &str, removed: bool) -> OnlyHere {
    OnlyHere {
        folder: "garden".into(),
        rel: rel.trim_end_matches('/').into(),
        line: rel.trim_end_matches('/').into(),
        is_dir: rel.ends_with('/'),
        removed,
        in_part: false,
    }
}

/// A path of `garden` that goes: a folder's ends in a slash, and
/// `holding` says how many files it had.
pub(super) fn gone(rel: &str, holding: &str) -> Gone {
    Gone {
        folder: "garden".into(),
        rel: rel.trim_end_matches('/').into(),
        is_dir: rel.ends_with('/'),
        holding: holding.into(),
        line: rel.trim_end_matches('/').into(),
    }
}

/// A file of `folder` that this computer could not write or remove.
pub(super) fn failed(folder: &str, rel: &str, why: &str) -> Failure {
    Failure {
        folder: folder.into(),
        rel: rel.into(),
        why: why.into(),
        place: Place::Here,
        part_gone: false,
    }
}

const TIME: Duration = Duration::from_secs(120);

pub(super) fn answer(plan: &Planned, end: &PullEnd) -> Value {
    pull_result(
        &Job::of_builtin(&pull_files()),
        plan,
        end,
        TIME,
        Duration::from_millis(1500),
    )
}

#[test]
fn a_finished_pull_says_what_came_and_where_it_is() {
    let s = Summary {
        files: 3,
        bytes: 1_500_000,
        removed: 1,
        ..Default::default()
    };
    let mut p = plan();
    p.removes = vec![gone("old.txt", "")];
    let a = answer(&p, &PullEnd::Done(s));
    assert_eq!(
        a,
        json!({
            "command": "Pull files",
            "command_id": uuid::Uuid::from_u128(1),
            "builtin": "pull_files",
            "computer": "Host",
            "computer_id": uuid::Uuid::from_u128(7),
            "project": "Garden",
            "project_id": uuid::Uuid::from_u128(2),
            "exit_code": 0,
            "stdout": "Pulled 3 files (1.5 MB) of `Garden` from Host. Removed 1 item.\n\
                       Folder `garden` is at /home/sam/Dev/garden\n\
                       Removed from this computer, as Host doesn't have them:\n  \
                       garden/old.txt\n",
            "stderr": "",
            "timed_out": false,
            "truncated": false,
            "duration_ms": 1500,
            "pulled": {
                "folders": [{ "name": "garden", "path": "/home/sam/Dev/garden" }],
                "left_out": [],
                "ignored": [],
                "ignored_files": 0,
                "skipped": 0,
                "left_in_place": 0,
                "files": 3,
                "bytes": 1_500_000,
                "removed": 1,
                "in_part": 0,
                "only_here": 0,
                "failed": 0,
            },
        })
    );
}

#[test]
fn a_pull_with_nothing_to_do_is_a_success_that_says_so() {
    let a = answer(&plan(), &PullEnd::Done(Summary::default()));
    assert_eq!(a["exit_code"], 0);
    assert_eq!(
        a["stdout"],
        "Nothing to pull: `Garden` on this computer already matches Host.\n\
         Folder `garden` is at /home/sam/Dev/garden\n"
    );
}

#[test]
fn files_that_could_not_be_copied_make_it_a_failure() {
    let s = Summary {
        files: 2,
        failures: vec![
            Failure {
                folder: "garden".into(),
                rel: "data/big.bin".into(),
                why: "No space left\non device".into(),
                place: Place::Here,
                part_gone: false,
            },
            Failure {
                folder: "garden".into(),
                rel: "locked.db".into(),
                why: "Permission denied".into(),
                place: Place::Peer,
                part_gone: false,
            },
        ],
        ..Default::default()
    };
    let a = answer(&plan(), &PullEnd::Done(s));
    assert_eq!(
        (&a["exit_code"], &a["pulled"]["failed"]),
        (&json!(1), &json!(2))
    );
    assert_eq!(
        a["stderr"],
        "Could not copy or remove 2 items:\n  \
         garden/data/big.bin: No space left on device (on this computer)\n  \
         garden/locked.db: Permission denied (on Host)\n"
    );
}

#[test]
fn a_project_with_no_folder_to_pull_is_a_failure() {
    let p = Planned {
        left_out: vec![LeftOut {
            name: "garden".into(),
            reason: "It is not on Host, and pulling it would empty the copy here.".into(),
        }],
        ..Default::default()
    };
    let a = answer(&p, &PullEnd::Done(Summary::default()));
    assert_eq!(a["exit_code"], 1);
    assert_eq!(
        a["stdout"],
        "Pulled nothing of `Garden` from Host.\n\
         Left out folder `garden`: It is not on Host, and pulling it would empty the copy \
         here.\n"
    );
    assert_eq!(
        a["stderr"],
        "None of the folders of `Garden` could be pulled. The reasons are above.\n"
    );
    assert_eq!(
        a["pulled"]["left_out"],
        json!([{ "folder": "garden", "reason": "It is not on Host, and pulling it would empty the copy here." }])
    );
    // A folder left out beside one that came is said, and no failure.
    let mut some = plan();
    some.left_out = p.left_out.clone();
    assert_eq!(
        answer(&some, &PullEnd::Done(Summary::default()))["exit_code"],
        0
    );
}

#[test]
fn a_pull_that_stopped_has_no_exit_code_and_says_why() {
    let a = answer(
        &plan(),
        &PullEnd::Stopped("The connection to Host was lost".into()),
    );
    assert_eq!(
        (&a["exit_code"], &a["timed_out"]),
        (&Value::Null, &json!(false))
    );
    assert_eq!(
        a["error"],
        "The connection to Host was lost. What it copied, replaced or removed by then stays \
         that way, and each file is whole. Ask again to pull the rest."
    );
    // How much came by then isn't known, but where it would be is.
    assert_eq!(a["stdout"], "Folder `garden` is at /home/sam/Dev/garden\n");
    assert_eq!(
        a["pulled"],
        json!({
            "folders": [{ "name": "garden", "path": "/home/sam/Dev/garden" }],
            "left_out": [],
            "ignored": [],
            "ignored_files": 0,
            "skipped": 0,
            "left_in_place": 0,
        })
    );
    let a = answer(&plan(), &PullEnd::TimedOut);
    assert_eq!(
        (&a["exit_code"], &a["timed_out"]),
        (&Value::Null, &json!(true))
    );
    assert_eq!(
        a["error"],
        "The pull was stopped when your 120 seconds ran out. What it copied, replaced or \
         removed by then stays that way, and each file is whole. Ask again to pull the rest."
    );
}

#[test]
fn time_that_ran_out_while_comparing_pulled_nothing() {
    let reply = not_compared_in_time(&Job::of_builtin(&pull_files()), TIME);
    assert_eq!(reply.status, 504);
    let said: Value = serde_json::from_slice(&reply.body).unwrap();
    assert_eq!(
        said["error"],
        "`Pull files` was still comparing `Garden` on this computer with Host when your 120 \
         seconds ran out, so nothing was pulled. Allow more time with \"timeout_seconds\"."
    );
}
