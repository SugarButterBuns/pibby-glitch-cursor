//! The Linux cursor theme: Xcursor files under all their standard names, packed as `.tar.gz`,
//! and a small shell script to install it without the app.

use std::io::{self, Write};

use flate2::{Compression, GzBuilder};
use tar::{Builder, EntryType, Header};

use crate::pointers::{Role, draw};
use crate::{FPS, THEME};

/// The arrow's width: the art's 1:1 pixel size, and the default cursor size on Linux.
const BASE_SIZE: usize = 24;
const SCALES: [usize; 4] = [1, 2, 3, 4];

/// X11/CSS cursor names per pointer. The first is the real file, the others are links to it.
/// `Pin` and `Person` are Windows-only pointers; Linux has no names for them.
pub const NAMES: &[(Role, &[&str])] = &[
    (
        Role::Arrow,
        &["default", "left_ptr", "arrow", "top_left_arrow", "left_arrow", "x-cursor", "X_cursor", "pointer-default"],
    ),
    (
        Role::Help,
        &[
            "help",
            "question_arrow",
            "whats_this",
            "left_ptr_help",
            "5c6cd98b3f3ebcb1f9c7f1c204630408",
            "d9ce0ab605698f320427677b458ad60b",
        ],
    ),
    (
        Role::AppStarting,
        &[
            "progress",
            "left_ptr_watch",
            "half-busy",
            "00000000000000020006000e7e9ffc3f",
            "08e8e1c95fe2fc01f976f1e063a24ccd",
            "3ecb610c1bf2410f44200f48c40d3599",
        ],
    ),
    (Role::Wait, &["wait", "watch"]),
    (Role::Crosshair, &["crosshair", "cross", "tcross", "cross_reverse", "diamond_cross", "cell", "plus"]),
    (Role::IBeam, &["text", "xterm", "ibeam", "vertical-text"]),
    (Role::NWPen, &["pencil", "draft"]),
    (
        Role::No,
        &[
            "not-allowed",
            "no-drop",
            "forbidden",
            "crossed_circle",
            "circle",
            "dnd-no-drop",
            "03b6e0fcb3499374a867c041f52298f0",
        ],
    ),
    (
        Role::SizeNS,
        &[
            "ns-resize",
            "n-resize",
            "s-resize",
            "size_ver",
            "sb_v_double_arrow",
            "v_double_arrow",
            "row-resize",
            "split_v",
            "top_side",
            "bottom_side",
            "00008160000006810000408080010102",
            "2870a09082c103050810ffdffffe0204",
        ],
    ),
    (
        Role::SizeWE,
        &[
            "ew-resize",
            "e-resize",
            "w-resize",
            "size_hor",
            "sb_h_double_arrow",
            "h_double_arrow",
            "col-resize",
            "split_h",
            "left_side",
            "right_side",
            "028006030e0e7ebffc7f7070c0600140",
            "14fef782d02440884392942c11205230",
        ],
    ),
    (
        Role::SizeNWSE,
        &[
            "nwse-resize",
            "nw-resize",
            "se-resize",
            "size_fdiag",
            "bd_double_arrow",
            "top_left_corner",
            "bottom_right_corner",
            "c7088f0f3e6c8088236ef8e1e3e70000",
        ],
    ),
    (
        Role::SizeNESW,
        &[
            "nesw-resize",
            "ne-resize",
            "sw-resize",
            "size_bdiag",
            "fd_double_arrow",
            "top_right_corner",
            "bottom_left_corner",
            "fcf1c3c7cd4491d801f1e1c78f100000",
        ],
    ),
    (
        Role::SizeAll,
        &[
            "move",
            "all-scroll",
            "fleur",
            "size_all",
            "grabbing",
            "closedhand",
            "dnd-move",
            "4498f0e0c1937ffe01fd06f973665830",
            "9081237383d90e509aa00f00170e968f",
        ],
    ),
    (Role::UpArrow, &["up-arrow", "center_ptr", "sb_up_arrow"]),
    (
        Role::Hand,
        &[
            "pointer",
            "hand",
            "hand1",
            "hand2",
            "pointing_hand",
            "grab",
            "openhand",
            "e29285e634086352946a0e7090d73106",
            "9d800788f1b08800ae810202380a0822",
        ],
    ),
];

/// The theme's description, used for both `index.theme` and `cursor.theme`.
pub fn index_theme() -> String {
    format!(
        "[Icon Theme]\n\
         Name={THEME}\n\
         Comment=Animated glitch arrow (10 frames @ {FPS} fps)\n\
         Inherits=Adwaita\n"
    )
}

/// One animated Xcursor file.
pub fn xcursor_file(role: Role) -> Vec<u8> {
    const IMAGE: u32 = 0xFFFD_0002;
    let pointer = draw(role);
    let delay = (1000 + FPS / 2) / FPS; // milliseconds per frame, rounded: 17
    let premultiplied: Vec<_> = pointer
        .frames
        .iter()
        .map(|frame| {
            // Xcursor pixels are premultiplied ARGB in little-endian, i.e. B, G, R, A bytes
            frame.map(|[r, g, b, a]| {
                let by_alpha = |v: u8| (u32::from(v) * u32::from(a) / 255) as u8;
                [by_alpha(b), by_alpha(g), by_alpha(r), a]
            })
        })
        .collect();

    let count = SCALES.len() * premultiplied.len();
    let mut contents: Vec<u32> = vec![16, 0x10000, count as u32]; // header size, version, entries
    let mut images = Vec::new();
    let start = 16 + 12 * count;
    for k in SCALES {
        let nominal = (BASE_SIZE * k) as u32;
        for frame in &premultiplied {
            contents.extend([IMAGE, nominal, (start + images.len()) as u32]);
            let image = frame.enlarged(k);
            let hotspot = (pointer.hotspot.0 * k, pointer.hotspot.1 * k);
            let size = (image.width() as u32, image.height() as u32);
            for v in [36, IMAGE, nominal, 1, size.0, size.1, hotspot.0 as u32, hotspot.1 as u32, delay] {
                images.extend(v.to_le_bytes());
            }
            images.extend(image.bytes());
        }
    }
    let mut out = b"Xcur".to_vec();
    out.extend(contents.iter().flat_map(|v| v.to_le_bytes()));
    out.extend(images);
    out
}

/// The whole theme folder as a `.tar.gz`. Timestamps are fixed, so rebuilding gives the same file.
pub fn theme_tar_gz() -> io::Result<Vec<u8>> {
    let gzip = GzBuilder::new().mtime(0).write(Vec::new(), Compression::best());
    let mut tar = Builder::new(gzip);
    let index = index_theme();
    add_file(&mut tar, "index.theme", index.as_bytes())?;
    add_file(&mut tar, "cursor.theme", index.as_bytes())?;
    for &(role, names) in NAMES {
        let (main, aliases) = names.split_first().expect("every pointer has a name");
        add_file(&mut tar, &format!("cursors/{main}"), &xcursor_file(role))?;
        for alias in aliases {
            let mut header = Header::new_ustar();
            header.set_entry_type(EntryType::Symlink);
            header.set_mode(0o777);
            header.set_size(0);
            header.set_mtime(0);
            tar.append_link(&mut header, format!("{THEME}/cursors/{alias}"), main)?;
        }
    }
    tar.into_inner()?.finish()
}

fn add_file(tar: &mut Builder<impl Write>, name: &str, data: &[u8]) -> io::Result<()> {
    let mut header = Header::new_ustar();
    header.set_entry_type(EntryType::Regular);
    header.set_mode(0o644);
    header.set_size(data.len() as u64);
    header.set_mtime(0);
    tar.append_data(&mut header, format!("{THEME}/{name}"), data)
}

/// Installs the theme for the current user without the app.
pub fn install_sh() -> String {
    format!(
        r#"#!/bin/sh
# Installs the {THEME} cursor theme for the current user and selects it.
set -e
cd "$(dirname "$0")"
mkdir -p "$HOME/.icons"
rm -rf "$HOME/.icons/{THEME}"
tar -xzf {THEME}.tar.gz -C "$HOME/.icons"
# Never write through a link: that would change the theme it leads to
if [ -L "$HOME/.icons/default" ]; then rm "$HOME/.icons/default"; fi
mkdir -p "$HOME/.icons/default"
rm -f "$HOME/.icons/default/index.theme"
printf '[Icon Theme]\nInherits={THEME}\n' > "$HOME/.icons/default/index.theme"
if command -v gsettings >/dev/null 2>&1; then
  gsettings set org.gnome.desktop.interface cursor-theme '{THEME}' 2>/dev/null || true
fi
if command -v plasma-apply-cursortheme >/dev/null 2>&1; then
  plasma-apply-cursortheme {THEME} || true
fi
echo "Installed {THEME}. Log out and back in if some apps still show the old cursor."
"#
    )
}
