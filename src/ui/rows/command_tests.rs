use super::super::tests::frames;
use super::*;
use crate::core::CommandRun;
use crate::ui::output_reveal::Panel;
use crate::ui::outputs::Outputs;
use crate::ui::{run_slot, tips};
use egui::{Context, Id, Rect};

const SCRIPT: &str = "cargo test --all --release -- --nocapture --test-threads 1";
const BADGES: [&str; 2] = ["Shared", "Runs for Desktop Swift Heron"];
const NOTE: &str = "Made on Windows";
const VERBS: [&str; 2] = ["Edit", "Delete"];
const MORE: [&str; 5] = ["Stop", "History", "Unlink", "Edit", "Delete"];

/// A part of a row, by what it says.
struct Part {
    said: String,
    rect: Rect,
    id: Id,
}

struct Row {
    parts: Vec<Part>,
    /// Where the list ends at the right, and the row at the bottom.
    edge: f32,
    bottom: f32,
}

impl Row {
    fn part(&self, said: &str) -> &Part {
        let found = self.parts.iter().find(|p| p.said == said);
        found.unwrap_or_else(|| panic!("no {said}"))
    }

    fn at(&self, said: &str) -> Rect {
        self.part(said).rect
    }

    /// Fails unless every part ends in the list, clear of the others, and
    /// is as wide as in `whole`, the script aside.
    fn fits(&self, whole: &Row, when: &str) {
        for (n, Part { said, rect, .. }) in self.parts.iter().enumerate() {
            assert!(rect.right() <= self.edge + 0.5, "{said} {when}: {rect:?}");
            for other in &self.parts[n + 1..] {
                let both = rect.intersect(other.rect);
                let clear = both.width() <= 0.0 || both.height() <= 0.0;
                assert!(clear, "{said} and {} {when}: {rect:?}", other.said);
            }
            let wide = whole.at(said).width();
            let cut = said != "script" && rect.width() < wide - 0.5;
            assert!(!cut, "{said} {when}: {} of {wide}", rect.width());
        }
    }
}

/// A row in a list `width` points wide, with its parts in the order they
/// are made.
fn row(ui: &mut Ui, width: f32, run: &str, badges: &[&str], verbs: &[&str]) -> Row {
    ui.set_max_width(width);
    let part = |said: &str, r: Response| Part {
        said: said.into(),
        rect: r.rect,
        id: r.id,
    };
    let (mut parts, does) = command(
        ui,
        "a row",
        |ui, after| {
            let mut parts = vec![part("Run", ui.button(format!("▶ {run}")))];
            for b in badges {
                parts.push(part(b, tips::badge(ui, b, "What it means.")));
            }
            let note = RichText::new(NOTE).small();
            let behind = widgets::text_width(ui, note.clone()) + ui.spacing().item_spacing.x;
            let look = |t: &str| RichText::new(t).monospace();
            parts.push(part("script", script(ui, SCRIPT, look, behind, after)));
            parts.push(part(NOTE, words(ui, note)));
            parts
        },
        |links| {
            let mut draw = |v: &&str| part(v, links.link(true, v, v, None).unwrap());
            verbs.iter().map(&mut draw).collect::<Vec<_>>()
        },
    );
    parts.extend(does);
    Row {
        parts,
        edge: ui.max_rect().right(),
        bottom: ui.min_rect().bottom(),
    }
}

fn drawn(ctx: &Context, width: f32, badges: &[&str], verbs: &[&str]) -> Row {
    frames(ctx, 2, |ui| row(ui, width, "Run the tests", badges, verbs)).0
}

/// From about the narrowest list the window can have to a wide one.
fn widths() -> impl Iterator<Item = f32> {
    (220..=900).step_by(10).map(|w| w as f32)
}

#[test]
fn everything_but_the_script_is_whole_at_every_width() {
    let ctx = Context::default();
    let whole = drawn(&ctx, 2000.0, &BADGES, &VERBS);
    for width in widths() {
        let row = drawn(&ctx, width, &BADGES, &VERBS);
        row.fits(&whole, &format!("in {width}"));
        // What can be done with it ends the row, at the list's edge.
        let (edit, delete) = (row.at("Edit"), row.at("Delete"));
        let apart = (delete.right() - row.edge).abs();
        assert!(apart < 0.5, "in {width}: {delete:?}, {}", row.edge);
        assert_eq!(edit.center().y, delete.center().y, "in {width}");
        assert!(row.bottom - delete.bottom() < 6.0, "in {width}");
    }
}

#[test]
fn enough_of_the_script_shows_to_tell_it_by() {
    let ctx = Context::default();
    // It ends before the letter that no longer fits.
    let letter = 10.0;
    for width in widths() {
        for badges in [&BADGES[..], &BADGES[1..], &[]] {
            let shown = drawn(&ctx, width, badges, &VERBS).at("script").width();
            assert!(shown >= TELLING - letter, "{shown} in {width}, {badges:?}");
        }
    }
}

#[test]
fn a_row_that_fits_is_one_line() {
    let ctx = Context::default();
    let row = drawn(&ctx, 900.0, &BADGES, &VERBS);
    let run = row.at("Run");
    for p in &row.parts {
        let off = (p.rect.center().y - run.center().y).abs();
        assert!(off <= 1.0, "{}: {:?}, {run:?}", p.said, p.rect);
    }
    assert!((row.bottom - run.bottom()).abs() < 1.0, "{}", row.bottom);
}

#[test]
fn a_row_with_nothing_more_to_do_leaves_no_room_for_it() {
    let ctx = Context::default();
    for width in widths() {
        let row = drawn(&ctx, width, &BADGES, &[]);
        let last = row.at(NOTE);
        // As much as is under small text in a line of buttons.
        assert!(row.bottom - last.bottom() < 6.0, "in {width}: {last:?}");
    }
}

#[test]
fn a_name_or_a_badge_longer_than_a_line_goes_on_to_the_next() {
    let ctx = Context::default();
    let long = "Runs for the computer in the greenhouse at the far end";
    let (row, _) = frames(&ctx, 2, |ui| row(ui, 160.0, long, &[long], &VERBS));
    let line = ctx.global_style().spacing.interact_size.y;
    for said in ["Run", long] {
        let r = row.at(said);
        assert!(r.right() <= row.edge + 0.5, "{said}: {r:?}, {}", row.edge);
        assert!(r.height() > line, "{said} is cut: {r:?}");
    }
}

#[test]
fn verbs_after_words_longer_than_a_line_get_one_of_their_own() {
    let ctx = Context::default();
    let long = "Update Project Transfer on this computer to use it.";
    let ((said, edit), _) = frames(&ctx, 2, |ui| {
        ui.set_max_width(160.0);
        let say = |ui: &mut Ui, _: &mut Behind| words(ui, RichText::new(long)).rect;
        command(ui, "a row", say, |links| {
            widgets::quiet(links.ui, "Edit", None).rect
        })
    });
    assert!(said.height() > 20.0, "it takes several lines: {said:?}");
    assert!(edit.top() >= said.bottom(), "{edit:?} under {said:?}");
}

#[test]
fn more_verbs_than_a_line_holds_go_on_to_the_next() {
    let ctx = Context::default();
    let whole = drawn(&ctx, 2000.0, &[], &MORE);
    let row = drawn(&ctx, 160.0, &[], &MORE);
    row.fits(&whole, "in 160");
    let (stop, delete) = (row.at("Stop"), row.at("Delete"));
    assert!(delete.top() > stop.bottom(), "{stop:?}, {delete:?}");
}

#[test]
fn verbs_that_fit_a_line_again_go_back_to_the_edge() {
    let ctx = Context::default();
    drawn(&ctx, 160.0, &[], &MORE);
    let row = drawn(&ctx, 160.0, &[], &VERBS);
    let delete = row.at("Delete");
    assert!((delete.right() - row.edge).abs() < 0.5, "{delete:?}");
}

#[test]
fn a_further_line_keeps_the_usual_distance() {
    let ctx = Context::default();
    // The badge that names a computer goes on to the second line.
    let row = drawn(&ctx, 230.0, &BADGES[1..], &VERBS);
    let line = ctx.global_style().spacing.interact_size.y;
    let usual = ctx.global_style().spacing.item_spacing.y;
    let apart = row.at(BADGES[1]).center().y - row.at("Run").center().y;
    assert!((apart - line - usual).abs() < 1.0, "{apart}");
}

#[test]
fn a_row_is_in_place_before_it_shows() {
    let ctx = Context::default();
    let one = |verbs: &[&str]| {
        frames(&ctx, 1, |ui| {
            row(ui, 400.0, "Run the tests", &BADGES, verbs)
        })
    };
    // One seen for the first time, one that has a verb more, one as it was.
    for (verbs, wants) in [(&VERBS[..], 2), (&MORE[2..], 2), (&MORE[2..], 1)] {
        let (row, passes) = one(verbs);
        assert_eq!(passes, wants, "{verbs:?}");
        let delete = row.at("Delete");
        assert!(
            (delete.right() - row.edge).abs() < 0.5,
            "{verbs:?}: {delete:?}"
        );
    }
}

#[test]
fn a_verb_stays_the_same_one_as_the_badges_change() {
    let ctx = Context::default();
    let before = drawn(&ctx, 400.0, &BADGES, &VERBS).part("Delete").id;
    let after = drawn(&ctx, 400.0, &[], &VERBS).part("Delete").id;
    assert_eq!(before, after, "the keyboard would lose its place");
}

/// The words on it are cut short in a narrow row, with Stop beside them.
#[test]
fn a_run_for_another_computer_makes_no_row_taller() {
    let ctx = Context::default();
    let run = CommandRun::started(Some("Laptop Quiet Finch".into()));
    let tall = |width: f32, run: Option<&CommandRun>| {
        let panel = Panel::Here(uuid::Uuid::nil());
        let last = run_slot::Last {
            run,
            on: None,
            panel,
        };
        let drawn = frames(&ctx, 2, |ui| {
            ui.set_max_width(width);
            let wide = run_slot::width(ui);
            let run = |ui: &mut Ui, _: &mut Behind| ui.button("Run");
            command(ui, "a row", run, |links| {
                run_slot::draw(links, &mut Outputs::default(), last, "Backup", wide);
                for verb in &MORE[1..] {
                    links.link(true, verb, verb, None);
                }
            });
            ui.min_rect().height()
        });
        drawn.0
    };
    let widths = (640..=1600).map(|quarters| quarters as f32 / 4.0);
    let taller = widths.filter(|&width| tall(width, Some(&run)) > tall(width, None) + 1.0);
    assert_eq!(taller.collect::<Vec<_>>(), Vec::<f32>::new());
}
