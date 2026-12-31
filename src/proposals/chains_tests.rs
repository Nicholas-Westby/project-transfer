use super::super::check::tests::{
    DESK, KEPT, LAPTOP, SITE, TOKEN, change, check, new, problems, site,
};
use super::super::{Proposed, ProposedItem};
use super::*;
use crate::chain::testing::{chain, group, step};
use crate::chain::{Until, When, allow};
use crate::model::{Project, SharedCommandId};
use uuid::Uuid;

const RELEASE: Uuid = Uuid::from_u128(12);

/// `Site`, with a chain that `who` may run and that runs `Deploy`, which
/// the laptop may not run by itself.
fn with_chain(who: &[Uuid]) -> Project {
    let mut p = site();
    let mut c = p.commands[1].clone();
    (c.id, c.label, c.line) = (RELEASE, "Release".into(), String::new());
    c.chain = Some(chain([step(KEPT).on(When::Always)]));
    let texts = c.chain.as_ref().unwrap().texts(&[], &p);
    allow(&mut c, who.to_vec(), texts);
    p.commands.push(c);
    p
}

fn chained(label: &str, steps: Chain<Named>) -> ProposedItem {
    ProposedItem {
        options: Default::default(),
        project: SITE,
        note: String::new(),
        reason: String::new(),
        what: Proposed::NewChain {
            label: label.into(),
            description: " All of it. ".into(),
            steps,
        },
    }
}

fn rechained(steps: Option<Chain<Named>>, label: Option<&str>) -> ProposedItem {
    ProposedItem {
        options: Default::default(),
        project: SITE,
        note: String::new(),
        reason: "One more step.".into(),
        what: Proposed::ChangeChain {
            command: RELEASE,
            label: label.map(String::from),
            description: None,
            steps,
        },
    }
}

fn runs(name: &str) -> crate::chain::Item<Named> {
    step(Named::from(name))
}

/// By the name or the id it has there, also where it doesn't run for the
/// computer that proposes the chain: its user sees what each step runs.
#[test]
fn a_chains_commands_are_found_by_name_by_id_and_among_earlier_items() {
    let id = TOKEN.to_string();
    let items = [
        new("Lint", "make lint", &[]),
        change(TOKEN, Some("./token.sh"), "No input."),
        chained(
            " Release ",
            chain([
                runs("lint"),
                group(
                    "  Ship  ",
                    [runs("deploy"), runs(&id).times(Until::Passes, 3)],
                ),
            ]),
        ),
    ];
    let kept = check(&items, &[site()]).unwrap();
    let What::NewChain(n) = &kept[2].what else {
        panic!("{:?}", kept[2])
    };
    assert_eq!(
        (n.label.as_str(), n.description.as_str()),
        ("Release", "All of it.")
    );
    let want = chain([
        step(Runs::Item(0)).on(When::Always),
        group(
            "Ship",
            [
                step(Runs::Command(KEPT)).on(When::Always),
                step(Runs::Command(TOKEN)).times(Until::Passes, 3),
            ],
        ),
    ]);
    assert_eq!(n.steps, want);
}

/// A command renamed by an earlier item is found by the name it gets too.
#[test]
fn a_command_is_found_by_the_name_an_earlier_item_gives_it() {
    let mut rename = change(TOKEN, None, "A better name.");
    let Proposed::Change { label, .. } = &mut rename.what else {
        unreachable!()
    };
    *label = Some("Staging token".into());
    for name in ["Staging token", "API token"] {
        let items = [rename.clone(), chained("Release", chain([runs(name)]))];
        let kept = check(&items, &[site()]).unwrap();
        let What::NewChain(n) = &kept[1].what else {
            panic!()
        };
        assert_eq!(n.steps.numbered()[0].1.command, Runs::Command(TOKEN));
    }
}

#[test]
fn a_step_that_names_no_command_to_run_is_said_with_its_number() {
    let why = |items: &[ProposedItem], p: Project| {
        let said = problems(check(items, &[p]));
        said[0].1.clone()
    };
    let one = |name: &str| {
        [chained(
            "Nightly",
            chain([runs("Deploy"), group("", [runs(name)])]),
        )]
    };
    // It is told of the commands that run for it, and of no others.
    assert_eq!(
        why(&one("Build"), site()),
        "`Site` on Desktop has no command named `Build`, which step 2.1 names. It runs \
         `API token` there for this computer. For a new command, put the item that adds it \
         before the chain."
    );
    assert!(why(&one("Release"), with_chain(&[])).starts_with(
        "Step 2.1 names `Release`, which is a chain or a built-in command. A chain runs only \
         commands"
    ));
    let mut twins = site();
    let mut twin = twins.commands[1].clone();
    twin.id = Uuid::from_u128(13);
    twins.commands.push(twin);
    assert!(why(&one("Deploy"), twins).contains("more than one command named `Deploy`"));
    // One added after it isn't there yet.
    let after = [
        chained("Nightly", chain([runs("Lint")])),
        new("Lint", "make lint", &[]),
    ];
    assert!(why(&after, site()).contains("has no command named `Lint`, which step 1 names"));
    // Nor is one another item takes away.
    let delete = ProposedItem {
        options: Default::default(),
        project: SITE,
        note: String::new(),
        reason: "Unused.".into(),
        what: Proposed::Delete { command: TOKEN },
    };
    let gone = [delete, chained("Nightly", chain([runs("API token")]))];
    assert!(why(&gone, site()).contains("which another item of the proposal deletes"));
}

#[test]
fn a_proposal_cannot_delete_a_step_in_either_order() {
    let add = chained("Nightly", chain([group("Check", [runs("API token")])]));
    let edit = rechained(Some(chain([runs("API token")])), None);
    let delete = ProposedItem {
        options: Default::default(),
        project: SITE,
        note: String::new(),
        reason: "Retire it.".into(),
        what: Proposed::Delete { command: TOKEN },
    };
    for item in [add, edit] {
        for items in [[item.clone(), delete.clone()], [delete.clone(), item]] {
            let bad = problems(check(&items, &[with_chain(&[LAPTOP])]));
            assert_eq!(bad[0].0, 1);
            assert!(bad[0].1.contains("delet"), "{bad:?}");
        }
    }
    let mut p = with_chain(&[LAPTOP]);
    crate::remote_commands::allow(&mut p.commands[1], &[LAPTOP], 25);
    let delete = ProposedItem {
        options: Default::default(),
        what: Proposed::Delete { command: KEPT },
        ..delete
    };
    let rename = rechained(None, Some("Ship"));
    assert!(check(&[delete.clone(), rename], std::slice::from_ref(&p)).is_err());
    let replace = rechained(Some(chain([runs("API token")])), None);
    assert!(check(&[delete, replace], &[p]).is_ok());
}

#[test]
fn a_chain_is_held_to_its_limits_and_its_names_to_theirs() {
    let why = |item: ProposedItem| problems(check(&[item], &[site()]))[0].1.clone();
    assert_eq!(
        why(chained("Release", Chain::default())),
        "Add a step to the chain."
    );
    let hidden = group("Sh\u{200B}ip", [runs("Deploy")]);
    let said = why(chained("Release", chain([hidden])));
    assert!(
        said.contains("The name of group 1") && said.contains("U+200B"),
        "{said}"
    );
    let said = why(chained("Deploy", chain([runs("Deploy")])));
    assert!(
        said.contains("has a command named `Deploy` already"),
        "{said}"
    );
    let said = why(chained("Pull files", chain([runs("Deploy")])));
    assert!(said.contains("the app has built in"), "{said}");
}

#[test]
fn a_change_is_to_a_chain_that_runs_for_the_computer_that_proposes_it() {
    let steps = chain([runs("API token"), runs("Deploy")]);
    let more = rechained(Some(steps), Some("Ship"));
    let kept = check(std::slice::from_ref(&more), &[with_chain(&[LAPTOP])]).unwrap();
    let What::ChangeChain(c) = &kept[0].what else {
        panic!("{:?}", kept[0])
    };
    assert_eq!((c.command, c.label.as_deref()), (RELEASE, Some("Ship")));
    assert_eq!(c.steps.as_ref().unwrap().len_steps(), 2);

    let why = |item: &ProposedItem, p: Project| {
        let said = problems(check(std::slice::from_ref(item), &[p]));
        said[0].1.clone()
    };
    assert!(why(&more, with_chain(&[DESK])).contains("doesn't run that command"));
    let same = rechained(Some(chain([runs("Deploy")])), Some("Release"));
    assert_eq!(
        why(&same, with_chain(&[LAPTOP])),
        "It changes nothing: `Release` is like that already."
    );
    // Neither is taken for the other, whatever was sent.
    let mut text = change(RELEASE, Some("make"), "A text.");
    assert!(why(&text, with_chain(&[LAPTOP])).contains("is a chain on Desktop, not a command"));
    text = rechained(Some(chain([runs("Deploy")])), None);
    let Proposed::ChangeChain { command, .. } = &mut text.what else {
        unreachable!()
    };
    *command = TOKEN;
    assert!(why(&text, with_chain(&[LAPTOP])).contains("is a command on Desktop, not a chain"));
}

/// A paused chain runs for nobody until its user looks it over, so no
/// program changes it either.
#[test]
fn a_chain_held_back_takes_no_change() {
    let mut p = with_chain(&[LAPTOP]);
    p.commands[1].line = "./deploy.sh --from-elsewhere".into();
    p.commands[1].linked_to = Some(SharedCommandId::from_u128(5));
    let item = rechained(Some(chain([runs("API token")])), None);
    let said = problems(check(&[item], &[p]));
    assert!(
        said[0].1.contains("doesn't run that command"),
        "{}",
        said[0].1
    );
}
