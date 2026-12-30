//! A project with groups of commands inside groups, and groups of projects
//! that are.

use super::compact::every_kind;
use super::remote::{DEPS, DESKTOP, HOOKS, PULLS, TOKEN};
use project_transfer::core::UiState;
use project_transfer::model::groups::{Group, Row};
use project_transfer::model::project_groups::GroupEdit;
use uuid::Uuid;

/// `Build` with a command that runs, `Release` in it and `Checks` in that,
/// and `Daily` beside `Build`. The other commands are in no group.
pub fn nested(s: &mut UiState) {
    every_kind(s);
    let order = s.me.command_order.entry(s.projects[0].id).or_default();
    let mut color = 0..;
    let mut group = |name: &str, depth, row| Group {
        name: name.into(),
        color: color.next().unwrap_or_default(),
        depth,
        rows: vec![row],
        ..Group::default()
    };
    order.groups = vec![
        group("Build", 0, Row::Here(HOOKS)),
        group("Release", 1, Row::Here(DEPS)),
        group("Checks", 2, Row::Here(PULLS)),
        group("Daily", 0, Row::There(DESKTOP, TOKEN)),
    ];
}

/// The groups `Work { Clients { Old }, Tools }` and `Home`, by the ids 91
/// to 95 in that order.
pub fn group(n: u128) -> Uuid {
    Uuid::from_u128(90 + n)
}

/// As deep as they go, with a name as long as they get in the middle.
const DEEP: [&str; 5] = [
    "Work",
    "Europe, Middle East and Africa regional offices and partners",
    "Berlin",
    "Windows installers and signed packages for a release channel",
    "Nightly",
];

/// The groups `DEEP`, each in the one before it, for the projects and for
/// the commands of the first.
pub fn deep(s: &mut UiState) {
    every_kind(s);
    let rows = [HOOKS, DEPS, PULLS].map(Row::Here).into_iter();
    let mut rows = rows.chain([Row::There(DESKTOP, TOKEN)]);
    let order = s.me.command_order.entry(s.projects[0].id).or_default();
    order.groups.clear();
    for (depth, name) in DEEP.into_iter().enumerate() {
        order.groups.push(Group {
            name: name.into(),
            color: depth,
            depth,
            rows: rows.next().into_iter().collect(),
            ..Group::default()
        });
        let made = GroupEdit::Create {
            id: group(depth as u128),
            name: name.into(),
            into: depth.checked_sub(1).map(|up| group(up as u128)),
            projects: Vec::new(),
        };
        s.me.project_groups.apply(made).unwrap();
    }
    let into = |p: usize, n| GroupEdit::Move(vec![s.projects[p].id], Some(group(n)));
    for edit in [into(0, 4), into(1, 2), GroupEdit::Show(Some(group(0)))] {
        s.me.project_groups.apply(edit).unwrap();
    }
}

/// Seven projects in groups inside groups, of which `Work` shows: right in
/// it are the seed's two, and one is in each of the others.
pub fn project_groups(s: &mut UiState) {
    for (n, name) in [
        "bakery-site",
        "florist-shop",
        "old-florist",
        "deploy-kit",
        "recipes",
    ]
    .into_iter()
    .enumerate()
    {
        let mut p = s.projects[1].clone();
        let n = n as u128;
        p.id = Uuid::from_u128(50 + n);
        p.name = name.into();
        p.folders[0].id = Uuid::from_u128(60 + n);
        p.folders[0].name = name.into();
        p.folders[0].local_path = Some(format!("/Users/jdoe/Dev/{name}").into());
        p.primary = p.folders[0].id;
        s.projects.push(p);
    }
    let of = |at: &[usize]| at.iter().map(|i| s.projects[*i].id).collect::<Vec<_>>();
    let all = [
        (1, "Work", None, of(&[0, 1])),
        (2, "Clients", Some(1), of(&[2, 3])),
        (3, "Old", Some(2), of(&[4])),
        (4, "Tools", Some(1), of(&[5])),
        (5, "Home", None, of(&[6])),
    ];
    for (n, name, into, projects) in all {
        let made = GroupEdit::Create {
            id: group(n),
            name: name.into(),
            into: into.map(group),
            projects,
        };
        s.me.project_groups.apply(made).unwrap();
    }
    let show = GroupEdit::Show(Some(group(1)));
    s.me.project_groups.apply(show).unwrap();
}
