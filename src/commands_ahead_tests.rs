use super::*;
use std::thread;
use std::time::{Duration, Instant};

fn line(text: &str) -> CommandOutput {
    CommandOutput::Line {
        stderr: false,
        text: text.into(),
        open: false,
    }
}

/// Puts such lines until one more would have to wait.
fn fill(to: &Ahead, text: &str) {
    let out = line(text);
    assert!((0..room_for(text.len())).all(|_| to.put(out.clone())));
}

#[test]
fn nothing_waits_for_a_reader_that_has_gone() {
    let (to, from) = ahead();
    fill(&to, "from before");
    let waits = to.clone();
    let waits = thread::spawn(move || waits.put(line("one too many")));
    thread::sleep(Duration::from_millis(50));
    drop(from);
    let end = Instant::now() + Duration::from_secs(20);
    while !waits.is_finished() {
        assert!(Instant::now() < end, "it still waits for room");
        thread::sleep(Duration::from_millis(5));
    }
    assert!(!waits.join().unwrap());
    assert!(!to.put(line("another")));
}

/// A great many empty lines take up room too.
#[test]
fn a_line_counts_with_what_it_takes_up_beside_its_text() {
    let (to, _from) = ahead();
    fill(&to, "");
    let one_more = thread::spawn(move || to.put(line("")));
    thread::sleep(Duration::from_millis(100));
    assert!(!one_more.is_finished(), "empty lines count as nothing");
}
