use super::*;
use crate::ignore_rules::IgnoreSpec;
use crate::manifest::Entry;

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
