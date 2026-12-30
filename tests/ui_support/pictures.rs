//! Pictures for the tests and the screens, painted as they run: the plan of
//! a garden as two computers have it, an icon one can see through, and what
//! a video shows.

use image::codecs::gif::GifEncoder;
use image::{Frame, ImageFormat, Rgba, RgbaImage};
use project_transfer::net::FilePart;
use project_transfer::pictures::{Picture, kind};
use project_transfer::viewer::{Got, Shown};
use std::io::Cursor;
use std::sync::LazyLock;

type Color = [u8; 3];

/// Something to paint on, with a unit of ten pixels.
struct Canvas {
    image: RgbaImage,
    unit: f32,
}

impl Canvas {
    fn new(wide: u32, high: u32, color: [u8; 4]) -> Canvas {
        Canvas {
            image: RgbaImage::from_pixel(wide, high, Rgba(color)),
            unit: 10.0,
        }
    }

    /// Paints what `away` is under half a pixel from, by how far each pixel
    /// in the box from `min` to `max` is from its edge.
    fn paint(
        &mut self,
        (min, max): ([f32; 2], [f32; 2]),
        color: Color,
        away: impl Fn(f32, f32) -> f32,
    ) {
        let (wide, high) = self.image.dimensions();
        let to = |v: f32, most: u32| (v.max(0.0) as u32).min(most);
        for y in to(min[1] - 2.0, high)..to(max[1] + 2.0, high) {
            for x in to(min[0] - 2.0, wide)..to(max[0] + 2.0, wide) {
                let part = (0.5 - away(x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
                let at = &mut self.image.get_pixel_mut(x, y).0;
                for c in 0..3 {
                    let under = f32::from(at[c]);
                    at[c] = (under + (f32::from(color[c]) - under) * part).round() as u8;
                }
                at[3] = at[3].max((part * 255.0) as u8);
            }
        }
    }

    fn disc(&mut self, [x, y]: [f32; 2], r: f32, color: Color) {
        let (x, y, r) = (x * self.unit, y * self.unit, r * self.unit);
        let around = ([x - r, y - r], [x + r, y + r]);
        self.paint(around, color, |px, py| (px - x).hypot(py - y) - r);
    }

    /// A box with round corners, from one corner to the other.
    fn slab(&mut self, from: [f32; 2], to: [f32; 2], round: f32, color: Color) {
        let [a, b] = [from, to].map(|p| p.map(|v| v * self.unit));
        let round = round * self.unit;
        let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
        let half = [(b[0] - a[0]) / 2.0 - round, (b[1] - a[1]) / 2.0 - round];
        self.paint((a, b), color, |x, y| {
            let (dx, dy) = ((x - mid[0]).abs() - half[0], (y - mid[1]).abs() - half[1]);
            dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - round
        });
    }

    fn png(&self) -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        self.image.write_to(&mut bytes, ImageFormat::Png).unwrap();
        bytes.into_inner()
    }
}

const SOIL: Color = [112, 82, 60];
const LEAF: Color = [78, 148, 74];

/// Beds, a path, a shed and a pond, seen from above.
fn garden(wide: u32, high: u32) -> Canvas {
    let mut c = Canvas::new(wide, high, [164, 196, 128, 255]);
    for (x, y, p) in c.image.enumerate_pixels_mut() {
        // Mown in stripes.
        let light = if (x / 60 + y / 400).is_multiple_of(2) {
            6
        } else {
            0
        };
        p.0[..3].iter_mut().for_each(|v| *v += light);
    }
    c.slab([0.0, 27.0], [200.0, 32.0], 0.0, [222, 208, 176]);
    c.slab([44.0, -5.0], [49.0, 200.0], 0.0, [222, 208, 176]);
    let beds = [
        ([4.0, 4.0], [40.0, 13.0], LEAF),
        ([4.0, 15.0], [40.0, 24.0], [196, 72, 54]),
        ([4.0, 35.0], [40.0, 44.0], [226, 176, 64]),
        ([4.0, 46.0], [40.0, 55.0], [132, 88, 160]),
        ([53.0, 4.0], [73.0, 24.0], LEAF),
    ];
    for (from, to, plant) in beds {
        bed(&mut c, from, to, plant);
    }
    c.disc([86.0, 45.0], 8.0, [96, 154, 188]);
    c.disc([84.0, 43.0], 4.0, [128, 182, 208]);
    c.slab([78.0, 4.0], [92.0, 15.0], 0.4, [148, 116, 96]);
    c.slab([78.0, 4.0], [92.0, 9.5], 0.4, [176, 140, 116]);
    c
}

fn bed(c: &mut Canvas, from: [f32; 2], to: [f32; 2], plant: Color) {
    c.slab(from, to, 1.0, SOIL);
    let across = ((to[0] - from[0]) / 4.0) as i32;
    let down = ((to[1] - from[1]) / 4.0) as i32;
    for (i, j) in (0..across).flat_map(|i| (0..down).map(move |j| (i, j))) {
        let at = |from: f32, n: i32| from + 2.4 + n as f32 * 4.0;
        let at = [at(from[0], i), at(from[1], j)];
        c.disc(at, 1.5, LEAF);
        c.disc(at, 0.8, plant);
    }
}

/// The plan here, 960 by 600.
pub fn plan() -> Vec<u8> {
    static PLAN: LazyLock<Vec<u8>> = LazyLock::new(|| garden(960, 600).png());
    PLAN.clone()
}

/// The same on the other computer: other plants in one bed, a larger pond and
/// a tree.
pub fn plan_there() -> Vec<u8> {
    let mut c = garden(960, 600);
    bed(&mut c, [4.0, 15.0], [40.0, 24.0], [236, 200, 70]);
    c.disc([86.0, 45.0], 9.0, [96, 154, 188]);
    c.disc([84.0, 43.0], 4.0, [128, 182, 208]);
    c.disc([60.0, 46.0], 5.0, [58, 118, 62]);
    c.disc([58.6, 44.6], 2.4, [82, 146, 80]);
    c.png()
}

/// The plan with a strip more at its foot.
pub fn plan_longer() -> Vec<u8> {
    let mut c = garden(960, 760);
    c.slab([4.0, 62.0], [92.0, 72.0], 1.0, SOIL);
    c.png()
}

/// A page to sign in on, as a screenshot of it, 1280 by 800. With `wrong`
/// it says that something is.
pub fn login(wrong: bool) -> Vec<u8> {
    static PAGES: LazyLock<[Vec<u8>; 2]> = LazyLock::new(|| [false, true].map(login_page));
    PAGES[usize::from(wrong)].clone()
}

fn login_page(wrong: bool) -> Vec<u8> {
    let mut c = Canvas::new(1280, 800, [236, 240, 234, 255]);
    let (ink, faint, green) = ([52, 66, 58], [206, 214, 206], [66, 132, 84]);
    c.slab([0.0, 0.0], [128.0, 7.0], 0.0, green);
    c.disc([5.0, 3.5], 1.6, [250, 214, 90]);
    c.slab([8.5, 2.8], [24.0, 4.2], 0.4, [226, 240, 228]);
    c.slab([40.0, 15.0], [88.0, 68.0], 1.4, [255, 255, 255]);
    c.slab([46.0, 21.0], [66.0, 24.0], 0.5, ink);
    c.slab([46.0, 27.0], [80.0, 28.4], 0.4, faint);
    for (at, long) in [(36.0, 14.0), (46.0, 10.0)] {
        let edge = if wrong && at > 40.0 {
            [196, 72, 54]
        } else {
            faint
        };
        c.slab([46.0, at - 3.0], [46.0 + long, at - 1.6], 0.4, ink);
        c.slab([46.0, at], [82.0, at + 5.0], 0.6, edge);
        c.slab([46.3, at + 0.3], [81.7, at + 4.7], 0.5, [252, 253, 252]);
        c.slab([47.6, at + 1.9], [47.6 + long, at + 3.1], 0.3, faint);
    }
    if wrong {
        c.slab([46.0, 52.4], [73.0, 53.6], 0.4, [196, 72, 54]);
    }
    c.slab([46.0, 57.0], [82.0, 62.5], 0.8, green);
    c.slab([59.0, 59.2], [69.0, 60.4], 0.4, [255, 255, 255]);
    c.png()
}

/// The screenshot of a page as long as this, which has more pixels to a side
/// than are kept.
pub fn page() -> Vec<u8> {
    let mut c = Canvas::new(1200, 9_000, [252, 253, 252, 255]);
    let (ink, faint) = ([52, 66, 58], [150, 162, 152]);
    c.slab([0.0, 0.0], [120.0, 7.0], 0.0, [66, 132, 84]);
    for part in 0..18_u32 {
        let top = 14.0 + part as f32 * 49.0;
        c.slab([12.0, top], [46.0, top + 3.2], 0.5, ink);
        for line in 0..11_u32 {
            let y = top + 7.0 + line as f32 * 3.2;
            let mut x = 12.0;
            // Words of a few lengths, to the end of the line.
            for word in 0_u32.. {
                let long = 2.0 + ((part * 7 + line * 5 + word * 3) % 6) as f32;
                if x + long > 104.0 {
                    break;
                }
                c.slab([x, y], [x + long, y + 1.3], 0.3, faint);
                x += long + 1.0;
            }
        }
    }
    c.png()
}

/// The plan as a JPEG whose file ends halfway down.
pub fn plan_cut_short() -> Vec<u8> {
    let plan = image::load_from_memory(&plan()).unwrap().into_rgb8();
    let mut bytes = Cursor::new(Vec::new());
    plan.write_to(&mut bytes, ImageFormat::Jpeg).unwrap();
    let mut bytes = bytes.into_inner();
    bytes.truncate(bytes.len() * 6 / 10);
    bytes
}

/// An icon with nothing behind it, `side` pixels wide.
pub fn icon(side: u32, petal: Color) -> Vec<u8> {
    let mut c = Canvas::new(side, side, [0; 4]);
    c.unit = side as f32 / 32.0;
    for n in 0..6 {
        let turn = n as f32 * std::f32::consts::TAU / 6.0;
        c.disc(
            [16.0 + 8.0 * turn.cos(), 16.0 + 8.0 * turn.sin()],
            5.4,
            petal,
        );
    }
    c.disc([16.0, 16.0], 5.0, [250, 214, 90]);
    c.png()
}

/// A GIF of a flower that is red at first and gets the color `then`.
pub fn moving(then: Color) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut gif = GifEncoder::new_with_speed(&mut bytes, 30);
    for petal in [[214, 92, 120], then] {
        let flower = image::load_from_memory(&icon(256, petal)).unwrap();
        gif.encode_frame(Frame::new(flower.into_rgba8())).unwrap();
    }
    drop(gif);
    bytes
}

/// Both plans as the viewer shows them. They are read and compared once for
/// all the tests, which takes a second in a build that isn't optimised.
pub fn plans() -> Shown {
    static PLANS: LazyLock<Shown> = LazyLock::new(|| both(&plan(), &plan_there()));
    PLANS.clone()
}

/// All of a file.
pub fn part(bytes: &[u8]) -> FilePart {
    FilePart {
        size: bytes.len() as u64,
        mtime_ms: 0,
        bytes: bytes.to_vec(),
    }
}

/// A video of which a system made `still`, which is a picture's file. None
/// if it could make none.
pub fn video(still: Option<&[u8]>, size: u64) -> Got {
    let got = Got::of(FilePart {
        size,
        mtime_ms: 0,
        bytes: b"\0\0\0\x18ftypmp42\0\0\0\0".to_vec(),
    });
    let still = still.map(|bytes| {
        let read = Picture::read(bytes).unwrap();
        Picture::still(kind::MP4, (**read.pixels.largest()).clone())
    });
    got.with(still)
}

/// Two copies of a picture as the viewer shows them.
pub fn both(here: &[u8], there: &[u8]) -> Shown {
    Shown::build(Some(Ok(part(here))), Some(Ok(part(there))))
}
