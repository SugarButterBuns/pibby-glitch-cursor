//! The 17 finished pointers.
//!
//! The normal arrow is `images/cursor/mouse (1..10).png`, exactly as the original cursor script
//! plays it: frames 1 -> 10 in a loop, one per game update, with the hotspot in the top-left pixel.
//! Every other pointer is drawn in [`art`] and broken up by [`glitch`] on the arrow's rhythm.
//! Seeds are fixed, so rebuilding always gives the same pictures.

use crate::art::{self, MARGIN};
use crate::glitch::glitch;
use crate::rng::PyRandom;
use crate::sprite::Sprite;

pub const FRAMES: usize = 10;
/// Size of every pointer except the arrow, whose frames are 24x32.
const CANVAS: usize = 32;

const ARROW_PNG: [&[u8]; FRAMES] = [
    include_bytes!("../../../images/cursor/mouse (1).png"),
    include_bytes!("../../../images/cursor/mouse (2).png"),
    include_bytes!("../../../images/cursor/mouse (3).png"),
    include_bytes!("../../../images/cursor/mouse (4).png"),
    include_bytes!("../../../images/cursor/mouse (5).png"),
    include_bytes!("../../../images/cursor/mouse (6).png"),
    include_bytes!("../../../images/cursor/mouse (7).png"),
    include_bytes!("../../../images/cursor/mouse (8).png"),
    include_bytes!("../../../images/cursor/mouse (9).png"),
    include_bytes!("../../../images/cursor/mouse (10).png"),
];

/// A pointer's job, named as Windows names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Arrow,
    Help,
    AppStarting,
    Wait,
    Crosshair,
    IBeam,
    NWPen,
    No,
    SizeNS,
    SizeWE,
    SizeNWSE,
    SizeNESW,
    SizeAll,
    UpArrow,
    Hand,
    Pin,
    Person,
}

impl Role {
    /// Every role, in the order of a Windows cursor scheme.
    pub const ALL: [Self; 17] = [
        Self::Arrow,
        Self::Help,
        Self::AppStarting,
        Self::Wait,
        Self::Crosshair,
        Self::IBeam,
        Self::NWPen,
        Self::No,
        Self::SizeNS,
        Self::SizeWE,
        Self::SizeNWSE,
        Self::SizeNESW,
        Self::SizeAll,
        Self::UpArrow,
        Self::Hand,
        Self::Pin,
        Self::Person,
    ];

    /// The name of this role's value in the Windows registry.
    pub fn name(self) -> &'static str {
        match self {
            Self::Arrow => "Arrow",
            Self::Help => "Help",
            Self::AppStarting => "AppStarting",
            Self::Wait => "Wait",
            Self::Crosshair => "Crosshair",
            Self::IBeam => "IBeam",
            Self::NWPen => "NWPen",
            Self::No => "No",
            Self::SizeNS => "SizeNS",
            Self::SizeWE => "SizeWE",
            Self::SizeNWSE => "SizeNWSE",
            Self::SizeNESW => "SizeNESW",
            Self::SizeAll => "SizeAll",
            Self::UpArrow => "UpArrow",
            Self::Hand => "Hand",
            Self::Pin => "Pin",
            Self::Person => "Person",
        }
    }
}

/// An animated pointer at its normal size.
pub struct Pointer {
    pub frames: Vec<Sprite>,
    /// The pixel that does the pointing.
    pub hotspot: (usize, usize),
}

/// The original arrow frames.
pub fn arrow_frames() -> Vec<Sprite> {
    let decode = |png: &&[u8]| Sprite::from_png(png).expect("the arrow frames are valid PNG files");
    ARROW_PNG.iter().map(decode).collect()
}

/// The app's icon: the cleanest arrow frame, centred on a 32x32 square.
pub fn icon() -> Sprite {
    let mut icon = Sprite::new(32, 32);
    icon.paste(&arrow_frames()[6], 4, 0);
    icon
}

/// Draws one pointer.
pub fn draw(role: Role) -> Pointer {
    match role {
        Role::Arrow => Pointer { frames: arrow_frames(), hotspot: (0, 0) },
        Role::Help => with_arrow(art::QUESTION, (14, 1), 101),
        Role::AppStarting => with_arrow(art::SMALL_HOURGLASS, (13, 0), 102),
        Role::Wait => standalone(art::HOURGLASS, (6, 8), 103),
        Role::Crosshair => standalone(&art::crosshair(), (10, 10), 104),
        Role::IBeam => standalone(art::IBEAM, (3, 9), 105),
        Role::NWPen => standalone(&art::pen(), (1, 18), 106),
        Role::No => standalone(&art::no_sign(), (10, 10), 107),
        Role::SizeNS => standalone(&art::ns_arrow(), (6, 10), 108),
        Role::SizeWE => standalone(&art::we_arrow(), (10, 6), 109),
        Role::SizeNWSE => standalone(&art::nwse_arrow(), (8, 8), 110),
        Role::SizeNESW => standalone(&art::nesw_arrow(), (8, 8), 111),
        Role::SizeAll => standalone(&art::move_arrows(), (11, 11), 112),
        Role::UpArrow => standalone(&art::up_arrow(), (6, 0), 113),
        Role::Hand => standalone(art::HAND, (4, 0), 114),
        Role::Pin => with_arrow(art::PIN, (13, 0), 115),
        Role::Person => with_arrow(art::PERSON, (13, 0), 116),
    }
}

/// A shape of its own, centred and glitched per frame. `hotspot` is a cell of the text shape.
fn standalone(shape: &[impl AsRef<str>], hotspot: (usize, usize), seed: u32) -> Pointer {
    let sprite = art::render(shape);
    let (left, top) = ((CANVAS - sprite.width()) / 2, (CANVAS - sprite.height()) / 2);
    let mut base = Sprite::new(CANVAS, CANVAS);
    base.paste(&sprite, left, top);
    let mut rng = PyRandom::new(seed);
    Pointer {
        frames: (0..FRAMES).map(|i| glitch(&base, i, &mut rng)).collect(),
        hotspot: (left + MARGIN + hotspot.0, top + MARGIN + hotspot.1),
    }
}

/// The untouched arrow with a glitched badge next to it, in sync with the arrow's frames.
fn with_arrow(shape: &[&str], (left, top): (usize, usize), seed: u32) -> Pointer {
    let mut badge = Sprite::new(CANVAS, CANVAS);
    badge.paste(&art::render(shape), left, top);
    let mut rng = PyRandom::new(seed);
    let frames = arrow_frames().into_iter().enumerate().map(|(i, arrow)| {
        let mut frame = arrow.padded_square(CANVAS);
        frame.draw_over(&glitch(&badge, i, &mut rng), 0, 0);
        frame
    });
    Pointer { frames: frames.collect(), hotspot: (0, 0) }
}
