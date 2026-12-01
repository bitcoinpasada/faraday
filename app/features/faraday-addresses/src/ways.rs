//! The ways over from a find (`main`'s `address_check` `way`, `make`): the wallet the address was
//! found in is opened; a key's standard account that no wallet is made from is made into one, and
//! then the wallet is opened instead. Signing a message on the found address is not here: the
//! wallets area has no way to open the signing area's page.

use faraday_bip::policy::WalletPolicy;
use faraday_kernel::WalletId;
use faraday_kernel::session::WalletView;

use crate::accounts::same_account;
use crate::look::Look;

/// A way over, as the page draws it.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum Way {
    /// Open the wallet the address is in.
    Open,
    /// Make a wallet of the key's account the address is in.
    Make,
}

/// What a way does now.
pub(crate) enum To {
    Open(WalletId),
    Make(Box<WalletPolicy>),
}

/// The way over from `look`'s find with the wallets loaded now: the wallet it was found in, or the
/// loaded wallet of the account it was found in, or the wallet to make of that account.
pub(crate) fn to(look: &Look, wallets: &[WalletView]) -> Option<To> {
    // A row of a file's list offers no way over, as in `main`.
    if look.listed {
        return None;
    }
    let found = look.found()?;
    if !found.account {
        let id = look.wallet_at(found.place)?;
        return wallets.iter().any(|w| w.id == id).then_some(To::Open(id));
    }
    let policy = look.policy_at(found.place)?;
    match wallets.iter().find(|w| same_account(&w.policy, policy)) {
        Some(w) => Some(To::Open(w.id)),
        None => Some(To::Make(Box::new(policy.clone()))),
    }
}

impl To {
    pub(crate) fn way(&self) -> Way {
        match self {
            To::Open(_) => Way::Open,
            To::Make(_) => Way::Make,
        }
    }
}
