//! faraday-files' integration tests, one binary (`docs/spec/07-tests.md` §2.6).

mod crafted_save_cost;
mod foreign;
mod head;
mod hostile;
mod names;
mod oversized;
mod picture;
mod reads;
mod replace;
mod torn_vault_write;
mod vault_by_contents;

/// A token for the work these tests ask, counting nothing.
#[expect(
    clippy::disallowed_methods,
    reason = "a mint: faraday-files' tests, which cannot reach faraday-core's testkit"
)]
fn compute() -> faraday_crypto::work::Compute {
    faraday_crypto::work::Compute::new(faraday_crypto::work::Hooks {
        count: |_| {},
        stop: || false,
        progress: |_, _| {},
    })
}
