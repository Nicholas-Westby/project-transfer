use super::chains::{click, enter};
use crate::ui_support::{
    FakeBackend,
    remote::{DEPS, HOOKS},
    ui_harness,
};
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::model::groups::Row;

#[test]
fn groups_and_the_manual_order_survive_an_alphabetical_view() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Organize");
    click(&mut h, "Move Fetch dependencies up");
    enter(&mut h, "New group name", "Frequent commands");
    click(&mut h, "Add group");
    click(&mut h, "Move to… for Fetch dependencies");
    click(&mut h, "Frequent commands");
    click(&mut h, "Name (A–Z)");
    click(&mut h, "Save order");
    let actions = fake.actions();
    let [Action::OrderCommands(id, order)] = &actions[..] else {
        panic!("{actions:?}")
    };
    assert!(order.alphabetical);
    assert_eq!(order.groups[0].rows, [Row::Here(DEPS)]);
    assert_eq!(order.loose, [Row::Here(HOOKS)]);
    fake.update(|s| {
        s.me.command_order.insert(*id, order.clone());
    });
    h.run_ok();
    h.get_by_label("1 · Frequent commands");
    click(&mut h, "Organize");
    click(&mut h, "Remove group 1");
    click(&mut h, "Manual order");
    click(&mut h, "Save order");
    let actions = fake.actions();
    let Action::OrderCommands(_, order) = &actions[1] else {
        panic!()
    };
    assert!(order.groups.is_empty());
    assert_eq!(order.loose, [Row::Here(HOOKS), Row::Here(DEPS)]);
}
