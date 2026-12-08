//! The `check-address` tour: Check an address from the Check page, with nothing loaded.

use super::nav::{Go, go};
use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    go(t, Go::Check)?;
    t.step("check")?;
    // The second check of the page is Check an address.
    t.press_nth("faraday-checks-area.Check", 1)?;
    t.step("empty")
}
