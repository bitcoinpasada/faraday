//! Another signer's copy of the spend under way, in Files: its signatures go to that spend.

use faraday_files_area::{FilesPress, Offer};

use super::decode_ways::with_inbox_bytes;
use super::files_menu_offers::{offer, to_files};
use super::home_sign_lead::sign_from_home;
use super::{ORDINARY, files_press, key_typed_on};

/// Invariant: With a spend open on one of two copies of its transaction, Files offers Add to signatures on the other alone, and it goes back to that same spend.
/// Regression: Files offered to open the other signer's copy as a spend of its own, or only to check it, so its signature could not be added from there.
/// Owner: app
#[test]
fn a_copy_in_files_goes_to_the_open_spend() {
    let psbt = faraday_testkit::registrable_with(ORDINARY).expect("a PSBT");
    let files = [("pay.psbt", psbt.clone()), ("copy.psbt", psbt)];
    let mut run = key_typed_on(with_inbox_bytes((1280, 1600, 160), &files), ORDINARY);
    let adds = files_press(|f| matches!(f, FilesPress::Offer(Offer::AddSignatures(_))));
    to_files(&mut run);
    assert!(!run.draws_where(&adds), "no spend is open");
    sign_from_home(&mut run);
    let spend = run.page();
    to_files(&mut run);
    let rows = run.runtime.hits().iter().filter(|h| adds(&h.press)).count();
    assert_eq!(rows, 1, "the other copy's row: {:?}", run.page_lines());
    offer(&mut run, |o| matches!(o, Offer::AddSignatures(_)));
    assert_eq!(run.page(), spend, "the same spend is shown");
}
