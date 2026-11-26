//! What the update tests stand in with: an HTTP server on the loopback
//! address in place of GitHub, so no test ever reaches it, archives laid
//! out like GitHub's, and an installer that builds nothing.

use super::{Installer, Source, Step};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Where `server` serves the newest version, laid out as on GitHub.
pub(crate) fn source(server: &TestServer) -> Source {
    Source {
        manifest: server.url("/raw/main/Cargo.toml"),
        archive: server.url("/archive/refs/heads/main.tar.gz"),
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
    server.serve("/raw/main/Cargo.toml", Reply::ok(toml.clone()));
    let tar = archive(&[("Cargo.toml", toml.as_bytes(), 0o644)]);
    server.serve("/archive/refs/heads/main.tar.gz", Reply::ok(tar));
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
        "echo '   Compiling ring v0.17.14'; echo 'error: could not compile' >&2; \
         echo \"$PATH\"; : > made-here; exit {code}"
    );
    #[cfg(windows)]
    let script = format!(
        "echo    Compiling ring v0.17.14& echo error: could not compile 1>&2& \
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
    pub location: Option<String>,
    pub body: Vec<u8>,
}

impl Reply {
    pub fn ok(body: impl Into<Vec<u8>>) -> Reply {
        Reply {
            status: 200,
            location: None,
            body: body.into(),
        }
    }

    pub fn redirect(to: String) -> Reply {
        Reply {
            status: 302,
            location: Some(to),
            body: Vec::new(),
        }
    }
}

type Routes = Arc<Mutex<HashMap<String, Reply>>>;

/// Answers each request for a path it was given with that reply, and any
/// other with 404, until dropped.
pub(crate) struct TestServer {
    addr: SocketAddr,
    routes: Routes,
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
            hits: Default::default(),
            stop: Default::default(),
        };
        let (routes, hits, stop) = (
            server.routes.clone(),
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
                    answer(s, &routes);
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
}

impl Drop for TestServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wakes the accept loop so it sees the flag.
        let _ = TcpStream::connect(self.addr);
    }
}

fn answer(stream: TcpStream, routes: &Routes) {
    let mut reader = BufReader::new(&stream);
    let mut request = String::new();
    if reader.read_line(&mut request).is_err() {
        return;
    }
    // The headers end at the first empty line.
    let mut line = String::new();
    while reader.read_line(&mut line).is_ok_and(|n| n > 0) && line.trim() != "" {
        line.clear();
    }
    let path = request.split_whitespace().nth(1).unwrap_or("/");
    let reply = routes.lock().unwrap().get(path).cloned();
    let reply = reply.unwrap_or(Reply {
        status: 404,
        location: None,
        body: b"Not Found".to_vec(),
    });
    let reason = match reply.status {
        200 => "OK",
        302 => "Found",
        404 => "Not Found",
        _ => "Status",
    };
    let mut head = format!(
        "HTTP/1.1 {} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n",
        reply.status,
        reply.body.len()
    );
    if let Some(to) = &reply.location {
        head.push_str(&format!("Location: {to}\r\n"));
    }
    head.push_str("\r\n");
    let mut out = &stream;
    let _ = out.write_all(head.as_bytes());
    let _ = out.write_all(&reply.body);
    let _ = out.flush();
}
