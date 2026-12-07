//! The `open-tools` tour: Tools, and each of its catalog's tiles opened and left by the
//! navigation (06 §4).

use super::nav::{Go, go};
use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    go(t, Go::Tools)?;
    t.step("tools")?;
    let tiles = t.count("faraday-tools-area.Catalog");
    for i in 0..tiles {
        t.press_nth("faraday-tools-area.Catalog", i)?;
        t.step(&format!("tile-{i}"))?;
        go(t, Go::Tools)?;
        t.refresh()?;
    }
    Ok(())
}
