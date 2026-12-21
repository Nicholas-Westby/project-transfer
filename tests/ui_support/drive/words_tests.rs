use super::*;

#[test]
fn lines_name_their_copy_first_unless_they_are_for_the_driver() {
    assert_eq!(read("quit"), Ok(Line::Quit));
    assert_eq!(read("start a"), Ok(Line::Start("a".into())));
    assert_eq!(read("wait 1.5"), Ok(Line::Wait(1.5)));
    let named = |name: &str, nth| Target::Named(name.into(), nth);
    assert_eq!(
        read("a click Save note"),
        Ok(Line::To("a".into(), Ask::Click(named("Save note", None))))
    );
    assert_eq!(
        read("desk-2 click #2 Restore"),
        Ok(Line::To(
            "desk-2".into(),
            Ask::Click(named("Restore", Some(2)))
        ))
    );
    assert_eq!(
        read("a hover at 12 40.5"),
        Ok(Line::To(
            "a".into(),
            Ask::Hover(Target::At(pos2(12.0, 40.5)))
        ))
    );
    assert_eq!(
        read("a until Paired within 30"),
        Ok(Line::To("a".into(), Ask::Until("Paired".into(), 30.0)))
    );
    assert_eq!(
        read("a pick nothing"),
        Ok(Line::To("a".into(), Ask::Pick(vec![])))
    );
    // A path is as written, so a doubled backslash is a slip, but for the
    // two that a share's name starts with.
    let picked = |paths: &[&str]| {
        let paths = paths.iter().map(std::path::PathBuf::from).collect();
        Ok(Line::To("a".into(), Ask::Pick(paths)))
    };
    assert_eq!(
        read(r"a pick C:\work\seeds | \\nas\share\seeds"),
        picked(&[r"C:\work\seeds", r"\\nas\share\seeds"])
    );
    assert!(read(r"a pick C:\\work\\seeds").is_err());
    for wrong in [
        "",
        "start",
        "start Wait",
        "quit now",
        "a",
        "a fly",
        "a click",
        "a size 10 10",
    ] {
        assert!(read(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn typed_text_keeps_its_spaces_and_reads_its_escapes() {
    let typed = |line: &str| match read(line) {
        Ok(Line::To(_, Ask::Type(text))) => text,
        other => panic!("{other:?}"),
    };
    assert_eq!(typed("a type  two  spaces "), " two  spaces ");
    assert_eq!(typed(r"a type one\ntwo\tthree\\"), "one\ntwo\tthree\\");
    assert_eq!(typed(r"a type zero\u{200b}width"), "zero\u{200b}width");
    assert!(read(r"a type \q").is_err());
    assert!(read(r"a type \u{d800}").is_err());
}

#[test]
fn a_chord_holds_keys_as_this_system_names_them() {
    let (held, key) = chord("Ctrl+Shift+Tab").unwrap();
    assert_eq!(key, Key::Tab);
    assert!(held.ctrl && held.shift);
    assert_eq!(held.command, !cfg!(target_os = "macos"));
    let (held, _) = chord("Cmd+A").unwrap();
    assert!(held.command);
    assert_eq!(held.mac_cmd, cfg!(target_os = "macos"));
    assert_eq!(chord("Enter"), Ok((Modifiers::NONE, Key::Enter)));
    assert!(chord("Hyper+A").is_err());
    assert!(chord("Ctrl+").is_err());
}
