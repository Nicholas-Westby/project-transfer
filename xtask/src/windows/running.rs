//! Only close copies running from the destination. The image name alone
//! also matches other installations and their updates.

use super::EXE_NAME;
use std::ffi::OsString;
use std::os::windows::ffi::OsStringExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::WAIT_TIMEOUT;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};

/// Keep the handle we checked through the wait and any forced close.
/// Skip processes whose image we can't verify.
fn matching(pid: u32, target: &Path) -> Option<OwnedHandle> {
    let access = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE;
    // SAFETY: no pointers in, and we take ownership only on success.
    let raw = unsafe { OpenProcess(access, 0, pid) };
    if raw.is_null() {
        return None;
    }
    let process = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut name = vec![0u16; 32768];
    let mut len = name.len() as u32;
    // SAFETY: len counts the writable wide characters in name.
    if unsafe { QueryFullProcessImageNameW(raw, 0, name.as_mut_ptr(), &mut len) } == 0 {
        return None;
    }
    let path = PathBuf::from(OsString::from_wide(&name[..len as usize]));
    (path.canonicalize().ok()? == target).then_some(process)
}

fn candidates(image: &str) -> Vec<u32> {
    let Ok(list) = Command::new("tasklist")
        .args(["/FI", &format!("IMAGENAME eq {image}"), "/NH", "/FO", "CSV"])
        .output()
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&list.stdout);
    // The first two quoted columns are the image name and pid.
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split('"');
            if !fields.nth(1)?.eq_ignore_ascii_case(image) {
                return None;
            }
            fields.nth(1)?.parse().ok()
        })
        .collect()
}

/// Wait at most ten seconds in all, then stop just the verified copies
/// that are still running. An update reopens one only if it was running.
pub(super) fn stop_running(target: &Path) -> bool {
    let Ok(target) = target.canonicalize() else {
        return false;
    };
    let mut copies = Vec::new();
    for pid in candidates(EXE_NAME) {
        if let Some(process) = matching(pid, &target) {
            println!("Quitting {}", target.display());
            let _ = Command::new("taskkill")
                .arg("/PID")
                .arg(pid.to_string())
                .status();
            copies.push(process);
        }
    }
    let deadline = Instant::now() + Duration::from_secs(10);
    for process in &copies {
        let ms = deadline
            .saturating_duration_since(Instant::now())
            .as_millis() as u32;
        let raw = process.as_raw_handle();
        // SAFETY: the owned process handle stays open throughout.
        unsafe {
            if WaitForSingleObject(raw, ms) == WAIT_TIMEOUT {
                TerminateProcess(raw, 1);
                WaitForSingleObject(raw, 500);
            }
        }
    }
    !copies.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_image_name_in_another_folder_does_not_match() {
        let here = std::env::current_exe().unwrap().canonicalize().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let other = dir.path().join(here.file_name().unwrap());
        std::fs::write(&other, b"other").unwrap();
        let pid = std::process::id();
        assert!(candidates(here.file_name().unwrap().to_str().unwrap()).contains(&pid));
        assert!(matching(pid, &here).is_some());
        assert!(matching(pid, &other.canonicalize().unwrap()).is_none());
    }
}
