//! A computer whose pairing is from before computers had their present
//! keys: the window says so, and pairs it again as it was.

use crate::ui_support::remote::{self, DESKTOP};
use crate::ui_support::{
    FakeBackend, open_computers, ui_harness, with_older_pairing, with_pair_again_prompt,
};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use project_transfer::core::Action;
use project_transfer::discovery::Discovered;
use project_transfer::model::Permissions;
use project_transfer::remote_commands::push_files;
use project_transfer::ui::App;
use std::sync::Arc;

const ALL: Permissions = Permissions {
    may_push_to_me: true,
    may_pull_from_me: true,
};
const WHY: &str = "because this version of Project Transfer tells computers apart by new, \
                   stronger keys";

fn older() -> (Arc<FakeBackend>, Harness<'static, App>) {
    let fake = FakeBackend::seeded();
    fake.update(with_older_pairing);
    (fake.clone(), ui_harness(fake))
}

fn click(h: &mut Harness<'static, App>, label: &str) {
    h.get_by_label(label).click();
    h.run();
}

/// The one thing asked of the core: to pair.
fn asked(fake: &FakeBackend) -> (Discovered, Permissions, Permissions) {
    match &fake.actions()[..] {
        [
            Action::Pair {
                target,
                requested,
                offered,
            },
        ] => (target.clone(), *requested, *offered),
        other => panic!("expected one Pair, got {other:?}"),
    }
}

#[test]
fn it_says_so_and_is_paired_again_as_it_was() {
    let (fake, mut h) = older();
    h.get_by_label("Needs pairing again");
    h.get_by_label(
        "Desktop Swift Heron has to be paired again first. Open the menu in the bar above.",
    );
    assert!(h.query_by_label_contains("is offline").is_none());
    click(&mut h, "Pair again");
    h.get_by_label("Pair with Desktop Swift Heron again");
    h.get_by_label_contains(WHY);
    h.get_by_label_contains("it can run 1 command on this computer again");
    click(&mut h, "Pair");
    let (target, requested, offered) = asked(&fake);
    assert_eq!(target.id, DESKTOP);
    assert_eq!(target.addrs, ["192.168.1.30:47820".parse().unwrap()]);
    assert_eq!((requested, offered), (ALL, ALL));
}

/// Where it is seen now says more than where it was last reached.
#[test]
fn it_is_asked_where_this_computer_sees_it() {
    let (fake, mut h) = older();
    let seen = "192.168.1.77:47820".parse().unwrap();
    fake.update(|s| {
        let mut d = s.discovered[0].clone();
        (d.id, d.addrs) = (DESKTOP, vec![seen]);
        s.discovered.push(d);
    });
    h.run();
    click(&mut h, "Pair again");
    click(&mut h, "Pair");
    assert_eq!(asked(&fake).0.addrs, [seen]);
}

#[test]
fn cancel_goes_back_to_where_it_was_asked_for() {
    let (fake, mut h) = older();
    click(&mut h, "Pair again");
    click(&mut h, "Cancel");
    assert!(h.query_by_label("Computers").is_none());

    open_computers(&mut h);
    h.get_by_label_contains("Update Project Transfer there first.");
    // What it let this computer do counts for nothing until then.
    let lets = "Desktop Swift Heron lets this computer push to it and pull from it.";
    assert!(h.query_by_label(lets).is_none());
    click(&mut h, "Pair again with Desktop Swift Heron");
    h.get_by_label("Pair with Desktop Swift Heron again");
    click(&mut h, "Cancel");
    h.get_by_label("Computers");
    assert!(fake.actions().is_empty());
}

/// The bar's link gives way in a narrow window; the menu has the same.
#[test]
fn the_computers_menu_pairs_it_again_too() {
    let (_fake, mut h) = older();
    h.get_by_role(egui::accesskit::Role::ComboBox).click();
    h.run();
    click(&mut h, "Pair Desktop Swift Heron again…");
    h.get_by_label("Pair with Desktop Swift Heron again");
}

/// What it gets back is said before its user agrees, the commands too,
/// which no box here shows.
#[test]
fn a_request_from_it_says_what_it_gets_back() {
    let fake = FakeBackend::seeded();
    fake.update(with_pair_again_prompt);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Desktop Swift Heron wants to pair again");
    h.get_by_label_contains("Only the code shows that it is the same computer.");
    let runs = "Once paired, it can run 1 command on this computer again, as you allowed.";
    h.get_by_label(&format!(
        "{runs} Because it may push, it can change the files that command uses and, through \
         them, what it does."
    ));
    click(
        &mut h,
        "Let Desktop Swift Heron push to this computer (overwrite this computer's files)",
    );
    h.get_by_label(runs);
    click(&mut h, "Pair");
    let only_pull = Permissions {
        may_push_to_me: false,
        ..ALL
    };
    assert_eq!(fake.actions(), [Action::AnswerPair(Some(only_pull))]);
}

#[test]
fn pairing_again_restores_project_file_access_even_with_both_boxes_unticked() {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        with_pair_again_prompt(s);
        s.peers[0].peer.allows = Permissions::default();
        remote::lets_pull(s, &[DESKTOP]);
        s.projects[0].commands.push(push_files(&[DESKTOP], 5));
    });
    let mut h = ui_harness(fake.clone());
    h.get_by_label_contains("it can run 1 command on this computer again");
    h.get_by_label_contains("even with both boxes unticked");
    h.get_by_label_contains("Push files lets it replace or delete files in garden-planner");
    h.get_by_label_contains("Pull files lets it read files in garden-planner on this computer");

    fake.update(|s| remote::kept_for(s, &[]));
    h.run();
    assert!(h.query_by_label_contains("it can run").is_none());
    h.get_by_label_contains("Push files lets it replace or delete files in garden-planner");
}

/// Pushing is ticked for it only because its user had ticked it before.
#[test]
fn a_request_starts_out_with_what_it_was_allowed() {
    for before in [ALL, Permissions::default()] {
        let fake = FakeBackend::seeded();
        fake.update(|s| {
            with_pair_again_prompt(s);
            s.peers[0].peer.allows = before;
        });
        let mut h = ui_harness(fake.clone());
        click(&mut h, "Pair");
        assert_eq!(fake.actions(), [Action::AnswerPair(Some(before))]);
    }
    // One paired with the present keys is asked about as ever.
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        with_pair_again_prompt(s);
        s.peers[0].peer.fingerprint = "ab".repeat(48);
    });
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Desktop Swift Heron wants to pair");
    click(&mut h, "Pair");
    let only_pull = Permissions {
        may_push_to_me: false,
        ..ALL
    };
    assert_eq!(fake.actions(), [Action::AnswerPair(Some(only_pull))]);
}
