use crate::{api_support::api, core_support::wait, proposal_support::*, remote_support::*};
use project_transfer::core::Action;
use project_transfer::proposals::{Decision, Revision, shown};
use serde_json::json;

#[test]
fn only_the_host_can_gate_a_proposed_transfer_and_approval_is_enforced() {
    for (kind, label) in [("push_files", "Push files"), ("pull_files", "Pull files")] {
        let (dh, ds) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let pair = paired_with_api(dh.path(), ds.path());
        let garden = project(&pair.host, dh.path(), "garden");
        project(&pair.sandbox, ds.path(), "garden");
        std::fs::write(ds.path().join("src/garden/report"), "here").unwrap();
        std::fs::write(dh.path().join("src/garden/report"), "there").unwrap();
        let api = api(&pair.sandbox);
        proposed(
            &api,
            json!({"items":[{"project":"garden", (kind):true, "reason":"Share the report."}]}),
        );
        let r = waiting(&pair.host);
        let base = shown(&r, 0, &pair.host.state().projects, &[]).unwrap();
        let revision = Revision::new(&base, &Default::default(), true);
        let save = |rev| {
            send(
                &pair.host,
                &r,
                vec![(0, Decision::Revise(Box::new(rev)))],
                "",
            )
        };
        let mut invalid = revision.clone();
        invalid.text.line = "echo extra".into();
        save(invalid);
        assert!(named(&pair.host, garden, label).is_none());
        let mut stale = revision.clone();
        stale.base.clear();
        save(stale);
        assert!(named(&pair.host, garden, label).is_none());
        save(revision);
        let id = named(&pair.host, garden, label).unwrap();
        assert_eq!(runs_for(&pair.host, garden, id), vec![pair.sandbox_id]);
        let told = format!("Added `{label}` to `garden`, as you revised it.");
        assert!(said(&pair.host, &told), "{:?}", pair.host.state().activity);
        assert!(said(&pair.host, "once you approve each transfer."));
        std::thread::scope(|scope| {
            let job = scope.spawn(|| api.run(json!({"command":label})));
            wait(&pair.host, "approval for the proposed command", |s| {
                !s.approvals.is_empty()
            });
            let ask = pair.host.state().approvals[0].clone();
            assert_eq!(ask.command.id, id);
            pair.host.act(Action::AnswerRun(ask.id, false));
            let (code, result) = job.join().unwrap();
            assert_ne!(code, 200, "{result}");
        });
        assert_eq!(
            std::fs::read_to_string(dh.path().join("src/garden/report")).unwrap(),
            "there"
        );
        assert_eq!(
            std::fs::read_to_string(ds.path().join("src/garden/report")).unwrap(),
            "here"
        );
    }
}
