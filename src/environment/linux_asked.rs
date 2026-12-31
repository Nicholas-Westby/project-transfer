//! What this Linux system answers when it is asked about itself.

use super::*;
use crate::environment::leads_to::leads_to;
use crate::environment::{Fact, HERE, cores, fact, memory, on_the_network, processor, volume};
use std::ffi::{CStr, CString};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

pub fn system() -> Vec<Fact> {
    let read = |path: &str| std::fs::read_to_string(path).unwrap_or_default();
    let kernel = read("/proc/sys/kernel/osrelease");
    let mut os = name(&read("/etc/os-release")).unwrap_or_else(|| "Linux".into());
    if kernel.to_lowercase().contains("microsoft") {
        os += ", under WSL";
    }
    if ["/run/.containerenv", "/.dockerenv"]
        .iter()
        .any(|f| Path::new(f).exists())
    {
        os += ", in a container";
    }
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let (model, there) = processor_in(&read("/proc/cpuinfo"));
    // A board, where the processor has no name.
    let board = read("/sys/firmware/devicetree/base/model");
    let model = model.unwrap_or_else(|| board.trim_end_matches('\0').to_string());
    // A container may get fewer of them than there are.
    let of_it = cores(there.filter(|n| *n <= threads), threads);
    let model = match processor(&model) {
        model if model.is_empty() => of_it,
        model => format!("{model}, {of_it}"),
    };
    let mut all = vec![fact("OS", os), fact("Kernel", kernel.trim())];
    all.extend(c_library().map(|v| fact("C library", v)));
    all.push(fact("Architecture", machine()));
    all.push(fact("Processor", model));
    let meminfo = read("/proc/meminfo");
    let of = |key| kept(&meminfo, key);
    if let (Some(total), Some(free)) = (of("MemTotal"), of("MemAvailable")) {
        let limit = read("/sys/fs/cgroup/memory.max").trim().parse::<u64>().ok();
        let most = match limit.filter(|most| *most < total) {
            Some(most) => format!(", of which this container gets {}", memory(most)),
            None => String::new(),
        };
        let said = format!("{}, {} free{most}", memory(total), memory(free));
        all.push(fact("Memory", said));
    }
    all
}

/// Which one programs are linked with: one that was built with a newer
/// one doesn't start.
fn c_library() -> Option<String> {
    #[cfg(target_env = "gnu")]
    // SAFETY: it returns a text that lasts as long as the program.
    return Some(format!("glibc {}", unsafe {
        CStr::from_ptr(libc::gnu_get_libc_version()).to_string_lossy()
    }));
    #[cfg(not(target_env = "gnu"))]
    None
}

fn machine() -> String {
    let mut name = std::mem::MaybeUninit::<libc::utsname>::uninit();
    // SAFETY: the structure is ours, and only read once it is filled.
    unsafe {
        if libc::uname(name.as_mut_ptr()) != 0 {
            return std::env::consts::ARCH.into();
        }
        CStr::from_ptr(name.assume_init_ref().machine.as_ptr())
            .to_string_lossy()
            .into_owned()
    }
}

/// Whether `folder` is on another computer, or leads to one by a link on its
/// way. That computer isn't asked.
pub fn on_network(folder: &Path) -> bool {
    let info = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    leads_to(folder, |at| lies_away(&info, &at.to_string_lossy()))
}

pub fn volumes(here: Option<&Path>) -> Vec<Fact> {
    let device = |p: &Path| p.metadata().ok().map(|m| m.dev());
    let here = here.and_then(device);
    let home = std::env::home_dir().unwrap_or_default();
    let info = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    let one = |m: Mount| {
        let name = called(&m.at, &home.to_string_lossy());
        if away(&m.system) {
            // By its number, as one that is away would not answer.
            let mine = here.is_some_and(|dev| numbered(dev) == m.device);
            return Some(fact(&name, on_the_network(mine)));
        }
        let (all, free) = room(&m.at)?;
        let label = label(&m.source).filter(|l| *l != name);
        let named = match label {
            Some(label) => format!("{name} {label}"),
            None => name,
        };
        let mine = here.is_some() && device(Path::new(&m.at)) == here;
        let mine = if mine { HERE } else { "" };
        Some(fact(&named, volume(&m.system, all, free, &[mine])))
    };
    mounts(&info).into_iter().filter_map(one).collect()
}

/// A device's number as `mountinfo` has it.
fn numbered(dev: u64) -> String {
    format!("{}:{}", libc::major(dev), libc::minor(dev))
}

/// How large the volume at `at` is, and what is free for its user.
fn room(at: &str) -> Option<(u64, u64)> {
    let at = CString::new(at).ok()?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: the path ends with a zero, and the structure is ours and
    // only read once it is filled.
    let stat = unsafe {
        if libc::statvfs(at.as_ptr(), stat.as_mut_ptr()) != 0 {
            return None;
        }
        stat.assume_init()
    };
    #[allow(clippy::unnecessary_cast)] // Not 64 bits on every computer.
    let (block, all, free) = (
        stat.f_frsize as u64,
        stat.f_blocks as u64,
        stat.f_bavail as u64,
    );
    (all > 0).then_some((all * block, free * block))
}

/// What its user called the volume on `device`.
fn label(device: &str) -> Option<String> {
    let device = Path::new(device).canonicalize().ok()?;
    let all = std::fs::read_dir("/dev/disk/by-label").ok()?;
    let is = |e: &std::fs::DirEntry| e.path().canonicalize().is_ok_and(|p| p == device);
    let name = all.flatten().find(is)?.file_name();
    Some(name.to_string_lossy().replace("\\x20", " "))
}
