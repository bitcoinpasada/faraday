//! A sheet file that names one field twice is refused before anything is drawn, as
//! `faraday_paper::pdf::sheet` reads it: a rule restored by a fix on `main`
//! (`docs/migration/inventory/features/wallets.md`).

use faraday_crypto::work::Compute;
use faraday_paper::blank::{BlankCopy, sheet_blank};
use faraday_paper::pdf;

#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-paper's tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> Compute {
    Compute::unchecked()
}

/// Invariant: A sheet file that names a single-valued field twice is refused rather than drawn from either value.
/// Regression: A sheet naming one field twice is drawn from whichever value is read first, so the paper may not say what the file says (main 62851fc36)
/// Owner: domain
#[test]
fn a_sheet_naming_one_field_twice_is_refused() {
    let c = compute();
    let once = sheet_blank(24, BlankCopy::Words, None, "mainnet", 2);
    assert!(pdf::sheet(&c, &once).is_ok());
    let twice = format!("{once}network: testnet\n");
    assert!(pdf::sheet(&c, &twice).is_err());
}
