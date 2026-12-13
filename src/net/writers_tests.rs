use super::*;

fn id(n: u128) -> uuid::Uuid {
    uuid::Uuid::from_u128(n)
}

fn writer(way: Way, computer: &str) -> Writer {
    Writer {
        way,
        peer: id(computer.len() as u128),
        computer: computer.into(),
        project: "Garden".into(),
    }
}

#[test]
fn one_transfer_writes_into_a_project_at_a_time() {
    let writers = Writers::default();
    let (garden, notes) = (id(1), id(2));
    let held = writers
        .claim(garden, writer(Way::PushedHere, "Desk"))
        .unwrap();
    let Err(other) = writers.claim(garden, writer(Way::PulledHere, "Laptop")) else {
        panic!("two transfers write into one project");
    };
    assert_eq!(other, writer(Way::PushedHere, "Desk"));
    // Another project is free all the while.
    let notes_held = writers
        .claim(notes, writer(Way::PulledHere, "Laptop"))
        .unwrap();
    assert_eq!(writers.of(garden), Some(writer(Way::PushedHere, "Desk")));
    drop(held);
    assert_eq!(writers.of(garden), None);
    let again = writers.claim(garden, writer(Way::PulledHere, "Laptop"));
    assert!(again.is_ok());
    drop(notes_held);
    assert_eq!(writers.of(notes), None);
}

/// A computer pushes one project at a time, so a push it begins is all it
/// still sends: one it stopped, whose connection this computer hasn't yet
/// seen close, or one cut off when it restarted, is over.
#[test]
fn a_new_push_from_the_same_computer_takes_over_its_old_one() {
    let writers = Writers::default();
    let garden = id(1);
    let old = writers
        .claim_push(garden, id(7), "Desk", "Garden", "Sandbox")
        .unwrap();
    let new = writers
        .claim_push(garden, id(7), "Desk", "Garden", "Sandbox")
        .unwrap();
    assert!(!old.held(), "the old push writes nothing more");
    assert!(new.held());
    // The old one ending lets go of nothing it no longer holds.
    drop(old);
    assert!(new.held());
    let why = writers.claim_push(garden, id(8), "Laptop", "Garden", "Sandbox");
    assert!(why.is_err(), "another computer still waits its turn");
    let why = writers.claim_pull(garden, id(7), "Desk", Some("Garden"));
    assert!(why.is_err(), "and so does a pull here");
    drop(new);
    assert_eq!(writers.of(garden), None);
}

#[test]
fn each_side_hears_which_transfer_holds_the_project() {
    let push = writer(Way::PushedHere, "Desk");
    let pull = writer(Way::PulledHere, "Desk");
    assert_eq!(
        push.to_pusher("Sandbox", "Garden"),
        "Desk is pushing `Garden` to Sandbox right now, so nothing was pushed. Push again \
         once that is done."
    );
    assert_eq!(
        pull.to_pusher("Sandbox", "Garden"),
        "Sandbox is pulling `Garden` from Desk right now, so nothing was pushed. Push again \
         once that is done."
    );
    assert_eq!(
        push.to_puller("Garden"),
        "Desk is pushing `Garden` to this computer right now, so nothing was pulled. Pull \
         again once that is done."
    );
}

#[test]
fn a_pull_of_a_project_new_here_is_told_by_the_name_pushed() {
    let writers = Writers::default();
    let garden = id(1);
    let held = writers
        .claim_push(garden, id(7), "Desk", "Garden", "Sandbox")
        .unwrap();
    let why = writers
        .claim_pull(garden, id(7), "Desk", None)
        .err()
        .unwrap()
        .0;
    assert!(
        why.starts_with("Desk is pushing `Garden` to this computer"),
        "{why}"
    );
    let why = writers
        .claim_pull(garden, id(7), "Desk", Some("Beds"))
        .err()
        .unwrap()
        .0;
    assert!(
        why.starts_with("Desk is pushing `Beds` to this computer"),
        "{why}"
    );
    drop(held);

    let held = writers.claim_pull(garden, id(9), "Laptop", None).unwrap();
    let why = writers
        .claim_push(garden, id(7), "Desk", "Garden", "Sandbox")
        .err()
        .unwrap();
    assert!(
        why.starts_with("Sandbox is pulling `Garden` from Laptop"),
        "{why}"
    );
    drop(held);
}

#[test]
fn distinct_projects_sharing_a_destination_cannot_write_together() {
    let writers = Writers::default();
    let first = writers
        .claim(id(1), writer(Way::PushedHere, "Desk"))
        .unwrap();
    let next = writers
        .claim(id(2), writer(Way::PulledHere, "Laptop"))
        .unwrap();
    let shared = Path::new("shared");
    first.reserve(shared).unwrap();
    next.reserve(Path::new("other")).unwrap();
    assert!(next.reserve(shared).is_err());
    drop(first);
    next.reserve(shared).unwrap();
}
