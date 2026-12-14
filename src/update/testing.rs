//! What the update tests stand in with: an HTTP server on the loopback
//! address in place of GitHub, so no test ever reaches it, archives laid
//! out like GitHub's, and an installer that builds nothing.

use super::{Installer, Source, Step};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Where `source` looks for the manifest and the archive, as on GitHub.
pub(crate) const MANIFEST_PATH: &str = "/contents/Cargo.toml?ref=main";
pub(crate) const ARCHIVE_PATH: &str = "/archive/refs/heads/main.tar.gz";

/// Where `server` serves the newest version.
pub(crate) fn source(server: &TestServer) -> Source {
    Source {
        manifest: server.url(MANIFEST_PATH),
        archive: server.url(ARCHIVE_PATH),
    }
}

/// A Cargo.toml like this repository's, at `version`.
pub(crate) fn manifest(version: &str) -> String {
    format!(
        "[workspace]\nmembers = [\".\", \"xtask\"]\n\n[package]\nname = \"project-transfer\"\n\
         version = \"{version}\"\n"
    )
}

/// Serves `version` both as the manifest and as a source archive.
pub(crate) fn offer(server: &TestServer, version: &str) {
    let toml = manifest(version);
    server.serve(MANIFEST_PATH, Reply::ok(toml.clone()));
    let tar = archive(&[("Cargo.toml", toml.as_bytes(), 0o644)]);
    server.serve(ARCHIVE_PATH, Reply::ok(tar));
}

/// A raw tar header, so a test can name paths the tar crate refuses to.
pub(crate) fn header(path: &str, kind: tar::EntryType, size: u64, mode: u32) -> tar::Header {
    let mut h = tar::Header::new_gnu();
    let name = &mut h.as_gnu_mut().unwrap().name;
    name[..path.len()].copy_from_slice(path.as_bytes());
    h.set_entry_type(kind);
    h.set_size(size);
    h.set_mode(mode);
    h.set_mtime(1_700_000_000);
    h.set_cksum();
    h
}

/// A tar.gz laid out like GitHub's: a pax header naming the commit, then
/// everything under one top folder.
pub(crate) fn archive(files: &[(&str, &[u8], u32)]) -> Vec<u8> {
    let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    let mut b = tar::Builder::new(gz);
    // GitHub names the commit; any 40 characters do here.
    let pax = b"52 comment=0000000000000000000000000000000000000000\n";
    let h = header(
        "pax_global_header",
        tar::EntryType::XGlobalHeader,
        52,
        0o666,
    );
    b.append(&h, &pax[..]).unwrap();
    let h = header(
        "project-transfer-main/",
        tar::EntryType::Directory,
        0,
        0o775,
    );
    b.append(&h, &[][..]).unwrap();
    for (path, body, mode) in files {
        let full = format!("project-transfer-main/{path}");
        let h = header(&full, tar::EntryType::Regular, body.len() as u64, *mode);
        b.append(&h, *body).unwrap();
    }
    b.into_inner().unwrap().finish().unwrap()
}

/// An installer that builds nothing: its build prints a line, and the
/// installer itself prints a build line and an error, then its PATH,
/// leaves `made-here` where it runs and exits with `code`.
pub(crate) fn fake_installer(code: i32) -> Installer {
    #[cfg(unix)]
    let script = format!(
        "echo '   Compiling graviola v0.4.6'; echo 'error: could not compile' >&2; \
         echo \"$PATH\"; : > made-here; exit {code}"
    );
    #[cfg(windows)]
    let script = format!(
        "echo    Compiling graviola v0.4.6& echo error: could not compile 1>&2& \
         echo %PATH%& type nul > made-here& exit {code}"
    );
    Installer {
        build: shell("echo    Compiling xtask v0.1.0"),
        install: shell(&script),
        path: None,
    }
}

/// An installer whose build fails, as when the source doesn't compile;
/// were its installer run anyway, the log would say so.
pub(crate) fn fake_broken_build() -> Installer {
    #[cfg(unix)]
    let (build, install) = (
        "echo 'error: could not compile `xtask` (bin \"xtask\")' >&2; exit 101",
        "echo installing anyway",
    );
    #[cfg(windows)]
    let (build, install) = (
        "echo error: could not compile `xtask` (bin \"xtask\") 1>&2& exit 101",
        "echo installing anyway",
    );
    Installer {
        build: shell(build),
        install: shell(install),
        path: None,
    }
}

fn shell(script: &str) -> Step {
    #[cfg(unix)]
    let (program, flag) = ("/bin/sh", "-c");
    #[cfg(windows)]
    let (program, flag) = ("cmd", "/C");
    Step {
        program: program.into(),
        args: vec![flag.into(), script.into()],
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Reply {
    pub status: u16,
    /// Header lines besides the length.
    pub headers: Vec<String>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn ok(body: impl Into<Vec<u8>>) -> Reply {
        Reply {
            status: 200,
            headers: Vec::new(),
            body: body.into(),
        }
    }

    pub fn redirect(to: String) -> Reply {
        Reply {
            status: 302,
            headers: vec![format!("Location: {to}")],
            body: Vec::new(),
        }
    }

    /// GitHub's API, once this network has used up the hour's requests.
    pub fn rate_limited() -> Reply {
        Reply {
            status: 403,
            headers: vec!["x-ratelimit-remaining: 0".into()],
            body: br#"{"message":"API rate limit exceeded"}"#.to_vec(),
        }
    }
}

type Routes = Arc<Mutex<HashMap<String, Reply>>>;
/// The Accept header each path was last asked for with.
type Accepts = Arc<Mutex<HashMap<String, String>>>;

/// Answers each request for a path it was given with that reply, and any
/// other with 404, until dropped.
pub(crate) struct TestServer {
    addr: SocketAddr,
    routes: Routes,
    accepts: Accepts,
    hits: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
}

impl TestServer {
    pub fn start() -> TestServer {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = TestServer {
            addr,
            routes: Default::default(),
            accepts: Default::default(),
            hits: Default::default(),
            stop: Default::default(),
        };
        let (routes, accepts, hits, stop) = (
            server.routes.clone(),
            server.accepts.clone(),
            server.hits.clone(),
            server.stop.clone(),
        );
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                if stop.load(Ordering::SeqCst) {
                    break;
                }
                if let Ok(s) = stream {
                    hits.fetch_add(1, Ordering::SeqCst);
                    answer(s, &routes, &accepts);
                }
            }
        });
        server
    }

    pub fn serve(&self, path: &str, reply: Reply) {
        self.routes.lock().unwrap().insert(path.to_string(), reply);
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    /// Requests answered so far.
    pub fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }

    /// The Accept header `path` was last asked for with.
    pub fn accept(&self, path: &str) -> Option<String> {
        self.accepts.lock().unwrap().get(path).cloned()
    }
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes the accept loop so it sees the flag.
        let _ = TcpStream::connect(self.addr);
    }
}

fn answer(stream: TcpStream, routes: &Routes, accepts: &Accepts) {
    let mut reader = BufReader::new(&stream);
    let mut request = String::new();
    if reader.read_line(&mut request).is_err() {
        return;
    }
    let path = request.split_whitespace().nth(1).unwrap_or("/");
    // The headers end at the first empty line.
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|n| n > 0) && line.trim() != "" {
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("accept")
        {
            let value = value.trim().to_string();
            accepts.lock().unwrap().insert(path.to_string(), value);
        }
        line.clear();
    }
    let reply = routes.lock().unwrap().get(path).cloned();
    let reply = reply.unwrap_or(Reply {
        status: 404,
        headers: Vec::new(),
        body: b"Not Found".to_vec(),
    });
    let reason = match reply.status {
        200 => "OK",
        302 => "Found",
        403 => "Forbidden",
        404 => "Not Found",
        _ => "Status",
    };
    let mut head = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
        reply.status,
        reply.body.len()
    );
    for line in &reply.headers {
        head.push_str(&format!("{line}\r\n"));
    }
    head.push_str("\r\n");
    let mut out = &stream;
    let _ = out.write_all(head.as_bytes());
    let _ = out.write_all(&reply.body);
    let _ = out.flush();
}
