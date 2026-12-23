//! A codex32 string typed back from its paper while a hide stands: the characters are a secret
//! like the string they copy, so the idle warning's hide, which a lock's seal uses too, masks them,
//! in Back up's codex32 item and on New key's Strings card.
//!
//! A test here can take over a second in a debug build: it walks the whole app press by press.

use faraday_codex_shares::Press as S;
use faraday_port::event::{Input, Key};

use super::backup_scan_waits::a_string_made_here_open;
use super::codex32_sheets::{tap, typed_in};
use super::create_codex32::{sheet, typing};
use super::{Kit, Run};

/// Whether a line drawn holds `typed`, in whatever groups it is written.
fn shows(run: &Run, typed: &str) -> bool {
    run.texts().iter().any(|t| {
        t.chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .contains(typed)
    })
}

/// The person away until the idle warning hides what is typed. Whether bullets stand in its place.
fn away_until_hidden(run: &mut Run, typed: &str) -> bool {
    for _ in 0..90 {
        run.fixtures.advance(60_000);
        run.settle();
        if !shows(run, typed) {
            // Masked where it stands, not gone with the page.
            return shows(run, "\u{2022}\u{2022}\u{2022}");
        }
    }
    false
}

/// Invariant: A codex32 string typed back in part in Back up is masked by the idle warning's hide, kept, and drawn again at the next character typed.
/// Regression: The hide put the string made here away and left the characters typed back readable, through the seal of a lock too (main b0d3dd319, 6305debeb).
/// Owner: app
#[test]
fn a_string_typed_back_in_back_up_is_masked_by_a_hide() {
    let kit = Kit::with_an_empty_stick();
    let mut run = a_string_made_here_open(&kit);
    typing(&mut run, "2cashaqpzry");
    assert!(shows(&run, "aqpzry"), "{:?}", run.texts());
    assert!(away_until_hidden(&mut run, "aqpzry"), "{:?}", run.texts());
    // The first key ends the warning, the next is typed.
    run.input(Input::Key(Key::Char('q')));
    run.rest();
    typing(&mut run, "9");
    assert!(shows(&run, "aqpzry"), "kept: {:?}", run.texts());
}

/// Invariant: A codex32 string typed back in part on New key's Strings card is masked by the idle warning's hide, with the string it copies.
/// Regression: The hide masked the string made and the sheets, and the line typed back under them stayed readable (main b0d3dd319, 6305debeb).
/// Owner: app
#[test]
fn a_string_typed_back_in_new_key_is_masked_by_a_hide() {
    let mut run = typed_in((1280, 800, 160));
    for _ in 0..3 {
        if run
            .texts()
            .iter()
            .any(|t| t == faraday_strings::EN.codex32_skip)
        {
            break;
        }
        tap(&mut run, &sheet(S::Next));
    }
    typing(&mut run, "2nameaqpzry");
    assert!(shows(&run, "aqpzry"), "{:?}", run.texts());
    assert!(away_until_hidden(&mut run, "aqpzry"), "{:?}", run.texts());
}
