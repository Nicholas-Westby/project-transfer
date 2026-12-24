//! Has Explorer show the icon of the program just installed. It keeps a
//! picture for each shortcut and doesn't notice that the program behind one
//! was replaced, so a copy pinned to the taskbar kept the icon it had when
//! it was pinned, also while it ran.

use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use windows_sys::Win32::UI::Shell::{SHCNE_UPDATEITEM, SHCNF_FLUSH, SHCNF_PATHW, SHChangeNotify};

/// Where the shortcuts are that this user pinned to the taskbar.
const PINNED: &str = r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar";

/// Tells Explorer that the program at `exe` changed, and with it the
/// shortcuts that may lead to it: the pinned ones and `menu`.
pub(super) fn refresh(appdata: &Path, exe: &Path, menu: &Path) {
    for path in changed(appdata, exe, menu) {
        tell(&path);
    }
}

/// The program first: a shortcut's picture is made from it. Of the pinned
/// ones every shortcut, as its user may have renamed the app's. For another
/// program's, Explorer only reads the same icon again.
fn changed(appdata: &Path, exe: &Path, menu: &Path) -> Vec<PathBuf> {
    let pinned = std::fs::read_dir(appdata.join(PINNED));
    let pinned = pinned.into_iter().flatten().flatten().map(|e| e.path());
    let is_link = |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"));
    let mut all = vec![exe.to_owned()];
    all.extend(pinned.filter(is_link));
    all.push(menu.to_owned());
    all
}

fn tell(path: &Path) {
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // Waits until Explorer has it: the installer ends soon after.
    let how = SHCNF_PATHW | SHCNF_FLUSH;
    // SAFETY: a path that ends in a zero and outlives the call, and no
    // second one, as this event has none.
    unsafe {
        SHChangeNotify(
            SHCNE_UPDATEITEM as i32,
            how,
            wide.as_ptr().cast(),
            std::ptr::null(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explorer_hears_of_the_program_before_any_shortcut_to_it() {
        let appdata = tempfile::tempdir().unwrap();
        let (exe, menu) = (Path::new("app.exe"), Path::new("menu.lnk"));
        // Nothing was ever pinned.
        assert_eq!(changed(appdata.path(), exe, menu), [exe, menu]);
        let folder = appdata.path().join(PINNED);
        std::fs::create_dir_all(&folder).unwrap();
        for name in ["Renamed by its user.lnk", "Editor.LNK", "desktop.ini"] {
            std::fs::write(folder.join(name), "").unwrap();
        }
        let mut all = changed(appdata.path(), exe, menu);
        assert_eq!((all.remove(0), all.pop()), (exe.into(), Some(menu.into())));
        all.sort();
        let pinned = ["Editor.LNK", "Renamed by its user.lnk"];
        assert_eq!(all, pinned.map(|n| folder.join(n)));
    }

    /// The call is made for real. Explorer takes what no longer exists
    /// without a word, so an install can't fail over an icon.
    #[test]
    fn telling_of_what_is_not_there_is_no_error() {
        let dir = tempfile::tempdir().unwrap();
        let gone = |name: &str| dir.path().join(name);
        refresh(dir.path(), &gone("It\u{2019}s gone.exe"), &gone("gone.lnk"));
    }
}
