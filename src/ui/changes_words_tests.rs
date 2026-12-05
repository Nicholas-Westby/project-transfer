use super::*;

const PEER: &str = "Desk";

/// What a computer that allows both pushes and pulls lets this one do.
const BOTH: Permissions = Permissions {
    may_push_to_me: true,
    may_pull_from_me: true,
};

fn newer(here: u64, there: u64, description: Option<Side>) -> Found {
    Found::Newer(Newer {
        here,
        there,
        description,
    })
}

#[test]
fn a_mark_counts_the_files_on_each_side_pull_first() {
    let mark = |here, there, description| {
        arrows(&Newer {
            here,
            there,
            description,
        })
    };
    assert_eq!(mark(0, 4, None), "↓4");
    assert_eq!(mark(2, 0, None), "↑2");
    assert_eq!(mark(1, 4, None), "↓4 ↑1");
    // Only the description: the way, with no count.
    assert_eq!(mark(0, 0, Some(Side::There)), "↓");
    assert_eq!(mark(3, 0, Some(Side::Here)), "↑3");
}

#[test]
fn what_a_check_found_reads_as_a_sentence() {
    let me = this_computer();
    let said = |found: Found| summary(&found, PEER);
    assert_eq!(said(Found::Same), "Up to date with Desk.");
    assert_eq!(said(newer(0, 4, None)), "4 files changed on Desk.");
    assert_eq!(said(newer(1, 0, None)), format!("1 file changed on {me}."));
    assert_eq!(
        said(newer(2, 3, None)),
        format!("2 files changed on {me} and 3 files on Desk.")
    );
    assert_eq!(
        said(newer(0, 0, Some(Side::There))),
        "The description changed on Desk."
    );
    assert_eq!(
        said(newer(0, 2, Some(Side::There))),
        "2 files and the description changed on Desk."
    );
    assert_eq!(
        said(Found::NotThere { files: 3 }),
        "Desk doesn't have this project yet."
    );
}

#[test]
fn advice_names_the_ways_the_other_computer_allows() {
    let advised = |found: Found, may: Permissions| advice(&found, PEER, may);
    assert_eq!(
        advised(newer(0, 4, None), BOTH).as_deref(),
        Some("Pull to bring the changes here.")
    );
    assert_eq!(
        advised(newer(2, 0, Some(Side::Here)), BOTH).as_deref(),
        Some("Push to send the changes to Desk.")
    );
    assert_eq!(
        advised(newer(2, 4, None), BOTH).as_deref(),
        Some("Pull, then push, to bring both up to date.")
    );
    assert_eq!(
        advised(newer(0, 0, Some(Side::There)), BOTH).as_deref(),
        Some("Pull to bring the changes here.")
    );
    assert_eq!(
        advised(Found::NotThere { files: 3 }, BOTH).as_deref(),
        Some("Push to send it there.")
    );
    assert_eq!(advised(Found::Same, BOTH), None);
    // Only what the other computer allows.
    let pull_only = Permissions {
        may_push_to_me: false,
        ..BOTH
    };
    assert_eq!(
        advised(newer(2, 4, None), pull_only).as_deref(),
        Some("Pull to bring the changes here.")
    );
    assert_eq!(advised(newer(2, 0, None), pull_only), None);
    assert_eq!(advised(Found::NotThere { files: 3 }, pull_only), None);
}
