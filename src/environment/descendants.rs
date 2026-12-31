//! Ends a program together with what it started, on macOS and Linux. A
//! process group would do that too, but Stop ends the run's own group, and
//! one of its own would keep a tool that hangs out of its reach.

use std::time::{Duration, Instant};

/// Ends the process `id`, what it started, and what that started in turn.
pub fn end(id: u32) {
    /// Nothing that says its version starts as many. As their numbers are
    /// used again, a list that grows on is none of its own.
    const MOST: usize = 500;
    // One that waits for a drive that stopped answering never comes to rest.
    let by = Instant::now() + Duration::from_secs(1);
    let mut all = vec![id as libc::pid_t];
    // Once a process has ended, nothing says whose those were that it had
    // started. So none ends before all are known, and each is stopped
    // first: one that goes on can start another that is on no list.
    loop {
        send(&all, libc::SIGSTOP);
        rest(&all, by);
        let mut more = children(&all);
        more.retain(|id| !all.contains(id));
        if more.is_empty() || all.len() > MOST {
            break;
        }
        all.append(&mut more);
    }
    // The last one first: a process group of its own that is stopped goes on
    // once whoever started it has ended.
    all.reverse();
    send(&all, libc::SIGKILL);
}

fn send(all: &[libc::pid_t], signal: libc::c_int) {
    for id in all.iter().filter(|id| **id > 1) {
        // SAFETY: plain numbers in, and no memory. One that ended by itself
        // in this moment is told as an error, which changes nothing.
        unsafe { libc::kill(*id, signal) };
    }
}

/// Waits until none of `all` goes on, for as long as there is time. One that
/// is just starting another when it is told to stop does that first, however
/// long it takes on a busy computer, and only then is the new one on a list.
fn rest(all: &[libc::pid_t], by: Instant) {
    loop {
        std::thread::sleep(Duration::from_millis(2));
        if Instant::now() >= by || !all.iter().any(|id| goes_on(*id)) {
            break;
        }
    }
}

/// Whether the system still works for a thread of the process `id`.
#[cfg(target_os = "macos")]
fn goes_on(id: libc::pid_t) -> bool {
    /// Asks for its threads. `libc` has no name for it.
    const THREADS: libc::c_int = 6;
    let mut threads = [0_u64; 256];
    let size = size_of_val(&threads) as libc::c_int;
    // SAFETY: the buffer is ours and as large as it is said to be.
    let size = unsafe { libc::proc_pidinfo(id, THREADS, 0, threads.as_mut_ptr().cast(), size) };
    let known = size.max(0) as usize / size_of::<u64>();
    threads.into_iter().take(known).any(|thread| {
        // SAFETY: numbers and text, for which zeros are fine.
        let mut told: libc::proc_threadinfo = unsafe { std::mem::zeroed() };
        let size = size_of_val(&told) as libc::c_int;
        let into = (&raw mut told).cast();
        // SAFETY: as above.
        unsafe { libc::proc_pidinfo(id, libc::PROC_PIDTHREADINFO, thread, into, size) };
        let state = told.pth_run_state;
        [libc::TH_STATE_RUNNING, libc::TH_STATE_UNINTERRUPTIBLE].contains(&state)
    })
}

#[cfg(target_os = "linux")]
fn goes_on(id: libc::pid_t) -> bool {
    let threads = std::fs::read_dir(format!("/proc/{id}/task"));
    threads.into_iter().flatten().flatten().any(|thread| {
        let stat = std::fs::read_to_string(thread.path().join("stat"));
        // Stopped or gone.
        let rests = |state: &str| matches!(state, "T" | "t" | "Z" | "X");
        stat.is_ok_and(|s| told(&s).next().is_some_and(|state| !rests(state)))
    })
}

/// What any of `all` started itself.
#[cfg(target_os = "macos")]
fn children(all: &[libc::pid_t]) -> Vec<libc::pid_t> {
    let of = |id: &libc::pid_t| {
        let mut found = [0 as libc::pid_t; 256];
        let size = size_of_val(&found) as libc::c_int;
        // SAFETY: the buffer is ours and as large as it is said to be.
        unsafe { libc::proc_listchildpids(*id, found.as_mut_ptr().cast(), size) };
        // The rest of it stays as it was.
        found.into_iter().filter(|id| *id > 0)
    };
    all.iter().flat_map(of).collect()
}

#[cfg(target_os = "linux")]
fn children(all: &[libc::pid_t]) -> Vec<libc::pid_t> {
    let there = std::fs::read_dir("/proc").into_iter().flatten().flatten();
    let ids = there.filter_map(|e| e.file_name().to_str()?.parse().ok());
    ids.filter(|id: &libc::pid_t| {
        let stat = std::fs::read_to_string(format!("/proc/{id}/stat"));
        let by = stat.ok().and_then(|s| parent(&s));
        by.is_some_and(|by| all.contains(&by))
    })
    .collect()
}

/// Who started the process that `stat` tells of.
#[cfg(target_os = "linux")]
fn parent(stat: &str) -> Option<libc::pid_t> {
    told(stat).nth(1)?.parse().ok()
}

/// What `stat` tells of a process after its name, which can hold blanks and
/// brackets itself: its state, who started it and more.
#[cfg(target_os = "linux")]
fn told(stat: &str) -> impl Iterator<Item = &str> {
    let rest = stat.rsplit_once(')').map(|(_, rest)| rest);
    rest.unwrap_or_default().split_whitespace()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::sync::mpsc::channel;
    use std::time::Instant;

    /// Ends `script` once it has started `many` itself. All it starts keeps
    /// its output open, so that this ends with the last of them.
    fn ends_with_all(script: &str, many: usize) {
        let mut child = Command::new("sh")
            .args(["-c", script])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let by = Instant::now() + Duration::from_secs(20);
        while children(&[child.id() as libc::pid_t]).len() < many {
            assert!(Instant::now() < by, "it never started them");
            std::thread::sleep(Duration::from_millis(10));
        }
        end(child.id());
        child.wait().unwrap();
        let mut out = child.stdout.take().unwrap();
        let (tell, told) = channel();
        std::thread::spawn(move || {
            let _ = out.read_to_end(&mut Vec::new());
            let _ = tell.send(());
        });
        let ended = told.recv_timeout(Duration::from_secs(20));
        assert!(ended.is_ok(), "something it started goes on");
    }

    #[test]
    fn all_that_a_program_started_ends_with_it() {
        // One that starts another one, which waits for a third.
        ends_with_all("sh -c 'sleep 60; :' & wait", 1);
    }

    /// As a script does that looks for something again and again.
    #[test]
    fn what_was_just_being_started_ends_too() {
        let one = "while :; do sleep 60 & sleep 0.005; kill $!; done";
        let ten =
            format!("for i in 0 1 2 3 4 5 6 7 8 9; do sh -c '{one}' 2>/dev/null & done; wait");
        for _ in 0..3 {
            ends_with_all(&ten, 10);
        }
    }

    #[test]
    fn one_that_was_told_to_stop_comes_to_rest() {
        let busy = ["-c", "while :; do :; done"];
        let mut child = Command::new("sh").args(busy).spawn().unwrap();
        let id = child.id() as libc::pid_t;
        let by = Instant::now() + Duration::from_secs(20);
        while !goes_on(id) {
            assert!(Instant::now() < by, "it never began");
        }
        send(&[id], libc::SIGSTOP);
        rest(&[id], by);
        assert!(!goes_on(id));
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(!goes_on(id), "nor does one that is gone");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_name_with_brackets_hides_no_parent() {
        assert_eq!(parent("812 (tmux: (1) x) S 44 812 812 0"), Some(44));
        assert_eq!(parent("812 (sh) R 1 812"), Some(1));
        assert_eq!(parent(""), None);
    }
}
