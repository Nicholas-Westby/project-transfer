use super::*;

#[tokio::test]
async fn a_push_offer_binds_every_write_to_one_existing_folder_until_revoked() {
    let mut d = desk(Permissions::default()).await;
    let mut garden = {
        let mut all = d.s.projects.write().await;
        all[0].commands = vec![remote_commands::push_files(&[d.sandbox], 9)];
        crate::transfer::projects::wire_project(&all[0])
    };
    d.refused(file(GARDEN, APP)).await;
    let hashes = Request::Hashes {
        project: GARDEN,
        folder: APP,
        paths: vec!["notes.txt".into()],
    };
    assert_eq!(d.ask(hashes).await, Response::Hashes(Default::default()));
    d.refused(scan(TIDES, SRC, None)).await;
    d.refused(Request::ExchangeCommands {
        project: GARDEN,
        commands: vec![],
        shared: Some(vec![]),
    })
    .await;
    let write = || Request::MakeDir { rel: "test".into() };
    d.refused(write()).await;
    let base = d.dir.path().join("app");
    garden.description.text = "ignored".into();
    garden.description.at_ms = 12345;
    let begin = |folder, root: &std::path::Path| Request::BeginPush {
        project: garden.clone(),
        folder,
        expected_path: root.display().to_string(),
        home_hints: [(DATA, "other".to_string())].into(),
        only: false,
        pass: None,
        bound: false,
        own_times: false,
    };
    d.refused(begin(DATA, &base)).await;
    d.refused(begin(APP, &d.dir.path().join("other"))).await;
    assert!(matches!(d.ask(begin(APP, &base)).await, Response::Ok));
    assert!(matches!(d.ask(write()).await, Response::Ok));
    assert!(base.join("test").is_dir());
    {
        let mut all = d.s.projects.write().await;
        assert!(all[0].description.text.is_empty());
        assert!(all[0].folders[1].local_path.is_none());
        remote_commands::allow(&mut all[0].commands[0], &[], 10);
    }
    d.refused(Request::Remove {
        rel: "test".into(),
        is_dir: true,
    })
    .await;
    assert!(base.join("test").is_dir());

    // A revoked push still consumes the file body and releases its claim
    // on EndPush. The next transfer needn't wait for a disconnect.
    use tokio::io::AsyncWriteExt;
    let file = Request::PutFile {
        rel: "new/notes.txt".into(),
        size: 3,
        mtime_ms: 1,
        exec: false,
    };
    write_msg(&mut d.to, &file).await.unwrap();
    d.to.write_all(b"abc").await.unwrap();
    let response: Response = read_msg(&mut d.to).await.unwrap();
    assert!(matches!(response, Response::Refused { .. }));
    assert!(!base.join("new").exists());
    assert!(d.s.writers.of(GARDEN).is_some());
    assert_eq!(d.ask(Request::EndPush).await, Response::Ok);
    assert!(d.s.writers.of(GARDEN).is_none());
    let next =
        d.s.writers
            .claim_pull(TIDES, d.sandbox, "Sandbox", Some("tides"))
            .unwrap();
    next.reserve(&base).unwrap();
}
