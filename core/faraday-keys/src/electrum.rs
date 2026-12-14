//! The key of an Electrum seed (`docs/KEY-FORMS.md` §8.3): Electrum's
//! words and extension go in, are stretched into Electrum's 64-byte seed
//! here, inside the key boundary, and load as a master seed's key. The key
//! keeps its words, its extension as typed and its seed type; the words and
//! the extension leave only as a paper form and in a vault key record
//! (`Keys::key_record`, under `Reveal::VaultEntry`).
#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

use crate::refusal::Refusal;
use crate::session::{Keys, Reveal, Revealed};
use faraday_bip::electrum::{self, SeedType};
use faraday_bip::keys::Fingerprint;
use faraday_crypto::work::Compute;
use faraday_text::Text;

/// Why an Electrum seed's key was not loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::disallowed_methods,
    reason = "a derived Clone: no secret type derives it"
)]
pub enum ElectrumError {
    /// The words are no Electrum seed Faraday reads: a pre-2.0 seed, a
    /// 2FA seed, or no Electrum seed (or not 12 or 13 words of the list).
    Seed(electrum::Error),
    /// The session refused the key (a stick attached, a duplicate, a key
    /// the Practice does not take).
    Session(Refusal),
}

/// The words and the extension as typed of an Electrum key, kept with it
/// and wiped with it (each a [`Text`], which wipes on drop). Not `Clone`
/// and not `Debug`.
pub(crate) struct Kept {
    words: Text,
    extension: Text,
}

impl Kept {
    /// The words, one space between each.
    pub(crate) fn words(&self) -> &str {
        self.words.as_str()
    }

    /// The extension as typed; empty for none.
    pub(crate) fn extension(&self) -> &str {
        self.extension.as_str()
    }
}

/// Costs an HMAC-SHA512 (the seed version). The seed type and the words
/// and extension a vault key record keeps of its Electrum seed
/// (`docs/VAULT.md` §7). The vault's reader took the record only where the
/// words with the extension (or none) stretch to its master seed; `None`
/// for a record with no Electrum words, or words that are no standard or
/// segwit seed.
pub(crate) fn kept_of(r: &faraday_vault::Record) -> Option<(SeedType, Kept)> {
    use faraday_vault::records::field;
    let words = electrum::sentence(r.text(field::KEY_ELECTRUM)?)?;
    let seed_type = electrum::seed_type(words.as_str()).ok()?;
    let extension = crate::texts::wiped(r.text(field::KEY_EXTENSION).unwrap_or(""));
    Some((seed_type, Kept { words, extension }))
}

impl Keys {
    /// A lookup. Whether key `i` is an Electrum key with an extension: a
    /// public fact, as a BIP-39 key's `has_passphrase` is, never the text.
    /// It says whether a save may keep the extension (`docs/KEY-FORMS.md`
    /// §8.4). False for a key of any other form.
    pub fn has_extension(&self, i: usize) -> bool {
        self.electrum_kept(i)
            .is_some_and(|kept| !kept.extension().is_empty())
    }

    /// Costs an HMAC-SHA512 (the seed version), a PBKDF2-HMAC-SHA512 of
    /// [`electrum::ROUNDS`] rounds (the stretch) and what `add_seed` costs.
    /// Loads the key of the Electrum seed whose `words` are on the English
    /// list, with `extension` as typed (it may be empty). Refused
    /// as an Electrum seed when the words are not 12 or 13, or their seed
    /// version is not standard's or segwit's; refused as `add_seed`
    /// refuses otherwise. The key keeps the words, the extension and the
    /// seed type, and has no BIP-39 words.
    pub fn add_electrum(
        &mut self,
        c: &Compute,
        words: &str,
        extension: &str,
        label: &str,
    ) -> Result<Fingerprint, ElectrumError> {
        let count = u8::try_from(words.split_whitespace().count()).unwrap_or(u8::MAX);
        if !electrum::WORD_COUNTS.contains(&count) {
            return Err(ElectrumError::Seed(electrum::Error::NotElectrum));
        }
        let words =
            electrum::sentence(words).ok_or(ElectrumError::Seed(electrum::Error::NotElectrum))?;
        let seed_type = electrum::seed_type(words.as_str()).map_err(ElectrumError::Seed)?;
        let seed = electrum::seed(c, words.as_str(), extension);
        let fp = self
            .add_seed(c, seed.expose(), label)
            .map_err(ElectrumError::Session)?;
        let kept = Kept {
            words,
            extension: crate::texts::wiped(extension),
        };
        self.set_electrum(self.len() - 1, seed_type, kept);
        Ok(fp)
    }

    /// The seed type of key `i`, if it was loaded from an Electrum seed.
    pub fn electrum_type(&self, i: usize) -> Option<SeedType> {
        self.info(i)?.electrum
    }

    /// Key `i`'s Electrum words, lent for a paper form only
    /// ([`Reveal::PaperForm`]); empty for any other reason or a key that
    /// is not an Electrum seed's.
    pub fn electrum_words(&self, i: usize, why: Reveal) -> Revealed<'_> {
        match self.electrum_kept(i) {
            Some(kept) if why == Reveal::PaperForm => Revealed::lent(kept.words.as_str()),
            _ => Revealed::empty(),
        }
    }

    /// Key `i`'s Electrum extension as typed, lent for a paper form only
    /// ([`Reveal::PaperForm`]); empty for any other reason, a key that is
    /// not an Electrum seed's, or no extension.
    pub fn electrum_extension(&self, i: usize, why: Reveal) -> Revealed<'_> {
        match self.electrum_kept(i) {
            Some(kept) if why == Reveal::PaperForm => Revealed::lent(kept.extension.as_str()),
            _ => Revealed::empty(),
        }
    }

    /// A lookup. How many words key `i`'s Electrum seed has, 12 or 13: a
    /// public fact, as a BIP-39 key's word count is. `None` for a key
    /// that is not an Electrum seed's.
    pub fn electrum_word_count(&self, i: usize) -> Option<usize> {
        self.electrum_kept(i)
            .map(|kept| kept.words.as_str().split(' ').count())
    }

    /// Compares a copy of key `i`'s Electrum words, typed back, with the
    /// words the key keeps, both put through Electrum's normalisation
    /// first, so a copy in capitals matches (`docs/KEY-FORMS.md` §8.4):
    /// they match, or the first word that differs, counting from one, as
    /// a BIP-39 copy's is ([`crate::CopyCheck`]). Nothing of the words is
    /// given back. `None` for a key that is not an Electrum seed's.
    pub fn electrum_words_match(&self, i: usize, words: &str) -> Option<crate::CopyCheck> {
        let kept = self.electrum_kept(i)?;
        let kept = electrum::normalize(kept.words.as_str());
        let copy = electrum::normalize(words);
        let a: Vec<&str> = copy.as_str().split(' ').filter(|w| !w.is_empty()).collect();
        let b: Vec<&str> = kept.as_str().split(' ').collect();
        Some(match a.iter().zip(&b).position(|(x, y)| x != y) {
            Some(k) => crate::CopyCheck::WrongWord(k + 1),
            None if a.len() == b.len() => crate::CopyCheck::Matches,
            None => crate::CopyCheck::WrongWord(a.len().min(b.len()) + 1),
        })
    }

    /// Whether a copy of key `i`'s Electrum extension, typed back, is the
    /// one the key keeps: both put through Electrum's normalisation first,
    /// so an extension copied in capitals matches (`docs/KEY-FORMS.md`
    /// §8.4). A key with no extension matches an empty copy. `None` for a
    /// key that is not an Electrum seed's.
    pub fn electrum_extension_matches(&self, i: usize, extension: &str) -> Option<bool> {
        let kept = self.electrum_kept(i)?;
        Some(
            electrum::normalize(kept.extension.as_str()).as_str()
                == electrum::normalize(extension).as_str(),
        )
    }
}
