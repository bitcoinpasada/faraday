//! The `flow` tour: a step flow as a person walks it, Make a new wallet from Home: the Vault
//! question answered No, the kind's choices, Multisig, Continue, and Back out to Home's page
//! (03 §9; 06 §4.3).

use super::nav::back;
use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    t.press("faraday-home.Make")?;
    // The flow opens on the Vault question: Open a vault on a stick, then No.
    t.step("vault")?;
    t.press_nth("faraday-present.Own", 1)?;
    t.step("kind")?;
    t.press_nth("faraday-present.Own", 1)?;
    t.step("multisig")?;
    t.press("faraday-present.Forward")?;
    t.step("next")?;
    back(t)?;
    t.step("back")
}
