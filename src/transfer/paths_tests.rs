use super::*;

#[test]
fn bad_rels_are_refused() {
    for rel in [
        "", "/a", "\\a", "C:", "c:/x", "C:x", "a/../b", "..", "./a", "a/./b", "a//b", "a/", "a\0b",
        "a\\..\\b", "..\\x", "a\\b", "dir/x\\y",
    ] {
        assert!(validate_rel(rel).is_err(), "{rel:?} should be refused");
    }
    for rel in ["a", "a/b.txt", ".git/config", "a..b", "a b/c"] {
        assert!(validate_rel(rel).is_ok(), "{rel:?} should pass");
    }
    // Names Windows can't hold: one ending in a dot, and one with a colon,
    // which it reads as a stream of file `ab`.
    for rel in ["...", "ab:c"] {
        assert_eq!(validate_rel(rel).is_ok(), !cfg!(windows), "{rel:?}");
    }
}

#[test]
fn bad_names_are_refused() {
    for n in ["", ".", "..", "a/b", "a\\b", "C:", "a\0"] {
        assert!(validate_name(n).is_err(), "{n:?}");
    }
    assert!(validate_name("My project").is_ok());
}

#[test]
fn only_a_name_like_a_short_name_is_looked_up() {
    for part in [
        "LONGFI~1.TXT",
        "GIT~1",
        "NODE_M~1",
        "__PYCA~1",
        "__PYC~12",
        "ab~3.c",
        "~1",
    ] {
        assert!(short_shaped(part), "{part}");
    }
    // An editor's backup, a long name, a long extension, a second dot, a
    // letter after the tilde and one that isn't ASCII.
    for part in [
        "notes.txt~",
        "notes~",
        "longfilename~1.txt",
        "LONGFI~1.TEXT",
        "a.b~1.txt",
        "LONG~A.TXT",
        "caf\u{e9}~1",
        "main.rs",
        "~",
    ] {
        assert!(!short_shaped(part), "{part}");
    }
}

#[test]
fn a_name_its_folder_lists_is_its_own() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join("LONGFI~1.TXT"), "x").unwrap();
    std::fs::create_dir(d.path().join("NODE_M~1")).unwrap();
    assert!(!reaches_another(d.path(), "LONGFI~1.TXT").unwrap());
    // Nothing by that name: a new file takes it for its own.
    assert!(!reaches_another(d.path(), "OTHERF~1.TXT").unwrap());
    assert!(safe_join(d.path(), "LONGFI~1.TXT").is_ok());
    assert!(safe_join(d.path(), "NODE_M~1/new.js").is_ok());
    assert!(safe_join(d.path(), "MISSIN~1/new.js").is_ok());
}

/// Where the disk keeps short names, which a Windows system disk does
/// unless they were turned off: then this checks nothing, and says so.
#[cfg(windows)]
#[test]
fn a_short_name_for_another_file_or_folder_is_refused() {
    let d = tempfile::tempdir().unwrap();
    let root = d.path();
    std::fs::write(root.join("longfilename-original.txt"), "mine").unwrap();
    std::fs::create_dir(root.join("node_modules")).unwrap();
    if std::fs::symlink_metadata(root.join("LONGFI~1.TXT")).is_err() {
        eprintln!("this disk keeps no short names: nothing to check");
        return;
    }
    for rel in [
        "LONGFI~1.TXT",
        "longfi~1.txt",
        "NODE_M~1/index.js",
        "NODE_M~1",
    ] {
        let refused = safe_join(root, rel).unwrap_err().to_string();
        assert!(
            refused.contains("is a short name this disk keeps"),
            "{rel}: {refused}"
        );
    }
    assert!(safe_join(root, "longfilename-original.txt").is_ok());
    assert!(safe_join(root, "node_modules/index.js").is_ok());
    // A file really called so is its own, beside the long one.
    std::fs::write(root.join("OTHERF~1.TXT"), "x").unwrap();
    assert!(safe_join(root, "OTHERF~1.TXT").is_ok());
}
