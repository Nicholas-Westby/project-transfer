use super::*;
use crate::ignore_rules::Conditional;

#[test]
fn only_an_immediate_sibling_file_activates_a_conditional_ignore() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    for path in [
        "bin/script",
        "app/bin/debug/app",
        "app/nested/bin/script",
        "app/App.csproj",
        "app/obj/data",
        "app/bin.txt",
        "tools/bin/script",
        "tools/fake.csproj/name",
        "lib/bin",
        "lib/test.csproj",
        "app/generated.log",
        "app/nested/generated.log",
        "other/generated.log",
        "other/package.json",
        "tools/package.json",
        "tools/generated.log",
    ] {
        write(root, path, "x");
    }
    let spec = IgnoreSpec {
        // Even an ignored file counts as a marker.
        patterns: vec!["App.csproj".into(), "test.csproj".into()],
        conditional: vec![
            Conditional::new("bin/", "*.csproj"),
            Conditional::new("obj/", "*.csproj"),
            Conditional::new("*.log", "App.*"),
            Conditional::new("/tools/*.log", "package.json"),
        ],
        ..Default::default()
    };
    let m = scan(root, &Matcher::new(&spec).unwrap(), false).unwrap();
    assert_eq!(m.ignored_dirs, ["app/bin", "app/obj"]);
    let listed = |rel: &str| m.entries.iter().any(|e| e.rel == rel);
    for path in [
        "bin/script",
        "app/nested/bin/script",
        "app/bin.txt",
        "tools/bin/script",
        "lib/bin",
        "app/nested/generated.log",
        "other/generated.log",
    ] {
        assert!(listed(path), "{path}");
    }
    assert!(!listed("app/generated.log"));
    assert!(!listed("tools/generated.log"));
    assert_eq!(m.ignored_in_dir[""], 4);
    assert_eq!(m.conditions.unwrap()["app"], [0, 1, 2]);
}

#[cfg(unix)]
#[test]
fn conditions_never_follow_links_or_read_inside_a_matching_folder() {
    use std::os::unix::fs::{PermissionsExt, symlink};
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    write(root, "app/bin/no_access/out", "x");
    write(root, "app/App.csproj", "x");
    write(root, "tools/bin/script", "x");
    symlink("../app/App.csproj", root.join("tools/link.csproj")).unwrap();
    let matcher = Matcher::new(&IgnoreSpec {
        conditional: vec![Conditional::new("bin/", "*.csproj")],
        ..Default::default()
    })
    .unwrap();
    let locked = root.join("app/bin/no_access");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let result = scan(root, &matcher, false);
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    let m = result.unwrap();
    assert_eq!(m.ignored_dirs, ["app/bin"]);
    assert!(m.entries.iter().any(|e| e.rel == "tools/bin/script"));
}

#[test]
fn always_include_and_send_everything_win_over_conditions() {
    let t = tempfile::tempdir().unwrap();
    for rel in ["A.csproj", "bin/keep", "obj/tmp", "bin/half.pt-tmp"] {
        write(t.path(), rel, "x");
    }
    let mut spec = IgnoreSpec {
        always_include: vec!["bin/".into()],
        conditional: vec![
            Conditional::new("bin/", "*.csproj"),
            Conditional::new("obj/", "*.csproj"),
        ],
        ..Default::default()
    };
    let read = |s: &IgnoreSpec| scan(t.path(), &Matcher::new(s).unwrap(), false).unwrap();
    let m = read(&spec);
    assert_eq!(m.ignored_dirs, ["obj"]);
    assert!(m.entries.iter().any(|e| e.rel == "bin/keep"));
    spec.send_everything = true;
    let m = read(&spec);
    assert!(m.ignored_dirs.is_empty());
    assert!(m.entries.iter().any(|e| e.rel == "obj/tmp"));
    assert_eq!(m.leftovers.len(), 1);
}
