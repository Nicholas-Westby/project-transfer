use super::{Entry, Kind, Manifest, Reads};
use crate::ignore_rules::{Active, Matcher, TEMP_SUFFIX, is_clutter};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

/// Walks `root` without following symlinks or entering ignored folders.
/// Only `matcher` decides what is ignored; `.gitignore` files are
/// deliberately not read. With `compose`, a name stored decomposed is
/// listed composed (see `compose_for`).
pub fn scan(root: &Path, matcher: &Matcher, compose: bool) -> anyhow::Result<Manifest> {
    scan_with(root, matcher, compose, None, Reads::Files)
}

/// The peer's scan arrives first. Use its markers while walking this
/// copy so a folder ignored on its word is never opened here.
pub(crate) fn scan_with(
    root: &Path,
    matcher: &Matcher,
    compose: bool,
    known: Option<Active>,
    reads: Reads,
) -> anyhow::Result<Manifest> {
    let mut m = Manifest {
        conditions: matcher.has_conditions().then(|| known.unwrap_or_default()),
        by_look: matcher.by_look,
        ..Default::default()
    };
    if std::fs::symlink_metadata(root).is_err() {
        return Ok(m);
    }
    let which = || super::number(root).ok().flatten();
    let began = which();
    m.no_exec = !super::exec_bit::kept_at(root);
    // Every existing ancestor directory of a file gets its ignored count.
    let mut chain = vec![String::new()];
    walk(root, "", matcher, (compose, reads), &mut m, &mut chain)?;
    m.entries.sort_by(|a, b| a.rel.cmp(&b.rel));
    m.ignored_dirs.sort();
    m.not_utf8.sort();
    // With another one put in its place meanwhile, what was read is of neither.
    m.number = began.filter(|_| which() == began);
    Ok(m)
}

/// A listed entry that Windows won't open by its name: one that ends with
/// a dot or a space, as other systems' tools write and Windows' own don't.
/// Asked for it, Windows looks for the name without that ending.
#[derive(Debug, thiserror::Error)]
#[error(
    "`{0}` ends with a dot or a space, a name that Windows programs can't open. Rename or \
     remove it."
)]
pub struct Unopenable(pub String);

/// Why the entry `name` in `rel` couldn't be looked at. For such a name
/// the system's own reason, that there is no such file, is no help, and
/// the folder's path alone doesn't say which file to see to.
fn unopened(rel: &str, name: &str, e: std::io::Error, windows: bool) -> anyhow::Error {
    let odd = name.ends_with('.') || name.ends_with(' ');
    if !(windows && odd && e.kind() == std::io::ErrorKind::NotFound) {
        return e.into();
    }
    Unopenable(match rel {
        "" => name.to_owned(),
        _ => format!("{rel}/{name}"),
    })
    .into()
}

/// Notes an entry whose name isn't valid UTF-8 and counts what it holds as
/// ignored, since removing a folder around it removes it too.
fn not_utf8(item: &std::fs::DirEntry, rel: &str, m: &mut Manifest, chain: &[String]) {
    let name = item.file_name().to_string_lossy().into_owned();
    m.not_utf8.push(if rel.is_empty() {
        name
    } else {
        format!("{rel}/{name}")
    });
    let is_dir = item.file_type().is_ok_and(|t| t.is_dir());
    let n = if is_dir { files_in(&item.path()) } else { 1 };
    bump(&mut m.ignored_in_dir, chain, n);
}

/// Every file at any depth in `dir`, without following links; one for a
/// folder that can't be read, which still holds something.
fn files_in(dir: &Path) -> u64 {
    let Ok(items) = std::fs::read_dir(dir) else {
        return 1;
    };
    items
        .flatten()
        .map(|i| match i.file_type() {
            Ok(t) if t.is_dir() => files_in(&i.path()),
            _ => 1,
        })
        .sum()
}

fn walk(
    dir: &Path,
    rel: &str,
    matcher: &Matcher,
    how: (bool, Reads),
    m: &mut Manifest,
    chain: &mut Vec<String>,
) -> anyhow::Result<()> {
    let (compose, reads) = how;
    // Directory order is unspecified. Buffer only possible targets, so
    // even a marker listed last can prune its siblings before descent.
    let mut waiting = Vec::new();
    let mut hits = Vec::new();
    for item in std::fs::read_dir(dir)? {
        let item = item?;
        let Some(mut name) = item.file_name().to_str().map(str::to_owned) else {
            not_utf8(&item, rel, m, chain);
            continue;
        };
        let meta = reads
            .of(&item)
            .map_err(|e| unopened(rel, &name, e, cfg!(windows)))?;
        m.behind |= reads.behind(&item, &meta);
        if compose {
            name = super::spelling::composed(dir, name, &meta);
        }
        if meta.is_file()
            && let Some(active) = &mut m.conditions
        {
            matcher.observe(&name, rel, active, &mut m.markers, &mut hits);
        }
        let child = if rel.is_empty() {
            name
        } else {
            format!("{rel}/{name}")
        };
        let ignored = matcher.is_ignored(&child, meta.is_dir());
        let entry = Child { item, meta, child };
        if !ignored && matcher.waits_for_siblings(&entry.child, entry.meta.is_dir()) {
            waiting.push(entry);
        } else {
            entry.visit(ignored, matcher, how, m, chain)?;
        }
    }
    for entry in waiting {
        let ignored = m.conditions.as_ref().is_some_and(|active| {
            matcher.conditional_match(&entry.child, entry.meta.is_dir(), active)
        });
        entry.visit(ignored, matcher, how, m, chain)?;
    }
    Ok(())
}

struct Child {
    item: std::fs::DirEntry,
    meta: std::fs::Metadata,
    child: String,
}

impl Child {
    fn visit(
        self,
        ignored: bool,
        matcher: &Matcher,
        how: (bool, Reads),
        m: &mut Manifest,
        chain: &mut Vec<String>,
    ) -> anyhow::Result<()> {
        let Self { item, meta, child } = self;
        let ft = meta.file_type();
        // A pipe, a socket or a device, which a program made for itself.
        // There is nothing in it to copy or to lose.
        let bare = !(ft.is_dir() || ft.is_file() || ft.is_symlink());
        if ft.is_dir() {
            if ignored {
                m.ignored_dirs.push(child);
                return Ok(());
            }
            m.entries.push(Entry {
                rel: child.clone(),
                kind: Kind::Dir,
            });
            chain.push(child.clone());
            walk(&item.path(), &child, matcher, how, m, chain)?;
            chain.pop();
        } else if ignored || bare {
            if child.ends_with(TEMP_SUFFIX) {
                m.leftovers.push(item.path());
            }
            bump(&mut m.ignored_in_dir, chain, 1);
            if bare || is_clutter(child.rsplit('/').next().unwrap_or(&child)) {
                bump(&mut m.clutter_in_dir, chain, 1);
            }
        } else if ft.is_symlink() {
            let target = link_target(&item.path())?;
            m.entries.push(Entry {
                rel: child,
                kind: Kind::Symlink { target },
            });
        } else {
            m.entries.push(Entry {
                rel: child,
                kind: Kind::File {
                    size: meta.len(),
                    mtime_ms: mtime_ms(&meta),
                    exec: !m.no_exec && is_exec(&meta),
                },
            });
        }
        Ok(())
    }
}

/// Where the link at `path` leads, as every computer writes it.
pub(crate) fn link_target(path: &Path) -> std::io::Result<String> {
    let target = std::fs::read_link(path)?;
    Ok(target.to_string_lossy().replace('\\', "/"))
}

/// Adds `n` to the count of every folder in `chain`.
fn bump(counts: &mut BTreeMap<String, u64>, chain: &[String], n: u64) {
    if n == 0 {
        return;
    }
    for d in chain {
        *counts.entry(d.clone()).or_default() += n;
    }
}

pub(crate) fn mtime_ms(meta: &std::fs::Metadata) -> i64 {
    match meta.modified() {
        Ok(t) => match t.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => d.as_millis() as i64,
            Err(e) => -(e.duration().as_millis() as i64),
        },
        Err(_) => 0,
    }
}

#[cfg(unix)]
pub(crate) fn is_exec(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
pub(crate) fn is_exec(_meta: &std::fs::Metadata) -> bool {
    false
}

pub fn hash_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut h = blake3::Hasher::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().to_hex().to_string())
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
