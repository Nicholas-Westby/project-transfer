//! The proofs of what is said of a run's output and of a command's history.

use super::commands::garden;
use super::cores::{Other, makes, two};
use super::desk::Desk;
use crate::core_support::{start, wait};
use project_transfer::command_text::CommandText;
use project_transfer::core::{Action, History, OutputLine, PastRun, RunStatus};
use project_transfer::model::CommandId;
use project_transfer::model::groups::Row;
use project_transfer::protocol::RunOf;

/// Goes on for as long as a proof looks at it.
const LONG: &str = "echo drip\nsleep 600";

/// What a command printed stands under its name and over the next one.
fn printed_under(d: &Desk, label: &str, next: &str, text: &str) {
    let [row, next] = [label, next].map(|l| d.place(&format!("Run {l}")));
    let at = d.place(text);
    assert!(at.top() >= row.bottom() - 1.0 && at.bottom() <= next.top() + 1.0);
}

pub fn own_run_shows_output() {
    let (mut d, _, ids) = garden(&[("Water", LONG), ("Weed", "mkdir weeds")]);
    d.run("Water");
    d.until("what it printed", |d| d.has("drip"));
    assert_eq!(d.state().command_runs[&ids[0]].status, RunStatus::Running);
    printed_under(&d, "Water", "Weed", "drip");
    // Put away and run again, it shows again.
    d.press("Stop Water");
    d.until("its end", |d| d.says("Stopped. Output of Water"));
    d.press("Stopped. Output of Water");
    assert!(!d.has("drip"), "{}", d.all());
    d.press("Run Water");
    d.until("what it printed", |d| d.has("drip"));
    printed_under(&d, "Water", "Weed", "drip");
    stops(&mut d, ids[0]);
}

/// Ends the run of `command`: its shell stands in a folder that goes with
/// the proof, and Windows keeps one that a program stands in.
fn stops(d: &mut Desk, command: CommandId) {
    d.core.act(Action::StopCommand(command));
    d.until("its end", |d| {
        d.state().command_runs[&command].status != RunStatus::Running
    });
}

/// Shed runs a command of this computer, which prints and goes on. Its row
/// shows here.
fn runs_for_shed() -> (Desk, Other, CommandId) {
    let (mut d, there) = two();
    let garden = d.project("Garden", &[]);
    let water = d.command(garden, CommandText::new("Water", LONG));
    d.command(garden, makes("Weed", "weeds"));
    d.allow(garden, water, &there);
    d.show(garden);
    let here = d.id();
    there.core.act(Action::RunRemote {
        peer: here,
        run: RunOf {
            project: garden,
            command: water,
            chain: None,
            inputs: Vec::new(),
        },
        files: Vec::new(),
    });
    wait(&d.core, "what it printed", |s| {
        let run = s.command_runs.get(&water);
        run.is_some_and(|r| r.lines.iter().any(|l| l.text == "drip"))
    });
    d.rest();
    (d, there, water)
}

/// The words on it, which show what it printed.
const ITS_WORDS: &str = "Running for Shed… Output of Water";

pub fn others_run_stays_folded() {
    let (mut d, _there, water) = runs_for_shed();
    assert!(d.on(|n| n == ITS_WORDS).is_some(), "{}", d.all());
    for _ in 0..20 {
        d.rest();
    }
    assert!(!d.has("drip"), "{}", d.all());
    stops(&mut d, water);
}

pub fn status_shows_output() {
    let (mut d, _there, water) = runs_for_shed();
    // Beside the name, on its row.
    let [name, words] = ["Run Water", ITS_WORDS].map(|n| d.place(n));
    assert!((name.center().y - words.center().y).abs() < 4.0);
    d.press(ITS_WORDS);
    printed_under(&d, "Water", "Weed", "drip");
    // Once it has ended they show it all the same.
    d.press(ITS_WORDS);
    assert!(!d.has("drip"), "{}", d.all());
    stops(&mut d, water);
    d.press("Stopped for Shed. Output of Water");
    printed_under(&d, "Water", "Weed", "drip");
}

/// What a run in the history printed.
fn words(run: &PastRun) -> String {
    let lines: Vec<&str> = run.output.lines().map(|l| l.text.trim()).collect();
    lines.join("\n")
}

pub fn history_keeps_output() {
    // As many as it says, each with what it printed.
    let project = uuid::Uuid::new_v4();
    let commands = [(); 11].map(|_| Row::Here(uuid::Uuid::new_v4()));
    let mut history = History::default();
    let runs: Vec<_> = (0..512)
        .map(|n| {
            let run = PastRun::new(project, commands[n / 50], "You".into());
            let id = run.id;
            history.start(run);
            history.print(id, &OutputLine::new(false, format!("line {n}")), false);
            id
        })
        .collect();
    for (n, id) in runs.iter().enumerate() {
        let mut kept = history.recent(project, commands[n / 50]);
        let kept = kept.find(|r| r.id == *id).expect("the run");
        assert_eq!(words(kept), format!("line {n}"));
    }

    let (mut d, garden, ids) = garden(&[("Water", "echo drip")]);
    let printed = |d: &Desk| {
        let s = d.state();
        let all = s.history.recent(garden, Row::Here(ids[0]));
        all.map(words).collect::<Vec<_>>()
    };
    d.run("Water");
    d.ended(ids[0]);
    assert_eq!(printed(&d), ["drip"]);
    let dir = d.quit();
    let mut d = Desk::over(start(dir.path()), dir);
    d.show(garden);
    assert!(printed(&d).is_empty());
    assert!(d.control(|n| n == "History of Water").is_none());
}

pub fn history_shows_earlier_runs() {
    let (mut d, garden, ids) = garden(&[("Water", "echo \"$INPUT_WORD\"")]);
    for word in ["drip", "drop"] {
        d.press("Run Water");
        d.enter("Word", word);
        d.press("Run Water");
        d.until("the run", |d| {
            let s = d.state();
            let last = s.history.recent(garden, Row::Here(ids[0])).next();
            last.is_some_and(|r| words(r) == word)
        });
        d.ended(ids[0]);
    }
    // Under the row is the last one alone.
    assert!(d.has("drop") && !d.has("drip"), "{}", d.all());
    d.press("History of Water");
    assert!(!d.has("drip"), "nothing shows before it is asked for");
    d.press_like("Show output for run 1");
    assert!(d.has("drip"), "{}", d.all());
}
