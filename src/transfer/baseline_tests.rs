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
    let both: Baseline = expected(&src, &spec, &skipped)
        .unwrap()
        .into_iter()
        .collect();
    assert!(both.holds("src/main.rs", 3, 7));
    assert!(!both.holds("node_modules/x.js", 1, 7));
    assert!(!both.holds("CON.txt", 1, 7));
    // At another size or time it is another file.
    assert!(!both.holds("src/main.rs", 3, 8));
}
