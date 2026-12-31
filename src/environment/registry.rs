//! Values of the Windows registry, where the system and its programs keep
//! what version they are.

use windows_sys::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, REG_ROUTINE_FLAGS, RRF_RT_REG_DWORD,
    RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW,
};

/// Whose settings.
#[derive(Clone, Copy)]
pub enum Key {
    Machine,
    User,
}

impl Key {
    fn root(self) -> HKEY {
        match self {
            Key::Machine => HKEY_LOCAL_MACHINE,
            Key::User => HKEY_CURRENT_USER,
        }
    }
}

/// The text `name` of the key at `path`.
pub fn text(key: Key, path: &str, name: &str) -> Option<String> {
    let mut buf = [0u16; 512];
    let size = size_of_val(&buf) as u32;
    let read = value(
        key,
        path,
        name,
        RRF_RT_REG_SZ,
        buf.as_mut_ptr().cast(),
        size,
    )?;
    let len = (read as usize / 2).min(buf.len());
    let end = buf[..len].iter().position(|c| *c == 0).unwrap_or(len);
    let text = String::from_utf16_lossy(&buf[..end]).trim().to_string();
    (!text.is_empty()).then_some(text)
}

pub fn number(key: Key, path: &str, name: &str) -> Option<u32> {
    let mut n = 0u32;
    let to = (&raw mut n).cast();
    value(
        key,
        path,
        name,
        RRF_RT_REG_DWORD,
        to,
        size_of::<u32>() as u32,
    )
    .map(|_| n)
}

/// Reads up to `size` bytes to `to`, and says how many there were.
fn value(
    key: Key,
    path: &str,
    name: &str,
    kind: REG_ROUTINE_FLAGS,
    to: *mut core::ffi::c_void,
    mut size: u32,
) -> Option<u32> {
    let (path, name) = (wide(path), wide(name));
    // SAFETY: both names end with a zero, `to` has room for `size` bytes,
    // which its callers own, and nothing of it is kept.
    let result = unsafe {
        RegGetValueW(
            key.root(),
            path.as_ptr(),
            name.as_ptr(),
            kind,
            std::ptr::null_mut(),
            to,
            &mut size,
        )
    };
    (result == 0).then_some(size)
}

/// The text `name` of every key right under the one at `path`.
pub fn texts(key: Key, path: &str, name: &str) -> Vec<String> {
    let under = under(key, path);
    let each = under
        .iter()
        .map(|k| text(key, &format!("{path}\\{k}"), name));
    each.flatten().collect()
}

fn under(key: Key, path: &str) -> Vec<String> {
    let mut open: HKEY = std::ptr::null_mut();
    let path = wide(path);
    // SAFETY: the name ends with a zero, and `open` is ours to write.
    if unsafe { RegOpenKeyExW(key.root(), path.as_ptr(), 0, KEY_READ, &mut open) } != 0 {
        return Vec::new();
    }
    let mut names = Vec::new();
    // The longest name of a key has 255 characters.
    let mut buf = [0u16; 256];
    for n in 0.. {
        let mut len = buf.len() as u32;
        let (class, class_len) = (std::ptr::null_mut(), std::ptr::null_mut());
        let (kept, time) = (std::ptr::null(), std::ptr::null_mut());
        // SAFETY: `open` is an open key, `buf` has room for `len` characters,
        // and what isn't asked for may be null.
        let result = unsafe {
            let to = buf.as_mut_ptr();
            RegEnumKeyExW(open, n, to, &mut len, kept, class, class_len, time)
        };
        if result != 0 {
            break;
        }
        names.push(String::from_utf16_lossy(&buf[..len as usize]));
    }
    // SAFETY: opened above, and closed once.
    unsafe { RegCloseKey(open) };
    names
}

/// `text` as Windows reads it, with a zero at its end.
pub fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_what_is_there_and_nothing_else() {
        let now = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
        let build = text(Key::Machine, now, "CurrentBuildNumber").unwrap();
        assert!(build.parse::<u32>().unwrap() >= 10_240, "{build}");
        assert!(number(Key::Machine, now, "UBR").is_some());
        assert_eq!(text(Key::Machine, now, "No such value"), None);
        assert_eq!(number(Key::Machine, now, "ProductName"), None, "no number");
        let cores = r"HARDWARE\DESCRIPTION\System\CentralProcessor";
        let names = texts(Key::Machine, cores, "ProcessorNameString");
        assert!(!names.is_empty());
        assert!(texts(Key::User, r"Software\No such key", "Name").is_empty());
    }
}
