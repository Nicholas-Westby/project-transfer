use super::*;

fn moves(files: [u64; 2], description: bool, sure: bool) -> Moves<'static> {
    Moves {
        dir: Direction::Push,
        peer: "Studio",
        files,
        description,
        sure,
        some: false,
        apart: false,
        cut: false,
    }
}

#[test]
fn the_button_counts_every_line_it_takes() {
    let label = |files, description, sure| moves(files, description, sure).label();
    assert_eq!(label([1, 0], false, true), "Push 1 change to Studio");
    assert_eq!(label([1, 0], true, true), "Push 2 changes to Studio");
    assert_eq!(label([0, 0], true, true), "Push description to Studio");
    assert_eq!(label([0, 2], false, true), "Delete 2 files on Studio");
    let both = "Push 1 change, delete 2 files on Studio";
    assert_eq!(label([0, 2], true, true), both);
    assert_eq!(label([3, 2], true, false), "Review 6 changes…");
    assert_eq!(label([0, 0], true, false), "Review the description…");
    assert_eq!(label([0, 0], false, true), "Nothing ticked");
    assert_eq!(label([0, 0], false, false), "Nothing ticked");
    let pull = Moves {
        dir: Direction::Pull,
        ..moves([1, 1], false, true)
    };
    let here = format!("Pull 1 change, delete 1 file on {}", this_computer());
    assert_eq!(pull.label(), here);
}
