use super::*;

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

#[test]
fn versions_compare_as_numbers() {
    assert!(v("0.1.10") > v("0.1.9"));
    assert!(v("1.0.0") > v("0.99.99"));
    assert!(v("0.2.0") > v("0.1.200"));
    assert_eq!(v("0.1.94"), Version(0, 1, 94));
    assert_eq!(v("0.1.94").to_string(), "0.1.94");
    for bad in [
        "0.1",
        "a.b.c",
        "1.2.3.4.5",
        "",
        "0.1.-1",
        " 0.1.2",
        "0.1.2-beta",
    ] {
        assert_eq!(Version::parse(bad), None, "{bad}");
    }
}

#[test]
fn this_copys_version_is_the_crates() {
    assert_eq!(
        Version::this().to_string(),
        env!("CARGO_PKG_VERSION"),
        "the version bump must keep three numbers"
    );
}

#[test]
fn the_package_version_is_read_past_other_tables() {
    let toml = "[workspace]\nmembers = [\".\", \"xtask\"]\n\n[profile.dev]\n\
                debug = \"line-tables-only\"\n\n[package]\nname = \"project-transfer\"\n\
                version = \"0.1.95\"\nedition = \"2024\"\n\n[dependencies]\nversion = \"9.9.9\"\n";
    assert_eq!(package_version(toml).as_deref(), Some("0.1.95"));
    assert_eq!(
        package_version("[dependencies]\nversion = \"9.9.9\"\n"),
        None
    );
    assert_eq!(package_version("<html>Sign in to the network</html>"), None);
    // A checkout with Windows line ends.
    assert_eq!(
        package_version("[package]\r\nversion = \"1.2.3\"\r\n").as_deref(),
        Some("1.2.3")
    );
}

#[test]
fn github_sources_point_at_the_api_and_the_archive() {
    let s = Source::github(
        "https://github.com/Nicholas-Westby/project-transfer",
        "main",
    )
    .unwrap();
    assert_eq!(
        s.manifest,
        "https://api.github.com/repos/Nicholas-Westby/project-transfer/contents/Cargo.toml?ref=main"
    );
    assert_eq!(
        s.archive,
        "https://github.com/Nicholas-Westby/project-transfer/archive/refs/heads/main.tar.gz"
    );
    for same in ["https://github.com/a/b/", "https://github.com/a/b.git"] {
        let s = Source::github(same, "dev").unwrap();
        assert_eq!(
            s.manifest,
            "https://api.github.com/repos/a/b/contents/Cargo.toml?ref=dev"
        );
        assert_eq!(
            s.archive,
            "https://github.com/a/b/archive/refs/heads/dev.tar.gz"
        );
    }
    for other in [
        "https://gitlab.com/a/b",
        "https://github.com/a",
        "https://github.com/a/b/c",
        "http://github.com/a/b",
        "",
    ] {
        assert_eq!(Source::github(other, "main"), None, "{other}");
    }
}

#[test]
fn test_builds_never_check_github() {
    // Only `cargo xtask install` builds with PROJECT_TRANSFER_INSTALLED; a
    // test build that had it would reach GitHub.
    assert!(matches!(Updates::for_this_copy(), Updates::Off));
}

#[test]
fn downloads_avoid_a_linux_tmp_kept_in_memory() {
    let temp = || PathBuf::from("/tmp");
    assert_eq!(
        pick_scratch(true, false, true, temp()),
        Path::new("/var/tmp")
    );
    assert_eq!(
        pick_scratch(true, true, true, "/big".into()),
        Path::new("/big")
    );
    assert_eq!(pick_scratch(true, false, false, temp()), Path::new("/tmp"));
    assert_eq!(
        pick_scratch(false, false, true, "/T".into()),
        Path::new("/T")
    );
}
