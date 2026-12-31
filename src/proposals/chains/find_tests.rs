//! Which commands of other projects a proposed chain finds, and what its
//! proposer hears of the rest: any of a project that computer has too, and
//! elsewhere only what runs for it.

use super::super::super::check::tests::{DESK, KEPT, LAPTOP, SITE, site};
use super::super::super::{NewChain, Proposed, ProposedItem};
use super::super::testing::{FORMAT, PUBLISH, TOOLS, asked, item, of, releasing, there, tools};
use super::*;
use crate::chain::testing::{chain, group, step};
use uuid::Uuid;

const OTHER: Uuid = Uuid::from_u128(5);

fn and_site(others: impl IntoIterator<Item = Project>) -> Vec<Project> {
    [site()].into_iter().chain(others).collect()
}

/// A new chain for `Site` that deploys, and then does what `named` says.
fn deploys_and(named: Named) -> ProposedItem {
    let tidy = group("Tidy", [step(named)]);
    let what = Proposed::NewChain {
        label: "Ship".into(),
        description: String::new(),
        steps: chain([step(Named::from("Deploy")), tidy]),
    };
    item(SITE, what)
}

/// What the step that `named` stands for runs, in a proposal of nothing
/// else, or why it can't.
fn finds(named: Named, projects: &[Project], both: &[ProjectId]) -> Result<Runs, String> {
    let taken = asked(&[deploys_and(named)], projects, both).map_err(|problems| {
        assert_eq!((problems.len(), problems[0].item), (1, 0));
        problems[0].problem.clone()
    });
    Ok(last(&taken?[0]))
}

/// What the last step of a new chain runs.
fn last(item: &Item) -> Runs {
    let What::NewChain(NewChain { steps, .. }) = &item.what else {
        panic!("{item:?}")
    };
    steps.numbered().last().unwrap().1.command.clone()
}

const NOWHERE: &str = "Step 2.1 names no command of another project that Desktop tells this \
                       computer of. In a project both computers have, take the name or id of a \
                       command, not of a chain, from GET /v1/groups?computer=<its name or id>. \
                       In any other, name one that GET /v1/commands lists, also as a step of a \
                       chain there. For a new command, put the item that adds it before the \
                       chain.";

/// Their names and ids are on the list it gets of that project.
#[test]
fn in_a_project_the_other_computer_has_too_any_command_can_be_a_step() {
    let all = and_site([tools()]);
    let (project, command) = (TOOLS.to_string(), PUBLISH.to_string());
    for named in [
        of("tools", "Publish"),
        of(" Tools ", " publish "),
        of(&project, &command),
    ] {
        assert_eq!(finds(named, &all, &[TOOLS]), Ok(there(PUBLISH)));
    }
    // That list doesn't say which are chains, so this doesn't either.
    for name in ["Nightly", "Lint"] {
        let said = finds(of("tools", name), &all, &[TOOLS]);
        assert_eq!(said, Err(NOWHERE.into()), "{name}");
    }
}

/// Else names could be tried one by one until one is there.
#[test]
fn elsewhere_what_it_may_not_know_of_reads_as_what_is_not_there() {
    // One project it may run a command of, and one it may not.
    let mut payroll = tools();
    (payroll.id, payroll.name) = (OTHER, "payroll".into());
    let remote = payroll.commands[0].remote.as_mut();
    remote.unwrap().computers = vec![DESK];
    let all = and_site([tools(), payroll]);
    let format = finds(of("tools", "Format"), &all, &[]);
    assert_eq!(format, Ok(there(FORMAT)));
    let (publish, other) = (PUBLISH.to_string(), OTHER.to_string());
    for (project, command) in [
        ("tools", "Publish"),
        ("tools", &publish),
        ("tools", "Nightly"),
        ("tools", "Lint"),
        ("payroll", "Format"),
        ("payroll", "Lint"),
        (&other, "Format"),
        ("nothing", "Format"),
        ("", "Format"),
    ] {
        let said = finds(of(project, command), &all, &[SITE]);
        assert_eq!(said, Err(NOWHERE.into()), "{command} of {project}");
    }
}

/// It reads there which commands those are, and of which projects.
#[test]
fn a_step_of_a_chain_it_may_run_can_be_one_of_another_chain() {
    let publish = |release: Project| finds(of("tools", "Publish"), &[release, tools()], &[]);
    assert_eq!(publish(releasing(&[LAPTOP])), Ok(there(PUBLISH)));
    // Not one that another computer runs, or that waits for its user.
    assert_eq!(publish(releasing(&[DESK])), Err(NOWHERE.into()));
    let mut held_back = releasing(&[LAPTOP]);
    let remote = held_back.commands[2].remote.as_mut().unwrap();
    remote.allowed_hash = "another".into();
    assert_eq!(publish(held_back), Err(NOWHERE.into()));
}

/// Of that one it hears more, as the item is for it.
#[test]
fn naming_the_chains_own_project_is_the_same_as_leaving_it_out() {
    let all = and_site([tools()]);
    for given in ["Site", " site ", &SITE.to_string()] {
        let found = finds(of(given, "Deploy"), &all, &[]);
        assert_eq!(found, Ok(Runs::Command(KEPT)), "{given}");
        let why = finds(of(given, "Lint"), &all, &[]).unwrap_err();
        assert!(
            why.starts_with("`Site` on Desktop has no command named `Lint`, which step 2.1 names."),
            "{why}"
        );
    }
}

#[test]
fn of_two_projects_of_one_name_only_those_it_may_know_of_ask_for_an_id() {
    let mut twin = tools();
    twin.id = OTHER;
    twin.commands.iter_mut().for_each(|c| c.remote = None);
    let mut all = and_site([tools(), twin]);
    // It hears of no other, and gets the one it knows.
    let format = || of("tools", "Format");
    assert_eq!(finds(format(), &all, &[]), Ok(there(FORMAT)));
    assert_eq!(
        finds(format(), &all, &[OTHER]).unwrap_err(),
        format!(
            "Desktop has more than one project named `tools`, which step 2.1 names. Give the id \
             of one instead: {TOOLS}, {OTHER}."
        )
    );
    let by_id = finds(of(&TOOLS.to_string(), "Format"), &all, &[OTHER]);
    assert_eq!(by_id, Ok(there(FORMAT)));
    // Nor of one that is called as the chain's own.
    all[2].name = "Site".into();
    let own = |both: &[ProjectId]| finds(of("Site", "Deploy"), &all, both);
    assert_eq!(own(&[]), Ok(Runs::Command(KEPT)));
    let why = own(&[OTHER]).unwrap_err();
    assert!(why.contains("more than one project named `Site`"), "{why}");
}

#[test]
fn of_two_commands_of_one_name_only_those_it_may_know_of_ask_for_an_id() {
    let mut p = tools();
    p.commands[1].label = "Format".into();
    let all = and_site([p]);
    let format = |both: &[ProjectId]| finds(of("tools", "Format"), &all, both);
    assert_eq!(format(&[]), Ok(there(FORMAT)));
    let why = format(&[TOOLS]).unwrap_err();
    assert!(
        why.starts_with("`tools` on Desktop has more than one command named `Format`")
            && why.contains("Give the id of one GET /v1/groups?computer="),
        "{why}"
    );
    let by_id = finds(of("tools", &PUBLISH.to_string()), &all, &[TOOLS]);
    assert_eq!(by_id, Ok(there(PUBLISH)));
}

/// Also where all that computer knows of the project is what it adds.
#[test]
fn a_step_can_be_a_command_that_an_earlier_item_adds_to_another_project() {
    let mut p = tools();
    p.commands.iter_mut().for_each(|c| c.remote = None);
    let all = and_site([p]);
    let lint = item(
        TOOLS,
        Proposed::New {
            label: "Lint".into(),
            line: "make lint".into(),
            description: String::new(),
            inputs: vec![],
        },
    );
    let runs_lint = deploys_and(of("tools", "lint"));
    let taken = asked(&[lint.clone(), runs_lint.clone()], &all, &[]).unwrap();
    assert_eq!(last(&taken[1]), Runs::Item(0));
    // What else is there it still hears nothing of, and a command that
    // comes after the chain isn't there yet.
    for items in [
        [lint.clone(), deploys_and(of("tools", "Publish"))],
        [runs_lint, lint.clone()],
    ] {
        let why = asked(&items, &all, &[]).unwrap_err();
        assert_eq!((why.len(), why[0].problem.as_str()), (1, NOWHERE));
    }
    // It is that project's, and the chain's own has none of the name.
    let own = asked(&[lint, deploys_and(Named::from("Lint"))], &all, &[]);
    let why = own.unwrap_err()[0].problem.clone();
    assert!(
        why.starts_with("`Site` on Desktop has no command named `Lint`"),
        "{why}"
    );
}

#[test]
fn a_command_of_another_project_is_found_by_the_name_an_earlier_item_gives_it() {
    let rename = Proposed::Change {
        command: FORMAT,
        label: Some("Format all".into()),
        line: None,
        description: None,
        inputs: vec![],
    };
    for name in ["Format all", "Format"] {
        let items = [item(TOOLS, rename.clone()), deploys_and(of("tools", name))];
        let taken = asked(&items, &and_site([tools()]), &[]).unwrap();
        assert_eq!(last(&taken[1]), there(FORMAT), "{name}");
    }
}
