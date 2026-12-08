//! Load its Electrum wallet (`docs/INTEROP.md` §5, Electrum seed words): the single-key wallet
//! Electrum makes from a key loaded from its seed words, by the key's seed type.

use faraday_bip::bitcoin::bip32::{ChildNumber, DerivationPath};
use faraday_bip::electrum::SeedType;
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::Ctx;
use faraday_kernel::session::{AddWallet, WalletSource};
use faraday_keys::Spec;
use faraday_text::text;

/// Costs a key derivation and a descriptor parse. The wallet Electrum makes from the key whose
/// fingerprint is `fp`: for a standard seed `pkh` at the master, for a segwit seed `wpkh` at
/// `m/0'`, receive and change below it, with the key's origin. `None` where the key is not held
/// or was not loaded from Electrum's words.
pub(crate) fn wallet(cx: &Ctx<'_>, fp: Fingerprint) -> Option<AddWallet> {
    let keys = cx.view.session.keys();
    let seed_type = keys.find(fp)?.electrum?;
    let at = keys.position(fp)?;
    let (path, script) = match seed_type {
        SeedType::Standard => (DerivationPath::master(), "pkh"),
        SeedType::Segwit => (
            DerivationPath::from(vec![ChildNumber::Hardened { index: 0 }]),
            "wpkh",
        ),
    };
    let key = keys.key_text(cx.compute, at, &Spec::Path(path))?.ok()?;
    let policy =
        WalletPolicy::parse_any(cx.compute, &text!("{}({}/<0;1>/*)", script, key.as_str())).ok()?;
    Some(AddWallet {
        policy,
        // The session names the wallet after its key.
        name: None,
        source: WalletSource::Made,
    })
}
