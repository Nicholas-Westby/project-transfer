//! What a proposal does to a project's ignore rules, and what it can't:
//! anything in Settings, or a rule nobody would see.

use super::*;
use crate::proposals::check::tests::{SITE, check, problems, settings, site};
use crate::proposals::{Proposed, ProposedItem};

fn edit(add: &[&str], remove: &[&str]) -> IgnoreEdit {
    let list = |rules: &[&str]| ProjectIgnores {
        patterns: rules.iter().map(|r| r.to_string()).collect(),
        conditional: Vec::new(),
    };
    IgnoreEdit {
        add: list(add),
        remove: list(remove),
    }
}

fn asks(edit: IgnoreEdit) -> ProposedItem {
    ProposedItem {
        project: SITE,
        note: String::new(),
        reason: "Build output only slows transfers down.".into(),
        what: Proposed::Ignores(edit),
        options: Default::default(),
    }
}

fn kept(edit: IgnoreEdit) -> Item {
    check(&[asks(edit)], &[site()]).unwrap().remove(0)
}

fn why(edit: IgnoreEdit) -> String {
    problems(check(&[asks(edit)], &[site()])).remove(0).1
}

/// This computer's settings, with `own` as Site's own rules.
fn having(own: &[&str]) -> InstanceSettings {
    let mut s = settings();
    let list = edit(own, &[]).add;
    s.project_ignores.insert(SITE, list);
    s
}

#[test]
fn each_rule_says_what_it_does_here() {
    let mut e = edit(
        &["coverage/", "tmp/", "node_modules/"],
        &["*.bak", "never/"],
    );
    e.add
        .conditional
        .push(Conditional::new("generated/", "*.proto"));
    let item = kept(e);
    let s = having(&["tmp/", "*.bak"]);
    let view = review(&site(), &item, &[], &s).unwrap();
    let said: Vec<_> = view.lines.iter().map(|(d, r)| (*d, r.as_str())).collect();
    assert_eq!(
        said,
        [
            (Does::Adds, "coverage/"),
            (Does::HasIt, "tmp/"),
            (Does::Everywhere, "node_modules/"),
            (Does::Adds, "generated/ alongside *.proto"),
            (Does::Removes, "*.bak"),
            (Does::NotThere, "never/"),
        ]
    );
    assert_eq!(view.list.patterns, ["tmp/", "coverage/"]);
    assert_eq!(
        view.list.conditional,
        [Conditional::new("generated/", "*.proto")]
    );
    assert_eq!(view.nothing(), None);
}

/// The lines keep their numbers, so what its user unticked stays what it
/// was, and the hash is of what they decide about alone.
#[test]
fn a_line_left_out_stays_as_it_is_here() {
    let item = kept(edit(&["coverage/", "notes/"], &["tmp/"]));
    let s = having(&["tmp/"]);
    let all = review(&site(), &item, &[], &s).unwrap();
    let some = review(&site(), &item, &[0, 2], &s).unwrap();
    assert_eq!(some.list.patterns, ["tmp/", "notes/"]);
    assert_eq!((&all.hash, &all.lines), (&some.hash, &some.lines));
    let none = review(&site(), &item, &[0, 1, 2], &s).unwrap();
    assert!(none.nothing().unwrap().contains("Tick"));
}

#[test]
fn a_change_to_the_list_or_to_settings_shows_in_the_hash() {
    let item = kept(edit(&["coverage/"], &[]));
    let hash = |s: &InstanceSettings| review(&site(), &item, &[], s).unwrap().hash;
    let was = hash(&having(&["tmp/"]));
    assert_ne!(was, hash(&having(&[])));
    let mut s = having(&["tmp/"]);
    s.always_include.push("coverage/".into());
    assert_ne!(was, hash(&s));
}

#[test]
fn what_is_there_already_leaves_nothing_to_accept() {
    let item = kept(edit(&["tmp/"], &["notes/"]));
    let view = review(&site(), &item, &[], &having(&["tmp/"])).unwrap();
    assert!(view.nothing().unwrap().contains("already"));
}

#[test]
fn a_rule_that_hides_or_means_something_else_is_refused() {
    for (rule, says) in [
        ("cover\u{200B}age/", "U+200B"),
        ("a\nb", "line break"),
        ("!keep.log", "can't start with"),
        ("# a comment", "can't start with"),
        ("", "names what to leave out"),
        (" notes/", "spaces around"),
        ("{", "ignore pattern"),
    ] {
        let said = why(edit(&[rule], &[]));
        assert!(said.contains(says), "{rule:?}: {said}");
    }
    let long = "a".repeat(201);
    assert!(why(edit(&[&long], &[])).contains("200"));
    assert!(why(edit(&[], &[])).contains("changes nothing"));
    assert!(why(edit(&["tmp/"], &["tmp/"])).contains("adds and removes"));
    let many: Vec<String> = (0..41).map(|n| format!("a{n}/")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    assert!(why(edit(&many, &[])).contains("at most 40"));
    let mut path = edit(&[], &[]);
    path.add
        .conditional
        .push(Conditional::new("bin/", "src/*.csproj"));
    assert!(why(path).contains("without a folder path"));
}

#[test]
fn one_item_holds_all_rules_of_a_project() {
    let two = [asks(edit(&["a/"], &[])), asks(edit(&["b/"], &[]))];
    let said = problems(check(&two, &[site()]));
    assert_eq!(said[0].0, 1);
    assert!(said[0].1.contains("in one item"), "{said:?}");
}

#[test]
fn another_computers_rules_are_made_plain() {
    let mut told = Told {
        own: edit(&["a\u{202E}b"], &[]).add,
        everywhere: IgnoreSpec {
            always_include: vec!["c\nd".into()],
            ..IgnoreSpec::default()
        },
    };
    told.made_plain();
    assert_eq!(told.own.patterns, ["a\\u{202e}b"]);
    assert_eq!(told.everywhere.always_include, ["c\\u{a}d"]);
}
