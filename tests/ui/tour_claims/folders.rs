//! The proofs of what is said of a project's name, its star and its folders.

use super::cores::{both, checks, read, transfer, two, write};
use super::desk::Desk;
use egui::Key;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::model::Direction;
use project_transfer::model::project_groups::GroupEdit;

pub fn project_name_is_edited() {
    let mut d = Desk::alone();
    let garden = d.project("Garden", &[]);
    d.show(garden);
    let field = "Name of the project";
    assert!(d.control(|n| n == field).is_none());
    d.press("Garden, rename project");
    assert_eq!(d.value(field).as_deref(), Some("Garden"));
    d.enter(field, "Allotment");
    d.key(Key::Enter);
    assert_eq!(d.state().project(garden).unwrap().name, "Allotment");
    assert!(d.control(|n| n == "Allotment, rename project").is_some());
}

pub fn description_under_the_name() {
    let mut d = Desk::alone();
    let garden = d.project("Garden", &[]);
    d.show(garden);
    let title = d.control(|n| n == "Garden, rename project").unwrap().rect();
    let field = d.control(|n| n == "Description").unwrap().rect();
    assert!(field.top() >= title.bottom() - 1.0);
    // Nothing else to press or to type in stands between the two.
    let between = |name: &str| {
        let at = d.place(name).center();
        let across = field.x_range().contains(at.x);
        across && at.y > title.bottom() && at.y < field.top()
    };
    assert!(d.control(between).is_none(), "{}", d.all());
    d.enter("Description", "What grows where");
    d.press("Star");
    let s = d.state();
    let kept = &s.project(garden).unwrap().description.text;
    assert_eq!(kept, "What grows where");
}

pub fn starred_is_always_checked() {
    let (mut d, there) = two();
    let files = [("list.txt", "one")];
    let [garden, herbs] = ["Garden", "Herbs"].map(|n| d.shared(n, &files, &there));
    d.act(checks(true, 15));
    d.act(Action::GroupProjects(GroupEdit::Create {
        id: uuid::Uuid::new_v4(),
        name: "Later".into(),
        into: None,
        projects: vec![garden, herbs],
    }));
    // The group shows, and with it both are checked.
    d.show(garden);
    d.press("Star");
    let at = |d: &Desk, p| d.state().changes.checked.get(&p).map(|c| c.at_ms);
    let idle = |d: &Desk| d.state().changes.checking.is_none();
    d.until("the check of both", |d| {
        idle(d) && [garden, herbs].iter().all(|p| at(d, *p).is_some())
    });
    // Main shows, which has neither.
    d.press("Home");
    d.act(Action::GroupProjects(GroupEdit::Show(None)));
    assert!(
        d.control(|n| n.starts_with("Garden")).is_none(),
        "{}",
        d.all()
    );
    let before = [garden, herbs].map(|p| at(&d, p));
    d.act(Action::CheckChanges(None));
    d.until("the next check", |d| idle(d) && at(d, garden) > before[0]);
    assert_eq!(at(&d, herbs), before[1], "the one without a star");
}

pub fn folder_row_has_both_places() {
    let (mut d, _there, garden) = both(&[]);
    d.pick("src/Plans");
    d.press("Add folder");
    d.until("where the folder is there", |d| {
        let there = d.state().remote_projects.get(&garden).cloned();
        there.is_some_and(|r| r.folders.iter().any(|f| f.path.is_some()))
    });
    let head = |d: &Desk, name: &str| {
        let head = d.h.get_all_by_label(name).last().expect("the head");
        head.rect()
    };
    let place = |rel: &str| {
        let place = d.folder(rel);
        place.unwrap_or_else(|| panic!("no {rel} in\n{}", d.all()))
    };
    let (here, there) = (place("src/Garden"), place("Dev/Garden"));
    assert!((here.center().y - there.center().y).abs() < 3.0, "one row");
    let plans = place("src/Plans");
    assert!(
        plans.top() > here.bottom() - 1.0,
        "and another one below it"
    );
    // Each is under the computer it is on.
    for (place, name) in [(here, "Here"), (there, "On Shed")] {
        let head = head(&d, name);
        assert!(head.bottom() <= place.top() + 1.0, "{name}");
        assert!(head.x_range().intersects(place.x_range()), "{name}");
    }
    assert!(here.right() < there.left());
}

pub fn folders_may_lie_apart() {
    let (mut d, there, garden) = both(&[("beds.txt", "roses")]);
    // The copies move, each on its own computer, to a folder that has
    // another name and lies elsewhere.
    let folder = d.state().project(garden).unwrap().folders[0].id;
    let plot = there.dir.path().join("work/plots/Plot 7");
    std::fs::create_dir_all(plot.parent().unwrap()).unwrap();
    std::fs::rename(there.dir.path().join("Dev/Garden"), &plot).unwrap();
    let moved = Action::SetFolderPath(garden, folder, plot);
    there.core.act(moved);
    there.core.settle();
    write(&d.dir, "Home/Beds/beds.txt", "roses");
    d.pick("Home/Beds");
    d.press("More for Garden");
    d.press("Change folder here…");
    let peer = there.id();

    write(&d.dir, "Home/Beds/beds.txt", "roses and tulips");
    transfer(&d.core, peer, garden, Direction::Push);
    let came = read(&there.dir, "work/plots/Plot 7/beds.txt");
    assert_eq!(came.as_deref(), Some("roses and tulips"));
    assert!(!there.dir.path().join("Dev/Garden").exists());

    write(&there.dir, "work/plots/Plot 7/shed.txt", "a rake");
    transfer(&d.core, peer, garden, Direction::Pull);
    let came = read(&d.dir, "Home/Beds/shed.txt");
    assert_eq!(came.as_deref(), Some("a rake"));
    assert_eq!(read(&d.dir, "src/Garden/shed.txt"), None);
}

pub fn project_takes_more_folders() {
    let mut d = Desk::alone();
    let garden = d.project("Garden", &[]);
    d.show(garden);
    let folder = d.pick("work/Plans");
    d.press("Add folder");
    let s = d.state();
    let folders = &s.project(garden).unwrap().folders;
    let places: Vec<_> = folders.iter().map(|f| f.local_path.clone()).collect();
    assert_eq!(places, [Some(d.path().join("src/Garden")), Some(folder)]);
}

pub fn transfer_takes_every_folder() {
    let (mut d, there, garden) = both(&[("beds.txt", "roses")]);
    write(&d.dir, "work/Plans/2027.txt", "more roses");
    d.pick("work/Plans");
    d.press("Add folder");
    write(&d.dir, "src/Garden/beds.txt", "roses and tulips");
    let peer = there.id();
    transfer(&d.core, peer, garden, Direction::Push);
    let s = there.core.state();
    for (n, (file, text)) in [("beds.txt", "roses and tulips"), ("2027.txt", "more roses")]
        .into_iter()
        .enumerate()
    {
        let place = s.project(garden).unwrap().folders[n].local_path.clone();
        let came = std::fs::read_to_string(place.expect("a place").join(file));
        assert_eq!(came.unwrap(), text);
    }
}
