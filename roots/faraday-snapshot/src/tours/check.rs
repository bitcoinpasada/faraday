//! The `check` tour: the Check page, and each of its checks opened and left by the navigation
//! (06 §4).

use super::nav::{Go, go};
use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    go(t, Go::Check)?;
    t.step("check")?;
    let checks = t.count("faraday-checks-area.Check");
    for i in 0..checks {
        t.press_nth("faraday-checks-area.Check", i)?;
        t.step(&format!("check-{i}"))?;
        go(t, Go::Check)?;
        t.refresh()?;
    }
    Ok(())
}
