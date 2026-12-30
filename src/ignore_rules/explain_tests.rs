use super::explain::*;
use super::*;
use crate::manifest::scan;

fn sample() -> Rules {
    let project = ProjectIgnores {
        patterns: vec!["exports/".into(), "!keep.log".into()],
        conditional: vec![Conditional::new("*.map", "package.json")],
    };
    let mut spec = IgnoreSpec {
        patterns: vec!["target/".into(), "*.log".into()],
        conditional: vec![Conditional::new("bin/", "*.csproj")],
        always_include: vec!["trace.log".into(), "exports/note".into()],
        send_everything: false,
        by_look: true,
    };
    spec.patterns.extend_from_slice(&project.patterns);
    spec.conditional.extend_from_slice(&project.conditional);
    Rules { spec, project }
}

#[test]
fn names_the_winning_rule_and_the_first_skipped_folder() {
    let mut r = sample();
    for (path, ignored, reason) in [
        ("target/out", true, "Built-in pattern · target/"),
        ("a.log", true, "Global pattern · *.log"),
        ("trace.log", false, "Always include · trace.log"),
        ("exports/note", true, "Project pattern · exports/"),
        ("keep.log", false, "Project pattern · !keep.log"),
        ("other", false, "No ignore rule applies"),
    ] {
        let a = r.local(path, None).unwrap();
        assert_eq!((a.ignored, a.reason.as_str()), (ignored, reason));
    }
    assert_eq!(
        r.local("src/exports/f.log", None).unwrap().detail,
        "src/exports/ was skipped."
    );
    assert!(r.local("../outside", None).is_err());
    r.spec.send_everything = true;
    assert!(!r.local("target/out", None).unwrap().ignored);
    assert!(r.local("x.pt-tmp", None).unwrap().ignored);
}

#[test]
fn shows_the_triggering_file_and_side_even_after_the_scan() {
    let r = sample();
    let m = Matcher::new(&r.spec).unwrap();
    let a = tempfile::tempdir().unwrap();
    let b = tempfile::tempdir().unwrap();
    for t in [&a, &b] {
        std::fs::create_dir(t.path().join("src")).unwrap();
    }
    std::fs::write(a.path().join("src/App.csproj"), "").unwrap();
    std::fs::write(b.path().join("src/package.json"), "").unwrap();
    let mut here = scan(a.path(), &m, false).unwrap();
    let mut there = scan(b.path(), &m, false).unwrap();
    m.for_pair(&mut here, &mut there);
    let evidence = Evidence::pair(&there, &here, false);
    assert!(r.local("src/bin/tool", Some(a.path())).unwrap().ignored);
    assert!(
        !r.local("src/tools/bin/tool", Some(a.path()))
            .unwrap()
            .ignored
    );
    assert!(!r.local("src/one.map", Some(a.path())).unwrap().ignored);
    drop((a, b));
    let result = r.preview("src/bin/tool", &evidence, "Studio").unwrap();
    assert!(result.reason.contains("Built-in condition"));
    assert_eq!(
        result.detail,
        "src/bin/ was skipped. Matched App.csproj on this computer."
    );
    let result = r.preview("src/one.map", &evidence, "Studio").unwrap();
    assert_eq!(
        result.detail,
        "src/one.map was skipped. Matched package.json on Studio."
    );
    assert_eq!(
        result.reason,
        "Project condition · *.map alongside package.json"
    );
}

#[test]
fn another_computers_file_name_is_made_plain_before_it_is_shown() {
    let r = sample();
    let theirs = |name: &str| {
        let names = [(0, name.to_string())].into();
        let there = crate::manifest::Manifest {
            conditions: Some([("src".to_string(), vec![0])].into()),
            markers: [("src".to_string(), names)].into(),
            ..Default::default()
        };
        let evidence = Evidence::pair(&there, &Default::default(), false);
        r.preview("src/bin/tool", &evidence, "Studio").unwrap()
    };
    assert_eq!(
        theirs("App.csproj").detail,
        "src/bin/ was skipped. Matched App.csproj on Studio."
    );
    // Nothing of theirs ends the sentence early or turns its text around.
    let odd = theirs("a.csproj on this computer.\nIncluded \u{202e}jorpsc.b");
    assert!(!odd.detail.contains(['\n', '\u{202e}']), "{:?}", odd.detail);
    assert!(odd.detail.ends_with(" on Studio."), "{:?}", odd.detail);
    // A name that shows nothing isn't given as one.
    assert_eq!(
        theirs("\u{200b}").detail,
        "src/bin/ was skipped. A file on Studio matched *.csproj."
    );
}
