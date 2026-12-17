//! A bounded JSON header followed by exactly the original bytes. A single
//! atomic rename publishes both, even if the app stops during a transfer.
use super::Version;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

const HEADER_LIMIT: u64 = 128 * 1024;

pub(super) fn charge(bytes: u64) -> u64 {
    bytes.max(4096)
}

pub(super) fn directory(dir: &Path, create: bool) -> io::Result<bool> {
    match dir.symlink_metadata() {
        Ok(m) if m.is_dir() => Ok(true),
        Ok(_) => Err(io::Error::other("The recovery folder is a link or file.")),
        Err(e) if e.kind() == io::ErrorKind::NotFound && create => {
            #[cfg_attr(not(unix), expect(unused_mut))]
            let mut options = fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut options, 0o700);
            options.create(dir)?;
            Ok(true)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub(super) fn files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    if !directory(dir, false)? {
        return Ok(Vec::new());
    }
    let mut found = Vec::new();
    for item in dir.read_dir()? {
        let item = item?;
        if !item.file_type()?.is_file() {
            continue;
        }
        let name = item.file_name();
        let name = name.to_string_lossy();
        if name
            .strip_suffix(".ptv")
            .is_some_and(|s| s.parse::<u64>().is_ok())
        {
            found.push(item.path());
        } else if name.starts_with(".saving-") {
            // Interrupted before publication. No writer holds the catalog lock.
            fs::remove_file(item.path())?;
        }
    }
    Ok(found)
}

pub(super) fn header(v: &Version) -> io::Result<Vec<u8>> {
    let json = serde_json::to_vec(v)?;
    if json.len() as u64 > HEADER_LIMIT {
        return Err(io::Error::other("The recovery path is too long."));
    }
    let mut head = (json.len() as u32).to_le_bytes().to_vec();
    head.extend_from_slice(&json);
    Ok(head)
}

pub(super) fn open(path: &Path) -> io::Result<(Version, File)> {
    if !path.symlink_metadata()?.is_file() {
        return Err(io::Error::other("This recovery entry is no longer a file."));
    }
    let mut f = File::open(path)?;
    let mut bytes = [0; 4];
    f.read_exact(&mut bytes)?;
    let len = u64::from(u32::from_le_bytes(bytes));
    let bad = || io::Error::other("The recovery copy is incomplete.");
    if len > HEADER_LIMIT {
        return Err(bad());
    }
    let mut head = vec![0; len as usize];
    f.read_exact(&mut head)?;
    let v: Version = serde_json::from_slice(&head)?;
    if f.metadata()?.len().checked_sub(4 + len) != Some(v.size) {
        return Err(bad());
    }
    Ok((v, f))
}

pub(super) fn save(dir: &Path, dest: &Path, head: &[u8], src: File, size: u64) -> io::Result<()> {
    // tempfile's error names the file it could not make, and a push sends
    // this one to the other computer: it gets the reason, not the path.
    let mut tmp = tempfile::Builder::new()
        .prefix(".saving-")
        .tempfile_in(dir)
        .map_err(|e| io::Error::from(e.kind()))?;
    tmp.write_all(head)?;
    if io::copy(&mut src.take(size.saturating_add(1)), tmp.as_file_mut())? != size {
        return Err(io::Error::other(
            "The file changed while it was being saved.",
        ));
    }
    tmp.as_file().sync_data()?;
    tmp.persist_noclobber(dest).map_err(|e| e.error)?;
    Ok(())
}
