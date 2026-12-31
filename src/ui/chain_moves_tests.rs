use super::*;
use crate::chain::{Group, Step};
use Way::{Down, Up};

/// Commands by a number each, and groups as lists.
fn chain(steps: Vec<Item>) -> Chain {
    Chain { steps }
}

fn step(n: u128) -> Item {
    Item::Step(Step {
        command: uuid::Uuid::from_u128(n).into(),
        when: When::Always,
        repeat: None,
    })
}

fn group(steps: Vec<Item>) -> Item {
    Item::Group(Group {
        steps,
        ..Default::default()
    })
}

/// "1 [2 3] 4"
fn said(steps: &[Item]) -> String {
    let each = steps.iter().map(|i| match i {
        Item::Step(s) => s.command.command().unwrap().id.as_u128().to_string(),
        Item::Group(g) => format!("[{}]", said(&g.steps)),
    });
    each.collect::<Vec<_>>().join(" ")
}

#[track_caller]
fn goes(from: &Chain, path: &[usize], way: Way, to: &str, at: &[usize]) {
    let mut c = from.clone();
    let moved = apply(&mut c, &Edit::Move(path.to_vec(), way));
    assert_eq!(said(&c.steps), to);
    assert_eq!(moved.as_deref(), Some(at));
}

#[test]
fn a_step_goes_through_the_list_as_it_reads() {
    let c = chain(vec![
        step(1),
        step(2),
        group(vec![step(3), step(4)]),
        step(5),
    ]);
    assert_eq!(said(&c.steps), "1 2 [3 4] 5");
    goes(&c, &[0], Down, "2 1 [3 4] 5", &[1]);
    goes(&c, &[1], Down, "1 [2 3 4] 5", &[1, 0]);
    goes(&c, &[2, 0], Up, "1 2 3 [4] 5", &[2]);
    goes(&c, &[2, 0], Down, "1 2 [4 3] 5", &[2, 1]);
    goes(&c, &[2, 1], Down, "1 2 [3] 4 5", &[3]);
    goes(&c, &[3], Up, "1 2 [3 4 5]", &[2, 2]);
}

#[test]
fn a_group_changes_places_and_leaves_the_one_it_is_in() {
    let inner = group(vec![step(2)]);
    let c = chain(vec![group(vec![step(1), inner]), group(vec![step(3)])]);
    assert_eq!(said(&c.steps), "[1 [2]] [3]");
    goes(&c, &[0], Down, "[3] [1 [2]]", &[1]);
    goes(&c, &[1], Up, "[3] [1 [2]]", &[0]);
    goes(&c, &[0, 1], Up, "[[2] 1] [3]", &[0, 0]);
    goes(&c, &[0, 1], Down, "[1] [2] [3]", &[1]);
}

#[test]
fn nothing_goes_past_either_end_of_the_chain() {
    let c = chain(vec![step(1), group(vec![step(2)])]);
    assert_eq!(target(&c, &[0], Up), None);
    assert_eq!(target(&c, &[1], Down), None);
    assert_eq!(target(&c, &[1, 0], Down), Some(vec![2]));
    assert_eq!(target(&c, &[7], Up), None);
}

#[test]
fn the_first_step_has_no_condition_and_gets_the_safe_one_when_it_moves() {
    let mut c = chain(vec![step(1), step(2), step(3)]);
    *c.steps[1].when_mut() = When::Failure;
    *c.steps[2].when_mut() = When::Always;
    apply(&mut c, &Edit::Move(vec![0], Down));
    let whens: Vec<When> = c.steps.iter().map(Item::when).collect();
    assert_eq!(whens, [When::Always, When::AllPassed, When::Always]);
    apply(&mut c, &Edit::Remove(vec![0]));
    assert_eq!(said(&c.steps), "1 3");
    assert_eq!(c.steps[0].when(), When::Always);
}

#[test]
fn what_is_next_to_a_removed_step_is_named() {
    let mut c = chain(vec![step(1), group(vec![step(2)]), step(3)]);
    let mut removed = |path: &[usize]| apply(&mut c, &Edit::Remove(path.to_vec()));
    assert_eq!(removed(&[0]), Some(vec![0]), "the group comes up");
    assert_eq!(removed(&[1]), Some(vec![0]), "nothing came after it");
    assert_eq!(removed(&[0, 0]), None, "the group is empty");
    assert_eq!(removed(&[0]), None);
    assert_eq!(c.steps, []);
}
