use super::*;

fn line(text: &str, open: bool) -> CommandOutput {
    CommandOutput::Line {
        stderr: false,
        text: text.into(),
        open,
    }
}

#[test]
fn a_step_that_ends_in_the_middle_of_a_line_has_it_ended() {
    let (tx, mut rx) = mpsc::channel(8);
    let mut pieces = Pieces::to(Some(tx));
    let all = [line("one", false), line("tw", true), line("o", true)];
    all.iter().for_each(|out| pieces.pass(out));
    pieces.pass(&CommandOutput::Exited {
        code: Some(0),
        took: Default::default(),
    });
    drop(pieces);
    let mut passed = Vec::new();
    while let Ok(out) = rx.try_recv() {
        passed.push(out);
    }
    assert_eq!(
        passed,
        [line("one", false), line("tw", true), line("o", false)]
    );
}
