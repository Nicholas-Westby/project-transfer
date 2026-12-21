//! The driver: copies of the app worked through a folder of command
//! files, with no window on the desktop (`ui_support::drive`).

use crate::ui_support::drive;
use project_transfer::model::Os;
use std::path::Path;

/// Answers the command files put into `UI_DRIVE_DIR`, until one says
/// `quit`: for testing by hand while someone else uses the computer.
#[test]
fn serve() {
    let Ok(dir) = std::env::var("UI_DRIVE_DIR") else {
        return;
    };
    drive::serve(Path::new(&dir)).expect("a folder to serve");
}

/// A copy is worked by the names its window shows, keeps to folders of
/// its own, and a line that fails ends its file.
#[test]
fn a_copy_is_worked_by_name_with_no_window() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("seed-catalog");
    std::fs::create_dir(&folder).unwrap();
    let mut driver = drive::Driver::new(dir.path());
    let mut ask = |lines: &str| {
        let (said, quit) = driver.answer(lines);
        assert!(!quit, "{said}");
        said
    };

    let said = ask(&format!(
        "start a\n# The app asks for a folder: the driver answers.\na pick {}\n\
         a click New project\na value Name of the project\n",
        folder.display()
    ));
    assert!(said.contains("ok: copy a listens on 127.0.0.1:"), "{said}");
    assert!(
        said.contains("picker \"Choose the project's folder\": answered"),
        "{said}"
    );
    assert!(said.contains("\"seed-catalog\""), "{said}");

    let said = ask(
        "a key Cmd+A\na type Seeds\na click Create project\na until Seeds, rename project\na tree seeds\na shot made\n",
    );
    assert!(!said.contains("error:"), "{said}");
    assert!(said.contains("Button \"Seeds\" [ticked]"), "{said}");
    let shot = std::fs::metadata(dir.path().join("shots/made.png")).unwrap();
    assert!(shot.len() > 1000, "a picture of the window");
    let home = dir.path().join("copies/a/home");
    assert!(home.join("projects.json").exists(), "its own data home");

    // The file manager is the system's, and would show on the desktop:
    // a copy with no window starts none and tells what it would have run.
    let reveal = match Os::current() {
        Os::MacOs => "Reveal in Finder",
        Os::Windows => "Reveal in File Explorer",
        Os::Linux => "Open in file manager",
    };
    let said = ask(&format!(
        "a click More for seed-catalog\na click {reveal}\n"
    ));
    let opened = said.lines().find(|l| l.starts_with("opened: "));
    let opened = opened.unwrap_or_else(|| panic!("no command in {said}"));
    assert!(opened.contains("seed-catalog"), "{opened}");

    let said = ask("a click No such button\na click Settings\n");
    assert!(
        said.contains("error: Nothing here is named \"No such button\""),
        "{said}"
    );
    assert!(said.trim_end().ends_with("skipped"), "{said}");
    let said = ask("b tree\n");
    assert!(said.contains("error: No copy named b is running"), "{said}");

    let (said, quit) = driver.answer("quit\n");
    assert!(quit, "{said}");
}

/// A name in quotes is that very name, a line can ask where the keyboard
/// is, and text typed where no field has it fails instead of vanishing.
#[test]
fn a_quoted_name_is_exact_and_typing_needs_a_field() {
    let dir = tempfile::tempdir().unwrap();
    let mut driver = drive::Driver::new(dir.path());
    let mut ask = |lines: &str| driver.answer(lines).0;

    let said = ask("start a\na focused\na type lost\na focused\n");
    assert!(said.contains("Nothing has the keyboard."), "{said}");
    assert!(said.contains("error: No field has the keyboard"), "{said}");
    assert!(said.trim_end().ends_with("skipped"), "{said}");

    // In part, "Pair" names the button that says more.
    let said = ask("a until Pair within 0\n");
    assert!(!said.contains("error:"), "{said}");
    let said = ask("a until \"Pair\" within 0\n");
    assert!(said.contains("did not show within 0 seconds"), "{said}");
    let said = ask("a click \"Pair a computer\"\na key Escape\n");
    assert!(!said.contains("error:"), "{said}");

    let said = ask("a click Scratchpad\na focused\na type Seeds\na value Note name\n");
    assert!(!said.contains("error:"), "{said}");
    assert!(said.contains("TextInput \"Note name\""), "{said}");
    assert!(said.contains("\"Seeds\""), "{said}");
}

#[test]
fn a_click_that_would_not_reach_what_it_names_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut driver = drive::Driver::new(dir.path());
    let mut ask = |lines: &str| driver.answer(lines).0;

    // Behind a sheet, the Help button is still in the tree and has a place.
    let said = ask("start a\na click Scratchpad\na click Help\n");
    let behind = "error: \"Help\" is behind the sheet \"Scratchpad\", so a click would not reach";
    assert!(said.contains(behind), "{said}");
    let said = ask("a tree Search help\n");
    assert!(said.contains("Nothing by that name."), "{said}");
    // What is in the sheet, off or not, takes a click as before.
    let said = ask("a click Save note\na click Close\na click Help\na tree Search help\n");
    assert!(!said.contains("error:"), "{said}");
    assert!(said.contains("Search help"), "{said}");
}
