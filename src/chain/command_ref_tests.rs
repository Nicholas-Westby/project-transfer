use super::super::testing::{chain, command, group, id, project, saved, step, tools};
use super::super::{Chain, Repeat, Until, When};
use super::*;
use crate::input_types::InputType;
use crate::input_types::TypedInput;

/// `garden` with `Build`, and `tools` with a `Format` whose id another
/// command of `garden` has too, as a transfer can bring one id twice.
fn both() -> [Project; 2] {
    let garden = vec![command(1, "Build", "make"), command(2, "Lint", "make lint")];
    [
        project(garden),
        tools(vec![command(2, "Format", "./format.sh")]),
    ]
}

/// `Format` of `tools`, in a chain of `garden`.
fn format() -> CommandRef {
    CommandRef::new(id(600), id(2), id(500))
}

/// What older versions of the app wrote and read is what this one writes
/// for a chain of its own project's commands, byte for byte: what its user
/// let other computers run goes by a hash of it.
#[test]
fn a_chain_of_its_own_commands_is_saved_as_it_always_was() {
    let mut last = step(id(2)).on(When::Failure);
    *last.repeat_mut() = Some(Repeat {
        until: Until::Passes,
        times: 3,
        wait_s: 5,
    });
    let own: Chain = chain([step(id(1)), group("Ship", [step(id(1))]), last]);
    let written = serde_json::to_string(&own).unwrap();
    let one = "00000000-0000-0000-0000-000000000001";
    let two = "00000000-0000-0000-0000-000000000002";
    assert_eq!(
        written,
        format!(
            r#"{{"groups":[{{"command":"{one}","when":"AllPassed"}},{{"name":"Ship","when":"AllPassed","steps":[{{"command":"{one}","when":"AllPassed"}}]}},{{"command":"{two}","when":"Failure","repeat":{{"until":"Passes","times":3,"wait_s":5}}}}]}}"#
        )
    );
    assert_eq!(serde_json::from_str::<Chain>(&written).unwrap(), own);
}

#[test]
fn a_step_of_another_project_is_saved_with_that_project_beside_it() {
    let both: Chain = chain([step(id(1)), group("Tidy", [step(format())])]);
    let written = serde_json::to_value(&both).unwrap();
    assert_eq!(written["groups"][0].get("project"), None);
    let tidy = &written["groups"][1]["steps"][0];
    assert_eq!(tidy["command"], id(2).to_string());
    assert_eq!(tidy["project"], id(600).to_string());
    let text = written.to_string();
    assert_eq!(serde_json::from_str::<Chain>(&text).unwrap(), both);
    // The older version takes the step for one of the chain's own project,
    // where a command of that id can be. Its hash is another one there, so
    // no other computer has it run that.
    let older = text.replace(&format!(r#","project":"{}""#, id(600)), "");
    let read: Chain = serde_json::from_str(&older).unwrap();
    assert_ne!(read, both);
    let hash = super::super::review::hash;
    assert_ne!(hash(&read), hash(&both));
}

#[test]
fn a_step_runs_the_command_of_the_project_it_names_whatever_else_has_its_id() {
    let all = both();
    let p = &all[0];
    let found = |which| {
        let found: Found = member(&all, p, which).unwrap();
        let folder = runs_in(found.project).unwrap().to_string_lossy();
        (found.title(), folder.replace('\\', "/"))
    };
    let garden = "/home/me/Dev/garden".to_string();
    assert_eq!(found(id(2).into()), ("Lint".into(), garden.clone()));
    assert_eq!(
        found(format()),
        ("Format · tools".into(), "/home/me/Dev/tools".into())
    );
    // Named in full, its own project's is its own.
    let own = CommandRef {
        id: id(2),
        project: Some(id(500)),
    };
    assert_eq!(found(own), ("Lint".into(), garden));
    assert_eq!(CommandRef::new(id(500), id(2), id(500)), id(2).into());
    assert!(member(&all[..1], p, format()).is_none(), "no such project");
}

#[test]
fn a_step_whose_project_or_command_is_gone_says_which() {
    let mut all = both().to_vec();
    let steps: Chain = chain([step(id(1)), step(format())]);
    let check = |all: &[Project]| steps.check(all, &all[0]);
    assert_eq!(check(&all), Ok(()));
    let what = "Choose another command for it, or remove the step.";
    all[1].commands[0].deleted = true;
    let gone = format!("The command of step 2 is gone from the project tools. {what}");
    assert_eq!(check(&all), Err(gone.clone()));
    // Nor does it run another project's chain.
    all[1].commands[0] = saved(2, "Format", chain([step(id(3))]));
    assert_eq!(check(&all), Err(gone));
    all.pop();
    let gone = "The project of step 2 is no longer on this computer.";
    assert_eq!(check(&all), Err(format!("{gone} {what}")));
}

/// It needs a place for each folder that something of it runs in.
#[test]
fn a_chain_runs_only_once_each_project_of_it_has_a_folder_here() {
    let mut all = both();
    let steps: Chain = chain([step(id(1)), step(format())]);
    assert!(steps.review(&all, &all[0]).is_ok());
    all[1].folders[0].local_path = None;
    assert_eq!(
        steps.review(&all, &all[0]).unwrap_err(),
        "Step 2 runs in the project tools, whose primary folder has no place on this computer \
         yet. Choose one before running this chain."
    );
    // Its own project's too, which every step is told of.
    let elsewhere: Chain = chain([step(format())]);
    let mut all = both();
    all[0].folders[0].local_path = None;
    assert_eq!(
        elsewhere.review(&all, &all[0]).unwrap_err(),
        "Set the primary folder before running this chain."
    );
}

/// What its user looked over is where it runs as well as what.
#[test]
fn a_review_covers_the_other_project_too() {
    let steps: Chain = chain([step(id(1)), step(format())]);
    let review = |all: &[Project; 2]| steps.review(all, &all[0]).unwrap();
    let reviewed = review(&both());
    assert_eq!(review(&both()), reviewed);
    type Changes = [(&'static str, fn(&mut Project)); 5];
    let changes: Changes = [
        ("text", |p| p.commands[0].line = "./format.sh --all".into()),
        ("what the inputs take", |p| {
            p.commands[0].input_types = vec![TypedInput {
                var: "INPUT_A".into(),
                kind: InputType::builtin("name"),
            }];
        }),
        ("folder", |p| p.folders[0].local_path = Some("/tmp".into())),
        ("which folder is its main one", |p| {
            let mut other = p.folders[0].clone();
            other.id = id(700);
            p.primary = other.id;
            p.folders.push(other);
        }),
        ("what it is called", |p| p.name = "Tools".into()),
    ];
    for (what, change) in changes {
        let mut all = both();
        change(&mut all[1]);
        assert_ne!(review(&all), reviewed, "{what}");
    }
}

/// A paired computer is told whose a step is, in a field and for older
/// versions in its name, and never where that project's folder is.
#[test]
fn another_computer_is_told_whose_a_step_is_and_not_where_it_runs() {
    let all = both();
    let steps: Chain = chain([step(id(1)), step(format())]);
    let here = steps.outline(&all, &all[0]).unwrap();
    let there = steps.remote_outline(&all, &all[0]).unwrap();
    let step = |o: &super::super::Outline| o.chain.numbered()[1].1.command.clone();
    assert_eq!(step(&here).label, "Format");
    assert!(step(&here).folder.is_some());
    assert_eq!(step(&there).label, "Format · tools");
    assert_eq!(step(&there).project.as_deref(), Some("tools"));
    let sent = serde_json::to_string(&there).unwrap();
    assert!(!sent.contains("/home/me"), "{sent}");
    let written = serde_json::to_string(&here).unwrap();
    assert!(!written.contains("/home/me"), "{written}");
}
