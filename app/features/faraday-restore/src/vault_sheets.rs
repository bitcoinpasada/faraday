//! The share sheets an open vault keeps, which Restore from the share files in Files takes with
//! them (`main`'s `restore_pool_work`): where the sheets in hand do not say every key, those the
//! vaults' share records hold of the same wallet are put with them. A record names the wallet its
//! sheet is of, so each wallet named is tried by itself and taken only where what its sheets put
//! together reads as that wallet; where two come out whole, neither is taken. A sheet is public in
//! full, so nothing secret is read.

use faraday_bip::policy::WalletPolicy;
use faraday_codec::pieces::{Key, Piece, Pieces};
use faraday_crypto::work::Compute;
use faraday_keys::vault::OpenVaults;
use faraday_text::Text;
use faraday_vault::records::{field, kind};

/// What the vaults' sheets add to those in hand.
pub(crate) enum FromVaults {
    /// The sheets that go with those in hand, each as its record holds it: none where no vault has
    /// any, and where several wallets fit and none comes out whole.
    Sheets(Vec<Text>),
    /// Two wallets come out whole, by their names: neither is taken.
    Two(Text, Text),
}

/// A sheet a vault keeps.
struct Sheet {
    text: Text,
    piece: Piece,
    /// Which of the wallets named it is of, where its record's description reads.
    of: Option<usize>,
}

/// A wallet a record names.
struct Named {
    name: Text,
    policy: WalletPolicy,
}

impl Named {
    /// Whether each of `keys` is one of this wallet's, by its fingerprint and all of the key.
    fn holds(&self, keys: &[Key]) -> bool {
        keys.iter().all(|k| {
            let Ok(given) = faraday_bip::slip132::decode(k.xpub()) else {
                return false;
            };
            self.policy.keys().iter().any(|own| {
                *own.xpub() == given.xpub
                    && own.fingerprint().is_some_and(|fp| {
                        faraday_keys::fp_text(fp).eq_ignore_ascii_case(k.fingerprint())
                    })
            })
        })
    }
}

/// Costs a parse of each share record's sheet and of the description beside it, and of each wallet
/// that comes out whole. What the share records of the vaults `open` add to `hand`, the pieces
/// read so far.
pub(crate) fn of_vaults(c: &Compute, open: &OpenVaults, hand: &Pieces) -> FromVaults {
    let mut wallets: Vec<Named> = Vec::new();
    let mut sheets: Vec<Sheet> = Vec::new();
    for vault in open.ids() {
        for (_, record) in open.records(vault).of(kind::WALLET_SHARE) {
            let Some(text) = record.public_text(field::SHARE) else {
                continue;
            };
            let Ok(piece) = crate::config::read(c, text) else {
                continue;
            };
            let policy = record
                .public_text(field::SHARE_WALLET)
                .and_then(|d| WalletPolicy::parse_any(c, d).ok());
            let of = policy.map(|policy| {
                let same = policy.same_text();
                let known = wallets.iter().position(|w| w.policy.same_text() == same);
                known.unwrap_or_else(|| {
                    let name = record.public_text(field::SHARE_WALLET_NAME);
                    let name = Text::of(name.unwrap_or_default());
                    wallets.push(Named { name, policy });
                    wallets.len() - 1
                })
            });
            let text = Text::of(text);
            sheets.push(Sheet { text, piece, of });
        }
    }
    let mut whole: Vec<(usize, Vec<Text>)> = Vec::new();
    let mut part: Vec<Vec<Text>> = Vec::new();
    for (at, wallet) in wallets.iter().enumerate() {
        // The sheets in hand are of another wallet, whatever its name.
        if !wallet.holds(hand.keys()) {
            continue;
        }
        let mut pieces = hand.clone();
        let mut added = Vec::new();
        // The sheets whose record names this wallet come first, then those of any other record.
        let named = sheets.iter().filter(|s| s.of == Some(at));
        for sheet in named.chain(sheets.iter().filter(|s| s.of != Some(at))) {
            let mut with = pieces.clone();
            if !wallet.holds(sheet.piece.keys()) || with.add(sheet.piece.clone()).is_err() {
                continue;
            }
            if with.keys().len() > pieces.keys().len() {
                added.push(sheet.text.clone());
                pieces = with;
            }
        }
        if added.is_empty() {
            continue;
        }
        let Some(text) = pieces.whole() else {
            part.push(added);
            continue;
        };
        // Whole, and not the wallet its records name: it cannot be told from it, so it is not taken.
        let made = faraday_intake::wallet::read_wallet(c, &text);
        if made.is_ok_and(|made| made.same_text() == wallet.policy.same_text()) {
            whole.push((at, added));
        }
    }
    match (whole.len(), part.len()) {
        (1, _) => FromVaults::Sheets(whole.remove(0).1),
        (0, 1) => FromVaults::Sheets(part.remove(0)),
        (0, _) => FromVaults::Sheets(Vec::new()),
        _ => {
            let name = |n: usize| wallets[whole[n].0].name.clone();
            FromVaults::Two(name(0), name(1))
        }
    }
}
