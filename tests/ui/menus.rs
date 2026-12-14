//! Menus from the keyboard and for screen readers: opening one puts the
//! keyboard on its chosen or first item, choosing or Escape closes it and gives the
//! keyboard back to what opened it, and Tab cannot leave it open behind.

use crate::ui_support::a11y::{dialogs, focused, focused_name, inside, name, nodes, takes_focus};
use crate::ui_support::typed::{typed, with_release};
use crate::ui_support::{FakeBackend, SIZE, build};
use egui::Key;
use egui::accesskit::{HasPopup, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::model::ProjectSort;
use project_transfer::ui::App;

type H = Harness<'static, App>;

fn app(fake: std::sync::Arc<FakeBackend>) -> H {
    let mut h = build(
        fake,
        Box::new(crate::ui_support::NoPicker),
        SIZE,
        1.0,
        false,
    );
    h.run_ok();
    h
}

fn press(h: &mut H, key: Key) {
    h.key_press(key);
    h.run_ok();
}

/// What opens a menu. The menu itself goes by the same name.
fn opener<'a>(h: &'a H, label: &'a str) -> egui_kittest::Node<'a> {
    h.get_by(|n| n.role() != Role::Menu && n.label().as_deref() == Some(label))
}

fn open(h: &mut H, label: &str) {
    opener(h, label).focus();
    h.run_ok();
    press(h, Key::Enter);
}

fn shows(h: &H, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

/// What opens each menu, its first item and its last.
const MENUS: [(&str, &str, &str); 3] = [
    (
        "Desktop Swift Heron, choose a computer",
        "Desktop Swift Heron",
        "Manage paired computers…",
    ),
    ("Sort", "Manual", "Recently transferred"),
    ("More for app", "Change folder here…", "Remove from project"),
];

#[test]
fn opening_a_menu_puts_the_keyboard_on_its_first_item() {
    for (opener, first, _) in MENUS {
        let mut h = app(FakeBackend::seeded());
        open(&mut h, opener);
        assert_eq!(focused_name(&h), first, "{opener}");
    }
}

#[test]
fn pressing_enter_twice_keeps_the_chosen_computer_and_sort() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        s.selected_peer = Some(s.peers[1].peer.id);
        s.me.project_sort = ProjectSort::Name;
    });
    let mut h = app(fake.clone());
    for (button, choice) in [
        (
            "Laptop Quiet Finch, choose a computer",
            "Laptop Quiet Finch",
        ),
        ("Sort", "Alphabetical"),
    ] {
        open(&mut h, button);
        assert_eq!(focused_name(&h), choice);
        press(&mut h, Key::Enter);
        assert!(opener(&h, button).is_focused());
        assert!(fake.actions().is_empty(), "{:?}", fake.actions());
    }
}

#[test]
fn escape_closes_a_menu_and_gives_the_keyboard_back() {
    for (opener, _, last) in MENUS {
        let mut h = app(FakeBackend::seeded());
        open(&mut h, opener);
        assert!(shows(&h, last), "{opener} opens");
        press(&mut h, Key::Escape);
        assert!(!shows(&h, last), "{opener} closes");
        assert!(
            self::opener(&h, opener).is_focused(),
            "{opener}: {}",
            focused_name(&h)
        );
    }
}

#[test]
fn enter_on_an_item_acts_closes_the_menu_and_gives_the_keyboard_back() {
    let fake = FakeBackend::seeded();
    let mut h = app(fake.clone());
    open(&mut h, "Desktop Swift Heron, choose a computer");
    press(&mut h, Key::ArrowDown);
    assert_eq!(focused_name(&h), "Laptop Quiet Finch");
    press(&mut h, Key::Enter);
    assert!(
        matches!(fake.actions()[..], [Action::SelectPeer(_)]),
        "{:?}",
        fake.actions()
    );
    assert!(!shows(&h, "Manage paired computers…"));
    assert!(
        opener(&h, "Desktop Swift Heron, choose a computer").is_focused(),
        "{}",
        focused_name(&h)
    );
}

#[test]
fn a_screen_readers_click_on_an_item_does_the_same() {
    let fake = FakeBackend::seeded();
    let mut h = app(fake.clone());
    opener(&h, "Sort").click_accesskit();
    h.run_ok();
    assert_eq!(focused_name(&h), "Manual");
    h.get_by_label("Alphabetical").click_accesskit();
    h.run_ok();
    let sorts = [Action::SetProjectSort(ProjectSort::Name)];
    assert_eq!(fake.actions(), sorts);
    assert!(!shows(&h, "Recently transferred"));
    assert!(opener(&h, "Sort").is_focused(), "{}", focused_name(&h));
}

#[test]
fn a_menu_opened_with_the_pointer_takes_no_keyboard() {
    let mut h = app(FakeBackend::seeded());
    opener(&h, "Sort").click();
    h.run_ok();
    assert!(shows(&h, "Recently transferred"));
    assert_eq!(focused_name(&h), "");
    h.get_by_label("Alphabetical").click();
    h.run_ok();
    assert!(!shows(&h, "Recently transferred"));
    assert_eq!(focused_name(&h), "");
}

/// The arrow keys go into a menu the pointer opened, and from then on it
/// is the keyboard's.
#[test]
fn a_menu_the_keyboard_went_into_gives_it_back_to_the_button() {
    let mut h = app(FakeBackend::seeded());
    opener(&h, "Sort").click();
    h.run_ok();
    press(&mut h, Key::ArrowDown);
    assert_eq!(focused_name(&h), "Manual");
    press(&mut h, Key::Escape);
    assert!(opener(&h, "Sort").is_focused(), "{}", focused_name(&h));
}

/// A sheet's first field has the keyboard when a screen reader, which
/// goes where it likes, presses the button of a menu further down.
#[test]
fn a_menu_opened_while_the_keyboard_is_elsewhere_stays_open() {
    let (fake, _) = with_release(
        "./release.sh \"$INPUT_COUNT\"",
        vec![typed("INPUT_COUNT", "integer")],
    );
    let mut h = app(fake);
    let edit = crate::ui_support::buttons(&h, "Edit").last().unwrap();
    edit.click_accesskit();
    h.run_ok();
    assert_eq!(focused_name(&h), "Label");
    opener(&h, "Type of Count: Whole number").click_accesskit();
    h.run_ok();
    assert!(shows(&h, "Any text"), "the menu is open");
    assert_eq!(focused_name(&h), "Whole number");
    press(&mut h, Key::Enter);
    assert!(opener(&h, "Type of Count: Whole number").is_focused());
}

#[test]
fn escape_in_a_sheets_menu_closes_the_menu_and_leaves_the_sheet() {
    let (fake, _) = with_release(
        "./release.sh \"$INPUT_COUNT\"",
        vec![typed("INPUT_COUNT", "integer")],
    );
    let mut h = app(fake);
    let edit = crate::ui_support::buttons(&h, "Edit").last().unwrap();
    edit.focus();
    h.run_ok();
    press(&mut h, Key::Enter);
    let kind = "Type of Count: Whole number";
    open(&mut h, kind);
    assert_eq!(focused_name(&h), "Whole number");
    assert!(inside(&focused(&h).unwrap(), Role::Menu));
    press(&mut h, Key::Escape);
    assert!(!shows(&h, "Any text"), "the menu closes");
    let open: Vec<String> = dialogs(&h).iter().map(name).collect();
    assert_eq!(open, ["Edit command"], "the sheet stays");
    assert!(opener(&h, kind).is_focused(), "{}", focused_name(&h));
}

#[test]
fn tab_never_leaves_a_menu_open_behind_it() {
    for (opener, _, last) in MENUS {
        let mut h = app(FakeBackend::seeded());
        open(&mut h, opener);
        for _ in 0..8 {
            press(&mut h, Key::Tab);
            let f = focused(&h).expect("Tab lands somewhere");
            let open = shows(&h, last);
            let on = focused_name(&h);
            assert!(
                inside(&f, Role::Menu) || !open,
                "{opener}: on {on} with the menu open"
            );
        }
    }
}

#[test]
fn a_menu_is_a_menu_of_items_named_after_what_opens_it() {
    for (opener, first, _) in MENUS {
        let mut h = app(FakeBackend::seeded());
        let closed = self::opener(&h, opener);
        assert_eq!(
            closed.accesskit_node().data().has_popup(),
            Some(HasPopup::Menu)
        );
        assert_eq!(closed.accesskit_node().data().is_expanded(), Some(false));
        open(&mut h, opener);
        let node = self::opener(&h, opener);
        assert_eq!(
            node.accesskit_node().data().is_expanded(),
            Some(true),
            "{opener}"
        );
        let menu = h.get_by_role(Role::Menu);
        assert_eq!(menu.accesskit_node().label().as_deref(), Some(opener));
        let item = h.get_by_label(first).accesskit_node().role();
        let item_roles = [Role::MenuItem, Role::MenuItemRadio];
        assert!(item_roles.contains(&item), "{opener}: {first} is {item:?}");
    }
}

#[test]
fn a_list_to_choose_one_from_says_which_is_chosen() {
    let mut h = app(FakeBackend::seeded());
    open(&mut h, "Sort");
    let radios = h.get_all_by_role(Role::MenuItemRadio).count();
    assert_eq!(radios, 4);
}

#[test]
fn nothing_that_takes_the_keyboard_is_without_a_role_and_a_name() {
    for (opener, _, _) in MENUS {
        let mut h = app(FakeBackend::seeded());
        open(&mut h, opener);
        for n in nodes(&h).iter().filter(|n| takes_focus(n)) {
            let (role, name) = (n.accesskit_node().role(), crate::ui_support::a11y::name(n));
            assert!(
                role != Role::Unknown && !name.is_empty(),
                "{opener}: {role:?} {name:?}"
            );
        }
    }
}
