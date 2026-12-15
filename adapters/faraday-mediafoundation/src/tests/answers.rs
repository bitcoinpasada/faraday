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

/// Invariant: A camera whose stream ends (it was unplugged) reads as not found, and a reader's error reads as no known failure.
/// Regression: the end of a Media Foundation stream was read as the reader's error flag, so an unplugged camera showed as a failing one.
/// Owner: adapter
#[test]
fn a_stream_that_ends_is_a_camera_gone() {
    assert_eq!(failure_of_status(0x2), Some(Failure::NotFound));
    assert_eq!(failure_of_status(0x3), Some(Failure::NotFound));
    assert_eq!(failure_of_status(0x1), None);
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

/// Invariant: A camera started where Media Foundation is not says at once that it is not found, and stopping it waits for nothing.
/// Regression: the capture started off Windows sent nothing, so the lens waited for frames that never came.
/// Owner: adapter
#[cfg(not(windows))]
#[test]
fn off_windows_a_camera_is_not_found_at_once() {
    use crate::{Camera, Message};

    let (tx, rx) = std::sync::mpsc::sync_channel(2);
    let camera = Camera::start(None, tx);
    assert_eq!(rx.try_recv().ok(), Some(Message::Unavailable(Some(Failure::NotFound))));
    drop(camera);
    assert!(crate::devices().is_empty());
}
