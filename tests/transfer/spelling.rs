//! Names that a disk takes for one although more than their case differs: on
//! a Mac an accent stored as a sign of its own, or "ss" for "ß". A file that
//! is added under one of them is written over what the disk there has under
//! the other, so the two are one line, and what becomes of that line becomes
//! of the file. Where the disk tells them apart there is nothing to test.

use crate::case::listed;
use crate::support::ticks::{tick_all, transfer_with};
use crate::support::*;
use project_transfer::manifest::Change;
use project_transfer::model::{Direction, Project};
use project_transfer::transfer::{self, Preview, Progress, Summary};
use std::path::{Path, PathBuf};

/// How the computer sends it, and how the other one has it. The last are one
/// name on Windows too, and two to `str::to_lowercase`, which ends a word in a
/// sigma of its own.
const PAIRS: [(&str, &str); 3] = [
    ("Caf\u{e9}", "Cafe\u{301}"),
    ("Strasse", "Stra\u{df}e"),
    ("Map ΟΔΟΣ", "Map οδοσ"),
];

/// A project that both have, and which of its two copies the transfers of a
/// test go from and to. A starts them.
struct Copies {
    a: Instance,
    b: Instance,
    project: Project,
    way: Direction,
    from: PathBuf,
    to: PathBuf,
}

impl Copies {
    /// With `plan.txt` on both, and nothing else yet. None where the disk
    /// tells `pair` apart.
    async fn of(pair: (&str, &str), way: Direction) -> Option<Copies> {
        let (a, b) = pair_full().await;
        let (from, to) = match way {
            Direction::Push => (&a, &b),
            Direction::Pull => (&b, &a),
        };
        let (src, dest) = (from.project_dir("app"), to.dev().join("app"));
        if !one_name(&src, pair) {
            return None;
        }
        write(&src, "plan.txt", "plan");
        let project = from.add_project("Garden", &[("app", &src)]).await;
        let c = Copies {
            a,
            b,
            project,
            way,
            from: src,
            to: dest,
        };
        c.go(tick_all).await;
        Some(c)
    }

    /// Every pair, each way, with a file of its own in either copy: the one
    /// there is the older, and nothing says that the other computer had it.
    async fn all() -> Vec<(Copies, String, String)> {
        let mut all = Vec::new();
        for (new, old) in PAIRS {
            for way in [Direction::Push, Direction::Pull] {
                let Some(c) = Copies::of((new, old), way).await else {
                    continue;
                };
                let (new, old) = (format!("{new}.md"), format!("{old}.md"));
                write(&c.from, &new, "sent");
                write(&c.to, &old, "only there");
                set_mtime(&c.to.join(&old), 1_000_000);
                all.push((c, new, old));
            }
        }
        all
    }

    async fn go(&self, choose: impl FnOnce(&mut Preview)) -> (Preview, Summary) {
        transfer_with(&self.a, &self.b, self.project.id, self.way, choose).await
    }

    async fn preview(&self) -> Preview {
        let mut conn = self.a.open(&self.b).await;
        let asked = self.a.request(&self.b, self.project.id, self.way).await;
        let made = transfer::prepare(&mut conn, &self.a.shared, asked).await;
        made.unwrap()
    }

    /// What the computer that was pushed to tells its user of the last push,
    /// as [files, folders, removed]. None of a pull.
    fn told(&self) -> Option<[u64; 3]> {
        let all = self.b.received.lock().unwrap();
        let last = all.last().filter(|_| self.way == Direction::Push);
        last.map(|(.., counts, _)| *counts)
    }

    /// The file there is as it was before.
    fn untouched(&self, old: &str, what: &str) {
        assert_eq!(listed(&self.to), [old, "plan.txt"], "{what}");
        assert_eq!(read(&self.to, old), "only there", "{what}");
    }
}

/// Whether the disk that holds `dir` takes the two for one name, and spells
/// it anew when asked to: a Mac's that is set up to tell case apart does no
/// more than the first for an accent.
fn one_name(dir: &Path, (new, old): (&str, &str)) -> bool {
    write(dir, old, "");
    let one = dir.join(new).exists();
    std::fs::rename(dir.join(old), dir.join(new)).unwrap();
    let anew = listed(dir).iter().any(|name| name == new);
    std::fs::remove_file(dir.join(new)).unwrap();
    one && anew
}

fn lines(p: &Preview) -> Vec<String> {
    let all = p.folders[0].plan.changes.iter();
    all.map(|c| match c {
        Change::RemoveFile(rel) | Change::RemoveDir { rel, .. } => format!("-{rel}"),
        c => c.rel().to_string(),
    })
    .collect()
}

#[tokio::test]
async fn a_file_whose_line_is_left_out_keeps_its_text() {
    for (c, _, old) in Copies::all().await {
        // Whichever line it is, should there be more than one about it.
        for line in c.preview().await.folders[0].plan.changes.iter() {
            let untick = |p: &mut Preview| {
                tick_all(p);
                p.folders[0].untick(line.rel());
            };
            c.go(untick).await;
            c.untouched(&old, &format!("without {line:?}"));
        }
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_file_that_nothing_arrives_for_keeps_its_text() {
    use std::os::unix::fs::PermissionsExt;
    for (c, new, old) in Copies::all().await {
        let mode = |m| {
            let to = std::fs::Permissions::from_mode(m);
            std::fs::set_permissions(c.from.join(&new), to).unwrap();
        };
        mode(0o000);
        let (_, s) = c.go(tick_all).await;
        mode(0o644);
        assert_eq!((s.files, s.removed, s.failures.len()), (0, 0, 1), "{s:?}");
        c.untouched(&old, &format!("{:?} of {new:?} failed", c.way));
    }
}

#[tokio::test]
async fn a_transfer_that_is_cancelled_before_it_leaves_the_file_as_it_is() {
    for (c, _, old) in Copies::all().await {
        // Goes first, and takes a while.
        write(&c.from, "A.bin", &"x".repeat(8_000_000));
        let mut p = c.preview().await;
        tick_all(&mut p);
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let cancel = tokio_util::sync::CancellationToken::new();
        let stop = cancel.clone();
        tokio::spawn(async move {
            while let Some(e) = rx.recv().await {
                if matches!(e, Progress::File { .. }) {
                    stop.cancel();
                }
            }
        });
        let mut conn = c.a.open(&c.b).await;
        let ran = transfer::execute(&mut conn, &c.a.shared, p, tx, cancel).await;
        assert!(ran.unwrap_err().to_string().contains("cancelled"));
        wait_for(|| temps(&c.to).is_empty()).await;
        c.untouched(&old, "cancelled");
    }
}

#[tokio::test]
async fn a_new_spelling_arrives_and_nothing_counts_as_removed() {
    for (c, new, _) in Copies::all().await {
        let (p, s) = c.go(tick_all).await;
        assert_eq!(lines(&p), [new.as_str()], "one file is one line");
        assert_eq!((s.files, s.removed, s.failures.len()), (1, 0, 0), "{s:?}");
        assert!(c.told().is_none_or(|n| n == [1, 0, 0]), "{:?}", c.told());
        assert_eq!(listed(&c.to), [&new, "plan.txt"]);
        assert_eq!(read(&c.to, &new), "sent");
        assert!(c.preview().await.files_match(), "nothing is left to do");
    }
}

/// A folder keeps what is in it when it gets another name, so what the other
/// copy no longer has goes by lines of its own, as where only its case
/// changed.
#[tokio::test]
async fn what_only_the_folder_there_has_goes_by_a_line_of_its_own() {
    for (new, old) in PAIRS {
        for way in [Direction::Push, Direction::Pull] {
            let Some(c) = Copies::of((new, old), way).await else {
                continue;
            };
            write(&c.from, &format!("{new}/menu.md"), "sent");
            for file in ["menu.md", "only.md"] {
                let rel = format!("{old}/{file}");
                write(&c.to, &rel, "only there");
                set_mtime(&c.to.join(rel), 1_000_000);
            }
            let only = format!("{old}/only.md");
            let untick = |p: &mut Preview| {
                tick_all(p);
                p.folders[0].untick(&only);
            };
            let (p, s) = c.go(untick).await;
            let want = [new.into(), format!("{new}/menu.md"), format!("-{only}")];
            assert_eq!(lines(&p), want);
            assert_eq!((s.files, s.removed, s.failures.len()), (1, 0, 0), "{s:?}");
            assert_eq!(s.folders, 1);
            assert!(c.told().is_none_or(|n| n == [1, 1, 0]), "{:?}", c.told());
            assert_eq!(listed(&c.to), [new, "plan.txt"]);
            assert_eq!(read(&c.to.join(new), "menu.md"), "sent");
            assert_eq!(read(&c.to.join(new), "only.md"), "only there");

            let (_, s) = c.go(tick_all).await;
            assert_eq!((s.files, s.removed), (0, 1), "{s:?}");
            assert!(c.told().is_none_or(|n| n == [0, 0, 1]), "{:?}", c.told());
            assert_eq!(listed(&c.to.join(new)), ["menu.md"]);
            assert!(c.preview().await.files_match(), "nothing is left to do");
        }
    }
}

/// The record of the last transfer goes on telling whose change it was, by
/// the new name, however often the line is left out.
#[tokio::test]
async fn a_new_spelling_that_is_left_out_is_still_whose_change_it_was() {
    for (new, old) in PAIRS {
        for way in [Direction::Push, Direction::Pull] {
            let Some(c) = Copies::of((new, old), way).await else {
                continue;
            };
            write(&c.from, old, "first");
            c.go(tick_all).await;
            std::fs::rename(c.from.join(old), c.from.join(new)).unwrap();
            // By the times alone the one that is sent would be the later.
            write(&c.to, old, "edited there");
            set_mtime(&c.to.join(old), 1_000_000);
            for time in ["first", "second"] {
                let (p, s) = c.go(|_| {}).await;
                let f = &p.folders[0];
                assert_eq!(f.newer.iter().collect::<Vec<_>>(), [new], "{time}");
                assert!(f.is_unticked(new) && s.unticked == 1, "{time}: {s:?}");
                assert_eq!(read(&c.to, old), "edited there", "{time}");
            }
            assert_eq!(listed(&c.to), [old, "plan.txt"]);
        }
    }
}

/// Writing a folder's name over a file, or a file's over a folder, makes the
/// name anew, so nothing has to be told of the old one.
#[tokio::test]
async fn another_kind_of_thing_takes_the_new_spelling() {
    for (new, old) in PAIRS {
        for way in [Direction::Push, Direction::Pull] {
            let Some(c) = Copies::of((new, old), way).await else {
                continue;
            };
            write(&c.from, new, "a file now");
            write(&c.to, &format!("{old}/a.md"), "in a folder there");
            let (p, s) = c.go(tick_all).await;
            assert_eq!(p.folders[0].replaced.len(), 1, "{p:?}");
            assert!(s.failures.is_empty(), "{:?}", s.failures);
            assert_eq!(listed(&c.to), [new, "plan.txt"]);
            assert_eq!(read(&c.to, new), "a file now");

            std::fs::remove_file(c.from.join(new)).unwrap();
            write(&c.from, &format!("{old}/a.md"), "a folder again");
            c.go(tick_all).await;
            assert_eq!(listed(&c.to), [old, "plan.txt"]);
            assert!(c.preview().await.files_match(), "nothing is left to do");
        }
    }
}

/// Finding out how the disk spells a link's name would follow the link, so
/// not even its case changes by itself.
#[cfg(unix)]
#[tokio::test]
async fn a_link_takes_the_new_spelling_too() {
    let case = ("Current", "current");
    for (new, old) in PAIRS.into_iter().chain([case]) {
        for way in [Direction::Push, Direction::Pull] {
            let Some(c) = Copies::of((new, old), way).await else {
                continue;
            };
            std::os::unix::fs::symlink("plan.txt", c.from.join(new)).unwrap();
            std::os::unix::fs::symlink("elsewhere", c.to.join(old)).unwrap();
            let (p, s) = c.go(tick_all).await;
            assert_eq!(lines(&p), [new]);
            assert_eq!((s.files, s.removed, s.failures.len()), (1, 0, 0), "{s:?}");
            assert_eq!(listed(&c.to), [new, "plan.txt"]);
            let to = std::fs::read_link(c.to.join(new)).unwrap();
            assert_eq!(to, Path::new("plan.txt"));
            assert!(c.preview().await.files_match(), "nothing is left to do");
        }
    }
}
