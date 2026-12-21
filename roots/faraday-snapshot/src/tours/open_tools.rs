//! The `open-tools` tour: Tools, and each of its catalog's tiles opened and left by the
//! navigation (06 §4).

use super::nav::{Go, go};
use crate::runner::Tour;

/// What a person presses to leave what a tile opened, in the order they look for it: the page's
/// Back, a sheet's own Back or Cancel.
const WAYS_OUT: [&str; 4] = [
    "faraday-present.Back",
    "faraday-device-product.Back",
    "faraday-scan.Cancel",
    "faraday-word-list.Close",
];

/// Leaves a page or a sheet with no bar by its way out.
fn leave(t: &mut Tour) -> Result<(), String> {
    match WAYS_OUT.iter().find(|kind| t.count(kind) > 0) {
        Some(kind) => t.press_nth(kind, 0),
        None => Err(String::from("no way out of the page a tile opened")),
    }
}

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    go(t, Go::Tools)?;
    t.step("tools")?;
    let tiles = t.count("faraday-tools-area.Catalog");
    for i in 0..tiles {
        t.press_nth("faraday-tools-area.Catalog", i)?;
        t.step(&format!("tile-{i}"))?;
        // A tile that opens a flow, a form or a sheet leaves the bar behind: its way out leads back.
        for _ in 0..3 {
            if t.count("faraday-device-product.Open") > 0 || t.count("faraday-home.Place") > 0 {
                break;
            }
            leave(t).map_err(|e| format!("tile {i}: {e}"))?;
            t.refresh()?;
        }
        go(t, Go::Tools)?;
        t.refresh()?;
    }
    Ok(())
}
