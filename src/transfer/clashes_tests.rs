//! Names that one computer's disk takes for one and the other's keeps
//! apart: by case on Windows and on a Mac, whose disk also goes by neither
//! how an accent is spelled nor whether "ß" is "ss".

use super::clashes::on_disk;
use super::tests::{d, f, holdable, link, man, names, rels};
use super::*;

/// Pairs that a Mac's disk alone takes for one. Where neither is there yet,
/// the first goes.
const ON_A_MAC: [(&str, &str); 3] = [
    ("Caf\u{e9}", "Cafe\u{301}"),
    ("Strasse", "Stra\u{df}e"),
    (
        "\u{3bf}\u{3b4}\u{3bf}\u{3c2}.txt",
        "\u{3bf}\u{3b4}\u{3bf}\u{3c3}.txt",
    ),
];

/// Both would be written to one file there, and the first be lost.
#[test]
fn of_two_names_a_mac_takes_for_one_the_second_stays_behind() {
    for (kept, other) in ON_A_MAC {
        let inside = |dir: &str| f(&format!("{dir}/menu.md"));
        let src = man(vec![d(kept), inside(kept), d(other), inside(other)], &[]);
        let none = Manifest::default();
        let h = holdable(&src, &none, Os::Linux, Os::MacOs);
        assert_eq!(rels(&h.plan), [kept, &inside(kept).rel]);
        assert_eq!(names(&h.skipped), [other, &inside(other).rel]);
        // Windows keeps them apart, as Linux does.
        let h = holdable(&src, &none, Os::Linux, Os::Windows);
        assert_eq!(rels(&h.plan).len(), 4);
        assert!(h.skipped.is_empty(), "{:?}", h.skipped);
    }
}

/// What the ignore list leaves out stays as it is, and no line of a preview
/// would name it.
#[test]
fn a_file_never_takes_the_place_of_an_ignored_folder() {
    let src = man(
        vec![f("Dist"), f("dist.txt"), d("lib"), link("lib/out")],
        &[],
    );
    let dst = |dirs: &[&str]| Manifest {
        ignored_dirs: dirs.iter().map(|d| d.to_string()).collect(),
        ..man(vec![d("lib")], &[])
    };
    let on = |dirs: &[&str], os| holdable(&src, &dst(dirs), Os::Linux, os);
    let h = on(&["Dist", "lib/out"], Os::Linux);
    assert_eq!(rels(&h.plan), ["dist.txt"]);
    assert_eq!(names(&h.skipped), ["Dist", "lib/out"]);
    // By the rules of the disk it would go to.
    assert_eq!(names(&on(&["dist"], Os::MacOs).skipped), ["Dist"]);
    assert!(on(&["dist"], Os::Linux).skipped.is_empty());
    // Inside a folder that goes all the same, it is counted there.
    assert!(on(&["dist/x"], Os::MacOs).skipped.is_empty());
}

/// It came first there. Written over, it would look removed on that
/// computer, and the next transfer back would remove it on this one.
#[test]
fn a_new_name_never_takes_the_place_of_one_that_is_there() {
    let case = ("readme.md", "README.md", Os::Windows);
    let macs = ON_A_MAC.map(|(a, b)| (a, b, Os::MacOs));
    let macs = macs
        .into_iter()
        .flat_map(|(a, b, os)| [(a, b, os), (b, a, os)]);
    for (there, new, to) in macs.chain([case, ("readme.md", "README.md", Os::MacOs)]) {
        let (src, dst) = (man(vec![f(there), f(new)], &[]), man(vec![f(there)], &[]));
        let h = holdable(&src, &dst, Os::Linux, to);
        assert_eq!(rels(&h.plan), [""; 0], "{new} over {there}");
        assert_eq!(names(&h.skipped), [new]);
    }
}

#[test]
fn a_name_is_there_too_in_a_folder_that_only_changes_its_case() {
    let src = man(vec![d("Docs"), f("Docs/PLAN.md"), f("Docs/plan.md")], &[]);
    let dst = man(vec![d("docs"), f("docs/plan.md")], &[]);
    for to in [Os::Windows, Os::MacOs] {
        let h = holdable(&src, &dst, Os::Linux, to);
        assert_eq!(rels(&h.plan), ["Docs", "Docs/plan.md"]);
        assert_eq!(names(&h.skipped), ["Docs/PLAN.md"]);
    }
}

/// Some of a Mac's disks do tell case apart, and one that holds both says so.
#[test]
fn names_that_are_both_there_both_go_on_being_copied() {
    let bigger = |rel: &str| {
        let kind = Kind::File {
            size: 2,
            mtime_ms: 2,
            exec: false,
        };
        Entry { kind, ..f(rel) }
    };
    let src = man(vec![bigger("README.md"), bigger("readme.md")], &[]);
    let dst = man(vec![f("README.md"), f("readme.md")], &[]);
    let h = holdable(&src, &dst, Os::Linux, Os::MacOs);
    assert_eq!(rels(&h.plan), ["README.md", "readme.md"]);
    assert!(h.skipped.is_empty(), "{:?}", h.skipped);
}

/// Or neither of the two would arrive.
#[test]
fn a_name_that_cannot_go_itself_keeps_no_other_behind() {
    let src = man(vec![link("README.md"), f("readme.md")], &[]);
    let h = holdable(&src, &Manifest::default(), Os::Linux, Os::Windows);
    assert_eq!(rels(&h.plan), ["readme.md"]);
    assert_eq!(names(&h.skipped), ["README.md"]);
    assert!(h.skipped[0].1.starts_with("Symbolic links"));
}

/// The Mac holds one of the two at most, so it can't say the other should go.
#[test]
fn a_name_that_a_mac_cannot_hold_beside_another_stays_on_the_other_computer() {
    for (kept, other) in ON_A_MAC {
        for to in [Os::Linux, Os::Windows] {
            let src = man(vec![f(kept)], &[]);
            let h = holdable(&src, &man(vec![f(kept), f(other)], &[]), Os::MacOs, to);
            assert_eq!(rels(&h.plan), [""; 0]);
            assert_eq!(names(&h.left_in_place), [other]);
            // Alone there, it is the same file under its old spelling.
            let h = holdable(&src, &man(vec![f(other)], &[]), Os::MacOs, to);
            assert_eq!(rels(&h.plan), [kept.to_owned(), format!("-{other}")]);
        }
    }
}

#[test]
fn each_reason_names_the_one_that_goes_or_is_there() {
    let why = |here: [&str; 2], there: &[&str], to| {
        let src = man(here.map(f).into(), &[]);
        let dst = man(there.iter().map(|r| f(r)).collect(), &[]);
        let h = holdable(&src, &dst, Os::Linux, to);
        h.skipped[0].1.clone()
    };
    let case = ["README.md", "readme.md"];
    assert_eq!(
        why(case, &[], Os::Windows),
        "It differs only by case from `README.md`, which is copied instead."
    );
    assert_eq!(
        why(case, &["readme.md"], Os::Windows),
        "It differs only by case from `readme.md`, which the copy on Windows already has."
    );
    assert_eq!(
        why(["Strasse", "Stra\u{df}e"], &["Stra\u{df}e"], Os::MacOs),
        "A Mac takes it for the same name as `Stra\u{df}e`, which the copy on the Mac already has."
    );
    assert_eq!(
        why(["Cafe\u{301}", "Caf\u{e9}"], &[], Os::MacOs),
        "Only how its accents are stored sets it apart from `Caf\u{e9}`, which is copied instead."
    );
    let there = man(vec![f("Strasse"), f("Stra\u{df}e")], &[]);
    let h = holdable(&man(vec![f("Strasse")], &[]), &there, Os::MacOs, Os::Linux);
    assert_eq!(
        h.left_in_place[0].1,
        "A Mac takes it for the same name as `Strasse`. The copy on the Mac can't hold both, so \
         it is left in place."
    );
}

/// "Street" in Greek capitals, whose last letter is a sigma, then in small
/// ones written sign by sign, and as people do, with the sigma that words
/// end in.
const STREET: [&str; 3] = [
    "\u{39f}\u{394}\u{39f}\u{3a3}",
    "\u{3bf}\u{3b4}\u{3bf}\u{3c3}",
    "\u{3bf}\u{3b4}\u{3bf}\u{3c2}",
];

#[test]
fn windows_reads_a_name_sign_by_sign() {
    let [capitals, sign_by_sign, by_hand] = STREET.map(|name| on_disk(name, Os::Windows));
    assert_eq!(capitals, sign_by_sign);
    assert_ne!(capitals, by_hand);
    let on_a_mac = STREET.map(|name| on_disk(name, Os::MacOs));
    assert!(on_a_mac.iter().all(|n| *n == on_a_mac[0]), "{on_a_mac:?}");
}

/// The disk of the computer that runs the tests has the last word.
#[test]
fn what_this_disk_takes_for_one_name_a_plan_does_too() {
    let t = tempfile::tempdir().unwrap();
    let [capitals, sign_by_sign, by_hand] = STREET;
    let more = [
        ("readme.md", "README.md"),
        (capitals, sign_by_sign),
        (capitals, by_hand),
    ];
    for (a, b) in ON_A_MAC.into_iter().chain(more) {
        std::fs::write(t.path().join(a), "").unwrap();
        let one = t.path().join(b).exists();
        std::fs::remove_file(t.path().join(a)).unwrap();
        let read = |name| on_disk(name, Os::current());
        assert!(!one || read(a) == read(b), "{a} and {b}");
    }
}
