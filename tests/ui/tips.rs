//! What a tooltip explains reaches the keyboard and a screen reader too: a
//! control's help is its description and shows while it has the keyboard; a
//! control that is off says why in words; a badge opens its meaning; a cut
//! path keeps its whole text.

use super::compact_reveal::click_at;
use crate::ui_support::a11y::{focused_name, name, nodes, takes_focus};
use crate::ui_support::remote::offered;
use crate::ui_support::shots::home::listed;
use crate::ui_support::typed::{typed, with_release};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, SMALLEST, build, buttons, ui_harness};
use egui::accesskit::Role;
use egui::{Frame, Key, Rect, pos2, vec2};
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::input_types::InputType;
use project_transfer::ui::Backend;

#[test]
fn sync_says_what_it_does_to_a_screen_reader_and_with_the_keyboard_on_it() {
    let mut h = ui_harness(FakeBackend::seeded());
    let sync = h.get_by_role_and_label(Role::Button, "Sync with Desktop Swift Heron");
    let said = sync.accesskit_node().description().unwrap_or_default();
    assert!(said.starts_with("Pushes or pulls"), "{said:?}");
    sync.focus();
    h.run();
    h.get_by_label_contains("whichever way has more files with newer changes");
}

/// It lies over what stands under its control, such as the next project.
/// egui lets a click through a tip that shows under the pointer.
#[test]
fn a_click_goes_through_a_tip_that_shows_for_the_keyboard() {
    let fake = listed(0);
    let second = Backend::snapshot(&*fake).projects[1].id;
    let mut h = ui_harness(fake);
    h.get_by_label_contains("garden-planner. ").focus();
    h.run_ok();
    let next = h.get_by_label_contains("tide-tables. ").rect().center();
    let mut words = h.query_all_by_role(Role::Label);
    assert!(words.any(|n| n.rect().contains(next)), "no tip lies there");
    drop(words);
    h.hover_at(next);
    h.run_ok();
    click_at(&mut h, next);
    h.run_ok();
    assert_eq!(h.state().view.selected, Some(second));
}

#[test]
fn the_primary_badge_opens_what_it_means() {
    let mut h = ui_harness(FakeBackend::seeded());
    let badge = h.get_by_role_and_label(Role::Button, "Primary");
    let said = badge.accesskit_node().description().unwrap_or_default();
    assert_eq!(said, "Commands run in the primary folder.");
    badge.click();
    h.run();
    h.get_by_label("Commands run in the primary folder.");
}

#[test]
fn a_command_that_cannot_run_says_why_in_words() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        offered(s, "./token.sh");
        s.peers[0].online = false;
    });
    let h = build(fake, Box::new(NoPicker), [1100.0, 1040.0], 1.0, false);
    let run = h.get_by_role_and_label(Role::Button, "Run API token");
    let said = run.accesskit_node().description().unwrap_or_default();
    assert_eq!(said, "Desktop Swift Heron is offline.");
    assert!(
        h.query_all_by_label("Desktop Swift Heron is offline.")
            .any(|n| n.accesskit_node().role() == Role::Label),
        "the reason is on screen in words"
    );
}

#[test]
fn a_cut_path_keeps_its_whole_text() {
    let h = build(
        FakeBackend::seeded(),
        Box::new(NoPicker),
        SMALLEST,
        1.0,
        false,
    );
    h.get_by_label("/Users/jdoe/Dev/garden-planner/plant-data");
}

/// With its text at 200 percent, the smallest window is narrower than egui
/// lets a tip be.
#[test]
fn every_tip_stays_inside_a_window_narrower_than_tips_are_wide() {
    let fake = FakeBackend::seeded();
    fake.update(|s| offered(s, "./token.sh"));
    let mut h = build(fake, Box::new(NoPicker), [450.0, 300.0], 1.0, false);
    // One whose words the window has beside it anyway would be counted twice.
    let unseen = |said: &String| h.query_by_label(said).is_none();
    let explained: Vec<_> = nodes(&h)
        .iter()
        .filter(|n| takes_focus(n))
        .filter_map(|n| Some((name(n), n.accesskit_node().description()?)))
        .filter(|(_, said)| unseen(said))
        .collect();
    let around = Frame::popup(&h.ctx.global_style()).total_margin();
    // egui rounds a tip's place to whole pixels.
    let screen = h.ctx.content_rect().expand(0.5);
    let (mut shown, mut out) = (0, Vec::new());
    for (of, said) in explained {
        for pointer in [false, true] {
            let Some(control) = h.query_all_by_label(&of).find(takes_focus) else {
                continue;
            };
            control.focus();
            h.run_ok();
            if pointer {
                // Where the keyboard's arrival has scrolled it into sight.
                h.query_all_by_label(&of).find(takes_focus).unwrap().hover();
                h.run_steps(60);
            }
            for tip in h.query_all_by_label(&said) {
                shown += 1;
                if !screen.contains_rect(tip.rect() + around) {
                    let at = tip.rect();
                    out.push(format!(
                        "{of:.30}, by pointer {pointer}: {said:.40} at {at}"
                    ));
                }
            }
        }
    }
    assert!(shown >= 20, "only {shown}");
    assert!(out.is_empty(), "{} cut off:\n{}", out.len(), out.join("\n"));
}

/// Opens the menu of types on an input that takes a whole number and goes
/// on to the type after that, with the keys or the `pointer`. Says what that
/// one's rule is, where the menu's items are and where the rule shows, if it
/// does.
fn types(size: [f32; 2], pointer: bool) -> (String, Vec<Rect>, Option<Rect>) {
    let (fake, _) = with_release("echo $INPUT_COUNT", vec![typed("INPUT_COUNT", "integer")]);
    let mut h = build(fake, Box::new(NoPicker), size, 1.0, false);
    buttons(&h, "Edit").last().unwrap().click_accesskit();
    h.run();
    h.get_by_label("Type of Count: Whole number").focus();
    h.run();
    h.key_press(Key::Enter);
    h.run();
    if pointer {
        h.get_by_role_and_label(Role::MenuItemRadio, "Number")
            .hover();
        // It shows once the pointer has rested there, and the one for the
        // type with the keyboard no longer does.
        h.run_steps(60);
        let other = InputType::builtin("integer").described().replace('`', "");
        assert!(h.query_by_label(&other).is_none(), "{size:?}: both show");
    } else {
        h.key_press(Key::ArrowDown);
        h.run();
        assert_eq!(focused_name(&h), "Number");
    }
    let rule = InputType::builtin("number").described().replace('`', "");
    let item = h.get_by_role_and_label(Role::MenuItemRadio, "Number");
    assert_eq!(item.accesskit_node().description(), Some(rule.clone()));
    let items = h.query_all_by_role(Role::MenuItemRadio);
    let items = items.map(|n| n.rect()).collect();
    let shown = h.query_by_label(&rule).map(|n| n.rect());
    (rule, items, shown)
}

/// Under its item it would lie over the types to go to next.
#[test]
fn a_type_in_the_menu_is_explained_beside_it() {
    // The smallest window comes last, at 150% and 160% text.
    let small = [[600.0, 400.0], [562.5, 375.0]];
    let sizes = [SIZE, [900.0, 600.0]].into_iter().chain(small);
    for (size, pointer) in sizes.flat_map(|s| [(s, false), (s, true)]) {
        let (rule, items, shown) = types(size, pointer);
        let at = shown.unwrap_or_else(|| panic!("no {rule:?} at {size:?}, {pointer}"));
        let window = Rect::from_min_size(pos2(0.0, 0.0), vec2(size[0], size[1]));
        assert!(window.contains_rect(at), "{at:?} in {size:?}");
        let over = items.iter().filter(|i| i.intersects(at)).count();
        assert_eq!(over, 0, "{at:?} lies over types at {size:?}, {pointer}");
    }
    // No room on either side: it is read once the type is chosen, and under
    // the pointer, which leaves it to go on.
    assert_eq!(types([450.0, 300.0], false).2, None);
    assert!(types([450.0, 300.0], true).2.is_some());
}
