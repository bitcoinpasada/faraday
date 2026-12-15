//! The `power` tour: the Power sheet from the top bar, and Cancel putting it away. The bar's
//! power button opens its menu, whose last row is Power off. The small panel's bar has no power
//! button: there the tour goes to Settings from Home's places and opens the ⋮ menu, whose last
//! row is Power off (06 §4.5).

use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    if has(t, "faraday-device-product.PowerMenu") {
        t.press("faraday-device-product.PowerMenu")?;
        t.step("menu")?;
    } else if !has(t, "faraday-device-product.Power") {
        t.press_last("faraday-home.Place")?;
        t.step("settings")?;
        t.press("faraday-device-product.More")?;
        t.step("menu")?;
    }
    t.press("faraday-device-product.Power")?;
    t.step("power-sheet")?;
    t.press("faraday-power.Away")?;
    t.step("away")
}

/// Whether the frame last taken has a control with this press.
fn has(t: &Tour, kind: &str) -> bool {
    t.look()
        .is_some_and(|l| l.hits.iter().any(|h| h.message == kind))
}
