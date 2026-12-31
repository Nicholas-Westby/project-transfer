//! What is told of files that stay, over several passes.

use super::super::tests::{COMMAND, facts, pass, printed, push};
use super::*;
use crate::core::continuous::words::End;
use crate::core::tests::Fixture;
use uuid::Uuid;

/// A pass over `web`, where the other computer changed one file if `stays`.
fn of_web(stays: bool) -> Passed {
    let mut p = pass(&[], &[]);
    let web = Uuid::nil();
    p.listing.folders = vec![(web, "web".into())];
    p.covers = vec!["web".into()];
    if stays {
        p.left = vec![Listed {
            folder: web,
            rel: "plan.md".into(),
            edit: Edit::Changed,
        }];
    }
    p
}

/// Nobody looks at the files of a folder that is left out, so none of them
/// was in order meanwhile.
#[test]
fn a_file_that_stays_is_told_of_once_also_after_its_folder_was_away() {
    let f = Fixture::new();
    let mut r = push(&f);
    let left_and_told = || {
        let left = f.core.state().ongoing(COMMAND).unwrap().left;
        let said = printed(&f);
        let told = said.iter().filter(|l| l.starts_with("plan.md changed on"));
        (left, told.count())
    };
    r.passed(&facts(), &of_web(true));
    assert_eq!(left_and_told(), (1, 1));
    let mut away = of_web(false);
    away.covers.clear();
    away.left_out = vec![LeftOut {
        name: "web".into(),
        reason: "`web` has no files.".into(),
    }];
    r.passed(&facts(), &away);
    assert_eq!(left_and_told(), (0, 1));
    r.passed(&facts(), &of_web(true));
    assert_eq!(left_and_told(), (1, 1));
    // Once it was in order it is news again.
    r.passed(&facts(), &of_web(false));
    r.passed(&facts(), &of_web(true));
    assert_eq!(left_and_told(), (1, 2));
}

/// Each folder of a project can have a file of that name.
#[test]
fn a_file_that_cannot_go_is_named_with_its_folder_where_there_are_several() {
    let f = Fixture::new();
    let mut r = push(&f);
    let mut p = pass(&[], &[("plan.md", "It is in use.")]);
    let docs = (Uuid::from_u128(5), "docs".into());
    p.listing.folders = vec![(Uuid::nil(), "garden".into()), docs];
    r.passed(&facts(), &p);
    r.passed(&facts(), &p);
    r.ended(&facts(), &End::Stopped, None);
    let all = [
        "Couldn't push garden/plan.md: It is in use. This happened on this computer. It is \
         tried again.",
        "garden/plan.md couldn't be pushed. It goes the next time this runs.",
        "Stopped.",
    ];
    assert_eq!(printed(&f), all);
}
