//! Asking the source for its newest version, and downloading that version's
//! source. Everything here blocks; the core calls it off the runtime.

use super::{Source, Version, package_version};
use anyhow::{Context, anyhow, bail};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

/// Sent with every request, so GitHub can tell these apart from a browser.
const USER_AGENT: &str = concat!("project-transfer/", env!("CARGO_PKG_VERSION"));
/// How the manifest is asked for: GitHub's API then sends the file itself,
/// where it would otherwise describe it in JSON.
pub(crate) const RAW: &str = "application/vnd.github.raw+json";
/// Anything, as for the archive.
const ANY: &str = "*/*";
const CONNECT: Duration = Duration::from_secs(15);
const CHECK_TIME: Duration = Duration::from_secs(30);
/// Generous for a few megabytes, even on a slow connection.
const DOWNLOAD_TIME: Duration = Duration::from_secs(600);
/// A Cargo.toml is a few kilobytes.
const MANIFEST_CAP: u64 = 64 * 1024;
/// The source packs to a few megabytes; the caps leave room to grow and
/// stop a download that would fill the disk.
const CAPS: Caps = Caps {
    archive: 64 << 20,
    unpacked: 256 << 20,
};

#[derive(Clone, Copy, Debug)]
pub(super) struct Caps {
    pub archive: u64,
    pub unpacked: u64,
}

/// The newest version the source offers.
pub fn latest(source: &Source) -> anyhow::Result<Version> {
    let host = host(&source.manifest);
    let text = get(&source.manifest, RAW, CHECK_TIME)?
        .into_with_config()
        .limit(MANIFEST_CAP)
        .lossy_utf8(true)
        .read_to_string()
        .map_err(|e| anyhow!("Could not read what {host} sent ({e}). Try again later."))?;
    let Some(version) = package_version(&text) else {
        bail!("{host} sent a Cargo.toml with no version this copy can read.");
    };
    Version::parse(&version).with_context(|| {
        format!("{host} says the newest version is {version}, which this copy can't read.")
    })
}

/// Downloads the newest source into the empty folder `into`, without the
/// archive's top folder, and returns its version.
pub fn download(source: &Source, into: &Path) -> anyhow::Result<Version> {
    download_with(source, into, CAPS)
}

pub(super) fn download_with(source: &Source, into: &Path, caps: Caps) -> anyhow::Result<Version> {
    let body = get(&source.archive, ANY, DOWNLOAD_TIME)?;
    let packed = Capped::new(body.into_reader(), caps.archive, "the download");
    let gz = flate2::read::GzDecoder::new(packed);
    let unpacked = Capped::new(gz, caps.unpacked, "the unpacked source");
    unpack(unpacked, into).context("Could not unpack the download")?;
    let toml = std::fs::read_to_string(into.join("Cargo.toml"))
        .context("The download has no Cargo.toml at its top, so it isn't this app's source")?;
    package_version(&toml)
        .and_then(|v| Version::parse(&v))
        .context("The download's Cargo.toml has no version this copy can read")
}

fn get(url: &str, accept: &str, total: Duration) -> anyhow::Result<ureq::Body> {
    let host = host(url);
    // ureq has no crypto of its own here and panics unless it is handed some.
    // This asks for the post-quantum key exchange first, as computers do of
    // each other (`net::tls`), but takes a classical one too: GitHub's
    // servers know no other yet.
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(Arc::new(rustls_graviola::default_provider()))
        .build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_connect(Some(CONNECT))
        .timeout_global(Some(total))
        .http_status_as_error(false)
        .user_agent(USER_AGENT)
        .build()
        .into();
    let response = agent
        .get(url)
        .header("Accept", accept)
        .call()
        .map_err(|e| {
            anyhow!("Could not reach {host} ({e}). Check the internet connection and try again.")
        })?;
    let status = response.status();
    if status.is_success() {
        return Ok(response.into_body());
    }
    // GitHub's API refuses a network that has used up the hour's requests
    // with a 403 or 429, which tells someone reading Settings nothing. This
    // header sets that refusal apart from the others.
    let left = response.headers().get("x-ratelimit-remaining");
    if left.is_some_and(|n| n == "0") {
        bail!(
            "GitHub answers only so many requests an hour from each network, and this one \
             has used them up. Try again within the hour."
        );
    }
    bail!("{host} answered {status}. Try again later.");
}

/// The `host[:port]` of a URL, for messages.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    rest.split('/').next().unwrap_or(rest)
}

/// Writes each plain file and folder of a tar stream under `into`, without
/// its first path part, refusing anything that would land elsewhere.
fn unpack(stream: impl Read, into: &Path) -> io::Result<()> {
    let mut archive = tar::Archive::new(stream);
    for entry in archive.entries()? {
        let mut entry = entry?;
        let kind = entry.header().entry_type();
        let path = entry.path()?.into_owned();
        let dest = match kind {
            // GitHub's names the commit; nothing to write.
            tar::EntryType::XGlobalHeader | tar::EntryType::XHeader => continue,
            tar::EntryType::Regular | tar::EntryType::Continuous | tar::EntryType::Directory => {
                match inside(into, &path) {
                    Some(dest) => dest,
                    None if path.components().count() <= 1 && kind.is_dir() => continue,
                    None => return Err(refused(&path, "is outside the source folder")),
                }
            }
            tar::EntryType::Symlink | tar::EntryType::Link => {
                return Err(refused(&path, "is a link, which updates don't unpack"));
            }
            _ => return Err(refused(&path, "is neither a file nor a folder")),
        };
        if kind.is_dir() {
            std::fs::create_dir_all(&dest)?;
            continue;
        }
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        entry.unpack(&dest)?;
    }
    // To the end, so gzip checks that every byte arrived intact.
    io::copy(&mut archive.into_inner(), &mut io::sink())?;
    Ok(())
}

/// Where `path`, minus its top folder, goes under `into`; None unless that
/// is a plain relative path.
fn inside(into: &Path, path: &Path) -> Option<PathBuf> {
    let mut parts = path.components().filter(|c| *c != Component::CurDir);
    if !matches!(parts.next(), Some(Component::Normal(_))) {
        return None;
    }
    let mut dest = into.to_path_buf();
    let mut any = false;
    for part in parts {
        let Component::Normal(name) = part else {
            return None;
        };
        dest.push(name);
        any = true;
    }
    any.then_some(dest)
}

fn refused(path: &Path, why: &str) -> io::Error {
    io::Error::other(format!("{} {why}", path.display()))
}

/// Stops a stream that runs past `cap` bytes with an error naming `what`,
/// rather than cutting it short, which would read as a broken archive.
struct Capped<R> {
    inner: R,
    left: u64,
    cap: u64,
    what: &'static str,
}

impl<R: Read> Capped<R> {
    fn new(inner: R, cap: u64, what: &'static str) -> Capped<R> {
        Capped {
            inner,
            left: cap,
            cap,
            what,
        }
    }
}

impl<R: Read> Read for Capped<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            let mut probe = [0u8; 1];
            return match self.inner.read(&mut probe)? {
                0 => Ok(0),
                _ => Err(io::Error::other(format!(
                    "{} is larger than {}",
                    self.what,
                    size(self.cap)
                ))),
            };
        }
        let room = usize::try_from(self.left)
            .unwrap_or(usize::MAX)
            .min(buf.len());
        let n = self.inner.read(&mut buf[..room])?;
        self.left -= n as u64;
        Ok(n)
    }
}

fn size(bytes: u64) -> String {
    match bytes >> 20 {
        0 => format!("{bytes} bytes"),
        mb => format!("{mb} MB"),
    }
}

#[cfg(test)]
#[path = "fetch_tests.rs"]
mod tests;
