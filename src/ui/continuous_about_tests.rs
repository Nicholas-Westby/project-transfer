use super::super::continuous_words::tests::{id, on, state};
use super::*;

#[test]
fn a_command_goes_by_its_computer() {
    let s = state();
    let set = |direction, with| Continuous {
        direction,
        with,
        stops: Stops::default(),
    };
    let push = set(Direction::Push, Some(id(3)));
    let pull = set(Direction::Pull, Some(id(3)));
    assert_eq!(named(&s, push), "Continuous push to Laptop");
    assert_eq!(named(&s, pull), "Continuous pull from Laptop");
    assert_eq!(ends(&s, push).unwrap(), "From this computer to Laptop");
    assert_eq!(ends(&s, pull).unwrap(), "From Laptop to this computer");
    // Its computer is no longer paired, or none was chosen.
    for with in [Some(id(4)), None] {
        let nobody = set(Direction::Push, with);
        assert_eq!(ends(&s, nobody), None);
        assert_eq!(named(&s, nobody), "Continuous push");
    }
    assert_eq!(command(&s, &on(Direction::Pull)), named(&s, pull));
}

#[test]
fn deleting_the_command_of_one_that_is_on_says_that_it_stops() {
    let mut s = state();
    assert!(!deletion(&s, id(30)).contains("stops"));
    s.continuous.push(on(Direction::Push));
    assert!(deletion(&s, id(30)).starts_with("It is on just now, and stops."));
}
