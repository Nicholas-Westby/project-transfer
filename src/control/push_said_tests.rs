//! A push in words: the pull's words with the two computers' parts
//! swapped, under `pushed` and `only_there`.

use super::tests::{failed, gone, only, plan};
use super::*;
use crate::model::Direction;
use crate::transfer::LeftOut;

fn push() -> Job {
    Job {
        direction: Direction::Push,
        computer: uuid::Uuid::from_u128(7),
        computer_name: "Host".into(),
        project: uuid::Uuid::from_u128(2),
        project_name: "Garden".into(),
        command: None,
    }
}

fn answer(plan: &Planned, end: &PullEnd) -> Value {
    let (time, took) = (Duration::from_secs(120), Duration::from_millis(1500));
    pull_result(&push(), plan, end, time, took)
}

#[test]
fn a_push_says_what_it_did_to_the_other_computer() {
    let plan = Planned {
        removes: vec![gone("old.txt", "")],
        only_here: vec![only("plan.txt", false), only("scratch/", true)],
        skipped: vec![("garden/con.txt".into(), "Windows keeps that name.".into())],
        left_in_place: vec![("garden/a\\b".into(), "It has a backslash.".into())],
        ignored: vec!["garden/node_modules".into()],
        claimed: vec![("garden".into(), "/srv/garden".into())],
        description: true,
        ..plan()
    };
    let done = Summary {
        files: 3,
        bytes: 1500,
        failures: vec![failed("garden", "locked.txt", "Permission denied")],
        ..Default::default()
    };
    let answer = answer(&plan, &PullEnd::Done(done));
    assert_eq!(answer["direction"], "push");
    assert!(answer.get("command").is_none(), "{answer}");
    assert!(answer.get("pulled").is_none(), "{answer}");
    let pushed = &answer["pushed"];
    assert_eq!(
        (&pushed["files"], &pushed["removed"], &pushed["only_there"]),
        (&json!(3), &json!(1), &json!(2)),
        "{answer}"
    );
    let out = answer["stdout"].as_str().unwrap();
    for line in [
        "Pushed 3 files (1.5 KB) of `Garden` to Host. Removed 1 item.\n",
        "Folder `garden` is at /home/sam/Dev/garden on Host\n",
        "Note: `Garden` on Host has the description from this computer now.\n",
        "Note: /srv/garden was on Host already, with files in it, and is the project's folder \
         `garden` now. What differed from this computer's copy was replaced, and what this \
         computer doesn't have was removed, except what `stderr` names.\n",
        "Removed from Host, as this computer doesn't have them:\n  garden/old.txt\n",
        "Replaced or removed, with no record that this computer ever had Host's copy:\n  \
         garden/plan.txt: replaced\n  garden/scratch/: removed\n",
        "Skipped 1 item that Host can't hold:\n",
        "Left 1 item in place on Host, though this computer doesn't have it:\n",
        "Not compared or pushed, as this computer's ignore list leaves it out: 1 folder on this \
         computer. To push it, change the ignore list in Project Transfer's Settings on this \
         computer, or push in its window with Send everything ticked:\n",
    ] {
        assert!(out.contains(line), "missing {line:?} in:\n{out}");
    }
    assert!(
        answer["stderr"]
            .as_str()
            .unwrap()
            .contains("Could not copy or remove 1 item:")
    );
}

#[test]
fn a_push_that_did_nothing_or_stopped_says_so_for_the_other_computer() {
    let none = answer(&plan(), &PullEnd::Done(Summary::default()));
    assert_eq!(
        none["stdout"],
        "Nothing to push: `Garden` on Host already matches this computer.\nFolder `garden` is \
         at /home/sam/Dev/garden on Host\n"
    );
    let new = Planned {
        new_project: true,
        ..plan()
    };
    let made = answer(&new, &PullEnd::Done(Summary::default()));
    assert!(
        made["stdout"].as_str().unwrap().starts_with(
            "Pushed no files of `Garden` to Host: there were none to push. The project is new \
             on Host.\n"
        ),
        "{made}"
    );
    let left = Planned {
        folders: vec![],
        left_out: vec![LeftOut {
            name: "garden".into(),
            reason: "It is not on this computer.".into(),
        }],
        ..plan()
    };
    let nothing = answer(&left, &PullEnd::Done(Summary::default()));
    assert_eq!(nothing["exit_code"], 1);
    assert!(
        nothing["stderr"]
            .as_str()
            .unwrap()
            .contains("None of the folders of `Garden` could be pushed.")
    );
    let going = Planned {
        removes: vec![gone("old.txt", "")],
        ..plan()
    };
    let stopped = answer(&going, &PullEnd::TimedOut);
    assert_eq!(stopped["timed_out"], true);
    let why = stopped["error"].as_str().unwrap();
    assert!(
        why.starts_with("The push was stopped when your 120 seconds ran out."),
        "{why}"
    );
    assert!(why.ends_with("Ask again to push the rest."), "{why}");
    // The other computer records each folder as the push begins it, so
    // one that stopped can't say a folder is there.
    let out = stopped["stdout"].as_str().unwrap();
    assert!(
        out.contains("Folder `garden` goes to /home/sam/Dev/garden on Host\n"),
        "{out}"
    );
    assert!(!out.contains(" is at "), "{out}");
    assert!(
        stopped["stdout"].as_str().unwrap().contains(
            "It had set out to remove these from Host, as this computer doesn't have them, and \
             may have removed some:\n  garden/old.txt\n"
        ),
        "{stopped}"
    );
    let late = not_compared_in_time(&push(), Duration::from_secs(120));
    let said: Value = serde_json::from_slice(&late.body).unwrap();
    assert_eq!(late.status, 504);
    assert_eq!(
        said["error"],
        "The push was still comparing `Garden` on this computer with Host when your 120 \
         seconds ran out, so nothing was pushed. Allow more time with \"timeout_seconds\"."
    );
}
