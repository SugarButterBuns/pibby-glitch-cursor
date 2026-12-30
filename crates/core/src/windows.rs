//! Windows cursor files: one animated `.ani` per pointer, and an `install.inf`.

use crate::pointers::{Role, draw};
use crate::sprite::Sprite;
use crate::{FPS, THEME};

/// 32 is pixel-exact at 100% scaling; 64/96/128 are exact enlargements for high-DPI screens.
const BASE_SIZE: usize = 32;
const SCALES: [usize; 4] = [1, 2, 3, 4];

/// The file name of a pointer, such as `PibbyGlitchCursor-Hand.ani`.
pub fn file_name(role: Role) -> String {
    match role {
        Role::Arrow => format!("{THEME}.ani"),
        _ => format!("{THEME}-{}.ani", role.name()),
    }
}

/// A whole animated cursor file (a RIFF file holding one `.cur` per frame).
pub fn ani_file(role: Role) -> Vec<u8> {
    let pointer = draw(role);
    let title = match role {
        Role::Arrow => format!("{THEME}\0"),
        _ => format!("{THEME} {}\0", role.name()),
    };
    let count = pointer.frames.len() as u32;
    let jiffies = (60 / FPS).max(1); // how long a frame stays, in 1/60 s
    const FRAMES_ARE_CURSORS: u32 = 1;
    let header = le_bytes(&[36, count, count, 0, 0, 0, 0, jiffies, FRAMES_ARE_CURSORS]);

    let mut info = b"INFO".to_vec();
    push_chunk(&mut info, b"INAM", title.as_bytes());
    let mut frames = b"fram".to_vec();
    for frame in &pointer.frames {
        push_chunk(&mut frames, b"icon", &cur_file(frame, pointer.hotspot));
    }

    let mut body = b"ACON".to_vec();
    push_chunk(&mut body, b"LIST", &info);
    push_chunk(&mut body, b"anih", &header);
    push_chunk(&mut body, b"LIST", &frames);
    let mut out = Vec::new();
    push_chunk(&mut out, b"RIFF", &body);
    out
}

/// A still cursor with the frame in every size, stored as PNG (Windows Vista and later).
fn cur_file(frame: &Sprite, hotspot: (usize, usize)) -> Vec<u8> {
    let images = SCALES.map(|k| frame.enlarged(k).padded_square(BASE_SIZE * k).to_png());
    let mut out = Vec::new();
    for v in [0, 2, SCALES.len() as u16] {
        out.extend(v.to_le_bytes()); // reserved, type "cursor", number of images
    }
    let mut offset = 6 + 16 * SCALES.len();
    for (k, image) in SCALES.into_iter().zip(&images) {
        let side = (BASE_SIZE * k) as u8;
        out.extend([side, side, 0, 0]);
        out.extend(((hotspot.0 * k) as u16).to_le_bytes());
        out.extend(((hotspot.1 * k) as u16).to_le_bytes());
        out.extend(le_bytes(&[image.len() as u32, offset as u32]));
        offset += image.len();
    }
    out.extend(images.concat());
    out
}

/// An `.ico` file for the app itself, with the sizes Windows asks for.
pub fn ico_file(icon: &Sprite) -> Vec<u8> {
    let sizes = [16usize, 32, 48, 64, 128, 256];
    let images = sizes.map(|side| {
        let mut out = Sprite::new(side, side);
        for y in 0..side {
            for x in 0..side {
                out.set(x, y, icon.get(x * icon.width() / side, y * icon.height() / side));
            }
        }
        out.to_png()
    });
    let mut out = Vec::new();
    for v in [0, 1, sizes.len() as u16] {
        out.extend(v.to_le_bytes()); // reserved, type "icon", number of images
    }
    let mut offset = 6 + 16 * sizes.len();
    for (side, image) in sizes.into_iter().zip(&images) {
        let side = (side % 256) as u8; // 256 is written as 0
        out.extend([side, side, 0, 0, 1, 0, 32, 0]); // 1 plane, 32 bits per pixel
        out.extend(le_bytes(&[image.len() as u32, offset as u32]));
        offset += image.len();
    }
    out.extend(images.concat());
    out
}

/// Lets Windows install the cursors with right-click -> Install, without the app.
pub fn inf_file() -> String {
    let join = |line: &dyn Fn(&str, &str) -> String, separator: &str| {
        Role::ALL.map(|r| line(r.name(), &file_name(r))).join(separator)
    };
    let scheme = join(&|_, file| format!(r"%10%\%CUR_DIR%\{file}"), ",");
    let values =
        join(&|role, file| format!(r#"HKCU,"Control Panel\Cursors",{role},0x00020000,"%10%\%CUR_DIR%\{file}""#), "\n");
    let files = join(&|_, file| format!("\"{file}\""), "\n");
    let text = format!(
        r#"[Version]
signature="$CHICAGO$"

[DefaultInstall]
CopyFiles = Scheme.Cur
AddReg    = Scheme.Reg

[DestinationDirs]
Scheme.Cur = 10,"%CUR_DIR%"

[Scheme.Reg]
HKCU,"Control Panel\Cursors\Schemes","%SCHEME_NAME%",0x00020000,"{scheme}"
HKCU,"Control Panel\Cursors",,0x00000000,"%SCHEME_NAME%"
{values}
HKCU,"Control Panel\Cursors",Scheme Source,0x00010001,1

[Scheme.Cur]
{files}

[Strings]
CUR_DIR     = "Cursors\{THEME}"
SCHEME_NAME = "{THEME}"
"#
    );
    text.replace('\n', "\r\n")
}

fn le_bytes(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Adds a RIFF chunk: a four-letter name, the length, and the data padded to an even size.
fn push_chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
    out.extend(name);
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    if !data.len().is_multiple_of(2) {
        out.push(0);
    }
}
