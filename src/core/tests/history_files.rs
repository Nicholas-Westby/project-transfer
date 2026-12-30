//! What the history keeps of the files of a run here: a preview of each as
//! it was when the run began, which the copies the command got don't
//! outlast.

use super::chains::{done, run, save};
use super::*;
use crate::chain::testing::{chain, step};
use crate::chain::{Args, Until};
use crate::command_text::CommandText;
use crate::commands::command_hash;
use crate::core::Kept;
use crate::input_types::{InputType, TypedInput};
use crate::model::{Command, ProjectId, groups::Row};
use crate::pictures::samples::{quarters, stored};
use crate::run_files::{Look, Preview};

/// Adds a command that changes the first file it gets.
fn spoil(f: &Fixture, p: ProjectId) -> Command {
    let line = match cfg!(windows) {
        true => "Set-Content -LiteralPath $INPUT_NOTES changed",
        false => "echo changed > \"$INPUT_NOTES\"",
    };
    let line = format!("{line}; echo \"$INPUT_SHOTS\"");
    let typed = |var: &str, id: &str| TypedInput {
        var: var.into(),
        kind: InputType::builtin(id),
    };
    let text = CommandText::new("Spoil", line).typed(vec![
        typed("INPUT_NOTES", "file"),
        typed("INPUT_SHOTS", "files"),
    ]);
    f.act(Action::AddCommand(p, text));
    f.project().commands.last().unwrap().clone()
}

/// Notes and a picture for `spoil`.
fn files(f: &Fixture) -> Vec<(String, Vec<PathBuf>)> {
    let notes = f.dir.path().join("notes.md");
    std::fs::write(&notes, "ready\n").unwrap();
    let shot = f.dir.path().join("login.png");
    let image = quarters([800, 600], [[90; 3]; 4]);
    std::fs::write(&shot, stored(&image, image::ImageFormat::Png)).unwrap();
    vec![
        ("INPUT_NOTES".into(), vec![notes]),
        ("INPUT_SHOTS".into(), vec![shot]),
    ]
}

/// A file of a run: its input, its name and its preview.
type Shown = (String, String, Arc<Preview>);

/// The files of the newest run of `row`, once all of them have a preview.
fn previews(f: &Fixture, p: ProjectId, row: Row) -> Vec<Shown> {
    let made = |s: &UiState| -> Option<Vec<Shown>> {
        let past = s.history.recent(p, row).next()?;
        let each = past.files.iter().map(|file| match file.kept() {
            Kept::Preview(preview) => Some((file.input.clone(), file.name.clone(), preview)),
            _ => None,
        });
        each.collect()
    };
    wait_until(&f.core, "the previews", |s| made(s).is_some());
    made(&f.core.state()).unwrap()
}

fn is_text(preview: &Preview, text: &str) -> bool {
    matches!(&preview.look, Look::Text(e) if e.text == text)
}

#[test]
fn a_run_shows_what_its_files_were_as_it_began() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let c = spoil(&f, p.id);
    let hash = Some(command_hash(&c));
    f.act(Action::RunCommand(p.id, c.id, hash, vec![], files(&f)));
    assert_eq!(done(&f, c.id), RunStatus::Exited(Some(0)));
    let kept = previews(&f, p.id, Row::Here(c.id));
    let named: Vec<_> = kept.iter().map(|(i, n, _)| (&**i, &**n)).collect();
    let both = [("INPUT_NOTES", "notes.md"), ("INPUT_SHOTS", "login.png")];
    assert_eq!(named, both);
    assert!(is_text(&kept[0].2, "ready"));
    let Look::Picture(shot) = &kept[1].2.look else {
        panic!("no picture")
    };
    assert_eq!(shot.facts(), "800 × 600 PNG");
    // Its paths have no place among the values.
    let s = f.core.state();
    let past = s.history.recent(p.id, Row::Here(c.id)).next().unwrap();
    assert!(past.parameters.is_empty(), "{:?}", past.parameters);
    // Clearing the history leaves nothing of them.
    let weak = Arc::downgrade(&kept[1].2);
    drop((kept, s));
    f.act(Action::ClearHistory(p.id, Row::Here(c.id)));
    wait_until(&f.core, "the previews to go", |_| weak.upgrade().is_none());
}

/// Its steps have an entry each time they run. The files are read once.
#[test]
fn a_chain_and_each_run_of_its_steps_share_the_previews() {
    let f = Fixture::new();
    let p = f.create("Garden", "app");
    let c = spoil(&f, p.id);
    let p = f.project();
    let steps = chain([step(c.id).times(Until::Count, 2)]);
    let whole = save(&f, &p, steps);
    let args = Args {
        files: files(&f),
        ..Default::default()
    };
    f.act(run(&p, &whole, vec![args]));
    assert_eq!(done(&f, whole.id), RunStatus::Exited(Some(0)));
    let kept = previews(&f, p.id, Row::Here(whole.id));
    let named: Vec<_> = kept.iter().map(|(i, n, _)| (&**i, &**n)).collect();
    let both = [
        ("1.INPUT_NOTES", "notes.md"),
        ("1.INPUT_SHOTS", "login.png"),
    ];
    assert_eq!(named, both);
    assert!(is_text(&kept[0].2, "ready"));
    let s = f.core.state();
    let runs: Vec<_> = s.history.recent(p.id, Row::Here(c.id)).collect();
    assert_eq!(runs.len(), 2);
    for past in runs {
        assert_eq!(past.files.len(), 2);
        for (file, (input, name, preview)) in past.files.iter().zip(&kept) {
            assert_eq!(format!("1.{}", file.input), *input);
            assert_eq!(file.name, *name);
            let Kept::Preview(same) = file.kept() else {
                panic!("a step has no preview of {name}")
            };
            assert!(Arc::ptr_eq(&same, preview));
        }
    }
}
