//! Another signer's copy of the spend under way, in Files: its signatures go to that spend.

use faraday_files_area::{FilesPress, Offer};

use super::decode_ways::with_inbox_bytes;
use super::files_menu_offers::{offer, to_files};
use super::home_sign_lead::sign_from_home;
use super::{ORDINARY, Run, files_press, home, key_typed_on};
use crate::Press;

/// Invariant: With a spend open on a transaction, Files offers Add to signatures on another signer's copy of it alone; pressed, that same spend is shown, still on its own file, and has the copy's signature.
/// Regression: Files offered to open the other signer's copy as a spend of its own, or only to check it, so its signature could not be added from there.
/// Owner: app
#[test]
fn a_copy_in_files_gives_its_signature_to_the_open_spend() {
    let psbt = faraday_testkit::registrable_with(ORDINARY).expect("a PSBT");
    let signed = faraday_testkit::registrable_signed(ORDINARY).expect("the other signer's copy");
    let files = [("pay.psbt", psbt), ("copy.psbt", signed)];
    let mut run = key_typed_on(with_inbox_bytes((1280, 800, 96), &files), ORDINARY);
    run.watch_text();
    let adds = files_press(|f| matches!(f, FilesPress::Offer(Offer::AddSignatures(_))));
    let offered = |run: &Run| -> Vec<Press> {
        let hits = run.runtime.hits().iter();
        hits.filter(|h| adds(&h.press))
            .map(|h| h.press.clone())
            .collect()
    };
    // Home's session pane says which file the open spend is of and how many signatures it has.
    let under = |run: &mut Run, signatures: &str| {
        home(run);
        run.rest();
        // How many it needs is not known here: its wallet is not loaded.
        let count = format!("{signatures} of ");
        let lines = run.texts();
        lines
            .windows(2)
            .any(|l| l[0] == "pay.psbt" && l[1].starts_with(&count))
    };
    to_files(&mut run);
    assert!(offered(&run).is_empty(), "no spend is open");
    sign_from_home(&mut run);
    let spend = run.page();
    assert!(under(&mut run, "0"), "nobody signed yet: {:?}", run.texts());
    to_files(&mut run);
    let copy = offered(&run);
    assert_eq!(
        copy.len(),
        1,
        "the other copy's row: {:?}",
        run.page_lines()
    );
    offer(&mut run, |o| matches!(o, Offer::AddSignatures(_)));
    assert_eq!(run.page(), spend, "the same spend is shown");
    assert!(
        under(&mut run, "1"),
        "the copy's signature: {:?}",
        run.texts()
    );
    to_files(&mut run);
    assert!(offered(&run) == copy, "the spend is still of its own file");
}
