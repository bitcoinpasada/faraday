//! A plan kept in a vault, read for a wallet (`docs/WALLETS.md` §5): the wallet a plan record
//! was kept for, and the plan's answers and notes read in the seed numbers of a wallet whose keys
//! are the same keys in another order. A vault file is from a stick, so every read here is of
//! untrusted text and ends in `None` rather than a panic (`main`'s `vault/plan_store.rs`).

use crate::{Note, renumber_seeds};
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_text::Text;

/// The wallet description a plan record holds, read once. Public data only.
#[derive(Debug, Clone)]
pub struct Described {
    /// The description, parsed.
    pub policy: WalletPolicy,
    /// [`WalletPolicy::same_text`] of it: what tells two descriptions of one wallet apart from
    /// another wallet's.
    pub same: Text,
}

impl Described {
    /// Costs a parse of `text` and its keys. The description of a plan record's wallet field;
    /// `None` where it does not read.
    pub fn read(c: &Compute, text: &str) -> Option<Described> {
        let policy = WalletPolicy::parse_any(c, text).ok()?;
        Some(Described {
            same: policy.same_text(),
            policy,
        })
    }

    /// Whether the plan was kept for `wallet`'s description or another way of writing it.
    pub fn is_of(&self, wallet: &WalletPolicy) -> bool {
        *self.same == *wallet.same_text()
    }

    /// Whether this description's keys are the same keys in the same places as `wallet`'s, which
    /// a plan's shares need (a share holds the keys of its window).
    pub fn same_keys(&self, wallet: &WalletPolicy) -> bool {
        self.policy.keys() == wallet.keys()
    }
}

/// The seeds of the wallet `p` by fingerprint, in the order a plan of it numbers them: by the first
/// key of each.
pub fn seeds_of(p: &WalletPolicy) -> Vec<Fingerprint> {
    let mut v: Vec<Fingerprint> = Vec::new();
    for f in p.keys().iter().filter_map(|k| k.fingerprint()) {
        if !v.contains(&f) {
            v.push(f);
        }
    }
    v
}

/// Where each seed of a plan kept for the wallet `from` is in the wallet `to`, which has the
/// same keys in another order: the number of the seed of `from` that comes `i`th is the `i`th
/// entry. `None` when the fingerprints do not map one-to-one.
pub fn seed_map(from: &WalletPolicy, to: &WalletPolicy) -> Option<Vec<usize>> {
    let (a, b) = (seeds_of(from), seeds_of(to));
    if a.len() != b.len() {
        return None;
    }
    a.iter()
        .map(|f| b.iter().position(|g| g == f))
        .collect::<Option<Vec<usize>>>()
        .filter(|m| (0..b.len()).all(|j| m.contains(&j)))
}

/// A plan record's answers text, kept for `d`, read in `wallet`'s seed numbers. `None` for a
/// record that does not map onto the wallet's keys.
pub fn answers_in_order(d: &Described, text: &str, wallet: &WalletPolicy) -> Option<Text> {
    if d.same_keys(wallet) {
        return Some(Text::of(text));
    }
    renumber_seeds(text, &seed_map(&d.policy, wallet)?)
}

/// Whether a plan record kept for `d`, whose answers text is `answers`, reads for `wallet`: its
/// answers are there and come out in the wallet's seed numbers.
pub fn reads_for(d: &Described, answers: Option<&str>, wallet: &WalletPolicy) -> bool {
    answers.is_some_and(|t| answers_in_order(d, t, wallet).is_some())
}

/// A note line of a plan record kept for `d`, read for `wallet` of `seeds` seeds, in its seed
/// numbers. `None` for a note that does not read, is of a seed it does not have or comes from a
/// record that does not map.
pub fn note_in_order(
    d: &Described,
    line: &str,
    wallet: &WalletPolicy,
    seeds: usize,
) -> Option<Note> {
    let note = Note::from_text(line, usize::MAX)?;
    let note = if d.same_keys(wallet) {
        note
    } else {
        note.renumbered(&seed_map(&d.policy, wallet)?)?
    };
    let on_seed = note.on().and_then(|(_, w)| w.seed_index());
    on_seed.is_none_or(|i| i < seeds).then_some(note)
}
