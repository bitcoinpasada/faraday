//! The `vaultway` tour: Vaults with no vault, which opens Make a new vault in place of an empty
//! list.

use super::nav::{Go, go};
use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    go(t, Go::Vaults)?;
    t.step("new-vault")
}
