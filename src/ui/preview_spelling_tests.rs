//! What a preview says of a file that is added over one with another name,
//! which the receiving computer's disk takes for the same.

use super::tests::{file, preview};
use super::*;

/// A push of the first of each pair over the second.
fn over(pairs: &[(&str, &str)]) -> Preview {
    let adds = pairs.iter().map(|(new, _)| Change::Add(file(new)));
    let mut p = preview(Direction::Push, adds.collect());
    let f = &mut p.folders[0];
    f.skipped.clear();
    let own = |(new, old): &(&str, &str)| (new.to_string(), old.to_string());
    f.over = std::sync::Arc::new(pairs.iter().map(own).collect());
    f.unproven = std::sync::Arc::new(pairs.iter().map(|(new, _)| new.to_string()).collect());
    p
}

const ACCENTS: (&str, &str) = ("Caf\u{e9}/menu.md", "Cafe\u{301}/menu.md");

/// Two names that look the same on the screen would seem to be a slip.
#[test]
fn a_line_names_the_file_it_replaces_where_the_name_tells_them_apart() {
    for (pair, says) in [
        (("a/README.md", "a/readme.md"), "replaces readme.md"),
        (("a/Fuss.md", "a/Fuß.md"), "replaces Fuß.md"),
        (("Strasse/a.md", "Straße/a.md"), "replaces Straße/a.md"),
        (
            ("CAF\u{c9}.md", "cafe\u{301}.md"),
            "replaces cafe\u{301}.md",
        ),
        (ACCENTS, "replaces one whose accents are stored another way"),
    ] {
        let mut p = over(&[pair]);
        assert_eq!(
            group(&p, "Desk").added[0].text,
            format!("{} ({says})", pair.0)
        );
        p.folders[0].newer = [pair.0.to_string()].into();
        let newer = format!("{} ({says}, newer on Desk)", pair.0);
        assert_eq!(group(&p, "Desk").added[0].text, newer);
    }
}

#[test]
fn the_note_on_top_says_how_the_names_differ() {
    let case = ("README.md", "readme.md");
    for (pairs, says) in [
        (
            &[case][..],
            "1 added file replaces one on Desk whose name differs only by case.",
        ),
        (
            &[case, ("docs/Beds.md", "docs/beds.md")],
            "2 added files replace ones on Desk whose names differ only by case.",
        ),
        (
            &[ACCENTS],
            "1 added file replaces one on Desk whose name is spelled another way.",
        ),
        (
            &[case, ("Fuss.md", "Fuß.md")],
            "2 added files replace ones on Desk whose names are spelled another way.",
        ),
    ] {
        let says = format!("{says} Check before you continue.");
        assert_eq!(warnings(&over(pairs), "Desk"), [says]);
    }
}
