//! The `flow` tour: a step flow as a person walks it, Make a new wallet from Home: the kind's
//! choices, Multisig, Continue, and Back out to Home's page (03 §9; 06 §4.3).

use super::nav::back;
use crate::runner::Tour;

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    t.press("faraday-home.Make")?;
    t.step("kind")?;
    t.press_nth("faraday-present.Own", 1)?;
    t.step("multisig")?;
    t.press("faraday-present.Forward")?;
    t.step("next")?;
    back(t)?;
    t.step("back")
}
