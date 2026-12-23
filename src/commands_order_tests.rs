use super::super::tests::{HANGS, code, collect};
use super::super::{CommandOutput, ahead, run_with_input};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// Whether `text` is a line of its own among the errors, or in the output.
fn is(out: &CommandOutput, errors: bool, text: &str) -> bool {
    matches!(out, CommandOutput::Line { stderr, text: t, .. } if *stderr == errors && t == text)
}

/// Every line of the output, with the error after the last of them.
fn ends_in_order(got: &[CommandOutput], last: usize) {
    assert_eq!(code(got), Some(3));
    let at = |errors, text: &str| got.iter().position(|o| is(o, errors, text));
    let end = at(false, &last.to_string()).expect("all of the output");
    let error = at(true, "it broke").expect("the error");
    // On Windows an error may come with lines of its own around it.
    assert!(error > end, "{} lines came after the error", end - error);
}

/// Prints the numbers up to `last` and then an error, both at once.
fn counts(last: usize) -> String {
    #[cfg(unix)]
    return format!("seq 1 {last}; echo 'it broke' >&2; touch printed; exit 3");
    #[cfg(windows)]
    return format!(
        "[Console]::Out.Write((1..{last} -join \"`n\") + \"`n\"); \
         [Console]::Error.WriteLine('it broke'); '' > printed; exit 3"
    );
}

/// Until the command got to its end, whether or not somebody reads.
fn wait_for(file: &Path) {
    let end = Instant::now() + Duration::from_secs(HANGS);
    while !file.exists() {
        assert!(Instant::now() < end, "it never got to {}", file.display());
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// The error is there as soon as the numbers are, and takes no time to read.
#[test]
fn an_error_stays_behind_the_output_before_it() {
    let dir = tempfile::tempdir().unwrap();
    for local in [false, true] {
        for _ in 0..10 {
            let (out, rx) = mpsc::channel();
            run_with_input(&counts(3000), dir.path(), &[], out, local).unwrap();
            ends_in_order(&collect(&rx, HANGS), 3000);
        }
    }
}

/// As when another computer asked for it, over a network that is slower than
/// the command: more waits than there is room for, some of it in the pipe.
#[test]
fn an_error_stays_behind_the_output_before_it_for_a_slow_reader() {
    let dir = tempfile::tempdir().unwrap();
    let last = ahead::room_for(5) + 1500;
    let (out, waiting) = ahead();
    run_with_input(&counts(last), dir.path(), &[], out, false).unwrap();
    wait_for(&dir.path().join("printed"));
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || waiting.into_iter().all(|out| tx.send(out).is_ok()));
    ends_in_order(&collect(&rx, HANGS), last);
}

/// Only output that is there already keeps an error waiting.
#[test]
fn an_error_shows_at_once_while_no_output_comes() {
    #[cfg(unix)]
    let script = "echo first; echo oops >&2; while [ ! -e go ]; do sleep 0.05; done; echo after";
    #[cfg(windows)]
    let script = "'first'; [Console]::Error.WriteLine('oops'); \
                  while (!(Test-Path go)) { Start-Sleep -Milliseconds 50 }; 'after'";
    for local in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (out, rx) = mpsc::channel();
        run_with_input(script, dir.path(), &[], out, local).unwrap();
        let end = Duration::from_secs(HANGS);
        while !is(&rx.recv_timeout(end).unwrap(), true, "oops") {}
        std::fs::write(dir.path().join("go"), "").unwrap();
        let rest = collect(&rx, HANGS);
        assert!(rest.iter().any(|o| is(o, false, "after")), "{rest:?}");
    }
}
