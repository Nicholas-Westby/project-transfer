use super::*;
use crate::core::OnNow;
use crate::ignore_rules::IgnoreSpec;
use crate::net::Place;
use uuid::Uuid;

pub(super) fn what(direction: Direction) -> What {
    What {
        command: Uuid::from_u128(1),
        project: Uuid::from_u128(2),
        peer: Uuid::from_u128(3),
        direction,
    }
}

pub(super) fn facts() -> Facts {
    Facts {
        project: "garden-planner".into(),
        peer: "Laptop".into(),
        places: Vec::new(),
        rules: IgnoreSpec::default(),
        stops: Default::default(),
    }
}

fn went(rel: &str, edit: Edit) -> Went {
    Went {
        folder: Uuid::from_u128(4),
        place: None,
        rel: rel.into(),
        edit,
        files: 1,
    }
}

#[test]
fn a_line_names_a_few_files_and_counts_the_rest() {
    assert_eq!(names(["a"]), "a");
    assert_eq!(names(["a", "b"]), "a and b");
    assert_eq!(names(["a", "b", "c", "d"]), "a, b, c and d");
    assert_eq!(names(["a", "b", "c", "d", "e"]), "a, b, c and 2 more");
    // A name can hold a character that turns the line around.
    assert_eq!(names(["a\u{202e}b"]), "a\\u{202e}b");
}

#[test]
fn a_pass_says_what_it_moved() {
    let (push, pull) = (what(Direction::Push), what(Direction::Pull));
    let all = [
        went("plan.md", Edit::Changed),
        went("notes/todo.md", Edit::Added),
        went("old.md", Edit::Removed),
    ];
    assert_eq!(
        moved(&push, &facts(), &all),
        "Pushed plan.md and notes/todo.md. Removed old.md on Laptop."
    );
    assert_eq!(moved(&pull, &facts(), &all[2..]), "Removed old.md here.");
    let mut folder = went("many/", Edit::Removed);
    folder.files = 8_000;
    assert_eq!(
        moved(&push, &facts(), &[folder]),
        "Removed many/ (8,000 files) on Laptop."
    );
}

#[test]
fn what_stays_says_why_and_what_to_do() {
    let push = what(Direction::Push);
    let one = ["todo.md".to_owned()];
    let two = ["a.md".to_owned(), "b.md".to_owned()];
    assert_eq!(
        clash(&one),
        "todo.md changed on both computers, so it stays as it is on each. Choose on the \
         project's page which copy to keep."
    );
    assert_eq!(
        left(&push, &facts(), &two),
        "a.md and b.md changed on Laptop, so they stay there as they are. Pull the project to \
         bring them over."
    );
    assert_eq!(
        left(&what(Direction::Pull), &facts(), &one),
        "todo.md changed on this computer, so it stays there as it is. Push the project to bring \
         it over."
    );
    assert_eq!(
        removed(&push, &facts(), &two),
        "a.md and b.md were removed on Laptop, so they don't go there again. Pull the project to \
         remove them here too."
    );
    assert_eq!(
        removed(&what(Direction::Pull), &facts(), &one),
        "todo.md was removed on this computer, so it doesn't come back. Push the project to \
         remove it on Laptop too."
    );
    let failure = Failure {
        folder: "garden".into(),
        rel: "report.docx".into(),
        why: "The file is in use".into(),
        place: Place::Peer,
        part_gone: false,
    };
    assert_eq!(
        stuck(&push, &facts(), &failure.rel, &failure),
        "Couldn't push report.docx: The file is in use. This happened on Laptop. It is tried \
         again."
    );
}

pub(super) fn ongoing(direction: Direction) -> Ongoing {
    let w = what(direction);
    Ongoing {
        id: Uuid::from_u128(9),
        command: None,
        project: w.project,
        peer: w.peer,
        direction,
        files: 14,
        passes: 6,
        last: None,
        now: OnNow::Waiting,
        left: 0,
        stuck: 0,
        slow: false,
    }
}

#[test]
fn a_row_counts_the_passes_or_says_what_is_in_the_way() {
    let (push, pull) = (ongoing(Direction::Push), ongoing(Direction::Pull));
    let at = |on: &Ongoing, now| {
        let HowOn { words, look } = Ongoing { now, ..on.clone() }.how();
        (words, look)
    };
    let said = |words: &str, look| (words.to_owned(), look);
    assert_eq!(at(&push, OnNow::Starting), said("Starting…", false));
    assert_eq!(at(&push, OnNow::Waiting), said("On · 6 pushes", false));
    let none = Ongoing {
        passes: 0,
        ..push.clone()
    };
    assert_eq!(at(&none, OnNow::Waiting), said("On", false));
    let many = Ongoing {
        passes: 1400,
        ..pull.clone()
    };
    assert_eq!(at(&many, OnNow::Waiting), said("On · 1,400 pulls", false));
    assert_eq!(
        at(
            &pull,
            OnNow::Moving {
                files: 3,
                percent: Some(61)
            }
        ),
        said("On · pulling 3 files…", false)
    );
    assert_eq!(
        at(&push, OnNow::Offline),
        said("On · computer can't be reached", true)
    );
    assert_eq!(
        at(&pull, OnNow::Trouble),
        said("On · last pull failed", true)
    );
    let left = Ongoing { left: 2, ..push };
    assert_eq!(
        at(&left, OnNow::Waiting),
        said("On · 2 files left alone", true)
    );
    // Nothing of that folder goes, which counts for more.
    assert_eq!(
        at(&left, OnNow::Away),
        said("On · a folder is left out", true)
    );
    let stuck = Ongoing { stuck: 1, ..left };
    assert_eq!(
        at(&stuck, OnNow::Waiting),
        said("On · 1 file to try again", true)
    );
    // Its colour never warns of what the words don't say.
    assert_eq!(
        at(&stuck, OnNow::GivesWay),
        said("On · waits for a transfer", false)
    );
    assert_eq!(
        at(&stuck, OnNow::Queues),
        said("On · waits for its turn", false)
    );
}
