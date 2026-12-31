//! The proofs of what is said of the window itself.

use super::claims::Topic;
use super::cores::{self, both, checks, makes, two, write};
use super::desk::Desk;
use crate::api_support::api;
use crate::core_support::{ALL, start, start_pairing_offering, start_with_api, wait};
use crate::ui_support::drawn::painted;
use egui::{Key, vec2};
use egui_kittest::kittest::Queryable;
use project_transfer::core::{Action, PairState};
use project_transfer::model::Direction;
use project_transfer::scratchpad::{Change, Note};
use project_transfer::ui::Sheet;
use serde_json::json;

pub fn home_shows_what_differs() {
    let (mut d, there, garden) = both(&[("beds.txt", "roses")]);
    let herbs = d.shared("Herbs", &[("list.txt", "basil")], &there);
    write(&there.dir, "Dev/Garden/beds.txt", "roses and tulips");
    write(&d.dir, "src/Garden/shed.txt", "a rake");
    d.core.act(checks(true, 15));
    d.press("Home");
    d.until("the check of both projects", |d| {
        let s = d.state();
        s.changes.checking.is_none()
            && [garden, herbs]
                .iter()
                .all(|p| s.changes.checked.contains_key(p))
    });
    assert!(d.says("1 project of 2 differs from Shed"), "{}", d.all());
    assert!(d.says("Garden. 1 to push, 1 to pull."), "{}", d.all());
    assert!(d.says("Herbs. Matches Shed."), "{}", d.all());
}

pub fn find_goes_by_name() {
    let mut d = Desk::alone();
    let garden = d.project("Garden", &[]);
    let herbs = d.project("Herbs", &[]);
    d.command(garden, makes("Water the beds", "wet"));
    for (typed, leads_to) in [("Herbs", herbs), ("Water the beds", garden)] {
        d.press("Home");
        assert_eq!(d.h.state().view.selected, None);
        d.press_like("Find");
        d.h.event(egui::Event::Text(typed.into()));
        d.rest();
        d.key(Key::Enter);
        assert_eq!(d.h.state().view.selected, Some(leads_to), "{typed}");
        assert!(matches!(d.h.state().view.sheet, Sheet::None));
    }
    assert!(d.state().command_runs.is_empty());
    assert!(!d.path().join("src/Garden/wet").exists());
}

pub fn inbox_holds_what_comes() {
    // The other computer has a control API, which is what sends a message.
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let [here, there] = [start(dirs[0].path()), start_with_api(dirs[1].path())];
    let (mut d, there) = cores::pair(here, there, dirs);
    let me = d.id();
    assert!(d.control(|n| n == "Inbox").is_some(), "nothing waits yet");
    let garden = cores::project(&there.core, &there.dir, "Garden", &[("beds.txt", "roses")]);
    there.core.act(Action::SelectPeer(me));
    cores::transfer(&there.core, me, garden, Direction::Push);
    let note = Note {
        name: "Seeds".into(),
        text: "Buy basil".into(),
    };
    there.core.act(Action::Scratchpad(
        uuid::Uuid::new_v4(),
        Change::Send(me, note, Vec::new()),
    ));
    let message = json!({"subject": "Watered", "message": "The beds are wet."});
    let (status, answer) = api(&there.core).post("/v1/notify", message);
    assert_eq!(status, 200, "{answer}");
    d.until("all three", |d| d.says("Inbox. 3 waiting"));
    d.press("Inbox. 3 waiting");
    for said in [
        "Shed sent “Seeds”",
        "Shed pushed 1 file to Garden on this computer",
        "The beds are wet.",
    ] {
        assert!(d.says(said), "{said} is not in\n{}", d.all());
    }
}

pub fn new_project_takes_a_folder() {
    let mut d = Desk::alone();
    // Without a folder there is no project.
    d.press("New project");
    assert!(d.control(|n| n == "Create project").is_none());
    let folder = d.pick("work/Allotment");
    d.press("New project");
    assert_eq!(d.value("Name of the project").as_deref(), Some("Allotment"));
    d.press("Create project");
    d.rest();
    let s = d.state();
    let [p] = &s.projects[..] else {
        panic!("{:?}", s.projects);
    };
    assert_eq!(p.folders[0].local_path.as_ref(), Some(&folder));
}

pub fn project_name_travels() {
    let (mut d, there) = two();
    d.pick("work/web-2");
    d.press("New project");
    d.enter("Name of the project", "Village site");
    d.press("Create project");
    d.rest();
    let site = d.state().projects[0].id;
    cores::transfer(&d.core, there.id(), site, Direction::Push);
    let there = there.window();
    assert!(
        there.control(|n| n == "Village site").is_some(),
        "{}",
        there.all()
    );
}

pub fn list_opens_projects() {
    let mut d = Desk::alone();
    for name in ["Garden", "Herbs"] {
        d.project(name, &[]);
    }
    for (name, other) in [("Herbs", "Garden"), ("Garden", "Herbs")] {
        d.press(name);
        // Its page: the title, and where its folder is.
        let title = |of: &str| d.control(|n| n == format!("{of}, rename project"));
        assert!(title(name).is_some() && title(other).is_none());
        let folder = |of: &str| d.folder(&format!("src/{of}"));
        assert!(
            folder(name).is_some() && folder(other).is_none(),
            "{}",
            d.all()
        );
    }
}

pub fn list_takes_drags() {
    let mut d = Desk::alone();
    let ids = ["Garden", "Herbs", "Orchard"].map(|n| d.project(n, &[]));
    d.press("Home");
    let row = |d: &Desk, name: &str| d.control(|n| n == name).unwrap().rect();
    let to = row(&d, "Garden").center() - vec2(0.0, 6.0);
    let from = row(&d, "Orchard").center();
    d.h.drag_at(from);
    d.rest();
    d.h.hover_at(to);
    d.rest();
    d.h.drop_at(to);
    d.rest();
    assert_eq!(d.state().me.project_order, [ids[2], ids[0], ids[1]]);
    assert!(row(&d, "Orchard").top() < row(&d, "Garden").top());
}

pub fn computer_menu_leads_to_pairing() {
    // Without a paired computer, and with one.
    for mut d in [Desk::alone(), two().0] {
        let menu = d.h.get_by_role(egui::accesskit::Role::ComboBox);
        let menu = crate::ui_support::a11y::name(&menu);
        d.press(&menu);
        d.press("Pair another computer…");
        assert!(matches!(d.h.state().view.sheet, Sheet::Computers));
        assert!(d.says("On this network"), "{}", d.all());
    }
}

pub fn both_show_the_code() {
    let dirs = [(); 2].map(|_| tempfile::tempdir().unwrap());
    let (a, b) = start_pairing_offering(dirs[0].path(), dirs[1].path(), ALL);
    wait(&a, "the code", |s| {
        s.pairing
            .as_ref()
            .is_some_and(|p| p.state == PairState::Confirm)
    });
    let [here, there] = dirs;
    let (here, mut there) = (Desk::over(a, here), Desk::over(b, there));
    let code = here.state().pairing.as_ref().unwrap().code.clone().unwrap();
    // Six digits, as anyone would compare them.
    assert_eq!(code.chars().filter(char::is_ascii_digit).count(), 6);
    let both_show = |here: &Desk, there: &Desk| {
        for d in [here, there] {
            // By itself: the strip at the bottom tells of it as well.
            assert!(d.has(&code), "{code} is not in\n{}", d.all());
        }
    };
    both_show(&here, &there);
    // And on, while the one there waits for a yes here.
    there.press("Pair");
    there.until("the wait", |d| d.on(|n| n == "Cancel pairing").is_some());
    both_show(&here, &there);
}

pub fn settings_has_the_ignore_list() {
    let mut d = Desk::alone();
    d.press("Settings");
    d.press("Ignore list");
    // What it leaves out from the start is there to be changed.
    assert!(d.says("node_modules/"), "{}", d.all());
}

pub fn ignores_hold_everywhere() {
    let (mut d, there) = two();
    let ids = ["Garden", "Herbs"].map(|n| d.shared(n, &[("list.txt", "one")], &there));
    d.press("Settings");
    d.press("Ignore list");
    d.enter("New pattern", "*.scratch");
    d.press("Add pattern");
    d.press("Save settings");
    let peer = there.id();
    for (name, id) in ["Garden", "Herbs"].into_iter().zip(ids) {
        write(&d.dir, &format!("src/{name}/list.txt"), "one, two");
        write(&d.dir, &format!("src/{name}/draft.scratch"), "for now");
        cores::transfer(&d.core, peer, id, Direction::Push);
        let copy = cores::tree(&there.dir, &format!("Dev/{name}"));
        assert_eq!(copy.keys().collect::<Vec<_>>(), ["list.txt"], "{name}");
        assert_eq!(copy["list.txt"], "one, two");
    }
}

pub fn question_mark_opens_help() {
    let mut d = Desk::alone();
    let marks = painted(&d.h).into_iter().filter(|(text, _)| text == "?");
    let [(_, mark)] = &marks.collect::<Vec<_>>()[..] else {
        panic!("one question mark in\n{:?}", painted(&d.h));
    };
    d.click_at(mark.center());
    assert!(matches!(d.h.state().view.sheet, Sheet::Help(_)));
}

pub fn help_guide_is_searched() {
    let mut d = Desk::alone();
    d.press("Help");
    d.press("Project guide");
    let parts = ["Pair computers", "Rate limits", "Configuration backups"];
    for part in parts {
        assert!(d.says(part), "{part} is not in\n{}", d.all());
    }
    // A word that the text of one of them has.
    d.enter("Search help", "timers");
    assert!(d.says("Rate limits"), "{}", d.all());
    assert!(!d.says("Pair computers") && !d.says("Configuration backups"));
}

pub fn help_lists_every_tour() {
    let (mut d, _there, _) = both(&[]);
    d.press("Help");
    d.press("Tours");
    let listed = |d: &Desk, name: &str| {
        d.control(|n| n == format!("Start the tour {name}"))
            .is_some()
    };
    for tour in Topic::ALL {
        // The one of a preview starts there.
        let here = *tour != Topic::Preview;
        assert_eq!(listed(&d, tour.name()), here, "{}", tour.name());
        assert!(d.says(tour.name()) && d.says(tour.about().text));
    }
}
