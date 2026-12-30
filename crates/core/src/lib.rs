//! Everything needed to draw the Pibby Glitch Cursor and write it as cursor files.
//!
//! * [`art`]: the pixel art of every pointer
//! * [`glitch`]: the effects that break it up, frame by frame
//! * [`pointers`]: puts both together into the finished animated pointers
//! * [`windows`] / [`linux`]: the `.ani` files and the Xcursor theme
//! * [`credits`]: who made what
//!
//! Credits: based on the "Pibby Apocalypse Cursor Recreation Script" by jarekboho
//! (<https://gamebanana.com/tools/15314>). Cursor art from Pibby: Apocalypse by the Pibby: Apocalypse
//! Team (<https://gamebanana.com/wips/73842>), licensed CC BY-NC 4.0. Full list: CREDITS.md.

pub mod art;
pub mod credits;
pub mod glitch;
pub mod linux;
pub mod pointers;
pub mod rng;
pub mod sprite;
pub mod windows;

/// Name of the cursor theme: its folder, its Windows scheme and its Linux theme name.
pub const THEME: &str = "PibbyGlitchCursor";
/// One frame per game update, at Psych Engine's default speed.
pub const FPS: u32 = 60;
