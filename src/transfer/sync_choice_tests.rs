use super::*;

fn choice(
    here: u64,
    there: u64,
    newest_here: Option<i64>,
    newest_there: Option<i64>,
) -> SyncChoice {
    SyncChoice::from_tally(Tally {
        here,
        there,
        newest_here,
        newest_there,
        ..Default::default()
    })
}

#[test]
fn more_newer_changes_win_and_a_tie_goes_to_the_newest_then_to_push() {
    assert_eq!(choice(7, 2, Some(1), Some(9)).direction, Direction::Push);
    assert_eq!(choice(1, 3, Some(9), Some(1)).direction, Direction::Pull);
    assert_eq!(choice(2, 2, Some(5), Some(8)).direction, Direction::Pull);
    assert_eq!(choice(2, 2, Some(8), Some(5)).direction, Direction::Push);
    assert_eq!(choice(2, 2, Some(5), Some(5)).direction, Direction::Push);
    assert_eq!(choice(0, 0, None, None).direction, Direction::Push);
}

#[test]
fn the_reason_names_the_counts_on_each_side() {
    let say = |c: SyncChoice| c.reason("Desk");
    assert_eq!(
        say(choice(7, 2, Some(1), Some(9))),
        "Sync chose to push: 7 files have newer changes here, 2 on Desk."
    );
    assert_eq!(
        say(choice(0, 1, None, Some(9))),
        "Sync chose to pull: 1 file has newer changes on Desk, none here."
    );
    assert_eq!(
        say(choice(2, 2, Some(5), Some(8))),
        "Sync chose to pull: 2 files have newer changes on each computer, and the newest change \
         is on Desk."
    );
    assert_eq!(
        say(choice(1, 1, Some(8), Some(5))),
        "Sync chose to push: 1 file has newer changes on each computer, and the newest change is \
         here."
    );
    assert_eq!(
        say(choice(2, 2, Some(5), Some(5))),
        "Sync chose to push: 2 files have newer changes on each computer, and on a tie it pushes."
    );
    assert_eq!(
        say(choice(0, 0, None, None)),
        "Sync chose to push: neither computer has files with newer changes."
    );
}

#[test]
fn the_reason_says_how_many_were_removals() {
    // A file new here, and one removed there since the last transfer.
    let c = SyncChoice::from_tally(Tally {
        here: 1,
        there: 1,
        newest_here: Some(1500),
        newest_there: None,
        removed_here: 0,
        removed_there: 1,
        unrecorded: 0,
    });
    assert_eq!(
        c.reason("Desk"),
        "Sync chose to push: 1 file has newer changes on each computer, and the newest change is \
         here. Removed since the last transfer: none here, 1 on Desk."
    );
}

#[test]
fn the_reason_says_when_a_removal_counts_as_new() {
    // A file only on Desk, which this computer may have removed.
    let c = SyncChoice::from_tally(Tally {
        there: 1,
        newest_there: Some(9),
        unrecorded: 1,
        ..Default::default()
    });
    assert_eq!(
        c.reason("Desk"),
        "Sync chose to pull: 1 file has newer changes on Desk, none here. There's no record yet \
         of what both computers held after the last transfer, so files removed since then count \
         as new. To pass removals on, push or pull instead."
    );
}

#[test]
fn a_sync_that_turned_around_says_so() {
    assert_eq!(
        choice(0, 1, None, Some(9)).turned_around(),
        "Sync now pulls instead of pushing: the new ignore list changed which side has more \
         files with newer changes. Check the lists again before you confirm."
    );
    assert!(
        choice(1, 0, Some(9), None)
            .turned_around()
            .starts_with("Sync now pushes instead of pulling: ")
    );
}
