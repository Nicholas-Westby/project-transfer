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
    // As typed, and as a folder's name comes from a Mac.
    assert!(same("\u{c9}t\u{e9}", "e\u{301}te\u{301}"));
    assert!(!same("\u{c9}t\u{e9}", "ete"));
    // Two names all the same.
    assert!(!same("Stra\u{df}e", "Strasse"));
    let long = "B".repeat(150);
    assert!(same(&long, &name(&long)));
    // What shows nothing matches nothing, not even itself.
    assert!(!same("\u{200B}", "\u{200B}"));
    assert!(!same("", ""));
}

#[test]
fn a_listed_path_is_one_line_that_hides_nothing() {
    // A path reads as it is: its quotes, its spaces, an emoji's joiner.
    for path in ["src/it's \"here\".txt", "docs/Äpfel ❤️/👨‍👩‍👧.md", "a b/c"] {
        assert_eq!(line(path), path);
    }
    // A name on a disk can hold what ends a line or turns text around.
    assert_eq!(
        line("docs/a\nOnly on this computer (9)"),
        "docs/a\\u{a}Only on this computer (9)"
    );
    assert_eq!(line("gpj\u{202e}.exe"), "gpj\\u{202e}.exe");
    assert_eq!(line("a\u{200b}b\tc\u{2028}"), "a\\u{200b}b\\u{9}c\\u{2028}");
    // A backslash stays one, as the name has it on the disk.
    assert_eq!(line("notes\\2024.txt"), "notes\\2024.txt");
}

/// The app says "this computer" beside a computer's name, where one so
/// named would read as the wrong one of the two.
#[test]
fn a_computer_named_in_the_apps_own_words_for_one_is_told_by_its_id() {
    let desk = id("7d8b6c1e");
    for taken in [
        "This computer",
        "this  COMPUTER ",
        "Th\u{456}s computer",
        "This\u{200b} computer",
        "No computer",
        "the other computer",
        // Marks around the words leave them the same words.
        "This computer.",
        "(this computer)",
        "This-computer",
        "No computer!",
        "\u{ab}The other computer\u{bb}:",
        // The label of a computer without a name, with another one's id.
        "Unnamed computer 0a1b2c3d",
        "unnamed-computer (0a1b2c3d)",
        "Unnamed computer",
        // Beside "A program replaced this note".
        "A program",
        "a Program on this computer",
    ] {
        assert_eq!(
            computer(taken, desk),
            "Unnamed computer 7d8b6c1e",
            "{taken}"
        );
        assert!(own_words(taken), "{taken}");
        assert!(refused(taken).is_some(), "{taken}");
    }
    assert_eq!(computer("This computer 2", desk), "This computer 2");
    assert_eq!(computer("This computer #2.", desk), "This computer #2.");
    assert!(!own_words("Computer"));
    assert!(!own_words("This computer's"));
    assert!(!own_words("Unnamed computers of the lab"));
    assert!(!own_words("A programmer's laptop"));
    assert_eq!(refused("Studio Amber Otter"), None);
    assert_eq!(
        refused("This computer.").unwrap(),
        "\"This computer.\" reads as the app's own words, so other computers could not tell \
         this one by it. Enter another name."
    );
    // Only a computer stands where those words do.
    assert_eq!(project("This computer", desk), "This computer");
}

#[test]
fn a_computers_name_is_no_longer_than_others_keep_of_it() {
    assert_eq!(refused(&"n".repeat(MAX_NAME_CHARS)), None);
    let long = refused(&"n".repeat(MAX_NAME_CHARS + 1)).unwrap();
    assert!(long.contains("over 100 characters"), "{long}");
}

/// Each of the first is one name on a Mac's disk, and none of the others.
#[test]
fn what_a_macs_disk_takes_for_one_name_folds_alike() {
    for (a, b) in [
        ("README.md", "readme.md"),
        ("Caf\u{e9}", "CAFE\u{301}"),
        ("Stra\u{df}e", "STRASSE"),
        (
            "\u{3bf}\u{3b4}\u{3bf}\u{3c2}",
            "\u{39f}\u{394}\u{39f}\u{3a3}",
        ),
        ("\u{fb01}le", "File"),
        ("\u{b5}m", "\u{3bc}m"),
    ] {
        assert_eq!(fold(a), fold(b), "{a} and {b}");
    }
    for (a, b) in [("caf\u{e9}", "cafe"), ("\u{131}", "i"), ("a b", "ab")] {
        assert_ne!(fold(a), fold(b), "{a} and {b}");
    }
}
