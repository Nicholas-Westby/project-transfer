//! The arrow keys keep the keyboard in a group of choices: the theme
//! cards, a row of choices, radio buttons. Each arrow moves it to the
//! nearest one that way, and at the group's edge it does nothing: Tab is
//! the way out. A menu keeps it too, or gives it back to its button.

use crate::ui_support::a11y::{focused, inside, name, nodes, takes_focus};
use crate::ui_support::typed::{typed, with_release};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, with_drawings};
use egui::accesskit::Role;
use egui::{Key, Rect};
use egui_kittest::Harness;
use egui_kittest::Node;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::model::{Os, SharedCommand, ThemeChoice};
use project_transfer::ui::App;
use std::sync::Arc;

type H = Harness<'static, App>;

const ARROWS: [Key; 4] = [
    Key::ArrowUp,
    Key::ArrowDown,
    Key::ArrowLeft,
    Key::ArrowRight,
];

/// One of a group: its node's id, written out, as kittest names no
/// type for it.
struct Member {
    id: String,
    rect: Rect,
    name: String,
}

fn app(fake: Arc<FakeBackend>) -> H {
    let mut h = build(fake, Box::new(NoPicker), SIZE, 1.0, false);
    h.run_ok();
    h
}

fn click(h: &mut H, label: &str) {
    h.get_by_label(label).click_accesskit();
    h.run_ok();
}

fn member(n: &Node<'_>) -> Member {
    Member {
        id: format!("{:?}", n.accesskit_node().id()),
        rect: n.rect(),
        name: name(n),
    }
}

/// The controls named `names`, in that order.
fn named(h: &H, names: &[&str]) -> Vec<Member> {
    let one = |want: &&str| {
        let found = h.query_all_by_label(want).find(takes_focus);
        member(&found.unwrap_or_else(|| panic!("nothing to focus named {want}")))
    };
    names.iter().map(one).collect()
}

/// The controls that take the keyboard and are `like` this, in reading
/// order. One that is off takes it from no key.
fn all(h: &H, like: impl Fn(&Node<'_>) -> bool) -> Vec<Member> {
    let on = |n: &Node<'_>| takes_focus(n) && !n.accesskit_node().is_disabled();
    let found = nodes(h).into_iter().filter(|n| on(n) && like(n));
    found.map(|n| member(&n)).collect()
}

fn radios(n: &Node<'_>) -> bool {
    n.accesskit_node().role() == Role::RadioButton
}

/// Where `key` may take the keyboard from `m`: the nearest one that way,
/// along its row for Left and Right and on the nearest row for Up and
/// Down, or `m` itself where there is none.
fn allowed(group: &[Member], m: &Member, key: Key) -> Vec<String> {
    let r = m.rect;
    let along = |o: &Rect| r.y_range().contains(o.center().y);
    let gap = |o: &Rect| match key {
        Key::ArrowUp => r.top() - o.bottom(),
        Key::ArrowDown => o.top() - r.bottom(),
        Key::ArrowLeft => r.left() - o.right(),
        _ => o.left() - r.right(),
    };
    let across = matches!(key, Key::ArrowLeft | Key::ArrowRight);
    let that_way: Vec<&Member> = group
        .iter()
        .filter(|o| o.id != m.id && gap(&o.rect) >= -0.5 && (!across || along(&o.rect)))
        .collect();
    let nearest = that_way
        .iter()
        .min_by(|a, b| gap(&a.rect).total_cmp(&gap(&b.rect)));
    let Some(nearest) = nearest else {
        return vec![m.id.clone()];
    };
    if across {
        return vec![nearest.id.clone()];
    }
    let row = nearest.rect.y_range();
    let on_row = |o: &&&Member| o.rect.top() <= row.max && row.min <= o.rect.bottom();
    that_way
        .iter()
        .filter(on_row)
        .map(|o| o.id.clone())
        .collect()
}

/// Fails unless every arrow from every one of `group` keeps the keyboard
/// in it, where `allowed` says.
fn keeps(h: &mut H, what: &str, group: &[Member]) {
    assert!(group.len() > 1, "{what}: {} found", group.len());
    for m in group {
        for key in ARROWS {
            h.get_by(|n| format!("{:?}", n.id()) == m.id).focus();
            h.run_ok();
            h.key_press(key);
            h.run_ok();
            let now = focused(h).map(|n| (format!("{:?}", n.accesskit_node().id()), name(&n)));
            let ok = allowed(group, m, key);
            let kept = now.as_ref().is_some_and(|(id, _)| ok.contains(id));
            let want: Vec<&str> = group
                .iter()
                .filter(|o| ok.contains(&o.id))
                .map(|o| o.name.as_str())
                .collect();
            assert!(
                kept,
                "{what}: {key:?} from {} went to {:?}, not {want:?}",
                m.name,
                now.map(|(_, n)| n)
            );
        }
    }
}

#[test]
fn the_arrows_stay_among_the_theme_cards() {
    let mut h = app(FakeBackend::seeded());
    click(&mut h, "Settings");
    let cards = all(&h, |n| radios(n) && inside(n, Role::RadioGroup));
    assert_eq!(cards.len(), ThemeChoice::ALL.len());
    // Up from the first row and Down from the last left the grid.
    keeps(&mut h, "theme cards", &cards);
}

#[test]
fn the_arrows_stay_in_each_row_of_choices_in_settings() {
    let mut h = app(FakeBackend::seeded());
    click(&mut h, "Settings");
    let rows: [(&str, &[&str]); 3] = [
        ("text size", &["100%", "125%", "150%", "200%"]),
        (
            "list width",
            &["Small", "Medium", "Fit content", "Resizable"],
        ),
        ("checks", &["5 min", "15 min", "30 min", "1 hour"]),
    ];
    for (what, names) in rows {
        let row = named(&h, names);
        keeps(&mut h, what, &row);
    }
}

#[test]
fn the_arrows_stay_among_help_topics_and_kinds_of_command() {
    let mut h = app(FakeBackend::seeded());
    click(&mut h, "Help");
    let topics = named(
        &h,
        &[
            "Control API",
            "Keyboard, screen readers and text size",
            "Project guide",
            "Tours",
        ],
    );
    keeps(&mut h, "help topics", &topics);
    let fake = FakeBackend::seeded();
    fake.update(|s| s.shared_commands = vec![shared(40, "Release"), shared(41, "Lint")]);
    let mut h = app(fake);
    click(&mut h, "Add command");
    let kinds = named(
        &h,
        &[
            "New command",
            "Shared commands",
            "Built-in commands",
            "Chain",
        ],
    );
    keeps(&mut h, "kinds of command", &kinds);
    click(&mut h, "Built-in commands");
    let built_in = named(
        &h,
        &[
            "Pull files",
            "Push files",
            "Transfer status",
            "Compare project",
            "Continuous push",
            "Continuous pull",
            "Environment",
            "Backup",
            "Restore",
        ],
    );
    keeps(&mut h, "built-in commands", &built_in);
}

/// A menu is egui's to steer: Up and Down go round it, and Left goes back
/// to its button, which keeps it open.
#[test]
fn the_arrows_stay_in_a_menu_or_go_back_to_its_button() {
    let menus = [
        "Desktop Swift Heron, choose a computer",
        "Sort",
        "More for app",
    ];
    for opener in menus {
        let mut h = app(FakeBackend::seeded());
        open(&mut h, opener);
        let items = all(&h, |n| inside(n, Role::Menu));
        assert!(items.len() > 1, "{opener}");
        for m in &items {
            for key in ARROWS {
                h.get_by(|n| format!("{:?}", n.id()) == m.id).focus();
                h.run_ok();
                h.key_press(key);
                h.run_ok();
                let now = focused(&h).expect("the keyboard is somewhere");
                let on_button = name(&now) == opener && !inside(&now, Role::Menu);
                let in_menu = inside(&now, Role::Menu);
                assert!(
                    in_menu || (key == Key::ArrowLeft && on_button),
                    "{opener}: {key:?} from {} went to {}",
                    m.name,
                    name(&now)
                );
            }
        }
    }
}

/// Opens a menu as the keyboard does, which puts it on the first item.
fn open(h: &mut H, opener: &str) {
    let id = h
        .get_by(|n| n.role() != Role::Menu && n.label().as_deref() == Some(opener))
        .accesskit_node()
        .id();
    h.get_by(|n| n.id() == id).focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
}

#[test]
fn the_arrows_stay_among_radio_buttons() {
    let line = "./deploy.sh \"$INPUT_DRY_RUN\"";
    let (fake, _) = with_release(line, vec![typed("INPUT_DRY_RUN", "boolean")]);
    let mut h = app(fake);
    click(&mut h, "Run Release");
    let both = all(&h, radios);
    keeps(&mut h, "true or false", &both);

    let fake = FakeBackend::seeded();
    fake.update(with_drawings);
    let mut h = app(fake);
    crate::ui_support::a11y::line(&h, "exports/2026/plot-01.svg").hover();
    h.run_ok();
    click(&mut h, "Ignore exports/2026/plot-01.svg in app…");
    let patterns = all(&h, radios);
    keeps(&mut h, "patterns to ignore", &patterns);

    let fake = FakeBackend::seeded();
    fake.update(|s| s.shared_commands = vec![shared(40, "Release"), shared(41, "Lint")]);
    let mut h = app(fake);
    click(&mut h, "Add command");
    click(&mut h, "Shared commands");
    // A row's Edit and Delete are on its line, and in the group.
    let list = named(
        &h,
        &[
            "Release",
            "Edit shared command Release",
            "Delete shared command Release",
            "Lint",
            "Edit shared command Lint",
            "Delete shared command Lint",
        ],
    );
    keeps(&mut h, "shared commands", &list);
    let how = named(&h, &["Linked", "Separate"]);
    keeps(&mut h, "linked or separate", &how);
}

fn shared(id: u128, label: &str) -> SharedCommand {
    SharedCommand {
        local: None,
        id: uuid::Uuid::from_u128(id),
        label: label.into(),
        line: format!("./{}.sh", label.to_lowercase()),
        description: String::new(),
        input_types: Vec::new(),
        created_on: Os::MacOs,
        updated_at_ms: 1,
        deleted: false,
    }
}
