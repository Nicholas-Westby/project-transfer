//! The bar over the window that says which continuous pushes and pulls are
//! on, and the sheet of all of them.

use super::chains::click;
use super::compact::H;
use super::continuous::{DOING, GARDEN, says, turned_off, window};
use super::run_times::next;
use crate::ui_support::FakeBackend;
use crate::ui_support::a11y::{dialogs, focused_name, name, nodes};
use crate::ui_support::continuous::{PULL, PUSH, pull, push, theirs, turn_on};
use crate::ui_support::remote::LAPTOP;
use egui::{Key, ViewportCommand, ViewportId};
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, Ongoing, UiState};
use project_transfer::model::groups::Group;
use project_transfer::model::{Direction, groups::Row};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[test]
fn the_bar_stops_ones_of_this_computer_and_of_others() {
    let (fake, mut h) = window(|s| {
        turn_on(s, push());
        let on = theirs(s, 1, Direction::Push);
        turn_on(s, on);
    });
    assert!(says(&h, "3 files in 2 pushes, last one 12 s ago"));
    click(&mut h, &format!("Stop: {DOING}"));
    click(
        &mut h,
        "Stop: Laptop Quiet Finch is pushing tide-tables here as it changes",
    );
    let theirs = Uuid::from_u128(301);
    assert_eq!(
        fake.actions(),
        [Action::StopCommand(PUSH), Action::StopTheirs(theirs)]
    );
}

/// Wherever its user is, and whichever computer the window works with.
#[test]
fn open_in_the_bar_goes_to_its_command() {
    let (fake, mut h) = window(|s| {
        turn_on(s, pull());
        // Folded in a group, and put away.
        let order = s.me.command_order.entry(GARDEN).or_default();
        order.groups = vec![Group {
            name: "Rare".into(),
            rows: vec![Row::Here(PULL)],
            folded: true,
            ..Group::default()
        }];
    });
    let row = "Stop Continuous pull from Laptop Quiet Finch";
    assert!(h.query_by_label(row).is_none(), "it is folded away");
    click(&mut h, "Home");
    let doing = "Pulling garden-planner from Laptop Quiet Finch as it changes";
    assert!(says(&h, doing));
    let open = format!("Open garden-planner: {doing}");
    click(&mut h, &open);
    assert_eq!(fake.actions(), [Action::SelectPeer(LAPTOP)]);
    assert_eq!(h.state().view.selected, Some(GARDEN));
    h.get_by_label(row);
    h.get_by_label("Hide output of Continuous pull from Laptop Quiet Finch");
    // The project's row gets the keyboard from a key alone: its tooltip
    // would lie over the page that a pointer opened.
    assert_eq!(focused_name(&h), "");
    click(&mut h, "Home");
    h.get_by_label(&open).focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    assert!(focused_name(&h).starts_with("garden-planner"));
}

/// Its time counts by the second for a minute, and nothing asks for more
/// frames than its words need.
#[test]
fn the_time_in_the_bar_goes_on_by_itself() {
    let with = |ago: u64| {
        let last = Instant::now().checked_sub(Duration::from_secs(ago));
        window(|s| {
            // Nothing else that counts.
            s.command_runs.clear();
            s.continuous.push(Ongoing {
                project: GARDEN,
                last,
                ..push()
            });
        })
    };
    let (_, mut h) = with(12);
    let wait = next(&mut h);
    assert!(wait <= Duration::from_millis(1_100), "{wait:?}");
    let (_, mut h) = with(130);
    assert!(says(&h, "last one 2 min ago"));
    let wait = next(&mut h);
    assert!(wait > Duration::from_secs(20), "{wait:?}");
    let (fake, mut h) = with(12);
    fake.update(|s| s.continuous[0].last = None);
    h.run_ok();
    let wait = next(&mut h);
    assert!(wait > Duration::from_secs(60), "{wait:?}");
}

/// The title names it for the taskbar, and is set once for each change.
#[test]
fn the_windows_title_says_that_one_is_on() {
    let (fake, mut h) = window(|_| {});
    let titles = |h: &mut H| {
        let mut all = Vec::new();
        for _ in 0..4 {
            h.step();
            let out = h.output().viewport_output.get(&ViewportId::ROOT);
            let asked = out.expect("the window's own output").commands.clone();
            all.extend(asked.into_iter().filter_map(|c| match c {
                ViewportCommand::Title(title) => Some(title),
                _ => None,
            }));
        }
        all
    };
    assert!(titles(&mut h).is_empty());
    fake.update(|s| turn_on(s, push()));
    let said = "Pushing garden-planner to Desktop Swift Heron · Project Transfer";
    assert_eq!(titles(&mut h), [said]);
    fake.update(|s| s.continuous[0].files += 1);
    assert!(titles(&mut h).is_empty());
    fake.update(turned_off);
    assert_eq!(titles(&mut h), ["Project Transfer"]);
}

/// `kept` and all that two computers can have on in two projects.
fn six(s: &mut UiState) {
    turn_on(s, push());
    turn_on(s, pull());
    for at in 0..2 {
        for direction in [Direction::Push, Direction::Pull] {
            let on = theirs(s, at, direction);
            turn_on(s, on);
        }
    }
    s.continuous[5].left = 2;
}

/// How many have a Stop, in the bar or the sheet over it.
fn stops(h: &H) -> usize {
    let all = nodes(h).into_iter().map(|n| name(&n));
    all.filter(|n| n.starts_with("Stop: ")).count()
}

/// More than there is room for are counted, and a sheet has all of them.
#[test]
fn a_bar_of_many_counts_the_rest_and_leads_to_all() {
    let (fake, mut h) = window(six);
    assert_eq!(stops(&h), 3);
    assert!(says(&h, "and 3 more · 1 needs a look"));
    click(&mut h, "Show all continuous transfers");
    assert_eq!(name(&dialogs(&h)[0]), "Continuous transfers");
    assert_eq!(stops(&h), 3 + 6);
    let last = "Laptop Quiet Finch is pulling tide-tables from here as it changes";
    assert!(says(&h, "2 files changed here, left alone"));
    click(&mut h, &format!("Stop: {last}"));
    let id = Uuid::from_u128(311);
    assert_eq!(fake.actions(), [Action::StopTheirs(id)]);
    assert_eq!(dialogs(&h).len(), 1, "the others are still to be seen");
    // Open goes to its project, which no sheet covers then.
    click(&mut h, &format!("Open tide-tables: {last}"));
    assert!(dialogs(&h).is_empty());
    assert_eq!(h.state().view.selected, Some(Uuid::from_u128(11)));
}

#[test]
fn the_sheet_of_all_ends_all_of_them_and_stays_open() {
    let (fake, mut h) = window(six);
    click(&mut h, "Show all continuous transfers");
    let all = "Stop all continuous transfers";
    h.get_by_label(all).focus();
    h.run_ok();
    h.key_press(Key::Enter);
    h.run_ok();
    let theirs = |n| Action::StopTheirs(Uuid::from_u128(n));
    let each = [
        Action::StopCommand(PUSH),
        Action::StopCommand(PULL),
        theirs(301),
        theirs(311),
    ];
    let ended = fake.actions();
    assert_eq!(ended.len(), 6);
    assert!(each.iter().all(|a| ended.contains(a)), "{ended:?}");
    fake.update(turned_off);
    h.run_ok();
    assert!(says(&h, "None is on any more."));
    assert_eq!(focused_name(&h), all, "turned off by its own click");
    h.key_press(Key::Enter);
    h.run_ok();
    assert_eq!(fake.actions().len(), 6);
    click(&mut h, "Close");
    assert!(dialogs(&h).is_empty());
}

/// Stop goes with what it ended. The keyboard is somewhere near then, and
/// never on the Stop of another one.
#[test]
fn stop_by_key_leaves_the_keyboard_near() {
    let first = format!("Stop: {DOING}");
    let end = |fake: &FakeBackend, h: &mut H| {
        h.key_press(Key::Enter);
        h.run_ok();
        fake.update(|s| _ = s.continuous.remove(0));
        h.run_ok();
    };
    let (fake, mut h) = window(|s| {
        turn_on(s, push());
        turn_on(s, pull());
    });
    h.get_by_label(&first).focus();
    h.run_ok();
    end(&fake, &mut h);
    let pulling = "Pulling garden-planner from Laptop Quiet Finch as it changes";
    assert_eq!(focused_name(&h), format!("Open garden-planner: {pulling}"));
    // The last one takes the bar along.
    h.get_by_label(&format!("Stop: {pulling}")).focus();
    h.run_ok();
    end(&fake, &mut h);
    assert!(focused_name(&h).starts_with("garden-planner"));

    let (fake, mut h) = window(|s| turn_on(s, push()));
    click(&mut h, "Home");
    h.get_by_label(&first).focus();
    h.run_ok();
    end(&fake, &mut h);
    assert_eq!(focused_name(&h), "Home");

    let (fake, mut h) = window(six);
    click(&mut h, "Show all continuous transfers");
    let stop = h.get_all_by_label(&first).last().unwrap();
    stop.focus();
    h.run_ok();
    end(&fake, &mut h);
    assert_eq!(focused_name(&h), "Close");
}
