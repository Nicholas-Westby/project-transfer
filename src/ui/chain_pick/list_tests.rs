use super::*;
use crate::chain::testing::{chain, command as made, project as garden, saved, step, tools};
use crate::chain::{BuiltIn, Task, With};
use crate::ui::chain_pick::built_in::why_not;

fn elsewhere(n: u128, name: &str, labels: &[&str]) -> Project {
    let commands = labels.iter().zip(n * 10..);
    let mut p = tools(commands.map(|(label, id)| made(id, label, "x")).collect());
    (p.id, p.name) = (uuid::Uuid::from_u128(n), name.into());
    p
}

/// `garden` with `Build` and `Test`, two others with commands, one
/// without any and one that has only a chain.
fn projects() -> Vec<Project> {
    let mut chained = elsewhere(605, "chained", &[]);
    let both = chain([step(uuid::Uuid::from_u128(1))]);
    chained.commands = vec![saved(6050, "Both", both)];
    vec![
        garden(vec![made(1, "Build", "make"), made(2, "Test", "make test")]),
        elsewhere(601, "website", &["Build", "Format pages"]),
        elsewhere(602, "Tools", &["Format", "Lint"]),
        elsewhere(603, "empty", &[]),
        chained,
    ]
}

fn from(all: &[Project]) -> Choices<'_> {
    Choices {
        all,
        p: &all[0],
        computers: &[],
    }
}

fn at<'a>(all: &'a [Project], page: Page, text: &str) -> List<'a> {
    List::new(from(all), page, text, None)
}

fn takes(which: CommandRef) -> Goes {
    Goes::Take(Pick::Command(which))
}

fn said(list: &List) -> Vec<String> {
    list.each().map(Row::said).collect()
}

#[test]
fn this_projects_commands_come_first_and_the_others_are_one_step_on() {
    let all = projects();
    let list = at(&all, Page::Own, "");
    let rows = ["Build", "Test", "From another project", "Built-in commands"];
    assert_eq!(said(&list), rows);
    assert_eq!((list.first(), list.headed), (0, false));
    let on: Vec<_> = list.end.iter().map(|r| r.goes).collect();
    assert_eq!(on, [Page::Others, Page::BuiltIn].map(Goes::To));

    let list = at(&all, Page::Others, "");
    assert_eq!(
        said(&list),
        [
            "From another project, back to this project's commands",
            "Tools",
            "website"
        ]
    );
    assert_eq!(list.rows[0].detail, "2 commands  ›");
    assert_eq!((list.first(), list.led(Page::Own)), (1, None));
    let id = all[2].id;
    assert_eq!(list.led(Page::Of(id)), Some(1), "where it goes back to");

    let list = at(&all, Page::Of(id), "");
    let of_tools = [
        "Tools, back to the projects",
        "Format · Tools",
        "Lint · Tools",
    ];
    assert_eq!(said(&list), of_tools);
    let format = CommandRef::new(id, all[2].commands[0].id, all[0].id);
    assert_eq!(list.rows[0].goes, takes(format));
}

#[test]
fn with_one_other_project_its_commands_are_the_next_page() {
    let mut all = projects();
    all.remove(1);
    let one = all[1].id;
    let list = at(&all, Page::Own, "");
    assert_eq!(list.end[0].goes, Goes::To(Page::Of(one)));
    let list = at(&all, Page::Of(one), "");
    assert_eq!(list.back.unwrap().goes, Goes::To(Page::Own));
}

/// Nothing leads back to an empty page.
#[test]
fn a_project_without_commands_starts_at_the_others() {
    let mut all = projects();
    all[0].commands.clear();
    let list = at(&all, Page::Own, "");
    assert_eq!(said(&list), ["Tools", "website", "Built-in commands"]);
    all.remove(1);
    let list = at(&all, Page::Own, "");
    let rows = ["Format · Tools", "Lint · Tools", "Built-in commands"];
    assert_eq!(said(&list), rows);
    assert!(list.headed, "its name stands over them");
}

fn laptop() -> With {
    With {
        id: uuid::Uuid::from_u128(77),
        name: "Laptop".into(),
    }
}

#[test]
fn what_the_app_does_itself_is_one_step_on_too() {
    let (all, computers) = (projects(), [laptop()]);
    let from = Choices {
        computers: &computers,
        ..from(&all)
    };
    let list = List::new(from, Page::BuiltIn, "", None);
    let alone = ["Environment", "Backup"];
    let with = [
        "Push files to Laptop",
        "Pull files from Laptop",
        "Compare project with Laptop",
        "Transfer status with Laptop",
    ];
    let back = "Built-in commands, back to this project's commands";
    assert_eq!(said(&list), [&[back][..], &alone, &with].concat());
    let heads: Vec<_> = list.rows.iter().map(|r| r.head.unwrap().1).collect();
    assert_eq!(heads[..2], ["This computer"; 2]);
    assert_eq!(heads[2..], ["Laptop"; 4]);
    let push = Pick::BuiltIn(Task::PushFiles, Some(computers[0].id));
    assert_eq!(list.rows[2].goes, Goes::Take(push));
    let picked = from.picked(push);
    assert_eq!(
        picked,
        BuiltIn::with(Task::PushFiles, computers[0].id, "Laptop").into()
    );

    // Typing finds them after what this project has, by other words too.
    let found = |text: &str| said(&List::new(from, Page::Own, text, None));
    assert_eq!(found("laptop push"), with[..1]);
    assert_eq!(found("rust"), alone[..1]);
    assert_eq!(found("deploy"), with[..1]);
    assert_eq!(found("transfer"), [with[3], with[0], with[1]]);
    let list = List::new(from, Page::Own, "backup", None);
    assert_eq!(
        (said(&list), list.headed),
        (vec!["Backup".to_string()], true)
    );
    assert_eq!(list.rows[0].head.unwrap().1, "Built-in commands");
    assert!(found("restore").is_empty());
    assert!(why_not("rest").is_some_and(|why| why.contains("closes the app")));
    assert_eq!(why_not("re"), None);

    // What the step does now is in sight and marked, wherever it is from.
    let list = List::new(from, Page::Own, "", Some(push));
    let end: Vec<_> = list.end.iter().map(|r| (r.said(), &*r.detail)).collect();
    assert_eq!(end[0], ("Push files to Laptop".to_string(), "Current"));
}

/// The first chain can come before the first command.
#[test]
fn without_any_command_the_built_in_ones_show_at_once() {
    let mut all = projects();
    all.truncate(1);
    all[0].commands.clear();
    let list = at(&all, Page::Own, "");
    assert_eq!(said(&list), ["Environment", "Backup"]);
    assert!(list.back.is_none() && list.headed);
}

#[test]
fn what_is_typed_finds_here_first_and_then_by_project() {
    let all = projects();
    let found = |page, text: &str| said(&at(&all, page, text));
    assert_eq!(found(Page::Own, "build"), ["Build", "Build · website"]);
    assert_eq!(
        found(Page::Own, " FORM "),
        ["Format · Tools", "Format pages · website"]
    );
    // By the project's name too, with any words of the command's. What only
    // other words lead to comes last.
    assert_eq!(
        found(Page::Own, "tools"),
        ["Format · Tools", "Lint · Tools", "Environment"]
    );
    assert_eq!(found(Page::Own, "web form"), ["Format pages · website"]);
    // As it is typed, and as a folder's name comes from a Mac.
    let accents = "e\u{301}te\u{301}";
    let all = [&projects()[..], &[elsewhere(620, accents, &["Water"])]].concat();
    let list = at(&all, Page::Own, "\u{c9}t\u{e9}");
    assert_eq!(said(&list), [format!("Water · {accents}")]);
    assert!(found(Page::Own, "nowhere").is_empty());
    // From the others' page nothing of this project, and from the page of
    // one nothing of another.
    let back = "From another project, back to this project's commands";
    assert_eq!(found(Page::Others, "build"), [back, "Build · website"]);
    let of = Page::Of(all[2].id);
    assert_eq!(found(of, "build"), ["Tools, back to the projects"]);
    assert_eq!(at(&all, of, "build").first(), 0);
}

#[test]
fn a_name_that_fits_comes_before_a_description_that_does() {
    let mut all = projects();
    all[0].commands[0].description = "Runs before each test".into();
    all[2].commands[1].description = "Looks over the pages".into();
    let list = at(&all, Page::Own, "test");
    assert_eq!(said(&list), ["Test", "Build"]);
    let list = at(&all, Page::Own, "pages");
    assert_eq!(said(&list), ["Format pages · website", "Lint · Tools"]);
}

#[test]
fn a_long_list_of_what_was_found_elsewhere_says_how_many_more_there_are() {
    let mut all = projects();
    let labels: Vec<String> = (0..50).map(|n| format!("Check {n}")).collect();
    let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
    all.push(elsewhere(610, "many", &labels));
    all[0].commands = (0..40)
        .map(|n| made(n, &format!("Check {n}"), "x"))
        .collect();
    let list = at(&all, Page::Own, "check");
    assert_eq!((list.rows.len(), list.more), (40 + SHOWN, 50 - SHOWN));
    // On its own page a project shows all it has.
    let list = at(&all, Page::Of(all[5].id), "check");
    assert_eq!((list.rows.len(), list.more), (50, 0));
}

/// Choosing at once changes nothing, wherever the step's command is from.
#[test]
fn the_command_a_step_has_is_marked_and_in_sight() {
    let all = projects();
    let now = |which| List::new(from(&all), Page::Own, "", Some(Pick::Command(which)));
    let own = CommandRef::from(all[0].commands[1].id);
    let list = now(own);
    let row = &list.rows[list.place(takes(own)).unwrap()];
    assert_eq!((&*row.title, row.detail.as_str()), ("Test", "Current"));
    let format = CommandRef::new(all[2].id, all[2].commands[0].id, all[0].id);
    let list = now(format);
    let end: Vec<_> = list.end.iter().map(|r| (r.said(), &*r.detail)).collect();
    let want = [
        ("Format · Tools", "Current"),
        ("From another project", "›"),
        ("Built-in commands", "›"),
    ];
    assert_eq!(end, want.map(|(said, detail)| (said.to_string(), detail)));
    assert_eq!(list.place(takes(format)), Some(2));
    assert_eq!(list.end[0].shown(), "Format · Tools", "under no heading");
    // One that is gone has no row.
    let gone = CommandRef::new(all[2].id, uuid::Uuid::from_u128(1), all[0].id);
    assert_eq!(now(gone).end.len(), 2);
}

/// What serves one chain of a project serves its next one too.
#[test]
fn projects_whose_commands_are_in_use_here_come_first() {
    let mut all = projects();
    let pages = CommandRef::new(all[1].id, all[1].commands[1].id, all[0].id);
    all[0]
        .commands
        .push(saved(9, "Release", chain([step(pages)])));
    all[2].folders[0].local_path = None;
    let list = at(&all, Page::Others, "");
    let rows: Vec<_> = list.rows.iter().map(|r| (&*r.title, &*r.detail)).collect();
    let want = [
        ("website", "Used here  ·  2 commands  ›"),
        ("Tools", "No folder here yet  ›"),
    ];
    assert_eq!(rows, want);
}
