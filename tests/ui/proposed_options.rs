//! What the sheet says of a proposed command's options and of proposed
//! ignore rules, what of them its user changes before they accept, and the
//! box in Settings for how they like proposals to be made.

use super::proposals::{settle, with};
use crate::ui_support::proposals::{DEPLOY, change_one};
use crate::ui_support::proposed::{ignore_rules, stricter, with_options};
use crate::ui_support::secrets::{registry, token};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::{Role, Toggled};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::Action;
use project_transfer::model::{CommandId, SharedCommandId};
use project_transfer::proposals::{Decision, Revision};
use project_transfer::secrets;
use project_transfer::ui::App;
use std::sync::Arc;

type H = Harness<'static, App>;

fn click(h: &mut H, name: &str) {
    h.get_by_label(name).click_accesskit();
    h.run_ok();
}

/// The one decision that the window sent.
fn decided(fake: &Arc<FakeBackend>) -> Decision {
    let sent = fake.actions();
    let decide = sent.iter().find_map(|a| match a {
        Action::Proposal(d) => Some(d.items[0].1.clone()),
        _ => None,
    });
    decide.expect("a decision")
}

fn revision(fake: &Arc<FakeBackend>) -> Revision {
    match decided(fake) {
        Decision::Revise(r) => *r,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_new_command_says_each_option_it_comes_with() {
    let fake = with(with_options);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Approval: you approve each run");
    h.get_by_label("Rate limit: once every 5 minutes");
    h.get_by_label("Script: hidden from other computers");
    h.get_by_label("Group: Build > Release, which is new");
    h.get_by_label_contains("can ask to run this command on this computer, and you approve each");
    assert!(h.query_by_label_contains("whenever Desktop").is_none());
    // Only its user can give it a secret, so they hear that it lacks one.
    h.get_by_label_contains("The script names GITHUB_TOKEN, a shared secret here.");
    settle(&mut h);
    click(&mut h, "Accept");
    assert!(matches!(decided(&fake), Decision::Accept { .. }));
}

#[test]
fn a_revision_starts_with_the_options_and_each_can_be_taken_back() {
    let fake = with(with_options);
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Revise for Tag release in garden-planner");
    let approval = "Require approval for every remote run";
    let ticked = |h: &H, name: &str| {
        let node = h.get_by_role_and_label(Role::CheckBox, name);
        node.accesskit_node().toggled() == Some(Toggled::True)
    };
    assert!(ticked(&h, approval));
    assert!(ticked(&h, "Allow Desktop Swift Heron to run this directly"));
    click(&mut h, approval);
    click(&mut h, "Group · Build > Release (new)");
    h.get_by_role_and_label(Role::MenuItemRadio, "Build > Release (new)");
    h.get_by_role_and_label(Role::MenuItemRadio, "Build")
        .click_accesskit();
    h.run_ok();
    h.get_by_label("Group · Build");
    settle(&mut h);
    click(&mut h, "Accept");
    let r = revision(&fake);
    assert!(!r.gated && r.remote && r.text.local.hidden);
    assert_eq!(r.group, "Build");
    assert_eq!(r.text.minimum_s.map(|n| n.get()), Some(300));
}

#[test]
fn a_change_says_what_it_makes_stricter_as_before_and_after() {
    let h = ui_harness(with(stricter));
    for (part, before, after) in [
        ("Approval", "not needed", "you approve each run"),
        ("Rate limit", "none", "once every minute"),
        (
            "Script",
            "other computers can read it",
            "hidden from other computers",
        ),
    ] {
        h.get_by_label(&format!("{part}: changed"));
        h.get_by_label(&format!("Before: {before}"));
        h.get_by_label(&format!("After: {after}"));
    }
}

/// The new text runs in every place that the script is shared with.
#[test]
fn a_change_to_a_shared_script_says_what_it_gets_in_other_projects() {
    let h = ui_harness(with(|s| {
        change_one(s);
        s.secrets = vec![token(), registry()];
        let shared = Some(SharedCommandId::from_u128(900));
        let deploy = s.projects[0].commands.iter_mut().find(|c| c.id == DEPLOY);
        let deploy = deploy.unwrap();
        deploy.linked_to = shared;
        let mut there = deploy.clone();
        there.id = CommandId::from_u128(901);
        let to = (s.projects[1].id, there.id);
        s.projects[1].commands.push(there);
        secrets::give(&mut s.projects, token().id, &[to], 5);
    }));
    h.get_by_label_contains(
        "The commands linked to it give it more: in tide-tables, the shared secret GITHUB_TOKEN.",
    );
    assert!(h.query_by_label_contains("CONFIG_REGISTRY").is_none());
}

#[test]
fn each_ignore_rule_can_be_left_out_and_says_what_it_does() {
    let fake = with(ignore_rules);
    let mut h = ui_harness(fake.clone());
    h.get_by_label("Desktop Swift Heron proposes ignore rules for garden-planner");
    h.get_by_label("node_modules/ is ignored in every project already");
    h.get_by_label("*.bak is on this project's list already");
    h.get_by_label_contains("It starts with the folder name app, and paths start inside");
    let boxes: Vec<String> = h
        .get_all_by_role(Role::CheckBox)
        .filter_map(|n| n.accesskit_node().label())
        .filter(|l| l.contains("gnor"))
        .collect();
    assert_eq!(
        boxes,
        [
            "Ignore coverage/",
            "Ignore app/reports/",
            "Ignore generated/ alongside *.proto",
            "Stop ignoring drafts/",
        ]
    );
    settle(&mut h);
    click(&mut h, "Ignore app/reports/");
    // Its user's own tick, so nothing they haven't read came to show.
    click(&mut h, "Accept");
    let Decision::Rules { without, shown } = decided(&fake) else {
        panic!("not the rules")
    };
    assert_eq!(without, [1]);
    assert!(!shown.is_empty());
}

#[test]
fn rules_that_are_all_unticked_are_rejected_not_accepted() {
    let mut h = ui_harness(with(ignore_rules));
    settle(&mut h);
    for rule in [
        "Ignore coverage/",
        "Ignore app/reports/",
        "Ignore generated/ alongside *.proto",
        "Stop ignoring drafts/",
    ] {
        click(&mut h, rule);
    }
    h.get_by_label("Tick at least one of the rules, or reject them.");
    let accept = h.get_by_role_and_label(Role::Button, "Accept");
    assert!(accept.accesskit_node().is_disabled());
}

#[test]
fn how_its_user_likes_proposals_is_typed_in_settings() {
    let fake = FakeBackend::seeded();
    let mut h = ui_harness(fake.clone());
    click(&mut h, "Settings");
    let name = "How you like proposed commands";
    let field = h.get_by_role_and_label(Role::MultilineTextInput, name);
    field.focus();
    h.run_ok();
    h.get_by_role_and_label(Role::MultilineTextInput, name)
        .type_text("No Python.");
    h.run_ok();
    click(&mut h, "Save settings");
    let sent = fake.actions();
    let likes = Action::SetProposalPreferences("No Python.".into());
    assert!(sent.contains(&likes), "{sent:?}");

    // Off, nothing reads it, so it isn't there to fill in.
    click(&mut h, "Settings");
    click(&mut h, "Let paired computers propose commands");
    assert!(h.query_by_label(name).is_none());
}
