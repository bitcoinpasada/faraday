//! What the session pane's row of a backup flow left on its own is named by (`docs/FLOWS.md`, "Flows in
//! progress").

use faraday_strings::EN;
use faraday_text::Text;

use super::plan_after_lock::past_the_lock;
use super::stick_fixture::{BYTES, at_write};
use crate::BackupFlow;

fn named(f: &BackupFlow, wallet: bool) -> Option<String> {
    f.row_name(wallet, &EN).map(|t| t.as_str().to_owned())
}

/// Invariant: The row of a wallet's backup past its lock names the wallet, or says it is a Bitcoin wallet's where the wallet has no name; the row of a key's backup says which kind of key; each is found with the other shown.
/// Regression: The row read Make a new wallet, or Back up a wallet for a GPG key, so nothing said whose backup was left (main d10ebf773).
/// Owner: app
#[test]
fn a_backup_left_is_named_by_whose_it_is() {
    let mut savings = past_the_lock(|_| {});
    assert_eq!(named(&savings, true).as_deref(), Some("Backup of Savings"));
    assert_eq!(named(&savings, false), None);
    let unnamed = past_the_lock(|h| h.name = Text::new());
    assert_eq!(
        named(&unnamed, true).as_deref(),
        Some(EN.backup_flow_kind_wallet)
    );
    savings.swap_in(at_write(1, BYTES, &[None]));
    assert_eq!(named(&savings, true).as_deref(), Some("Backup of Savings"));
    assert_eq!(
        named(&savings, false).as_deref(),
        Some(EN.backup_flow_kind_gpg)
    );
}
