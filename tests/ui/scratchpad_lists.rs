//! The scratchpad's lists, of every link in a note and of every note: they
//! take the room the window has, and tell what is in them apart.

use super::chains::click;
use super::scratchpad_links::{H, listed, open, opened, shown};
use crate::ui_support::drawn::lines;
use crate::ui_support::{FakeBackend, NoPicker, SIZE, SMALLEST, build};
use egui::accesskit::Role;
use egui::{Pos2, Rect};
use egui_kittest::kittest::Queryable;
use project_transfer::scratchpad::{Entry, Note};

fn twelve() -> String {
    let each = |n| format!("Bed {n}: https://beds.example/{n}\n");
    (1..=12).map(each).collect()
}

#[test]
fn more_links_than_there_is_room_for_are_in_a_list() {
    let mut h = open(SIZE, &twelve());
    assert_eq!(
        listed(&h),
        ["https://beds.example/1", "https://beds.example/2"]
    );
    click(&mut h, "All links (12)");
    let all = h.get_all_by_role(Role::MenuItem).count();
    assert_eq!(all, 12);
    let last = "https://beds.example/12";
    h.get_by_role_and_label(Role::MenuItem, last)
        .click_accesskit();
    assert_eq!(opened(&mut h), [last]);
    assert!(h.query_by_role(Role::MenuItem).is_none(), "the list closes");
    // A smaller window keeps its room for the text.
    let h = open(SMALLEST, &twelve());
    assert!(h.query_by_role(Role::Link).is_none());
    h.get_by_label("All links (12)");
    let h = open(SMALLEST, "https://beds.example/1");
    assert_eq!(listed(&h), ["https://beds.example/1"]);
}

/// A window too low for a line of links, as with larger text in the smallest
/// one: they are in the list, which opens in sight.
#[test]
fn in_a_low_window_every_link_is_in_the_list_beside_the_buttons() {
    let size = [600.0, 400.0];
    let window = Rect::from_min_size(Pos2::ZERO, size.into());
    for links in [1, 12] {
        let each = |n| format!("Bed {n}: https://beds.example/{n}\n");
        let mut h = open(size, &(1..=links).map(each).collect::<String>());
        assert!(h.query_by_role(Role::Link).is_none(), "{links}");
        let all = format!("All links ({links})");
        let beside = h.get_by_label("Clear note").rect();
        assert_eq!(h.get_by_label(&all).rect().center().y, beside.center().y);
        click(&mut h, &all);
        let first = "https://beds.example/1";
        let item = h.get_by_role_and_label(Role::MenuItem, first).rect();
        assert!(window.contains_rect(item), "{links}: {item:?}");
        h.get_by_role_and_label(Role::MenuItem, first).click();
        assert_eq!(opened(&mut h), [first]);
    }
}

/// Twelve addresses that differ only near their end, `long` characters
/// before that.
fn alike(long: usize) -> Vec<String> {
    let path = "orchard-shop-frontend/".repeat(long / 22);
    let each = |n| format!("https://git.example/{path}pull/12{n:02}/files");
    (1..=12).map(each).collect()
}

#[test]
fn the_list_tells_links_apart_that_start_alike() {
    // Whole where the window has the room, and with their ends where not.
    for (size, long) in [
        (SIZE, 44),
        (SIZE, 440),
        (SMALLEST, 440),
        ([600.0, 400.0], 88),
    ] {
        let mut h = open(size, &alike(long).join("\n"));
        click(&mut h, "All links (12)");
        let mut told = Vec::new();
        for link in alike(long) {
            let item = h.get_by_role_and_label(Role::MenuItem, &link);
            item.scroll_to_me();
            h.run_ok();
            let [line] = &shown(&h, Role::MenuItem, &link[link.len() - 14..])[..] else {
                panic!("not one line at {size:?}")
            };
            match (size, long) {
                (SIZE, 44) => assert_eq!(*line, link),
                _ => {
                    let (start, end) = line.split_once('…').expect("a cut");
                    assert!(start.starts_with("https://git.example/"), "{line}");
                    assert!(link.ends_with(end), "{line}");
                }
            }
            told.push(line.clone());
        }
        told.dedup();
        assert_eq!(told.len(), 12, "{size:?}: {told:?}");
    }
}

#[test]
fn a_list_is_as_tall_as_the_window_lets_it_be() {
    let shows = |h: &H, role: Role, at: usize| {
        let all: Vec<_> = h.get_all_by_role(role).collect();
        let (first, last) = (all[0].rect(), all[at].rect());
        // Drawn, and not only there for a screen reader.
        let drawn = !lines(h, last).is_empty();
        assert!(
            drawn && first.top() > 0.0 && last.bottom() < SIZE[1],
            "{last:?}"
        );
    };
    let mut h = open(SIZE, &twelve());
    click(&mut h, "All links (12)");
    shows(&h, Role::MenuItem, 11);
    // As many notes as there can be.
    let f = FakeBackend::seeded();
    f.update(|s| {
        let note = |n| Entry {
            id: uuid::Uuid::from_u128(n),
            from: None,
            sender: None,
            at_ms: 0,
            files: vec![],
            note: Note {
                name: format!("Bed {n}"),
                text: "Seeds".into(),
            },
        };
        s.scratchpad = (1..=32).map(note).collect::<Vec<_>>().into();
    });
    let mut h = build(f, Box::new(NoPicker), SIZE, 1.0, false);
    click(&mut h, "Scratchpad (32)");
    click(&mut h, "Open note (32)");
    shows(&h, Role::MenuItemRadio, 13);
}

#[test]
fn a_note_with_hundreds_of_links_lists_the_first_hundred_and_says_so() {
    let each = |n| format!("https://beds.example/{n} ");
    let mut h = open(SIZE, &(1..=300).map(each).collect::<String>());
    click(&mut h, "All links (300)");
    assert_eq!(h.get_all_by_role(Role::MenuItem).count(), 100);
    h.get_by_label("Only the first 100 are listed.");
}
