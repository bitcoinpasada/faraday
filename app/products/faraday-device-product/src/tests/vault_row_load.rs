//! A vault list row's own Load, run whole (`main`'s `load_end` and `V::LoadRow`).
//!
//! A test here can take over a second in a debug build: it starts the whole app, some for each
//! window or case, and walks it press by press; one that opens a vault works out its key too.

use faraday_strings::EN;

use super::coins_moved::on_testnet;
use super::secure_boot_keys::to_vaults;
use super::vault_rekey::{contents_page, unlock};
use super::{Contents, contents, open_the_vault, with_the_vault};

/// Invariant: A key's row in the open vault's list ends with Load where the session does not hold the key; its press loads that key alone, and the row then reads Loaded, the list still shown and no item opened.
/// Regression: The list rows had no Load of their own, so a key loaded only from its own page.
/// Owner: app
#[test]
fn a_key_rows_own_load_loads_it_and_the_row_reads_loaded() {
    // On Testnet, where the test key, a public sample, is kept with no notice over the list.
    let mut run = on_testnet(with_the_vault((1400, 1600, 96)), None);
    to_vaults(&mut run);
    open_the_vault(&mut run);
    run.typed(faraday_testkit::VAULT_PASSPHRASE);
    run.touch_where(unlock());
    run.rest();
    let not_now = contents(|c| matches!(c, Contents::LoadNotNow));
    if run.draws_where(&not_now) {
        run.touch_where(not_now);
        run.rest();
    }
    run.watch_text();
    let load = contents(|c| matches!(c, Contents::LoadRow(..)));
    assert!(
        !run.page_lines().iter().any(|l| l.contains(EN.vault_loaded)),
        "{:?}",
        run.page_lines()
    );
    run.touch_where(load);
    run.rest();
    assert_eq!(run.page(), contents_page(), "the list stays");
    assert!(!run.draws_where(contents(|c| matches!(c, Contents::ItemBack))));
    assert!(
        run.page_lines().iter().any(|l| l.contains(EN.vault_loaded)),
        "{:?}",
        run.page_lines()
    );
}
