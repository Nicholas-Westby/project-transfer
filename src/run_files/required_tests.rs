//! An input that takes files and must have at least one.

use super::*;
use crate::input_types::InputType;
use crate::protocol::SentFile;

#[test]
fn an_input_that_must_have_files_takes_one_or_more() {
    let shots = TypedInput {
        var: "INPUT_SHOTS".into(),
        kind: InputType::builtin("files").required(),
    };
    let inputs = file_inputs("cp -R \"$INPUT_SHOTS\"/. docs/shots/", &[shots]);
    assert_eq!(inputs[0].takes, Files::AtLeastOne);
    let dir = tempfile::tempdir().unwrap();
    let [one, two] = ["login.png", "home.png"].map(|name| {
        let path = dir.path().join(name);
        std::fs::write(&path, b"png").unwrap();
        path
    });
    for paths in [vec![one.clone()], vec![one, two]] {
        let count = paths.len();
        let chosen = vec![("INPUT_SHOTS".to_string(), paths)];
        assert_eq!(
            gather(&inputs, &chosen, Os::Linux, Origin::Afar)
                .unwrap()
                .len(),
            count
        );
    }
    let none = [vec![], vec![("INPUT_SHOTS".to_string(), vec![])]];
    for chosen in none {
        let problems = gather(&inputs, &chosen, Os::Linux, Origin::Afar).unwrap_err();
        assert_eq!(said(&problems), "INPUT_SHOTS: It needs at least one file.");
    }
    // The computer that runs the command holds a run to the same, and the
    // command gets the folder they are in, as it does for any number.
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(home.path());
    let problems = store.room(&inputs, &[], "Desk", Origin::Afar).unwrap_err();
    assert_eq!(said(&problems), "INPUT_SHOTS: It needs at least one file.");
    let sent = SentFile {
        var: "INPUT_SHOTS".into(),
        name: "login.png".into(),
        size: 1,
    };
    let folder = store.room(&inputs, &[sent], "Desk", Origin::Afar).unwrap();
    let values = folder.values();
    assert!(values[0].1.ends_with('1'), "{values:?}");
}
