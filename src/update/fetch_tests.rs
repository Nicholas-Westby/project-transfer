use super::*;
use crate::update::testing::{
    ARCHIVE_PATH, MANIFEST_PATH, Reply, TestServer, archive, header, source,
};

const MANIFEST: &str = "[workspace]\nmembers = [\".\", \"xtask\"]\n\n[package]\n\
                        name = \"project-transfer\"\nversion = \"0.1.95\"\n";

fn serve_archive(server: &TestServer, bytes: Vec<u8>) {
    server.serve(ARCHIVE_PATH, Reply::ok(bytes));
}

fn error(r: anyhow::Result<Version>) -> String {
    format!("{:#}", r.expect_err("expected an error"))
}

#[test]
fn latest_reads_the_served_manifest() {
    let server = TestServer::start();
    server.serve(MANIFEST_PATH, Reply::ok(MANIFEST));
    assert_eq!(latest(&source(&server)).unwrap(), Version(0, 1, 95));
    assert_eq!(server.hits(), 1);
    // Asked for anything else, GitHub's API sends JSON about the file.
    assert_eq!(server.accept(MANIFEST_PATH).as_deref(), Some(RAW));
}

#[test]
fn latest_explains_a_missing_page() {
    let server = TestServer::start();
    let e = error(latest(&source(&server)));
    assert!(e.contains("404"), "{e}");
}

#[test]
fn latest_says_when_github_has_answered_enough_for_the_hour() {
    let server = TestServer::start();
    server.serve(MANIFEST_PATH, Reply::rate_limited());
    let e = error(latest(&source(&server)));
    assert!(
        e.contains("used them up. Try again within the hour."),
        "{e}"
    );
}

#[test]
fn latest_explains_a_page_without_a_version() {
    let server = TestServer::start();
    server.serve(MANIFEST_PATH, Reply::ok("<html>Sign in</html>"));
    let e = error(latest(&source(&server)));
    assert!(e.contains("no version"), "{e}");
}

#[test]
fn latest_explains_an_unreachable_server() {
    // A port nothing listens on any more.
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let gone = Source {
        manifest: format!("http://127.0.0.1:{port}/Cargo.toml"),
        archive: format!("http://127.0.0.1:{port}/main.tar.gz"),
    };
    let e = error(latest(&gone));
    assert!(e.starts_with("Could not reach 127.0.0.1"), "{e}");
    assert!(e.contains("Check the internet connection"), "{e}");
}

#[test]
fn download_strips_the_top_folder() {
    let server = TestServer::start();
    serve_archive(
        &server,
        archive(&[
            ("Cargo.toml", MANIFEST.as_bytes(), 0o644),
            ("src/main.rs", b"fn main() {}\n", 0o644),
            ("install", b"#!/bin/sh\n", 0o755),
        ]),
    );
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        download(&source(&server), dir.path()).unwrap(),
        Version(0, 1, 95)
    );
    let read = |p: &str| std::fs::read_to_string(dir.path().join(p)).unwrap();
    assert_eq!(read("src/main.rs"), "fn main() {}\n");
    assert!(read("Cargo.toml").contains("0.1.95"));
    assert!(!dir.path().join("project-transfer-main").exists());
    assert!(!dir.path().join("pax_global_header").exists());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &str| {
            let meta = std::fs::metadata(dir.path().join(p)).unwrap();
            meta.permissions().mode() & 0o111
        };
        assert_ne!(mode("install"), 0, "install stays runnable");
        assert_eq!(mode("src/main.rs"), 0);
    }
}

#[test]
fn download_follows_a_redirect() {
    // GitHub sends archive requests on to codeload.github.com.
    let server = TestServer::start();
    let to = server.url("/codeload/tar.gz/refs/heads/main");
    server.serve(ARCHIVE_PATH, Reply::redirect(to));
    let bytes = archive(&[("Cargo.toml", MANIFEST.as_bytes(), 0o644)]);
    server.serve("/codeload/tar.gz/refs/heads/main", Reply::ok(bytes));
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        download(&source(&server), dir.path()).unwrap(),
        Version(0, 1, 95)
    );
}

#[test]
fn download_refuses_paths_outside_and_links() {
    let bad = [
        (
            "project-transfer-main/../../evil.txt",
            tar::EntryType::Regular,
        ),
        ("/tmp/project-transfer-evil.txt", tar::EntryType::Regular),
        ("project-transfer-main/escape", tar::EntryType::Symlink),
        ("project-transfer-main/hard", tar::EntryType::Link),
    ];
    for (path, kind) in bad {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        let mut b = tar::Builder::new(gz);
        let mut h = header(path, kind, 4, 0o644);
        if kind != tar::EntryType::Regular {
            h.set_size(0);
            h.set_link_name("../../../etc").unwrap();
            h.set_cksum();
            b.append(&h, &[][..]).unwrap();
        } else {
            b.append(&h, &b"evil"[..]).unwrap();
        }
        let server = TestServer::start();
        serve_archive(&server, b.into_inner().unwrap().finish().unwrap());
        let dir = tempfile::tempdir().unwrap();
        let into = dir.path().join("a/b");
        std::fs::create_dir_all(&into).unwrap();
        let e = error(download(&source(&server), &into));
        assert!(e.contains("Could not unpack"), "{path}: {e}");
        assert!(!dir.path().join("evil.txt").exists(), "{path}");
        assert!(!Path::new("/tmp/project-transfer-evil.txt").exists());
        assert!(!into.join("escape").exists() && !into.join("hard").exists());
    }
}

#[test]
fn download_stops_at_the_size_caps() {
    let server = TestServer::start();
    // Noise doesn't compress, so the download itself is big.
    let noise: Vec<u8> = (0..20_000u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
        .collect();
    serve_archive(&server, archive(&[("Cargo.toml", &noise, 0o644)]));
    let dir = tempfile::tempdir().unwrap();
    let small = Caps {
        archive: 1_000,
        unpacked: 1 << 20,
    };
    let e = error(download_with(&source(&server), dir.path(), small));
    assert!(e.contains("larger than"), "{e}");

    // Zeros compress to almost nothing but unpack to a lot.
    let zeros = vec![0u8; 200_000];
    serve_archive(&server, archive(&[("Cargo.toml", &zeros, 0o644)]));
    let dir = tempfile::tempdir().unwrap();
    let small = Caps {
        archive: 1 << 20,
        unpacked: 50_000,
    };
    let e = error(download_with(&source(&server), dir.path(), small));
    assert!(e.contains("larger than"), "{e}");
}

#[test]
fn download_needs_a_cargo_toml_at_the_top() {
    let server = TestServer::start();
    serve_archive(&server, archive(&[("README.md", b"# hi\n", 0o644)]));
    let dir = tempfile::tempdir().unwrap();
    let e = error(download(&source(&server), dir.path()));
    assert!(e.contains("Cargo.toml"), "{e}");
}
