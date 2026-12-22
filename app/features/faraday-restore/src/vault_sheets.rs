//! What the share sheets the open vaults keep say of the wallet whose sheets the person gave
//! (`main`'s `restore_pool_work`, `docs/WALLETS.md`). It is worked out from the pieces as they are,
//! again after each piece and each change of the open vaults, and nothing of a vault's sheet goes
//! among the pieces: a sheet kept from before a key was replaced would stay there and make a wallet
//! that never was, or refuse the person's own next sheet.
//!
//! A record names the wallet its sheet is of. Each wallet named is tried by itself with the pieces,
//! and is whole only where what they put together reads as that wallet. A sheet is public in full,
//! so nothing secret is read.

use faraday_bip::policy::WalletPolicy;
use faraday_codec::pieces::{Piece, Pieces};
use faraday_crypto::work::Compute;
use faraday_keys::vault::{OpenVaults, VaultId};
use faraday_text::Text;
use faraday_vault::records::{field, kind};

/// What the open vaults' sheets say beside the pieces.
#[derive(Default)]
pub(crate) enum FromVaults {
    /// Nothing: no sheet of the same wallet, or no pieces to put one with.
    #[default]
    Nothing,
    /// The wallet stays short. The fingerprints known, those of the pieces first: shown, and
    /// nothing is decided by them.
    Short(Vec<Text>),
    /// The one wallet the pieces and the vaults' sheets make.
    Whole(Box<WalletPolicy>),
    /// That wallet is one Restore does not take, and why.
    NotTaken(Box<crate::NotRead>),
    /// Two wallets come out whole: neither is taken.
    Two(Box<Tie>),
}

/// Two wallets the same pieces make whole with the vaults' sheets.
pub(crate) struct Tie {
    pub(crate) one: Told,
    pub(crate) other: Told,
    /// With one of the open vaults alone, only one of them is whole.
    pub(crate) one_vault_ends: bool,
}

/// What tells a wallet from another of its name.
pub(crate) struct Told {
    /// The name its record gives, empty for none.
    pub(crate) name: Text,
    /// Its keys' fingerprints.
    pub(crate) keys: Text,
    /// Its description's checksum.
    pub(crate) checksum: Text,
}

/// A sheet a vault keeps.
struct Sheet {
    vault: VaultId,
    piece: Piece,
    /// Which of the wallets named it is of, where its record's description reads.
    of: Option<usize>,
}

/// A wallet a record names, as a whole description among pieces.
struct Named {
    name: Text,
    policy: WalletPolicy,
    whole: Piece,
}

/// Costs a parse of each share record's sheet and of the description beside it, and of each wallet
/// that comes out whole. What the share records of the vaults `open` say beside `hand`, the pieces
/// the person gave: nothing until those state a quorum and a format, which every share sheet does.
pub(crate) fn of_vaults(c: &Compute, open: &OpenVaults, hand: &Pieces) -> FromVaults {
    if hand.keys().is_empty() || hand.quorum().is_none() || hand.format().is_none() {
        return FromVaults::Nothing;
    }
    let mut wallets: Vec<Named> = Vec::new();
    let mut sheets: Vec<Sheet> = Vec::new();
    for vault in open.ids() {
        for (_, record) in open.records(vault).of(kind::WALLET_SHARE) {
            let text = record.public_text(field::SHARE);
            let Some(piece) = text.and_then(|t| crate::config::read(c, t).ok()) else {
                continue;
            };
            let named = record.public_text(field::SHARE_WALLET);
            let of = named.and_then(|d| {
                let policy = WalletPolicy::parse_any(c, d).ok()?;
                let same = policy.same_text();
                if let Some(at) = wallets.iter().position(|w| w.policy.same_text() == same) {
                    return Some(at);
                }
                let whole = Piece::whole(&policy, d, None).ok()?;
                let name = record.public_text(field::SHARE_WALLET_NAME);
                wallets.push(Named {
                    name: Text::of(name.unwrap_or_default().trim()),
                    policy,
                    whole,
                });
                Some(wallets.len() - 1)
            });
            sheets.push(Sheet { vault, piece, of });
        }
    }
    let tried: Vec<Option<Pieces>> = (0..wallets.len())
        .map(|at| with_sheets(hand, &wallets, &sheets, at, None))
        .collect();
    let whole = |at: usize, pieces: &Option<Pieces>| {
        let text = pieces.as_ref()?.whole()?;
        let made = faraday_intake::wallet::read_wallet(c, &text).ok()?;
        (made.same_text() == wallets[at].policy.same_text()).then_some(made)
    };
    let mut made = (0..wallets.len()).filter_map(|at| Some((at, whole(at, &tried[at])?)));
    match (made.next(), made.next()) {
        (Some((_, made)), None) => FromVaults::Whole(Box::new(made)),
        (Some((one, _)), Some((other, _))) => {
            let one_vault_ends = open.ids().any(|vault| {
                // A wallet this vault's own records name, and it makes whole.
                let alone = |at: usize| {
                    let names = |s: &Sheet| s.vault == vault && s.of == Some(at);
                    if !sheets.iter().any(names) {
                        return false;
                    }
                    let pieces = with_sheets(hand, &wallets, &sheets, at, Some(vault));
                    whole(at, &pieces).is_some()
                };
                (0..wallets.len()).filter(|at| alone(*at)).count() == 1
            });
            FromVaults::Two(Box::new(Tie {
                one: wallets[one].told(),
                other: wallets[other].told(),
                one_vault_ends,
            }))
        }
        (None, _) => {
            // The one with the most keys, the first of them by its record.
            let mut best: Option<&Pieces> = None;
            for pieces in tried.iter().flatten() {
                let more = best.map_or(hand, |b| b).keys().len();
                if pieces.whole().is_none() && pieces.keys().len() > more {
                    best = Some(pieces);
                }
            }
            best.map_or(FromVaults::Nothing, |pieces| {
                let keys = pieces.keys().iter();
                FromVaults::Short(keys.map(|k| Text::of(k.fingerprint())).collect())
            })
        }
    }
}

/// The pieces `hand` with the sheets of `sheets` (those of vault `only` alone where one is given)
/// that are of wallet `at` by their quorum, format and keys; `None` where a piece in hand is not.
fn with_sheets(
    hand: &Pieces,
    wallets: &[Named],
    sheets: &[Sheet],
    at: usize,
    only: Option<VaultId>,
) -> Option<Pieces> {
    let whole = &wallets[at].whole;
    let fits = |mut pieces: Pieces| pieces.add(whole.clone()).is_ok();
    if !fits(hand.clone()) {
        return None;
    }
    let mut pieces = hand.clone();
    // The sheets whose record names this wallet come first, then those of any other record.
    let named = sheets.iter().filter(|s| s.of == Some(at));
    for sheet in named.chain(sheets.iter().filter(|s| s.of != Some(at))) {
        if only.is_some_and(|vault| vault != sheet.vault) {
            continue;
        }
        let mut with = pieces.clone();
        if with.add(sheet.piece.clone()).is_ok() && fits(with.clone()) {
            pieces = with;
        }
    }
    Some(pieces)
}

impl Named {
    fn told(&self) -> Told {
        let mut keys = Text::new();
        for fp in self.policy.keys().iter().filter_map(|k| k.fingerprint()) {
            if !keys.is_empty() {
                keys.push(' ');
            }
            keys.push_str(&faraday_keys::fp_text(fp));
        }
        Told {
            name: self.name.clone(),
            keys,
            checksum: Text::of(self.policy.checksum()),
        }
    }
}
