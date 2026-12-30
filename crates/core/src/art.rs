//! The pixel art of every pointer except the normal arrow, drawn in that arrow's style.
//!
//! Shapes are text: `#` is a fill that gets shaded automatically, `f` `w` `m` `d` `k` are fixed
//! colours from the palette, and `.` is empty.

use crate::sprite::{Rgba, Sprite};

// Palette sampled from the original arrow frames
pub const OUTLINE: Rgba = [19, 28, 27, 255];
const FILL: Rgba = [180, 191, 203, 255];
const WHITE: Rgba = [255, 255, 255, 255];
const MID: Rgba = [112, 122, 128, 255];
const DARK: Rgba = [66, 73, 73, 255];
const SHADOW: Rgba = [18, 28, 26, 126];
const SHADOW_SOFT: Rgba = [20, 30, 25, 51];

/// Room left around a shape for its outline (1 px) and shadow (2 px more, down-right).
pub const MARGIN: usize = 1;

/// Turns a text shape into a sprite with outline, shading and drop shadow.
pub fn render(lines: &[impl AsRef<str>]) -> Sprite {
    let rows: Vec<&[u8]> = lines.iter().map(|l| l.as_ref().as_bytes()).collect();
    let width = rows.iter().map(|r| r.len()).max().unwrap_or(0) + 4;
    let height = rows.len() + 4;
    // The shape's character at a position in the finished sprite, if there is one
    let cell = |x: usize, y: usize| -> Option<u8> {
        let c = *rows.get(y.checked_sub(MARGIN)?)?.get(x.checked_sub(MARGIN)?)?;
        (c != b'.').then_some(c)
    };
    // Whether a position belongs to the shape. Left/up of the sprite wraps to a huge number: no.
    let inside = |x: usize, y: usize| cell(x, y).is_some();
    let near = |x: usize, y: usize| {
        (0..3).any(|dy| (0..3).any(|dx| inside((x + dx).wrapping_sub(1), (y + dy).wrapping_sub(1))))
    };

    let mut out = Sprite::new(width, height);
    for y in 0..height {
        for x in 0..width {
            let colour = if let Some(c) = cell(x, y) {
                let (left, right) = (!inside(x - 1, y), !inside(x + 1, y));
                let (top, bottom) = (!inside(x, y - 1), !inside(x, y + 1));
                match c {
                    b'#' if (left && right) || (top && bottom) => FILL,
                    b'#' if bottom => DARK,
                    b'#' if left => MID,
                    b'#' if top || right => WHITE,
                    b'#' | b'f' => FILL,
                    b'w' => WHITE,
                    b'm' => MID,
                    b'd' => DARK,
                    b'k' => OUTLINE,
                    other => panic!("unknown colour {:?} in a shape", char::from(other)),
                }
            } else if near(x, y) {
                OUTLINE
            } else if x >= 1 && y >= 1 && near(x - 1, y - 1) {
                SHADOW // soft shadow down-right, like the arrow's
            } else if x >= 2 && y >= 2 && near(x - 2, y - 2) {
                SHADOW_SOFT
            } else {
                continue;
            };
            out.set(x, y, colour);
        }
    }
    out
}

/// Draws a shape by asking for the character of each cell; `None` is empty.
fn grid(width: i32, height: i32, cell: impl Fn(i32, i32) -> Option<char>) -> Vec<String> {
    (0..height).map(|y| (0..width).map(|x| cell(x, y).unwrap_or('.')).collect()).collect()
}

/// Like [`grid`], for shapes made of auto-shaded fill only.
fn filled(width: i32, height: i32, cell: impl Fn(i32, i32) -> bool) -> Vec<String> {
    grid(width, height, |x, y| cell(x, y).then_some('#'))
}

/// Vertical resize
pub fn ns_arrow() -> Vec<String> {
    let (n, head) = (21, 5);
    let c = head + 1;
    filled(2 * c + 1, n, |x, y| {
        let dx = (x - c).abs();
        (y < head && dx <= y) || (y >= n - head && dx < n - y) || dx == 0
    })
}

/// Horizontal resize: the vertical one on its side.
pub fn we_arrow() -> Vec<String> {
    let ns = ns_arrow();
    (0..ns[0].len()).map(|x| ns.iter().map(|row| char::from(row.as_bytes()[x])).collect()).collect()
}

/// Diagonal resize, top-left to bottom-right
pub fn nwse_arrow() -> Vec<String> {
    let (n, head) = (17, 6);
    filled(n, n, |x, y| x + y <= head || (n - 1 - x) + (n - 1 - y) <= head || x == y)
}

/// Diagonal resize, top-right to bottom-left: the other one mirrored.
pub fn nesw_arrow() -> Vec<String> {
    nwse_arrow().iter().map(|row| row.chars().rev().collect()).collect()
}

/// Move
pub fn move_arrows() -> Vec<String> {
    let (n, head) = (23, 4);
    let c = n / 2;
    filled(n, n, |x, y| {
        let (dx, dy) = ((x - c).abs(), (y - c).abs());
        let (from_right, from_bottom) = (n - 1 - x, n - 1 - y);
        (y < head && dx <= y)
            || (from_bottom < head && dx <= from_bottom)
            || (x < head && dy <= x)
            || (from_right < head && dy <= from_right)
            || dx == 0
            || dy == 0
    })
}

/// Precision select
pub fn crosshair() -> Vec<String> {
    let (n, gap) = (21, 2);
    let c = n / 2;
    filled(n, n, |x, y| (x == c && (y - c).abs() > gap) || (y == c && (x - c).abs() > gap))
}

/// Unavailable
pub fn no_sign() -> Vec<String> {
    let c = 10;
    filled(21, 21, |x, y| {
        let (dx, dy) = (x - c, y - c);
        let distance = f64::from(dx).hypot(f64::from(dy));
        (6.6..=9.4).contains(&distance) || (distance < 7.0 && (dx - dy).abs() <= 1)
    })
}

/// Handwriting
pub fn pen() -> Vec<String> {
    let n = 20;
    grid(n, n, |x, y| {
        let (a, b) = (f64::from(x - 1), f64::from(n - 2 - y));
        let along = (a + b) / 2.0; // distance along the pen from the tip
        let across = (a - b).abs() / 2.0;
        if along < 0.0 || along > f64::from(n - 3) {
            None
        } else if along <= 1.5 && across <= along * 0.5 {
            Some('d') // graphite tip
        } else if along <= 4.0 && across <= f64::min(1.5, along * 0.5) {
            Some('w') // sharpened wood
        } else if along > f64::from(n - 6) && across <= 1.5 {
            Some('m') // eraser end
        } else {
            (across <= 1.5).then_some('#')
        }
    })
}

/// Alternate select
pub fn up_arrow() -> Vec<String> {
    filled(13, 21, |x, y| (x - 6).abs() <= if y < 7 { y } else { 1 })
}

/// Text select
pub const IBEAM: &[&str] = &[
    "###.###", "...#...", "...#...", "...#...", "...#...", "...#...", "...#...", "...#...", "...#...", "...#...",
    "...#...", "...#...", "...#...", "...#...", "...#...", "...#...", "...#...", "###.###",
];

/// Link select
pub const HAND: &[&str] = &[
    "....##.........",
    "...####........",
    "...####........",
    "...####........",
    "...####........",
    "...####........",
    "...####d###....",
    "...####d####...",
    "...####d####d##",
    ".##.###d####d##",
    "####.##########",
    "#####.#########",
    ".##############",
    ".##############",
    "..#############",
    "..############.",
    "...###########.",
    "...##########..",
    "....#########..",
    "....#########..",
];

/// Busy
pub const HOURGLASS: &[&str] = &[
    "mmmmmmmmmmmmm",
    "mmmmmmmmmmmmm",
    ".###########.",
    ".###########.",
    "..##ddddd##..",
    "...##ddd##...",
    "....##d##....",
    ".....###.....",
    "......#......",
    ".....###.....",
    "....##d##....",
    "...##ddd##...",
    "..##ddddd##..",
    ".##ddddddd##.",
    ".###########.",
    "mmmmmmmmmmmmm",
    "mmmmmmmmmmmmm",
];

/// Badge of "working in background"
pub const SMALL_HOURGLASS: &[&str] = &[
    "mmmmmmmmm",
    ".#######.",
    ".##ddd##.",
    "..##d##..",
    "...###...",
    "....#....",
    "...###...",
    "..##d##..",
    ".##ddd##.",
    ".#ddddd#.",
    "mmmmmmmmm",
];

/// Badge of "help"
pub const QUESTION: &[&str] =
    &[".#####.", "##...##", "##...##", "....##.", "...##..", "..##...", "..##...", ".......", "..##...", "..##..."];

/// Badge of "location select"
pub const PIN: &[&str] = &[
    "..#####..",
    ".#######.",
    "####d####",
    "###ddd###",
    "####d####",
    ".#######.",
    ".#######.",
    "..#####..",
    "...###...",
    "...###...",
    "....#....",
];

/// Badge of "person select"
pub const PERSON: &[&str] = &[
    "...###...",
    "..#####..",
    "..#####..",
    "..#####..",
    "...###...",
    ".........",
    ".#######.",
    "#########",
    "#########",
    "#########",
];
