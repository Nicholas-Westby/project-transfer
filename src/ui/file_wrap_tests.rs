use super::*;
use crate::viewer::within::{Words, stretches};
use std::time::{Duration, Instant};

/// The rows of two lines, `wide` characters to a row, each with what is on
/// it on either side. A row that differs has a `~`.
fn rows(a: &str, b: &str, wide: usize) -> Vec<String> {
    let by = Instant::now() + Duration::from_secs(5);
    let all = stretches(a, b, &mut Words::default(), by);
    let whole = [[0..a.len(), 0..b.len()]];
    let all = match a == b || !all.is_empty() {
        true => &all[..],
        false => &whole[..],
    };
    // The letters of some languages fill two places, and so does each of the
    // people who are one emoji.
    let mut sign = |s: &str| {
        let two = s.split('\u{200D}').filter(|c| *c >= "\u{2E80}").count();
        (2 * two).max(1) as f32
    };
    let mut pen = Pen {
        wide: wide as f32,
        plain: 1.0,
        sign: &mut sign,
    };
    let rows = steps([a, b], all, &mut pen);
    // Every letter of both is on a row, in order.
    for (i, line) in [a, b].into_iter().enumerate() {
        let on_rows: String = rows.iter().map(|r| &line[r.at[i].clone()]).collect();
        assert_eq!(on_rows, line);
    }
    let sign = |r: &Step| if r.differs { "~" } else { " " };
    rows.iter()
        .map(|r| {
            let [x, y] = r.at.clone();
            format!("{}{}|{}", sign(r), &a[x], &b[y])
        })
        .collect()
}

#[test]
fn a_line_goes_on_after_a_blank() {
    let line = "Water the beds every evening";
    assert_eq!(rows(line, line, 40), [format!(" {line}|{line}")]);
    assert_eq!(
        rows(line, line, 12),
        [
            " Water the |Water the ",
            " beds every |beds every ",
            " evening|evening"
        ]
    );
    // The blank may stand over the edge, but no word does.
    assert_eq!(
        rows("Water beds", "Water beds", 5),
        [" Water |Water ", " beds|beds"]
    );
    assert_eq!(rows("", "", 5), [" |"]);
}

#[test]
fn a_long_run_without_blanks_breaks_after_a_sign_or_where_it_has_to() {
    let line = r#"{"bed":4,"row":12}"#;
    assert_eq!(
        rows(line, line, 10),
        [r#" {"bed":4,|{"bed":4,"#, r#" "row":12}|"row":12}"#]
    );
    assert_eq!(
        rows("abcdefgh", "abcdefgh", 3),
        [" abc|abc", " def|def", " gh|gh"]
    );
    // A long word starts where there is much room for it.
    assert_eq!(
        rows("a bcdefgh", "a bcdefgh", 5),
        [" a bcd|a bcd", " efgh|efgh"]
    );
}

/// More words early in one of them would have the rest out of step.
#[test]
fn both_lines_break_at_the_same_place_of_what_they_share() {
    assert_eq!(
        rows(
            "Water the beds every evening in summer.",
            "Water the beds of beans and of peas every evening in summer.",
            16
        ),
        [
            " Water the beds |Water the beds ",
            "~|of beans and of ",
            "~every |peas every ",
            " evening in |evening in ",
            " summer.|summer.",
        ]
    );
    // What only one has takes rows of its own, and one word changed has a
    // sign on the row it is on alone.
    assert_eq!(
        rows("one two three four five", "one two 3 four five", 8),
        [
            " one two |one two ",
            "~three |3 ",
            " four |four ",
            " five|five"
        ]
    );
}

#[test]
fn a_word_is_on_the_row_of_the_one_it_is_instead_of() {
    assert_eq!(
        rows("one two three four", "one two 3 four", 10),
        [" one two |one two ", "~three four|3 four"]
    );
}

#[test]
fn lines_with_nothing_in_common_go_on_each_by_itself() {
    assert_eq!(
        rows("one two three", "alpha", 5),
        ["~one |alpha", "~two |", "~three|"]
    );
    assert_eq!(rows("", "alpha beta", 5), ["~|alpha ", "~|beta"]);
}

#[test]
fn no_sign_is_cut_in_two_and_wide_letters_take_their_room() {
    assert_eq!(rows("春に豆", "春に豆", 4), [" 春に|春に", " 豆|豆"]);
    let two = "ae\u{301}ae\u{301}a";
    assert_eq!(
        rows(two, two, 2),
        [" ae\u{301}|ae\u{301}", " ae\u{301}|ae\u{301}", " a|a"]
    );
    // A tab goes to the next stop, which here is past the end.
    assert_eq!(rows("abc\tde", "abc\tde", 6), [" abc\tde|abc\tde"]);
    assert_eq!(
        rows("abc\tdefg", "abc\tdefg", 6),
        [" abc\t|abc\t", " defg|defg"]
    );
    // As the lines are drawn, an accent has a column.
    let accent = "abe\u{301}\tde";
    assert_eq!(
        rows(accent, accent, 7),
        [" abe\u{301}\t|abe\u{301}\t", " de|de"]
    );
    // Too narrow for even one, each has a row.
    assert_eq!(rows("春豆", "春豆", 1), [" 春|春", " 豆|豆"]);
}

#[test]
fn people_who_are_one_emoji_stay_together_and_flags_come_apart() {
    let three = "a👨\u{200D}👩\u{200D}👧b";
    assert_eq!(rows(three, three, 8), [format!(" {three}|{three}")]);
    let people = &three[1..three.len() - 1];
    assert_eq!(
        rows(three, three, 7),
        [format!(" a{people}|a{people}"), " b|b".into()]
    );
    assert_eq!(
        rows(three, three, 6),
        [" a|a".into(), format!(" {people}|{people}"), " b|b".into()]
    );
    let flags = "🇩🇪🇫🇷🇮🇹";
    assert_eq!(rows(flags, flags, 5), [" 🇩🇪🇫🇷|🇩🇪🇫🇷", " 🇮🇹|🇮🇹"]);
}
