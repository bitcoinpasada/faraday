//! The `settings` tour: Home on a phone, the top bar's ⋮, the open menu, its Settings row and
//! Settings (07 TS23). It names its window (`tours::WINDOWS`): the navigation bar's.

use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    t.press("faraday-device-product.More")?;
    t.step("more-menu")?;
    t.press("faraday-device-product.Open")?;
    t.step("settings")
}
