//! What this computer has for work on a project: its system, shells,
//! volumes and development tools, each with its version. The built-in
//! command Environment runs this app's own program for it (`cli`), started
//! as a project's command is, so that it finds the tools a command finds.
//!
//! Another computer can ask for it. So it names no person, no path of one's
//! own and nothing that an environment variable holds, and each tool is
//! asked from the home folder: in a project's, a file that somebody pushed
//! could say which program answers.

use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

mod ask;
#[cfg(unix)]
mod descendants;
#[cfg(unix)]
mod leads_to;
#[cfg(any(target_os = "linux", test))]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod macos_tools;
#[cfg(target_os = "macos")]
mod macos_volumes;
mod on_path;
mod read;
#[cfg(windows)]
mod registry;
mod shells;
#[cfg(test)]
pub(crate) mod testing;
mod tools;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod windows_volumes;

#[cfg(target_os = "linux")]
use linux as this_system;
#[cfg(target_os = "macos")]
use macos as this_system;
#[cfg(windows)]
use windows as this_system;

/// How long the tools get to answer, all at once. What takes longer is
/// told as that, and the rest is there in time.
const MOST: Duration = Duration::from_secs(4);

/// How much longer the parts of the report have. What was late says so in
/// this time, and a disk that hangs costs no more than its own part, or of
/// the tools and shells only the one that is on it.
const LONGER: Duration = Duration::from_secs(2);

/// Why there is nothing to say of what hung or broke down.
const UNKNOWN: &str = "looking for it failed or took too long";

/// A line: what it is about, and what there is to say of it.
type Fact = (String, String);

fn fact(name: &str, value: impl Into<String>) -> Fact {
    (name.into(), value.into())
}

/// `report` for a program of its own, which ends with it: all that it
/// started ends too, also where that hangs.
pub fn print(here: Option<&Path>) -> String {
    #[cfg(windows)]
    windows::leave_nothing();
    report(here)
}

/// All of it as text, in lines of a name and what it is. `here` is the
/// folder whose volume is told apart from the others.
fn report(here: Option<&Path>) -> String {
    let by = Instant::now() + MOST;
    let here = here.map(Path::to_owned);
    let tools = begin(move || tools::all(by));
    let shells = begin(move || shells::all(by));
    let system = begin(this_system::system);
    let volumes = begin(move || this_system::volumes(here.as_deref()));
    let until = by + LONGER;
    let unknown = || vec![fact("Not known", UNKNOWN)];
    let mut first = vec![fact("Project Transfer", env!("CARGO_PKG_VERSION"))];
    first.extend(system.until(until).unwrap_or_else(unknown));
    let (found, missing) = match tools.until(until) {
        Some(tools) => (tools.found, tools.missing),
        None => (unknown(), Vec::new()),
    };
    let sections = [
        ("System", first),
        ("Shells", shells.until(until).unwrap_or_else(unknown)),
        ("Volumes", volumes.until(until).unwrap_or_else(unknown)),
        ("Tools", found),
    ];
    let mut text = String::new();
    for (title, facts) in sections.into_iter().filter(|(_, facts)| !facts.is_empty()) {
        text += &format!("{title}\n");
        for (name, value) in facts {
            // A volume's name, for one, is anybody's to choose.
            let (name, value) = (crate::plain::line(&name), crate::plain::line(&value));
            text += &format!("  {name}: {value}\n");
        }
    }
    if !missing.is_empty() {
        text += &format!("Not found: {}\n", missing.join(", "));
    }
    text += &not_looked_into(on_path::away());
    text.trim_end().into()
}

/// What to say of the folders of the `PATH` that were left out.
fn not_looked_into(away: usize) -> String {
    let folders = match away {
        0 => return String::new(),
        1 => "1 folder of the PATH, which is".to_string(),
        n => format!("{n} folders of the PATH, which are"),
    };
    format!("Not looked into: {folders} on the network\n")
}

/// A part of the report that is being put together.
struct Part<T>(Receiver<T>);

/// Has `work` go on beside the rest. If it never ends, it is left to itself.
fn begin<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Part<T> {
    let (tell, told) = channel();
    std::thread::spawn(move || {
        let _ = tell.send(work());
    });
    Part(told)
}

impl<T> Part<T> {
    /// What it found, if it did by then.
    fn until(self, then: Instant) -> Option<T> {
        let left = then.saturating_duration_since(Instant::now());
        self.0.recv_timeout(left).ok()
    }
}

/// "32 GB", as memory is sold and told: in units of 1,024.
fn memory(bytes: u64) -> String {
    let gb = bytes as f64 / (1u64 << 30) as f64;
    match gb >= 10.0 {
        true => format!("{gb:.0} GB"),
        false => format!("{gb:.1} GB"),
    }
}

/// "4 cores", or with more threads than that "4 cores, 8 threads".
fn cores(cores: Option<usize>, threads: usize) -> String {
    let of = |n: usize, one: &str| match n {
        1 => format!("1 {one}"),
        n => format!("{n} {one}s"),
    };
    match cores.filter(|n| *n > 0) {
        Some(n) if n == threads => of(n, "core"),
        Some(n) => format!("{}, {}", of(n, "core"), of(threads, "thread")),
        None => of(threads, "thread"),
    }
}

/// A processor's name without the marks its maker puts into it.
fn processor(name: &str) -> String {
    let name = ["(R)", "(TM)", "(r)", "(tm)", " CPU"]
        .into_iter()
        .fold(name.to_string(), |name, mark| name.replace(mark, ""));
    name.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// How a volume shows: "NTFS, 1.9 TB, 1.6 TB free".
fn volume(system: &str, all: u64, free: u64, also: &[&str]) -> String {
    let size = crate::units::size;
    let mut said = vec![
        system.to_string(),
        size(all),
        format!("{} free", size(free)),
    ];
    said.extend(also.iter().filter(|a| !a.is_empty()).map(|a| a.to_string()));
    said.join(", ")
}

/// How one on another computer shows. Asked for its size, one that is away
/// would hold up all of it.
fn on_the_network(here: bool) -> String {
    let said = "on the network";
    match here {
        true => format!("{said}, {HERE}"),
        false => said.into(),
    }
}

/// What is said of the volume that `report`'s folder is on.
const HERE: &str = "holds the current folder";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_processors_read_as_people_say_them() {
        assert_eq!(memory(34_200_000_000), "32 GB");
        assert_eq!(memory(8_589_934_592), "8.0 GB");
        assert_eq!(cores(Some(6), 6), "6 cores");
        assert_eq!(cores(Some(4), 8), "4 cores, 8 threads");
        assert_eq!(cores(None, 1), "1 thread");
        assert_eq!(
            processor("Intel(R) Core(TM) i5-9500 CPU @ 3.00GHz"),
            "Intel Core i5-9500 @ 3.00GHz"
        );
        assert_eq!(processor("Apple M2 Pro"), "Apple M2 Pro");
        assert_eq!(
            volume("NTFS", 1_900_000_000_000, 60_000_000, &["", HERE]),
            "NTFS, 1.9 TB, 60.0 MB free, holds the current folder"
        );
    }

    #[test]
    fn a_part_that_hangs_is_not_waited_for() {
        let soon = Instant::now() + Duration::from_millis(200);
        let hangs = begin(|| std::thread::sleep(Duration::from_secs(60)));
        let quick = begin(|| 7);
        assert_eq!(quick.until(soon + MOST), Some(7));
        assert_eq!(hangs.until(soon), None);
        assert!(soon.elapsed() < MOST);
    }

    #[test]
    fn folders_that_were_left_out_are_told() {
        let said = "Not looked into: 2 folders of the PATH, which are on the network\n";
        assert_eq!(not_looked_into(2), said);
        assert_eq!(not_looked_into(0), "");
    }

    #[test]
    fn the_report_names_what_there_is_and_what_there_is_not() {
        let began = Instant::now();
        let here = std::env::current_dir().unwrap();
        let said = report(Some(&here));
        // Some time over the limit for a computer that does all else at once.
        assert!(began.elapsed() < MOST * 3, "{:?}", began.elapsed());
        for title in ["System\n", "\nShells\n", "\nVolumes\n", "\nTools\n"] {
            assert!(said.contains(title), "{title:?} in\n{said}");
        }
        assert!(said.contains(&format!(
            "  Project Transfer: {}\n",
            env!("CARGO_PKG_VERSION")
        )));
        // It is built with this one, on the volume it stands on.
        assert!(said.contains("  Rust: "), "{said}");
        assert!(said.contains(HERE), "{said}");
        assert!(said.contains("\nNot found: "), "{said}");
        // Nothing of whose computer it is.
        if let Some(home) = std::env::home_dir() {
            assert!(!said.contains(&*home.to_string_lossy()), "{said}");
            let user = home.file_name().unwrap().to_string_lossy().into_owned();
            let words = said.split(|c: char| !c.is_alphanumeric());
            assert!(words.into_iter().all(|w| w != user), "{user} in\n{said}");
        }
    }
}
