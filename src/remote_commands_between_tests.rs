use super::*;

/// The one computer's pull is the other's sending, and each reads its own
/// end as "this computer".
#[test]
fn both_computers_read_the_same_two_ends() {
    let said = |kind, kept_here, other| Between::of(kind, kept_here).unwrap().said(other);
    // Desktop keeps each for Laptop.
    let to_laptop = "From this computer to Laptop";
    assert_eq!(said(PULL_FILES, true, "Laptop"), to_laptop);
    let from_desktop = "From Desktop to this computer";
    assert_eq!(said(PULL_FILES, false, "Desktop"), from_desktop);
    let from_laptop = "From Laptop to this computer";
    assert_eq!(said(PUSH_FILES, true, "Laptop"), from_laptop);
    let to_desktop = "From this computer to Desktop";
    assert_eq!(said(PUSH_FILES, false, "Desktop"), to_desktop);
    for kind in [COMPARE_PROJECT, TRANSFER_STATUS] {
        for kept_here in [true, false] {
            let both = "Between the copies on this computer and Laptop";
            assert_eq!(said(kind, kept_here, "Laptop"), both);
        }
    }
}

#[test]
fn a_command_that_goes_between_no_computers_says_none() {
    for kind in ["backup", "restore", "mirror_files", ""] {
        assert_eq!(Between::of(kind, true), None, "{kind}");
        assert_eq!(Between::of(kind, false), None, "{kind}");
    }
}

#[test]
fn where_it_is_kept_every_ticked_computer_is_named_and_starts_it() {
    let said = |between: Between, names: &[&str], gated| {
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        between.for_ticked(&names, gated)
    };
    use Between::*;
    for (between, names, gated, words) in [
        (
            FromHere,
            &["Laptop"][..],
            false,
            "From this computer to Laptop, when that computer asks",
        ),
        (
            ToHere,
            &["Laptop"],
            true,
            "From Laptop to this computer, when that computer asks and you approve",
        ),
        (
            FromHere,
            &["Laptop", "Sandbox"],
            false,
            "From this computer to Laptop or Sandbox, when one of them asks",
        ),
        (
            Copies,
            &["Laptop", "Sandbox", "Studio"],
            true,
            "Between the copies on this computer and Laptop, Sandbox or Studio, when one of \
             them asks and you approve",
        ),
        (
            ToHere,
            &[],
            true,
            "From another computer to this computer, once you tick one in Edit",
        ),
    ] {
        assert_eq!(said(between, names, gated), words);
    }
}
