//! Streams the kernel's `vivid` test driver, when one is loaded.
//!
//! `vivid` is the in-tree V4L2 test pattern generator: it presents a
//! capture node that behaves like a camera and paints a moving pattern.
//! It is the only way to exercise this crate's `ioctl` path without
//! hardware, and it is exactly the path that cannot be unit-tested: the
//! struct layouts and request numbers are checked as the crate compiles,
//! but only a driver says whether they are right.
//!
//! The module is not loaded here: `modprobe` needs root, and this test
//! never asks for it. With no `vivid` node the test prints why it did
//! nothing and passes, so `just` is the same on a box with the module
//! and a box without.

use std::path::PathBuf;
use std::time::Duration;

use faraday_v4l2::{Camera, Size};

/// The first `/dev/videoN` whose driver is `vivid` *and* which
/// `find()` would pick — that is, a capture node, not the output or
/// metadata nodes `vivid` also creates.
fn vivid_node() -> Option<PathBuf> {
    let path = faraday_v4l2::find()?;
    let name = path.file_name()?.to_str()?;
    let n = name.strip_prefix("video")?;
    let driver = std::fs::read_to_string(format!("/sys/class/video4linux/video{n}/name")).ok()?;
    driver.starts_with("vivid").then_some(path)
}

/// Invariant: a V4L2 capture node delivers ten frames of the size it says, with luma that is not flat and the chroma its format gives.
/// Regression: a wrong struct layout or request number was found only on the first real camera.
/// Owner: adapter
#[test]
fn streams_ten_frames_from_vivid() {
    let Some(path) = vivid_node() else {
        faraday_test_support::skip(
            "VIVID",
            "no vivid capture device. Load the kernel's test driver (modprobe vivid) to run this \
             test; it is not loaded from here",
        );
        return;
    };

    let mut camera = Camera::open(&path, Size::VGA).expect("vivid should open at 640x480");
    let size = camera.size();
    eprintln!(
        "{}: {} at {}x{}",
        path.display(),
        camera.format(),
        size.width,
        size.height
    );

    let mut frames = Vec::new();
    // Twenty tries for ten frames: vivid paints at its own rate and a
    // poll may time out.
    for _ in 0..20 {
        if frames.len() == 10 {
            break;
        }
        if let Some(frame) = camera
            .frame(Duration::from_millis(500))
            .expect("a dequeue should not fail")
        {
            frames.push(frame);
        }
    }
    assert_eq!(frames.len(), 10, "vivid should deliver ten frames");
    for f in &frames {
        assert_eq!(
            f.luma.len(),
            usize::from(f.width) * usize::from(f.height),
            "a frame's luma is width x height bytes"
        );
        assert!(f.width > 0 && f.height > 0);
        // A frame of one value is a conversion that read the wrong
        // plane or the wrong stride; vivid's pattern is never flat.
        let first = f.luma[0];
        assert!(
            f.luma.iter().any(|&v| v != first),
            "a frame should not be one flat value"
        );
        // A colour device gives colour: the preview is drawn from it,
        // and only a GREY device leaves it out.
        if camera.format() == "GREY" {
            assert_eq!(f.chroma, None, "GREY has no colour to give");
        } else {
            let uv = f.chroma.as_ref().expect("a colour format gives chroma");
            let (cw, ch) = (
                usize::from(f.width).div_ceil(2),
                usize::from(f.height).div_ceil(2),
            );
            assert_eq!(uv.len(), cw * ch * 2, "one pair per 2x2 block of luma");
        }
    }
}
