//! The lines of a paperkey typed back or read by the camera, against the public key.

use faraday_app_test::{TestView, test_compute};
use faraday_port::event::Key;

use crate::{Fault, Live};

/// The test key's restore begun from its public key, and its paperkey's text.
fn begun() -> (Live, String) {
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let Ok(live) = Live::new(&cert) else {
        panic!("a public key Faraday restores")
    };
    (live, paperkey)
}

/// `text` typed in the line, a key at a time.
fn typed(live: &mut Live, text: &str) {
    let view = TestView::device();
    for c in text.chars() {
        live.key(Key::Char(c), &view.ctx());
    }
}

/// Invariant: a character a paperkey line does not take (anything but hex digits, spaces and one colon) is refused and the line kept as it was; a line that does not check is held with why and takes no place among the lines checked.
/// Regression: a mistyped line was taken, and the key restored from it was another key.
/// Owner: app
#[test]
fn a_line_that_does_not_check_is_never_taken() {
    let (mut live, text) = begun();
    typed(&mut live, "  1: 0");
    typed(&mut live, "g");
    assert_eq!(live.error(), Some(&Fault::Chars));
    assert_eq!(live.line().text(), "  1: 0", "the line is kept");
    // With a changed digit the CRC does not match at the last digit, so the line runs on; Next
    // line says why.
    let (mut live, _) = begun();
    let first = text.lines().next().expect("a first line");
    typed(&mut live, &first.replacen("00 04", "00 05", 1));
    live.hand_in(false);
    assert_eq!(live.error(), Some(&Fault::Crc(1)));
    assert_eq!(live.checked(), 0);
}

/// Invariant: the paperkey typed back line by line, each ending by itself at its last digit, or read whole from a code, restores the key its public key names; a wipe leaves none of its lines.
/// Regression: a line had to be ended by hand, or the code's lines were taken and the key was not made.
/// Owner: app
#[test]
fn the_lines_typed_or_scanned_restore_the_key() {
    for scanned in [false, true] {
        let (mut live, text) = begun();
        if scanned {
            live.code(text.as_bytes());
        } else {
            for line in text.lines() {
                typed(&mut live, line);
            }
        }
        assert!(live.complete(), "scanned: {scanned}");
        let named = *live.fingerprint();
        let made = live.finish(|set| set.finish(test_compute()));
        assert_eq!(made.map(|r| r.made.facts.fingerprint), Some(named));
        live.wipe();
        assert_eq!(live.checked(), 0);
    }
}

/// Invariant: a code is asked for once: a second one for the same ask, or one nobody asked for, is not.
/// Regression: a scan answered twice wrote a stranger's lines over the person's own.
/// Owner: app
#[test]
fn a_code_is_asked_for_once() {
    let (mut live, _) = begun();
    assert!(!live.code_asked());
    live.ask_code();
    assert!(live.code_asked());
    assert!(!live.code_asked());
}
