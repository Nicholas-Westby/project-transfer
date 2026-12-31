//! The names a proposal gives commands: no two of a project may read
//! alike, to a person or to a program that finds one by its name.

use super::tests::{TOKEN, change, check, new, problems, site};
use crate::proposals::chains::testing::tools;
use crate::proposals::{Proposed, What};

#[test]
fn a_name_taken_in_the_project_or_by_another_item_is_refused() {
    let said = problems(check(&[new("api TOKEN", "make", &[])], &[site()]));
    assert!(
        said[0].1.ends_with(
            "has a command named `API token` already, which reads like `api TOKEN`. Choose \
             another name, or propose a change to that command."
        ),
        "{}",
        said[0].1
    );
    // One that doesn't run for it is not its to change.
    let said = problems(check(&[new("Deploy", "make", &[])], &[site()]));
    assert!(
        said[0]
            .1
            .ends_with("has a command named `Deploy` already. Choose another name."),
        "{}",
        said[0].1
    );
    let twice = [
        new("Lint", "make lint", &[]),
        new("lint", "make lint2", &[]),
    ];
    let said = problems(check(&twice, &[site()]));
    assert_eq!(said[0].0, 1);
    assert!(said[0].1.starts_with("Another item of the proposal names"));
}

/// With `Deploy` taken, each of these would make a second command that
/// reads `Deploy`. What shows nothing is refused in any name; a letter of
/// another script that looks like one of the name's is refused here.
#[test]
fn a_name_that_reads_like_one_taken_is_refused() {
    for name in [
        "De\u{200D}ploy",
        "Deploy\u{034F}",
        "D\u{0435}ploy",
        "DEPLOY",
    ] {
        let said = problems(check(&[new(name, "make", &[])], &[site()]));
        assert_eq!(said.len(), 1, "{name:?} was taken in");
    }
    let said = problems(check(&[new("D\u{0435}ploy", "make", &[])], &[site()]));
    assert!(
        said[0].1.ends_with(
            "has a command named `Deploy` already, which reads like `D\u{0435}ploy`. Choose \
             another name."
        ),
        "{}",
        said[0].1
    );
    // Cyrillic і, in the second of two items.
    let twice = [
        new("Lint", "make lint", &[]),
        new("L\u{0456}nt", "make lint2", &[]),
    ];
    let said = problems(check(&twice, &[site()]));
    assert_eq!(said[0].0, 1);
}

#[test]
fn no_command_of_its_own_is_named_like_pull_files() {
    for name in ["Pull files", "pull FILES", "Pu\u{04CF}l files"] {
        let said = problems(check(&[new(name, "make", &[])], &[site()]));
        assert!(
            said[0].1.starts_with(
                "`Pull files` is the name of a command the app has built in. Choose another name."
            ),
            "{name:?}: {}",
            said[0].1
        );
    }
}

/// No other computer proposes one of these, and a script that is called
/// like one would pass for it.
#[test]
fn no_command_is_named_like_one_that_goes_on_by_itself() {
    for name in ["Continuous push", "continu\u{043E}us Pull"] {
        let said = problems(check(&[new(name, "make", &[])], &[site()]));
        let what = "is the name of a command the app has built in";
        assert!(said[0].1.contains(what), "{name:?}: {}", said[0].1);
    }
}

/// A step of the project `tools` shows as `Format · tools`, so no command
/// of another one may be called that and be taken for it. The refusal is
/// the same for a project that isn't here, which it would tell otherwise.
#[test]
fn no_command_is_named_as_a_chain_shows_one_of_another_project() {
    let all = [site(), tools()];
    let named = |name: &str| check(&[new(name, "make", &[])], &all);
    for (name, dot) in [
        ("Format · tools", "·"),
        ("Format · payroll", "·"),
        ("Format \u{30FB} t\u{043E}ols", "\u{30FB}"),
        ("Format \u{2022} all", "\u{2022}"),
    ] {
        let said = problems(named(name));
        assert_eq!(
            said[0].1,
            format!(
                "The name has `{dot}` between spaces, as the app shows what it adds to a name, \
                 such as the project of a step in a chain. Choose a name without it."
            ),
            "{name:?}"
        );
    }
    // A dot is a part of a word in some languages.
    for name in [
        "Instal·la",
        "\u{30C6}\u{30B9}\u{30C8}\u{30FB}\u{30D3}\u{30EB}\u{30C9}",
        "Format - tools",
        "Format v1.2 . all",
        "tools",
    ] {
        assert!(named(name).is_ok(), "{name:?}");
    }
}

/// The name a command has already is its user's to give, and a program
/// sends it back with what it changes.
#[test]
fn a_name_with_such_a_dot_stays_as_it_is() {
    let mut p = site();
    p.commands[0].label = "API · token".into();
    let mut fix = change(TOKEN, Some("make token2"), "Clearer.");
    if let Proposed::Change { label, .. } = &mut fix.what {
        *label = Some("API · token".into());
    }
    assert!(check(std::slice::from_ref(&fix), &[p.clone()]).is_ok());
    if let Proposed::Change { label, .. } = &mut fix.what {
        *label = Some("API · token two".into());
    }
    assert_eq!(problems(check(&[fix], &[p])).len(), 1);
}

#[test]
fn a_renaming_change_needs_a_free_name() {
    let mut fix = change(TOKEN, None, "Clearer.");
    if let Proposed::Change { label, .. } = &mut fix.what {
        *label = Some("deploy".into());
    }
    let said = problems(check(std::slice::from_ref(&fix), &[site()]));
    assert!(
        said[0]
            .1
            .contains("named `Deploy` already, which reads like `deploy`"),
        "{}",
        said[0].1
    );
    if let Proposed::Change { label, .. } = &mut fix.what {
        *label = Some("api token v2".into());
    }
    assert!(check(&[fix], &[site()]).is_ok());
}

/// A run of spaces, a dotted capital I, small capitals or an accent below
/// don't make a name another: each reads like one taken.
#[test]
fn a_name_that_differs_in_spaces_accents_or_capitals_is_refused() {
    for name in [
        "API  token",
        "\u{1D00}\u{1D18}\u{26A} token",
        "Deploy\u{323}",
        "\u{1D05}\u{1D07}\u{1D18}\u{29F}\u{1D0F}\u{28F}",
    ] {
        let said = problems(check(&[new(name, "make", &[])], &[site()]));
        assert_eq!(said.len(), 1, "{name:?} was taken in");
    }
    let said = problems(check(&[new("Pull  files", "make", &[])], &[site()]));
    assert!(
        said[0].1.starts_with("`Pull files` is the name"),
        "{}",
        said[0].1
    );
    let twice = [
        new("Lint", "make lint", &[]),
        new("L\u{130}NT", "make l", &[]),
    ];
    let said = problems(check(&twice, &[site()]));
    assert_eq!(said[0].0, 1);
}

#[test]
fn a_name_is_taken_in_with_one_space_between_words() {
    let kept = check(&[new("  Tag   a  release ", "make tag", &[])], &[site()]).unwrap();
    let What::New(n) = &kept[0].what else {
        panic!("{:?}", kept[0].what)
    };
    assert_eq!(n.label, "Tag a release");
    let mut fix = change(TOKEN, None, "Clearer.");
    if let Proposed::Change { label, .. } = &mut fix.what {
        *label = Some("API   token  v2".into());
    }
    let kept = check(&[fix], &[site()]).unwrap();
    let What::Change(c) = &kept[0].what else {
        panic!("{:?}", kept[0].what)
    };
    assert_eq!(c.label.as_deref(), Some("API token v2"));
}
