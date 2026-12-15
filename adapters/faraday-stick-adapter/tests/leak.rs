//! The stick adapter's kept pictures wipe at `Exit`, under the leak allocator (07 §6.2, P13).
#![allow(
    clippy::disallowed_methods,
    reason = "a leak test copies the secret it plants, to name the form it looks for"
)]

use std::sync::Arc;

use faraday_leak_scan::Leak;
use faraday_port::values::Pace;
use faraday_port::{Adapters, Effect, Exit, Frame, Order, Waker};
use faraday_stick_adapter::{Calibration, Stick, StickOptions};
use faraday_text::Text;

#[global_allocator]
static LEAK: Leak = Leak::new();

struct Quiet;

impl Waker for Quiet {
    fn wake(&self) {}
}

const WIDTH: u16 = 480;
const HEIGHT: u16 = 640;

/// A picture of no flat colour, so a window of it is found only where the picture is.
fn picture() -> Vec<u8> {
    let mut rgba = Vec::with_capacity(usize::from(WIDTH) * usize::from(HEIGHT) * 4);
    for i in 0..usize::from(WIDTH) * usize::from(HEIGHT) {
        let n = i as u32;
        rgba.extend_from_slice(&[
            (n.wrapping_mul(37) >> 2) as u8 | 0x08,
            (n.wrapping_mul(91) >> 3) as u8 | 0x04,
            (n.wrapping_mul(151) >> 1) as u8 | 0x08,
            255,
        ]);
    }
    rgba
}

fn rgb565(r: u8, g: u8, b: u8) -> [u8; 2] {
    let packed = ((u16::from(r) & 0xf8) << 8) | ((u16::from(g) & 0xfc) << 3) | (u16::from(b) >> 3);
    packed.to_le_bytes()
}

/// Invariant: after `Order::Exit` the stick adapter holds no copy of the last picture it showed: neither the kept frame, nor its converted copy, nor the panel's kept copy.
/// Regression: `Exit` stopped wiping the presenter's kept frame or converted copy, or the panel's, so the last screen (a seed, a passphrase) stayed in the adapter's memory after a lock.
/// Owner: adapter
#[test]
fn an_exit_leaves_no_copy_of_the_last_picture() {
    let dir = std::env::temp_dir();
    let panel = dir.join(format!("faraday-stick-leak-{}", std::process::id()));
    let options = StickOptions {
        fb: Text::of(panel.to_str().expect("a path")),
        size: Some((WIDTH, HEIGHT)),
        depth: Some(16),
        dpi: Some(160),
        native: None,
        mount: None,
        pointer_speed: None,
        touch_grid: None,
        touch_name: None,
        calibration: Calibration::default(),
        files: Text::of(dir.to_str().expect("a path")),
        verbose: false,
        timings: false,
        boot_report: false,
        input: Vec::new(),
        frames: None,
        camera: None,
        no_camera: true,
    };
    let mut stick = Stick::open(options, Arc::new(Quiet)).expect("opens");

    let rgba = picture();
    let at = 1000 * 4;
    let kept = rgba[at..at + 32].to_vec();
    let mut converted = Vec::new();
    for px in rgba[at..at + 32].chunks(4) {
        converted.extend_from_slice(&rgb565(px[0], px[1], px[2]));
    }
    Leak::watch(&kept);
    Leak::watch(&converted);
    Leak::arm();
    stick.present(&Frame {
        width: WIDTH,
        height: HEIGHT,
        rgba: &rgba,
        changed: &[],
        moved: None,
        regions: &[],
        pace: Pace::Rest,
    });
    // The caller's own picture goes; what is left is what the adapter kept.
    drop(rgba);
    let before = Leak::copies();
    assert!(
        before >= 2,
        "the adapter keeps the picture it showed: {before} blocks"
    );

    stick.carry(Effect::Order(Order::Exit(Exit::Lock)));
    let after = Leak::copies();
    Leak::disarm();
    let _ = std::fs::remove_file(&panel);
    assert_eq!(
        after, 0,
        "{after} blocks still hold the last picture after the Exit"
    );
}
