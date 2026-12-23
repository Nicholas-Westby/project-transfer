//! The run sheet of a command this computer runs itself: what it lets
//! through is what the run lets through, so nothing typed is lost to a
//! run that would have been refused.

use crate::ui_support::typed::{
    click_last_button, open_run, ticket, type_into, typed, with_release,
};
use crate::ui_support::ui_harness;
#[cfg(unix)]
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;
use project_transfer::input_types::{InputType, TypedInput};
use project_transfer::ui::Sheet;

const RELEASE: &str = "./release.sh \"$INPUT_COUNT\" \"$INPUT_NOTES\"";

#[test]
fn a_type_this_version_does_not_know_keeps_the_command_from_running_here() {
    let (fake, _) = with_release(RELEASE, vec![typed("INPUT_COUNT", "phase_of_the_moon")]);
    let mut h = ui_harness(fake.clone());
    open_run(&mut h);
    // Said at once: no value would do.
    let why = "This version of Project Transfer can't tell what fits this, so the command \
               can't run here. Update Project Transfer on this computer.";
    h.get_by_label(why);
    type_into(&mut h, "Count", "waxing");
    click_last_button(&mut h, "Run Release");
    assert!(fake.actions().is_empty(), "the run would have refused it");
    assert!(matches!(h.state().view.sheet, Sheet::RunCommand(_)));
    h.get_by_label(why);
}

#[test]
fn what_is_wrong_comes_with_the_rule_in_full() {
    let types = vec![TypedInput {
        var: "INPUT_COUNT".into(),
        kind: InputType::Custom(ticket()),
    }];
    let (fake, _) = with_release(RELEASE, types);
    let mut h = ui_harness(fake.clone());
    open_run(&mut h);
    h.get_by_label("Ticket number, such as AB-1234.");
    type_into(&mut h, "Count", "ab-1234");
    click_last_button(&mut h, "Run Release");
    assert!(fake.actions().is_empty());
    h.get_by_label("Must fit the type “Ticket number”, such as AB-1234.");
    // Why lower case doesn't fit is in the rule, which now stands under it.
    h.get_by_label_contains("upper and lower case told apart");
}

#[cfg(unix)]
#[test]
fn a_path_that_leaves_the_folder_through_a_link_is_said_in_the_sheet() {
    let dir = tempfile::tempdir().unwrap();
    let project = dir.path().join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::create_dir(dir.path().join("elsewhere")).unwrap();
    std::os::unix::fs::symlink(dir.path().join("elsewhere"), project.join("out")).unwrap();
    let (fake, _) = with_release(RELEASE, vec![typed("INPUT_COUNT", "path")]);
    fake.update(|s| {
        let p = &mut s.projects[0];
        let primary = p.primary;
        let folder = p.folders.iter_mut().find(|f| f.id == primary).unwrap();
        folder.local_path = Some(project.clone());
    });
    let mut h = ui_harness(fake.clone());
    open_run(&mut h);
    type_into(&mut h, "Count", "out/secret.txt");
    click_last_button(&mut h, "Run Release");
    assert!(fake.actions().is_empty(), "the run would have refused it");
    h.get_by_label(
        "Must be a path in the project folder, such as data/report.csv. It passes through a \
         link that leads out of the folder.",
    );
    // A path that stays inside runs.
    h.get_by_role_and_label(Role::TextInput, "Count").focus();
    h.run();
    for _ in 0.."out/secret.txt".len() {
        h.key_press(egui::Key::Backspace);
        h.run();
    }
    type_into(&mut h, "Count", "data/new.txt");
    click_last_button(&mut h, "Run Release");
    assert_eq!(fake.actions().len(), 1);
    assert_eq!(h.state().view.sheet, Sheet::None);
}

#[test]
fn more_typed_inputs_than_are_checked_say_so_and_do_not_run() {
    let vars: Vec<String> = (0..65).map(|n| format!("INPUT_N{n}")).collect();
    let line: Vec<String> = vars.iter().map(|v| format!("${v}")).collect();
    let types = vars.iter().map(|v| typed(v, "integer")).collect();
    let (fake, _) = with_release(&format!("sum {}", line.join(" ")), types);
    let mut h = ui_harness(fake.clone());
    open_run(&mut h);
    let why = "More than 64 of this command's inputs have a type or are required, which is more \
               than Project Transfer checks. Make some of them optional text.";
    h.get_by_label(why);
    // No box holds what is typed to a type none of them is read for.
    type_into(&mut h, "N0", "seven");
    click_last_button(&mut h, "Run Release");
    assert!(fake.actions().is_empty(), "the run would have refused it");
    assert!(matches!(h.state().view.sheet, Sheet::RunCommand(_)));
    h.get_by_label(why);
    assert!(
        h.query_by_label_contains("must be a whole number")
            .is_none()
    );
}
