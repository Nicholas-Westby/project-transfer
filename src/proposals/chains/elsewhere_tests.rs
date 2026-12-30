//! A proposal that changes a chain with a step of another project, or
//! deletes what such a step runs.

use super::super::check::tests::{LAPTOP, SITE, site};
use super::super::{Named, Proposed, ProposedItem};
use super::testing::{FORMAT, RELEASE, TOOLS, asked, item, of, releasing, tools};
use super::*;
use crate::chain::testing::{chain, step};
use crate::model::groups::Change;

/// New steps for `Release`, or none but a new name.
fn change(steps: Option<Chain<Named>>) -> ProposedItem {
    let label = steps.is_none().then(|| "Ship".to_string());
    let what = Proposed::ChangeChain {
        command: RELEASE,
        label,
        description: None,
        steps,
    };
    item(SITE, what)
}

fn delete(project: ProjectId, command: CommandId) -> ProposedItem {
    item(project, Proposed::Delete { command })
}

/// Read from the list and sent back as they are, also where the step's
/// command runs for that computer only in the chain.
#[test]
fn the_steps_as_they_are_change_nothing() {
    let all = [releasing(&[LAPTOP]), tools()];
    let asks = |publish: &str| {
        let steps = chain([step(Named::from("Deploy")), step(of("tools", publish))]);
        asked(&[change(Some(steps))], &all, &[])
    };
    assert_eq!(
        asks("Publish").unwrap_err()[0].problem,
        "It changes nothing: `Release` is like that already."
    );
    let kept = asks("Format").unwrap();
    let What::ChangeChain(change) = &kept[0].what else {
        panic!("{:?}", kept[0])
    };
    let steps = change.steps.as_ref().unwrap();
    assert_eq!(steps.numbered()[1].1.command, super::testing::there(FORMAT));
}

#[test]
fn a_proposal_cannot_delete_a_step_of_another_project_in_either_order() {
    let mut all = [releasing(&[LAPTOP]), tools()];
    let publish = all[1].commands[1].id;
    crate::remote_commands::allow(&mut all[1].commands[1], &[LAPTOP], 30);
    let runs = |name: &str| chain([step(of("tools", name))]);
    let new = Proposed::NewChain {
        label: "Tidy".into(),
        description: String::new(),
        steps: runs("Publish"),
    };
    for chain in [item(SITE, new), change(Some(runs("Publish"))), change(None)] {
        let gone = delete(TOOLS, publish);
        for items in [[chain.clone(), gone.clone()], [gone, chain]] {
            let problems = asked(&items, &all, &[]).unwrap_err();
            assert_eq!((problems.len(), problems[0].item), (1, 1));
            let why = &problems[0].problem;
            assert!(why.contains("runs `Publish`, which another item"), "{why}");
        }
    }
    // The new steps can leave it out.
    let items = [delete(TOOLS, publish), change(Some(runs("Format")))];
    assert!(asked(&items, &all, &[]).is_ok());
}

/// A transfer can bring one id into two projects.
#[test]
fn deleting_a_command_of_the_same_id_elsewhere_takes_nothing_from_a_chain_or_a_group() {
    let mut p = site();
    let token = p.commands[0].id;
    let mut other = tools();
    other.commands[0].id = token;
    p.commands[0].label = "Format".into();
    let all = [p, other];
    let steps = Proposed::NewChain {
        label: "Tidy".into(),
        description: String::new(),
        steps: chain([step(Named::from("Format"))]),
    };
    let moves = Proposed::Groups(vec![Change::Move {
        command: token.to_string(),
        computer: None,
        group: "Ungrouped".into(),
        position: Some(1),
    }]);
    for own in [steps, moves] {
        let items = [delete(TOOLS, token), item(SITE, own.clone())];
        assert!(asked(&items, &all, &[]).is_ok(), "{own:?}");
        let items = [delete(SITE, token), item(SITE, own)];
        assert!(asked(&items, &all, &[]).is_err());
    }
}
