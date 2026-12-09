//! Who the control API answers: a program on this computer that read the
//! token from this user's data home. Never a web page, which can make a
//! browser call any address but can't read that file.

use super::http::{Reply, Request};
use crate::store::write_atomic_private;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tracing::warn;

/// In the data home, for other programs: where the API is and its token.
pub const FILE: &str = "control-api.json";

/// Half the hex digits of a token: 256 bits, far past guessing.
const TOKEN_BYTES: usize = 32;

pub struct Access {
    pub token: String,
    pub port: u16,
    /// `FILE` in the data home, for telling a program where the token is.
    pub file: PathBuf,
    /// When this computer's user was last told of a call without the token.
    pub told_at: Mutex<Option<Instant>>,
}

/// How long the user isn't told again of calls without the token.
const TELL_EVERY: Duration = Duration::from_secs(60);

/// What `FILE` holds.
#[derive(Serialize)]
struct Shown {
    url: String,
    token: String,
}

/// Where the API listens, as programs on this computer reach it.
pub fn url(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

impl Access {
    /// Writes `FILE` in `home` for the API now at `port`, with a token
    /// made for this start. One that lasted longer would still open the
    /// API after a program sent it to whatever answered at an address the
    /// API had left.
    pub fn at(home: &Path, port: u16) -> anyhow::Result<Access> {
        let file = home.join(FILE);
        let token = new_token();
        let shown = Shown {
            url: url(port),
            token: token.clone(),
        };
        let mut json = serde_json::to_vec_pretty(&shown)?;
        json.push(b'\n');
        write_atomic_private(&file, &json)?;
        Ok(Access {
            token,
            port,
            file,
            told_at: Mutex::default(),
        })
    }

    /// Whether to tell this computer's user of a call without the token:
    /// once in a while. Anything on this computer can make such calls, as
    /// often as it likes, and each would be a line among the user's own.
    pub fn worth_telling(&self, now: Instant) -> bool {
        let mut told_at = self.told_at.lock().unwrap_or_else(|e| e.into_inner());
        let lately = told_at.is_some_and(|at| now.saturating_duration_since(at) < TELL_EVERY);
        if !lately {
            *told_at = Some(now);
        }
        !lately
    }

    /// Why `req` is turned away before any route sees it, if it is.
    /// `token` is whether the route needs one.
    pub fn check(&self, req: &Request, token: bool) -> Result<(), Reply> {
        let here = url(self.port);
        // A page elsewhere reaches this port under a name of its own, by
        // pointing that name here. Answering only to this computer's own
        // names keeps a browser from treating the answer as that page's.
        let host = req.header("host").unwrap_or_default().to_ascii_lowercase();
        let names = [
            format!("127.0.0.1:{}", self.port),
            format!("localhost:{}", self.port),
        ];
        if !names.contains(&host) {
            return Err(Reply::error(
                403,
                format!("Call the control API at {here}, from this computer."),
            ));
        }
        // Browsers say which page a script's call comes from; programs
        // don't send this header.
        if req.header("origin").is_some() {
            return Err(Reply::error(
                403,
                "The control API doesn't answer web pages. Call it from a program on this \
                 computer.",
            ));
        }
        if !token {
            return Ok(());
        }
        let sent = req.header("authorization").unwrap_or_default();
        let (scheme, value) = sent.split_once(' ').unwrap_or_default();
        if scheme.eq_ignore_ascii_case("bearer") && same(value.trim(), &self.token) {
            return Ok(());
        }
        Err(Reply::error(
            401,
            format!(
                "The control API needs its token, sent as an `Authorization: Bearer <token>` \
                 header. Read the token from {}: it changes each time Project Transfer \
                 starts.",
                self.file.display()
            ),
        ))
    }
}

/// Takes `FILE` out of `home` once nothing answers at the address in it,
/// so no program sends the token to whatever listens there next.
pub fn forget(home: &Path) {
    let file = home.join(FILE);
    match std::fs::remove_file(&file) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => warn!("could not remove {}: {e}", file.display()),
    }
}

pub fn new_token() -> String {
    let bytes: [u8; TOKEN_BYTES] = rand::random();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Whether two tokens match, taking as long whichever byte differs, so the
/// time an answer takes tells nothing about the token.
pub fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut differs = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        differs |= usize::from(x ^ y);
    }
    differs == 0
}

#[cfg(test)]
#[path = "access_tests.rs"]
mod tests;
