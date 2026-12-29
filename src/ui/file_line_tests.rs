use super::super::file_panes::tests::frame;
use super::*;

fn line(text: &str) -> Line<'_> {
    Line {
        number: 7,
        goes_on: false,
        mark: Mark::Changed,
        text,
        parts: Vec::new(),
    }
}

#[test]
fn a_line_is_said_with_its_number_and_what_it_is_beside_the_other_copy() {
    let of = |mark, goes_on| {
        let line = Line {
            mark,
            goes_on,
            ..line("grow();")
        };
        said(&line, "on Desk", "grow();")
    };
    assert_eq!(of(Mark::Same, false), "Line 7: grow();");
    assert_eq!(of(Mark::Changed, false), "Line 7, changed: grow();");
    assert_eq!(of(Mark::Only, false), "Line 7, only on Desk: grow();");
    // Its later rows are parts of the same line.
    assert_eq!(of(Mark::Same, true), "Line 7 goes on: grow();");
    assert_eq!(of(Mark::Changed, true), "Line 7 goes on, changed: grow();");
}

#[test]
fn what_differs_in_a_line_is_said_in_words() {
    let text = "every second evening, once";
    assert_eq!(
        words(text, &[6..12, 22..26]).as_deref(),
        Some("second, once")
    );
    // Where it lacks something, there is nothing of it to say.
    assert_eq!(words(text, std::slice::from_ref(&(6..6))), None);
    assert_eq!(words(text, &[]), None);
}

/// Has `check` look at `text` as a row shows it.
fn drawn(text: &str, check: impl Fn(&Ui, &Galley)) {
    let ctx = egui::Context::default();
    super::super::theme::install(&ctx);
    // The fonts are there from the next frame on.
    frame(&ctx, vec![], |_| {});
    frame(&ctx, vec![], |ui| {
        check(ui, &laid_out(ui, text.to_string()));
    });
}

/// On the edge of a letter it would look like a part of it.
#[test]
fn the_sign_for_what_is_missing_stands_clear_of_the_letters() {
    drawn("sugar snap peas", |ui, text| {
        let wide = glyph_width(ui, 'a');
        let at = |n| across(ui, text, &(n..n)).center() / wide;
        // Letters are drawn from a whole pixel on.
        let near = |a: f32, b: f32| assert!((a - b).abs() * wide < 1.0, "{a} is not {b}");
        // In the blank before "peas", and in the one after "sugar".
        near(at(11), 10.5);
        near(at(5), 5.5);
        // Between two letters.
        near(at(2), 2.0);
        // Before the first, in the room the numbers leave.
        near(at(0), -THIN / wide);
        // After the last, where nothing else is.
        assert!(at(15) > 15.0 && (at(15) - 15.0) * wide < PAD);
    });
}

/// egui has more places than letters for a word that is written from right to
/// left, which puts all that follows it out of step.
#[test]
fn what_differs_is_marked_where_it_is_in_a_line_of_arabic() {
    // The app's fonts have no such letters. Where the system has them, blanks
    // are still drawn in the app's, as these seedlings are here in another.
    let words = ["ماء", "الحديقة", "كل", "مساء"];
    let text = words.join("🌱");
    let all = text.chars().count();
    drawn(&text, |ui, galley| {
        let glyphs = &galley.rows[0].glyphs;
        assert!(glyphs.len() > all, "nothing to put right");
        let third = glyphs.iter().filter(|g| g.chr == '🌱').nth(2).unwrap();
        let last = across(ui, galley, &(all - words[3].chars().count()..all));
        assert!((last.min - third.max_x()).abs() < 1.0, "{last:?}");
        assert!((last.max - galley.size().x).abs() < 1.0, "{last:?}");
    });
}
