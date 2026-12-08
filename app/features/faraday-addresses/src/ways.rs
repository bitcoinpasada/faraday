//! The ways over from a find (`main`'s `address_check` `way`, `make`): the wallet the address was
//! found in is opened; a key's standard account that no wallet is made from is made into one, and
//! then the wallet is opened instead; and an address of a single key that is loaded and waits for
//! no backup is signed at (`main`'s `MessageAt`): a wallet's receive address by the wallet, any
//! other at the key's full path.

use faraday_bip::bitcoin::bip32::ChildNumber;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::session::{MessageAt, WaitingItem, WalletView};
use faraday_kernel::{View, WalletId};

use crate::accounts::same_account;
use crate::look::Look;

/// A way over, as the page draws it.
#[derive(faraday_kernel::Public, Copy, PartialEq, Eq)]
pub enum Way {
    /// Open the wallet the address is in.
    Open,
    /// Make a wallet of the key's account the address is in.
    Make,
    /// Sign a message with the address.
    Sign,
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

/// Whether the policy is a plain single key (`main`'s `Kind::Single`): one key and one of the four
/// single-key templates. A multi-key wallet's address signs no message.
fn single(policy: &WalletPolicy) -> bool {
    policy.silent().is_none()
        && policy.keys().len() == 1
        && matches!(
            &*policy.template_text(),
            "pkh(@0/**)" | "sh(wpkh(@0/**))" | "wpkh(@0/**)" | "tr(@0/**)"
        )
}

/// Where a message is signed with `look`'s find (`main`'s `address_check` sign way): an address
/// of a single key that is loaded here and waits for no backup. A loaded wallet's receive address
/// is the wallet's at its index; its change address, and an address of a key's standard account,
/// the key's at its full path. None for a row of a file's list, a multi-key wallet, a key not
/// loaded or one held for its backup (`main` did not offer it).
pub(crate) fn sign(look: &Look, view: &View<'_>) -> Option<MessageAt> {
    if look.listed {
        return None;
    }
    let found = look.found()?;
    let policy = look.policy_at(found.place)?;
    if !single(policy) {
        return None;
    }
    let key = policy.keys().first()?;
    let fingerprint = key.fingerprint()?;
    let session = view.session;
    session.keys().position(fingerprint)?;
    let waits = session.waiting().iter().any(|w| {
        matches!(w, WaitingItem::Held(id)
            if session.key(*id).is_some_and(|k| k.fingerprint == fingerprint))
    });
    if waits {
        return None;
    }
    if !found.account && !found.change {
        let wallet = look.wallet_at(found.place)?;
        if session.wallet(wallet).is_some() {
            return Some(MessageAt::Wallet {
                wallet,
                index: found.index,
            });
        }
    }
    let path = key
        .path()?
        .child(ChildNumber::from_normal_idx(u32::from(found.change)).ok()?)
        .child(ChildNumber::from_normal_idx(found.index).ok()?);
    Some(MessageAt::Key {
        fingerprint,
        path,
        script: policy.script_type(),
        address: look.address.duplicate(),
    })
}
