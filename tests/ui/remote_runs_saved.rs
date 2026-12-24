//! What a saved value does to where a command stays, and what a variable
//! that its script only names does not.

use super::*;

/// Naming `$CONFIG_SERVER` saves nothing, so the command can still be let
/// go: only a value saved here, or a hidden script, has to stay.
#[test]
fn a_variable_with_no_saved_value_does_not_hold_a_command_here() {
    let fake = kept_for(&[]);
    fake.update(|s| {
        let c = s.projects[0].commands.iter_mut().find(|c| c.id == DEPS);
        c.unwrap().line = "deploy \"$CONFIG_SERVER\"".into();
    });
    let mut h = ui_harness(fake.clone());
    open_editor(&mut h);
    h.get_by_label("CONFIG_SERVER saved value");
    assert!(ticked(&h, KEEP));
    tick(&mut h, KEEP);
    save(&mut h);
    assert_eq!(
        fake.actions(),
        vec![
            Action::EditCommand(garden(&fake), DEPS, deps(&fake).text().tidied()),
            Action::LetCommandTravel(garden(&fake), DEPS)
        ]
    );
}

/// A saved value does hold it here, and the sheet says so while its user
/// can still decide otherwise: the next transfer removes the other copies.
#[test]
fn a_saved_value_is_said_to_keep_the_command_here() {
    const STAYS: &str = "stays on this computer: transfers don't send it";
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let c = s.projects[0].commands.iter_mut().find(|c| c.id == DEPS);
        c.unwrap().line = "deploy \"$CONFIG_SERVER\"".into();
    });
    let mut h = ui_harness(fake);
    open_editor(&mut h);
    let said = |h: &Harness<'static, App>| h.query_all_by_label_contains(STAYS).next().is_some();
    assert!(!said(&h));
    let field = h.get_by_label("CONFIG_SERVER saved value");
    field.focus();
    field.type_text("example.test");
    h.run();
    assert!(said(&h));
}

/// What is said of a value saved with this project is about a variable. Under
/// the rate limit it would read as being about that.
#[test]
fn the_rate_limit_comes_after_all_there_is_to_say_of_variables() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let c = s.projects[0].commands.iter_mut().find(|c| c.id == DEPS);
        c.unwrap().line = "deploy \"$CONFIG_SERVER\"".into();
    });
    let mut h = ui_harness(fake);
    open_editor(&mut h);
    let top = |name: &str| h.get_by_label_contains(name).rect().top();
    let limit = top("Rate limit · Off");
    for about in [
        "To ask for a value each time it runs",
        "For a value saved with this project",
        "CONFIG_SERVER saved value",
    ] {
        assert!(top(about) < limit, "{about} comes after the rate limit");
    }
}

#[test]
fn the_keyboard_can_set_a_rate_limit_without_keeping_the_command_here() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    open_editor(&mut h);
    h.get_by_label("Rate limit · Off").focus();
    h.run_ok();
    for key in [
        egui::Key::Enter,
        egui::Key::ArrowDown,
        egui::Key::ArrowDown,
        egui::Key::Enter,
    ] {
        h.key_press(key);
        h.run_ok();
    }
    h.get_by_label("Rate limit · Once every 5 seconds");
    h.get_by_label_contains("including retries");
    assert!(h.query_by_label(KEEP).is_none());
    save(&mut h);
    let mut text = deps(&fake).text();
    text.minimum_s = std::num::NonZeroU32::new(5);
    assert_eq!(
        fake.actions(),
        [Action::EditCommand(garden(&fake), DEPS, text)]
    );
}
