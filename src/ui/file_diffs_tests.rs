use super::super::file_layout::tests::{lines, shown};
use super::*;
use crate::viewer::differences::differences;

fn all(rows: &[Row]) -> Vec<Difference> {
    differences(rows, &vec![Box::default(); rows.len()])
}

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
fn one_difference_is_said_in_the_singular() {
    let rows = [same(0, 0), changed(1, 1)];
    assert_eq!(
        sentence(&rows, &all(&rows), "on Laptop", false),
        "1 difference: line 2."
    );
}

#[test]
fn lines_only_the_other_copy_has_are_placed_by_its_lines() {
    let rows = [same(0, 0), only_there(1), only_there(2)];
    assert_eq!(
        sentence(&rows, &all(&rows), "on Laptop", false),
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
        sentence(&rows, &all(&rows), "on Laptop", false),
        "7 differences: line 2, line 4, line 6, line 8, line 10 and 2 more."
    );
}

/// A line of sentences, each of which has `word` in it.
fn prose(words: &[&str]) -> String {
    let of = |word: &&str| {
        format!(
            "Water the beds {word}, {}. ",
            "and the paths too ".repeat(8)
        )
    };
    words.iter().map(of).collect()
}

#[test]
fn the_places_of_one_long_line_are_said_at_once() {
    let two = shown(
        &format!("a\n{}\nz", prose(&["daily", "weekly", "monthly"])),
        &format!("b\n{}\nz", prose(&["hourly", "weekly", "yearly"])),
    );
    let said =
        |two: &crate::viewer::Shown| sentence(&two.rows, &two.differences, "on Laptop", false);
    assert_eq!(said(&two), "3 differences: line 1 and line 2 (2 places).");
    let many = shown(
        &format!("{}\nz", prose(&["daily"; 7])),
        &format!("{}\ny", prose(&["hourly"; 7])),
    );
    assert_eq!(said(&many), "8 differences: line 1 (7 places) and line 2.");
}

#[test]
fn a_difference_past_the_end_of_a_row_is_said_to_be_there() {
    let line = "word ".repeat(LONGEST / 5);
    let two = shown(&format!("{line}end"), &format!("{line}END"));
    let said = "1 difference: line 1.";
    assert_eq!(summary(&two, "on Laptop", true), said);
    assert_eq!(
        summary(&two, "on Laptop", false),
        format!(
            "{said} Lines are cut here after 2,000 characters. Tick Wrap lines to see what \
             differs further on."
        )
    );
    let near = shown("old", "new");
    assert_eq!(summary(&near, "on Laptop", false), said);
}

#[test]
fn a_difference_is_told_by_what_each_copy_has_there() {
    let two = shown(
        &format!("a\n{}\nz\ny\nseeds and twine", prose(&["daily", "daily"])),
        &format!("b\n{}\nz\nseeds twine\nx\nw", prose(&["hourly", "yearly"])),
    );
    let whose = ["here", "on Laptop"];
    let of = |two: &crate::viewer::Shown| -> Vec<String> {
        let each = two.differences.iter();
        each.map(|d| told(&lines(two), d, whose)).collect()
    };
    assert_eq!(
        of(&two),
        [
            "Line 1.",
            "Line 2: “daily” here, “hourly” on Laptop.",
            "Line 2: “daily” here, “yearly” on Laptop.",
            "Lines 4 to 5.",
        ]
    );
    assert_eq!(
        of(&shown("seeds and twine\nz", "seeds twine\nz\ny")),
        [
            "Line 1: “and” here, nothing on Laptop.",
            "Line 3 on Laptop."
        ]
    );
}
