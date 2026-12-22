//! The read card's ways over, run whole by drawn presses and the fixture's camera: a code read by
//! a scanner opened for another kind lands where the card's button says (`docs/SCANNING.md` §5.3).

use faraday_vault_contents::Press as Contents;

use super::camera_holder::{decode_scanning, scan};
use super::contents;
use super::vault_file_offers::with_the_vault_in;
use crate::Press;

/// Invariant: A setup code read by Decode's Scan with a vault in Files offers Unlock on that vault, and once its passphrase opens it a new entry's form stands there with the code's names in it; nothing is scanned twice.
/// Regression: The card offered to make a vault to a person who has one, and its press closed the sheet and lost the code.
/// Owner: app
#[test]
fn a_setup_code_read_at_decode_goes_into_the_vault_it_unlocks() {
    let mut run = with_the_vault_in();
    run.fixtures.camera(&["Camera"]);
    decode_scanning(&mut run);
    run.fixtures.camera_code(
        b"otpauth://totp/Example:ann%40example.com?secret=JBSWY3DPEHPK3PXP&issuer=Example",
    );
    run.settle();
    run.rest();
    assert!(!run.fixtures.camera_running(), "the card stands");
    run.touch(&scan(faraday_scan::Press::Go(0)));
    run.rest();
    let unlock = faraday_vaults::ANCHORS[1];
    assert_eq!(run.page(), (unlock.scope, unlock.n), "Unlock is open");
    run.typed("test vault");
    run.touch_where(|p| {
        matches!(
            p,
            Press::Vaults(faraday_vaults::Press::Unlock(
                faraday_vault_unlock::Press::Unlock
            ))
        )
    });
    run.rest();
    assert!(
        !run.draws_where(contents(|c| matches!(c, Contents::LoadNotNow))),
        "the form is not under the Load sheet"
    );
    run.watch_text();
    assert!(
        run.texts().iter().any(|t| t.contains("ann@example.com")),
        "filled from the code: {:?}",
        run.texts()
    );
}
