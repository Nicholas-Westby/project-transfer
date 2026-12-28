//! A command can need approval on the computer that runs it, each time.
//! Until someone there gives it nothing happens, so the computer that asks
//! says what it waits for, as far as it knows.

use crate::ui_support::remote::{self, DESKTOP, TOKEN, pull_offer};
use crate::ui_support::{FakeBackend, ui_harness};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use project_transfer::core::{Batch, BatchItem, BatchStep, ItemState, RunStatus, TransferState};
use project_transfer::model::{Direction, Permissions, TransferKind};
use project_transfer::transfer::TransferRequest;
use project_transfer::ui::App;
use std::sync::Arc;

/// The API token of Desktop Swift Heron, asked for and not started there.
fn asked_for(gated: bool) -> Harness<'static, App> {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        remote::offered(s, "./token.sh");
        s.remote_commands.get_mut(&DESKTOP).unwrap()[0].gated = gated;
        remote::token_run(s, &[], RunStatus::Running);
        let run = s
            .remote_runs
            .get_mut(&(DESKTOP, s.projects[0].id, TOKEN))
            .unwrap();
        (run.waiting, run.gated) = (true, gated);
    });
    ui_harness(fake)
}

#[test]
fn a_run_says_that_someone_there_has_to_approve_it() {
    let why = |h: &Harness<'static, App>| {
        let run = h.get_by_role_and_label(Role::Button, "Run API token");
        run.accesskit_node().description().unwrap_or_default()
    };
    let h = asked_for(true);
    h.get_by_label("Waiting for approval on Desktop Swift Heron…");
    assert_eq!(
        why(&h),
        "It is waiting for approval on Desktop Swift Heron."
    );
    let h = asked_for(false);
    h.get_by_label("Waiting to start on Desktop Swift Heron…");
    assert_eq!(why(&h), "It is waiting to start on Desktop Swift Heron.");
}

/// The seed with a file grant of garden-planner from Desktop Swift Heron,
/// `gated` or not, and `may` for what it allows besides.
fn granted(kind: &str, gated: bool, may: bool) -> Arc<FakeBackend> {
    let fake = FakeBackend::seeded();
    fake.update(|s| {
        let p = &s.projects[0];
        let mut grant = pull_offer(p.id, &p.name, kind);
        grant.gated = gated;
        s.remote_commands.insert(DESKTOP, vec![grant]);
        s.peers[0].peer.granted = Permissions {
            may_push_to_me: may,
            may_pull_from_me: may,
        };
    });
    fake
}

/// By Pull files or Push files, where that computer lets this one do the
/// same in no other way.
#[test]
fn a_transfer_says_that_someone_there_has_to_approve_it() {
    for (direction, kind) in [
        (Direction::Pull, "pull_files"),
        (Direction::Push, "push_files"),
    ] {
        for (gated, may) in [(true, false), (true, true), (false, false)] {
            let fake = granted(kind, gated, may);
            fake.update(|s| {
                s.by_program = Some(TransferRequest {
                    peer: DESKTOP,
                    project: s.projects[0].id,
                    direction,
                    send_everything: false,
                    only_chosen: false,
                });
                s.transfer = TransferState::Preparing;
            });
            let h = ui_harness(fake);
            let waits = match gated && !may {
                true => " Someone there has to approve it first.",
                false => "",
            };
            h.get_by_label(&format!(
                "Scanning garden-planner here and on Desktop Swift Heron.{waits} Nothing is \
                 written yet."
            ));
        }
    }
}

#[test]
fn several_projects_say_it_of_the_one_that_is_compared() {
    let fake = granted("pull_files", true, false);
    fake.update(|s| {
        let item = |n: usize, state| BatchItem {
            project: s.projects[n].id,
            name: s.projects[n].name.clone(),
            preview: None,
            state,
        };
        let items = vec![item(0, ItemState::Comparing), item(1, ItemState::Waiting)];
        s.transfer = TransferState::Batch(Batch {
            peer: DESKTOP,
            kind: TransferKind::Pull,
            items,
            step: BatchStep::Comparing,
        });
    });
    let h = ui_harness(fake);
    h.get_by_label(
        "Scanning garden-planner here and on Desktop Swift Heron, 1 of 2. Someone there has to \
         approve it first. Nothing is written yet.",
    );
}
