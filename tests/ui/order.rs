//! The order of the project list: the Sort menu, the order the settings
//! keep, and dragging a project to another place.

use crate::ui_support::a11y::{focused_name, name};
use crate::ui_support::seed::now_ms;
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui::{Key, Pos2, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::model::{ProjectSort, TransferRecord};
use project_transfer::ui::App;
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;

fn id(n: u128) -> Uuid {
    Uuid::from_u128(n)
}

const NAMES: [&str; 3] = ["garden-planner", "tide-tables", "atlas"];
const LIST_WIDTH: f32 = 230.0;

/// The seed's garden-planner, last transferred 12 minutes ago, then
/// tide-tables, transferred a minute ago, then atlas, added last and never
/// transferred, so each sort gives its own order.
fn three() -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.projects[1].last_transfer = Some(TransferRecord {
            at_ms: now_ms() - 60_000,
            ..s.projects[0].last_transfer.clone().unwrap()
        });
        let mut atlas = s.projects[1].clone();
        atlas.id = id(13);
        atlas.name = "atlas".into();
        atlas.folders[0].id = id(26);
        atlas.folders[0].name = "atlas".into();
        atlas.folders[0].local_path = Some(PathBuf::from("/Users/jdoe/Dev/atlas"));
        atlas.primary = id(26);
        atlas.last_transfer = None;
        s.projects.push(atlas);
    });
    fake
}

/// `name`'s row in the list.
fn row(h: &Harness<'static, App>, name: &str) -> Rect {
    h.get_all_by_role_and_label(Role::Button, name)
        .map(|n| n.rect())
        .find(|r| r.right() <= LIST_WIDTH)
        .unwrap_or_else(|| panic!("no row for {name}"))
}

/// The projects as the list shows them, top to bottom.
fn order(h: &Harness<'static, App>) -> Vec<&'static str> {
    let mut names = NAMES.to_vec();
    names.sort_by(|a, b| row(h, a).top().total_cmp(&row(h, b).top()));
    names
}

fn pick(h: &mut Harness<'static, App>, sort: &str) {
    h.get_by_label("Sort").click();
    h.run();
    h.get_by_label(sort).click();
    h.run();
}

/// Takes hold of `name`'s row and moves the pointer to `to`.
fn drag(h: &mut Harness<'static, App>, name: &str, to: Pos2) {
    h.drag_at(row(h, name).center());
    h.run();
    h.hover_at(to);
    h.run();
}

/// Just above the middle of `name`'s row, which lands a project before it.
fn above(h: &Harness<'static, App>, name: &str) -> Pos2 {
    row(h, name).center() - vec2(0.0, 6.0)
}

#[test]
fn the_sort_menu_orders_the_list_each_way() {
    let fake = three();
    let mut h = ui_harness(fake.clone());
    // Manual with nothing dragged yet: as added.
    assert_eq!(order(&h), ["garden-planner", "tide-tables", "atlas"]);
    pick(&mut h, "Alphabetical");
    assert_eq!(order(&h), ["atlas", "garden-planner", "tide-tables"]);
    pick(&mut h, "Recently transferred");
    assert_eq!(order(&h), ["tide-tables", "garden-planner", "atlas"]);
    pick(&mut h, "Order added");
    assert_eq!(order(&h), ["garden-planner", "tide-tables", "atlas"]);
    let sorts = [
        ProjectSort::Name,
        ProjectSort::Transferred,
        ProjectSort::Added,
    ];
    assert_eq!(fake.actions(), sorts.map(Action::SetProjectSort));
}

#[test]
fn the_list_opens_in_the_order_the_settings_keep() {
    let fake = three();
    fake.update(|s| s.me.project_order = vec![id(13), id(10)]);
    let h = ui_harness(fake);
    // tide-tables was added after the last drag.
    assert_eq!(order(&h), ["atlas", "garden-planner", "tide-tables"]);
    assert_eq!(h.state().view.selected, Some(id(13)), "the first one shows");
}

#[test]
fn a_dropped_project_takes_its_new_place_and_the_list_becomes_manual() {
    let fake = three();
    fake.update(|s| s.me.project_sort = ProjectSort::Name);
    let mut h = ui_harness(fake.clone());
    assert_eq!(order(&h), ["atlas", "garden-planner", "tide-tables"]);
    let first = row(&h, "atlas").top();
    let to = above(&h, "atlas");
    drag(&mut h, "tide-tables", to);
    // The rows part where it would land.
    let parted = row(&h, "atlas").top() - first;
    assert!(parted > 30.0, "atlas moved down {parted}");
    h.drop_at(to);
    h.run();
    assert_eq!(order(&h), ["tide-tables", "atlas", "garden-planner"]);
    let want = vec![id(11), id(13), id(10)];
    assert_eq!(fake.actions(), [Action::SetProjectOrder(want.clone())]);
    // Once the settings have it, the list reads them again.
    fake.update(|s| (s.me.project_sort, s.me.project_order) = (ProjectSort::Manual, want));
    h.run();
    assert!(h.state().view.order.is_none());
    assert_eq!(order(&h), ["tide-tables", "atlas", "garden-planner"]);
}

#[test]
fn a_project_let_go_where_it_was_or_after_escape_stays() {
    let fake = three();
    let mut h = ui_harness(fake.clone());
    let to = above(&h, "garden-planner");
    drag(&mut h, "atlas", to);
    assert!(h.state().view.drag.is_some());
    h.key_press(Key::Escape);
    h.run();
    h.drop_at(to);
    h.run();
    // Just below its own row's middle is where it already is.
    let near = row(&h, "atlas").center() + vec2(0.0, 8.0);
    drag(&mut h, "atlas", near);
    h.drop_at(near);
    h.run();
    assert!(h.state().view.drag.is_none());
    assert_eq!(order(&h), ["garden-planner", "tide-tables", "atlas"]);
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

#[test]
fn the_sort_menus_note_lines_up_with_its_choices() {
    let mut h = ui_harness(FakeBackend::seeded());
    h.get_by_label("Sort").click();
    h.run();
    let choice = h.get_by_label("Manual").rect();
    let note = h.get_by_label_contains("Drag a project to move it").rect();
    // Its text starts where the choices' text does, inside their padding.
    let padding = h.ctx.global_style().spacing.button_padding.x;
    assert_eq!(note.left(), choice.left() + padding);
}

#[test]
fn sort_and_select_leave_room_for_each_others_highlight() {
    let h = ui_harness(FakeBackend::seeded());
    let (sort, select) = (
        h.get_by_label("Sort").rect(),
        h.get_by_label("Select").rect(),
    );
    // A link's highlight reaches the button padding past its text.
    let padding = h.ctx.global_style().spacing.button_padding.x;
    assert!(select.left() - sort.right() >= padding);
}

/// Gives `name`'s row the keyboard.
fn focus_row(h: &mut Harness<'static, App>, name: &str) {
    h.get_all_by_role_and_label(Role::Button, name)
        .find(|n| n.rect().right() <= LIST_WIDTH)
        .unwrap_or_else(|| panic!("no row for {name}"))
        .focus();
    h.run();
}

fn alt(h: &mut Harness<'static, App>, key: Key) {
    h.key_press_modifiers(egui::Modifiers::ALT, key);
    h.run();
}

#[test]
fn alt_and_an_arrow_move_the_project_whose_row_has_the_keyboard() {
    let fake = three();
    let mut h = ui_harness(fake.clone());
    focus_row(&mut h, "tide-tables");
    alt(&mut h, Key::ArrowUp);
    assert_eq!(order(&h), ["tide-tables", "garden-planner", "atlas"]);
    let up = vec![id(11), id(10), id(13)];
    assert_eq!(fake.actions(), [Action::SetProjectOrder(up)]);
    // The keyboard went with it.
    assert_eq!(focused_name(&h), "tide-tables");
    alt(&mut h, Key::ArrowDown);
    alt(&mut h, Key::ArrowDown);
    assert_eq!(order(&h), ["garden-planner", "atlas", "tide-tables"]);
    assert_eq!(focused_name(&h), "tide-tables");
    // Last already: nothing to ask for, and the keyboard stays.
    let asked = fake.actions().len();
    alt(&mut h, Key::ArrowDown);
    assert_eq!(fake.actions().len(), asked);
    assert_eq!(focused_name(&h), "tide-tables");
}

#[test]
fn an_arrow_without_alt_moves_no_project() {
    let fake = three();
    let mut h = ui_harness(fake.clone());
    focus_row(&mut h, "tide-tables");
    h.key_press(Key::ArrowUp);
    h.run();
    assert!(fake.actions().is_empty(), "{:?}", fake.actions());
}

fn open_sort(h: &mut Harness<'static, App>) {
    h.get_by(|n| n.role() != Role::Menu && n.label().as_deref() == Some("Sort"))
        .click();
    h.run();
}

#[test]
fn the_sort_menu_moves_the_project_shown_up_or_down() {
    let fake = three();
    let mut h = ui_harness(fake.clone());
    open_sort(&mut h);
    // The first one shows: it can go down, not up.
    let up = "Move up, garden-planner";
    assert!(h.get_by_label(up).accesskit_node().is_disabled());
    h.get_by_label("Move down, garden-planner").click();
    h.run();
    assert_eq!(order(&h), ["tide-tables", "garden-planner", "atlas"]);
    let want = vec![id(11), id(10), id(13)];
    assert_eq!(fake.actions(), [Action::SetProjectOrder(want)]);
}

#[test]
fn the_sort_menu_says_how_to_move_a_project_by_keyboard() {
    let mut h = ui_harness(three());
    open_sort(&mut h);
    let note = h.get_by_label_contains("Drag a project to move it");
    let text = name(&note);
    assert!(text.contains("Up or Down on its row"), "{text}");
}
