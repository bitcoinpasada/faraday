//! The files the wallets area's backup flow holds, read through the derived structs.

use faraday_app_test::TestView;
use faraday_kernel::shared::HeldFiles;
use faraday_kernel::{AtLock, Carried, Feature};
use faraday_port::bytes::Bytes;
use faraday_port::storage::Carry;
use faraday_text::Text;

use crate::Wallets;

/// A made key at the Write step, as the backup flow keeps it across a lock: its vault file
/// `vault.fvault` is sealed and one stick holds `a.asc`.
const MADE: &str = "version\t3\nflow\tgpg\t5\t1\t0\tab12\tAlice\t1\nplan\t0\t\t0\t0\tp\nplace\t0\t0\nplace\t1\t0\nvault\t0\t0\tvault.fvault\t0909090909090909090909090909090909090909090909090909090909090909\t0\t\t\t1\t\nslot\t0\tp0\nsfile\t0\ta.asc\nslot\t1\tp1\nseal\t0\tvault.fvault\t12\t0303030303030303030303030303030303030303030303030303030303030303\n";

/// Invariant: The files a made backup keeps for its writes are named through the area's derived state, so the visit is told they are held.
/// Regression: The derive stopped forwarding `held_files` to its marked fields, and every file a backup keeps was offered to the visit again with all other tests green.
/// Owner: app
#[test]
fn the_area_names_the_files_its_made_backup_holds() {
    let carry = Carry {
        inbox: Vec::new(),
        outbox: Vec::new(),
        kept: vec![(
            Text::of("backup_flow.kept"),
            Bytes::new(MADE.as_bytes().to_vec()),
        )],
    };
    let view = TestView::device();
    let cx = view.ctx();
    let state = Wallets::start(&mut Carried::from_carry(carry, false).0, &cx).0;
    let mut held = HeldFiles::none();
    AtLock::held_files(&state, &mut held);
    assert!(held.holds("vault.fvault") && held.holds("a.asc"));
    assert!(!held.holds("other.fvault"));
}
