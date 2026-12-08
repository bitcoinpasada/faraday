//! The `addkey` tour: Add a key from the Wallets start page, its ways in.

use super::nav::{Go, go};
use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    go(t, Go::Wallets)?;
    t.step("wallets")?;
    t.press("faraday-wallets.AddKey")?;
    t.step("ways")
}
