//! The input reference is tested against the types. A value it
//! says fits has to fit, and one it says doesn't must not.

use super::{BUILTINS, InputType};

/// The words between backticks in one cell of the table.
fn examples(cell: &str) -> Vec<&str> {
    cell.split('`').skip(1).step_by(2).collect()
}

#[test]
fn the_reference_lists_every_type_with_examples_that_do_what_it_says() {
    let reference = include_str!("../../docs/inputs.md");
    let rows: Vec<Vec<&str>> = reference
        .lines()
        .skip_while(|l| !l.starts_with("| Type | Takes |"))
        .skip(2)
        .take_while(|l| l.starts_with('|'))
        .map(|l| l.trim_matches('|').split('|').map(str::trim).collect())
        .collect();
    let named: Vec<&str> = rows.iter().map(|r| r[0]).collect();
    let own: Vec<&str> = BUILTINS.iter().map(|b| b.name).collect();
    assert_eq!(named, own, "one row for each type, in the menu's order");
    for (row, b) in rows.iter().zip(BUILTINS) {
        assert_eq!(row.len(), 4, "{row:?}");
        let kind = InputType::builtin(b.id);
        let fits = examples(row[2]);
        assert!(!fits.is_empty(), "{} shows nothing that fits", b.name);
        for value in fits {
            assert_eq!(kind.check(value, None), Ok(()), "{}: {value}", b.name);
        }
        for value in examples(row[3]) {
            assert!(kind.check(value, None).is_err(), "{}: {value}", b.name);
        }
        if row[3].contains("an empty value") {
            assert!(kind.check("", None).is_err(), "{}", b.name);
        }
    }
}
