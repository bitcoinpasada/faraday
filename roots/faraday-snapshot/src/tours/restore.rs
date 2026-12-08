//! The `restore` tour: Restore an existing wallet from the Wallets start page, at its first step.

use super::nav::{Go, go};
use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    go(t, Go::Wallets)?;
    t.step("wallets")?;
    t.press("faraday-wallets.Restore")?;
    t.step("kind")
}
