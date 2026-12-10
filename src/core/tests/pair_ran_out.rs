//! A pairing this computer asked for, whose code nobody here checked in
//! time: it ends, and says so, not that someone here cancelled it.

use super::paired::*;
use super::*;

#[test]
fn a_code_nobody_checked_in_time_says_so() {
    let [w, v] = [(); 2].map(|_| Fixture::new());
    sees(&w, &v);
    let target = w
        .core
        .state()
        .discovered
        .iter()
        .find(|d| d.id == id(&v))
        .cloned();
    w.act(Action::Pair {
        target: target.expect("W sees V"),
        requested: ALL,
        offered: ALL,
    });
    wait_until(&w.core, "the code to show", |s| {
        s.pairing
            .as_ref()
            .is_some_and(|p| p.state == PairState::Confirm)
    });
    // Nobody here answers: the time to check the code runs out.
    let deadline = lock(&w.core.core.outgoing)
        .as_ref()
        .map(|o| o.deadline.clone());
    deadline.expect("a pairing under way").end_now();
    wait_until(&w.core, "pairing to stop", |s| {
        s.pairing
            .as_ref()
            .is_some_and(|p| matches!(p.state, PairState::Failed(_)))
    });
    let why = format!("{:?}", w.core.state().pairing.clone().unwrap().state);
    assert!(
        why.contains("Nobody checked the code here in time"),
        "{why}"
    );
}
