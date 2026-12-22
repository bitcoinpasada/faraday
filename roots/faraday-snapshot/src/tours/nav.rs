//! How a tour gets from page to page as a person does, on whichever navigation the window has:
//! the rail or sidebar of a wide window lists Home, Check, Wallets, Files, Vaults, Tools and
//! Settings; the small panel's bar lists Home, Wallets, Files, Vaults and Tools, and Check is
//! Home's second place (06 §4.5).

use crate::runner::Tour;

const OPEN: &str = "faraday-device-product.Open";
const PLACE: &str = "faraday-home.Place";

/// A page a tour goes to.
#[derive(Clone, Copy)]
pub enum Go {
    Check,
    Wallets,
    Vaults,
    Tools,
}

/// Goes to `page` by the navigation the frame offers, from any page of the top level. Home on
/// the small panel has no bar: its places are the way out of it.
pub fn go(t: &mut Tour, page: Go) -> Result<(), String> {
    let bar = t.count(OPEN);
    // A page with no places at all, as where a keyboard up has taken the bar, is left by Back.
    if bar == 0 && t.count(PLACE) == 0 {
        back(t)?;
        t.refresh()?;
        return go(t, page);
    }
    if bar == 0 {
        // The small panel's Home: Wallets, Check, Files, Vaults and Tools, in that order.
        return match page {
            Go::Wallets => t.press_nth(PLACE, 0),
            Go::Check => t.press_nth(PLACE, 1),
            Go::Vaults => t.press_nth(PLACE, 3),
            Go::Tools => t.press_nth(PLACE, 4),
        };
    }
    let wide = bar >= 7;
    let index = match (page, wide) {
        (Go::Check, true) => 1,
        (Go::Wallets, true) => 2,
        (Go::Vaults, true) => 4,
        (Go::Tools, true) => 5,
        (Go::Wallets, false) => 1,
        (Go::Vaults, false) => 3,
        (Go::Tools, false) => 4,
        (Go::Check, false) => {
            // The small panel's Check is Home's second place.
            t.press_nth(OPEN, 0)?;
            t.refresh()?;
            return t.press_nth(PLACE, 1);
        }
    };
    t.press_nth(OPEN, index)
}

/// Goes back one page: the frame's Back, or the flow's.
pub fn back(t: &mut Tour) -> Result<(), String> {
    for kind in ["faraday-present.Back", "faraday-device-product.Back"] {
        if t.count(kind) > 0 {
            return t.press_nth(kind, 0);
        }
    }
    Err(String::from("no Back in the frame"))
}
