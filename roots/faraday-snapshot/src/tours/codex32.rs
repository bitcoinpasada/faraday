//! The `codex32` and `codex32dice` tours: Make codex32 shares from Tools' New key, BIP 93's
//! second vector (`ms12name`, 2 of 3). `codex32dice`: the dice sheet a character is rolled on (a
//! column beside the work on a wide window, a tile on the small panel). `codex32`: shares A and
//! C typed, the strip's translation worksheet to share D while C is entered, the small panel's
//! tiles, and the review's tabs, each worksheet drawn (`docs/CODEX32.md` §6.4, §6.5, §7). The
//! flow keeps no Back in view once its work has begun, so the two ways are two walks. Where a
//! window draws a control below its foot the walk stops there.

use faraday_fixture_adapters::Scripted;
use faraday_port::Text;

use super::nav::{Go, go};
use crate::runner::Tour;

const CATALOG: &str = "faraday-tools-area.Catalog";
const NEXT: &str = "faraday-codex-shares.Next";
const OWN: &str = "faraday-present.Own";
const WAY: &str = "faraday-codex-shares.Way";
const VIEW: &str = "faraday-codex-shares.View";
const PANEL: &str = "faraday-codex-shares.Panel";
const TAB: &str = "faraday-codex-shares.Tab";

/// BIP 93's second vector: shares A and C of the set `name`.
const A: &str = "ms12namea320zyxwvutsrqpnmlkjhgfedcaxrpp870hkkqrm";
const C: &str = "ms12namecacdefghjklmnpqrstuvwxyz023ftr2gdzmpy6pn";

fn typed(t: &mut Tour, s: &str) {
    t.input(&[Scripted::Text(Text::of(s))]);
}

/// Presses the `n`th control of `kind`, where the frame draws one: whether it did. A step or a
/// refresh reads what the press changed; a frame is read only once something changed.
fn press(t: &mut Tour, kind: &str, n: usize) -> Result<bool, String> {
    if t.count(kind) <= n {
        return Ok(false);
    }
    t.press_nth(kind, n)?;
    Ok(true)
}

/// Presses the `n`th control of `kind` and reads the frame, where the frame draws one: whether
/// it did.
fn tap(t: &mut Tour, kind: &str, n: usize) -> Result<bool, String> {
    if !press(t, kind, n)? {
        return Ok(false);
    }
    t.refresh()?;
    Ok(true)
}

/// Opens Make codex32 shares from Tools: New key's tile, then its codex32 card, whose cards open
/// on the scheme, the step taken there (Tools' own Make codex32 shares tile is not wired on next).
fn open(t: &mut Tour) -> Result<(), String> {
    go(t, Go::Tools)?;
    t.step("tools")?;
    let tile = faraday_tools_area::TILES
        .iter()
        .filter(|tool| tool.wired())
        .position(|tool| *tool == faraday_kernel::Tool::NewKey)
        .ok_or_else(|| String::from("no New key tile in Tools"))?;
    if t.count(CATALOG) <= tile {
        return Err(String::from("Tools draws no New key tile"));
    }
    t.press_nth(CATALOG, tile)?;
    t.step("new-key")?;
    // New key's ways: BIP-39 words, then codex32.
    if !press(t, OWN, 1)? {
        return Err(String::from("New key draws no codex32 card"));
    }
    t.step("scheme")?;
    if t.count(NEXT) == 0 {
        return Err(String::from("New key offers no Make codex32"));
    }
    Ok(())
}

/// Opens the flow and names the set: the Entropy card's ways stand next.
fn named(t: &mut Tour) -> Result<bool, String> {
    t.step("home")?;
    open(t)?;
    if !tap(t, NEXT, 0)? {
        return Ok(false);
    }
    typed(t, "name");
    t.step("identifier")?;
    tap(t, NEXT, 0)
}

/// The `codex32dice` tour: a character rolled part way from the keyboard (the pad stands under
/// the worksheet, below a window's foot), the dice sheet beside the work or on its tile.
pub fn dice(t: &mut Tour) -> Result<(), String> {
    if !named(t)? || !tap(t, WAY, 0)? || !tap(t, NEXT, 0)? {
        return Ok(());
    }
    typed(t, "12121");
    t.step("dice")?;
    if press(t, PANEL, 1)? {
        t.step("dice-checksum-tile")?;
    }
    Ok(())
}

/// The `codex32` tour: shares A and C typed, the translation worksheet to share D, the small
/// panel's tiles, then the review's tabs.
pub fn run(t: &mut Tour) -> Result<(), String> {
    if !named(t)? || !tap(t, WAY, 1)? || !tap(t, NEXT, 0)? {
        return Ok(());
    }
    typed(t, &A[9..35]);
    typed(t, &C[9..20]);
    t.step("entry")?;
    if press(t, VIEW, 1)? {
        t.step("translation")?;
        tap(t, VIEW, 0)?;
    }
    // The small panel's tiles, Checksum then String, the string shown first.
    if t.count(PANEL) > 1 {
        press(t, PANEL, 0)?;
        t.step("checksum-tile")?;
        tap(t, PANEL, 1)?;
    }
    typed(t, &C[20..35]);
    t.refresh()?;
    if !press(t, NEXT, 0)? {
        return Ok(());
    }
    t.step("review")?;
    // The first tab is open; each other one in turn.
    for i in 1..t.count(TAB) {
        press(t, TAB, i)?;
        t.step(&format!("tab-{i}"))?;
    }
    Ok(())
}
