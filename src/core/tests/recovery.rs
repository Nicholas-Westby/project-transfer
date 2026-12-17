use super::*;
use crate::recovery::Preferences;
use crate::transfer::Applier;

fn finish(f: &Fixture, a: Action) {
    f.act(a);
    wait_until(&f.core, "recovery operation", |s| !s.recovery_busy);
    let state = f.core.state();
    assert!(
        !matches!(state.recovery_note, Some(Err(_))),
        "{:?}",
        state.recovery_note
    );
}

#[test]
fn a_restore_uses_a_live_project_root_and_clearing_is_independent_of_settings() {
    let f = Fixture::new();
    let project = f.create("Garden", "garden");
    let root = project.folders[0].local_path.clone().unwrap();
    let applier = Applier::receiving(root.clone(), &f.core.core.shared.store, &project).unwrap();
    let path = root.join("seeds");
    std::fs::write(&path, "zinnias").unwrap();
    applier.remove("seeds", false).unwrap();
    finish(&f, Action::ShowRecovery);
    let id = f.core.state().recovery.as_ref().unwrap().versions[0].id;
    finish(&f, Action::RecoverFile(id, None));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "zinnias");
    let prefs = Preferences {
        enabled: false,
        limit_mb: 10,
    };
    f.act(Action::SetRecovery(prefs));
    assert_eq!(f.store().load_or_create_instance().unwrap().recovery, prefs);
    applier.remove("seeds", false).unwrap();
    finish(&f, Action::ShowRecovery);
    assert_eq!(f.core.state().recovery.as_ref().unwrap().versions.len(), 1);
    f.act(Action::DeleteProject(project.id));
    f.act(Action::RecoverFile(id, None));
    wait_until(&f.core, "the original folder is unavailable", |s| {
        matches!(s.recovery_note, Some(Err(_)))
    });
    assert!(!path.exists());
    let out = f.folder("saved");
    finish(&f, Action::RecoverFile(id, Some(out.clone())));
    finish(&f, Action::ClearRecovery);
    assert_eq!(
        std::fs::read_to_string(out.join("seeds")).unwrap(),
        "zinnias"
    );
    assert!(f.store().recovery.list().unwrap().versions.is_empty());
}
