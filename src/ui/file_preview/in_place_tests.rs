use super::*;

#[test]
fn only_a_long_text_starts_with_a_part_of_it() {
    let lines = |n: usize| "a line of a log\n".repeat(n - 1) + "a line of a log";
    assert_eq!(first_of(""), None);
    assert_eq!(first_of(&lines(250)), None);
    for n in [251, 2_000] {
        assert_eq!(first_of(&lines(n)), Some(&*lines(200)), "{n}");
    }
    // Long ones go on in many rows, however few they are.
    assert_eq!(first_of(&"x".repeat(20_000)), None);
    assert_eq!(first_of(&"x".repeat(20_001)).unwrap().len(), 16_000);
    // It ends with a whole character.
    let wide = "é".repeat(12_000) + "x";
    let first = first_of(&format!("x{wide}")).unwrap().to_string();
    assert_eq!(first.len(), 15_999);
}
