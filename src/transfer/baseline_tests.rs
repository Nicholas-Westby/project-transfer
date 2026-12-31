use super::*;
use crate::ignore_rules::IgnoreSpec;
use crate::manifest::{Entry, Plan};

fn file(rel: &str, size: u64, mtime_ms: i64) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::File {
            size,
            mtime_ms,
            exec: false,
        },
    }
}

#[test]
fn a_fingerprint_is_the_same_on_every_computer_and_version() {
    // The other computer, or an older copy of the app, worked out the
    // baseline it compares with: a different value here stops removals
    // being inferred between them.
    assert_eq!(
        fingerprint("src/main.rs", 12, 1_700_000_000_000),
        0x9f37_8587_e1c0_6f63
    );
}

#[test]
fn the_baseline_leaves_out_what_the_destination_never_gets() {
    let src = Manifest {
        entries: vec![
            Entry {
                rel: "src".into(),
                kind: Kind::Dir,
            },
            file("src/main.rs", 3, 7),
            file("node_modules/x.js", 1, 7),
            file("CON.txt", 1, 7),
        ],
        ..Default::default()
    };
    // "Send everything" brings node_modules along, yet a sync never counts
    // it; Windows can't hold CON.txt.
    let spec = IgnoreSpec {
        patterns: vec!["node_modules/".into()],
        send_everything: true,
        ..Default::default()
    };
    let skipped = [("CON.txt".to_string(), "Windows can't hold it.".to_string())];
    let usual = Matcher::new(&spec).unwrap().usual();
    let both: Baseline = expected(&src, usual.as_ref(), &skipped)
        .into_iter()
        .collect();
    assert!(both.holds("src/main.rs", 3, 7));
    assert!(!both.holds("node_modules/x.js", 1, 7));
    assert!(!both.holds("CON.txt", 1, 7));
    // At another size or time it is another file.
    assert!(!both.holds("src/main.rs", 3, 8));
}

#[test]
fn a_file_left_as_it_was_keeps_what_both_held_before() {
    let new = |rel: &str| fingerprint(rel, 2, 200);
    let old = |rel: &str| fingerprint(rel, 1, 100);
    let f = FolderPreview {
        plan: crate::manifest::Plan {
            changes: vec![
                Change::Update {
                    entry: file("a.md", 2, 200),
                    dest_newer: false,
                },
                Change::Update {
                    entry: file("b.md", 2, 200),
                    dest_newer: false,
                },
                Change::Update {
                    entry: file("c.md", 2, 200),
                    dest_newer: false,
                },
                Change::RemoveDir {
                    rel: "old".into(),
                    files: 1,
                    ignored: 0,
                },
            ],
            needs_hash: vec![],
        },
        baseline: vec![new("a.md"), new("b.md"), new("c.md")].into(),
        unticked: ["a.md".to_string()].into(),
        before: vec![
            ("a.md".to_string(), old("a.md")),
            ("c.md".to_string(), old("c.md")),
            ("old/x.md".to_string(), old("old/x.md")),
        ]
        .into(),
        ..Default::default()
    };
    // a.md was unticked and c.md failed: each is as it was before. Removing
    // the folder failed, so what was inside it is too.
    let failed = HashSet::from(["c.md", "old"]);
    let mut got = settled(&f, &failed);
    got.sort_unstable();
    let mut want = vec![new("b.md"), old("a.md"), old("c.md"), old("old/x.md")];
    want.sort_unstable();
    assert_eq!(got, want);
    // Nothing unticked or failed: the baseline as the preview worked it out.
    let all = FolderPreview {
        unticked: Default::default(),
        ..f
    };
    assert_eq!(settled(&all, &HashSet::new()), all.baseline.to_vec());
}

/// A push that broke off with four of its lines on their way.
#[test]
fn what_was_on_its_way_is_held_apart() {
    let new = |rel: &str| fingerprint(rel, 2, 200);
    let old = |rel: &str| fingerprint(rel, 1, 100);
    let changes = vec![
        Change::Update {
            entry: file("a.md", 2, 200),
            dest_newer: false,
        },
        Change::Add(file("b.md", 2, 200)),
        Change::RemoveFile("c.md".into()),
        Change::RemoveDir {
            rel: "old".into(),
            files: 2,
            ignored: 0,
        },
        Change::RemoveFile("later.md".into()),
    ];
    let had = ["a.md", "c.md", "old/x.md", "old/y.md", "later.md"];
    let f = FolderPreview {
        plan: crate::manifest::Plan {
            changes,
            needs_hash: vec![],
        },
        baseline: vec![new("a.md"), new("b.md"), new("same.md")].into(),
        before: had.map(|rel| (rel.to_string(), old(rel))).to_vec().into(),
        ..Default::default()
    };
    let unsure = HashSet::from(["a.md", "b.md", "c.md", "old"]);
    let failed = unsure.iter().copied().chain(["later.md"]).collect();
    let mut held = settled(&f, &failed);
    // One of them changed between the preview and its turn.
    let sent = HashMap::from([("b.md".to_string(), fingerprint("b.md", 3, 300))]);
    let mut apart = underway(&mut held, &f, &unsure, &sent);
    let mut want = vec![new("a.md"), sent["b.md"]];
    want.extend(had[..4].iter().map(|rel| old(rel)));
    apart.sort_unstable();
    want.sort_unstable();
    assert_eq!(apart, want);
    held.sort_unstable();
    let mut want = vec![new("same.md"), old("later.md")];
    want.sort_unstable();
    assert_eq!(held, want);
    assert!(underway(&mut held, &f, &HashSet::new(), &sent).is_empty());
}

fn runs(rel: &str, size: u64) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::File {
            size,
            mtime_ms: 7,
            exec: true,
        },
    }
}

/// Which files are programs is on record beside the files, and both computers
/// work it out alike.
#[test]
fn a_record_tells_programs_from_other_files() {
    assert_eq!(program_fingerprint("run.sh"), 0xec5e_c5c9_1c0a_847d);
    let src = Manifest {
        entries: vec![file("plan.md", 1, 7), runs("run.sh", 2)],
        ..Default::default()
    };
    let both: Baseline = expected(&src, None, &[]).into_iter().collect();
    assert!(both.program_of("run.sh").is_some());
    assert!(both.program_of("plan.md").is_none());
    assert_eq!(both.files(), 2, "none counts twice");
    let known = both.fingerprint_of("run.sh", 2, 7);
    assert_eq!(known, print_of(&file("run.sh", 2, 7)), "as it always was");
}

/// One that is left as it was, or whose transfer broke off, tells no more of
/// that than of the rest of it.
#[test]
fn a_program_left_as_it_was_stays_one_on_record() {
    let was = file("run.sh", 1, 7);
    let update = |entry| Change::Update {
        entry,
        dest_newer: false,
    };
    let f = |now: Entry, was: Entry| FolderPreview {
        plan: Plan {
            changes: vec![update(now.clone())],
            ..Default::default()
        },
        baseline: prints_of(&now).collect(),
        before: prints_of(&was).map(|p| ("run.sh".to_owned(), p)).collect(),
        ..Default::default()
    };
    let sorted = |all: Vec<u64>| all.into_iter().collect::<std::collections::BTreeSet<_>>();
    let of = |e: &Entry| sorted(prints_of(e).collect());
    let failed = HashSet::from(["run.sh"]);
    for (now, was) in [(runs("run.sh", 1), was.clone()), (was, runs("run.sh", 1))] {
        let f = f(now.clone(), was.clone());
        assert_eq!(sorted(settled(&f, &HashSet::new())), of(&now));
        assert_eq!(sorted(settled(&f, &failed)), of(&was));
        let mut held = settled(&f, &HashSet::new());
        let unsure = underway(&mut held, &f, &failed, &HashMap::new());
        assert!(held.is_empty());
        assert_eq!(sorted(unsure), &of(&now) | &of(&was));
    }
}

fn link(rel: &str, target: &str) -> Entry {
    Entry {
        rel: rel.into(),
        kind: Kind::Symlink {
            target: target.into(),
        },
    }
}

#[test]
fn a_link_s_fingerprint_is_its_own_and_the_same_everywhere() {
    // The other computer may be the one that keeps the record.
    assert_eq!(
        link_fingerprint("current", "releases/v2"),
        0xffcd_4424_29f9_14a5
    );
    // Never a file's of that path: a version that keeps no links looks
    // its files up among these.
    assert_ne!(
        link_fingerprint("current", ""),
        fingerprint("current", 0, 0)
    );
    // Where the path ends and the target begins is part of it.
    assert_ne!(link_fingerprint("ab", "c"), link_fingerprint("a", "bc"));
}

#[test]
fn the_baseline_holds_the_links_that_arrive() {
    let src = Manifest {
        entries: vec![
            link("current", "releases/v2"),
            link("node_modules/.bin/x", "../x/cli.js"),
            link("CON", "current"),
        ],
        ..Default::default()
    };
    let spec = IgnoreSpec {
        patterns: vec!["node_modules/".into()],
        send_everything: true,
        ..Default::default()
    };
    let skipped = [("CON".to_string(), "Windows can't hold it.".to_string())];
    let usual = Matcher::new(&spec).unwrap().usual();
    let both: Baseline = expected(&src, usual.as_ref(), &skipped)
        .into_iter()
        .collect();
    assert!(both.link_fingerprint_of("current", "releases/v2").is_some());
    // Pointing elsewhere it is another link.
    assert!(both.link_fingerprint_of("current", "releases/v1").is_none());
    // As for files: not what only "Send everything" moves, nor a name
    // the destination can't hold.
    let bin = both.link_fingerprint_of("node_modules/.bin/x", "../x/cli.js");
    assert!(bin.is_none());
    assert!(both.link_fingerprint_of("CON", "current").is_none());
}

#[test]
fn a_link_left_as_it_was_keeps_what_both_held_before() {
    let new = |rel: &str| link_fingerprint(rel, "new");
    let old = |rel: &str| link_fingerprint(rel, "old");
    let replace = |rel: &str| Change::Replace {
        entry: link(rel, "new"),
    };
    let f = FolderPreview {
        plan: crate::manifest::Plan {
            changes: vec![
                replace("a"),
                replace("b"),
                replace("c"),
                Change::Add(link("d", "new")),
            ],
            needs_hash: vec![],
        },
        baseline: vec![new("a"), new("b"), new("c"), new("d")].into(),
        unticked: ["a".to_string()].into(),
        before: vec![("a".to_string(), old("a")), ("c".to_string(), old("c"))].into(),
        ..Default::default()
    };
    // a was unticked, and c and d failed: each is as it was before, and
    // d was never here.
    let failed = HashSet::from(["c", "d"]);
    let mut got = settled(&f, &failed);
    got.sort_unstable();
    let mut want = vec![new("b"), old("a"), old("c")];
    want.sort_unstable();
    assert_eq!(got, want);
}
