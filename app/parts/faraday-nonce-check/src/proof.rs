//! The proof `make` asks for (`main`'s `Session::nonce_check`): whether a signature's key is
//! proved here, derived at the place the file states for it by a key of a wallet registered
//! here or by a loaded master. Spend and Decode both pass it, so the history's rule is one.

use faraday_bip::bitcoin::bip32::DerivationPath;
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_kernel::session;
use faraday_psbt::verify::StatedKey;
use faraday_psbt::{Context, Psbt};

use crate::check::NonceCheck;
use crate::make::{Worked, make};

/// Costs what `make` costs, a signature verification per signature (`verify_signatures`), what
/// `Keys::recompute_signatures` costs and a key derivation per loaded key (`key_refs`). The
/// nonce check of `psbt` against the session's keys and wallets, its history entries proved by
/// [`proved_here`]; not yet compared with the history (`NonceCheck::against`).
pub fn check_here(c: &Compute, session: &dyn session::Read, psbt: &Psbt) -> NonceCheck {
    let keys = session.keys();
    let refs = keys.key_refs(c);
    let policies: Vec<WalletPolicy> = session.wallets().iter().map(|w| w.policy.clone()).collect();
    let ctx = Context {
        network: keys.network(),
        keys: &refs,
        wallets: &policies,
        musig_session: None,
    };
    let signatures = faraday_psbt::verify::verify_signatures(psbt, &ctx);
    let made = keys.recompute_signatures(c, psbt);
    make(
        Worked {
            psbt,
            signatures,
            made: &made,
        },
        |fp, path, stated| proved_here(c, session, fp, path, stated),
    )
}

/// Costs a script derivation per wallet registered here that names `fp` at `path`, and a key
/// derivation where `fp` is a loaded master. Whether the key `stated` is derived at `path` by a
/// wallet's key of the master `fp` or by the loaded master `fp`: never the fingerprint alone,
/// which a file states as it likes.
pub fn proved_here(
    c: &Compute,
    session: &dyn session::Read,
    fp: Fingerprint,
    path: &DerivationPath,
    stated: &StatedKey,
) -> bool {
    session
        .wallets()
        .iter()
        .any(|w| derives(&w.policy, fp, path, stated))
        || session.keys().position(fp).is_some_and(|pos| {
            session
                .keys()
                .xpub_at(c, pos, path)
                .is_some_and(|x| stated.is(&x.public_key))
        })
}

/// Costs a script derivation. Whether the key of `policy` for the master `fp` derives, at
/// `path`, to `stated` (`main`'s `Wallet::derives`): a path that is no place of the wallet is
/// not derived.
fn derives(
    policy: &WalletPolicy,
    fp: Fingerprint,
    path: &DerivationPath,
    stated: &StatedKey,
) -> bool {
    let Some((change, index)) = policy.leaf_of(fp, path) else {
        return false;
    };
    policy
        .keys_at(change, index)
        .iter()
        .any(|(f, k)| *f == fp && stated.is(&k.inner))
}
