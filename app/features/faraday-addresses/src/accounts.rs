//! The standard accounts of a loaded key that has no wallet made from it (`main`'s
//! `address_find/accounts.rs`), searched beside the loaded wallets: account 0 of BIP-84, BIP-86,
//! BIP-49 and BIP-44 on the network in use.

use faraday_bip::keys::ScriptType;
use faraday_bip::policy::{Template, WalletPolicy};
use faraday_crypto::work::Compute;
use faraday_kernel::Ctx;
use faraday_kernel::session::WalletView;
use faraday_keys::{Keys, Spec};
use faraday_text::{Text, text};

/// One standard account of a loaded key, as a search target.
pub(crate) struct Account {
    /// The key's name.
    pub(crate) label: Text,
    /// The single-key wallet the account is.
    pub(crate) policy: WalletPolicy,
}

/// Where an address is looked for: the loaded wallets, then the standard accounts of the loaded
/// keys that no wallet is made from. An answer is given beside these and no others.
pub(crate) struct Places<'a> {
    pub(crate) wallets: &'a [WalletView],
    pub(crate) keys: &'a Keys,
    pub(crate) accounts: Vec<Account>,
}

impl<'a> Places<'a> {
    /// Costs what [`unmade`] costs. The places of the session as it is now; none with no wallet
    /// and no key loaded.
    pub(crate) fn of(cx: &Ctx<'a>) -> Option<Places<'a>> {
        let wallets = cx.view.session.wallets();
        let keys = cx.view.session.keys();
        let accounts = unmade(cx.compute, keys, wallets);
        (wallets.len() + accounts.len() > 0).then_some(Places {
            wallets,
            keys,
            accounts,
        })
    }
}

/// The single-key kinds searched: native SegWit first, as most wallets are.
const KINDS: [ScriptType; 4] = [
    ScriptType::NativeSegwit,
    ScriptType::Taproot,
    ScriptType::NestedSegwit,
    ScriptType::Legacy,
];

/// The descriptor of one single key of this script.
pub(crate) fn descriptor(script: ScriptType, key: &str) -> Text {
    let k = text!("{key}/<0;1>/*");
    match script {
        ScriptType::NativeSegwit => text!("wpkh({})", k.as_str()),
        ScriptType::Taproot => text!("tr({})", k.as_str()),
        ScriptType::NestedSegwit => text!("sh(wpkh({}))", k.as_str()),
        ScriptType::Legacy => text!("pkh({})", k.as_str()),
    }
}

/// Whether two single-key wallets are of one account: the same master fingerprint, the same
/// account path, the same extended key and the same script. A wallet whose key has no origin, and
/// a wallet of more than one key, is of no account.
pub(crate) fn same_account(a: &WalletPolicy, b: &WalletPolicy) -> bool {
    let shape = |p: &WalletPolicy| {
        let [key] = p.keys() else {
            return None;
        };
        if !matches!(p.template(), Template::Single { .. }) {
            return None;
        }
        Some((
            key.fingerprint()?,
            key.path()?.clone(),
            *key.xpub(),
            p.script_type(),
        ))
    };
    match (shape(a), shape(b)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// Costs a key derivation the first time for each account of each loaded key (kept on the key
/// after), and a descriptor parse for each. The standard accounts of the session's keys that no
/// loaded wallet is the same as.
pub(crate) fn unmade(c: &Compute, keys: &Keys, wallets: &[WalletView]) -> Vec<Account> {
    let mut out = Vec::new();
    for (i, info) in keys.all().enumerate() {
        for script in KINDS {
            let Some(Ok(key)) = keys.key_text(c, i, &Spec::Single(script, 0)) else {
                continue;
            };
            let Ok(policy) = WalletPolicy::parse_any(c, descriptor(script, key.as_str()).as_str())
            else {
                continue;
            };
            if wallets.iter().any(|w| same_account(&w.policy, &policy)) {
                continue;
            }
            out.push(Account {
                label: info.label.clone(),
                policy,
            });
        }
    }
    out
}
