//! Commands kept for a computer whose pairing a version of the app from
//! before protocol 6 made.

use crate::core_support::{left_by_an_older_version, start, wait};
use crate::remote_support::*;
use project_transfer::core::{Action, RunStatus};

/// Its user ticked that computer, which is the same one once paired again;
/// until then, whoever says it is gets nothing.
#[test]
fn a_command_runs_for_the_computer_its_user_ticked_once_paired_again() {
    let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let pair = paired(dh.path(), ds.path());
    let garden = project(&pair.host, dh.path(), "garden");
    let token = pair.offered(garden, "Token", "echo token");
    let (host_id, sandbox_id) = (pair.host_id, pair.sandbox_id);
    let host = pair.host.state().me.name.clone();
    drop(pair);
    for dir in [dh.path(), ds.path()] {
        left_by_an_older_version(dir);
    }

    let (kept_here, sandbox) = (start(dh.path()), start(ds.path()));
    for (core, other) in [(&kept_here, sandbox_id), (&sandbox, host_id)] {
        assert!(core.state().peer(other).unwrap().peer.must_pair_again());
        assert!(said(core, "has to be paired again"));
    }
    sandbox.act(Action::SelectPeer(host_id));
    sandbox.settle();
    assert!(sandbox.state().remote_commands.is_empty());

    let pair = paired_cores(kept_here, sandbox);
    wait(&pair.sandbox, "the sandbox to hear of it again", |s| {
        let known = s.remote_commands.get(&host_id);
        known.is_some_and(|all| all.iter().any(|c| c.id == token))
    });
    pair.run(garden, token, &[]);
    let run = pair.finished(token);
    assert_eq!(run.status, RunStatus::Exited(Some(0)), "{run:?}");
    assert_eq!(printed(&run), [(false, "token")]);
    assert!(!said(&pair.sandbox, &format!("{host} stopped answering")));
}
