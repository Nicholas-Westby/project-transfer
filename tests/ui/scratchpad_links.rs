//! The links in a note, under its text: each opens the address it shows,
//! once it is clicked and not before.

use super::chains::{click, enter};
use super::scratchpad_size::double_click;
use crate::ui_support::drawn::lines;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, SMALLEST, build};
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, OutputCommand};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::scratchpad::{Entry, Note};
use project_transfer::ui::App;

pub type H = Harness<'static, App>;

/// The scratchpad open on a note of `text` that another computer sent.
pub fn open(size: [f32; 2], text: &str) -> H {
    let f = FakeBackend::seeded();
    f.update(|s| {
        s.scratchpad = vec![Entry {
            id: uuid::Uuid::from_u128(20),
            from: Some(s.peers[0].peer.id),
            sender: Some(s.peers[0].peer.name.clone()),
            at_ms: 0,
            files: vec![],
            note: Note {
                name: "Seeds".into(),
                text: text.into(),
            },
        }]
        .into();
    });
    let mut h = build(f, Box::new(NoPicker), size, 1.0, false);
    h.get_by_label("Scratchpad (1)").click_accesskit();
    let early = opened(&mut h);
    assert!(early.is_empty(), "opened by itself: {early:?}");
    h
}

/// The addresses handed to the browser in the last frame.
fn handed(h: &H) -> Vec<String> {
    let commands = h.output().platform_output.commands.iter();
    let urls = commands.filter_map(|c| match c {
        OutputCommand::OpenUrl(open) => Some(open.url.clone()),
        _ => None,
    });
    urls.collect()
}

/// The addresses handed to the browser over the next few frames.
pub fn opened(h: &mut H) -> Vec<String> {
    let mut all = Vec::new();
    for _ in 0..6 {
        h.step();
        all.extend(handed(h));
    }
    all
}

/// The lines the link that holds `part` shows in.
pub fn shown(h: &H, role: Role, part: &str) -> Vec<String> {
    let mut of = h.get_all_by_role(role);
    let link = of.find(|n| n.accesskit_node().label().is_some_and(|l| l.contains(part)));
    lines(
        h,
        link.unwrap_or_else(|| panic!("no link with {part}")).rect(),
    )
}

/// The names of the links the sheet lists.
pub fn listed(h: &H) -> Vec<String> {
    let links = h.get_all_by_role(Role::Link);
    links.filter_map(|n| n.accesskit_node().label()).collect()
}

#[test]
fn a_click_on_a_link_opens_the_address_it_shows() {
    let text = "Seeds: https://seeds.example/tomato (cheap), beds: http://nas:8080/beds.";
    let mut h = open(SIZE, text);
    let want = ["https://seeds.example/tomato", "http://nas:8080/beds"];
    assert_eq!(listed(&h), want);
    h.get_by_label(want[1]).click();
    assert_eq!(opened(&mut h), [want[1]]);
    assert_eq!(opened(&mut h), Vec::<String>::new(), "once a click");
}

#[test]
fn the_keyboard_reaches_a_link_from_the_text_and_opens_it() {
    let mut h = open(SIZE, "https://seeds.example/tomato");
    h.get_by_role_and_label(Role::TextInput, "Note text")
        .focus();
    h.run_ok();
    h.key_press(Key::Tab);
    h.run_ok();
    let link = h.get_by_role(Role::Link);
    assert!(link.accesskit_node().is_focused());
    for pressed in [true, false] {
        h.input_mut().events.push(Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        });
    }
    assert_eq!(opened(&mut h), ["https://seeds.example/tomato"]);
}

#[test]
fn the_list_follows_the_text_as_it_is_edited() {
    let mut h = open(SIZE, "Seeds");
    assert!(h.query_by_role(Role::Link).is_none());
    enter(&mut h, "Note text", "https://seeds.example/tomato");
    assert_eq!(listed(&h), ["https://seeds.example/tomato"]);
    enter(&mut h, "Note text", "Seeds, no link");
    assert!(h.query_by_role(Role::Link).is_none());
}

/// What tells two addresses apart is mostly at their end.
#[test]
fn a_long_address_is_cut_in_the_middle_of_its_path_and_whole_on_hover() {
    let long = format!("https://seeds.example/{}", "tomato/".repeat(60));
    let mut h = open(SIZE, &long);
    assert_eq!(
        listed(&h),
        [long.as_str()],
        "a screen reader hears all of it"
    );
    let [line] = &shown(&h, Role::Link, "seeds.example")[..] else {
        panic!("more than a line")
    };
    let (start, end) = line.split_once('…').expect("a cut");
    assert!(start.starts_with("https://seeds.example/tomato/"), "{line}");
    assert!(long.ends_with(end) && end.len() > start.len(), "{line}");
    let link = h.get_by_role(Role::Link).rect();
    assert!(link.right() <= SIZE[0] - 48.0, "{link:?}");
    h.get_by_role(Role::Link).hover();
    h.run_ok();
    let told = h.get_by_role(Role::Link).accesskit_node().description();
    assert!(told.is_some_and(|t| t.contains(&long)));
}

/// A host made long pushes its end, which says whose it is, out of sight.
#[test]
fn a_long_host_shows_whole_in_the_lines_it_needs() {
    let host = format!("{}other.example", "bank.example.".repeat(18));
    let long = format!("https://{host}/{}", "x/".repeat(400));
    let h = open(SIZE, &long);
    let whole = |h: &H, role, most: usize| {
        let lines = shown(h, role, "other.example");
        assert!(lines.len() <= most, "{lines:?}");
        assert!(
            lines.concat().starts_with(&format!("https://{host}")),
            "{lines:?}"
        );
    };
    whole(&h, Role::Link, 2);
    // Where there is one line for links, it is in the list.
    let mut h = open(SMALLEST, &long);
    assert!(h.query_by_role(Role::Link).is_none());
    click(&mut h, "All links (1)");
    whole(&h, Role::MenuItem, 5);
}

#[test]
fn a_double_click_opens_a_link_once() {
    let mut h = open(SIZE, "https://seeds.example/tomato");
    let at = h.get_by_role(Role::Link).rect().center();
    let mut all = Vec::new();
    double_click(&mut h, at, |h| all.extend(handed(h)));
    assert_eq!(all, ["https://seeds.example/tomato"]);
}

#[test]
fn a_letter_that_could_pass_for_another_shows_as_its_code() {
    let h = open(SIZE, "https://\u{440}\u{430}ypal.example/login");
    let marked = "https://‹U+0440›‹U+0430›ypal.example/login";
    assert_eq!(listed(&h), [marked]);
    assert_eq!(shown(&h, Role::Link, "ypal"), [marked]);
}

/// Held down, Enter comes again and again, and each would open a tab.
#[test]
fn enter_held_on_a_link_opens_it_once() {
    let mut h = open(SIZE, "https://seeds.example/tomato");
    h.get_by_role(Role::Link).focus();
    h.run_ok();
    let mut all = Vec::new();
    for repeat in [false, true, true, true] {
        h.input_mut().events.push(Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: Modifiers::NONE,
        });
        h.step();
        all.extend(handed(&h));
    }
    assert_eq!(all, ["https://seeds.example/tomato"]);
}
