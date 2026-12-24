//! Settings hide the tours: nothing offers one then, and the window is laid
//! out as if no button of theirs had ever been there.

use super::tours::click;
use crate::ui_support::a11y::{focused_name, name as name_of, nodes};
use crate::ui_support::tours::{ALL, backend, host};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, SMALLEST, build, ui_harness};
use egui::Key;
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use std::sync::Arc;

type H = Harness<'static, App>;

const BOX: &str = "Show tours";

fn hidden(fake: Arc<FakeBackend>) -> Arc<FakeBackend> {
    fake.update(|s| s.me.hide_tours = true);
    fake
}

/// What is there to start a tour with, or to find one.
fn offers(h: &H) -> Vec<String> {
    let all = nodes(h).iter().map(name_of).collect::<Vec<_>>();
    let of_a_tour = |n: &String| n.starts_with("Tour") || n.starts_with("Start the tour");
    all.into_iter().filter(of_a_tour).collect()
}

#[test]
fn advanced_settings_hide_the_tours_and_bring_them_back() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    for on in [false, true] {
        // Its hint, which shows while it has the keyboard, says the same.
        h.get_by_role_and_label(Role::Button, "Settings").focus();
        h.run_steps(2);
        h.key_press(Key::Enter);
        h.run_steps(5);
        click(&mut h, "Advanced");
        let tick = h.get_by_role_and_label(Role::CheckBox, BOX);
        let was = Toggled::from(!on);
        assert_eq!(tick.accesskit_node().toggled(), Some(was));
        click(&mut h, BOX);
        click(&mut h, "Save settings");
        assert_eq!(fake.actions().last(), Some(&Action::SetTours(on)));
        fake.update(|s| s.me.hide_tours = !on);
        h.run_ok();
        assert_eq!(!offers(&h).is_empty(), on);
        assert_eq!(focused_name(&h), "Settings");
    }
    // Saved untouched, it is left as it is.
    h.key_press(Key::Enter);
    h.run_steps(5);
    click(&mut h, "Save settings");
    assert_eq!(fake.actions().len(), 2, "{:?}", fake.actions());
}

#[test]
fn nothing_offers_a_tour_while_they_are_hidden() {
    for size in [SIZE, SMALLEST, [450., 300.]] {
        for (name, _) in ALL {
            let fake = hidden(backend(name));
            let mut h = build(fake.clone(), Box::new(NoPicker), size, 1., false);
            host(&mut h, name);
            assert!(
                offers(&h).is_empty(),
                "{name} at {size:?}: {:?}",
                offers(&h)
            );
            fake.update(|s| s.me.hide_tours = false);
            h.run_ok();
            // The two buttons of this sheet take the whole of a narrow row.
            let shows = (name, size) != ("Preview", [450., 300.]);
            let offer = format!("Tour · {name}");
            assert_eq!(offers(&h).contains(&offer), shows, "{name} at {size:?}");
        }
    }
}

#[test]
fn help_leaves_the_tours_out_and_says_how_to_get_them_back() {
    let fake = hidden(FakeBackend::seeded());
    let mut h = ui_harness(fake.clone());
    let back = "tick Show tours in Settings → Advanced";
    click(&mut h, "Help");
    assert!(offers(&h).is_empty(), "{:?}", offers(&h));
    click(&mut h, "Project guide");
    h.get_by_label_contains(back);
    assert!(h.query_by_label_contains("Choose Tour beside").is_none());
    super::chains::enter(&mut h, "Search help", "walkthrough");
    h.get_by_label_contains(back);
    fake.update(|s| s.me.hide_tours = false);
    h.run_ok();
    h.get_by_role_and_label(Role::Button, "Tours");
    h.get_by_label_contains("Choose Tour beside a heading");
    h.get_by_label_contains("untick Show tours in Settings → Advanced");
}

/// A row with a Tour button is as tall as the button, and in a narrow window
/// the one under the transfer buttons has a line of its own.
#[test]
fn what_stood_round_a_tour_button_closes_up() {
    let mut open = Vec::new();
    for size in [SIZE, SMALLEST, [450., 300.]] {
        let fake = backend("Commands");
        let mut h = build(fake.clone(), Box::new(NoPicker), size, 1., false);
        h.run_ok();
        let narrow = size[0] < 500.;
        // Each heading with a row to itself, and what is under it.
        let headings = [("Folders", "Here"), ("Commands", "Organize")];
        let headings = &headings[..if narrow { 2 } else { 1 }];
        let rect = |h: &H, of: &str| h.get_by_label(of).rect();
        let under = |h: &H, (heading, next)| rect(h, next).top() - rect(h, heading).bottom();
        let more = headings.iter().map(|&(heading, next)| {
            let button = rect(&h, &format!("Tour · {heading}")).height();
            let more = (button - rect(&h, heading).height()) / 2.;
            assert!(more > 2., "{heading} at {size:?}: {more}");
            under(&h, (heading, next)) - more
        });
        let wanted: Vec<_> = more.collect();
        fake.update(|s| s.me.hide_tours = true);
        h.run_ok();
        for (&(heading, next), wanted) in headings.iter().zip(wanted) {
            let is = under(&h, (heading, next));
            if (is - wanted).abs() > 0.6 {
                open.push(format!("{heading} at {size:?}: {is}, not {wanted}"));
            }
        }
        let note = "Includes ignored folders such as node_modules, next transfer only.";
        let [tick, note] = ["Send everything", note].map(|of| rect(&h, of).bottom());
        let is = rect(&h, "Sync details with Desktop Swift Heron").top() - tick.max(note);
        let wanted = 8. + h.ctx.global_style().spacing.item_spacing.y;
        if (is - wanted).abs() > 0.6 {
            open.push(format!("Send everything at {size:?}: {is}, not {wanted}"));
        }
    }
    assert!(open.is_empty(), "{open:#?}");
}

/// The heading and its two buttons need less than with a Tour button between
/// them, and go on two lines only where they need more than there is.
#[test]
fn the_commands_heading_breaks_only_where_its_own_buttons_have_no_room() {
    for theme in ThemeChoice::ALL {
        let fake = hidden(backend("Commands"));
        fake.update(|s| s.me.theme = theme);
        let mut h = build(fake, Box::new(NoPicker), [680., 480.], 1., false);
        for wide in [700., 680., 660., 640., 620., 600., 580.] {
            h.set_size([wide, 480.].into());
            h.run_ok();
            let rect = |of: &str| h.get_by_label(of).rect();
            let heading = h.get_by_role_and_label(Role::Heading, "Commands").rect();
            let (first, last) = (rect("Organize"), rect("Add command"));
            let on_one = first.top() < heading.bottom();
            assert!(on_one || wide < 640., "{theme:?} at {wide}: two lines");
            let edge = rect("Description").right();
            assert!(last.right() <= edge + 1., "{theme:?} at {wide}: {last}");
            assert!(
                !on_one || first.left() > heading.right() + 8.,
                "{theme:?} at {wide}: {heading} and {first}"
            );
        }
    }
}
