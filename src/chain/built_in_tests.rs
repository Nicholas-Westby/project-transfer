use super::*;
use crate::chain::testing::{chain, command, id, project, saved, step};
use crate::chain::{Chain, Does, allow, called, calls, paused};
use crate::model::CommandId;
use crate::remote_commands::{allowed, placed_by_user};

const LAPTOP: Uuid = Uuid::from_u128(77);
const DESK: Uuid = Uuid::from_u128(78);

fn push() -> BuiltIn {
    BuiltIn::with(Task::PushFiles, LAPTOP, "Laptop")
}

fn build_and_push() -> Chain {
    chain([step(id(1)), step(push())])
}

#[test]
fn a_step_is_saved_with_all_there_is_to_it() {
    let steps = chain([
        step(id(1)),
        step(BuiltIn {
            over: true,
            ..push()
        }),
        step(BuiltIn::alone(Task::Environment)),
    ]);
    let json = serde_json::to_value(&steps).unwrap();
    let of = |n: usize| &json["groups"][n]["built_in"];
    assert!(of(0).is_null(), "a command is saved as it always was");
    assert_eq!(
        *of(1),
        serde_json::json!({
            "task": "push_files",
            "with": { "id": LAPTOP, "name": "Laptop" },
            "over": true,
        })
    );
    assert_eq!(*of(2), serde_json::json!({ "task": "environment" }));
    assert_eq!(serde_json::from_value::<Chain>(json).unwrap(), steps);
}

#[test]
fn an_older_version_finds_no_command_of_its_id() {
    let id_of = |b: BuiltIn| -> CommandId {
        let json = serde_json::to_value(chain([step(b)])).unwrap();
        serde_json::from_value(json["groups"][0]["command"].clone()).unwrap()
    };
    // The same each time, or the chain would read as changed.
    assert_eq!(id_of(push()), id_of(push()));
    let desk = BuiltIn::with(Task::PushFiles, DESK, "Laptop");
    assert_ne!(id_of(push()), id_of(desk));
    let pull = BuiltIn::with(Task::PullFiles, LAPTOP, "Laptop");
    assert_ne!(id_of(push()), id_of(pull));
}

#[test]
fn what_only_a_later_version_does_is_kept_and_does_not_run() {
    let json = serde_json::json!({ "groups": [{
        "command": id(9),
        "built_in": { "task": "send_a_postcard", "to": "Lisbon" },
        "when": "Always",
    }]});
    let steps: Chain = serde_json::from_value(json).unwrap();
    let p = project(Vec::new());
    assert_eq!(
        steps.check(&[], &p),
        Err(
            "Step 1 does something that this version of Project Transfer doesn't have. Choose \
             another command for it, or remove the step."
                .into()
        )
    );
}

#[test]
fn other_computers_read_whom_it_is_with_and_no_id() {
    let p = project(vec![command(1, "Build", "make")]);
    let steps = build_and_push();
    let here = steps.outline(&[], &p).unwrap();
    let there = steps.remote_outline(&[], &p).unwrap();
    let [here, there] = [&here, &there].map(|o| &o.chain.numbered()[1].1.command);
    assert_eq!(here.label, "Push files to Laptop");
    assert_eq!(here.line, push().about());
    assert_eq!(there.label, here.label);
    let with = there.built_in.as_ref().unwrap().with.as_ref().unwrap();
    assert_eq!((with.id, with.name.as_str()), (Uuid::nil(), "Laptop"));
    // Read on another computer, "this computer" would be that one.
    for task in Task::WITH_A_COMPUTER.into_iter().chain(Task::ALONE) {
        for over in [false, true] {
            let b = BuiltIn {
                task,
                over,
                ..push()
            };
            let line = b.shown_elsewhere().line;
            assert!(line.starts_with("Built-in step. "), "{line}");
            assert!(!line.contains("this computer"), "{line}");
            let mut words = line.split(|c: char| !c.is_alphabetic());
            assert!(!words.any(|w| w == "here"), "{line}");
        }
    }
}

#[test]
fn its_words_ask_for_nothing() {
    let named = BuiltIn::with(Task::PushFiles, LAPTOP, "$INPUT_NAME");
    assert!(named.about().contains("$INPUT_NAME"));
    let p = project(Vec::new());
    let shown = chain([step(named)]).outline(&[], &p).unwrap().chain;
    assert!(shown.inputs().is_empty());
}

#[test]
fn a_computer_that_changes_its_name_is_called_by_the_new_one() {
    let mut c = saved(5, "Release", build_and_push());
    let p = project(vec![command(1, "Build", "make")]);
    let seen = build_and_push().texts(&[], &p);
    allow(&mut c, vec![DESK], seen);
    let mut all = [project(vec![command(1, "Build", "make"), c])];
    let title = |all: &[Project]| {
        let chain = all[0].commands[1].chain.as_ref().unwrap();
        chain.built_ins()[0].title()
    };
    let runs = |all: &[Project]| allowed(all, &all[0], &all[0].commands[1], DESK);
    assert!(runs(&all));

    assert!(
        !called(&mut all, &mut [], DESK, "Tower"),
        "another computer"
    );
    assert!(!called(&mut all, &mut [], LAPTOP, "Laptop"), "as it was");
    assert!(!calls(&all, &[], LAPTOP, "Travel laptop"));
    assert!(called(&mut all, &mut [], LAPTOP, "Travel laptop"));
    assert_eq!(title(&all), "Push files to Travel laptop");
    assert!(calls(&all, &[], LAPTOP, "Travel laptop"));
    assert!(runs(&all), "a new name is no new chain");
}

#[test]
fn a_chain_waits_for_its_user_once_a_step_does_something_else() {
    let p = project(vec![command(1, "Build", "make")]);
    let mut c = saved(5, "Release", build_and_push());
    allow(&mut c, vec![DESK], build_and_push().texts(&[], &p));
    let r = c.remote.unwrap();
    assert!(!paused(&[], &p, &c.chain.unwrap(), &r));
    let over = BuiltIn {
        over: true,
        ..push()
    };
    let desk = BuiltIn::with(Task::PushFiles, DESK, "Laptop");
    for other in [over, desk] {
        let changed = chain([step(id(1)), step(other)]).tidied();
        assert!(paused(&[], &p, &changed, &r));
    }
}

#[test]
fn a_run_is_held_to_every_folder_that_files_are_copied_in() {
    let mut p = project(vec![command(1, "Build", "make")]);
    let mut second = p.folders[0].clone();
    second.id = id(990);
    p.folders.push(second);
    let mut moved = p.clone();
    moved.folders[1].local_path = Some("/home/me/other".into());
    let review = |steps: &Chain, p: &Project| steps.review(&[], p).unwrap();
    let build = chain([step(id(1))]);
    assert_eq!(review(&build, &p), review(&build, &moved));
    let push = build_and_push();
    assert_ne!(review(&push, &p), review(&push, &moved));
}

#[test]
fn only_its_user_places_folders_that_others_have_copied() {
    let with = |b: BuiltIn, computers: Vec<InstanceId>| {
        let mut p = project(Vec::new());
        let mut c = saved(5, "Send", chain([step(b)]));
        allow(&mut c, computers, Vec::new());
        p.commands.push(c);
        let other = id(990);
        placed_by_user(&[], &p, other)
    };
    assert_eq!(
        with(push(), vec![DESK]),
        Some("other computers run a chain that copies or compares its files")
    );
    assert_eq!(with(push(), Vec::new()), None);
    let alone = BuiltIn::alone(Task::Environment);
    assert_eq!(with(alone, vec![DESK]), None);
}

#[test]
fn every_task_has_a_word_that_finds_it() {
    for task in Task::WITH_A_COMPUTER.into_iter().chain(Task::ALONE) {
        assert_eq!(Task::of(task.word()), Some(task));
        let saved = serde_json::to_value(task).unwrap();
        assert_eq!(saved, task.word(), "saved by the same word");
    }
    assert_eq!(Task::of("unknown"), None);
    let does: Does = push().into();
    assert_eq!(does.built_in(), Some(&push()));
    assert_eq!(does.command(), None);
}

#[test]
fn a_chain_does_the_same_once_its_computer_is_called_something_else() {
    let pushes = |with: Uuid, name: &str, over: bool| {
        chain([
            step(id(1)),
            step(BuiltIn {
                over,
                ..BuiltIn::with(Task::PushFiles, with, name)
            }),
        ])
    };
    let was = pushes(LAPTOP, "Laptop", false);
    assert!(was.does_as(&was));
    assert!(was.does_as(&pushes(LAPTOP, "Big laptop", false)));
    assert!(!was.does_as(&pushes(DESK, "Laptop", false)));
    assert!(!was.does_as(&pushes(LAPTOP, "Laptop", true)));
    assert!(!was.does_as(&chain([step(id(1))])));
}
