//! What a shared command's sheets say of the computers that run it through
//! a link in another project, whose boxes they don't show.

use super::*;
use crate::ui_support::remote::LAPTOP;
use project_transfer::remote_commands;

const SAID: &str = "Saving lets other computers run the new text on this computer: Laptop Quiet \
                    Finch in tide-tables.";
const FOR_OTHERS: &str = "also when a computer ticked for it asks";
const HERE_ONLY: &str = "only on the computer where you run it";

fn shows(h: &Harness<'static, App>, text: &str) -> bool {
    h.query_all_by_label_contains(text).next().is_some()
}

/// Release, linked in both projects, which `computers` may run in the
/// second.
fn linked_twice(computers: &[Uuid]) -> Arc<FakeBackend> {
    let fake = with_release();
    link_release(&fake, 0, 41);
    let there = link_release(&fake, 1, 42).id;
    fake.update(|s| {
        let c = s.projects[1].commands.iter_mut().find(|c| c.id == there);
        remote_commands::allow(c.unwrap(), computers, 2);
    });
    fake
}

/// A save approves the new text for every link, so both sheets name who
/// gets to run it where.
#[test]
fn a_shared_commands_sheets_name_who_runs_its_new_text_in_other_projects() {
    let mut h = ui_harness(linked_twice(&[LAPTOP]));
    // From the project where nobody is ticked for it.
    h.get_by_label("Edit Release").click();
    h.run();
    assert!(shows(&h, SAID) && shows(&h, FOR_OTHERS) && !shows(&h, HERE_ONLY));
    click_last_button(&mut h, "Cancel");
    // From the list of shared commands, which has no boxes at all.
    open_add(&mut h);
    h.get_by_label("Shared commands").click();
    h.run();
    h.get_by_label("Edit shared command Release").click();
    h.run();
    assert!(shows(&h, SAID) && shows(&h, FOR_OTHERS) && !shows(&h, HERE_ONLY));
}

#[test]
fn with_nobody_ticked_for_a_link_the_sheet_says_nothing_more() {
    let mut h = ui_harness(linked_twice(&[]));
    h.get_by_label("Edit Release").click();
    h.run();
    assert!(shows(&h, HERE_ONLY));
    assert!(!shows(&h, "Saving lets other computers") && !shows(&h, FOR_OTHERS));
}
