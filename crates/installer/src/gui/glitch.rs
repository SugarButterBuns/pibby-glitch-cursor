//! The optional glitch effect on the app's own windows: short bursts of corruption bars,
//! flickering colours and scrambled text, a few steps of 30-70 ms each.

use std::borrow::Cow;

use eframe::egui::{Color32, Context, Id, LayerId, Order, Rect, vec2};
use fastrand::Rng;

const BARS: [Color32; 7] = [
    Color32::from_rgb(0xc8, 0x78, 0xc8),
    Color32::from_rgb(0xff, 0x00, 0xff),
    Color32::from_rgb(0x00, 0xff, 0xff),
    Color32::from_rgb(0x20, 0x20, 0xff),
    Color32::from_rgb(0x00, 0x00, 0x00),
    Color32::from_rgb(0xff, 0xff, 0xff),
    Color32::from_rgb(0x0f, 0x13, 0x14),
];
const TEXT: [Color32; 3] =
    [Color32::from_rgb(0xff, 0x00, 0xff), Color32::from_rgb(0x00, 0xff, 0xff), Color32::from_rgb(0x40, 0x40, 0xff)];
pub const CHARS: [char; 14] = ['▓', '▒', '░', '█', '▚', '▞', '#', '@', '%', '&', '$', '?', '!', '_'];

/// The effect's state for one window. Each window glitches on its own.
pub struct Glitch {
    /// Decides when things happen and how each step looks
    dice: Rng,
    /// When the current step, or the pause between bursts, is over
    until: f64,
    /// Steps left in this burst; 0 means it's quiet
    steps: u32,
    seed: u64,
    /// Decides what happens to each text. Starts from `seed` again every time the window is drawn,
    /// so the picture stands still during a step.
    look: Rng,
}

impl Glitch {
    pub fn new(seed: u64) -> Self {
        Self { dice: Rng::with_seed(seed), until: f64::INFINITY, steps: 0, seed: 0, look: Rng::with_seed(0) }
    }

    /// Call this before drawing the window.
    pub fn begin(&mut self, on: bool, now: f64) {
        if !on {
            (self.until, self.steps) = (f64::INFINITY, 0);
            return;
        }
        if self.until == f64::INFINITY {
            self.until = now + 0.2; // just switched on, or a new window: show it soon
        }
        if now >= self.until {
            self.steps = match self.steps {
                0 => self.dice.u32(2..=6),
                n => n - 1,
            };
            let pause = if self.steps > 0 { 30..=70 } else { 350..=2200 };
            self.until = now + f64::from(self.dice.u32(pause)) / 1000.0;
            self.seed = self.dice.u64(..);
        }
        self.look = Rng::with_seed(self.seed);
    }

    pub fn is_active(&self) -> bool {
        self.steps > 0
    }

    /// The text as it should be shown right now.
    pub fn text<'a>(&mut self, text: &'a str) -> Cow<'a, str> {
        if self.is_active() && self.look.f32() < 0.3 { self.scramble(text) } else { text.into() }
    }

    /// The window title as it should be shown right now.
    pub fn title<'a>(&mut self, title: &'a str) -> Cow<'a, str> {
        if self.is_active() { self.scramble(title) } else { title.into() }
    }

    /// The colour a text should have right now.
    pub fn colour(&mut self, normal: Color32) -> Color32 {
        if self.is_active() && self.look.f32() < 0.25 { TEXT[self.look.usize(..TEXT.len())] } else { normal }
    }

    /// Replaces 1-3 characters with noise.
    fn scramble<'a>(&mut self, text: &'a str) -> Cow<'a, str> {
        let mut chars: Vec<char> = text.chars().collect();
        let spots: Vec<usize> = (0..chars.len()).filter(|&i| !chars[i].is_whitespace()).collect();
        let count = self.look.usize(1..=3);
        for spot in self.look.choose_multiple(spots, count) {
            chars[spot] = CHARS[self.look.usize(..CHARS.len())];
        }
        chars.into_iter().collect::<String>().into()
    }

    /// Paints the corruption bars over everything else in the window.
    pub fn paint_bars(&mut self, ctx: &Context) {
        if !self.is_active() {
            return;
        }
        let window = ctx.viewport_rect();
        let (w, h) = (window.width().max(2.0), window.height().max(2.0));
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("glitch bars")));
        let look = &mut self.look;
        for _ in 0..7 {
            if look.f32() < 0.4 {
                continue;
            }
            let mut between = |low: f32, high: f32| low + look.f32() * (high - low);
            let (x, bar) = if between(0.0, 1.0) < 0.5 {
                (0.0, vec2(w, between(1.0, 4.0).round())) // thin tear across the whole window
            } else {
                let bar = vec2(between(w / 10.0, w / 2.0), between(4.0, h / 6.0 + 4.0)); // displaced block
                (between(-bar.x / 2.0, w - bar.x / 2.0), bar)
            };
            let y = between(0.0, (h - bar.y).max(0.0));
            let colour = BARS[look.usize(..BARS.len())];
            painter.rect_filled(Rect::from_min_size(window.min + vec2(x, y), bar), 0.0, colour);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "Pibby Glitch Cursor";

    #[test]
    fn off_means_off() {
        let mut g = Glitch::new(1);
        for i in 0..10_000 {
            g.begin(false, f64::from(i) * 0.016);
            assert!(!g.is_active());
            assert_eq!(g.text(NAME), NAME);
            assert_eq!(g.title(NAME), NAME);
            assert_eq!(g.colour(Color32::RED), Color32::RED);
        }
    }

    #[test]
    fn bursts_are_short_and_stop_when_switched_off() {
        let mut g = Glitch::new(1);
        let (mut active, mut scrambled) = (0, 0);
        for i in 0..10_000 {
            g.begin(true, f64::from(i) * 0.016);
            active += u32::from(g.is_active());
            let title = g.title(NAME);
            assert_eq!(title.chars().count(), NAME.chars().count());
            scrambled += u32::from(title != NAME);
        }
        assert!((500..3000).contains(&active), "glitching in {active} of 10000 frames");
        assert_eq!(active, scrambled);
        while !g.is_active() {
            g.begin(true, g.until);
        }
        g.begin(false, 0.0);
        assert!(!g.is_active());
    }

    #[test]
    fn a_step_looks_the_same_however_often_it_is_drawn() {
        let mut g = Glitch::new(7);
        while !g.is_active() {
            g.begin(true, if g.until.is_finite() { g.until } else { 0.0 });
        }
        let now = g.until - 0.01;
        let mut draw = || {
            g.begin(true, now);
            (0..50).map(|_| (g.text(NAME).into_owned(), g.colour(Color32::RED))).collect::<Vec<_>>()
        };
        assert_eq!(draw(), draw());
    }

    #[test]
    fn empty_text_is_no_problem() {
        let mut g = Glitch::new(3);
        for i in 0..2000 {
            g.begin(true, f64::from(i) * 0.05);
            assert_eq!(g.title(""), "");
            assert_eq!(g.title("  \n"), "  \n");
        }
    }
}
