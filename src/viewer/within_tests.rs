use super::*;
use std::time::Duration;

fn all<'a>(a: &'a str, b: &'a str) -> Box<[Stretch]> {
    let by = Instant::now() + Duration::from_secs(5);
    let out = stretches(a, b, &mut Words::default(), by);
    // What is between two stretches is the same on both sides.
    let mut at = [0, 0];
    for s in out.iter().chain([&[a.len()..a.len(), b.len()..b.len()]]) {
        if !out.is_empty() {
            assert_eq!(a[at[0]..s[0].start], b[at[1]..s[1].start]);
        }
        at = [s[0].end, s[1].end];
    }
    out
}

/// What each of two lines has that the other doesn't.
fn parts<'a>(a: &'a str, b: &'a str) -> Vec<[&'a str; 2]> {
    let all = all(a, b);
    all.iter()
        .map(|[x, y]| [&a[x.clone()], &b[y.clone()]])
        .collect()
}

#[test]
fn whole_words_are_marked_each_by_itself() {
    assert_eq!(parts("port = 8080;", "port = 9090;"), [["8080", "9090"]]);
    assert_eq!(
        parts(
            "Water the beds every second evening, and feed them once a week.",
            "Water the pots every third evening, and feed them twice a week.",
        ),
        [["beds", "pots"], ["second", "third"], ["once", "twice"]]
    );
    // Between brackets and dots, too, as code and data have few blanks.
    assert_eq!(
        parts(
            r#"{"bed":4,"row":12,"dry":true}"#,
            r#"{"bed":5,"row":12,"dry":false}"#
        ),
        [["4", "5"], ["true", "false"]]
    );
    assert_eq!(parts("seeds and twine", "seeds twine"), [["and ", ""]]);
    assert_eq!(all("seeds twine", "seeds")[..], [[5..11, 5..5]]);
    assert_eq!(parts("blank ", "blank"), [[" ", ""]]);
    // One step more of indentation is all that is marked of it.
    assert_eq!(parts("    beds();", "        beds();"), [["", "    "]]);
}

/// A blank between two words is in most lines, and says nothing of which
/// words stayed.
#[test]
fn a_word_that_stayed_is_not_lost_among_the_blanks() {
    assert_eq!(
        parts(
            "Water the tomatoes every second evening.",
            "Water the tomatoes every evening in a heatwave."
        ),
        [["second ", ""], ["", " in a heatwave"]]
    );
    // Only the blanks changed.
    assert_eq!(
        parts("bed 4  and  row 5", "bed 4 and row 5"),
        [[" ", ""], [" ", ""]]
    );
}

/// Every other word of a phrase would be marked by itself.
#[test]
fn neighbours_that_changed_are_one_change() {
    assert_eq!(
        parts(
            "Sow the first early peas in March.",
            "Sow all late broad beans in March."
        ),
        [["the first early peas", "all late broad beans"]]
    );
    // Two that stand apart on purpose, as in a table, aren't.
    assert_eq!(
        parts("bed    4   m", "row    5   m"),
        [["bed", "row"], ["4", "5"]]
    );
}

#[test]
fn lines_with_little_in_common_have_no_marks() {
    assert!(parts("old", "new").is_empty());
    assert!(parts("", "new").is_empty());
    assert!(parts("Net the brassicas in May.", "return Err(why);").is_empty());
}

/// All of it would be marked for one letter, and nobody would find that.
#[test]
fn a_long_word_is_told_apart_by_its_letters() {
    let hash = "9f86d081884c7d659a2feaa0c55ad015";
    let other = "9f86d081884c7d659a2feab0c55ad015";
    let [a, b] = [hash, other].map(|h| format!("sha: {h}"));
    assert_eq!(parts(&a, &b), [["a", "b"]]);
    // Two long names that only start alike are two names.
    assert_eq!(
        parts(
            "let garden_bed_width = 4;",
            "let garden_plan_for_summer = 4;"
        ),
        [["garden_bed_width", "garden_plan_for_summer"]]
    );
}

/// Letters of more than one byte can share some of them, and one sign can
/// be made of several.
#[test]
fn a_sign_is_never_cut_in_two() {
    // é is C3 A9 and è C3 A8.
    assert_eq!(parts("café au lait", "cafè au lait"), [["café", "cafè"]]);
    assert_eq!(parts("🌱 beans", "🌲 beans"), [["🌱", "🌲"]]);
    // The letter and its accent, and people who are one sign together.
    assert_eq!(
        parts("bed e\u{301} 1", "bed e\u{300} 1"),
        [["e\u{301}", "e\u{300}"]]
    );
    let [a, b] = [
        "\u{1F469}\u{200D}\u{1F33E} bed 1",
        "\u{1F469}\u{200D}\u{1F373} bed 1",
    ];
    assert_eq!(parts(a, b), [[&a[..11], &b[..11]]]);
    assert_eq!(parts("🇩🇪 bed 1", "🇩🇰 bed 1"), [["🇩🇪", "🇩🇰"]]);
    // No blanks set the words of this sentence apart.
    assert_eq!(parts("春に豆をまく。", "秋に豆をまく。"), [["春", "秋"]]);
}

/// Only what they share at both ends is known in no time.
#[test]
fn out_of_time_it_settles_for_one_stretch() {
    let (a, b) = ("a one b two c", "a six b ten c");
    let some = stretches(a, b, &mut Words::default(), Instant::now());
    assert_eq!(some[..], [[2..11, 2..11]]);
}

/// The font draws these as one sign, and half of it marked says nothing.
#[test]
fn an_operator_is_marked_whole() {
    for (a, b, marked) in [
        ("if a != b {", "if a == b {", ["!=", "=="]),
        ("if a !== b {", "if a === b {", ["!==", "==="]),
        ("if bed >= 4 {", "if bed > 4 {", [">=", ">"]),
        ("|bed| -> Row {", "|bed| => Row {", ["->", "=>"]),
        ("beds<=>rows, dry", "beds<->rows, dry", ["<=>", "<->"]),
        ("dry += 1;", "dry -= 1;", ["+=", "-="]),
        ("<b>dry</b> beds", "<b>dry<b> beds", ["</", "<"]),
    ] {
        assert_eq!(parts(a, b), [marked]);
    }
    // Signs that only stand beside each other are told apart.
    assert_eq!(parts("beds[at]=1;", "beds[at]=-1;"), [["", "-"]]);
    assert_eq!(parts("| --- | --- |", "| --- | ---- |"), [["", "-"]]);
    assert_eq!(parts("**dry** beds", "**dry**. beds"), [["", "."]]);
}

/// A few letters of a language that writes them in more bytes are no long
/// word.
#[test]
fn a_word_is_long_by_its_letters() {
    assert_eq!(
        parts("все растения тут", "все растение тут"),
        [["растения", "растение"]]
    );
}
