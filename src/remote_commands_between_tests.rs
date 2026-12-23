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

/// By a permission for every project, which only the two commands that
/// copy files have.
#[test]
fn who_may_transfer_anyway_is_said_by_the_way_the_files_go() {
    let may = |push, pull| Permissions {
        may_push_to_me: push,
        may_pull_from_me: pull,
    };
    for (kind, push, pull) in [
        (PULL_FILES, false, true),
        (PUSH_FILES, true, false),
        (COMPARE_PROJECT, false, false),
        (TRANSFER_STATUS, false, false),
    ] {
        assert_eq!(may_anyway(may(true, false), kind), push, "{kind}");
        assert_eq!(may_anyway(may(false, true), kind), pull, "{kind}");
        assert!(!may_anyway(may(false, false), kind), "{kind}");
    }
    let two = ["Laptop", "Studio"].map(String::from);
    assert_eq!(
        anyway(&two, PULL_FILES),
        "Laptop and Studio can pull from this computer anyway, without your approval"
    );
    assert_eq!(
        anyway(&two[..1], PUSH_FILES),
        "Laptop can push to this computer anyway, without your approval"
    );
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
    let all = |names: &[&str]| -> Vec<String> { names.iter().map(|n| n.to_string()).collect() };
    use Between::*;
    for (between, names, waits, words) in [
        (
            FromHere,
            &["Laptop"][..],
            &[][..],
            "From this computer to Laptop, when that computer asks",
        ),
        (
            ToHere,
            &["Laptop"],
            &["Laptop"],
            "From Laptop to this computer, when that computer asks and you approve",
        ),
        (
            FromHere,
            &["Laptop", "Sandbox"],
            &[],
            "From this computer to Laptop or Sandbox, when one of them asks",
        ),
        (
            Copies,
            &["Laptop", "Sandbox", "Studio"],
            &["Laptop", "Sandbox", "Studio"],
            "Between the copies on this computer and Laptop, Sandbox or Studio, when one of \
             them asks and you approve",
        ),
        // The others may do the same without the command.
        (
            FromHere,
            &["Laptop", "Sandbox", "Studio"],
            &["Laptop", "Studio"],
            "From this computer to Laptop, Sandbox or Studio, when one of them asks and, for \
             Laptop or Studio, you approve",
        ),
        (
            ToHere,
            &[],
            &[],
            "From another computer to this computer, once you tick one in Edit",
        ),
    ] {
        assert_eq!(between.for_ticked(&all(names), &all(waits)), words);
    }
}
