//! Names that the receiving disk takes for one although more than their case
//! is different: accents stored apart from their letters, "ß" and "ss" on a
//! Mac, and a word that ends in a sigma on Windows.

use super::tests::{d, f, holdable, link, man, names, rels};
use super::*;

/// Composed, and with the accent as a sign of its own.
const NEW: &str = "Caf\u{e9}";
const OLD: &str = "Cafe\u{301}";

/// The names that only get their new spelling once the old one is said to
/// go: each new one and the old.
fn renamed(h: &Holdable) -> Vec<(&str, &str)> {
    let all = h.renamed.iter();
    all.map(|(new, old)| (new.as_str(), old.as_str())).collect()
}

#[test]
fn one_file_under_two_spellings_is_one_line() {
    for (new, old) in [(NEW, OLD), (OLD, NEW), ("Strasse", "Straße"), ("SS", "ß")] {
        let (src, dst) = (man(vec![f(new)], &[]), man(vec![f(old)], &[]));
        let h = holdable(&src, &dst, Os::MacOs, Os::MacOs);
        assert_eq!(rels(&h.plan), [new]);
        assert_eq!(renamed(&h), [(new, old)]);
        assert!(h.skipped.is_empty() && h.left_in_place.is_empty() && h.replaced.is_empty());
        // Windows and Linux hold both, so there the old one goes by itself.
        for os in [Os::Windows, Os::Linux] {
            let h = holdable(&src, &dst, Os::MacOs, os);
            assert_eq!(rels(&h.plan), [new.to_string(), format!("-{old}")]);
            assert!(h.renamed.is_empty());
        }
    }
}

/// `str::to_lowercase` ends a word in a sigma of its own, which made two
/// names of these.
#[test]
fn a_word_that_ends_in_a_sigma_is_one_line_in_capitals_too() {
    let (new, old) = ("ΟΔΟΣ", "οδοσ");
    let src = man(vec![d(new), f("ΟΔΟΣ/a")], &[]);
    let dst = man(vec![d(old), f("οδοσ/a"), f("οδοσ/b")], &[]);
    for os in [Os::Windows, Os::MacOs] {
        let h = holdable(&src, &dst, Os::Linux, os);
        assert_eq!(rels(&h.plan), [new, "ΟΔΟΣ/a", "-οδοσ/b"]);
        // An older version of the app keeps the old name until told.
        assert_eq!(renamed(&h), [(new, old)]);
    }
}

/// The receiving computer sees to the case of a name by itself.
#[test]
fn a_name_that_changes_only_its_case_isn_t_said_to_go() {
    let src = man(vec![d("Docs"), f("Docs/README.md"), f("ÉTÉ.md")], &[]);
    let dst = man(vec![d("docs"), f("docs/readme.md"), f("été.md")], &[]);
    for os in [Os::Windows, Os::MacOs] {
        let h = holdable(&src, &dst, Os::Linux, os);
        assert_eq!(rels(&h.plan), ["Docs", "Docs/README.md", "ÉTÉ.md"]);
        assert!(h.renamed.is_empty());
    }
}

/// The folder stays, so what is in it goes or stays line by line, and each
/// name in it that is spelled anew is told by itself.
#[test]
fn a_folder_under_two_spellings_keeps_what_is_in_it() {
    let (new, old) = ("Strasse", "Straße");
    let within = |top: &str, name: &str| format!("{top}/{name}");
    let src = man(
        vec![
            d(new),
            f(&within(new, "menu.md")),
            d(&within(new, NEW)),
            f(&within(new, &format!("{NEW}/a.md"))),
        ],
        &[],
    );
    let dst = man(
        vec![
            d(old),
            f(&within(old, "menu.md")),
            f(&within(old, "only.md")),
            d(&within(old, OLD)),
            f(&within(old, &format!("{OLD}/a.md"))),
            d(&within(old, "gone")),
            f(&within(old, "gone/b.md")),
        ],
        &[("Straße", 3), ("Straße/gone", 2)],
    );
    let h = holdable(&src, &dst, Os::MacOs, Os::MacOs);
    assert_eq!(
        rels(&h.plan),
        [
            "Strasse",
            "Strasse/Caf\u{e9}",
            "Strasse/Caf\u{e9}/a.md",
            "Strasse/menu.md",
            "-Straße/gone",
            "-Straße/only.md",
        ]
    );
    assert_eq!(
        renamed(&h),
        [(new, old), ("Strasse/Caf\u{e9}", "Straße/Cafe\u{301}")]
    );
}

/// What a line writes over goes, whatever it is spelled like: writing it
/// makes the name anew.
#[test]
fn another_kind_of_thing_under_another_spelling_is_told_as_replaced() {
    let src = man(vec![f("Strasse"), d(NEW), f(&format!("{NEW}/a"))], &[]);
    let dst = man(vec![d("Straße"), f("Straße/x"), f(OLD)], &[]);
    let h = holdable(&src, &dst, Os::MacOs, Os::MacOs);
    assert_eq!(rels(&h.plan), [NEW, "Caf\u{e9}/a", "Strasse"]);
    let told: Vec<_> = h.replaced.iter().map(|r| (&r.rel[..], &r.by[..])).collect();
    assert_eq!(told, [(OLD, "a folder"), ("Straße", "a file")]);
    assert!(h.renamed.is_empty());

    // A link and a file are written over as they are, under the old name.
    let (src, dst) = (man(vec![link(NEW)], &[]), man(vec![f(OLD)], &[]));
    let h = holdable(&src, &dst, Os::MacOs, Os::MacOs);
    assert_eq!(
        (rels(&h.plan), renamed(&h)),
        (vec![NEW.into()], vec![(NEW, OLD)])
    );
    assert_eq!(h.replaced, [] as [Replaced; 0]);
}

/// A disk that has both to the letter tells them apart, as a Mac's can be
/// set up to: then the old one is a file of its own, and says so.
#[test]
fn a_disk_that_has_both_names_keeps_a_line_for_each() {
    for (new, old) in [("Strasse", "Straße"), ("README.md", "readme.md")] {
        let src = man(vec![f(new), f("plan.txt")], &[]);
        let dst = man(vec![f(new), f(old), f("plan.txt")], &[]);
        for os in [Os::Windows, Os::MacOs] {
            let h = holdable(&src, &dst, Os::Linux, os);
            assert_eq!(rels(&h.plan), [format!("-{old}")]);
            assert!(h.renamed.is_empty() && h.left_in_place.is_empty());
        }
        // The copy it comes from may not have been able to hold both.
        let h = holdable(&src, &dst, Os::MacOs, Os::MacOs);
        assert_eq!(
            (rels(&h.plan), names(&h.left_in_place)),
            (vec![], vec![old])
        );
    }
    let src = man(vec![d("docs"), f("docs/a")], &[]);
    let dst = man(vec![d("Docs"), f("Docs/a"), d("docs"), f("docs/a")], &[]);
    let h = holdable(&src, &dst, Os::Linux, Os::MacOs);
    assert_eq!(rels(&h.plan), ["-Docs"]);
}

/// One of the names a disk takes for one goes, and what is there gets the
/// spelling of that one.
#[test]
fn the_name_that_goes_is_the_one_that_is_written_over_the_old() {
    let src = man(vec![f("STRASSE"), f("Strasse")], &[]);
    let dst = man(vec![f("Straße")], &[]);
    let h = holdable(&src, &dst, Os::Linux, Os::MacOs);
    assert_eq!(
        (rels(&h.plan), names(&h.skipped)),
        (vec!["STRASSE".into()], vec!["Strasse"])
    );
    assert_eq!(renamed(&h), [("STRASSE", "Straße")]);
}
