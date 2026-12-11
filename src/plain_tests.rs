use super::*;

fn id(start: &str) -> Uuid {
    format!("{start}-2f4a-4b5c-9d6e-0f1a2b3c4d5e")
        .parse()
        .unwrap()
}

#[test]
fn a_name_that_shows_as_it_is_stays_so() {
    let desk = id("7d8b6c1e");
    assert_eq!(computer("Jane's MacBook Pro", desk), "Jane's MacBook Pro");
    assert_eq!(project("Garden Planner 🌱", desk), "Garden Planner 🌱");
    assert_eq!(folder("café", desk), "café");
}

/// What could make one name pass for another, or for the app's own words
/// around it, as `Studio` reads `oidutS` after a right-to-left override.
#[test]
fn what_shows_nothing_or_turns_text_around_is_left_out() {
    let desk = id("7d8b6c1e");
    assert_eq!(computer("Studio\u{202E}caM", desk), "StudiocaM");
    assert_eq!(computer("De\u{200B}sk\u{2060}\u{FEFF}", desk), "Desk");
    assert_eq!(computer("\u{2066}Desk\u{2069}", desk), "Desk");
    assert_eq!(computer("Desk\u{0}\u{7}\u{1B}[31m", desk), "Desk[31m");
    assert_eq!(computer("Desk\u{E0041}\u{3164}", desk), "Desk");
}

#[test]
fn a_name_stays_on_one_line_with_plain_spaces() {
    let desk = id("7d8b6c1e");
    assert_eq!(computer("Desk\nAccepted: all", desk), "Desk Accepted: all");
    assert_eq!(command("Build\u{2028}Mac\r\n", desk), "Build Mac");
    assert_eq!(
        project("Desk\u{A0}Mac\u{3000}Pro\tAir", desk),
        "Desk Mac Pro Air"
    );
}

#[test]
fn a_long_name_is_cut_to_what_a_name_holds() {
    let long = "A".repeat(5000);
    let kept = project(&long, id("7d8b6c1e"));
    assert_eq!(kept.chars().count(), MAX_NAME_CHARS);
}

#[test]
fn a_name_that_shows_nothing_says_what_it_names_and_keeps_its_id_apart() {
    let (one, two) = (id("7d8b6c1e"), id("0a1b2c3d"));
    assert_eq!(
        computer("\u{200B}\u{202E} \n", one),
        "Unnamed computer 7d8b6c1e"
    );
    assert_eq!(computer("", two), "Unnamed computer 0a1b2c3d");
    assert_eq!(project("", one), "Unnamed project 7d8b6c1e");
    assert_eq!(folder("\u{FEFF}", one), "Unnamed folder 7d8b6c1e");
    assert_eq!(command(" ", one), "Unnamed command 7d8b6c1e");
}

/// A name kept from before matches the same name made plain, so a project
/// made on each computer is still treated as one.
#[test]
fn names_read_the_same_whatever_was_left_out_of_either() {
    assert!(same("Garden\u{200B}", "garden"));
    assert!(same(" Garden ", "GARDEN\u{202E}"));
    assert!(!same("Garden", "Gardens"));
    let long = "B".repeat(150);
    assert!(same(&long, &name(&long)));
    // What shows nothing matches nothing, not even itself.
    assert!(!same("\u{200B}", "\u{200B}"));
    assert!(!same("", ""));
}
