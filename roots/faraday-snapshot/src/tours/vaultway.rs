//! The `vaultway` tour: the Vaults page with no vault, and its New vault sheet.

use super::nav::{Go, go};
use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    go(t, Go::Vaults)?;
    t.step("vaults")?;
    t.press("faraday-vault-list.Create")?;
    t.step("new-vault")
}
