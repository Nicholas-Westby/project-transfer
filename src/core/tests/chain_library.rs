//! A shared chain in a project with its own commands and permissions.
use super::*;
use crate::chain::CommandRef;

#[test]
fn shared_chains_bind_by_library_id_and_keep_remote_grants_in_their_project() {
    let h = host();
    let p = h.project();
    h.me.act(Action::ShareCommand(p.id, h.release));
    let key = h.chain().linked_to.unwrap();
    h.me.act(Action::CreateProject {
        name: "Other".into(),
        folder: h.me.folder("other"),
    });
    let target =
        h.me.core
            .state()
            .projects
            .iter()
            .find(|other| other.id != p.id)
            .unwrap()
            .clone();
    h.me.act(Action::AddCommand(
        target.id,
        CommandText::new("Task 1", "echo unrelated"),
    ));
    // Reuse an existing link and disregard an unrelated command of
    // the same name as the second step.
    let first = h.me.core.state().project(p.id).unwrap().commands[0]
        .linked_to
        .unwrap();
    h.me.act(Action::LinkSharedCommand(target.id, first));
    h.me.act(Action::LinkSharedCommand(target.id, key));
    let linked = || h.me.core.state().project(target.id).unwrap().clone();
    let there = linked();
    assert_eq!(there.commands.len(), 4);
    let c = &there.commands[3];
    assert!(c.remote.is_none());
    let steps = c.chain.as_ref().unwrap();
    steps.check(&[], &there).unwrap();
    assert_eq!(
        steps.commands(),
        [there.commands[1].id, there.commands[2].id].map(CommandRef::from)
    );
    let source = h.me.core.state().project(p.id).unwrap().clone();
    assert!(allowed(&[], &source, &source.commands[2], id(&h.sandbox)));
    assert!(
        h.me.core
            .state()
            .shared_commands
            .iter()
            .all(|s| s.local.is_some())
    );
    let mut edit = edit_of(
        &p,
        Some(h.release),
        chain([step(p.commands[0].id), step(p.commands[0].id)]),
    );
    edit.name = "Twice".into();
    h.me.act(Action::SaveChain(edit.into()));
    let there = linked();
    let twice = &there.commands[3];
    assert_eq!(twice.label, "Twice");
    let ids: Vec<_> = twice
        .chain
        .as_ref()
        .unwrap()
        .numbered()
        .iter()
        .filter_map(|(_, s)| s.command.command())
        .collect();
    assert_eq!(ids, [CommandRef::from(there.commands[1].id); 2]);
    h.me.act(Action::CopySharedCommand(target.id, key));
    let there = linked();
    assert_eq!(there.commands.len(), 6);
    assert!(there.commands[4..].iter().all(|c| c.linked_to.is_none()));
    assert_eq!(
        there.commands[5].chain.as_ref().unwrap().commands(),
        [there.commands[4].id.into()]
    );
    h.me.act(Action::DeleteSharedCommand(key));
    assert!(linked().commands[3].linked_to.is_none());
    assert!(linked().commands[3].chain.is_some());
}
