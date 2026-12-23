//! Inputs that must have an answer: ticked in a command's editor, said in
//! the run sheets, which run nothing until each of them has one, and shown
//! to whoever decides about a proposed command.

use crate::ui_support::a11y::{name, nodes};
use crate::ui_support::typed::{
    click_last_button, open_run, rub_out, ticket, type_into, typed, with_release,
};
use crate::ui_support::{FakeBackend, NoPicker, SMALLEST, build, buttons, ui_harness};
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::command_text::CommandText;
use project_transfer::core::Action;
use project_transfer::input_types::{CustomType, InputType, TypedInput};
use project_transfer::proposals::What;
use project_transfer::ui::{App, Backend, Sheet};

const LINE: &str = "./publish.sh \"$INPUT_COUNT\" \"$INPUT_NOTES\"";

fn required(var: &str, id: &str) -> TypedInput {
    let t = typed(var, id);
    TypedInput {
        kind: t.kind.required(),
        ..t
    }
}

fn edit(h: &mut Harness<'static, App>) {
    buttons(h, "Edit").last().unwrap().click();
    h.run();
}

/// How the tick of `input` in the editor stands: whether it is ticked,
/// and whether its user can change it.
fn tick(h: &Harness<'static, App>, input: &str) -> (bool, bool) {
    let name = format!("Required, {input}");
    let tick = h.get_by_role_and_label(Role::CheckBox, &name);
    let a = tick.accesskit_node();
    (a.toggled() == Some(Toggled::True), !a.is_disabled())
}

fn click_tick(h: &mut Harness<'static, App>, input: &str) {
    h.get_by_role_and_label(Role::CheckBox, &format!("Required, {input}"))
        .click();
    h.run();
}

fn choose(h: &mut Harness<'static, App>, button: &str, kind: &str) {
    h.get_by_label(button).click();
    h.run();
    h.get_by_label(kind).click();
    h.run();
}

/// What the save of the edited command gives its inputs.
fn saved(fake: &FakeBackend) -> Vec<TypedInput> {
    match &fake.actions()[..] {
        [Action::EditCommand(_, _, text)] => text.types.clone(),
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_editor_makes_an_input_required_and_says_what_that_asks() {
    let (fake, c) = with_release(LINE, vec![]);
    let mut h = ui_harness(fake.clone());
    edit(&mut h);
    assert_eq!(tick(&h, "Notes"), (false, true));
    click_tick(&mut h, "Notes");
    assert_eq!(tick(&h, "Notes"), (true, true));
    assert_eq!(tick(&h, "Count"), (false, true), "each has its own");
    h.get_by_label_contains("Any text with something to read in it");
    h.get_by_label("Type of Notes: Any text");
    click_last_button(&mut h, "Save command");
    let p = fake.snapshot().projects[0].id;
    let text = CommandText::new("Release", LINE).typed(vec![required("INPUT_NOTES", "text")]);
    assert_eq!(fake.actions(), vec![Action::EditCommand(p, c.id, text)]);
}

#[test]
fn unticked_the_input_may_be_empty_again() {
    let (fake, _) = with_release(LINE, vec![required("INPUT_NOTES", "text")]);
    let mut h = ui_harness(fake.clone());
    edit(&mut h);
    assert_eq!(tick(&h, "Notes"), (true, true));
    click_tick(&mut h, "Notes");
    assert_eq!(tick(&h, "Notes"), (false, true));
    click_last_button(&mut h, "Save command");
    assert_eq!(saved(&fake), []);
}

#[test]
fn a_type_that_never_takes_an_empty_value_is_ticked_for_good_and_says_why() {
    let own = TypedInput {
        var: "INPUT_NOTES".into(),
        kind: InputType::Custom(ticket()),
    };
    let (fake, _) = with_release(LINE, vec![typed("INPUT_COUNT", "integer"), own]);
    let mut h = ui_harness(fake);
    edit(&mut h);
    for input in ["Count", "Notes"] {
        assert_eq!(tick(&h, input), (true, false), "{input}");
    }
    let why = "Always required, as this type takes no empty value.";
    assert_eq!(h.get_all_by_label_contains(why).count(), 2);
    // The tick was the type's, not its user's, and goes with it.
    choose(&mut h, "Type of Count: Whole number", "Any text");
    assert_eq!(tick(&h, "Count"), (false, true));
}

#[test]
fn an_input_stays_as_required_as_it_was_when_its_type_is_changed() {
    let (fake, _) = with_release(LINE, vec![required("INPUT_NOTES", "text")]);
    let mut h = ui_harness(fake.clone());
    edit(&mut h);
    choose(&mut h, "Type of Notes: Any text", "Whole number");
    assert_eq!(tick(&h, "Notes"), (true, false));
    choose(&mut h, "Type of Notes: Whole number", "Files");
    assert_eq!(tick(&h, "Notes"), (true, true));
    h.get_by_label_contains("One or more files from the computer that asks for the run");
    click_last_button(&mut h, "Save command");
    assert_eq!(saved(&fake), [required("INPUT_NOTES", "files")]);
}

/// The same choices in the smallest window at the largest text size stay
/// inside the sheet.
#[test]
fn the_tick_has_room_in_the_smallest_window() {
    let line = "./publish.sh \"$INPUT_A_RATHER_LONG_NAME_FOR_THE_NOTES_OF_A_RELEASE\"";
    let (fake, _) = with_release(line, vec![]);
    fake.update(|s| s.me.text_size = project_transfer::model::TextSize(200));
    let mut h = build(fake, Box::new(NoPicker), SMALLEST, 1.0, false);
    h.run();
    buttons(&h, "Edit").last().unwrap().click_accesskit();
    h.run();
    let name = "Required, A rather long name for the notes of a release";
    let tick = h.get_by_role_and_label(Role::CheckBox, name);
    tick.scroll_to_me();
    h.run();
    let at = h.get_by_role_and_label(Role::CheckBox, name).rect();
    let window = h.ctx.content_rect();
    assert!(
        at.left() >= window.left() && at.right() <= window.right(),
        "{at:?} runs out of {window:?}"
    );
}

#[test]
fn the_run_sheet_says_what_is_required_and_waits_for_it() {
    let line = "./publish.sh \"$INPUT_COUNT\" \"$INPUT_NOTES\" \"$INPUT_TAG\"";
    let types = vec![
        typed("INPUT_COUNT", "integer"),
        required("INPUT_NOTES", "text"),
    ];
    let (fake, _) = with_release(line, types);
    let mut h = ui_harness(fake.clone());
    open_run(&mut h);
    // In words over each box, and to a screen reader on the box itself.
    for (caption, field, must) in [
        ("Count (required)", "Count", true),
        ("Notes (required)", "Notes", true),
        ("Tag", "Tag", false),
    ] {
        h.get_by_role_and_label(Role::Label, caption);
        let field = h.get_by_role_and_label(Role::TextInput, field);
        assert_eq!(field.accesskit_node().is_required(), must, "{caption}");
    }
    let missing = "Enter some text. This input is required.";
    assert!(h.query_by_label(missing).is_none(), "not before Run");
    type_into(&mut h, "Count", "3");
    click_last_button(&mut h, "Run Release");
    assert!(fake.actions().is_empty(), "nothing runs without the notes");
    assert!(matches!(h.state().view.sheet, Sheet::RunCommand(_)));
    h.get_by_label(missing);
    // Spaces are no answer.
    type_into(&mut h, "Notes", "  ");
    click_last_button(&mut h, "Run Release");
    assert!(fake.actions().is_empty());
    h.get_by_label(missing);
    h.get_by_role_and_label(Role::TextInput, "Notes").focus();
    h.run();
    rub_out(&mut h, 2);
    type_into(&mut h, "Notes", "Fixes");
    assert!(h.query_by_label(missing).is_none());
    click_last_button(&mut h, "Run Release");
    let sent = fake.actions();
    let [Action::RunCommand(_, _, _, values, _)] = &sent[..] else {
        panic!("{sent:?}");
    };
    let values: Vec<&str> = values.iter().map(|(_, v)| v.as_str()).collect();
    assert_eq!(values, ["3", "Fixes", ""]);
    assert_eq!(h.state().view.sheet, Sheet::None);
}

#[test]
fn a_choice_that_must_be_made_says_so() {
    let line = "./deploy.sh \"$INPUT_DRY_RUN\"";
    let (fake, _) = with_release(line, vec![typed("INPUT_DRY_RUN", "boolean")]);
    let mut h = ui_harness(fake);
    open_run(&mut h);
    h.get_by_role_and_label(Role::Label, "Dry run (required)");
    for choice in ["Dry run: true", "Dry run: false"] {
        let radio = h.get_by_role_and_label(Role::RadioButton, choice);
        assert!(radio.accesskit_node().is_required(), "{choice}");
    }
}

#[test]
fn required_files_are_asked_for_before_the_run() {
    let line = "./publish.sh \"$INPUT_SHOTS\" \"$INPUT_LOGS\" \"$INPUT_NOTES\"";
    let types = vec![
        required("INPUT_SHOTS", "files"),
        typed("INPUT_LOGS", "files"),
        typed("INPUT_NOTES", "file"),
    ];
    let (fake, _) = with_release(line, types);
    let mut h = ui_harness(fake.clone());
    open_run(&mut h);
    for (caption, button) in [
        ("Shots (required)", "Add files… for Shots"),
        ("Logs", "Add files… for Logs"),
        ("Notes (required)", "Choose a file… for Notes"),
    ] {
        h.get_by_role_and_label(Role::Label, caption);
        let button = h.get_by_role_and_label(Role::Button, button);
        let said = button.accesskit_node().description().unwrap_or_default();
        assert_eq!(
            said == "Required",
            caption.ends_with("(required)"),
            "{said:?}"
        );
    }
    h.get_by_label_contains("At least one file, up to 100 and 1.0 GB in all.");
    h.get_by_label_contains("Any number of files, up to 100 and 1.0 GB in all.");
    assert!(h.query_by_label("Add at least one file.").is_none());
    click_last_button(&mut h, "Run Release");
    assert!(fake.actions().is_empty());
    h.get_by_label("Add at least one file.");
    h.get_by_label("Choose a file.");
}

/// A chain's sheet has the inputs of every step, and one step can require
/// what another doesn't.
#[test]
fn each_step_of_a_chain_says_which_of_its_inputs_are_required() {
    use crate::ui_support::chains::{DEPLOY, ROLL_BACK, with_release};
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        with_release(s, &[]);
        for (id, kind) in [
            (DEPLOY, InputType::builtin("text").required()),
            (ROLL_BACK, InputType::builtin("text")),
        ] {
            let mut all = s.projects[0].commands.iter_mut();
            let c = all.find(|c| c.id == id).unwrap();
            c.input_types[0].kind = kind;
        }
    });
    let mut h = ui_harness(fake.clone());
    super::chains::click(&mut h, "Run Release");
    let must = |h: &Harness<'static, App>, name: &str| {
        let field = h.get_by_role_and_label(Role::TextInput, name);
        field.accesskit_node().is_required()
    };
    assert!(must(&h, "Env of step 2.2"));
    assert!(!must(&h, "Env of step 3"));
    super::chains::click(&mut h, "Run chain");
    assert!(fake.actions().is_empty(), "no step starts without it");
    let missing = "Enter some text. This input is required.";
    assert_eq!(h.get_all_by_label(missing).count(), 1);
}

/// Whoever decides about a proposal reads which inputs a run would need,
/// and for a change, that this is what changes.
#[test]
fn a_proposal_shows_which_inputs_would_be_required() {
    use crate::ui_support::proposals::{change_one, typed_tag};
    let fake = FakeBackend::seeded();
    fake.update(|s| typed_tag(s, Some(r"v\d+")));
    let h = ui_harness(fake);
    h.get_by_label_contains("Inputs, INPUT_VERSION: Release tag, required. Text that fits");

    let fake = FakeBackend::seeded();
    fake.update(|s| {
        change_one(s);
        let c = s.projects[0].commands.last_mut().unwrap();
        c.input_types = Vec::new();
        let What::Change(change) = &mut s.proposals[0].items[0].what else {
            unreachable!()
        };
        change.types = vec![required("INPUT_ENV", "text")];
    });
    let h = ui_harness(fake);
    let said: Vec<String> = nodes(&h)
        .iter()
        .map(name)
        .filter(|l| l.contains(", INPUT_ENV: "))
        .collect();
    assert_eq!(
        said,
        [
            "Before, INPUT_ENV: Any text. Anything at all. It may be empty or have several lines.",
            "After, INPUT_ENV: Any text, required. Any text with something to read in it: not \
             empty, and not only spaces or line breaks. It may have several lines.",
        ]
    );
}

/// A type made in Settings that takes an empty value has the tick too.
#[test]
fn a_type_of_its_users_own_that_may_be_empty_can_be_required() {
    let loose = CustomType {
        allow_empty: true,
        ..ticket()
    };
    let kind = InputType::Custom(loose);
    let own = |kind: InputType| TypedInput {
        var: "INPUT_NOTES".into(),
        kind,
    };
    let (fake, _) = with_release(LINE, vec![own(kind.clone())]);
    let mut h = ui_harness(fake.clone());
    edit(&mut h);
    assert_eq!(tick(&h, "Notes"), (false, true));
    h.get_by_label_contains("One line, or nothing at all.");
    click_tick(&mut h, "Notes");
    h.get_by_label_contains("One line, not empty.");
    // Still the type of this command's own, as the menu lists it.
    h.get_by_label("Type of Notes: Ticket number").click();
    h.run();
    h.get_by_label("Ticket number (this command's copy)")
        .click();
    h.run();
    click_last_button(&mut h, "Save command");
    assert_eq!(saved(&fake), [own(kind.required())]);
}
