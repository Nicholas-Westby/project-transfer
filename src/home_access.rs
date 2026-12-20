//! Windows gives a new file the permissions of the folder it is made in,
//! where the other systems are told file by file (`write_atomic_private`,
//! the recovery and run-files folders). Under the user's profile that keeps
//! the data home to its user. Where `PROJECT_TRANSFER_HOME` points somewhere
//! else it may not: the control API's token, the identity key and what
//! recovery keeps would be for every account the folders above let in. So a
//! data home that takes its permissions from above gets its own, once: its
//! user, the system and the administrators, as a profile has them, for all
//! that is in it and all that comes. One that has its own is left as it is.

use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, LocalFree};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
    GetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows_sys::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, GetSecurityDescriptorControl, GetSecurityDescriptorDacl,
    GetTokenInformation, OBJECT_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR, SE_DACL_PROTECTED, TOKEN_QUERY, TOKEN_USER, TokenUser,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

/// What the system allocated for an answer, freed when done with.
struct Local(*mut core::ffi::c_void);

impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: a pointer that a call said to free this way, held by
        // nothing else, or null, which is freed as nothing.
        unsafe { LocalFree(self.0) };
    }
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn failed(code: u32) -> io::Error {
    io::Error::from_raw_os_error(code as i32)
}

/// The security descriptor of what is at `path`, with its list of who may
/// do what.
fn descriptor(path: &[u16]) -> io::Result<Local> {
    let mut found: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: a NUL-ended name, null for each part not asked for, and a
    // place for the descriptor, which the caller frees.
    let code = unsafe {
        GetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
            &raw mut found,
        )
    };
    match code {
        ERROR_SUCCESS => Ok(Local(found)),
        code => Err(failed(code)),
    }
}

/// Whether what is at `path` has permissions of its own, which nothing the
/// folders above pass down is added to.
fn own(path: &[u16]) -> io::Result<bool> {
    let held = descriptor(path)?;
    let (mut control, mut revision) = (0u16, 0u32);
    // SAFETY: the descriptor lives as long as `held`, and both places for
    // an answer are this call's own.
    let ok = unsafe { GetSecurityDescriptorControl(held.0, &raw mut control, &raw mut revision) };
    match ok {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(control & SE_DACL_PROTECTED != 0),
    }
}

/// The account this program runs as, the way a list of permissions is
/// written names one.
fn user() -> io::Result<String> {
    let mut token: HANDLE = null_mut();
    // SAFETY: this process's own handle, which needs no closing, and a
    // place for the token.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    // Room for the account's entry and the SID it points to, which is 68
    // bytes at most, aligned as the entry's pointer needs.
    let mut told = [0u64; 32];
    let mut filled = 0u32;
    // SAFETY: the buffer is as large as the call is told it is.
    let ok = unsafe {
        GetTokenInformation(
            token,
            TokenUser,
            told.as_mut_ptr().cast(),
            size_of_val(&told) as u32,
            &raw mut filled,
        )
    };
    let read = match ok {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    };
    // SAFETY: the token opened above, closed once.
    unsafe { CloseHandle(token) };
    read?;
    // SAFETY: the call filled the buffer with one such entry, for which
    // the buffer is large enough and aligned.
    let sid = unsafe { (*told.as_ptr().cast::<TOKEN_USER>()).User.Sid };
    let mut text: *mut u16 = null_mut();
    // SAFETY: the SID is in `told`, and `text` takes a string to free.
    if unsafe { ConvertSidToStringSidW(sid, &raw mut text) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(written(Local(text.cast())))
}

/// The text of a NUL-ended string the system allocated.
fn written(text: Local) -> String {
    let start: *const u16 = text.0.cast();
    // SAFETY: the string ends with a NUL, and nothing past it is read.
    let len = (0..).take_while(|&i| unsafe { *start.add(i) } != 0).count();
    // SAFETY: `len` units before that NUL, alive until `text` is dropped.
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(start, len) })
}

/// Gives what is at `path` the permissions `list` spells, by `info` in
/// place of what it had or with it.
fn set(path: &[u16], list: &str, info: OBJECT_SECURITY_INFORMATION) -> io::Result<()> {
    let list = wide(OsStr::new(list));
    let mut made: PSECURITY_DESCRIPTOR = null_mut();
    // SAFETY: a NUL-ended text, a place for the descriptor it spells,
    // which is freed below, and null for a size nobody asked for.
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            list.as_ptr(),
            SDDL_REVISION_1,
            &raw mut made,
            null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let held = Local(made);
    let (mut present, mut defaulted) = (0, 0);
    let mut entries: *mut ACL = null_mut();
    // SAFETY: the descriptor lives as long as `held`, and the list found
    // points into it.
    let ok = unsafe {
        GetSecurityDescriptorDacl(
            held.0,
            &raw mut present,
            &raw mut entries,
            &raw mut defaulted,
        )
    };
    if ok == 0 || present == 0 || entries.is_null() {
        return Err(io::Error::other("the permissions hold no list"));
    }
    // SAFETY: a NUL-ended name and a list that outlives the call; null
    // leaves the owner, the group and the audit list as they are.
    let code = unsafe {
        SetNamedSecurityInfoW(
            path.as_ptr(),
            SE_FILE_OBJECT,
            info,
            null_mut(),
            null_mut(),
            entries,
            null(),
        )
    };
    match code {
        ERROR_SUCCESS => Ok(()),
        code => Err(failed(code)),
    }
}

/// Gives the folder `dir` permissions of its own unless it has them.
pub fn keep(dir: &Path) -> io::Result<()> {
    let name = wide(dir.as_os_str());
    if own(&name)? {
        return Ok(());
    }
    // Everything (FA) in this folder, its files (OI) and its folders (CI)
    // for its user, the system (SY) and the administrators (BA). The
    // system passes the same down to what the folder holds already.
    let list = format!(
        "D:(A;OICI;FA;;;{})(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)",
        user()?
    );
    let own = DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION;
    set(&name, &list, own)
}

#[cfg(test)]
#[path = "home_access_tests.rs"]
mod tests;
