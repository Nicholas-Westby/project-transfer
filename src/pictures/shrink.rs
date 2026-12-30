//! Smaller copies of a picture. Each pixel of one is the average of all it
//! stands for, as a graphics card that skips most of them would make thin
//! lines come and go.

use egui::{Color32, ColorImage};

/// How a row or column of `from` pixels goes into one of `to`: for each,
/// the one of the smaller copy it goes to and the part of it that does. The
/// rest goes to the one after.
fn shares(from: usize, to: usize) -> Vec<(usize, f32)> {
    let share = |i: usize| {
        // In parts of a pixel that both sizes divide into.
        let (start, end) = (i * to, (i + 1) * to);
        let at = start / from;
        let edge = (at + 1) * from;
        let part = match end <= edge {
            true => 1.0,
            false => (edge - start) as f32 / to as f32,
        };
        (at, part)
    };
    (0..from).map(share).collect()
}

/// A picture of `from` pixels as one of `to`, which is no larger either
/// way. `row` fills in the row it is asked for, each once and in order.
pub fn shrunk(
    from: [usize; 2],
    to: [usize; 2],
    mut row: impl FnMut(usize, &mut [Color32]),
) -> ColorImage {
    let [wide, high] = from;
    let to = [to[0].clamp(1, wide.max(1)), to[1].clamp(1, high.max(1))];
    let mut pixels = Vec::with_capacity(to[0] * to[1]);
    let mut line = vec![Color32::TRANSPARENT; wide];
    if from == to {
        for y in 0..high {
            row(y, &mut line);
            pixels.extend_from_slice(&line);
        }
        return ColorImage::new(to, pixels);
    }
    let (across, down) = (shares(wide, to[0]), shares(high, to[1]));
    // How many pixels one of the copy stands for.
    let each = (wide as f32 / to[0] as f32) * (high as f32 / to[1] as f32);
    let none = [0.0_f32; 4];
    // The row being made, and the one after it, which the last row of the
    // picture that goes into this one can go into as well.
    let mut now = vec![none; to[0]];
    let mut next = vec![none; to[0]];
    let mut squeezed = vec![none; to[0] + 1];
    for (y, (at, part)) in down.iter().enumerate() {
        row(y, &mut line);
        squeezed.fill(none);
        for (p, (x, share)) in line.iter().zip(&across) {
            let c = p.to_array().map(f32::from);
            for i in 0..4 {
                squeezed[*x][i] += c[i] * share;
                squeezed[*x + 1][i] += c[i] * (1.0 - share);
            }
        }
        for ((now, next), c) in now.iter_mut().zip(&mut next).zip(&squeezed) {
            for i in 0..4 {
                now[i] += c[i] * part;
                next[i] += c[i] * (1.0 - part);
            }
        }
        let ends = down.get(y + 1).is_none_or(|(after, _)| after > at);
        if ends {
            pixels.extend(now.iter().map(|c| {
                let [r, g, b, a] = c.map(|v| (v / each).round().min(255.0) as u8);
                Color32::from_rgba_premultiplied(r, g, b, a)
            }));
            std::mem::swap(&mut now, &mut next);
            next.fill(none);
        }
    }
    ColorImage::new(to, pixels)
}

/// `image` as a smaller one of `to` pixels.
pub fn smaller(image: &ColorImage, to: [usize; 2]) -> ColorImage {
    let wide = image.width();
    shrunk(image.resolution(), to, |y, row| {
        row.copy_from_slice(&image.pixels()[y * wide..][..wide]);
    })
}

/// `size` with no side longer than `longest` and no more than `largest`
/// pixels in all, and no larger than it is.
pub fn fitted(size: [usize; 2], longest: usize, largest: usize) -> [usize; 2] {
    let size = within(size, longest);
    let pixels = size[0] * size[1];
    if pixels <= largest {
        return size;
    }
    let scale = (largest as f64 / pixels as f64).sqrt();
    // Down, but for what the root is off by.
    size.map(|side| ((side as f64 * scale + 1e-6) as usize).max(1))
}

/// `size` made to fit in a square of `most` pixels, and no larger than it
/// is.
pub fn within(size: [usize; 2], most: usize) -> [usize; 2] {
    let longest = size[0].max(size[1]);
    if longest <= most {
        return size;
    }
    size.map(|side| ((side * most + longest / 2) / longest).max(1))
}

#[cfg(test)]
#[path = "shrink_tests.rs"]
mod tests;
