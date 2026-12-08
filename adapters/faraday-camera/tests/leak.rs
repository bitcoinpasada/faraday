//! The wipe of faraday-camera's captured frame, under the leak allocator (07 §6.2, F336).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use faraday_camera::Frame;
use faraday_leak_scan::Leak;

#[global_allocator]
static LEAK: Leak = Leak::new();

/// Invariant: a captured `Frame` wipes its luma and chroma planes when it drops.
/// Regression: `Frame` lost its `ZeroizeOnDrop`, so a dropped camera frame (a SeedQR, written words) stayed in its blocks.
/// Owner: adapter
#[test]
fn a_dropped_camera_frame_wipes_its_planes() {
    let luma: Vec<u8> = (0..4096u32)
        .map(|i| (i.wrapping_mul(2_654_435_761) >> 11) as u8)
        .collect();
    let chroma: Vec<u8> = (0..2048u32)
        .map(|i| (i.wrapping_mul(40_503) >> 5) as u8)
        .collect();
    let make = || Frame {
        width: 64,
        height: 64,
        luma: luma.clone(),
        chroma: Some(chroma.clone()),
    };
    assert!(Leak::wiped(&luma[100..132], make));
    assert!(Leak::wiped(&chroma[100..132], make));
}
