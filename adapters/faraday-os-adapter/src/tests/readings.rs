//! What the adapter makes of what it reads: the Starter's settings file and a USB camera's formats.

use crate::{camera, places};

/// Invariant: A settings file that is missing, empty or longer than a short line is not read as settings, and one line is read trimmed.
/// Regression: a large file was read whole, or an empty one was taken for a setting.
/// Owner: adapter
#[test]
fn a_settings_file_that_is_missing_empty_or_too_long_is_not_read() {
    let dir = std::env::temp_dir().join(format!("faraday-os-settings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let file = dir.join("settings.txt");
    std::fs::write(&file, "text=large\n").expect("written");
    assert_eq!(
        places::read_settings(&file).map(|t| t.as_str().to_owned()),
        Some(String::from("text=large"))
    );
    std::fs::write(&file, "x".repeat(256)).expect("written");
    assert!(places::read_settings(&file).is_some());
    std::fs::write(&file, "x".repeat(257)).expect("written");
    assert!(places::read_settings(&file).is_none());
    std::fs::write(&file, "\n").expect("written");
    assert!(places::read_settings(&file).is_none());
    assert!(places::read_settings(&dir.join("none.txt")).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The descriptors of a USB camera whose video streaming interface lists `format`.
pub(super) fn descriptors(format: u8) -> Vec<u8> {
    let mut d = vec![18, 1];
    d.extend([0; 16]);
    d.extend([9, 2, 0, 0, 2, 1, 0, 0x80, 50]);
    // The control interface, whose selector unit shares its subtype with the uncompressed format.
    d.extend([9, 4, 0, 0, 1, 0x0E, 0x01, 0, 0]);
    d.extend([7, 0x24, 0x04, 1, 1, 2, 0]);
    // The streaming interface and its format.
    d.extend([9, 4, 1, 0, 0, 0x0E, 0x02, 0, 0]);
    d.extend([11, 0x24, format, 1, 1, 0, 0, 0, 0, 0, 0]);
    d
}

/// Invariant: A USB camera counts for the stick only when its video streaming interface offers uncompressed frames; one that offers only Motion JPEG or a frame-based format does not, nor does a damaged descriptor list.
/// Regression: a class-specific descriptor of the control interface, or a Motion JPEG format, was taken for an uncompressed format, and This computer read green for a camera the stick cannot use.
/// Owner: adapter
#[test]
fn a_camera_counts_only_with_uncompressed_frames() {
    assert!(camera::offers_uncompressed(&descriptors(0x04)));
    assert!(!camera::offers_uncompressed(&descriptors(0x06)));
    assert!(!camera::offers_uncompressed(&descriptors(0x10)));
    let mut cut = descriptors(0x04);
    cut.truncate(cut.len() - 3);
    assert!(!camera::offers_uncompressed(&cut));
}
