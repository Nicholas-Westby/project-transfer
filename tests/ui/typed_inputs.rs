//! Typed inputs through the window: the editor gives each input a type,
//! and a run sheet holds each value to it before anything runs.

use crate::ui_support::typed::{
    click_last_button, open_run, rub_out, ticket, type_into, typed, with_release,
};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::command_text::CommandText;
use project_transfer::commands::command_hash;
use project_transfer::core::Action;
use project_transfer::input_types::{InputType, TypedInput};
use project_transfer::ui::{App, Backend, Sheet};

const RELEASE: &str = "./release.sh \"$INPUT_COUNT\" \"$INPUT_NOTES\"";

/// The editor of the seed's last command, which is Release.
fn open_edit(h: &mut Harness<'static, App>) {
    let edits = crate::ui_support::buttons(h, "Edit");
    edits.last().unwrap().click();
    h.run();
}

#[test]
fn the_editor_gives_an_input_a_type_and_says_what_fits_it() {
    let fake = FakeBackend::seeded();
    fake.update(|s| s.me.input_types = vec![ticket()]);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Add command").click();
    h.run();
    type_into(&mut h, "Label", "Release");
    type_into(&mut h, "Command", RELEASE);
    // Every input starts as any text, which says nothing more.
    h.get_by_label("Type of Count: Any text").click();
    h.run();
    h.get_by_label("Whole number").click();
    h.run();
    h.get_by_label("Type of Count: Whole number");
    h.get_by_label_contains("Fits: 42, -7, 0.");
    // The types made in Settings are offered with the app's own.
    h.get_by_label("Type of Notes: Any text").click();
    h.run();
    h.get_by_label("Ticket number").click();
    h.run();
    h.get_by_label_contains("Fits: AB-1234. Doesn't fit: ab-1234.");
    click_last_button(&mut h, "Add command");
    let p = fake.snapshot().projects[0].id;
    let text = CommandText::new("Release", RELEASE).typed(vec![
        typed("INPUT_COUNT", "integer"),
        TypedInput {
            var: "INPUT_NOTES".into(),
            kind: InputType::Custom(ticket()),
        },
    ]);
    assert_eq!(fake.actions(), vec![Action::AddCommand(p, text)]);
}

#[test]
fn choosing_any_text_again_takes_the_type_away() {
    let (fake, c) = with_release(RELEASE, vec![typed("INPUT_COUNT", "integer")]);
    let mut h = ui_harness(fake.clone());
    open_edit(&mut h);
    h.get_by_label("Type of Count: Whole number").click();
    h.run();
    h.get_by_label("Any text").click();
    h.run();
    h.get_by_label("Type of Count: Any text");
    click_last_button(&mut h, "Save command");
    let p = fake.snapshot().projects[0].id;
    let text = CommandText::new("Release", RELEASE);
    assert_eq!(fake.actions(), vec![Action::EditCommand(p, c.id, text)]);
}

/// In sh `$INPUT_NAME` and `$INPUT_name` are two inputs.
#[test]
fn two_inputs_that_read_the_same_are_told_apart() {
    let line = "./release.sh \"$INPUT_NAME\" \"$INPUT_name\"";
    let (fake, _) = with_release(line, vec![]);
    let mut h = ui_harness(fake);
    open_edit(&mut h);
    for var in ["INPUT_NAME", "INPUT_name"] {
        h.get_by_label(&format!("Type of Name ({var}): Any text"));
        h.get_by_label(&format!("Required, Name ({var})"));
    }
    click_last_button(&mut h, "Cancel");
    open_run(&mut h);
    for var in ["INPUT_NAME", "INPUT_name"] {
        h.get_by_role_and_label(Role::TextInput, &format!("Name ({var})"));
    }
}

#[test]
fn the_editor_says_what_stops_every_run() {
    let vars: Vec<String> = (0..65).map(|n| format!("INPUT_N{n}")).collect();
    let line = format!("count ${}", vars.join(" $"));
    let types = vars.iter().map(|v| typed(v, "integer")).collect();
    let (fake, _) = with_release(&line, types);
    let mut h = ui_harness(fake);
    open_edit(&mut h);
    h.get_by_label_contains("More than 64 of this command's inputs have a type");

    // PowerShell reads names in any case, sh does not.
    let line = "count $INPUT_NUMBER $INPUT_number";
    let (fake, _) = with_release(line, vec![typed("INPUT_NUMBER", "integer")]);
    let mut h = ui_harness(fake);
    open_edit(&mut h);
    let said = h.query_by_label_contains("are one input to PowerShell");
    assert_eq!(said.is_some(), cfg!(windows));
}

#[test]
fn a_type_the_command_brought_along_stays_on_offer() {
    // Made on another computer, so Settings here doesn't list it.
    let own = vec![TypedInput {
        var: "INPUT_COUNT".into(),
        kind: InputType::Custom(ticket()),
    }];
    let (fake, _) = with_release(RELEASE, own);
    let mut h = ui_harness(fake);
    open_edit(&mut h);
    h.get_by_label("Type of Count: Ticket number").click();
    h.run();
    h.get_by_label("Ticket number (this command's copy)");
}

#[test]
fn a_value_that_does_not_fit_keeps_the_sheet_open_and_says_why() {
    let (fake, c) = with_release(RELEASE, vec![typed("INPUT_COUNT", "integer")]);
    let mut h = ui_harness(fake.clone());
    open_run(&mut h);
    // What the box takes is under it before anything is typed.
    h.get_by_label("A whole number, such as 42.");
    type_into(&mut h, "Count", "4.5");
    click_last_button(&mut h, "Run Release");
    assert!(fake.actions().is_empty(), "nothing runs with a misfit");
    assert!(matches!(h.state().view.sheet, Sheet::RunCommand(_)));
    h.get_by_label("Must be a whole number, such as 42.");

    h.get_by_role_and_label(Role::TextInput, "Count").focus();
    h.run();
    rub_out(&mut h, 2);
    click_last_button(&mut h, "Run Release");
    let p = fake.snapshot().projects[0].id;
    assert_eq!(
        fake.actions(),
        vec![Action::RunCommand(
            p,
            c.id,
            Some(command_hash(&c)),
            vec![
                ("INPUT_COUNT".into(), "4".into()),
                ("INPUT_NOTES".into(), String::new())
            ],
            vec![],
        )]
    );
    assert_eq!(h.state().view.sheet, Sheet::None);
}

#[test]
fn a_typed_value_left_empty_is_asked_for() {
    let (fake, _) = with_release(RELEASE, vec![typed("INPUT_COUNT", "integer")]);
    let mut h = ui_harness(fake.clone());
    open_run(&mut h);
    click_last_button(&mut h, "Run Release");
    assert!(fake.actions().is_empty());
    h.get_by_label("Enter a whole number, such as 42.");
}

#[test]
fn a_misfit_is_said_once_its_box_is_left_not_while_it_is_typed() {
    let types = vec![typed("INPUT_COUNT", "date")];
    let (fake, _) = with_release(RELEASE, types);
    let mut h = ui_harness(fake);
    open_run(&mut h);
    type_into(&mut h, "Count", "2026-03");
    assert!(
        h.query_by_label_contains("Must be a date").is_none(),
        "half a date is not a mistake yet"
    );
    type_into(&mut h, "Notes", "x");
    h.get_by_label("Must be a date written as YYYY-MM-DD, such as 2026-03-09.");
}

#[test]
fn spaces_around_a_value_of_one_line_are_not_held_against_it() {
    let (fake, c) = with_release(RELEASE, vec![typed("INPUT_COUNT", "integer")]);
    let mut h = ui_harness(fake.clone());
    open_run(&mut h);
    type_into(&mut h, "Count", " 42 ");
    type_into(&mut h, "Notes", "  kept as typed  ");
    click_last_button(&mut h, "Run Release");
    let sent = fake.actions();
    assert!(
        matches!(&sent[..], [Action::RunCommand(_, id, _, values, _)]
            if *id == c.id && values[0].1 == "42" && values[1].1 == "  kept as typed"),
        "{sent:?}"
    );
}

#[test]
fn true_or_false_is_chosen_not_typed() {
    let line = "./deploy.sh \"$INPUT_DRY_RUN\"";
    let (fake, c) = with_release(line, vec![typed("INPUT_DRY_RUN", "boolean")]);
    let mut h = ui_harness(fake.clone());
    open_run(&mut h);
    assert!(
        h.query_by_role_and_label(Role::TextInput, "Dry run")
            .is_none()
    );
    click_last_button(&mut h, "Run Release");
    assert!(fake.actions().is_empty(), "neither is chosen for its user");
    h.get_by_label("Choose true or false.");
    h.get_by_role_and_label(Role::RadioButton, "Dry run: false")
        .click();
    h.run();
    click_last_button(&mut h, "Run Release");
    let p = fake.snapshot().projects[0].id;
    let values = vec![("INPUT_DRY_RUN".to_string(), "false".to_string())];
    assert_eq!(
        fake.actions(),
        vec![Action::RunCommand(
            p,
            c.id,
            Some(command_hash(&c)),
            values,
            vec![]
        )]
    );
}
