use super::*;

#[test]
fn a_very_long_line_is_cut_where_it_is_drawn() {
    let long = "x".repeat(LONGEST + 50);
    let shown = cut(Cow::Borrowed(&long));
    assert_eq!(shown.chars().count(), LONGEST + 1);
    assert!(shown.ends_with('…'));
    assert!(matches!(cut(Cow::Borrowed("short")), Cow::Borrowed(_)));
}

#[test]
fn a_long_line_with_tabs_is_cut_the_same_way() {
    let tabs = "\t".repeat(3_000);
    let shown = shown_line(&tabs);
    assert_eq!(shown.chars().count(), LONGEST + 1);
    assert!(shown.ends_with('…'));
    assert_eq!(shown_line("a\tb"), "a   b");
}

#[test]
fn what_differs_is_said_in_characters_as_they_are_drawn() {
    assert_eq!(parts(["ab c", "ab d"]), Some([3..4, 3..4]));
    // A tab is as wide as the blanks it is drawn as, also beside those.
    assert_eq!(parts(["a\tb", "a\tc"]), Some([4..5, 4..5]));
    assert_eq!(parts(["\tx", "    x"]), Some([0..4, 0..4]));
    assert_eq!(parts(["old", "new"]), None);
}

#[test]
fn what_differs_past_where_a_long_line_is_cut_is_the_sign_that_it_goes_on() {
    let long = "x".repeat(LONGEST);
    let cut = LONGEST..LONGEST + 1;
    let all = [format!("{long}one"), format!("{long}other")];
    assert_eq!(parts([&all[0], &all[1]]), Some([cut.clone(), cut.clone()]));
    // From within what is drawn to past it.
    let from = [format!("ab{long}"), format!("cb{long}ends")];
    let far = parts([&from[0], &from[1]]);
    assert_eq!(far, None, "neither its start nor its end is the same");
    let from = [format!("a{long}"), format!("ab{long}b")];
    assert_eq!(
        parts([&from[0], &from[1]]),
        Some([1..LONGEST + 1, 1..LONGEST + 1])
    );
    // A line that is just as long as is drawn has no such sign.
    let whole = [long.clone(), long[1..].to_string()];
    assert_eq!(
        parts([&whole[0], &whole[1]]),
        Some([LONGEST - 1..LONGEST, LONGEST - 1..LONGEST - 1])
    );
}
