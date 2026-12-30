//! The first versions of this project were written in Python. `golden.txt` holds the hotspot and a
//! checksum of all pixels of every pointer as that version drew them: role, x, y, CRC-32.

use pibby_core::pointers::{FRAMES, Role, draw};

#[test]
fn every_pointer_is_pixel_identical_to_the_python_version() {
    let golden: Vec<&str> = include_str!("golden.txt").lines().collect();
    assert_eq!(golden.len(), Role::ALL.len());
    for (role, expected) in Role::ALL.into_iter().zip(golden) {
        let pointer = draw(role);
        assert_eq!(pointer.frames.len(), FRAMES);
        let mut crc = crc32fast::Hasher::new();
        for frame in &pointer.frames {
            crc.update(&[frame.width() as u8, frame.height() as u8]);
            crc.update(frame.bytes());
        }
        let (x, y) = pointer.hotspot;
        assert_eq!(format!("{} {x} {y} {:08x}", role.name(), crc.finalize()), expected);
    }
}
