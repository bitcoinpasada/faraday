//! The pieces of a wallet's description, read and put together on `faraday-codec`'s one model
//! ([`faraday_codec::pieces`]), with what Restore asks of the result. Nothing here is secret: a
//! description holds fingerprints, derivations and extended public keys.

use faraday_bip::keys::Network;
use faraday_bip::multisig_config;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;

pub use faraday_codec::pieces::{Piece, Pieces, Refusal};

/// Costs what `read_wallet` costs for a whole description. One piece of a wallet's description
/// in any form of `docs/WALLETS.md` §3.2: a share, key lines, a BSMS signer record or a Coldcard
/// export as [`faraday_codec::pieces::read`] reads them, else a whole description as
/// `read_wallet` reads one, with the name it carries.
///
/// # Errors
///
/// [`Refusal`]: what the text is not, or which of its keys is refused. A whole description
/// `read_wallet` refuses is refused as [`Refusal::NotAPiece`], its reason lost until pieces are
/// routed into Restore.
pub fn piece(c: &Compute, text: &str) -> Result<Piece, Refusal> {
    match faraday_codec::pieces::read(text) {
        Err(Refusal::NotAPiece) => {
            let policy =
                faraday_intake::wallet::read_wallet(c, text).map_err(|_| Refusal::NotAPiece)?;
            let name = faraday_intake::wallet::carried_name(text);
            Piece::whole(&policy, text, name.as_deref())
        }
        read => read,
    }
}

/// Costs what [`piece`] costs for each text. The pieces of one wallet put together: sheets of a
/// split backup, key lines, the whole description, in any order.
///
/// # Errors
///
/// [`Refusal`] for the first text that is no piece or not of the wallet the others are of, and
/// [`Refusal::NoPieces`] for no text.
pub fn merge<T: AsRef<str>>(c: &Compute, texts: &[T]) -> Result<Pieces, Refusal> {
    if texts.is_empty() {
        return Err(Refusal::NoPieces);
    }
    let mut all = Pieces::new();
    for t in texts {
        all.add(piece(c, t.as_ref())?)?;
    }
    Ok(all)
}

/// Whether two of a policy's keys name one fingerprint: one seed at two of its keys. A share
/// that names one fingerprint twice is refused ([`Refusal::KeyTwice`]), so such a wallet's sheets
/// do not merge. A lookup.
#[must_use]
pub fn repeats_a_seed(policy: &faraday_bip::policy::WalletPolicy) -> bool {
    let fps: Vec<_> = policy
        .keys()
        .iter()
        .filter_map(|k| k.fingerprint())
        .collect();
    fps.iter().enumerate().any(|(i, f)| fps[..i].contains(f))
}

/// Costs what `parse` and `read_wallet` cost. Whether the rebuilt text reads as a wallet.
#[must_use]
pub fn readable(c: &Compute, whole: &str) -> bool {
    multisig_config::parse(c, whole).is_ok()
        || faraday_intake::wallet::read_wallet(c, whole).is_ok()
}

/// Costs a parse of the wallet and four address derivations. Whether `texts`, a whole config or
/// some sheets of a split backup, rebuild `wallet` as Restore rebuilds it ([`merge`], then
/// `read_wallet`): the rebuilt wallet's first receive and change addresses on `network` are the
/// wallet's own.
#[must_use]
pub fn rebuilds(
    c: &Compute,
    network: Network,
    wallet: &WalletPolicy,
    texts: &[impl AsRef<str>],
) -> bool {
    let Some(whole) = merge(c, texts).ok().and_then(|m| m.whole()) else {
        return false;
    };
    let Ok(back) = faraday_intake::wallet::read_wallet(c, &whole) else {
        return false;
    };
    [false, true].into_iter().all(|change| {
        match (
            wallet.address_at(c, network, change, 0),
            back.address_at(c, network, change, 0),
        ) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
    })
}
