//! What macOS says of itself and of the Mac it runs on.

use super::{Fact, cores, fact, memory, processor};
use std::ffi::{CStr, CString};

pub use super::macos_volumes::{on_network, volumes};

pub fn system() -> Vec<Fact> {
    let version = text("kern.osproductversion").unwrap_or_default();
    let build = text("kern.osversion").unwrap_or_default();
    let threads = number("hw.logicalcpu").unwrap_or(1) as usize;
    let of_it = cores(number("hw.physicalcpu").map(|n| n as usize), threads);
    let name = processor(&text("machdep.cpu.brand_string").unwrap_or_default());
    // Of the Mac, also where this program was built for the other kind.
    let arm = number("hw.optional.arm64") == Some(1);
    let mut all = vec![
        fact("OS", format!("macOS {version}, build {build}")),
        fact("Architecture", if arm { "arm64" } else { "x86_64" }),
        fact("Processor", format!("{name}, {of_it}")),
    ];
    if let Some(bytes) = number("hw.memsize") {
        let free = free_memory().map(|n| format!(", {} free", memory(n)));
        all.push(fact("Memory", memory(bytes) + &free.unwrap_or_default()));
    }
    all
}

/// What no program uses, as Activity Monitor has it: the pages that hold
/// nothing, and those that only keep files at hand. The kernel's own level
/// of what is free also counts what programs use and it could still squeeze
/// or move to the disk, which is most of it.
fn free_memory() -> Option<u64> {
    let pages = [
        "vm.page_free_count",
        "vm.page_pageable_external_count",
        "vm.page_purgeable_count",
    ];
    let pages: Option<u64> = pages.into_iter().map(number).sum();
    Some(pages? * number("hw.pagesize")?)
}

/// The text that the kernel keeps under `name`.
fn text(name: &str) -> Option<String> {
    let mut buf = [0u8; 256];
    let len = kept(name, &mut buf)?;
    let text = CStr::from_bytes_until_nul(&buf[..len]).ok()?;
    let text = text.to_string_lossy().trim().to_string();
    (!text.is_empty()).then_some(text)
}

/// The number under `name`, of 4 or 8 bytes.
fn number(name: &str) -> Option<u64> {
    let mut buf = [0u8; 8];
    match kept(name, &mut buf)? {
        4 => Some(u32::from_ne_bytes(buf[..4].try_into().ok()?).into()),
        8 => Some(u64::from_ne_bytes(buf)),
        _ => None,
    }
}

fn kept(name: &str, to: &mut [u8]) -> Option<usize> {
    let name = CString::new(name).ok()?;
    let mut len = to.len();
    // SAFETY: the name ends with a zero, and `to` has room for `len` bytes.
    let result = unsafe {
        let to = to.as_mut_ptr().cast();
        libc::sysctlbyname(name.as_ptr(), to, &mut len, std::ptr::null_mut(), 0)
    };
    (result == 0).then_some(len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_mac_says_what_it_is() {
        let all = system();
        let of = |name: &str| &all.iter().find(|(n, _)| n == name).unwrap().1;
        assert!(of("OS").starts_with("macOS 1") || of("OS").starts_with("macOS 2"));
        assert!(of("Processor").contains(" core"), "{}", of("Processor"));
        assert!(of("Memory").contains(" GB, "), "{}", of("Memory"));
        assert_eq!(number("no.such.number"), None);
        assert_eq!(text("no.such.text"), None);
    }

    /// What is free and what programs hold can't be more than there is.
    #[test]
    fn what_programs_use_is_not_free() {
        let of = |name: &str| number(name).unwrap();
        // What the system may take back is free, though a program holds it.
        let own = of("vm.page_pageable_internal_count") - of("vm.page_purgeable_count");
        let used = (own + of("vm.page_wired_count")) * of("hw.pagesize");
        let (all, free) = (of("hw.memsize"), free_memory().unwrap());
        // Counted one after the other, while others go on.
        let said = format!("{free} free and {used} used of {all}");
        assert!(free > 0 && free + used < all / 100 * 102, "{said}");
    }
}
