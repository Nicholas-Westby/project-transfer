use super::*;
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
        always_include: vec![],
        send_everything: true,
    };
    let skipped = [("CON.txt".to_string(), "Windows can't hold it.".to_string())];
    let usual = usual(&spec).unwrap();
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
