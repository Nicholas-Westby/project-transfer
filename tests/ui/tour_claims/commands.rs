//! The proofs of what is said of a project's list of commands.

use super::cores::makes;
use super::desk::Desk;
use crate::core_support::start;
use crate::ui_support::a11y::focused_name;
use egui::Key;
use project_transfer::command_text::CommandText;
use project_transfer::core::Action;
use project_transfer::model::groups::{CommandOrder, Group, Row};
use project_transfer::model::{CommandId, ProjectId};
use project_transfer::ui::Sheet;

/// A computer with the project Garden, which has the commands `all`.
pub fn garden(all: &[(&str, &str)]) -> (Desk, ProjectId, Vec<CommandId>) {
    let mut d = Desk::alone();
    let garden = d.project("Garden", &[]);
    let text = |(label, line): &(&str, &str)| CommandText::new(*label, *line);
    let ids = all.iter().map(|c| d.command(garden, text(c))).collect();
    d.show(garden);
    (d, garden, ids)
}

pub fn add_command_saves() {
    let (mut d, ..) = garden(&[]);
    d.press("Add command");
    d.enter("Label", "Water the beds");
    d.enter("Command", "mkdir wet");
    d.press("Add command");
    assert!(d.on(|n| n == "Run Water the beds").is_some(), "{}", d.all());
    // Saved: it is there after a new start as well.
    let dir = d.quit();
    let mut d = Desk::over(start(dir.path()), dir);
    let garden = d.state().projects[0].id;
    d.show(garden);
    assert!(d.on(|n| n == "Run Water the beds").is_some(), "{}", d.all());
    assert_eq!(d.state().projects[0].commands[0].line, "mkdir wet");
}

pub fn runs_in_primary_folder() {
    let (mut d, garden, ids) = garden(&[("Water", "mkdir wet")]);
    let plans = d.pick("work/Plans");
    d.press("Add folder");
    let [first, second] = [d.path().join("src/Garden/wet"), plans.join("wet")];
    d.run("Water");
    d.ended(ids[0]);
    assert!(first.is_dir() && !second.exists());
    std::fs::remove_dir(&first).unwrap();
    let plans = d.state().project(garden).unwrap().folders[1].name.clone();
    d.press(&format!("More for {plans}"));
    d.press("Make primary");
    d.run("Water");
    d.until("the second run", |_| second.is_dir());
    d.ended(ids[0]);
    assert!(!first.exists());
}

pub fn name_runs_here() {
    let (mut d, _, ids) = garden(&[("Water", "mkdir wet"), ("Weed", "mkdir weeds")]);
    let wet = d.path().join("src/Garden/wet");
    d.run("Water");
    d.ended(ids[0]);
    assert!(wet.is_dir());
    // One that ran here before starts with that one choice.
    std::fs::remove_dir(&wet).unwrap();
    d.press("Run Water");
    assert!(matches!(d.h.state().view.sheet, Sheet::None));
    d.until("the second run", |_| wet.is_dir());
    d.ended(ids[0]);
    assert!(!d.path().join("src/Garden/weeds").exists());
}

/// What `Organize` made of the list, as the window shows it: the names of
/// groups and commands from the top.
fn order(d: &Desk, names: &[&str]) -> Vec<String> {
    let mut at: Vec<(f32, String)> = names
        .iter()
        .map(|n| (d.place(n).top(), n.to_string()))
        .collect();
    at.sort_by(|a, b| a.0.total_cmp(&b.0));
    at.into_iter().map(|(_, n)| n).collect()
}

pub fn organize_makes_groups() {
    let all = [
        ("Water", "mkdir a"),
        ("Weed", "mkdir b"),
        ("Dig", "mkdir c"),
    ];
    let (mut d, garden, ids) = garden(&all);
    d.press("Organize");
    d.enter("New group name", "Daily");
    d.press("Add group");
    for label in ["Water", "Dig"] {
        d.press(&format!("Move to… for {label}"));
        d.press("Daily");
    }
    d.press("Save order");
    let shown = order(&d, &["Run Weed", "Run Water", "Run Dig", "1 · Daily"]);
    assert_eq!(shown, ["1 · Daily", "Run Water", "Run Dig", "Run Weed"]);
    let s = d.state();
    let kept = &s.me.command_order[&garden].groups[0];
    assert_eq!(kept.rows, [Row::Here(ids[0]), Row::Here(ids[2])]);
}

pub fn groups_move_to_the_top() {
    let (mut d, ..) = garden(&[("Water", "mkdir a"), ("Dig", "mkdir b")]);
    d.press("Organize");
    for (group, label) in [("Rarely", "Dig"), ("Daily", "Water")] {
        d.enter("New group name", group);
        d.press("Add group");
        d.press(&format!("Move to… for {label}"));
        d.press(group);
    }
    d.press("Save order");
    let shown = order(&d, &["1 · Rarely", "2 · Daily", "Run Water", "Run Dig"]);
    assert_eq!(shown, ["1 · Rarely", "Run Dig", "2 · Daily", "Run Water"]);
    d.press("Organize");
    d.press("Move group 2 up");
    d.press("Save order");
    let shown = order(&d, &["2 · Rarely", "1 · Daily", "Run Water", "Run Dig"]);
    assert_eq!(shown, ["1 · Daily", "Run Water", "2 · Rarely", "Run Dig"]);
}

pub fn search_narrows() {
    let mut d = Desk::alone();
    let garden = d.project("Garden", &[]);
    d.command(garden, makes("Water", "a").described("For the pots"));
    let dig = d.command(garden, makes("Dig", "b"));
    d.command(garden, makes("Weed", "c"));
    let mut order = CommandOrder::default();
    order.groups.push(Group {
        name: "Rarely".into(),
        rows: vec![Row::Here(dig)],
        ..Default::default()
    });
    d.act(Action::OrderCommands(garden, order));
    d.show(garden);
    let listed = |d: &Desk| {
        let all = ["Water", "Dig", "Weed"].into_iter();
        let shows = |l: &&str| d.control(|n| n == format!("Run {l}")).is_some();
        all.filter(shows).collect::<Vec<_>>()
    };
    assert_eq!(listed(&d).len(), 3);
    // By its name, by what it is for and by its group.
    for (typed, left) in [("wat", "Water"), ("pots", "Water"), ("rarely", "Dig")] {
        d.enter("Search commands", typed);
        assert_eq!(listed(&d), [left], "{typed}");
    }
}

pub fn enter_goes_to_the_first() {
    let all = [
        ("Water", "mkdir a"),
        ("Weed", "mkdir b"),
        ("Wait", "mkdir c"),
    ];
    let (mut d, ..) = garden(&all);
    d.enter("Search commands", "wa");
    let first = order(&d, &["Run Water", "Run Wait"]).remove(0);
    d.key(Key::Enter);
    assert_eq!(focused_name(&d.h), first);
    d.core.settle();
    assert!(d.state().command_runs.is_empty());
    assert!(matches!(d.h.state().view.sheet, Sheet::None));
}

/// What a command has besides its name.
const REST: [&str; 4] = ["mkdir wet", "Run Water", "Edit Water", "Delete Water"];

pub fn compact_shows_names() {
    let (mut d, ..) = garden(&[("Water", "mkdir wet"), ("Weed", "mkdir weeds")]);
    for part in REST {
        assert!(d.has(part), "{part} is not in\n{}", d.all());
    }
    d.press("Compact");
    for part in REST {
        assert!(!d.has(part), "{part} is in\n{}", d.all());
    }
    assert!(d.has("Water") && d.has("Weed"), "{}", d.all());
}

pub fn compact_name_opens() {
    let (mut d, ..) = garden(&[("Water", "mkdir wet"), ("Weed", "mkdir weeds")]);
    d.press("Compact");
    d.press("Water");
    let [name, next] = ["Water", "Weed"].map(|n| d.place(n));
    for part in REST {
        let at = d.place(part);
        assert!(at.top() > name.center().y && at.bottom() < next.center().y);
    }
    // Choosing the name has run nothing.
    d.core.settle();
    assert!(d.state().command_runs.is_empty());
}
