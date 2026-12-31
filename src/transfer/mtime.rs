//! Giving a file the time of last change that its other copy has.

use std::fs::File;
use std::io;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// `ms` milliseconds after the start of 1970, or before it when negative.
/// The other computer names it, so one this computer's clock can't hold,
/// as Windows can't a time before 1601, is an error like any other change
/// that can't be made, and never a panic.
pub(crate) fn at(ms: i64) -> io::Result<SystemTime> {
    let span = Duration::from_millis(ms.unsigned_abs());
    let at = match ms < 0 {
        true => UNIX_EPOCH.checked_sub(span),
        false => UNIX_EPOCH.checked_add(span),
    };
    at.ok_or_else(|| {
        let why = "its modified time is outside what this computer can keep";
        io::Error::new(io::ErrorKind::InvalidInput, why)
    })
}

/// Reading is all unix asks of whoever sets a file's time, and a file may
/// allow only one of reading and writing.
#[cfg(not(windows))]
fn open(path: &Path) -> io::Result<File> {
    File::open(path).or_else(|_| File::options().write(true).open(path))
}

/// Windows sets a time only through a handle that may write.
#[cfg(windows)]
fn open(path: &Path) -> io::Result<File> {
    File::options().write(true).open(path)
}

/// Through an open file, since setting a time by its path alone
/// (`std::fs::set_times`) takes Rust 1.99.
pub(super) fn set(path: &Path, mtime_ms: i64) -> io::Result<()> {
    #[cfg(test)]
    let mtime_ms = as_fat(path, mtime_ms);
    open(path)?.set_modified(at(mtime_ms)?)
}

/// Tests run on a disk that keeps every time. In a folder of this name they
/// get what one with FAT makes of it.
#[cfg(test)]
pub(super) const FAT: &str = "a disk with FAT";

#[cfg(test)]
fn as_fat(path: &Path, mtime_ms: i64) -> i64 {
    let on_it = path.components().any(|c| c.as_os_str() == FAT);
    mtime_ms - if on_it { mtime_ms.rem_euclid(2000) } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_is_counted_from_1970_either_way() {
        let ms = Duration::from_millis;
        assert_eq!(
            at(1_600_000_000_123).unwrap(),
            UNIX_EPOCH + ms(1_600_000_000_123)
        );
        assert_eq!(at(-1_500).unwrap(), UNIX_EPOCH - ms(1_500));
        assert_eq!(at(0).unwrap(), UNIX_EPOCH);
    }

    /// Whether the disk takes a time at the far ends is the disk's to say;
    /// it is said as an error.
    #[test]
    fn a_time_no_clock_holds_stops_nothing() {
        let t = tempfile::tempdir().unwrap();
        let f = t.path().join("f.txt");
        std::fs::write(&f, "x").unwrap();
        for ms in [i64::MIN, i64::MIN + 1, -1, i64::MAX] {
            let _ = at(ms);
            let _ = set(&f, ms);
        }
        assert_eq!(std::fs::read(&f).unwrap(), b"x");
    }
}
