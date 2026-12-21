use super::*;
use std::path::PathBuf;

/// A link at `link` to the folder `to`, of the kind any account can make:
/// on Windows a junction, since a symbolic link needs a privilege there.
pub(in crate::transfer) fn link_to_folder(link: &Path, to: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, link).unwrap();
    #[cfg(windows)]
    {
        let made = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(to)
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&made.stderr);
        assert!(made.status.success(), "{said}");
    }
}

/// A project folder that holds nothing but `name`, a link to a folder
/// outside it, and that folder, which holds one file.
pub(in crate::transfer) struct Linked {
    _temp: tempfile::TempDir,
    pub root: PathBuf,
    pub link: PathBuf,
    kept: PathBuf,
}

impl Linked {
    pub fn new(name: &str) -> Linked {
        let temp = tempfile::tempdir().unwrap();
        let (root, outside) = (temp.path().join("root"), temp.path().join("outside"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        let kept = outside.join("kept.txt");
        std::fs::write(&kept, "kept").unwrap();
        let link = root.join(name);
        link_to_folder(&link, &outside);
        Linked {
            _temp: temp,
            root,
            link,
            kept,
        }
    }

    /// The names in the project folder, with what the link led to checked
    /// to be as it was.
    pub fn names(&self) -> Vec<String> {
        assert_eq!(std::fs::read_to_string(&self.kept).unwrap(), "kept");
        let mut v: Vec<String> = std::fs::read_dir(&self.root)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        v.sort();
        v
    }
}

#[test]
fn a_link_to_a_folder_goes_and_the_folder_stays() {
    let l = Linked::new("link");
    unlink(&l.link).unwrap();
    assert!(l.names().is_empty());
}

#[test]
fn a_file_goes_as_a_file() {
    let t = tempfile::tempdir().unwrap();
    let f = t.path().join("f");
    std::fs::write(&f, "x").unwrap();
    assert!(!folder_link(&f));
    unlink(&f).unwrap();
    assert!(std::fs::symlink_metadata(&f).is_err());
    assert!(unlink(&f).is_err(), "nothing is there to remove");
}
