//! What a frame costs in each theme against Dark, which draws nothing but
//! its colours: the shapes handed to the painter and the vertices and
//! indices they come to. A theme may add its drawing, within a budget,
//! and never more per row of a long list; and an idle window asks for no
//! repaint sooner in any theme than in Dark. Times are measured outside
//! the suite, where they cannot make it flaky.
//!
//! Each screen is one window shown in each look in turn, as its user does
//! from Settings: setting a window up costs more than measuring it.

use crate::ui_support::batch::id;
use crate::ui_support::pixels::{each_look, themes};
use crate::ui_support::{FakeBackend, NoPicker, SIZE, build, changed, sample_preview};
use egui::epaint::{Primitive, Shape};
use egui::{Color32, Pos2, ViewportId};
use egui_kittest::Harness;
use project_transfer::core::{TransferState, UiState};
use project_transfer::model::ThemeChoice;
use project_transfer::ui::App;
use std::time::Duration;

/// What a theme may add to a frame over Dark, all its drawing together.
/// Shapes: a tiled texture or a cached mesh per part (five), a glow under
/// each filled button (six at most on a screen), the focused control's
/// glow and a few edges and marks (the shown row, headings, the bar's and
/// the sheets' edges); 40 leaves room. Vertices: a tiled texture is 4, a
/// blurred glow a ring of about 100, a hand-drawn outline in two wobbly
/// passes about 400 and a cached grid or floor up to 1500, so 4000 is a
/// few outlines and a grid more than any look draws, and small beside the
/// tens of thousands of the frame's text. Indices: a strip has about one
/// and a half per vertex, but an outline round a rounded rectangle, a
/// feathered strip, about five: a look that outlines its filled buttons,
/// headings, shown row and focus heavily, as Cartoon does, comes to some
/// 7500 over Dark on a sheet, and with an ink edge round each ticked box
/// in sight to some 8100 on a long preview.
const MORE: [usize; 3] = [40, 4_000, 9_000];
/// What a theme may add per row of a long list over what Dark adds: none.
/// The slack is rounding where text meets a glow's edge.
const MORE_PER_LIST: [i64; 3] = [2, 64, 96];

const WHAT: [&str; 3] = ["shapes", "vertices", "indices"];

/// How a screen's state is set.
type Set = fn(&mut UiState);

fn none(_: &mut UiState) {}

fn preview(s: &mut UiState) {
    s.transfer = TransferState::Ready(sample_preview(s));
}

/// `more` projects added to the list.
fn more_projects(s: &mut UiState, more: u128) {
    let one = s.projects[1].clone();
    for n in 0..more {
        let mut p = one.clone();
        p.id = id(5_000 + n);
        p.name = format!("tide-tables-{n}");
        s.projects.push(p);
    }
}

/// Eight more projects: the list grows and still ends in the window.
fn more_rows(s: &mut UiState) {
    more_projects(s, 8);
}

/// Sixty more projects: the list runs far past the window.
fn long_list(s: &mut UiState) {
    more_projects(s, 60);
}

/// A hundred and twenty more, all of the rest past the window too.
fn longer_list(s: &mut UiState) {
    more_projects(s, 120);
}

/// A preview of two hundred more changed files.
fn long_preview(s: &mut UiState) {
    more_files(s, 200);
}

/// Four hundred more: past the window as far again.
fn longer_preview(s: &mut UiState) {
    more_files(s, 400);
}

fn more_files(s: &mut UiState, more: usize) {
    let mut p = sample_preview(s);
    for n in 0..more {
        p.folders[0]
            .plan
            .changes
            .push(changed(&format!("data/samples/sample-{n:03}.csv")));
    }
    s.transfer = TransferState::Ready(p);
}

/// What a settled frame of the screen `set` costs at `ppp` in each look.
fn costs(set: Set, ppp: f32) -> Costs {
    let fake = FakeBackend::seeded();
    fake.update(set);
    let mut h = build(fake.clone(), Box::new(NoPicker), SIZE, ppp, false);
    h.run_ok();
    let mut all = Vec::new();
    each_look(&fake, &mut h, |_, theme, h| {
        all.push((theme, measure(h, ppp)))
    });
    Costs(all)
}

/// Each look's shapes, vertices and indices on a screen.
struct Costs(Vec<(ThemeChoice, [usize; 3])>);

impl Costs {
    fn of(&self, theme: ThemeChoice) -> [usize; 3] {
        let found = self.0.iter().find(|(t, _)| *t == theme);
        found.expect("every look measured").1
    }
}

/// Shapes, vertices and indices of the frame `h` drew last.
fn measure(h: &Harness<'static, App>, ppp: f32) -> [usize; 3] {
    let shapes = h.output().shapes.clone();
    let mut out = [count(shapes.iter().map(|c| &c.shape)), 0, 0];
    for p in h.ctx.tessellate(shapes, ppp) {
        if let Primitive::Mesh(m) = p.primitive {
            out[1] += m.vertices.len();
            out[2] += m.indices.len();
        }
    }
    out
}

/// How many shapes `shapes` hand the painter: a look draws a part's
/// drawing as one list of them, each counted.
fn count<'a>(shapes: impl Iterator<Item = &'a Shape>) -> usize {
    shapes
        .map(|s| match s {
            Shape::Vec(inside) => count(inside.iter()),
            Shape::Noop => 0,
            _ => 1,
        })
        .sum()
}

#[test]
fn the_count_sees_into_a_list_of_shapes() {
    let dot = || Shape::circle_filled(Pos2::ZERO, 1.0, Color32::RED);
    let list = Shape::Vec(vec![dot(), Shape::Vec(vec![dot(), dot()]), Shape::Noop]);
    assert_eq!(count([dot(), list].iter()), 4);
}

#[test]
fn every_theme_draws_within_its_budget_over_dark() {
    let screens: [(&str, Set); 4] = [
        ("main window", none),
        ("preview", preview),
        ("long list", long_list),
        ("long preview", long_preview),
    ];
    let mut over = Vec::new();
    for ppp in [1.0, 2.0] {
        for (screen, set) in screens {
            let all = costs(set, ppp);
            let dark = all.of(ThemeChoice::Dark);
            for (tag, theme) in themes() {
                let this = all.of(theme);
                let extra = |k: usize| this[k] as i64 - dark[k] as i64;
                println!(
                    "{tag:<13} {screen:<13} {ppp}x: {:+} shapes, {:+} vertices, {:+} indices over Dark",
                    extra(0),
                    extra(1),
                    extra(2)
                );
                for k in 0..3 {
                    if this[k] > dark[k] + MORE[k] {
                        over.push(format!(
                            "{tag}, {screen} at {ppp}x: {} {} against {} in Dark",
                            this[k], WHAT[k], dark[k]
                        ));
                    }
                }
            }
        }
    }
    assert!(over.is_empty(), "{}", over.join("\n"));
}

/// Rows in sight and rows past the window's foot each cost what they do
/// in Dark. Each list is compared with a longer one that ends in the same
/// place, in sight or past the foot, so what is in sight changes only by
/// the rows added: a control that scrolled away would take its own cost
/// along, which differs as looks round their corners, and a look that
/// keeps room of its own moves what a cut-off list shows.
#[test]
fn a_long_list_costs_no_more_per_row_than_in_dark() {
    for (short, long, list) in [
        (none as Set, more_rows as Set, "project list"),
        (long_list, longer_list, "project list past the window"),
        (long_preview, longer_preview, "preview past the window"),
    ] {
        let (short, long) = (costs(short, 1.0), costs(long, 1.0));
        let grew = |theme| {
            let (a, b) = (short.of(theme), long.of(theme));
            [0, 1, 2].map(|k| b[k] as i64 - a[k] as i64)
        };
        let dark = grew(ThemeChoice::Dark);
        for (tag, theme) in themes() {
            let this = grew(theme);
            for k in 0..3 {
                assert!(
                    this[k] - dark[k] <= MORE_PER_LIST[k],
                    "{tag}: a long {list} adds {} {}, against {} in Dark",
                    this[k],
                    WHAT[k],
                    dark[k]
                );
            }
        }
    }
}

/// When the window asks to be drawn again in each look, once settled
/// with no input.
fn next_repaints() -> Vec<(ThemeChoice, Duration)> {
    let fake = FakeBackend::seeded();
    let mut h = build(fake.clone(), Box::new(NoPicker), SIZE, 1.0, false);
    h.run_ok();
    let mut all = Vec::new();
    each_look(&fake, &mut h, |tag, theme, h| {
        assert!(h.run_ok().is_some(), "{tag} keeps asking to be drawn");
        h.step();
        let out = h.output().viewport_output.get(&ViewportId::ROOT).cloned();
        all.push((theme, out.expect("the window's own output").repaint_delay));
    });
    all
}

#[test]
fn an_idle_window_asks_for_no_repaint_in_any_theme() {
    let all = next_repaints();
    let of = |theme| all.iter().find(|(t, _)| *t == theme).expect("every look").1;
    let dark = of(ThemeChoice::Dark);
    for (tag, theme) in themes() {
        let this = of(theme);
        assert!(this > Duration::ZERO, "{tag} asks to be drawn at once");
        assert!(this >= dark, "{tag} asks in {this:?}, Dark in {dark:?}");
    }
}
