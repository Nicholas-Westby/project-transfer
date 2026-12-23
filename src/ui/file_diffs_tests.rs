use super::*;

fn same(l: usize, r: usize) -> Row {
    Row {
        left: Some(l),
        right: Some(r),
        differs: false,
    }
}

fn changed(l: usize, r: usize) -> Row {
    Row {
        differs: true,
        ..same(l, r)
    }
}

fn only_there(r: usize) -> Row {
    Row {
        left: None,
        right: Some(r),
        differs: true,
    }
}

#[test]
fn neighbouring_rows_that_differ_are_one_difference() {
    let rows = [
        same(0, 0),
        changed(1, 1),
        changed(2, 2),
        same(3, 3),
        changed(4, 4),
    ];
    assert_eq!(runs(&rows), [1..3, 4..5]);
}

#[test]
fn one_difference_is_said_in_the_singular() {
    let rows = [same(0, 0), changed(1, 1)];
    assert_eq!(
        sentence(&rows, &runs(&rows), "Laptop", false),
        "1 difference: line 2."
    );
}

#[test]
fn lines_only_the_other_copy_has_are_placed_by_its_lines() {
    let rows = [same(0, 0), only_there(1), only_there(2)];
    assert_eq!(
        sentence(&rows, &runs(&rows), "Laptop", false),
        "1 difference: lines 2 to 3 on Laptop."
    );
}

#[test]
fn past_five_differences_the_rest_are_counted() {
    let rows: Vec<Row> = (0..14)
        .map(|i| {
            if i % 2 == 1 {
                changed(i, i)
            } else {
                same(i, i)
            }
        })
        .collect();
    assert_eq!(
        sentence(&rows, &runs(&rows), "Laptop", false),
        "7 differences: line 2, line 4, line 6, line 8, line 10 and 2 more."
    );
}
