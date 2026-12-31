//! What Windows says of itself and of the computer it runs on.

use super::ask::{Answer, ask};
use super::registry::{Key, number, text};
use super::tools::Tools;
use super::{Fact, cores, fact, memory, processor};
use std::path::PathBuf;
use std::time::Instant;
use windows_sys::Win32::Foundation::{HANDLE_FLAG_INHERIT, SetHandleInformation};
use windows_sys::Win32::System::Console::{GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows_sys::Win32::System::SystemInformation::{
    GetLogicalProcessorInformationEx, GlobalMemoryStatusEx, IMAGE_FILE_MACHINE_AMD64,
    IMAGE_FILE_MACHINE_ARM64, IMAGE_FILE_MACHINE_I386, MEMORYSTATUSEX, RelationProcessorCore,
};
use windows_sys::Win32::System::Threading::{GetCurrentProcess, IsWow64Process2};

pub use super::windows_volumes::{on_network, volumes};

/// Has all that this program starts end with it, and none of it hold this
/// program's output: whoever reads that waits until nobody does, and what a
/// tool started itself outlives the tool that is ended for being late.
pub fn leave_nothing() {
    // SAFETY: the handles are this process's own or one that it just made,
    // and the structure is ours and says how large it is. The job is never
    // closed here: that it closes as this program ends is what it is for.
    unsafe {
        for output in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            SetHandleInformation(GetStdHandle(output), HANDLE_FLAG_INHERIT, 0);
        }
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        );
        AssignProcessToJobObject(job, GetCurrentProcess());
    }
}

pub fn system() -> Vec<Fact> {
    let now = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let get = |name| text(Key::Machine, now, name);
    let build = get("CurrentBuildNumber").unwrap_or_default();
    let product = product(&get("ProductName").unwrap_or_default(), &build);
    let release = get("DisplayVersion").map(|v| format!(" {v}"));
    let patch = number(Key::Machine, now, "UBR").map(|n| format!(".{n}"));
    let (release, patch) = (release.unwrap_or_default(), patch.unwrap_or_default());
    let files = r"SYSTEM\CurrentControlSet\Control\FileSystem";
    let long = number(Key::Machine, files, "LongPathsEnabled") == Some(1);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let first = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    let name = text(Key::Machine, first, "ProcessorNameString").unwrap_or_default();
    let of_it = cores(cores_there(), threads);
    let mut all = vec![
        fact("OS", format!("{product}{release}, build {build}{patch}")),
        fact("Architecture", architecture()),
        fact("Processor", format!("{}, {of_it}", processor(&name))),
    ];
    all.extend(memory_now().map(|m| fact("Memory", m)));
    all.push(fact(
        "Paths over 260 characters",
        match long {
            true => "on",
            false => "off, unless a program has its own way",
        },
    ));
    all
}

/// Windows 11 still calls itself Windows 10 where programs look.
fn product(name: &str, build: &str) -> String {
    match build.parse::<u32>() {
        Ok(22_000..) => name.replacen("Windows 10", "Windows 11", 1),
        _ => name.into(),
    }
}

/// The computer's own, also where this program is built for another one.
fn architecture() -> String {
    let (mut own, mut native) = (0, 0);
    // SAFETY: the handle stands for this process and needs no closing, and
    // both numbers are ours to write.
    let ok = unsafe { IsWow64Process2(GetCurrentProcess(), &mut own, &mut native) };
    let name = match native {
        IMAGE_FILE_MACHINE_AMD64 => "x86_64",
        IMAGE_FILE_MACHINE_ARM64 => "arm64",
        IMAGE_FILE_MACHINE_I386 => "x86",
        _ => std::env::consts::ARCH,
    };
    match ok {
        0 => std::env::consts::ARCH.into(),
        _ => name.into(),
    }
}

fn memory_now() -> Option<String> {
    let mut now = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: the structure is ours and says how large it is.
    let ok = unsafe { GlobalMemoryStatusEx(&mut now) };
    let (all, free) = (memory(now.ullTotalPhys), memory(now.ullAvailPhys));
    (ok != 0).then(|| format!("{all}, {free} free"))
}

/// How many cores the processors have, each with one thread or more.
fn cores_there() -> Option<usize> {
    let mut size = 0;
    // SAFETY: without a buffer it only says how large one has to be.
    unsafe {
        GetLogicalProcessorInformationEx(RelationProcessorCore, std::ptr::null_mut(), &mut size)
    };
    // As numbers that are aligned as the structures in it are.
    let mut buf = vec![0u64; (size as usize).div_ceil(8)];
    // SAFETY: the buffer has the size that was asked for.
    let ok = unsafe {
        GetLogicalProcessorInformationEx(RelationProcessorCore, buf.as_mut_ptr().cast(), &mut size)
    };
    if ok == 0 {
        return None;
    }
    let bytes: Vec<u8> = buf.iter().flat_map(|n| n.to_ne_bytes()).collect();
    let (mut at, mut n) = (0, 0);
    // Each begins with what it is about and how long it is.
    while let Some(len) = bytes.get(at + 4..at + 8).filter(|_| at < size as usize) {
        let len = u32::from_ne_bytes(len.try_into().ok()?) as usize;
        if len == 0 {
            break;
        }
        (at, n) = (at + len, n + 1);
    }
    Some(n)
}

/// What builds C++ and the Windows programs of Rust, which is on no `PATH`:
/// the installer of Visual Studio keeps a program that knows where it is.
pub fn build_tools(by: Instant) -> Option<String> {
    let programs = PathBuf::from(std::env::var_os("ProgramFiles(x86)").unwrap_or_default());
    let finder = programs.join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    let args = [
        "-latest",
        "-products",
        "*",
        "-requiresAny",
        "-requires",
        "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
        "Microsoft.VisualStudio.Component.VC.Tools.ARM64",
        "-format",
        "json",
        "-utf8",
        "-nologo",
    ];
    let said = match finder.is_file() {
        true => ask(&finder, &args, by),
        false => Answer::None,
    };
    let mut found = match said {
        Answer::Said(json) => visual_studio(&json)?,
        Answer::Late => LATE.into(),
        Answer::Failed | Answer::None => return None,
    };
    if let Some(sdk) = windows_sdk(&programs) {
        found += &format!(", Windows SDK {sdk}");
    }
    Some(found)
}

const LATE: &str = "there may be one, but its installer did not answer in time";

/// Adds to `all` what `build_tools` found, or None where that hangs.
pub fn with_build_tools(all: &mut Tools, found: Option<Option<String>>) {
    const NAME: &str = "Visual Studio C++";
    let Some(found) = found.unwrap_or_else(|| Some(LATE.into())) else {
        return all.missing.push(NAME);
    };
    all.found.push(fact(NAME, found));
    // It has one, though not by a name that a script could call.
    all.missing.retain(|name| *name != super::tools::C_COMPILER);
}

fn visual_studio(json: &str) -> Option<String> {
    let all: serde_json::Value = serde_json::from_str(json).ok()?;
    let one = all.get(0)?;
    let version = one["catalog"]["productDisplayVersion"].as_str();
    let version = version.or(one["installationVersion"].as_str())?;
    let name = one["displayName"].as_str().unwrap_or("Visual Studio");
    let name = name.trim_start_matches("Visual Studio ");
    Some(format!("{name} {version}"))
}

/// The newest one that has the libraries a program is linked with.
fn windows_sdk(programs: &std::path::Path) -> Option<String> {
    let all = std::fs::read_dir(programs.join(r"Windows Kits\10\Lib")).ok()?;
    let there = all.flatten().filter(|e| e.path().join("um").is_dir());
    let names = there.filter_map(|e| e.file_name().into_string().ok());
    let number = |name: &str| -> Vec<u32> { name.split('.').flat_map(str::parse).collect() };
    names.max_by_key(|name| number(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_11_is_told_as_what_it_is() {
        assert_eq!(product("Windows 10 Pro", "26300"), "Windows 11 Pro");
        assert_eq!(product("Windows 10 Pro", "19045"), "Windows 10 Pro");
        let server = "Windows Server 2025 Datacenter";
        assert_eq!(product(server, "26100"), server);
    }

    #[test]
    fn the_build_tools_are_told_by_name_and_version() {
        let json = r#"[{"displayName": "Visual Studio Build Tools 2022",
            "installationPath": "C:\\Program Files (x86)\\Microsoft Visual Studio",
            "installationVersion": "17.14.36414.22",
            "catalog": {"productDisplayVersion": "17.14.13"}}]"#;
        assert_eq!(visual_studio(json).unwrap(), "Build Tools 2022 17.14.13");
        assert_eq!(visual_studio("[]"), None);
        assert_eq!(visual_studio(""), None);
    }

    #[test]
    fn this_computer_has_cores_and_memory() {
        assert!(cores_there().unwrap() >= 1);
        assert!(memory_now().unwrap().ends_with(" free"));
        assert_ne!(architecture(), "");
    }
}
