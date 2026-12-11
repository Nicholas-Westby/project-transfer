//! What the looks build their drawing from: coloured quads and soft lines
//! in a mesh, glows, and the fixed unevenness of a hand-drawn line, from a
//! hash of where it is rather than from chance, so it is the same every
//! frame.

use egui::epaint::{Mesh, RectShape};
use egui::{Color32, CornerRadius, Pos2, Rect, Shape, vec2};

/// Adds the quad `p`, corners in order round it, coloured `c`.
pub fn quad(mesh: &mut Mesh, p: [Pos2; 4], c: [Color32; 4]) {
    let i = mesh.vertices.len() as u32;
    for (p, c) in p.into_iter().zip(c) {
        mesh.colored_vertex(p, c);
    }
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
}

/// Adds a line from `a` to `b`, `width` points across, coloured `ca` at
/// `a` and `cb` at `b`, with a pixel of soft edge each side so a slanted
/// line does not step.
pub fn line(
    mesh: &mut Mesh,
    (a, b): (Pos2, Pos2),
    width: f32,
    (ca, cb): (Color32, Color32),
    ppp: f32,
) {
    let d = (b - a).normalized();
    let n = vec2(-d.y, d.x);
    let (half, soft) = (width / 2.0, 1.0 / ppp);
    let clear = Color32::TRANSPARENT;
    let (inner, outer) = (n * half, n * (half + soft));
    quad(
        mesh,
        [a + inner, b + inner, b - inner, a - inner],
        [ca, cb, cb, ca],
    );
    quad(
        mesh,
        [a + outer, b + outer, b + inner, a + inner],
        [clear, clear, cb, ca],
    );
    quad(
        mesh,
        [a - inner, b - inner, b - outer, a - outer],
        [ca, cb, clear, clear],
    );
}

/// Adds a line through `points`, `width` across, in `color`.
pub fn polyline(mesh: &mut Mesh, points: &[Pos2], width: f32, color: Color32, ppp: f32) {
    for pair in points.windows(2) {
        line(mesh, (pair[0], pair[1]), width, (color, color), ppp);
    }
}

/// A glow: `rect` filled with `color`, its edge blurred `blur` points
/// across, half inside and half outside it. Outside `rect` it is never
/// more than half as strong as `color`.
pub fn glow(rect: Rect, radius: u8, color: Color32, blur: f32) -> Shape {
    RectShape::filled(rect, CornerRadius::same(radius), color)
        .with_blur_width(blur)
        .into()
}

/// A number from 0 to 1 that `seed` always gives.
pub fn hash(seed: u64) -> f32 {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}

/// A seed from what a drawing is of: a size, a name, a place in a list.
pub fn seed(parts: &[u64]) -> u64 {
    parts.iter().fold(0xCBF2_9CE4_8422_2325, |h, p| {
        (h ^ p).wrapping_mul(0x100_0000_01B3)
    })
}

/// A hand-drawn line from `a` to `b`: a point every `step` points or so,
/// each nudged off the straight by up to `amp` across it, by `seed`.
pub fn wobbly(a: Pos2, b: Pos2, amp: f32, step: f32, seed: u64) -> Vec<Pos2> {
    let along = b - a;
    let steps = (along.length() / step).ceil().max(1.0) as usize;
    let n = vec2(-along.y, along.x).normalized();
    (0..=steps)
        .map(|i| {
            let t = i as f32 / steps as f32;
            // The ends stay put, so corners meet.
            let nudge = match i == 0 || i == steps {
                true => 0.0,
                false => (hash(seed.wrapping_add(i as u64)) - 0.5) * 2.0 * amp,
            };
            a + along * t + n * nudge
        })
        .collect()
}

/// The corners of `r`, clockwise from the top left.
pub fn corners(r: Rect) -> [Pos2; 4] {
    [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ]
}

/// `shapes` as one mesh, tessellated as egui would at `ppp`, edges
/// smoothed by a pixel: for a shape made once and kept, such as a row of
/// scallops, rather than tessellated again every frame.
pub fn tessellated(shapes: impl IntoIterator<Item = Shape>, ppp: f32) -> Mesh {
    let options = egui::epaint::TessellationOptions::default();
    let mut t = egui::epaint::Tessellator::new(ppp, options, [1, 1], Vec::new());
    let mut mesh = Mesh::default();
    for shape in shapes {
        t.tessellate_shape(shape, &mut mesh);
    }
    mesh
}
