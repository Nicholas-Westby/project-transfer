//! What a Linux system says of itself and of the computer it runs on: text
//! in the files that the kernel and the distribution keep for it.

use std::collections::HashSet;

/// What `/etc/os-release` calls the system.
fn name(release: &str) -> Option<String> {
    let line = release.lines().find_map(|l| l.strip_prefix("PRETTY_NAME="));
    let name = line?.trim().trim_matches(['"', '\'']);
    (!name.is_empty()).then(|| name.to_string())
}

/// The number of kilobytes `/proc/meminfo` has for `key`, in bytes.
fn kept(meminfo: &str, key: &str) -> Option<u64> {
    let rest = meminfo.lines().find_map(|l| l.strip_prefix(key))?;
    let number = rest.strip_prefix(':')?.split_whitespace().next()?;
    number.parse::<u64>().ok().map(|kb| kb * 1024)
}

/// The processor that `/proc/cpuinfo` tells of, and how many cores of its
/// own it has. An ARM one says neither.
fn processor_in(cpuinfo: &str) -> (Option<String>, Option<usize>) {
    let value = |line: &str, key: &str| {
        let (name, value) = line.split_once(':')?;
        (name.trim() == key).then(|| value.trim().to_string())
    };
    let first = |key: &str| cpuinfo.lines().find_map(|l| value(l, key));
    let mut there = HashSet::new();
    for one in cpuinfo.split("\n\n") {
        let of = |key: &str| one.lines().find_map(|l| value(l, key));
        there.extend(of("physical id").zip(of("core id")));
    }
    let count = there.len();
    (first("model name"), (count > 0).then_some(count))
}

/// A volume in `/proc/self/mountinfo`.
#[derive(Debug, PartialEq)]
struct Mount {
    /// The number of its device.
    device: String,
    at: String,
    system: String,
    source: String,
}

/// The volumes of `mountinfo` that somebody keeps files on: none that the
/// kernel makes up, that only the system uses, or that shows one of the
/// others again in another folder.
fn mounts(mountinfo: &str) -> Vec<Mount> {
    const SYSTEMS: [&str; 20] = [
        "9p",
        "apfs",
        "bcachefs",
        "btrfs",
        "cifs",
        "exfat",
        "ext2",
        "ext3",
        "ext4",
        "f2fs",
        "fuse.sshfs",
        "fuseblk",
        "nfs",
        "nfs4",
        "ntfs3",
        "overlay",
        "smb3",
        "vfat",
        "xfs",
        "zfs",
    ];
    const OF_THE_SYSTEM: [&str; 9] = [
        "/boot", "/dev", "/efi", "/etc", "/proc", "/snap", "/sys", "/usr", "/var",
    ];
    let mut all: Vec<Mount> = Vec::new();
    for line in mountinfo.lines() {
        let Some((first, last)) = line.split_once(" - ") else {
            continue;
        };
        let (first, last): (Vec<_>, Vec<_>) = (
            first.split_whitespace().collect(),
            last.split_whitespace().collect(),
        );
        let (Some(device), Some(at)) = (first.get(2), first.get(4)) else {
            continue;
        };
        let (Some(system), Some(source)) = (last.first(), last.get(1)) else {
            continue;
        };
        let m = Mount {
            device: device.to_string(),
            at: plain(at),
            system: system.to_string(),
            source: plain(source),
        };
        let within = |folder: &str| m.at.strip_prefix(folder).is_some_and(starts_or_ends);
        let used = SYSTEMS.contains(&&*m.system)
            && !OF_THE_SYSTEM.iter().any(|f| within(f))
            && (!within("/run") || within("/run/media"));
        if !used {
            continue;
        }
        match all.iter_mut().find(|other| other.device == m.device) {
            Some(other) if m.at.len() < other.at.len() => *other = m,
            Some(_) => {}
            None => all.push(m),
        }
    }
    all
}

/// Whether volumes of this kind are on another computer.
fn away(system: &str) -> bool {
    matches!(system, "cifs" | "fuse.sshfs" | "nfs" | "nfs4" | "smb3")
}

/// Whether `folder` is on such a volume of `mountinfo`: that which is
/// mounted closest over it, and last where two are in the same place.
fn lies_away(mountinfo: &str, folder: &str) -> bool {
    let over = |line: &str| {
        let (first, last) = line.split_once(" - ")?;
        let at = plain(first.split_whitespace().nth(4)?);
        let within = folder.strip_prefix(at.trim_end_matches('/'));
        within
            .is_some_and(starts_or_ends)
            .then(|| (at.len(), away(last.split_whitespace().next().unwrap_or(""))))
    };
    let all = mountinfo.lines().filter_map(over);
    all.max_by_key(|(len, _)| *len)
        .is_some_and(|(_, away)| away)
}

fn starts_or_ends(rest: &str) -> bool {
    rest.is_empty() || rest.starts_with('/')
}

/// `text` with the characters that the kernel writes as `\040` in it.
fn plain(text: &str) -> String {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        let code = (bytes[at] == b'\\')
            .then(|| text.get(at + 1..at + 4))
            .flatten()
            .and_then(|digits| u8::from_str_radix(digits, 8).ok());
        out.push(code.unwrap_or(bytes[at]));
        at += if code.is_some() { 4 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// What to call the volume at `at`: a disk that was plugged in by its own
/// name, which stands in a folder with its user's. `home` is their folder.
fn called(at: &str, home: &str) -> String {
    for plugged in ["/media/", "/run/media/"] {
        if let Some((_user, name)) = at.strip_prefix(plugged).and_then(|r| r.split_once('/')) {
            return name.into();
        }
    }
    match at.strip_prefix(home).filter(|_| !home.is_empty()) {
        Some(rest) if starts_or_ends(rest) => format!("~{rest}"),
        // It has the name of somebody else who works here.
        _ if at.starts_with("/home/") => "Another volume".into(),
        _ => at.into(),
    }
}

#[cfg(target_os = "linux")]
pub use asked::{on_network, system, volumes};

#[cfg(target_os = "linux")]
#[path = "linux_asked.rs"]
mod asked;

#[cfg(test)]
#[path = "linux_tests.rs"]
mod tests;
