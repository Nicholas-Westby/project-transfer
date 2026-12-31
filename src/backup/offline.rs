//! Backup and restore with no window, as the command line runs them
//! (`crate::cli`). A backup only reads, so it is made also while the app is
//! open. A restore has the data home to itself, so an open copy closes
//! first, as it does for the restore that its own window offers.

use super::{Archive, Finished, finish, stage};
use crate::single_copy;
use crate::store::Store;
use anyhow::{bail, ensure};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

/// Saves how everything is set up in the file `to`, or in one named by its
/// day in the folder `to` or the current one, and returns what to say.
pub(crate) fn save(home: &Path, to: Option<&Path>, settings: bool) -> anyhow::Result<String> {
    ensure!(
        home.join("instance.json").is_file(),
        "There is nothing to back up: Project Transfer hasn't been opened yet with the data \
         folder {}.",
        home.display()
    );
    let store = Store::open_at(home.to_owned())?;
    // With the app closed, a restore that was cut short is put right first.
    // Only that takes the data home, as an app that opens meanwhile waits.
    if let Some(_held) = single_copy::hold(home)?
        && let Finished::Kept(why) = finish(&store)?
    {
        bail!("Nothing was restored: {why:#}\nNo backup was made. Run this again for one.");
    }
    let archive = Archive::settled(&store, settings)?;
    let path = std::path::absolute(place(to))?;
    let what = archive.holds(settings);
    let secret = match archive.tells_values() {
        true => " It holds saved values as plain text, so keep it private.",
        false => "",
    };
    archive.export(&store, &path)?;
    let size = crate::units::size(std::fs::metadata(&path)?.len());
    let path = path.display();
    Ok(format!("Saved {what} to {path} ({size}).{secret}"))
}

/// Replaces how everything is set up with what the backup at `from` holds,
/// and returns what to say.
pub(crate) fn restore(home: &Path, from: &Path, settings: bool) -> anyhow::Result<String> {
    // First, so that a file that is no backup closes nothing.
    let what = Archive::read(from)?.holds(settings);
    let store = Store::open_at(home.to_owned())?;
    let (held, closed) = match single_copy::hold(home)? {
        Some(held) => (held, false),
        None => single_copy::close_other(home)?,
    };
    store.keep_private();
    let done = replace(&store, from, settings);
    drop(held);
    let open = match closed {
        true => "\nProject Transfer was open and has closed for this. Open it again.",
        false => "",
    };
    match done {
        Ok(before) => Ok(format!(
            "Restored {what} from {}.\nTo undo this, restore {}.{open}",
            from.display(),
            before.display()
        )),
        Err(why) => bail!("Nothing was restored. {why:#}{open}"),
    }
}

/// Puts the backup at `from` in place, for a caller that has the data home
/// to itself. Returns where the configuration it replaced is.
pub(crate) fn replace(store: &Store, from: &Path, settings: bool) -> anyhow::Result<PathBuf> {
    finish(store)?;
    stage(store, from, settings)?;
    match finish(store)? {
        Finished::Restored(before) => Ok(before),
        Finished::Kept(why) => Err(why),
        Finished::Nothing => bail!("Could not find the staged backup."),
    }
}

fn place(to: Option<&Path>) -> PathBuf {
    match to {
        Some(file) if !file.is_dir() => file.to_owned(),
        folder => new_file(folder.unwrap_or(Path::new("."))),
    }
}

/// What the name of every backup named by its day begins with.
const NAMED: &str = "project-transfer-";

/// Whether `new_file` names files like this one.
pub(crate) fn is_named_by_day(file: &str) -> bool {
    let day = file
        .strip_prefix(NAMED)
        .and_then(|f| f.strip_suffix(".json"));
    let numbers = |day: &str| day.split('-').all(|n| n.parse::<u32>().is_ok());
    day.is_some_and(|day| (3..=4).contains(&day.split('-').count()) && numbers(day))
}

/// A name for a new backup in `folder`, by the day it is made. Of one day the
/// last has the highest number, also where some of them are gone.
pub(crate) fn new_file(folder: &Path) -> PathBuf {
    let now = OffsetDateTime::now_local().unwrap_or_else(|_| OffsetDateTime::now_utc());
    let day = format!("{NAMED}{}", now.date());
    let found = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let number = |file: String| match file.strip_prefix(&day)?.strip_suffix(".json")? {
        "" => Some(1),
        n => n.strip_prefix('-')?.parse::<u32>().ok(),
    };
    let numbers = found.filter_map(|f| number(f.file_name().to_string_lossy().into_owned()));
    folder.join(match numbers.max() {
        None => format!("{day}.json"),
        Some(last) => format!("{day}-{}.json", last.saturating_add(1)),
    })
}
