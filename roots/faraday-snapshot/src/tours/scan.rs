//! The `scan` tour: the scan sheet's viewfinder over a fixture picture, from the sheet opening
//! on the camera to a code read in it, with two cameras to choose between, the line about holding
//! a code square-on and the viewfinder enlarged.

use faraday_fixture_adapters::Scripted;
use faraday_port::Text;

use super::nav::{Go, go};
use crate::runner::Tour;

/// The picture's size: the square's own shape.
const FRAME: (u16, u16) = (160, 120);

/// A picture in grey: a light wall with a darker corner, and a dark square standing for a code.
fn picture() -> Vec<u8> {
    let (w, h) = (usize::from(FRAME.0), usize::from(FRAME.1));
    let mut luma = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let code = (50..110).contains(&x) && (30..90).contains(&y);
            let checker = code && ((x / 6) + (y / 6)) % 2 == 0;
            luma.push(if checker {
                20
            } else if code {
                235
            } else {
                // A wall that darkens toward the lower right.
                (190 - (x + y) / 4) as u8
            });
        }
    }
    luma
}

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.input(&[Scripted::Cameras(vec![
        Text::of("Front camera"),
        Text::of("Back camera"),
    ])]);
    t.step("home")?;
    open(t)?;
    t.step("starting")?;
    t.input(&[Scripted::CameraFrame {
        width: FRAME.0,
        height: FRAME.1,
        luma: picture(),
    }]);
    t.step("picture")?;
    t.input(&[Scripted::CameraSeen(false)]);
    t.step("found")?;
    // The code stays in view unread: after four seconds the line says how to hold it.
    for _ in 0..5 {
        t.input(&[
            Scripted::CameraSeen(false),
            Scripted::CameraFrame {
                width: FRAME.0,
                height: FRAME.1,
                luma: picture(),
            },
            Scripted::Wait(1000),
        ]);
    }
    t.step("hint")?;
    // The corner button takes the picture over the window; Put back returns it.
    t.press("faraday-scan.Enlarge")?;
    t.step("enlarged")?;
    t.press("faraday-scan.PutBack")?;
    t.input(&[Scripted::CameraSeen(true)]);
    t.step("read")
}

/// The scan sheet opened as a person opens it: the sidebar's or the rail's Scan where the window
/// has one, else Check's Decode a transaction and its Scan.
fn open(t: &mut Tour) -> Result<(), String> {
    if t.count("faraday-device.OpenScan") > 0 {
        return t.press("faraday-device.OpenScan");
    }
    go(t, Go::Check)?;
    t.step("check")?;
    // The Check page's third row is Decode a transaction; nothing is held, so the card keeps its
    // three ways in under the pick's line: Type it, Scan, Open Files.
    t.press_nth("faraday-checks-area.Check", 2)?;
    t.step("decode")?;
    t.press_nth("faraday-present.Own", 1)
}
