use super::*;
use crate::ignore_rules::{IgnoreSpec, Matcher};
use crate::manifest::scan;
use crate::recovery::{Preferences, Spare};
use crate::store::Store;
use crate::transfer::Applier;
use crate::transfer::takes::Takes;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

pub(in crate::transfer) struct Folder {
    dir: tempfile::TempDir,
    pub applier: Applier,
}

/// A folder with these files as a pass found it. What happens to it from
/// here on, its scan doesn't know.
pub(in crate::transfer) fn found(files: &[(&str, &str)]) -> Folder {
    found_until(files, Default::default())
}

/// The same for a pass that `over` ends.
pub(in crate::transfer) fn found_until(files: &[(&str, &str)], over: CancellationToken) -> Folder {
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("garden");
    std::fs::create_dir(&at).unwrap();
    for (rel, text) in files {
        put(&at, rel, text);
    }
    let spec = IgnoreSpec {
        patterns: vec!["build/".into(), ".DS_Store".into()],
        ..Default::default()
    };
    let scanned = scan(&at, &Matcher::new(&spec).unwrap(), false).unwrap();
    let scanned = AsScanned::of(at.clone(), &scanned);
    let applier = Applier::new(at).for_pass(by(scanned, &Arc::default()));
    let applier = applier.until(over);
    Folder { dir, applier }
}

fn by(found: AsScanned, spare: &Arc<Spare>) -> ByPass {
    ByPass {
        found: Arc::new(found),
        spare: spare.clone(),
        taken: Default::default(),
    }
}

pub(in crate::transfer) fn put(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

impl Folder {
    pub fn root(&self) -> PathBuf {
        self.dir.path().join("garden")
    }

    pub fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.root().join(rel)).unwrap_or_default()
    }

    fn write(&self, rel: &str, text: &str) -> io::Result<()> {
        let mut file = self.applier.begin_file(rel)?;
        file.write(text.as_bytes())?;
        file.finish(1_700_000_000_000, None).map(drop)
    }
}

#[test]
fn what_the_scan_found_is_written_over_and_removed() {
    let f = found(&[("plan.md", "old"), ("notes/a.md", "a"), ("notes/b.md", "b")]);
    f.write("plan.md", "new").unwrap();
    f.write("fresh.md", "fresh").unwrap();
    // Again, as the pass itself wrote what is there now.
    f.write("plan.md", "newer").unwrap();
    f.applier.remove("notes", true).unwrap();
    assert_eq!(
        (&*f.read("plan.md"), &*f.read("fresh.md")),
        ("newer", "fresh")
    );
    assert!(!f.root().join("notes").exists());
}

#[test]
fn a_file_saved_there_since_the_scan_stays() {
    let f = found(&[("plan.md", "old"), ("gone.md", "old")]);
    put(&f.root(), "plan.md", "saved there");
    put(&f.root(), "gone.md", "saved there");
    put(&f.root(), "fresh.md", "made there");
    for rel in ["plan.md", "fresh.md"] {
        let why = f.write(rel, "from here").unwrap_err().to_string();
        assert!(why.contains("changed just now"), "{rel}: {why}");
    }
    assert!(f.applier.remove("gone.md", false).is_err());
    assert!(f.applier.set_mtime("plan.md", 5).is_err());
    assert!(f.applier.make_dir("plan.md").is_err());
    assert_eq!(f.read("plan.md"), "saved there");
    assert_eq!(f.read("gone.md"), "saved there");
    assert_eq!(f.read("fresh.md"), "made there");
    let left = std::fs::read_dir(f.root()).unwrap().count();
    assert_eq!(left, 3, "no temp file is left");
}

#[test]
fn a_folder_goes_only_with_nothing_new_in_it() {
    let files = [("notes/a.md", "a"), ("notes/deep/b.md", "b")];
    let f = found(&files);
    put(&f.root(), "notes/deep/c.md", "made there");
    assert!(f.applier.remove("notes", true).is_err());
    assert!(f.write("notes", "a file now").is_err());
    assert_eq!(f.read("notes/a.md"), "a");

    // Ignored files are nobody's to lose either, but for the system's own.
    let f = found(&files);
    put(&f.root(), "notes/build/out.bin", "built there");
    assert!(f.applier.remove("notes", true).is_err());
    let f = found(&files);
    put(&f.root(), "notes/.DS_Store", "x");
    f.applier.remove("notes", true).unwrap();
    assert!(!f.root().join("notes").exists());
}

/// Nothing is lost with one, and no scan lists it.
#[cfg(unix)]
#[test]
fn a_folder_goes_with_the_sockets_in_it() {
    let f = found(&[("notes/a.md", "a")]);
    let at = f.root().join("notes/socket");
    let _socket = std::os::unix::net::UnixListener::bind(at).unwrap();
    f.applier.remove("notes", true).unwrap();
    assert!(!f.root().join("notes").exists());
}

/// Names go by how the disk takes them, so a file that got its name in
/// another case is still the one that was found, where there is one.
#[test]
fn a_name_counts_whatever_its_case() {
    let f = found(&[("Plan.md", "old")]);
    if f.root().join("plan.md").exists() {
        f.write("plan.md", "new").unwrap();
        assert_eq!(f.read("Plan.md"), "new");
    }
}

/// A folder whose files passes replace, with the history they keep.
pub(in crate::transfer) struct Passes {
    dir: tempfile::TempDir,
    pub store: Store,
    spare: Arc<Spare>,
    pub project: crate::model::Project,
}

impl Passes {
    pub fn over(rel: &str, text: &str) -> Passes {
        let dir = tempfile::tempdir().unwrap();
        put(&dir.path().join("garden"), rel, text);
        Passes {
            store: Store::open_at(dir.path().join("home")).unwrap(),
            spare: Default::default(),
            project: crate::model::Project {
                id: uuid::Uuid::new_v4(),
                name: "Garden".into(),
                primary: uuid::Uuid::new_v4(),
                folders: Vec::new(),
                commands: Vec::new(),
                last_transfer: None,
                description: Default::default(),
            },
            dir,
        }
    }

    pub fn root(&self) -> PathBuf {
        self.dir.path().join("garden")
    }

    /// The history may take so many megabytes.
    pub fn limit(&self, limit_mb: u32) {
        let prefs = Preferences {
            enabled: true,
            limit_mb,
        };
        self.store.recovery.configure(prefs).unwrap();
    }

    fn look(&self) -> Manifest {
        let all = Matcher::new(&IgnoreSpec::default()).unwrap();
        scan(&self.root(), &all, false).unwrap()
    }

    /// One more pass, once it looked at the folder.
    pub fn begins(&self) -> Applier {
        let found = AsScanned::of(self.root(), &self.look());
        let applier = Applier::receiving(self.root(), &self.store, &self.project).unwrap();
        applier.for_pass(by(found, &self.spare))
    }

    /// What such a pass goes by.
    pub fn takes(&self) -> Takes {
        self.takes_until(Default::default())
    }

    pub fn takes_until(&self, over: CancellationToken) -> Takes {
        let found = AsScanned::of(self.root(), &self.look());
        let kept = self.store.recovery.capture(&self.root(), &self.project);
        let pass = by(found, &self.spare);
        Takes::keeping(kept).for_pass(pass).until(over)
    }

    pub fn pass(&self, rel: &str, text: &str) -> Applier {
        let applier = self.begins();
        let mut file = applier.begin_file(rel).unwrap();
        file.write(text.as_bytes()).unwrap();
        file.finish(1_700_000_000_000 + text.len() as i64, None)
            .unwrap();
        applier
    }

    /// The size of each version that is kept, the newest first.
    pub fn kept(&self) -> Vec<u64> {
        let all = self.store.recovery.list().unwrap().versions;
        all.iter().map(|v| v.size).collect()
    }
}

/// A file that is saved every few seconds would otherwise fill the history.
#[test]
fn passes_keep_what_they_did_not_write_and_little_of_what_they_did() {
    let p = Passes::over("plan.md", "made there");
    p.pass("plan.md", "1");
    p.pass("plan.md", "12");
    p.pass("plan.md", "123");
    assert_eq!(p.kept(), ["made there".len() as u64], "only what was there");
    // Written there by someone else since: theirs is kept too.
    put(&p.root(), "plan.md", "made there again");
    p.pass("plan.md", "1234");
    let own = "made there again".len() as u64;
    assert_eq!(p.kept(), [own, "made there".len() as u64]);
    // A removal keeps the last of it, as nothing is left there then.
    let applier = p.pass("plan.md", "12345");
    applier.remove("plan.md", false).ok();
    let removed = p.pass("other.md", "x");
    removed.remove("plan.md", false).unwrap();
    assert_eq!(p.kept()[0], 5);
}

/// From the moment a file has its name its user can save it, or a program
/// that formats what is new. Taken for the pass's own, that would go with
/// the next one, and no version be kept.
#[test]
fn a_save_as_the_file_arrives_is_not_taken_for_what_the_pass_wrote() {
    // As long as what came, so that its time alone tells the two apart, and
    // longer.
    for text in ["its user's", "its user's own"] {
        let p = Passes::over("plan.md", "what was there before");
        let sent = 1_700_000_000_000;
        let mut file = p.begins().begin_file("plan.md").unwrap();
        file.write(b"from there").unwrap();
        let saved = |tmp: &Path, dest: &Path| {
            std::fs::rename(tmp, dest)?;
            std::fs::write(dest, text)
        };
        file.finish_by(sent, None, saved).unwrap();
        let own = p.spare.left_it(&p.root().join("plan.md"));
        let mut next = p.look();
        p.spare.times_as_sent(&p.root(), &mut next);
        let at = |e: &Kind| matches!(e, Kind::File { mtime_ms, .. } if *mtime_ms == sent);
        let as_sent = at(&next.entries[0].kind);
        p.pass("plan.md", "from there again");
        let kept = vec![text.len() as u64, 21];
        assert_eq!((own, as_sent, p.kept()), (false, false, kept), "{text}");
    }
}

/// The history copies what goes, which takes a while for a large file, and
/// its user goes on meanwhile.
#[test]
fn a_save_while_a_version_is_kept_stays() {
    type Step = fn(&Applier) -> io::Result<()>;
    fn write(a: &Applier, rel: &str) -> io::Result<()> {
        let mut file = a.begin_file(rel)?;
        file.write(b"from there")?;
        file.finish(1_700_000_000_000, None).map(drop)
    }
    let steps: &[(&str, Step)] = &[
        ("a file over it", |a| write(a, "trip/film.bin")),
        ("its removal", |a| a.remove("trip/film.bin", false)),
        ("a folder over it", |a| a.make_dir("trip/film.bin")),
        ("its folder's removal", |a| a.remove("trip", true)),
        ("a file over its folder", |a| write(a, "trip")),
        #[cfg(unix)]
        ("a link over it", |a| a.make_symlink("trip/film.bin", "x")),
        #[cfg(unix)]
        ("a link over its folder", |a| a.make_symlink("trip", "x")),
    ];
    for (what, step) in steps {
        let p = Passes::over("trip/film.bin", &"0123456789abcdef".repeat(1 << 20));
        let path = p.root().join("trip/film.bin");
        let (history, at) = (p.dir.path().join("home/recovery"), path.clone());
        let applier = p.begins();
        let user = std::thread::spawn(move || {
            let end = std::time::Instant::now() + std::time::Duration::from_secs(60);
            let copies = || std::fs::read_dir(&history).is_ok_and(|mut d| d.next().is_some());
            while !copies() && std::time::Instant::now() < end {}
            // The way most programs save: a new file takes the old one's
            // place.
            let beside = at.with_extension("new");
            std::fs::write(&beside, "its user's")?;
            std::fs::rename(beside, at)
        });
        let went = step(&applier);
        let saved = user.join().unwrap();
        let now = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(now, "its user's", "{what}: {went:?}, {saved:?}");
    }
}
