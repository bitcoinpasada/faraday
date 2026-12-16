//! The `addkey` tour: Add a key from the Wallets start page, its ways in.

use faraday_fixture_adapters::Scripted;
use faraday_port::values::Point;

use super::nav::{Go, go};
use crate::runner::Tour;

const ADD: &str = "faraday-wallets.AddKey";

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    go(t, Go::Wallets)?;
    t.step("wallets")?;
    // The ways in are taller than the small panel: the page is turned to this one.
    let at = Point {
        x: i32::from(t.size.0) / 2,
        y: i32::from(t.size.1) / 2,
    };
    for _ in 0..40 {
        if t.count(ADD) > 0 {
            break;
        }
        // The page glides there: the clock runs to the glide's end.
        t.input(&[Scripted::Wheel(at, 40)]);
        t.refresh()?;
        t.advance(400);
        t.refresh()?;
    }
    t.press(ADD)?;
    t.step("ways")
}
