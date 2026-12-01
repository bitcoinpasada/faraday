//! The plan the open vaults keep for the wallet (`docs/WALLETS.md` §5), read when Back up begins:
//! the last saved plan, and whether a vault keeps one for the other key order that this wallet
//! does not read, which no plan is written over (`main`'s `plan_refuses`, `plan_store.rs`). What
//! a vault holds came from a stick: a record that does not read is not a plan.

use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::View;
use faraday_plan::kept::{Described, answers_in_order, reads_for};
use faraday_plan::{Answers, Shape};
use faraday_vault::records::{field, kind};

/// What the open vaults keep of the wallet's plan.
#[derive(Default)]
pub(crate) struct Kept {
    /// The last saved plan that reads for the wallet, in the wallet's seed numbers.
    pub answers: Option<Answers>,
    /// A vault keeps a plan record of the wallet for the other key order that the wallet does
    /// not read: nothing is written over it, and a Make would be lost with the plan.
    pub other_order: bool,
}

/// Costs a parse of each plan record of each open vault. The plan the open vaults keep for
/// `wallet`, which is of `shape`.
pub(crate) fn kept(c: &Compute, view: &View<'_>, wallet: &WalletPolicy, shape: &Shape) -> Kept {
    let store = view.vaults.open();
    let mut out = Kept::default();
    for id in store.ids() {
        for (_, r) in store.records(id).of(kind::PLAN) {
            let Some(d) = r
                .public_text(field::PLAN_WALLET)
                .and_then(|t| Described::read(c, t))
            else {
                continue;
            };
            if !d.is_of(wallet) {
                continue;
            }
            let text = r.public_text(field::PLAN_ANSWERS);
            if !reads_for(&d, text, wallet) {
                out.other_order |= !d.same_keys(wallet);
                continue;
            }
            if out.answers.is_none() {
                out.answers = text
                    .and_then(|t| answers_in_order(&d, t, wallet))
                    .and_then(|t| Answers::from_text(shape, &t));
            }
        }
    }
    out
}
