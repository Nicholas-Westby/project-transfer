use super::*;

const HERE: Panel = Panel::Here(uuid::Uuid::from_u128(1));

#[test]
fn a_run_shows_its_output_by_itself_only_to_whoever_asked_for_it() {
    let mut outputs = Outputs::default();
    let mine = CommandRun::started(None);
    let theirs = CommandRun::started(Some("Laptop".into()));
    let programs = CommandRun {
        by_program: true,
        ..CommandRun::started(None)
    };
    assert!(outputs.shows(HERE, &mine));
    assert!(!outputs.shows(HERE, &theirs));
    assert!(!outputs.shows(HERE, &programs));
    // From then on it goes by what the user did, whoever runs it next.
    outputs.show(HERE, true);
    assert!(outputs.shows(HERE, &theirs) && outputs.shows(HERE, &programs));
    outputs.show(HERE, false);
    assert!(!outputs.shows(HERE, &theirs) && !outputs.shows(HERE, &mine));
    // An output that came up by itself stays for the next run too.
    let mut outputs = Outputs::default();
    outputs.came_to(HERE, false, 40.0, 24.0, 200.0);
    assert!(outputs.shows(HERE, &theirs) && outputs.shows(HERE, &programs));
}

#[test]
fn an_output_that_shows_stays_as_tall_as_it_was() {
    let mut outputs = Outputs::default();
    assert_eq!(outputs.least(HERE, false, 200.0), 0.0);
    // A run that takes replies: 100 points of lines over 60 of the rest.
    outputs.came_to(HERE, true, 100.0, 60.0, 200.0);
    assert_eq!(outputs.least(HERE, true, 200.0), 100.0);
    // It ended, and its field for replies went: the lines make up for it.
    outputs.came_to(HERE, false, 100.0, 24.0, 200.0);
    assert_eq!(outputs.least(HERE, false, 200.0), 136.0);
    // The next one begins with no lines.
    outputs.came_to(HERE, true, 100.0, 60.0, 200.0);
    assert_eq!(outputs.least(HERE, true, 200.0), 100.0);
    // More than a lower window gives it: that window's most.
    assert_eq!(outputs.least(HERE, true, 80.0), 80.0);
    outputs.came_to(HERE, true, 80.0, 60.0, 80.0);
    assert_eq!(outputs.least(HERE, true, 200.0), 80.0);
    // Put away and shown again, it is as tall as what it holds.
    outputs.show(HERE, false);
    assert_eq!(outputs.least(HERE, true, 200.0), 0.0);
}
