//! The seed My seed makes my wallet holds (`docs/FLOWS.md`): the words
//! typed or scanned and their BIP-39 passphrase, held for the check alone
//! as the Sweep holds its private key ([`crate::sweep`]): one at most, in
//! a slot of its own beside the session's keys, never one of them, used
//! only through the public reads below, and erased by
//! [`Keys::check_forget`] and with the session's keys. Only
//! [`Keys::check_keep`] and `OpenVaults::check_keep_codex32` make it one
//! of the keys, as Add a key does.
#![cfg_attr(not(test), warn(clippy::disallowed_methods))]

use crate::Refusal;
use faraday_bip::bitcoin::bip32::{DerivationPath, Xpub};
use faraday_bip::keys::{Fingerprint, MasterKey};
use faraday_crypto::work::Compute;
use faraday_text::Text;

use crate::session::Keys;

/// What the check shows of the key held: public values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckFacts {
    /// The key's fingerprint, the passphrase applied.
    pub fingerprint: Fingerprint,
    /// The fingerprint the same words make with no passphrase, when a
    /// passphrase was given.
    pub without: Option<Fingerprint>,
    /// How many words; `None` for a master seed that has no words (a
    /// SLIP-39 or codex32 backup).
    pub words: Option<usize>,
}

/// The key held: its master key, and the words and passphrase it was made
/// of, so that Keep this key can load it.
pub(crate) struct HeldCheck {
    master: std::sync::Arc<MasterKey>,
    /// Empty for a master seed with no words.
    words: Text,
    passphrase: Text,
    /// The master seed the key was made of, for a key with no words;
    /// wiped as it drops.
    seed: Option<zeroize::Zeroizing<Vec<u8>>>,
    /// The codex32 set a master seed was read from and the strings typed,
    /// for Keep this key to keep them with the key, as Add a key does.
    codex32: Option<(faraday_vault::codex32::SetFacts, Vec<Text>)>,
    facts: CheckFacts,
}

/// The check taken out of a store whole, to be kept in another: the key held and what it was
/// read from, moved and never copied. Its fields are private; it is not `Clone` and not `Debug`,
/// and what it holds wipes as it drops (each field is a wiping type). Nothing of the key leaves
/// the crate through it: it only moves between two stores ([`Keys::check_take`],
/// [`Keys::keep_taken`], [`Keys::check_return`]).
pub struct TakenCheck {
    held: Box<HeldCheck>,
}

impl HeldCheck {
    /// What a job that compares reads, for the time it runs: the master
    /// behind the same `Arc`, and a copy of the words, wiped as it drops,
    /// for the key the same words make with no passphrase. No passphrase
    /// comes with it.
    #[expect(
        clippy::disallowed_methods,
        reason = "an Arc count, and the words for the job's time only"
    )]
    pub(crate) fn job_copy(&self) -> HeldCheck {
        HeldCheck {
            master: std::sync::Arc::clone(&self.master),
            words: self.words.clone(),
            passphrase: Text::default(),
            seed: None,
            codex32: None,
            facts: self.facts,
        }
    }
}

impl Keys {
    /// Costs a parse of the words, a PBKDF2 and an elliptic-curve
    /// multiplication, and the same again for the fingerprint without the
    /// passphrase when one is given. The key `words` and `passphrase` make
    /// becomes the key the check holds, in place of any other; refused while
    /// a stick is attached and for words no list reads. In the demo only a
    /// sample key is held.
    pub fn check_read(
        &mut self,
        c: &Compute,
        words: &str,
        passphrase: &str,
    ) -> Result<CheckFacts, Refusal> {
        self.no_stick()?;
        let m = crate::session::parse_words(c, words)?;
        let master = crate::session::mnemonic_master(c, &m, passphrase, self.network())?;
        let fingerprint = master.fingerprint();
        let master = std::sync::Arc::new(master);
        self.allowed(fingerprint)?;
        let without = if passphrase.is_empty() {
            None
        } else {
            crate::identity::fingerprint_of_mnemonic(c, &m, "").ok()
        };
        let facts = CheckFacts {
            fingerprint,
            without,
            words: Some(m.word_count()),
        };
        self.check = Some(HeldCheck {
            master,
            words: crate::texts::normal_words(words),
            passphrase: crate::texts::wiped(passphrase),
            seed: None,
            codex32: None,
            facts,
        });
        Ok(facts)
    }

    /// Costs what `from_seed_bytes` costs. The key the master seed `seed`
    /// makes (a SLIP-39 or codex32 backup: no words, no BIP-39
    /// passphrase) becomes the key the check holds, in place of any other;
    /// the same refusals as `check_read`.
    pub fn check_read_seed(&mut self, c: &Compute, seed: &[u8]) -> Result<CheckFacts, Refusal> {
        self.no_stick()?;
        let master = crate::session::seed_master(c, seed, self.network())?;
        let fingerprint = master.fingerprint();
        self.allowed(fingerprint)?;
        let facts = CheckFacts {
            fingerprint,
            without: None,
            words: None,
        };
        self.check = Some(HeldCheck {
            master: std::sync::Arc::new(master),
            words: Text::default(),
            passphrase: Text::default(),
            seed: Some(crate::texts::wiped_bytes(seed)),
            codex32: None,
            facts,
        });
        Ok(facts)
    }

    /// Costs a codex32 parse and checksum and what `check_read_seed` costs.
    /// The key the codex32 secret `text` carries (BIP 93: a master seed,
    /// no words, no passphrase) becomes the key the check holds, with the
    /// facts of its set (the secret's threshold, identifier and length) so
    /// that a key kept from the check is a codex32 key; the secret itself is
    /// never kept. Refused for a string that does not read, for a share
    /// alone (too few to make a key) and as `check_read_seed` refuses.
    pub fn check_read_codex32(&mut self, c: &Compute, text: &str) -> Result<CheckFacts, Refusal> {
        use faraday_bip::codex32::{Codex32, Error};
        let refused = |e: Error| Refusal::Words(faraday_strings::bip::codex32_error(&e));
        let string = Codex32::parse(text.trim()).map_err(refused)?;
        if !string.is_secret() {
            return Err(refused(Error::WrongShareCount));
        }
        let seed = string.to_seed().map_err(refused)?;
        let facts = self.check_read_seed(c, seed.expose().bytes())?;
        let set = faraday_vault::codex32::SetFacts {
            threshold: string.threshold(),
            identifier: string.identifier(),
            length: u8::try_from(string.encode().as_str().len()).unwrap_or(0),
            unknown: 0,
            strings: vec![(string.share_index(), faraday_vault::codex32::State::Made)],
        };
        self.check_set_codex32(set, &[]);
        Ok(facts)
    }

    /// Costs what `check_read_seed` costs. The key the master seed `seed`
    /// makes, recovered from the strings `typed` of one codex32 set,
    /// becomes the key the check holds, with the facts of the set and the
    /// strings typed, for a key kept from the check to keep them as Add a
    /// key does; the same refusals as `check_read_seed`.
    pub fn check_read_codex32_set(
        &mut self,
        c: &Compute,
        seed: &[u8],
        typed: &[faraday_bip::codex32::Codex32],
    ) -> Result<CheckFacts, Refusal> {
        let facts = self.check_read_seed(c, seed)?;
        if let Some(first) = typed.first() {
            let set = faraday_vault::codex32::SetFacts {
                threshold: first.threshold(),
                identifier: first.identifier(),
                length: u8::try_from(first.encode().as_str().len()).unwrap_or(0),
                unknown: 0,
                strings: typed
                    .iter()
                    .map(|s| (s.share_index(), faraday_vault::codex32::State::Made))
                    .collect(),
            };
            let texts: Vec<Text> = typed
                .iter()
                .map(|s| Text::of(s.encode().as_str()))
                .collect();
            let refs: Vec<&str> = texts.iter().map(Text::as_str).collect();
            self.check_set_codex32(set, &refs);
        }
        Ok(facts)
    }

    /// Costs what `check_read` costs. The words the check holds are read
    /// again with `passphrase` in place of the one given before, so that
    /// the passphrase is taken again without the words coming out; refused
    /// when the check holds none. The check keeps its key when this
    /// refuses.
    #[expect(
        clippy::disallowed_methods,
        reason = "the words held, copied for the read and wiped as the copy drops"
    )]
    pub fn check_reread(&mut self, c: &Compute, passphrase: &str) -> Result<CheckFacts, Refusal> {
        let Some(h) = self.check.as_ref().filter(|h| h.seed.is_none()) else {
            return Err(Refusal::Words(Text::default()));
        };
        let words = h.words.clone();
        self.check_read(c, &words, passphrase)
    }

    /// What the check shows of the key it holds; `None` when it holds none.
    /// A lookup.
    pub fn check_facts(&self) -> Option<CheckFacts> {
        self.check.as_ref().map(|h| h.facts)
    }

    /// Costs a key derivation of at most
    /// [`faraday_bip::keys::MAX_PATH_STEPS`] steps and an elliptic-curve
    /// multiplication. The extended public key at `path` below the key the
    /// check holds; `None` when it holds none or for a longer path.
    pub fn check_xpub_at(&self, c: &Compute, path: &DerivationPath) -> Option<Xpub> {
        if !faraday_bip::origin::derivable(path) {
            return None;
        }
        Some(self.check.as_ref()?.master.derive(c, path).to_xpub(c))
    }

    /// Costs a parse of the words, a PBKDF2, a key derivation of at most
    /// [`faraday_bip::keys::MAX_PATH_STEPS`] steps and an elliptic-curve
    /// multiplication. The extended public key at `path` below what the
    /// words the check holds make with no passphrase; `None` when it holds
    /// none, for a key with no words and for a longer path.
    pub fn check_xpub_without_passphrase_at(
        &self,
        c: &Compute,
        path: &DerivationPath,
    ) -> Option<Xpub> {
        if !faraday_bip::origin::derivable(path) {
            return None;
        }
        let h = self.check.as_ref().filter(|h| h.seed.is_none())?;
        let m = crate::session::parse_words(c, &h.words).ok()?;
        crate::identity::xpub_at(
            c,
            crate::identity::Material::Words(&m),
            "",
            self.network(),
            path,
        )
    }

    /// The codex32 set the check's master seed was read from, with the
    /// strings typed, kept for [`Keys::check_keep`]; wiped with the check.
    /// Nothing while the check holds no key.
    pub fn check_set_codex32(&mut self, facts: faraday_vault::codex32::SetFacts, strings: &[&str]) {
        if let Some(h) = self.check.as_mut() {
            h.codex32 = Some((
                facts,
                strings.iter().map(|s| crate::texts::wiped(s)).collect(),
            ));
        }
    }

    /// The strings typed of the codex32 set the check's key was read from,
    /// parsed, and the fingerprint of the key checked; `None` when the check
    /// holds no codex32 strings.
    pub(crate) fn check_codex32_typed(
        &self,
    ) -> Option<(Vec<faraday_bip::codex32::Codex32>, Fingerprint)> {
        let h = self.check.as_ref()?;
        let (_, strings) = h.codex32.as_ref()?;
        let typed = strings
            .iter()
            .map(|t| faraday_bip::codex32::Codex32::parse(t.as_str()).ok())
            .collect::<Option<Vec<_>>>()?;
        Some((typed, h.facts.fingerprint))
    }

    /// Costs what `add_words_with` costs. The key the check holds becomes
    /// one of the session's keys, as Add a key loads typed words and a
    /// passphrase (the same refusals: a stick attached, not a sample in the
    /// demo, already loaded), labelled `label`. The check's own copy is
    /// erased once it is loaded.
    pub fn check_keep(&mut self, c: &Compute, label: &str) -> Result<Fingerprint, Refusal> {
        let Some(mut h) = self.check.take() else {
            return Err(Refusal::Words(Text::default()));
        };
        let fp = match &h.seed {
            Some(seed) => self.add_seed(c, seed, label),
            None => self.add_words_with(c, &h.words, &h.passphrase, label, None),
        };
        if let Ok(fp) = &fp
            && let Some((facts, strings)) = h.codex32.take()
            && let Some(i) = self.position(*fp)
        {
            let refs: Vec<&str> = strings.iter().map(|t| t.as_str()).collect();
            self.set_codex32(i, Some(facts));
            self.keep_codex32(c, i, &refs);
        }
        if fp.is_err() {
            self.check = Some(h);
        }
        fp
    }

    /// The check leaves this store as one value and nothing stays: `None` while it holds no
    /// check. The flow that read it gives it up to keep it in the session's store
    /// ([`Keys::keep_taken`]).
    pub fn check_take(&mut self) -> Option<TakenCheck> {
        self.check.take().map(|held| TakenCheck {
            held: Box::new(held),
        })
    }

    /// A check a refused [`Keys::keep_taken`] gave back is held again, as it was; any check held
    /// is replaced.
    pub fn check_return(&mut self, taken: TakenCheck) {
        self.check = Some(*taken.held);
    }

    /// Costs what `check_keep` costs (`add_words_with`, or for a codex32 set finished with an
    /// open vault's strings what `OpenVaults::codex32_with_typed` costs). The key `taken` holds
    /// becomes one of this store's keys exactly as [`Keys::check_keep`] loads it: Add a key's
    /// refusals (a stick attached, a sample in the demo, already loaded) and, for a codex32 set
    /// finished with the open vaults' strings, the refusal of a set whose seed is not the key
    /// checked. Refused, the check comes back whole with the refusal; kept, it is consumed.
    pub fn keep_taken(
        &mut self,
        c: &Compute,
        taken: TakenCheck,
        label: &str,
        vaults: &crate::vault::OpenVaults,
    ) -> Result<Fingerprint, (Refusal, Option<TakenCheck>)> {
        // The store's own check slot holds it for this call alone, so that the same paths run
        // as `main`'s; it is empty here and left empty.
        let prior = self.check.replace(*taken.held);
        let r = match vaults.check_keep_codex32(c, self, label) {
            Some(r) => r,
            None => self.check_keep(c, label),
        };
        let back = self.check.take();
        self.check = prior;
        // A refusal always leaves the check in the slot, so it comes back with the refusal.
        r.map_err(|e| {
            (
                e,
                back.map(|held| TakenCheck {
                    held: Box::new(held),
                }),
            )
        })
    }

    /// A store holding, for a job that compares public keys with a seed's, only the check
    /// `taken` holds, moved in whole: nothing is copied. [`Keys::check_take`] gives it back after
    /// the job. Nothing of the key leaves the crate.
    pub fn compare_view_taken(taken: TakenCheck, network: faraday_bip::keys::Network) -> Keys {
        // It only holds the check moved in: it is told nothing, so it admits nothing.
        let mut view = Keys::on(network, false);
        view.check = Some(*taken.held);
        view
    }

    /// The key the check holds is erased: the check is done or left.
    pub fn check_forget(&mut self) {
        self.check = None;
    }
}
