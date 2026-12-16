//! The `open-tools` tour: Tools, and each of its catalog's tiles opened and left by the
//! navigation (06 §4).

use super::nav::{Go, back, go};
use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    go(t, Go::Tools)?;
    t.step("tools")?;
    let tiles = t.count("faraday-tools-area.Catalog");
    for i in 0..tiles {
        t.press_nth("faraday-tools-area.Catalog", i)?;
        t.step(&format!("tile-{i}"))?;
        // A tile that opens a flow or a form is a page with no bar: its Back leads out.
        for _ in 0..3 {
            if t.count("faraday-device-product.Open") > 0 || t.count("faraday-home.Place") > 0 {
                break;
            }
            if let Err(e) = back(t) {
                let kinds: Vec<String> = t.look().map_or(vec![], |l| {
                    l.hits.iter().map(|h| h.message.to_string()).collect()
                });
                return Err(format!("tile {i}: {e}: {kinds:?}"));
            }
            t.refresh()?;
        }
        go(t, Go::Tools)?;
        t.refresh()?;
    }
    Ok(())
}
