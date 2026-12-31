//! Which options an item takes, and what they make of its command: never
//! less strict than the command is already.

use super::*;
use crate::proposals::check::tests::{LAPTOP, SITE, TOKEN, change, check, new, problems, site};
use crate::proposals::{ProposedItem, Received, Shown, What, shown};

const DAY: u32 = 24 * 60 * 60;

fn every(seconds: u32) -> Option<NonZeroU32> {
    NonZeroU32::new(seconds)
}

fn all() -> Options {
    Options {
        approval: true,
        every_s: every(60),
        hidden: true,
        no_direct: true,
        group: "Build > Release".into(),
    }
}

fn with(mut item: ProposedItem, options: Options) -> ProposedItem {
    item.options = options;
    item
}

fn of(what: Proposed) -> ProposedItem {
    ProposedItem {
        project: SITE,
        note: String::new(),
        reason: "So the bot can work.".into(),
        what,
        options: Options::default(),
    }
}

/// What the sheet shows of `item`, alone in a proposal from Laptop.
fn seen(item: ProposedItem, p: crate::model::Project) -> Shown {
    let items = check(&[item], std::slice::from_ref(&p)).unwrap();
    let proposal = Received {
        id: uuid::Uuid::from_u128(5),
        from: LAPTOP,
        from_name: "Laptop".into(),
        at_ms: 0,
        items,
        reply: String::new(),
        done_at_ms: None,
    };
    shown(&proposal, 0, &[p], &[]).unwrap()
}

#[test]
fn a_new_command_takes_every_option_and_shows_what_it_would_be() {
    let item = with(new("Lint", "./lint.sh", &[]), all());
    let kept = check(std::slice::from_ref(&item), &[site()]).unwrap();
    assert_eq!(kept[0].options, all());
    let s = seen(item, site());
    assert_eq!(s.after.minimum_s, every(60));
    assert!(s.after.local.hidden);
    let plain = seen(new("Lint", "./lint.sh", &[]), site());
    assert_ne!(s.hash, plain.hash, "the two are accepted as one");
}

/// Accepting is held to the hash of what showed, so an option that isn't
/// part of the text has to be in it too.
#[test]
fn what_is_accepted_covers_a_grant_of_files_with_its_approval() {
    for what in [Proposed::PullFiles, Proposed::PushFiles] {
        let asks = Options {
            approval: true,
            ..Options::default()
        };
        let gated = seen(with(of(what.clone()), asks), site());
        assert_ne!(gated.hash, seen(of(what), site()).hash);
    }
}

#[test]
fn an_option_that_does_not_fit_is_refused_by_its_name() {
    let hidden = || Options {
        hidden: true,
        ..Options::default()
    };
    let group = || Options {
        group: "Build".into(),
        ..Options::default()
    };
    let direct = || Options {
        no_direct: true,
        ..Options::default()
    };
    let rate = || Options {
        every_s: every(60),
        ..Options::default()
    };
    let edit = || change(TOKEN, Some("./token.sh \"$INPUT_ENV\" -v"), "Say more.");
    for (item, name) in [
        (with(of(Proposed::PullFiles), hidden()), "hide_script"),
        (with(of(Proposed::PushFiles), rate()), "rate_limit_seconds"),
        (with(of(Proposed::PullFiles), group()), "group"),
        (with(edit(), group()), "group"),
        (with(edit(), direct()), "run_directly"),
        (
            with(of(Proposed::Delete { command: TOKEN }), rate()),
            "rate_limit_seconds",
        ),
    ] {
        let said = problems(check(&[item], &[site()]));
        assert!(said[0].1.contains(&format!("\"{name}\"")), "{said:?}");
    }
}

/// A second one beside it would pass for the first.
#[test]
fn a_group_that_reads_like_one_here_is_that_one() {
    let group = |name: &str, depth| Group {
        name: name.into(),
        depth,
        ..Group::default()
    };
    let all = [group("Build", 0), group("Café", 1), group("Docs", 0)];
    for (way, there, new) in [
        ("build > café", "Build > Café", false),
        // Cyrillic letters that pass for an l and an i, and no accent.
        ("Bui\u{406}d", "Build", false),
        ("Bu\u{456}ld > Cafe", "Build > Café", false),
        ("Bu\u{456}ld > Nightly", "Build > Nightly", true),
        ("Nightly > Docs", "Nightly > Docs", true),
    ] {
        assert_eq!(group_here(&all, way), (there.to_string(), new), "{way}");
    }
}

#[test]
fn a_group_and_a_rate_limit_are_held_to_what_the_window_offers() {
    for (group, why) in [
        ("A > B > C > D > E > F", "5 levels deep"),
        ("A>B>C>D>E>F", "5 levels deep"),
        ("Ungrouped", "\"Ungrouped\""),
        ("Build > ungr\u{43E}uped", "\"Ungrouped\""),
        ("Build\nRelease", "group name"),
        ("Build >  > Release", "group name"),
    ] {
        let options = Options {
            group: group.into(),
            ..Options::default()
        };
        let said = problems(check(
            &[with(new("Lint", "./lint.sh", &[]), options)],
            &[site()],
        ));
        assert!(said[0].1.contains(why), "{group:?}: {said:?}");
    }
    let options = Options {
        every_s: every(DAY + 1),
        ..Options::default()
    };
    let said = problems(check(
        &[with(new("Lint", "./lint.sh", &[]), options)],
        &[site()],
    ));
    assert!(said[0].1.contains("86400"), "{said:?}");
}

#[test]
fn a_change_of_options_alone_is_a_change_and_only_makes_it_stricter() {
    let mut p = site();
    p.commands[0].minimum_s = every(600);
    let hide = Options {
        hidden: true,
        ..Options::default()
    };
    let s = seen(
        with(change(TOKEN, None, "Keep it private."), hide),
        p.clone(),
    );
    let before = s.before.unwrap();
    assert!(s.after.local.hidden && !before.local.hidden);
    assert_eq!(
        (before.line, before.minimum_s),
        (s.after.line, s.after.minimum_s)
    );

    let shorter = Options {
        every_s: every(60),
        ..Options::default()
    };
    let asked = with(change(TOKEN, None, "Run more often."), shorter.clone());
    let said = problems(check(&[asked], &[p]));
    assert!(said[0].1.contains("10 minutes"), "{said:?}");
    // Where there is no limit yet, any is stricter.
    let first = seen(with(change(TOKEN, None, "Not too often."), shorter), site());
    assert_eq!(first.after.minimum_s, every(60));
}

/// What an older version reads of an item is what it always was.
#[test]
fn an_item_without_options_travels_as_before() {
    let item = new("Lint", "./lint.sh", &[]);
    let sent = serde_json::to_value(&item).unwrap();
    assert!(sent.get("options").is_none(), "{sent}");
    let kept = check(&[item], &[site()]).unwrap();
    assert!(matches!(kept[0].what, What::New(_)));
    let kept = serde_json::to_value(&kept[0]).unwrap();
    assert!(kept.get("options").is_none(), "{kept}");
}
