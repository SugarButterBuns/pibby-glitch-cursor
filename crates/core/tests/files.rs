//! Reads the finished cursor files back and checks what is in them.
// `clippy.toml` allows `unwrap` inside #[test] functions; this is for the helpers around them
#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::io::Read;

use pibby_core::pointers::{Role, draw};
use pibby_core::sprite::Sprite;
use pibby_core::{THEME, credits, linux, windows};

fn u16_at(data: &[u8], at: usize) -> usize {
    u16::from_le_bytes(data[at..at + 2].try_into().unwrap()).into()
}

fn u32_at(data: &[u8], at: usize) -> usize {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap()) as usize
}

/// Splits RIFF data into its `(name, contents)` chunks.
fn chunks(mut data: &[u8]) -> Vec<(&[u8], &[u8])> {
    let mut out = Vec::new();
    while !data.is_empty() {
        let len = u32_at(data, 4);
        out.push((&data[..4], &data[8..8 + len]));
        data = &data[8 + len.next_multiple_of(2)..];
    }
    out
}

#[test]
fn ani_files_hold_every_frame_in_every_size() {
    for role in Role::ALL {
        let file = windows::ani_file(role);
        let riff = chunks(&file);
        assert_eq!((riff.len(), riff[0].0, &riff[0].1[..4]), (1, &b"RIFF"[..], &b"ACON"[..]));
        let parts = chunks(&riff[0].1[4..]);
        let names: Vec<_> = parts.iter().map(|p| p.0).collect();
        assert_eq!(names, [b"LIST", b"anih", b"LIST"]);
        assert_eq!((u32_at(parts[1].1, 4), u32_at(parts[1].1, 28)), (10, 1), "10 frames of 1/60 s");

        let pointer = draw(role);
        let frames = chunks(&parts[2].1[4..]);
        assert_eq!(frames.len(), 10);
        for ((_, cur), frame) in frames.into_iter().zip(&pointer.frames) {
            assert_eq!((u16_at(cur, 2), u16_at(cur, 4)), (2, 4), "a cursor with 4 images");
            for k in 1..=4 {
                let entry = &cur[6 + 16 * (k - 1)..][..16];
                assert_eq!(usize::from(entry[0]), 32 * k);
                assert_eq!((u16_at(entry, 4), u16_at(entry, 6)), (pointer.hotspot.0 * k, pointer.hotspot.1 * k));
                let png = &cur[u32_at(entry, 12)..][..u32_at(entry, 8)];
                assert_eq!(Sprite::from_png(png).unwrap(), frame.enlarged(k).padded_square(32 * k));
            }
        }
    }
}

#[test]
fn linux_theme_has_all_103_names() {
    let tar_gz = linux::theme_tar_gz().unwrap();
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(&tar_gz[..]));
    let (mut files, mut links) = (BTreeSet::new(), Vec::new());
    for entry in tar.entries().unwrap() {
        let mut entry = entry.unwrap();
        let path = entry.path().unwrap().to_str().unwrap().to_owned();
        let name = path.strip_prefix(&format!("{THEME}/")).expect("inside the theme folder").to_owned();
        match entry.link_name().unwrap() {
            Some(target) => links.push(format!("cursors/{}", target.to_str().unwrap())),
            None => {
                let mut data = Vec::new();
                entry.read_to_end(&mut data).unwrap();
                assert!(!name.starts_with("cursors/") || data.starts_with(b"Xcur"));
                assert!(files.insert(name));
            }
        }
    }
    assert_eq!((files.len(), links.len()), (2 + 15, 88));
    assert!(links.iter().all(|target| files.contains(target)), "a link leads nowhere");
}

/// The files in `dist/` and CREDITS.md are written by `cargo xtask`. This fails when somebody
/// changed the code and forgot to run it.
#[test]
fn committed_files_are_up_to_date() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let check = |path: &str, expected: &[u8]| {
        let found = std::fs::read(format!("{root}/{path}")).unwrap_or_default();
        // Git may have changed line ends in text files
        let plain = |data: &[u8]| data.iter().copied().filter(|&b| b != b'\r').collect::<Vec<u8>>();
        let same = if path.ends_with(".ani") { found == expected } else { plain(&found) == plain(expected) };
        assert!(same, "{path} is out of date: run `cargo xtask cursors` and `cargo xtask credits`");
    };
    for role in Role::ALL {
        check(&format!("dist/windows/{}", windows::file_name(role)), &windows::ani_file(role));
    }
    check("dist/windows/install.inf", windows::inf_file().as_bytes());
    check("dist/linux/install.sh", linux::install_sh().as_bytes());
    check("CREDITS.md", credits::markdown().as_bytes());
    check("dist/CREDITS.md", credits::markdown().as_bytes());
}
