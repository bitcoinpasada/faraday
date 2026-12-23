//! What a backup flow's page says it backs up, before the step count (`docs/BACKUP-FLOW.md` §5).

use faraday_app_test::with_show;
use faraday_present::ShowFlow;
use faraday_strings::EN;
use faraday_text::Text;

use super::plan_after_lock::past_the_lock;
use crate::BackupFlow;
use crate::kind::Kind;

fn heading(f: &BackupFlow) -> String {
    let title = with_show(|show| f.page_title(show));
    title.expect("a title").as_str().to_owned()
}

/// Invariant: A wallet's backup flow is headed by the wallet's name, by its kind alone where the wallet has none, and a key's flow by the kind of key.
/// Regression: Every wallet's page read Bitcoin wallet, so two wallets' backups could not be told apart by it (main d10ebf773).
/// Owner: app
#[test]
fn a_wallets_flow_is_headed_by_its_name() {
    let savings = past_the_lock(|_| {});
    assert_eq!(heading(&savings), "Backup of Savings");
    let unnamed = past_the_lock(|h| h.name = Text::new());
    assert_eq!(heading(&unnamed), EN.backup_flow_kind_wallet);
    let boot = BackupFlow::new(Kind::SecureBoot);
    assert_eq!(heading(&boot), EN.backup_flow_kind_sb);
}
