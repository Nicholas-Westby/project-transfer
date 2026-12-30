use super::super::testing::{chain, command, id, project, saved, step, tools};
use super::super::{allow, changed, paused, run_by_others, text_edited, text_hash, with_command};
use super::*;
use crate::model::{InstanceId, SharedCommandId};

const LAPTOP: InstanceId = InstanceId::from_u128(70);
const GARDEN: u128 = 500;
const TOOLS: u128 = 600;

/// `Format` of the project `tools`, in a chain of another one.
fn format() -> CommandRef {
    CommandRef::new(id(TOOLS), id(2), id(GARDEN))
}

/// `garden` with the chain `Release`, which runs its own `Build` and the
/// `Format` of `tools` and which the laptop may run, and `tools`, which
/// has the chain `Check` with its `Format` too.
fn both() -> Vec<Project> {
    let steps = chain([step(id(1)), step(format())]);
    let mut all = vec![
        project(vec![
            command(1, "Build", "make"),
            saved(4, "Release", steps.clone()),
        ]),
        tools(vec![
            command(2, "Format", "./format.sh"),
            saved(5, "Check", chain([step(id(2))])),
        ]),
    ];
    let seen = steps.texts(&all, &all[0]);
    allow(&mut all[0].commands[1], vec![LAPTOP], seen);
    all
}

fn release_paused(all: &[Project]) -> bool {
    let c = &all[0].commands[1];
    let (steps, r) = (c.chain.as_ref().unwrap(), c.remote.as_ref().unwrap());
    paused(all, &all[0], steps, r)
}

fn names(chains: &[InChain], at: u128) -> Vec<String> {
    let quoted = |name: &str| format!("`{name}`");
    chains.iter().map(|u| u.named(id(at), quoted)).collect()
}

#[test]
fn a_chain_waits_for_its_user_when_another_projects_command_changes() {
    assert!(!release_paused(&both()));
    type Changes = [(&'static str, fn(&mut Vec<Project>)); 3];
    let changes: Changes = [
        ("a newer text came", |all| {
            all[1].commands[0].line = "rm".into()
        }),
        ("it was deleted", |all| all[1].commands[0].deleted = true),
        ("its project is gone", |all| {
            all.pop();
        }),
    ];
    for (what, change) in changes {
        let mut all = both();
        change(&mut all);
        assert!(release_paused(&all), "{what}");
    }
    let mut all = both();
    all[1].commands[0].line = "rm".into();
    let c = &all[0].commands[1];
    let (steps, r) = (c.chain.as_ref().unwrap(), c.remote.as_ref().unwrap());
    let changed = changed(&all, &all[0], steps, r);
    let changed: Vec<String> = changed.iter().map(|f| f.title()).collect();
    assert_eq!(changed, ["Format · tools"]);
    // A command of its own project with that id is another one.
    let mut all = both();
    all[0].commands.push(command(2, "Lint", "make lint"));
    assert!(!release_paused(&all));
    all[0].commands[2].line = "make lint-all".into();
    assert!(!release_paused(&all));
}

#[test]
fn the_chains_of_every_project_with_a_command_are_told_apart() {
    let all = both();
    let with = |project, n| with_command(&all, id(project), id(n));
    assert_eq!(
        names(&with(TOOLS, 2), TOOLS),
        ["`Check`", "`Release` in `garden`"]
    );
    assert_eq!(names(&with(GARDEN, 1), GARDEN), ["`Release`"]);
    assert!(with(GARDEN, 2).is_empty(), "no command of `garden`");
    let run = run_by_others(&all, id(TOOLS), id(2));
    assert_eq!(names(&run, TOOLS), ["`Release` in `garden`"]);
    assert_eq!(
        names(&using_project(&all, id(TOOLS)), TOOLS),
        ["`Release` in `garden`"]
    );
    assert!(using_project(&all, id(GARDEN)).is_empty());
}

/// What a computer may run there it must not move by itself, or it would
/// choose what a script of that folder's is.
#[test]
fn a_project_whose_commands_others_run_in_a_chain_is_placed_by_its_user() {
    let mut all = both();
    let by_user = |all: &[Project]| {
        let p = &all[1];
        remote_commands::placed_by_user(all, p, p.primary)
    };
    let why = Some("other computers run this project's commands in it");
    assert_eq!(by_user(&all), why);
    // Paused, or with the command gone for now, it can go on later.
    all[1].commands[0].line = "rm".into();
    assert_eq!(by_user(&all), why);
    all[1].commands[0].deleted = true;
    assert_eq!(by_user(&all), why);
    allow(&mut all[0].commands[1], Vec::new(), Vec::new());
    assert_eq!(by_user(&all), None);
}

#[test]
fn an_edit_by_its_user_reaches_the_chains_of_other_projects() {
    let mut all = both();
    let was = text_hash("./format.sh", &[]);
    all[1].commands[0].line = "./format.sh --all".into();
    let now = text_hash("./format.sh --all", &[]);
    // The id alone doesn't say which command it was.
    text_edited(&mut all, &[(id(GARDEN), id(2))], Some(&was), &now);
    assert!(release_paused(&all));
    text_edited(&mut all, &[(id(TOOLS), id(2))], Some(&was), &now);
    assert!(!release_paused(&all));
}

#[test]
fn a_chain_goes_on_naming_a_project_that_takes_another_id() {
    let mut all = both();
    all[1].id = id(601);
    follow_link(&mut all, id(TOOLS), id(601));
    assert!(!release_paused(&all));
    let chain_of = |all: &[Project], p: usize| all[p].commands[1].chain.clone().unwrap();
    let moved = CommandRef::new(id(601), id(2), id(GARDEN));
    assert_eq!(chain_of(&all, 0).commands(), [id(1).into(), moved]);
    assert_eq!(chain_of(&all, 1), chain_of(&both(), 1), "its own steps");
    // One that waits for its user still does.
    let mut all = both();
    all[1].commands[0].line = "rm".into();
    all[1].id = id(601);
    follow_link(&mut all, id(TOOLS), id(601));
    assert!(release_paused(&all));
    let mut all = both();
    all[0].commands[1].chain = Some(chain([step(format())]).tidied());
    all[1].id = id(601);
    follow_link(&mut all, id(TOOLS), id(601));
    assert!(release_paused(&all), "its steps were never allowed");
    // The chain's own project may take the id of one that is gone.
    let mut all = both();
    all.pop();
    all[0].id = id(TOOLS);
    follow_link(&mut all, id(GARDEN), id(TOOLS));
    assert_eq!(chain_of(&all, 0).commands(), [id(1).into(), id(2).into()]);
}

#[test]
fn a_shared_chain_goes_on_naming_a_project_that_takes_another_id() {
    let script = SharedCommandId::from_u128(9);
    let own = CommandRef {
        id: id(2),
        project: Some(id(TOOLS)),
    };
    let entry = |steps| SharedCommand {
        id: SharedCommandId::from_u128(8),
        local: Some(LocalShare::Chain(steps)),
        label: "Release".into(),
        line: String::new(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: crate::model::Os::Linux,
        updated_at_ms: 10,
        deleted: false,
    };
    let mut library = [entry(chain([step(script), step(own)]))];
    library_follows(&mut library, id(TOOLS), id(601));
    let moved = CommandRef {
        project: Some(id(601)),
        ..own
    };
    assert_eq!(library, [entry(chain([step(script), step(moved)]))]);
}

/// Another computer could send a project of that id again, with the same
/// texts, to a folder it names.
#[test]
fn a_project_that_went_and_came_again_needs_its_users_word_for_the_chain() {
    let mut all = both();
    let tools = all.pop().unwrap();
    forget_gone(&mut all);
    all.push(tools);
    assert!(release_paused(&all));
    // With every project there, nothing of it goes.
    let mut all = both();
    forget_gone(&mut all);
    assert_eq!(all, both());
}
