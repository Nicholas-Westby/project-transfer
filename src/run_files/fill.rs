//! Filling a run's folder: with the bytes a paired computer sends, or with
//! copies of files on this computer for a run its own user asks for.

use super::store::{RunFolder, capital, clash};
use super::{Local, unchanged};
use crate::protocol::FILES_END;
use crate::units;
use std::fs::{self, OpenOptions};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWriteExt};

const CHUNK: usize = 256 * 1024;
/// The fewest bytes a second files come at, on average, before the sender
/// is taken for gone: far below any network the app runs on, and enough
/// that a sender can't keep a folder, and the room kept for it, for days.
const SLOWEST: u64 = 100_000;

/// Why the files for a run didn't all arrive.
#[derive(Debug, PartialEq, Eq)]
pub enum Unkept {
    /// The connection failed or went quiet, so nothing more is said on it.
    Lost(String),
    /// Every byte came, and this computer couldn't keep one of the files.
    Refused(String),
}

/// How copying files in for a run here ended, when nothing went wrong.
#[derive(Debug, PartialEq, Eq)]
pub enum Copied {
    All,
    /// Its user stopped the run.
    Stopped,
}

impl RunFolder {
    /// Takes the bytes of each file announced from `stream`, as `take` does.
    pub async fn receive<S: AsyncRead + Unpin>(
        &self,
        stream: &mut S,
        idle: Duration,
    ) -> Result<(), Unkept> {
        let wanted = self.sent.iter().map(|f| Wanted {
            name: &f.name,
            size: f.size,
            at: self.place_of(f),
        });
        take(stream, &wanted.collect::<Vec<_>>(), &self.me, idle).await
    }

    /// Copies in files from this computer, for a run here. `locals` are
    /// the files `Store::room` was given. Before each file, `go_on` hears
    /// the bytes copied so far, and stops the copying by answering false.
    pub fn copy_in(
        &self,
        locals: &[Local],
        mut go_on: impl FnMut(u64) -> bool,
    ) -> Result<Copied, String> {
        let mut done = 0;
        for (l, f) in locals.iter().zip(&self.sent) {
            if !go_on(done) {
                return Ok(Copied::Stopped);
            }
            let at = self.place_of(f).ok_or("A file has no input to go with.")?;
            // Its own folder, which nothing else writes to: a name the
            // disk takes for one already there is the only way to meet one.
            if fs::symlink_metadata(&at).is_ok() {
                return Err(clash(&f.name, &self.me));
            }
            let unread = |e| format!("`{}` couldn't be copied: {e}.", l.path.display());
            let before = fs::metadata(&l.path).map_err(unread)?;
            // Not with a file opened anew: `copy` clones a file on a disk
            // that can, taking no room until either copy changes.
            let copied = fs::copy(&l.path, &at).map_err(unread)?;
            let after = fs::metadata(&l.path).map_err(unread)?;
            if copied != l.size || !unchanged(&before, &after) {
                return Err(format!(
                    "`{}` changed as it was copied. Run the command again.",
                    l.path.display()
                ));
            }
            done += copied;
        }
        Ok(Copied::All)
    }
}

/// A file on its way here.
pub(crate) struct Wanted<'a> {
    pub name: &'a str,
    pub size: u64,
    /// Where it goes. None for one that has no place.
    pub at: Option<PathBuf>,
}

/// Takes the bytes of each of `wanted` from `stream`, in order, and then
/// `FILES_END`. One that this computer, `me`, can't keep doesn't stop the
/// rest from being read, so that the two computers stay in step to say why.
pub(crate) async fn take<S: AsyncRead + Unpin>(
    stream: &mut S,
    wanted: &[Wanted<'_>],
    me: &str,
    idle: Duration,
) -> Result<(), Unkept> {
    let total: u64 = wanted.iter().map(|f| f.size).sum();
    let mut taking = Taking::new(idle, total);
    let mut buf = vec![0u8; CHUNK];
    let mut refused: Option<String> = None;
    for f in wanted {
        let mut out = match (&refused, &f.at) {
            (None, Some(at)) => match new_file(at, me) {
                Ok(file) => Some(file),
                Err(why) => {
                    refused = Some(why);
                    None
                }
            },
            _ => None,
        };
        let mut left = f.size;
        while left > 0 {
            let n = left.min(CHUNK as u64) as usize;
            let got = match taking.read(stream, &mut buf[..n]).await {
                Ok(got) => got,
                Err(lost) => {
                    // Closed before its folder goes: Windows keeps a
                    // folder with a file still open in it.
                    if let Some(mut file) = out.take() {
                        let _ = file.flush().await;
                    }
                    return Err(lost);
                }
            };
            left -= got as u64;
            if let Some(file) = &mut out
                && let Err(e) = file.write_all(&buf[..got]).await
            {
                refused = Some(unkept(me, f.name, &e));
                out = None;
            }
        }
        if let Some(file) = &mut out
            && let Err(e) = file.flush().await
        {
            refused = Some(unkept(me, f.name, &e));
        }
    }
    // Without it, the sender found a file changed and gave up the run.
    taking.read(stream, &mut buf[..1]).await?;
    if buf[0] != FILES_END {
        return Err(Unkept::Lost(
            "the files didn't end as the other computer said they would".into(),
        ));
    }
    match refused {
        Some(why) => Err(Unkept::Refused(why)),
        None => Ok(()),
    }
}

/// Reads with a wait for each read, and a time by which all of it came.
struct Taking {
    idle: Duration,
    began: Instant,
    by: Instant,
    came: u64,
    total: u64,
}

impl Taking {
    fn new(idle: Duration, total: u64) -> Taking {
        let began = Instant::now();
        Taking {
            idle,
            began,
            // Twice the wait for one read, so that a sender that went quiet
            // is told so, rather than that it was slow.
            by: began + 2 * idle + Duration::from_secs(total / SLOWEST),
            came: 0,
            total,
        }
    }

    /// Some bytes, at least one.
    async fn read<S: AsyncRead + Unpin>(
        &mut self,
        stream: &mut S,
        buf: &mut [u8],
    ) -> Result<usize, Unkept> {
        let wait = self
            .idle
            .min(self.by.saturating_duration_since(Instant::now()));
        let got = match tokio::time::timeout(wait, stream.read(buf)).await {
            Err(_) if Instant::now() >= self.by => {
                return Err(Unkept::Lost(format!(
                    "the files came too slowly: {} of {} in {} seconds",
                    units::size(self.came),
                    units::size(self.total),
                    self.began.elapsed().as_secs()
                )));
            }
            Err(_) => {
                return Err(Unkept::Lost(format!(
                    "nothing came for {} seconds while the files were sent",
                    self.idle.as_secs()
                )));
            }
            Ok(Err(e)) => return Err(Unkept::Lost(e.to_string())),
            Ok(Ok(0)) => {
                return Err(Unkept::Lost(
                    "the connection closed before the files were all sent".into(),
                ));
            }
            Ok(Ok(got)) => got,
        };
        self.came += got as u64;
        Ok(got)
    }
}

/// A file that wasn't there, which only this user reads and writes.
fn new_file(at: &Path, me: &str) -> Result<tokio::fs::File, String> {
    let name = at.file_name().unwrap_or_default().to_string_lossy();
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    // Opening is quick; the writes, which wait on the disk, go to the
    // runtime's threads for that.
    match options.open(at) {
        Ok(file) => Ok(tokio::fs::File::from_std(file)),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(clash(&name, me)),
        Err(e) => Err(unkept(me, &name, &e)),
    }
}

fn unkept(me: &str, name: &str, e: &std::io::Error) -> String {
    format!("{} couldn't keep `{name}`: {e}.", capital(me))
}

#[cfg(test)]
#[path = "fill_tests.rs"]
mod tests;
