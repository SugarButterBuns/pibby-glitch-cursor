//! The glitch effects, copied from what happens in the original arrow's 10 frames:
//!
//! * bands of 1-4 rows shoved 1-3 px sideways
//! * bits of outline breaking off and floating above the shape (slivers / dashes)
//! * 1 px whole-shape jitter
//! * per-frame intensity copied from the arrow: frame 1 heavy, 6-7 nearly clean

use crate::art::OUTLINE;
use crate::rng::PyRandom;
use crate::sprite::{CLEAR, Sprite};

/// Glitch intensity per frame, read off the original arrow animation.
const RHYTHM: [u8; crate::pointers::FRAMES] = [3, 1, 1, 2, 2, 0, 0, 2, 2, 1];

/// Returns `image` as it looks, glitched, in frame number `frame`.
///
/// The order in which `rng` is asked for numbers decides what every glitch looks like. Changing it
/// changes the look of all pointers.
pub fn glitch(image: &Sprite, frame: usize, rng: &mut PyRandom) -> Sprite {
    let level = RHYTHM[frame];
    let (w, h) = (image.width() as i32, image.height() as i32);
    let mut out = image.clone();

    // whole-shape 1px jitter on quiet frames (arrow frames 6->7 do this)
    if level == 0 {
        if frame % 2 == 1 {
            shift_rows(&mut out, 0, h, 1);
        }
        return out;
    }

    let (x0, y0, x1, y1) =
        image.bounds().map_or((0, 0, w, h), |(x0, y0, x1, y1)| (x0 as i32, y0 as i32, x1 as i32, y1 as i32));

    let heavy = level == 3;
    for _ in 0..level {
        let top = rng.randint(y0, y0.max(y1 - 2));
        let height = rng.randint(1, if heavy { 5 } else { 4 });
        let dx = rng.choice(&[-1, 1]) * rng.randint(1, if heavy { 3 } else { 2 });
        shift_rows(&mut out, top, height, dx);
    }

    if level >= 2 {
        // a sliver of the top outline breaks off and floats above
        let from = y0 + rng.randint(0, 2);
        let shifted = out.clone();
        let source = shifted.row(from as usize);
        let solid: Vec<i32> = (0..w).filter(|&x| source[x as usize][3] == 255).collect();
        if !solid.is_empty() {
            let start = rng.choice(&solid);
            let length = rng.randint(2, 4);
            let to = from - rng.randint(2, 3);
            for x in start..w.min(start + length) {
                if to >= 0 && source[x as usize][3] != 0 {
                    out.set(x as usize, to as usize, OUTLINE);
                }
            }
        }
        // and a short dash off to the side, like frames 8-10
        if rng.random() < 0.7 {
            let y = rng.randint((y0 - 2).max(0), (h - 1).min(y0 + (y1 - y0) / 3));
            let left = x0 + (x1 - x0) / 3;
            let start = rng.randint(left, (left + 1).max(x1.min(w - 5)));
            let length = rng.randint(3, 5);
            for x in start..w.min(start + length) {
                if out.get(x as usize, y as usize)[3] == 0 {
                    out.set(x as usize, y as usize, OUTLINE);
                }
            }
        }
    }
    out
}

/// Shoves `height` rows from `top` on sideways by `dx` pixels.
fn shift_rows(image: &mut Sprite, top: i32, height: i32, dx: i32) {
    let distance = dx.unsigned_abs() as usize;
    for y in top..(top + height).min(image.height() as i32) {
        let row = image.row_mut(y as usize);
        if dx >= 0 {
            row.rotate_right(distance);
            row[..distance].fill(CLEAR);
        } else {
            row.rotate_left(distance);
            let kept = row.len() - distance;
            row[kept..].fill(CLEAR);
        }
    }
}
