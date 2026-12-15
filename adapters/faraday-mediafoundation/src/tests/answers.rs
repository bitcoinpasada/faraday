//! The failures an `HRESULT` and a stream's end stand for, and a captured plane becoming a frame.

use crate::{Failure, MAX_WIDTH, failure_of_hresult, failure_of_status, from_plane};

/// Invariant: A camera Windows' privacy setting refuses reads as refused, one another program holds reads as in use, and one that is missing or gone reads as not found, so the scan sheet says which.
/// Regression: the Windows camera's failures were all told to the app as unavailable, and the scan sheet could not point the person at the privacy setting.
/// Owner: adapter
#[test]
fn a_refused_a_held_and_a_missing_camera_are_told_apart() {
    assert_eq!(failure_of_hresult(0x8007_0005), Some(Failure::Refused));
    assert_eq!(failure_of_hresult(0xC00D_3704), Some(Failure::InUse));
    assert_eq!(failure_of_hresult(0x8007_0020), Some(Failure::InUse));
    assert_eq!(failure_of_hresult(0x8007_048F), Some(Failure::NotFound));
    assert_eq!(failure_of_hresult(0x8007_0490), Some(Failure::NotFound));
    assert_eq!(failure_of_hresult(0x8007_0002), Some(Failure::NotFound));
    // Any other failure is none of the three: the app shows the camera unavailable.
    assert_eq!(failure_of_hresult(0x8000_4005), None);
}

/// Invariant: A Windows with no camera to open (none attached, the chosen one gone, or no Media Foundation) reads as not found, and a camera unplugged while it captures reads the same; a stream that only ended reads as no known failure.
/// Regression: no camera was told as the camera failing, so the scan sheet said the camera did not work on a computer that has none.
/// Owner: adapter
#[test]
fn no_camera_to_open_is_not_found() {
    assert_eq!(failure_of_status(1), Some(Failure::NotFound));
    assert_eq!(failure_of_status(3), None);
    assert_eq!(failure_of_hresult(0xC00D_3E85), Some(Failure::NotFound));
    assert_eq!(failure_of_hresult(0xC00D_3E86), Some(Failure::InUse));
}

/// Invariant: A full-HD plane from Media Foundation reaches the scanner shrunk to the widest frame kept, with its chroma, and a plane shorter than its rows gives no frame.
/// Regression: the Windows capture passed the device's full width on, or read past a plane shorter than the size it claimed.
/// Owner: adapter
#[test]
fn a_wide_plane_is_shrunk_and_a_short_one_refused() {
    let (width, height) = (1920, 1080);
    let luma = vec![16u8; width * height];
    let chroma = vec![128u8; width * height / 2];
    let frame = from_plane(&luma, width, height, width, Some((&chroma, width))).expect("a frame");
    assert!(usize::from(frame.width) <= MAX_WIDTH);
    assert_eq!(usize::from(frame.width), width / 2);
    assert!(frame.chroma.is_some());
    assert!(from_plane(&luma[..width], width, height, width, None).is_none());
}

/// Invariant: Only a frame NV12 can hold reaches the scanner: a width and height that are even and not zero, at least two rows, and rows no narrower than the width.
/// Regression: a frame of an odd size, or rows narrower than the picture, was read as NV12 and its chroma taken from the wrong place.
/// Owner: adapter
#[test]
fn a_frame_nv12_cannot_hold_is_refused() {
    let luma = vec![16u8; 64 * 64];
    assert!(from_plane(&luma, 64, 48, 64, None).is_some());
    assert!(from_plane(&luma, 0, 48, 64, None).is_none());
    assert!(from_plane(&luma, 64, 1, 64, None).is_none());
    assert!(from_plane(&luma, 63, 48, 64, None).is_none());
    assert!(from_plane(&luma, 64, 47, 64, None).is_none());
    assert!(from_plane(&luma, 64, 48, 32, None).is_none());
}

/// Invariant: A camera started where Media Foundation is not says at once that it is not found, and stopping it waits for nothing.
/// Regression: the capture started off Windows sent nothing, so the lens waited for frames that never came.
/// Owner: adapter
#[cfg(not(windows))]
#[test]
fn off_windows_a_camera_is_not_found_at_once() {
    use crate::{Camera, Message};

    let (tx, rx) = std::sync::mpsc::sync_channel(2);
    let camera = Camera::start(None, tx);
    assert_eq!(
        rx.try_recv().ok(),
        Some(Message::Unavailable(Some(Failure::NotFound)))
    );
    drop(camera);
    assert!(crate::devices().is_empty());
}
