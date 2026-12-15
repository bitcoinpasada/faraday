//! Whether a wallet's multisig config and split sheets give the wallet back (`main`'s
//! `wallet_backup::rebuilt_as` and `restore::rebuilds`): the one rule Back up's checklist, the
//! Public files sheet and Restore all ask, so none of them writes a sheet the others would read as
//! another wallet. Nothing here is secret: a description holds fingerprints, derivations and
//! extended public keys.

use faraday_bip::keys::Network;
use faraday_bip::policy::{Template, WalletPolicy, Wrapper};
use faraday_codec::pieces::{Piece, Pieces, Refusal};
use faraday_crypto::work::Compute;

/// The shape a wallet's split sheets and multisig config rebuild it as: what the pieces' reader
/// and `read_wallet` write back out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rebuilt {
    /// `sortedmulti` in a wrapper, as the config's `Format:` line names it.
    Config(&'static str),
    /// `tr(NUMS, sortedmulti_a(…))`.
    Taproot,
}

/// What a wallet's split sheets and config rebuild it as, where they rebuild it at all: a
/// `sortedmulti` in `sh`, `wsh` or `sh(wsh)`, or a `tr` whose internal key is the NUMS point over
/// one `sortedmulti_a` leaf. The rebuild always sorts the keys and always writes the NUMS point,
/// so a `multi`, a `multi_a` or another internal key would come back as another wallet, and two
/// keys of one seed do not merge ([`repeats_a_seed`]): those have none.
#[must_use]
pub fn rebuilt_as(p: &WalletPolicy) -> Option<Rebuilt> {
    if p.silent().is_some() || repeats_a_seed(p) {
        return None;
    }
    if p.tapscript_quorum().is_some() {
        return (p.tapscript_sorted() && p.key_path_unspendable()).then_some(Rebuilt::Taproot);
    }
    match p.template() {
        Template::Multi {
            sorted: true,
            wrapper,
            ..
        } => Some(Rebuilt::Config(match wrapper {
            Wrapper::Sh => "P2SH",
            Wrapper::ShWsh => "P2SH-P2WSH",
            Wrapper::Wsh => "P2WSH",
        })),
        Template::Single { .. }
        | Template::Multi { .. }
        | Template::MuSig
        | Template::Silent
        | Template::Miniscript { .. }
        | Template::Tree => None,
    }
}

/// Whether a wallet's backup can be split between its signers: the wallets the sheets rebuild
/// ([`rebuilt_as`]).
#[must_use]
pub fn splits(p: &WalletPolicy) -> bool {
    rebuilt_as(p).is_some()
}

/// Whether two of a policy's keys name one fingerprint: one seed at two of its keys. A share
/// that names one fingerprint twice is refused ([`Refusal::KeyTwice`]), so such a wallet's sheets
/// do not merge. A lookup.
#[must_use]
pub fn repeats_a_seed(policy: &WalletPolicy) -> bool {
    let fps: Vec<_> = policy
        .keys()
        .iter()
        .filter_map(|k| k.fingerprint())
        .collect();
    fps.iter().enumerate().any(|(i, f)| fps[..i].contains(f))
}

/// Costs what `read_wallet` costs for a whole description. One piece as Restore reads it: a
/// share, key lines or an export as the pieces' reader reads them, else a whole description.
fn piece(c: &Compute, text: &str) -> Result<Piece, Refusal> {
    match faraday_codec::pieces::read(text) {
        Err(Refusal::NotAPiece) => {
            let policy =
                crate::wallet::read_wallet(c, text).map_err(|_| Refusal::NotAPiece)?;
            let name = crate::wallet::carried_name(text);
            Piece::whole(&policy, text, name.as_deref())
        }
        read => read,
    }
}

/// Costs a parse of the wallet and four address derivations. Whether `texts`, a whole config or
/// some sheets of a split backup, rebuild `wallet` as Restore rebuilds it (the pieces put
/// together, then `read_wallet`): the rebuilt wallet's first receive and change addresses on
/// `network` are the wallet's own.
#[must_use]
pub fn rebuilds(
    c: &Compute,
    network: Network,
    wallet: &WalletPolicy,
    texts: &[impl AsRef<str>],
) -> bool {
    if texts.is_empty() {
        return false;
    }
    let mut all = Pieces::new();
    for t in texts {
        let Ok(p) = piece(c, t.as_ref()) else {
            return false;
        };
        if all.add(p).is_err() {
            return false;
        }
    }
    let Some(whole) = all.whole() else {
        return false;
    };
    let Ok(back) = crate::wallet::read_wallet(c, &whole) else {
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

/// `n` choose `k`, saturating.
fn choose(n: usize, k: usize) -> usize {
    (0..k).fold(1usize, |acc, i| acc.saturating_mul(n - i) / (i + 1))
}

/// Costs [`rebuilds`] for each set of sheets tried. Whether the split sheets `sheets` of a wallet
/// whose spend needs `m` of them rebuild `wallet`: every set of `m` where there are at most ten
/// such sets, else the first `m` and the last `m`.
#[must_use]
pub fn sheets_rebuild(
    c: &Compute,
    network: Network,
    wallet: &WalletPolicy,
    m: usize,
    sheets: &[String],
) -> bool {
    let n = sheets.len();
    if m == 0 || m > n {
        return false;
    }
    let sets: Vec<Vec<usize>> = if choose(n, m) <= 10 {
        (0u32..1 << n)
            .filter(|mask| mask.count_ones() as usize == m)
            .map(|mask| (0..n).filter(|i| mask & (1 << i) != 0).collect())
            .collect()
    } else {
        vec![(0..m).collect(), (n - m..n).collect()]
    };
    sets.iter().all(|set| {
        let some: Vec<&str> = set.iter().map(|&j| sheets[j].as_str()).collect();
        rebuilds(c, network, wallet, &some)
    })
}
