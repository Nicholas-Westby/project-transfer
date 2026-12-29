use super::super::file_layout::tests::{lines, shown};
use super::super::file_marks::shown_line;
use super::super::file_panes::tests::frame;
use super::*;
use egui::Color32;

/// How wide the lines of a text are drawn, which no font tells of a sign by
/// itself: words, code, signs of several letters, and what is drawn wider
/// than its font says or in no font at all.
const LINES: [&str; 6] = [
    "beds: 4,\twatered «every» evening — fi ffl != -> 🌱 春に豆をまく。Ünïcödé ",
    "one 👨\u{200D}👩\u{200D}👧 went and 👨🏽\u{200D}🌾 stayed ",
    "🇩🇪🇫🇷🇮🇹🇪🇸",
    "春に\u{3000}豆を\u{3000}まく。",
    "cafe\u{301}s\tto re\u{301}\tbuild ",
    "\u{301}an accent of no letter,\rand\rlines\rof\ran\rold\rMac ",
];

/// Has `check` look at each of `LINES`, many times over, at several
/// densities.
fn each_line(check: impl Fn(&Ui, &str)) {
    for pixels in [1.0, 1.25, 1.5, 1.75, 2.0, 2.5] {
        let ctx = egui::Context::default();
        super::super::theme::install(&ctx);
        ctx.set_pixels_per_point(pixels);
        // The fonts are there from the next frame on.
        frame(&ctx, vec![], |_| {});
        frame(&ctx, vec![], |ui| {
            LINES.iter().for_each(|line| check(ui, &line.repeat(12)));
        });
    }
}

/// How wide `text` is drawn. The blank a row ends at can be past its edge.
fn drawn(ui: &Ui, text: &str) -> f32 {
    let text = shown_line(text).trim_end().to_owned();
    let galley = ui.painter().layout_no_wrap(text, font(), Color32::WHITE);
    galley.size().x
}

/// Where a row ends goes by how wide its characters are said to be. One
/// drawn wider would be cut off at the edge of its copy.
#[test]
fn no_row_is_drawn_wider_than_it_was_worked_out_to_be() {
    each_line(|ui, line| {
        let shown = shown(line, line);
        let (lines, open) = (lines(&shown), BTreeSet::new());
        let write = |pen: &mut Pen<'_>| Layout::wrapped(&lines, pen, &open);
        let layout = written(ui, 1, line, 300.0, &open, write);
        let rows = layout.pieces.iter().map(|p| &line[p.at[0].clone()]);
        let widest = rows.map(|row| drawn(ui, row)).fold(0.0, f32::max);
        assert!(layout.pieces.len() > 1, "{line}");
        assert!((200.0..300.5).contains(&widest), "{widest}: {line}");
    });
}

/// Only so many signs are drawn to be measured.
#[test]
fn rows_with_more_signs_than_are_measured_are_not_cut_off() {
    let accent = |n: usize| char::from_u32(0x300 + (n % 70) as u32).unwrap();
    let sign = |n: usize| {
        let letter = char::from(b'a' + (n % 26) as u8);
        [letter, accent(n / 26), accent(n / 26 / 70)]
    };
    let line: String = (0..DRAWN + 1_000).flat_map(sign).collect();
    let ctx = egui::Context::default();
    super::super::theme::install(&ctx);
    frame(&ctx, vec![], |_| {});
    frame(&ctx, vec![], |ui| {
        // One that both have would be folded.
        let shown = shown(&line, "");
        let (lines, open) = (lines(&shown), BTreeSet::new());
        let write = |pen: &mut Pen<'_>| Layout::wrapped(&lines, pen, &open);
        let layout = written(ui, 1, "many", 300.0, &open, write);
        let rows: Vec<_> = layout.pieces.iter().map(|p| p.at[0].clone()).collect();
        // The later ones can be short, as an accent counts for itself in them.
        for (at, least) in [(&rows[1], 200.0), (&rows[rows.len() - 2], 50.0)] {
            let wide = drawn(ui, &line[at.clone()]);
            assert!((least..300.5).contains(&wide), "{wide} at {at:?}");
        }
    });
}

/// The copies scroll as far sideways as their rows are said to be wide.
#[test]
fn a_line_on_one_row_shows_to_its_end() {
    each_line(|ui, line| {
        let shown = shown(line, line);
        let two = Two {
            lines: lines(&shown),
            names: ["a", "b"],
            whose: ["here", "there"],
            in_order: false,
            opened: egui::util::hash(line),
            wrap: false,
        };
        let (room, _) = Room::new(ui, &two, 200.0, &BTreeSet::new());
        let (wide, drawn) = (room.wide - room.number, drawn(ui, line));
        assert!(drawn <= wide, "{drawn} in {wide}: {line}");
    });
}
