use super::*;
use crate::transfer::changed::{Edits, Paths};

fn named(push: bool, pull: bool) -> Named<'static> {
    Named {
        computer: uuid::Uuid::from_u128(7),
        computer_name: "Desk",
        project: uuid::Uuid::from_u128(2),
        project_name: "garden",
        push,
        pull,
    }
}

fn list(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|p| p.to_string()).collect()
}

fn on_both_sides() -> Compared {
    Compared {
        here: true,
        there: true,
        paths: Paths {
            here: Edits {
                changed: list(&["app/notes.md"]),
                ..Default::default()
            },
            there: Edits {
                added: list(&["app/new.csv"]),
                changed: list(&["app/plan.md"]),
                removed: list(&["app/old.txt"]),
            },
            on_both: list(&["app/plan.md"]),
            ..Default::default()
        },
        description: Some(Side::There),
        unrecorded: 0,
        recorded: true,
    }
}

fn answer_of(n: &Named, found: &Compared) -> Value {
    answer(n, found, Duration::from_millis(840))
}

#[test]
fn copies_that_match_say_so() {
    let found = Compared {
        here: true,
        there: true,
        recorded: true,
        ..Default::default()
    };
    let a = answer_of(&named(true, true), &found);
    assert_eq!(a["same"], true);
    assert_eq!(
        a["stdout"],
        "`garden` on this computer matches the copy on Desk.\n"
    );
    assert_eq!(a["changed_here"]["count"], 0);
    assert_eq!(a["duration_ms"], 840);
}

#[test]
fn what_each_side_changed_is_listed_with_what_each_transfer_would_do() {
    let a = answer_of(&named(true, true), &on_both_sides());
    assert_eq!(a["same"], false);
    assert_eq!((&a["here"], &a["there"]), (&json!(true), &json!(true)));
    assert_eq!((&a["push"], &a["pull"]), (&json!(true), &json!(true)));
    assert_eq!(
        a["changed_there"],
        json!({
            "count": 3,
            "added": ["app/new.csv"],
            "changed": ["app/plan.md"],
            "removed": ["app/old.txt"],
            "description": true,
        })
    );
    assert_eq!(a["changed_here"]["changed"], json!(["app/notes.md"]));
    assert_eq!(a["changed_here"]["description"], false);
    assert_eq!(a["changed_on_both"], json!(["app/plan.md"]));
    assert_eq!(
        (&a["recorded"], &a["truncated"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(
        a["stdout"],
        "Changed since the last transfer between them: 1 file on this computer, and 3 files \
         and the description on Desk.\n\
         On this computer:\n  app/notes.md: changed\n\
         On Desk:\n  app/new.csv: added\n  app/old.txt: removed\n  app/plan.md: changed\n\
         Changed on both computers, each listed above where its copy is later:\n  app/plan.md\n\
         A pull would bring the changes on Desk here and undo the 1 file changed on this \
         computer.\n\
         A push would send the changes on this computer and undo the 3 files changed on Desk.\n\
         To keep the changes on both computers, name the files that should go with `files` in \
         /v1/transfer, or transfer in Project Transfer's window, where each line can be looked \
         over and unticked first.\n"
    );
}

#[test]
fn a_way_the_other_computer_doesnt_allow_is_said_instead_of_what_it_would_do() {
    let a = answer_of(&named(false, true), &on_both_sides());
    let said = a["stdout"].as_str().unwrap();
    assert!(
        said.contains("\nDesk doesn't let this computer push to it.\n"),
        "{said}"
    );
    assert!(!said.contains("A push would"), "{said}");
    assert!(said.contains("A pull would"), "{said}");
}

#[test]
fn a_project_only_one_computer_has_says_what_a_transfer_would_bring() {
    let only_here = Compared {
        here: true,
        paths: Paths {
            here: Edits {
                added: list(&["app/a.txt", "app/b.txt"]),
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    let a = answer_of(&named(true, false), &only_here);
    assert_eq!(
        (&a["here"], &a["there"], &a["same"]),
        (&json!(true), &json!(false), &json!(false))
    );
    assert_eq!(
        a["stdout"],
        "Desk doesn't have `garden` yet. A push would send it 2 files.\n\
         On this computer:\n  app/a.txt: added\n  app/b.txt: added\n"
    );
    let only_there = Compared {
        there: true,
        paths: Paths {
            there: Edits {
                added: list(&["app/a.txt"]),
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    let a = answer_of(&named(false, true), &only_there);
    assert_eq!(
        a["stdout"],
        "This computer doesn't have `garden` yet. A pull would bring 1 file from Desk.\n\
         On Desk:\n  app/a.txt: added\n"
    );
}

#[test]
fn with_no_record_the_later_copy_counts_and_a_note_says_why() {
    let found = Compared {
        recorded: false,
        unrecorded: 1,
        description: None,
        ..on_both_sides()
    };
    let said = answer_of(&named(true, true), &found)["stdout"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        said.starts_with(
            "Differences, each counted where its copy is later: 1 file on this computer, and 3 \
             files on Desk.\n"
        ),
        "{said}"
    );
    assert!(
        said.ends_with(
            "Note: There's no record of what both computers held after a transfer between \
             them, so where two copies of a file differ, the later one counts as changed, and \
             a file one computer lacks counts as added on the other, though the first may have \
             removed it.\n"
        ),
        "{said}"
    );
}

#[test]
fn a_long_list_is_cut_and_says_so() {
    let many: Vec<String> = (0..LISTED + 5).map(|i| format!("app/{i:04}.txt")).collect();
    let found = Compared {
        paths: Paths {
            here: Edits {
                added: many,
                ..Default::default()
            },
            ..Default::default()
        },
        ..on_both_sides()
    };
    let a = answer_of(&named(true, true), &found);
    assert_eq!(a["truncated"], true);
    assert_eq!(a["changed_here"]["count"], LISTED + 5);
    assert_eq!(a["changed_here"]["added"].as_array().unwrap().len(), LISTED);
    assert!(a["stdout"].as_str().unwrap().contains("\n  and 5 more\n"));
}

/// A name on a disk may hold a line break, or a mark that turns the text
/// around. In words each path is one line that hides nothing, so none
/// reads as two entries; the lists have every name as it is.
#[test]
fn a_path_is_one_line_in_words_and_as_it_is_in_the_lists() {
    let odd = "app/a\n  app/secret.txt: removed";
    let found = Compared {
        paths: Paths {
            there: Edits {
                added: list(&[odd, "app/\u{202e}txt.exe", "app/back\\slash"]),
                ..Default::default()
            },
            on_both: list(&[odd]),
            ..Default::default()
        },
        ..on_both_sides()
    };
    let a = answer_of(&named(true, true), &found);
    let said = a["stdout"].as_str().unwrap();
    for line in [
        "\n  app/a\\u{a}  app/secret.txt: removed: added\n",
        "\n  app/\\u{202e}txt.exe: added\n",
        "\n  app/back\\slash: added\n",
        // Under "Changed on both computers".
        "\n  app/a\\u{a}  app/secret.txt: removed\n",
    ] {
        assert!(said.contains(line), "{line:?} in {said}");
    }
    assert!(!said.contains("\n  app/secret.txt: removed\n"), "{said}");
    let added = a["changed_there"]["added"].as_array().unwrap();
    assert!(added.contains(&json!(odd)), "{added:?}");
}
