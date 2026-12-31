use super::*;
use std::time::Duration;

fn line(stderr: bool, text: &str) -> Printed {
    piece(stderr, text, false)
}

fn piece(stderr: bool, text: &str, open: bool) -> Printed {
    Printed {
        stderr,
        text: text.into(),
        open,
    }
}

/// A program gets the output as it was printed, not as it travelled: a
/// long line in one piece again, and no line end where none was printed.
#[test]
fn pieces_of_one_line_are_put_together_and_no_line_end_is_added() {
    let mut out = Collected::with_room(1024);
    out.push(piece(false, "aaa", true));
    out.push(line(true, "careful"));
    out.push(piece(false, "bbb", false));
    out.push(piece(false, "last", true));
    out.push(piece(true, "no end", true));
    assert_eq!(
        (out.stdout.as_str(), out.stderr.as_str()),
        ("aaabbb\nlast", "careful\nno end")
    );
    // A piece takes the room of its text, and a line end one more.
    let mut out = Collected::with_room(7);
    out.push(piece(false, "abc", true));
    out.push(piece(false, "def", false));
    assert_eq!(out.stdout, "abcdef\n");
    assert!(!out.truncated);
}

#[test]
fn what_a_command_prints_is_kept_apart_by_where_it_printed_it() {
    let mut out = Collected::with_room(1024);
    out.push(line(false, "one"));
    out.push(line(true, "careful"));
    out.push(line(false, "two"));
    assert_eq!(
        (out.stdout.as_str(), out.stderr.as_str()),
        ("one\ntwo\n", "careful\n")
    );
    assert!(!out.truncated);
}

#[test]
fn output_past_the_room_for_it_is_dropped_and_said_to_be() {
    let mut out = Collected::with_room(10);
    out.push(line(false, "12345"));
    out.push(line(true, "abc"));
    // Would end past the room: dropped whole, with all that follows.
    out.push(line(false, "x"));
    out.push(line(false, ""));
    assert_eq!(
        (out.stdout.as_str(), out.stderr.as_str()),
        ("12345\n", "abc\n")
    );
    assert!(out.truncated);
}

#[test]
fn a_run_is_known_to_have_started_once_it_says_so_or_prints() {
    let mut out = Collected::with_room(1024);
    assert_eq!(out.reached, Reached::Nothing);
    out.told(RunEvent::Asked);
    assert_eq!(out.reached, Reached::Asked);
    out.told(RunEvent::Started);
    assert_eq!(out.reached, Reached::Started);
    let mut out = Collected::with_room(1024);
    out.told(RunEvent::Printed(line(false, "one")));
    assert_eq!(
        (out.reached, out.stdout.as_str()),
        (Reached::Started, "one\n")
    );
}

fn step(nth: u32) -> RunEvent {
    RunEvent::Step(StepRun {
        step: "1".into(),
        run: "Build".into(),
        project: None,
        nth,
        exit_code: Some(0),
        duration_ms: Some(7),
    })
}

/// Nobody is told that no step ran where the other computer has a version
/// that doesn't say.
#[test]
fn a_chains_steps_are_known_once_the_other_computer_tells_a_time() {
    let at = |ran| RunEvent::At {
        at: "Running 1 Build".into(),
        ran,
        still: false,
    };
    let mut out = Collected::with_room(1024);
    out.told(at(None));
    assert_eq!((out.reached, &out.steps), (Reached::Started, &None));
    out.told(at(Some(Duration::ZERO)));
    assert_eq!(out.steps, Some(vec![]));
}

/// A chain can repeat steps without end, nearly.
#[test]
fn steps_past_the_room_for_them_are_dropped_and_said_to_be() {
    let mut out = Collected::with_room(1024);
    for nth in 1..=STEP_ROOM as u32 {
        out.told(step(nth));
    }
    assert!(!out.more_steps);
    out.told(step(STEP_ROOM as u32 + 1));
    let kept = out.steps.as_ref().unwrap();
    assert_eq!((kept.len(), kept[0].nth), (STEP_ROOM, 1));
    assert!(out.more_steps);
    // What was printed is whole all the same.
    out.push(line(false, "one"));
    assert_eq!((out.stdout.as_str(), out.truncated), ("one\n", false));
}

/// A program that wants the end of a long output gets the end, not what
/// came before the room ran out.
#[test]
fn the_last_lines_are_kept_however_much_came_before() {
    let mut out = Collected::with_room(400).keeping(Some(3));
    for n in 0..1000 {
        out.push(line(false, &format!("line {n}")));
        if n % 100 == 0 {
            out.push(line(true, &format!("careful {n}")));
        }
    }
    out.push(piece(false, "the end", true));
    let ends = (out.stdout.as_str(), out.stderr.as_str());
    assert!(ends.0.ends_with("line 998\nline 999\nthe end"), "{ends:?}");
    assert!(ends.1.ends_with("careful 800\ncareful 900\n"), "{ends:?}");
    assert!(ends.0.len() + ends.1.len() <= 400, "{ends:?}");
    // Each line is either there or counted.
    let there = ends.0.matches('\n').count() + ends.1.matches('\n').count();
    assert_eq!(there as u64 + out.left_out, 1010);
    assert!(!out.is_cut());
}

#[test]
fn of_last_lines_too_long_for_the_room_the_end_stays() {
    let mut out = Collected::with_room(100).keeping(Some(50));
    for n in 0..200 {
        out.push(line(false, &format!("{n} and äöü")));
    }
    assert!(out.stdout.ends_with("198 and äöü\n199 and äöü\n"));
    assert!(out.stdout.len() <= 100 && out.is_cut());
    let there = out.stdout.lines().count() as u64;
    assert_eq!(there + out.left_out, 200);
    // One line that fills it all leaves nothing of itself.
    let mut out = Collected::with_room(20).keeping(Some(5));
    out.push(piece(false, "0123456789abcdef", true));
    out.push(line(false, "ghijkl"));
    out.push(line(false, "end"));
    assert!(out.stdout.ends_with("end\n"), "{}", out.stdout);
    assert!(out.is_cut());
}
