use super::{LAPTOP, SANDBOX, id, project};
use crate::model::{Command, Direction};
use crate::remote_commands::*;

fn with(direction: Direction, computer: u128) -> Command {
    let c = Continuous {
        direction,
        with: Some(id(computer)),
        stops: Stops::default(),
    };
    c.command(20)
}

#[test]
fn it_goes_to_no_other_computer_and_none_can_run_it() {
    let push = with(Direction::Push, LAPTOP);
    assert_eq!(push.label, "Continuous push");
    assert_eq!(builtin(&push), Some(CONTINUOUS_PUSH));
    assert!(kept_here(&push) && only_here(&push));
    assert!(as_sent(&push).deleted && as_sent(&push).remote.is_none());
    assert!(as_sent(&push).label.is_empty());
    let mut all = vec![project(100, "garden", vec![push])];
    for computer in [LAPTOP, SANDBOX] {
        assert!(offered(&all, id(computer)).is_empty());
        assert!(!may_pull(&all, id(100), id(computer)));
        assert!(!may_push(&all, id(100), id(computer)));
    }
    // Ticked in a file by hand, it is still nobody else's.
    let forged = all[0].commands[0].remote.as_mut().unwrap();
    forged.computers.push(id(LAPTOP));
    assert!(offered(&all, id(LAPTOP)).is_empty());
    assert!(!allowed(&all, &all[0], &all[0].commands[0], id(LAPTOP)));
}

#[test]
fn ticking_computers_leaves_it_as_it_is() {
    let mut pull = with(Direction::Pull, LAPTOP);
    let was = pull.clone();
    allow(&mut pull, &[id(SANDBOX)], 30);
    assert_eq!(pull, was);
}

#[test]
fn unpairing_its_computer_leaves_it_to_choose_another() {
    let mut all = vec![project(
        100,
        "garden",
        vec![
            with(Direction::Push, LAPTOP),
            with(Direction::Pull, SANDBOX),
        ],
    )];
    assert!(forget(&mut all, id(LAPTOP)));
    let now: Vec<_> = all[0].commands.iter().filter_map(Continuous::of).collect();
    assert_eq!((now[0].direction, now[0].with), (Direction::Push, None));
    assert_eq!(now[1].with, Some(id(SANDBOX)));
    assert!(!forget(&mut all, id(LAPTOP)), "nothing left to change");
}

#[test]
fn an_hour_without_a_change_ends_it_unless_its_user_chose_otherwise() {
    let mut c = with(Direction::Push, LAPTOP);
    let json = serde_json::to_value(&c).unwrap();
    assert!(json["remote"].get("stops_after").is_none());
    assert_eq!(Continuous::of(&c).unwrap().stops, Stops::IdleHour);
    for stops in Stops::ALL {
        let set = Continuous {
            stops,
            ..Continuous::of(&c).unwrap()
        };
        set.set(&mut c);
        let text = serde_json::to_string(&c).unwrap();
        let read: Command = serde_json::from_str(&text).unwrap();
        assert_eq!(Continuous::of(&read), Some(set));
    }
    let times = Stops::ALL.map(|s| s.time().unwrap_or_default());
    assert_eq!(times, ["15 minutes", "1 hour", "4 hours", ""]);
    assert_eq!(Stops::Idle(1).time().as_deref(), Some("1 minute"));
}

#[test]
fn it_says_which_way_files_go() {
    let of = |kind| Between::of(kind, true).unwrap().said("Laptop");
    assert_eq!(of(CONTINUOUS_PUSH), "From this computer to Laptop");
    assert_eq!(of(CONTINUOUS_PULL), "From Laptop to this computer");
    // No computer offers one, so none is worded from the other side.
    assert_eq!(Between::of(CONTINUOUS_PUSH, false), None);
}
