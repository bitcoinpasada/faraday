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
/// `read_wallet` refuses is refused as [`Refusal::NotAPiece`]; [`read`] keeps its reason.
pub fn piece(c: &Compute, text: &str) -> Result<Piece, Refusal> {
    read(c, text).map_err(|why| match why {
        Unread::Piece(why) => why,
        Unread::NotAWallet(_) | Unread::Kind | Unread::Network => Refusal::NotAPiece,
    })
}

/// Why a text read on Restore's Kind or Description gives no description Restore takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// The pieces' own refusal: no piece, a key with no origin, a key named twice, another
    /// wallet's piece, a key of another script, the keys of another network, an export that
    /// does not say which key, too many keys.
    Piece(Refusal),
    /// A whole description `read_wallet` refuses: its sentence.
    NotAWallet(faraday_text::Text),
    /// A wallet of a kind Restore does not make.
    Kind,
    /// The wallet's keys are of another network than the session's.
    Network,
}

impl From<Refusal> for Unread {
    fn from(why: Refusal) -> Unread {
        Unread::Piece(why)
    }
}

/// Costs what [`piece`] costs. [`piece`], with the reason a whole description is refused kept.
///
/// # Errors
///
/// [`Unread::Piece`] for what the pieces' reader refuses, and [`Unread::NotAWallet`] with
/// `read_wallet`'s sentence for a text that is no piece and no wallet it reads.
pub fn read(c: &Compute, text: &str) -> Result<Piece, Unread> {
    match faraday_codec::pieces::read(text) {
        Err(Refusal::NotAPiece) => {
            let policy = faraday_intake::wallet::read_wallet(c, text)
                .map_err(|why| Unread::NotAWallet(why.text()))?;
            let name = faraday_intake::wallet::carried_name(text);
            Ok(Piece::whole(&policy, text, name.as_deref())?)
        }
        read => Ok(read?),
    }
}

/// What a Coldcard export read as a wallet came to.
pub enum Export {
    /// An export of a single-sig and a silent payments account: the account sheet asks which.
    Ask(Box<faraday_present::account::AccountAsk>),
    /// The one wallet it holds, as the description it writes.
    Wallet(faraday_text::Text),
}

/// Costs what [`read`] costs, and for a Coldcard export a read of both its accounts. `text` read
/// as the wallet a Coldcard export gives, `name` the file it came in (none for a scan): an
/// export of a single-sig and a silent payments account is [`Export::Ask`], any other is
/// [`Export::Wallet`] of its one wallet, and any other text is `None`, which the caller reads as
/// it reads any text. For a text with no piece of a wallet in hand: an export is a piece only
/// where an earlier piece states the format its cosigner key is chosen by ([`Pieces::add`]),
/// and is otherwise refused as ambiguous, so it is read as the wallet it is. An export one of
/// whose accounts is refused is refused with that account's line, where [`read`] would take the
/// single-sig one.
///
/// # Errors
///
/// [`Unread::NotAWallet`] with the refusal's sentence.
pub fn export(
    c: &Compute,
    name: Option<&faraday_text::Text>,
    text: &str,
) -> Result<Option<Export>, Unread> {
    if !faraday_bip::coldcard::looks_like_export(text) {
        return Ok(None);
    }
    let name = name.cloned().unwrap_or_else(faraday_text::Text::new);
    match faraday_present::account::read(c, &name, text)
        .map_err(|why| Unread::NotAWallet(why.text()))?
    {
        faraday_present::account::Wallet::Ask(ask) => Ok(Some(Export::Ask(ask))),
        faraday_present::account::Wallet::One(policy) => {
            Ok(Some(Export::Wallet(policy.to_descriptor_checksummed())))
        }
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
