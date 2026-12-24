//! Reads the text files git has: the staged ones, those of a commit and
//! those that commits change.

use super::{excluded, uses_escapes};
use crate::version::git;
use crate::words::Found;
use anyhow::{Context, Result, bail};
use std::collections::{BTreeSet, HashMap};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// A file's content by its git id, and whether it uses escapes.
pub type Blob = (String, bool);

/// The files that a commit has and its first parent hasn't, or has
/// otherwise, and what that has in their place.
#[derive(Default)]
pub struct Edits {
    pub gone: Vec<Blob>,
    pub new: Vec<Blob>,
}

/// From the index rather than the working tree, so a partly staged file
/// counts only what will be committed.
pub fn staged(root: &Path) -> Result<Vec<Blob>> {
    let listed = git(root, &["ls-files", "--stage", "-z"])?;
    Ok(listed.split('\0').filter_map(entry).collect())
}

pub fn of_commit(root: &Path, id: &str) -> Result<Vec<Blob>> {
    let listed = git(root, &["ls-tree", "-r", "-z", id])?;
    Ok(listed.split('\0').filter_map(entry).collect())
}

/// What commits change, by their ids: each of `pairs` is one and its first
/// parent. A commit that changes no file is left out.
pub fn edits<'a>(
    root: &Path,
    pairs: impl Iterator<Item = (&'a String, &'a String)>,
) -> Result<HashMap<String, Edits>> {
    let pairs = pairs.map(|(id, parent)| format!("{id} {parent}\n"));
    let out = ask(root, &["diff-tree", "--stdin", "-r", "-z"], pairs.collect())?;
    let out = String::from_utf8_lossy(&out);
    let mut all: HashMap<String, Edits> = HashMap::new();
    let mut commit = "";
    let mut fields = out.split('\0');
    while let Some(field) = fields.next() {
        let Some(change) = field.strip_prefix(':') else {
            commit = field;
            continue;
        };
        let path = fields.next().context("git diff-tree left out a path")?;
        let change: Vec<&str> = change.split(' ').collect();
        let [mode_before, mode, before, now, _] = change[..] else {
            bail!("odd git change {change:?}");
        };
        let edits = all.entry(commit.to_owned()).or_default();
        edits.gone.extend(blob(mode_before, before, path));
        edits.new.extend(blob(mode, now, path));
    }
    Ok(all)
}

/// What each of `blobs` holds.
pub fn read(root: &Path, blobs: BTreeSet<Blob>) -> Result<HashMap<Blob, Found>> {
    let ids = blobs.iter().map(|(id, _)| format!("{id}\n")).collect();
    let out = ask(root, &["cat-file", "--batch"], ids)?;
    let mut rest = &out[..];
    let mut texts = Vec::new();
    for blob in blobs {
        let line = rest.iter().position(|b| *b == b'\n');
        let line = line.context("git cat-file left out a file")?;
        let header = String::from_utf8_lossy(&rest[..line]);
        rest = &rest[line + 1..];
        let mut text = "";
        // An id, a kind and a size, or an id and "missing".
        if let Some(size) = header.split(' ').nth(2) {
            let size: usize = size
                .parse()
                .with_context(|| format!("odd git header {header:?}"))?;
            let body = rest.get(..size).context("git cat-file ended early")?;
            rest = &rest[size + 1..];
            text = as_text(body).unwrap_or_default();
        }
        texts.push((blob, text));
    }
    Ok(split_up(&texts))
}

/// The words and phrases of `texts`. That takes longer than all the rest, so
/// every processor does a part of it.
fn split_up(texts: &[(Blob, &str)]) -> HashMap<Blob, Found> {
    let processors = std::thread::available_parallelism().map_or(1, |n| n.get());
    let split = |(blob, text): &(Blob, &str)| {
        let mut found = Found::default();
        found.read(text, blob.1);
        (blob.clone(), found)
    };
    let part = |texts: &[_]| texts.iter().map(split).collect::<Vec<_>>();
    std::thread::scope(|s| {
        let parts = texts.chunks(texts.len().div_ceil(processors).max(1));
        let parts: Vec<_> = parts.map(|texts| s.spawn(move || part(texts))).collect();
        let done = parts
            .into_iter()
            .map(|p| p.join().expect("a part panicked"));
        done.flatten().collect()
    })
}

/// What git answers to `input`. It is written from another thread: git
/// answers as it reads, and a full pipe would otherwise stop both sides.
fn ask(root: &Path, args: &[&str], input: String) -> Result<Vec<u8>> {
    let mut child = Command::new("git")
        .current_dir(root)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .context("could not run git")?;
    let mut stdin = child.stdin.take().context("git takes no input")?;
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let out = child.wait_with_output()?;
    writer.join().expect("writer thread panicked")?;
    if !out.status.success() {
        bail!("git {} failed", args[0]);
    }
    Ok(out.stdout)
}

/// One entry of `git ls-files --stage` or `git ls-tree`: a mode, an id with
/// the stage after it or the kind before it, a tab and the path.
fn entry(entry: &str) -> Option<Blob> {
    let (about, path) = entry.split_once('\t')?;
    let mode = about.split(' ').next()?;
    let id = about.split(' ').find(|f| f.len() >= 40)?;
    blob(mode, id, path)
}

/// The content `id` of the file at `path`. None for no file, which has a
/// mode of zeros, and for a submodule, which has no content to read.
fn blob(mode: &str, id: &str, path: &str) -> Option<Blob> {
    let counts = !["000000", "160000"].contains(&mode) && !excluded(path);
    counts.then(|| (id.to_owned(), uses_escapes(path)))
}

/// Fonts, images and other binary files have a zero byte or aren't UTF-8.
fn as_text(bytes: &[u8]) -> Option<&str> {
    if bytes.contains(&0) {
        return None;
    }
    std::str::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn binaries_are_no_text() {
        assert_eq!(as_text(b"\x00\x01font"), None);
        assert_eq!(as_text(&[0xff, 0xfe]), None);
        assert_eq!(as_text(b"plain"), Some("plain"));
    }

    #[test]
    fn finds_the_id_in_what_either_command_lists() {
        let id = "0a1b".repeat(10);
        let staged = format!("100644 {id} 0\tsrc/main.rs");
        assert_eq!(entry(&staged), Some((id.clone(), true)));
        let committed = format!("100755 blob {id}\ta b.md");
        assert_eq!(entry(&committed), Some((id.clone(), false)));
        assert_eq!(entry(&format!("160000 commit {id}\tother")), None);
        assert_eq!(entry(&format!("100644 blob {id}\twords.txt")), None);
        assert_eq!(entry(""), None);
    }
}
