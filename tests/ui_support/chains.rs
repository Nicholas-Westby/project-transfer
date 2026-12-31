//! Chains for the window's tests and screenshots: one of this computer's,
//! with groups in groups and steps that run again, also shared with
//! paired computers; one Desktop Swift Heron runs for this computer; and
//! one it proposes.

use super::proposals::{ONE, proposal, waits};
use super::remote::{DEPS, DESKTOP, HOOKS};
use crate::chain_support::{again, chain, group, on, step};
use project_transfer::chain::{self as chains, Chain, Shown, Until, When};
use project_transfer::core::UiState;
use project_transfer::input_types::{InputType, TypedInput};
use project_transfer::model::{Command, CommandId, InstanceId, Os, Project};
use project_transfer::proposals::{ChainChange, NewChain, NewCommand, Runs, What};
use project_transfer::protocol::RemoteCommand;
use uuid::Uuid;

/// The chain `Release`, in garden-planner.
pub const RELEASE: Uuid = Uuid::from_u128(900);
pub const TEST: Uuid = Uuid::from_u128(901);
pub const BUILD: Uuid = Uuid::from_u128(902);
pub const DEPLOY: Uuid = Uuid::from_u128(903);
pub const CHECK: Uuid = Uuid::from_u128(904);
pub const ROLL_BACK: Uuid = Uuid::from_u128(905);

pub const CHECK_LINE: &str = "curl --fail --silent http://127.0.0.1:8080/health";

pub fn command(id: Uuid, label: &str, line: &str) -> Command {
    Command {
        id,
        label: label.into(),
        line: line.into(),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::current(),
        updated_at_ms: 0,
        deleted: false,
        chain: None,
        minimum_s: None,
        last_run_hash: None,
        linked_to: None,
        remote: None,
    }
}

fn env() -> TypedInput {
    TypedInput {
        var: "INPUT_ENV".into(),
        kind: InputType::builtin("name"),
    }
}

/// The commands `Release` runs, after the seed's two.
pub fn with_commands(s: &mut UiState) {
    let mut deploy = command(DEPLOY, "Deploy", "./scripts/deploy.sh --env \"$INPUT_ENV\"");
    deploy.description = "Puts the build on a server.".into();
    deploy.input_types = vec![env()];
    let mut back = command(
        ROLL_BACK,
        "Roll back",
        "./scripts/deploy.sh --env \"$INPUT_ENV\" --previous",
    );
    back.input_types = vec![env()];
    s.projects[0].commands.extend([
        command(TEST, "Test", "cargo test --workspace"),
        command(BUILD, "Build", "cargo build --release"),
        deploy,
        command(CHECK, "Is it up", CHECK_LINE),
        back,
    ]);
}

/// Tests, then builds and deploys and waits for the server to be up, and
/// rolls back if any of it failed.
pub fn release() -> Chain {
    chain([
        on(When::Always, again(Until::Passes, 3, 5, step(TEST))),
        group(
            "Ship",
            [
                on(When::Always, step(BUILD)),
                step(DEPLOY),
                group(
                    "Wait until it's up",
                    [on(When::Always, again(Until::Passes, 30, 10, step(CHECK)))],
                ),
            ],
        ),
        on(When::AnyFailed, step(ROLL_BACK)),
    ])
}

/// `Release` in garden-planner, which `computers` may run too. The rest of
/// it runs for nobody else.
pub fn with_release(s: &mut UiState, computers: &[InstanceId]) {
    with_commands(s);
    let mut c = command(RELEASE, "Release", "");
    c.description = "Tests, builds and deploys the app.".into();
    add(&mut s.projects, c, release(), computers);
}

/// `Prepare workspace`, of the seed's own two commands, which ask for
/// nothing.
pub fn with_plain(s: &mut UiState) -> CommandId {
    let c = command(RELEASE, "Prepare workspace", "");
    let steps = chain([
        on(When::Always, step(HOOKS)),
        again(Until::Passes, 5, 0, step(DEPS)),
    ]);
    add(&mut s.projects, c, steps, &[]);
    RELEASE
}

/// `c`, a chain of `steps`, as the first command of the first project.
pub fn add(all: &mut [Project], mut c: Command, steps: Chain, computers: &[InstanceId]) {
    let texts = steps.texts(all, &all[0]);
    c.chain = Some(steps);
    chains::allow(&mut c, computers.to_vec(), texts);
    all[0].commands.insert(0, c);
}

/// What Desktop Swift Heron says of `c`, a chain it runs for this computer.
pub fn offered_as(all: &[Project], c: &Command) -> RemoteCommand {
    let (p, steps) = (&all[0], c.chain.as_ref().expect("a chain"));
    let mut outline = steps.outline(all, p).expect("its commands are there");
    // Made there, as it is there that they run.
    outline.chain = outline
        .chain
        .map(|_, c| {
            Ok::<_, ()>(Shown {
                created_on: Os::MacOs,
                // Which that computer keeps to itself.
                folder: None,
                ..c.clone()
            })
        })
        .unwrap();
    RemoteCommand {
        gated: false,
        project: p.id,
        project_name: p.name.clone(),
        id: c.id,
        label: c.label.clone(),
        line: String::new(),
        description: c.description.clone(),
        input_types: Vec::new(),
        os: Os::MacOs,
        builtin: None,
        app: None,
        chain: Some(outline),
    }
}

/// Desktop Swift Heron runs `Release`, which asks for two values, and
/// `Nightly`, which asks for none, for this computer.
pub fn offered(s: &mut UiState) {
    let mut there = s.clone();
    with_release(&mut there, &[]);
    let release = offered_as(&there.projects, &there.projects[0].commands[0]);
    let mut nightly = command(Uuid::from_u128(910), "Nightly", "");
    nightly.chain = Some(chain([on(When::Always, step(TEST)), step(BUILD)]));
    let nightly = offered_as(&there.projects, &nightly);
    s.remote_commands.insert(DESKTOP, vec![release, nightly]);
}

/// Desktop Swift Heron proposes `Smoke test`, then a chain that runs it
/// after three of this computer's commands, which it can't run by itself.
pub fn proposed(s: &mut UiState) {
    with_commands(s);
    let smoke = What::New(NewCommand {
        label: "Smoke test".into(),
        line: "./scripts/smoke.sh --env \"$INPUT_ENV\"".into(),
        description: "Loads the front page and signs in.".into(),
        types: vec![env()],
    });
    let here = |id| step(Runs::Command(id));
    let steps = chain([
        on(When::Always, here(TEST)),
        group("Ship", [on(When::Always, here(BUILD)), here(DEPLOY)]),
        again(Until::Passes, 5, 30, step(Runs::Item(0))),
    ]);
    let release = What::NewChain(NewChain {
        label: "Release".into(),
        description: "Tests, builds and deploys the app, then tries it.".into(),
        steps,
    });
    let items = vec![
        waits(smoke, "The chain below looks at the result with it."),
        waits(
            release,
            "One run from Desktop Swift Heron in place of four.",
        ),
    ];
    s.proposals.push(proposal(ONE, items));
}

/// It proposes more tries for the tests of `Release`, which it and
/// `others` may run, and no more rolling back.
pub fn proposed_change(s: &mut UiState, others: &[InstanceId]) {
    let computers: Vec<InstanceId> = [DESKTOP].iter().chain(others).copied().collect();
    with_release(s, &computers);
    let mut steps = release();
    *steps.steps[0].repeat_mut() = None;
    steps.steps.pop();
    let steps = steps.map(|_, c| Ok::<_, ()>(Runs::Command(c.id)));
    let steps = steps.unwrap();
    let change = What::ChangeChain(ChainChange {
        command: RELEASE,
        label: None,
        description: Some("Tests, builds and deploys the app once.".into()),
        steps: Some(steps),
    });
    let why = "A failed deploy is looked into by hand now.";
    s.proposals.push(proposal(ONE, vec![waits(change, why)]));
}

/// It proposes to delete `Release`.
pub fn proposed_deletion(s: &mut UiState) {
    with_release(s, &[DESKTOP]);
    let delete = What::Delete {
        command: RELEASE,
        label: "Release".into(),
    };
    let why = "Releases are made elsewhere now.";
    s.proposals.push(proposal(ONE, vec![waits(delete, why)]));
}
