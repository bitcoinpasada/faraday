//! What each cosigner of a wallet is to the seed the check holds (`main`'s
//! `seed_check::compare::held_in`, the part Check a multisig setup uses).

use faraday_bip::bitcoin::bip32::{DerivationPath, Xpub};
use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_crypto::work::Compute;
use faraday_keys::Keys;

/// What one key of a value is to the seed.
enum Verdict {
    /// The seed's own key.
    Ours,
    /// The key the same words make with no passphrase.
    Without,
    /// The origin names the seed, and the key is not its key.
    Fingerprint,
    /// Another key.
    Other,
}

/// The seed the check holds, read through the flow's own store.
struct Seed<'a> {
    c: &'a Compute,
    keys: &'a Keys,
    /// The seed's fingerprint, the passphrase applied.
    fingerprint: Fingerprint,
    /// The same words' fingerprint with no passphrase, where one was given.
    without: Option<Fingerprint>,
}

impl Seed<'_> {
    /// Costs a key derivation and an elliptic-curve multiplication.
    fn xpub_at(&self, path: &DerivationPath) -> Option<Xpub> {
        self.keys.check_xpub_at(self.c, path)
    }

    /// Costs a PBKDF2, a key derivation and an elliptic-curve multiplication: the key at `path`
    /// of the same words with no passphrase, where a passphrase was given.
    fn xpub_without_at(&self, path: &DerivationPath) -> Option<Xpub> {
        self.without?;
        self.keys.check_xpub_without_passphrase_at(self.c, path)
    }

    /// Costs two key derivations and, where the seed has a passphrase, a PBKDF2 and two more.
    /// What the key `xpub`, at `path` and of the master `fingerprint` where its origin names one,
    /// is to the seed.
    fn judge(
        &self,
        fingerprint: Option<Fingerprint>,
        path: &DerivationPath,
        xpub: &Xpub,
    ) -> Verdict {
        let same = |a: Option<Xpub>| {
            a.is_some_and(|a| a.public_key == xpub.public_key && a.chain_code == xpub.chain_code)
        };
        match fingerprint {
            Some(f) if f == self.fingerprint => {
                if same(self.xpub_at(path)) {
                    Verdict::Ours
                } else {
                    Verdict::Fingerprint
                }
            }
            Some(f) if Some(f) == self.without => {
                if same(self.xpub_without_at(path)) {
                    Verdict::Without
                } else {
                    Verdict::Fingerprint
                }
            }
            Some(_) => Verdict::Other,
            None => {
                if same(self.xpub_at(path)) {
                    Verdict::Ours
                } else if same(self.xpub_without_at(path)) {
                    Verdict::Without
                } else {
                    Verdict::Other
                }
            }
        }
    }
}

/// What each cosigner of a wallet is to a seed, by its place.
struct Judged {
    /// Every key that is the seed's own, by its place.
    ours: Vec<usize>,
    /// A key is the one the same words make with no passphrase.
    without: bool,
    /// The first key whose origin names the seed and which is not its key.
    finger: Option<usize>,
}

/// Costs what [`Seed::judge`] costs for each key with an origin.
fn judge_all(seed: &Seed<'_>, policy: &WalletPolicy) -> Judged {
    let mut judged = Judged {
        ours: Vec::new(),
        without: false,
        finger: None,
    };
    for (k, key) in policy.keys().iter().enumerate() {
        let Some(path) = key.path() else { continue };
        match seed.judge(key.fingerprint(), path, key.xpub()) {
            Verdict::Ours => judged.ours.push(k),
            Verdict::Without => judged.without = true,
            Verdict::Fingerprint => judged.finger = judged.finger.or(Some(k)),
            Verdict::Other => {}
        }
    }
    judged
}

/// What the seed the check holds is to a setup's cosigners.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeedIs {
    /// The seed is these cosigners' key, by their places; the first cosigner whose origin names
    /// the seed with another key, if one does.
    Key(Vec<usize>, Option<usize>),
    /// An origin names the seed and this cosigner's key is not its key.
    Fingerprint(usize),
    /// No key is the seed's, but one is what the same words make with no passphrase.
    Without,
    /// No key is the seed's.
    Neither,
}

/// Costs what [`judge_all`] costs. What the seed the check holds is to the cosigners of
/// `policy`; `None` where it holds none.
#[must_use]
pub fn held_in(c: &Compute, keys: &Keys, policy: &WalletPolicy) -> Option<SeedIs> {
    let facts = keys.check_facts()?;
    let seed = Seed {
        c,
        keys,
        fingerprint: facts.fingerprint,
        without: facts.without,
    };
    let j = judge_all(&seed, policy);
    Some(if !j.ours.is_empty() {
        SeedIs::Key(j.ours, j.finger)
    } else if let Some(k) = j.finger {
        SeedIs::Fingerprint(k)
    } else if j.without {
        SeedIs::Without
    } else {
        SeedIs::Neither
    })
}
