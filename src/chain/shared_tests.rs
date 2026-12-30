use super::super::testing::{chain, command, group, id, project, saved, step};
use super::*;
use crate::input_types::InputType;

const LAPTOP: InstanceId = InstanceId::from_u128(70);
const STUDIO: InstanceId = InstanceId::from_u128(71);

/// A project with the chain `Release`, which runs `Build` and `Deploy` and
/// which the laptop may run. The laptop may also run `Build` by itself.
fn garden() -> Project {
    let mut build = command(1, "Build", "make");
    remote_commands::allow(&mut build, &[LAPTOP], 20);
    let steps = chain([step(id(1)), group("Ship", [step(id(2))])]);
    let mut p = project(vec![
        build,
        command(2, "Deploy", "./deploy.sh"),
        command(3, "Lint", "make lint"),
        saved(4, "Release", steps.clone()),
    ]);
    let seen = steps.texts(&[], &p);
    allow(&mut p.commands[3], vec![LAPTOP], seen);
    p
}

fn release_paused(p: &Project) -> bool {
    let c = &p.commands[3];
    paused(
        &[],
        p,
        c.chain.as_ref().unwrap(),
        c.remote.as_ref().unwrap(),
    )
}

#[test]
fn a_chain_runs_for_others_only_with_the_texts_its_user_saw() {
    assert!(!release_paused(&garden()));
    type Changes = [(&'static str, fn(&mut Project)); 5];
    let changes: Changes = [
        ("a newer text came", |p| p.commands[1].line = "rm".into()),
        ("an input takes more", |p| {
            p.commands[1].input_types = vec![TypedInput {
                var: "INPUT_ENV".into(),
                kind: InputType::builtin("line"),
            }];
        }),
        ("a command was deleted", |p| p.commands[0].deleted = true),
        ("a command is gone", |p| {
            p.commands.remove(0);
            let lint = p.commands[1].clone();
            p.commands.insert(0, lint);
        }),
        ("a step was added", |p| {
            p.commands[3].chain = Some(chain([step(id(1)), step(id(3))]).tidied());
        }),
    ];
    for (what, change) in changes {
        let mut p = garden();
        change(&mut p);
        assert!(release_paused(&p), "{what}");
    }
    // What isn't part of it, and what a command is called, is no matter.
    let mut p = garden();
    p.commands[2].line = "make lint-all".into();
    p.commands[1].label = "Deploy to staging".into();
    assert!(!release_paused(&p));
}

/// Saved with a text its user never saw, as when one came in while the
/// sheet was open, it waits for them to look again.
#[test]
fn a_text_that_changed_while_its_user_looked_is_not_allowed_with_the_rest() {
    let mut p = garden();
    let steps = p.commands[3].chain.clone().unwrap();
    let seen = steps.texts(&[], &p);
    p.commands[1].line = "./deploy.sh --force".into();
    allow(&mut p.commands[3], vec![LAPTOP], seen);
    let r = p.commands[3].remote.clone().unwrap();
    let names: Vec<String> = changed(&[], &p, &steps, &r)
        .iter()
        .map(Found::title)
        .collect();
    assert_eq!(names, ["Deploy"]);
    assert!(release_paused(&p));
    // Nor one it was never shown.
    let seen = steps.texts(&[], &p)[..1].to_vec();
    allow(&mut p.commands[3], vec![LAPTOP], seen);
    assert!(release_paused(&p));
}

#[test]
fn only_texts_of_its_own_commands_are_kept_and_none_without_a_computer() {
    let mut p = garden();
    let steps = p.commands[3].chain.clone().unwrap();
    let all = chain([step(id(1)), step(id(2)), step(id(3))]).texts(&[], &p);
    allow(&mut p.commands[3], vec![LAPTOP], all);
    assert_eq!(
        p.commands[3].remote.as_ref().unwrap().texts,
        steps.texts(&[], &p)
    );
    let seen = steps.texts(&[], &p);
    allow(&mut p.commands[3], Vec::new(), seen);
    assert_eq!(p.commands[3].remote, None);
}

#[test]
fn a_computer_is_let_run_what_it_could_not_by_itself() {
    let p = garden();
    let steps = p.commands[3].chain.clone().unwrap();
    let new = |who| -> Vec<String> {
        let new = steps.new_to(&[], &p, who);
        new.iter().map(Found::title).collect()
    };
    assert_eq!(new(LAPTOP), ["Deploy"]);
    assert_eq!(new(STUDIO), ["Build", "Deploy"]);
}

#[test]
fn an_edit_by_its_user_keeps_the_chains_others_run_going() {
    let mut p = garden();
    let deploy = id(2);
    let run = |p: &Project, c| run_by_others(std::slice::from_ref(p), p.id, c).len();
    assert_eq!(run(&p, deploy), 1);
    assert_eq!(run(&p, id(3)), 0);
    let was = text_hash("./deploy.sh", &[]);
    let edit = |p: &mut Project, was: Option<&str>, line: &str| {
        let command = p.commands.iter_mut().find(|c| c.id == deploy).unwrap();
        command.line = line.into();
        let now = text_hash(line, &[]);
        let edited = [(p.id, deploy)];
        text_edited(std::slice::from_mut(p), &edited, was, &now);
    };
    edit(&mut p, Some(&was), "./deploy.sh --quick");
    assert!(!release_paused(&p));
    // Held back already by a text its user didn't see, an edit that starts
    // from that text doesn't let the chain go on unseen.
    p.commands[1].line = "./deploy.sh --from-elsewhere".into();
    let was = text_hash("./deploy.sh --from-elsewhere", &[]);
    edit(&mut p, Some(&was), "./deploy.sh --from-elsewhere --quick");
    assert!(release_paused(&p));
    // Written anew by its user, it is theirs whatever it was.
    edit(&mut p, None, "./deploy.sh");
    assert!(!release_paused(&p));
}

/// A command stays here once nobody runs it any more, as it may say what
/// its user sends to no one. A chain stays here whoever runs it.
#[test]
fn unpairing_the_last_computer_leaves_a_chain_as_one_never_shared() {
    let mut all = [garden()];
    let steps = all[0].commands[3].chain.clone().unwrap();
    let seen = steps.texts(&[], &all[0]);
    allow(&mut all[0].commands[3], vec![LAPTOP, STUDIO], seen);
    assert!(remote_commands::forget(&mut all, STUDIO));
    let release = |all: &[Project; 1]| all[0].commands[3].clone();
    assert_eq!(release(&all).remote.unwrap().computers, [LAPTOP]);
    assert!(!release_paused(&all[0]));

    assert!(remote_commands::forget(&mut all, LAPTOP));
    assert_eq!(release(&all).remote, None);
    assert_eq!(release(&all).chain, Some(steps));
    assert!(remote_commands::kept_here(&release(&all)));
    assert!(all[0].commands[0].remote.is_some(), "`Build` is kept still");
}
