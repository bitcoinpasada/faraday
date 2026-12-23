//! A restore's Scan the paperkey on the device, by drawn presses and the fixture's camera: the
//! scanner opens with the camera on over the Make card, and a paperkey's code held before it fills
//! every line, so Restore the key keeps the key as the lines typed back do.
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

use faraday_backup_flow::Press as B;
use faraday_strings::EN;

use super::backup_flow_make::press;
use super::backup_flow_way_in::{backup_flow_page, drawn};
use super::gpg_restore::{NOT_RESTORED, at_the_gpg_keys_with, restored, typing_back};
use super::{Contents, contents, gpg};

/// A GPG file that is no public key: a signature GnuPG made.
const SIGNATURE: &str = include_str!("../../../../../tools/vectors/release-sums/SHA256SUMS.asc");

/// paperkey's raw form of its lines `paperkey`: their bytes without each line's CRC, then the
/// whole's, which the last line holds alone.
fn raw(paperkey: &str) -> Vec<u8> {
    let lines: Vec<&str> = paperkey
        .lines()
        .filter_map(|l| l.split_once(':').map(|(_, hex)| hex.trim()))
        .collect();
    let (whole, data) = lines.split_last().expect("lines");
    let mut hex: String = data
        .iter()
        .filter_map(|l| l.rsplit_once(' ').map(|(bytes, _)| bytes))
        .collect();
    hex.push_str(whole);
    hex.retain(|c| !c.is_whitespace());
    faraday_crypto::hex::decode_vec(&hex).expect("hex")
}

/// Invariant: Scan the paperkey on a restore's Make card opens the scanner with the camera's stream running; the paperkey's code, the lines it prints or its raw form, held before the camera ends the scan and fills every line, and Restore the key keeps the key in the plan's vault.
/// Regression: Scan the paperkey asked for a scan nobody opened, so no camera came on, or the code read went nowhere and the lines stayed to be typed.
/// Owner: app
#[test]
fn scan_the_paperkey_opens_the_camera_and_its_code_restores_the_key() {
    let (cert, paperkey) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    for code in [paperkey.as_bytes().to_vec(), raw(&paperkey)] {
        let mut run = typing_back(&cert, 1);
        run.fixtures.camera(&["Camera"]);
        run.rest();
        press(&mut run, B::ScanPaperkey);
        assert!(run.fixtures.camera_running(), "the camera's stream runs");
        run.fixtures.camera_sees_qr(&code);
        run.rest();
        assert!(!run.fixtures.camera_running(), "the read ended the scan");
        let lines = run.page_lines();
        assert!(
            !lines.iter().any(|l| l == EN.gpg_restore_next),
            "every line came from the code: {lines:?}"
        );
        restored::<1>(&mut run);
    }
}

/// Invariant: Scan the public key on Restore a GPG key opens the scanner; a public key held before the camera is filed in Files and the flow that restores its key opens, and one Faraday does not restore brings the sheet back, listed by its file with why; a code that is no public key is named with the camera still on.
/// Regression: A public key came in for a restore only by a stick's visit, and one that is not restored here was left out of the sheet with nothing said.
/// Owner: app
#[test]
fn a_public_key_scanned_on_the_sheet_opens_its_restore() {
    let (cert, _) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let text = String::from_utf8(cert.clone()).expect("armour");
    for (code, restored_here) in [(text.as_bytes(), true), (NOT_RESTORED.as_bytes(), false)] {
        let mut run = at_the_gpg_keys_with("note.txt", b"a note".to_vec());
        run.watch_text();
        run.fixtures.camera(&["Camera"]);
        run.rest();
        run.touch_where(contents(|c| matches!(c, Contents::RestoreGpg)));
        run.rest();
        run.touch(&gpg(faraday_gpg::Press::ScanPublic));
        assert!(run.fixtures.camera_running(), "the camera's stream runs");
        // A code that is no public key is named, offers nothing to keep and leaves the camera on.
        for other in ["a note", SIGNATURE] {
            run.fixtures.camera_sees_qr(other.as_bytes());
            run.rest();
            assert!(run.fixtures.camera_running(), "{other}: {:?}", run.texts());
            assert!(!drawn(&run, EN.read_keep), "{:?}", run.texts());
        }
        assert!(drawn(&run, EN.gpg_restore_not_public), "{:?}", run.texts());
        run.fixtures.camera_sees_qr(code);
        run.rest();
        assert!(!run.fixtures.camera_running(), "the read ended the scan");
        assert_eq!(run.page() == backup_flow_page(), restored_here);
        let said = if restored_here {
            EN.gpg_restore_line_one
        } else {
            EN.gpg_restore_shape
        };
        let lines = if restored_here {
            run.page_lines()
        } else {
            run.texts()
        };
        // A long reason wraps.
        assert!(lines.join(" ").contains(said), "{said}: {lines:?}");
        assert_eq!(run.sheets(), usize::from(!restored_here));
    }
}

/// Invariant: Scan the paperkey pressed with a stick in leaves the camera off; with the stick out again the same press turns it on.
/// Regression: The restore's scan turned the camera on while a stick was in (main 3c1f1d940).
/// Owner: app
#[test]
fn scan_the_paperkey_keeps_the_camera_off_with_a_stick_in() {
    let (cert, _) = faraday_testkit::gpg_to_restore().expect("the key to restore");
    let kit = super::Kit::with_an_empty_stick();
    let mut run = super::gpg_restore::typing_back_on(&kit.0, &cert, 1);
    run.fixtures.camera(&["Camera"]);
    run.rest();
    super::backup_kef_paper::plug(&mut run, true);
    press(&mut run, B::ScanPaperkey);
    assert!(!run.fixtures.camera_running(), "{:?}", run.texts());
    super::backup_kef_paper::plug(&mut run, false);
    press(&mut run, B::ScanPaperkey);
    assert!(run.fixtures.camera_running(), "{:?}", run.texts());
}
