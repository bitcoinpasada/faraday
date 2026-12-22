//! The `addkey` tour: Add a key from the Wallets start page, its ways in,
//! and words typed on its grid.

use faraday_fixture_adapters::Scripted;
use faraday_port::Text;
use faraday_port::values::Point;

use super::nav::{Go, go};
use crate::runner::Tour;

const ADD: &str = "faraday-wallets.AddKey";
const GRID: &str = "faraday-add-key.Field";
const KEYS: &str = "faraday-add-key.Words";

pub fn run(t: &mut Tour) -> Result<(), String> {
    t.step("home")?;
    go(t, Go::Wallets)?;
    t.step("wallets")?;
    // The ways in are taller than the small panel: the page is turned to this one.
    turn_to(t, &[ADD])?;
    t.press(ADD)?;
    t.step("ways")?;
    turn_to(t, &[GRID, KEYS])?;
    // On the small panel the grid takes the keys as it comes in sight, the keyboard up.
    if t.count(KEYS) == 0 {
        t.press(GRID)?;
    }
    // A word others start with, then one half typed after two whole ones.
    typed(t, "ac", "t")?;
    t.step("candidates")?;
    typed(t, " zoo add a", "c")?;
    t.step("fourth-word")
}

/// Types `first`, lets the page glide to the word and its pills, then types `last`.
fn typed(t: &mut Tour, first: &str, last: &str) -> Result<(), String> {
    t.input(&[Scripted::Text(Text::of(first))]);
    t.refresh()?;
    // The keyboard rises, then the page glides: each takes its time.
    for _ in 0..3 {
        t.advance(600);
        t.refresh()?;
    }
    t.input(&[Scripted::Text(Text::of(last))]);
    Ok(())
}

/// Turns the page down until a control with one of the presses `kinds` is drawn.
fn turn_to(t: &mut Tour, kinds: &[&str]) -> Result<(), String> {
    let at = Point {
        x: i32::from(t.size.0) / 2,
        y: i32::from(t.size.1) / 2,
    };
    for _ in 0..40 {
        if kinds.iter().any(|kind| t.count(kind) > 0) {
            break;
        }
        // The page glides there: the clock runs to the glide's end.
        t.input(&[Scripted::Wheel(at, 40)]);
        t.refresh()?;
        t.advance(400);
        t.refresh()?;
    }
    Ok(())
}
