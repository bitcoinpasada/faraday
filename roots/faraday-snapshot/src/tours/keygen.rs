//! The `keygen` tour: Make a new key from the Wallets start page, its first step and the other
//! way to make one, where the page offers Make a new key.

use super::nav::{Go, go};
use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    go(t, Go::Wallets)?;
    t.step("wallets")?;
    // The wide windows' Wallets start offers Make a wallet, Restore and Add a key only.
    if t.count("faraday-wallets.NewKey") == 0 {
        return Ok(());
    }
    t.press("faraday-wallets.NewKey")?;
    t.step("source")?;
    t.press_nth("faraday-present.Own", 1)?;
    t.step("codex32")
}
