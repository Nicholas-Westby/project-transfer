//! The proofs of what is said of a new command and who may run it.

use super::commands::garden;
use super::cores::{Other, makes, two};
use super::desk::Desk;
use crate::core_support::wait;
use egui_kittest::kittest::NodeT;

use project_transfer::core::{Action, CommandRun, RunStatus};
use project_transfer::model::{CommandId, ProjectId};
use project_transfer::protocol::RunOf;
use project_transfer::remote_commands::{COMPARE_PROJECT, builtin};
use project_transfer::ui::Sheet;

/// Starts a new command in the Add command sheet, which it leaves open.
fn write(d: &mut Desk, label: &str, script: &str) {
    d.press("Add command");
    d.enter("Label", label);
    d.enter("Command", script);
}

pub fn kinds_are_new_or_built_in() {
    let (mut d, _there) = two();
    let garden = d.project("Garden", &[]);
    d.show(garden);
    d.press("Add command");
    // A new one is what it starts with.
    d.press("Built-in commands");
    assert!(d.control(|n| n == "Command").is_none(), "{}", d.all());
    d.press("New command");
    d.enter("Label", "Water");
    d.enter("Command", "mkdir wet");
    d.press("Add command");
    d.press("Add command");
    d.press("Built-in commands");
    d.press("Compare project");
    d.press("Shed");
    d.press("Add Compare project");
    let s = d.state();
    let [new, taken] = &s.project(garden).unwrap().commands[..] else {
        panic!("{:?}", s.project(garden));
    };
    assert_eq!((new.line.as_str(), builtin(new)), ("mkdir wet", None));
    assert_eq!(builtin(taken), Some(COMPARE_PROJECT));
}

/// Adds a chain of the commands `steps` to the project that shows.
pub fn chain(d: &mut Desk, project: ProjectId, name: &str, steps: &[&str]) -> CommandId {
    d.press("Add command");
    d.press("Chain");
    d.enter("Chain name", name);
    for label in steps {
        d.press("+ Add step for the chain");
        d.press(label);
    }
    d.press("Add chain");
    let s = d.state();
    let all = &s.project(project).unwrap().commands;
    all.iter().find(|c| c.chain.is_some()).unwrap().id
}

pub fn chain_runs_in_turn() {
    // The second one fails unless the first has ended.
    let all = [("Dig", "sleep 1\nmkdir bed"), ("Plant", "ls bed")];
    let (mut d, garden, _) = garden(&all);
    let chain = chain(&mut d, garden, "Start a bed", &["Dig", "Plant"]);
    d.press("Run Start a bed");
    d.press("Run chain");
    d.ended(chain);
    assert!(d.path().join("src/Garden/bed").is_dir());
    let run = d.state().command_runs[&chain].clone();
    let of = |label: &str| {
        let says = |l: &str| l.contains(label) && l.contains("passed");
        run.lines.iter().position(|l| says(&l.text))
    };
    assert!(of("Dig").is_some() && of("Dig") < of("Plant"), "{run:?}");
}

/// What a run of `label` in this window printed.
fn printed(d: &mut Desk, label: &str, id: CommandId) -> String {
    d.run(label);
    d.ended(id);
    let run = d.state().command_runs[&id].clone();
    let lines: Vec<&str> = run.lines.iter().map(|l| l.text.trim()).collect();
    lines.join("\n").trim().to_owned()
}

/// The one command of Garden.
fn only(d: &Desk, garden: ProjectId) -> CommandId {
    let s = d.state();
    let [c] = &s.project(garden).unwrap().commands[..] else {
        panic!("{:?}", s.project(garden));
    };
    c.id
}

pub fn script_is_the_shells() {
    let (mut d, garden, _) = garden(&[]);
    // A variable that every shell has, through a pipe.
    write(&mut d, "Home", "echo \"$HOME\" | sort");
    d.press("Add command");
    let id = only(&d, garden);
    let home = std::env::home_dir().unwrap();
    assert_eq!(printed(&mut d, "Home", id), home.to_string_lossy());
}

pub fn lines_run_as_one_script() {
    let (mut d, garden, _) = garden(&[]);
    write(&mut d, "Water", "mkdir bed\ncd bed\nmkdir wet");
    d.press("Add command");
    let id = only(&d, garden);
    d.run("Water");
    d.ended(id);
    assert!(d.path().join("src/Garden/bed/wet").is_dir());
}

pub fn inputs_are_asked_each_time() {
    let (mut d, _, ids) = garden(&[("Dig", "mkdir \"$INPUT_NAME\"")]);
    for name in ["roses", "herbs"] {
        d.press("Run Dig");
        assert_eq!(d.value("Name").as_deref(), Some(""), "it asks anew");
        assert!(!d.path().join("src/Garden").join(name).exists());
        d.enter("Name", name);
        d.press("Run Dig");
        d.until("the run", |d| {
            d.path().join("src/Garden").join(name).is_dir()
        });
        d.ended(ids[0]);
    }
}

pub fn note_shows_how_to_ask() {
    let (mut d, ..) = garden(&[]);
    d.press("Add command");
    // The example, as the note shows it.
    let said = d.all();
    let from = said.find("\"$INPUT_").expect("an example");
    let example = &said[from..=from + 1 + said[from + 1..].find('"').unwrap()];
    d.enter("Label", "Say it");
    d.enter("Command", &format!("echo {example}"));
    d.press("Add command");
    d.press("Run Say it");
    assert!(matches!(d.h.state().view.sheet, Sheet::RunCommand(_)));
    let asks = example.trim_matches(['"', '$']).strip_prefix("INPUT_");
    let asks = asks.unwrap().replace('_', " ").to_lowercase();
    let field = d.control(|n| n.to_lowercase() == asks).expect("a field");
    assert!(field.accesskit_node().is_text_input(), "{asks}");
}

/// Garden's command Water, shared as it was added, and linked in Herbs.
fn linked() -> (Desk, [ProjectId; 2]) {
    let (mut d, garden, _) = garden(&[]);
    let herbs = d.project("Herbs", &[]);
    write(&mut d, "Water", "mkdir wet");
    d.press("Share with other projects");
    d.press("Add command");
    d.show(herbs);
    d.press("Add command");
    d.press("Shared commands");
    d.press("Water");
    d.press("Add command");
    (d, [garden, herbs])
}

fn script(d: &Desk, project: ProjectId) -> String {
    let id = only(d, project);
    let s = d.state();
    let all = &s.project(project).unwrap().commands;
    all.iter().find(|c| c.id == id).unwrap().line.clone()
}

pub fn shared_command_is_offered() {
    let (mut d, [garden, herbs]) = linked();
    assert_eq!(script(&d, herbs), script(&d, garden));
    d.run("Water");
    let id = only(&d, herbs);
    d.ended(id);
    assert!(d.path().join("src/Herbs/wet").is_dir());
    assert!(!d.path().join("src/Garden/wet").exists());
}

pub fn linked_copies_change_together() {
    let (mut d, both) = linked();
    for (at, line) in [(0, "mkdir damp"), (1, "mkdir dry")] {
        d.show(both[at]);
        d.press("Edit Water");
        d.enter("Command", line);
        d.press("Save shared command");
        for project in both {
            assert_eq!(script(&d, project), line);
        }
    }
}

/// Garden here with the command Water, added in the window with Shed ticked
/// for it, and Weed, which nobody was ticked for.
fn ticked(gated: bool) -> (Desk, Other, ProjectId) {
    let (mut d, there) = two();
    let garden = d.project("Garden", &[]);
    d.command(garden, makes("Weed", "weeds"));
    d.show(garden);
    write(&mut d, "Water", "mkdir wet");
    d.press("Shed");
    if gated {
        d.press("Require approval for every remote run");
    }
    d.press("Add command");
    let here = d.id();
    there.core.act(Action::SelectPeer(here));
    wait(&there.core, "the command there", |s| {
        s.remote_commands
            .get(&here)
            .is_some_and(|all| !all.is_empty())
    });
    (d, there, garden)
}

/// Has Shed run the command called `label` of this computer.
fn asks(d: &Desk, there: &Other, project: ProjectId, label: &str) -> CommandId {
    let command = {
        let s = d.state();
        let all = &s.project(project).unwrap().commands;
        all.iter().find(|c| c.label == label).unwrap().id
    };
    there.core.act(Action::RunRemote {
        peer: d.id(),
        run: RunOf {
            project,
            command,
            chain: None,
            inputs: Vec::new(),
        },
        files: Vec::new(),
    });
    there.core.settle();
    command
}

/// How a run that Shed asked for ended there.
fn told(there: &Other, command: CommandId) -> CommandRun {
    let find = |s: &project_transfer::core::UiState| {
        let ended = |r: &&CommandRun| r.status != RunStatus::Running;
        let mut runs = s.remote_runs.iter();
        let run = runs.find(|((_, _, c), _)| *c == command)?.1;
        Some(run).filter(ended).cloned()
    };
    wait(&there.core, "the run to end", |s| find(s).is_some());
    find(&there.core.state()).unwrap()
}

pub fn ticked_computer_runs() {
    let (d, there, garden) = ticked(false);
    let water = asks(&d, &there, garden, "Water");
    let run = told(&there, water);
    assert_eq!(run.status, RunStatus::Exited(Some(0)));
    // It ran here, not there.
    assert!(d.path().join("src/Garden/wet").is_dir());
    let weed = asks(&d, &there, garden, "Weed");
    let run = told(&there, weed);
    assert!(matches!(run.status, RunStatus::Failed(_)), "{run:?}");
    assert!(!d.path().join("src/Garden/weeds").exists());
}

pub fn each_run_can_need_approval() {
    let (mut d, there, garden) = ticked(true);
    let wet = d.path().join("src/Garden/wet");
    for (answer, runs) in [
        ("Approve once", true),
        ("Deny", false),
        ("Approve once", true),
    ] {
        let water = asks(&d, &there, garden, "Water");
        d.until("the request", |d| d.on(|n| n == answer).is_some());
        assert!(d.says("Shed requests “Water” in “Garden”."), "{}", d.all());
        assert!(!wet.exists(), "it ran unasked");
        d.press(answer);
        let run = told(&there, water);
        assert_eq!(run.status == RunStatus::Exited(Some(0)), runs, "{run:?}");
        assert_eq!(wet.exists(), runs);
        if runs {
            std::fs::remove_dir(&wet).unwrap();
        }
    }
}

/// A command that nobody runs is no help to the proofs above.
#[test]
fn the_scripts_of_the_proofs_work_in_this_shell() {
    let (mut d, _, ids) = garden(&[("Say", "echo drip")]);
    assert_eq!(printed(&mut d, "Say", ids[0]), "drip");
}
