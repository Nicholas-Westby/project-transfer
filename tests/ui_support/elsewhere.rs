//! Chains with commands of other projects, for the window's tests and
//! screenshots: `Release` in garden-planner, which formats with a command
//! of shared-tools first, and a computer with many projects.

use super::chains::{BUILD, DEPLOY, RELEASE, TEST, add, command, offered_as, with_commands};
use super::proposals::{ONE, proposal, waits};
use super::remote::{DESKTOP, LAPTOP};
use crate::chain_support::{again, chain, group, on, step};
use project_transfer::chain::{Chain, CommandRef, Until, When};
use project_transfer::core::UiState;
use project_transfer::model::{Command, Folder, InstanceId, Project, ProjectId};
use project_transfer::proposals::{ChainChange, NewChain, NewCommand, Runs, What};
use project_transfer::remote_commands::push_files;
use std::path::PathBuf;
use uuid::Uuid;

pub const TOOLS: Uuid = Uuid::from_u128(950);
pub const FORMAT: Uuid = Uuid::from_u128(951);
pub const LINT: Uuid = Uuid::from_u128(952);
pub const ANNOUNCE: Uuid = Uuid::from_u128(953);

pub const FORMAT_LINE: &str = "prettier --write \"$CHAIN_FOLDER\"";

fn project(id: ProjectId, name: &str, commands: Vec<Command>) -> Project {
    let folder = Uuid::from_u128(id.as_u128() + 5000);
    Project {
        id,
        name: name.into(),
        folders: vec![Folder {
            id: folder,
            name: name.into(),
            local_path: Some(PathBuf::from(format!("/Users/jdoe/Dev/{name}"))),
        }],
        primary: folder,
        commands,
        last_transfer: None,
        description: Default::default(),
    }
}

/// The commands of `Release` and shared-tools, a project of commands that
/// others use.
pub fn with_tools(s: &mut UiState) {
    with_commands(s);
    let mut announce = command(ANNOUNCE, "Announce", "./announce.sh \"$CHAIN_FOLDER\"");
    announce.description = "Tells the team what went out.".into();
    let tools = vec![
        command(FORMAT, "Format", FORMAT_LINE),
        command(LINT, "Check links", "lychee \"$CHAIN_FOLDER/**/*.md\""),
        announce,
    ];
    s.projects.push(project(TOOLS, "shared-tools", tools));
}

/// The command `id` of shared-tools, as a step of garden-planner has it.
pub fn of_tools(id: Uuid) -> CommandRef {
    CommandRef {
        project: Some(TOOLS),
        id,
    }
}

/// Formats, tests, builds and deploys, and then tells of it.
pub fn release() -> Chain {
    chain([
        on(When::Always, step(of_tools(FORMAT))),
        again(Until::Passes, 3, 5, step(TEST)),
        group(
            "Ship",
            [
                on(When::Always, step(BUILD)),
                step(DEPLOY),
                step(of_tools(ANNOUNCE)),
            ],
        ),
    ])
}

/// `Release` in garden-planner, which `computers` may run too.
pub fn with_release(s: &mut UiState, computers: &[InstanceId]) {
    with_tools(s);
    let mut c = command(RELEASE, "Release", "");
    c.description = "Formats, tests, builds and deploys the app.".into();
    add(&mut s.projects, c, release(), computers);
}

/// Desktop Swift Heron proposes `Check licences` for shared-tools, and a
/// chain of garden-planner that runs it after `Format`, which that computer
/// can't run by itself, and before a command of the chain's own project.
pub fn proposed(s: &mut UiState) {
    with_tools(s);
    let licences = What::New(NewCommand {
        label: "Check licences".into(),
        line: "reuse --root \"$CHAIN_FOLDER\" lint".into(),
        description: "Lists the files that name no licence.".into(),
        types: Vec::new(),
    });
    let mut licences = waits(licences, "Every repository here can use it.");
    licences.project = TOOLS;
    let release = What::NewChain(NewChain {
        label: "Release".into(),
        description: "Formats, checks and builds the app.".into(),
        steps: chain([
            on(When::Always, step(Runs::Elsewhere(of_tools(FORMAT)))),
            step(Runs::Item(0)),
            step(Runs::Command(BUILD)),
        ]),
    });
    let release = waits(
        release,
        "One run, with the scripts that all projects share.",
    );
    s.proposals.push(proposal(ONE, vec![licences, release]));
}

/// It proposes that `Release`, of commands of garden-planner alone so far,
/// ends with one of shared-tools. Laptop Quiet Finch runs the chain too,
/// and may push files there.
pub fn proposed_change(s: &mut UiState) {
    with_tools(s);
    let tools = s.projects.iter_mut().find(|p| p.id == TOOLS).unwrap();
    tools.commands.push(push_files(&[LAPTOP], 0));
    let own = chain([on(When::Always, step(TEST)), step(BUILD)]);
    let release = command(RELEASE, "Release", "");
    add(&mut s.projects, release, own.clone(), &[DESKTOP, LAPTOP]);
    let mut steps = own.map(|_, c| Ok::<_, ()>(Runs::Command(c.id))).unwrap();
    let announce = step(Runs::Elsewhere(of_tools(ANNOUNCE)));
    steps.steps.push(announce);
    let change = What::ChangeChain(ChainChange {
        command: RELEASE,
        label: None,
        description: None,
        steps: Some(steps),
    });
    let change = waits(change, "The team hears of each release.");
    s.proposals.push(proposal(ONE, vec![change]));
}

/// Desktop Swift Heron runs `Release` for this computer.
pub fn offered(s: &mut UiState) {
    let mut there = s.clone();
    with_release(&mut there, &[]);
    let release = offered_as(&there.projects, &there.projects[0].commands[0]);
    s.remote_commands.insert(DESKTOP, vec![release]);
}

/// A computer with 30 more projects, most with commands of the same names,
/// and 40 commands in garden-planner.
pub fn with_many(s: &mut UiState) {
    with_release(s, &[]);
    let areas = ["api", "web", "docs", "worker", "admin"];
    let verbs = [
        "Build", "Test", "Lint", "Start", "Clean", "Publish", "Watch",
    ];
    let mut own = Vec::new();
    for (n, (area, verb)) in areas
        .iter()
        .flat_map(|a| verbs.map(|v| (a, v)))
        .enumerate()
        .take(33)
    {
        let id = Uuid::from_u128(1000 + n as u128);
        let line = format!("make {}-{area}", verb.to_lowercase());
        own.push(command(id, &format!("{verb} {area}"), &line));
    }
    s.projects[0].commands.extend(own);
    let names = [
        "atlas",
        "beehive",
        "birdsong",
        "bookshelf",
        "cellar-log",
        "cloud-atlas",
        "compost",
        "field-notes",
        "greenhouse",
        "harvest",
        "herbarium",
        "irrigation",
        "kitchen-timer",
        "ladybird",
        "lighthouse",
        "meadow",
        "moon-phases",
        "nursery",
        "orchard",
        "photo-diary",
        "potting-shed",
        "rain-gauge",
        "recipe-box",
        "seed-swap",
        "soil-sensor",
        "sundial",
        "trail-map",
        "weather-station",
        "wormery",
        "zine",
    ];
    for (n, name) in names.iter().enumerate() {
        let id = Uuid::from_u128(2000 + 100 * n as u128);
        let commands = verbs.iter().take(2 + n % 6).enumerate().map(|(i, verb)| {
            let id = Uuid::from_u128(id.as_u128() + 1 + i as u128);
            command(id, verb, &format!("make {}", verb.to_lowercase()))
        });
        let commands = commands.collect();
        s.projects.push(project(id, name, commands));
    }
}

/// `Release`, whose first step is of a project that is gone and whose last
/// one's command is gone from shared-tools.
pub fn with_gone(s: &mut UiState) {
    with_release(s, &[]);
    let chain = s.projects[0].commands[0].chain.as_mut().unwrap();
    chain.steps[0] = on(
        When::Always,
        step(CommandRef {
            project: Some(Uuid::from_u128(999)),
            id: FORMAT,
        }),
    );
    let tools = s.projects.iter_mut().find(|p| p.id == TOOLS).unwrap();
    tools.commands.retain(|c| c.id != ANNOUNCE);
}

/// `Release`, whose first and last steps have names as long as they get.
pub fn with_long_names(s: &mut UiState) {
    with_release(s, &[]);
    let tools = s.projects.iter_mut().find(|p| p.id == TOOLS).unwrap();
    tools.name = "shared-tools-and-scripts-for-every-repository-of-the-allotment".into();
    let format = tools.commands.iter_mut().find(|c| c.id == FORMAT).unwrap();
    format.label =
        "Format every source file, page and drawing that changed since the last release".into();
}
