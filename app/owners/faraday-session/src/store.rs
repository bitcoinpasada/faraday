//! The key store, the handles over it and the keys held for their backup.

use faraday_bip::codex32::Codex32;
use faraday_bip::keys::{Fingerprint, Network};
use faraday_bip::slip39::Share;
use faraday_crypto::work::Compute;
use faraday_kernel::PracticeSamples;
use faraday_kernel::session::{KeyInput, KeyView, Mark, WaitingItem};
use faraday_kernel::{AtLock, Carried, KeyId};
use faraday_keys::{Keys, Refusal, codex32_seed, slip39_seed};
use faraday_text::{Text, secret::SecretText};
use faraday_vault::codex32::SetFacts;

use crate::holds::Holds;

/// The keys here, and each open vault with its count of edits: what the holds the vaults ask for
/// were worked out from.
type ReadAt = (Vec<KeyId>, Vec<(faraday_keys::vault::VaultId, u64)>);

/// A handle and the key it stands for: all 32 bytes of what tells the key from another, so a
/// handle never reaches another key, and never an index that a removal moves.
struct Slot {
    id: KeyId,
    record: faraday_keys::KeyId,
}

/// The keys the session holds. A key made in the session is held until its backup is done:
/// `holds` is what `main`'s `held_keys_now` worked out, by the key's identity and never by a secret.
pub(crate) struct Store {
    keys: Keys,
    slots: Vec<Slot>,
    /// The next handle's number; never goes back within a build of the scope.
    next: u32,
    /// The keys held for their backup, by the key's identity and not by its handle: removing a
    /// key does not release it, and the key typed in again is held again.
    holds: Holds,
    /// The keys and the open vaults `holds` was last worked out from.
    read_at: Option<ReadAt>,
    /// What waits in the session: the held keys that are here, in the order they were added.
    waiting: Vec<WaitingItem>,
    /// What each key loaded from a corrected codex32 string carries, by fingerprint
    /// (`docs/CODEX32.md` §8.4). Never taken away while the session lasts, a key removed and
    /// loaded again included.
    marks: Vec<(faraday_bip::keys::Fingerprint, Mark)>,
}

impl Store {
    pub(crate) fn new(network: Network) -> Store {
        Store {
            // Told the self-test's answer at the session's start and before every message
            // (`set_self_test`); until then it admits no key.
            keys: Keys::on(network, false),
            slots: Vec::new(),
            next: 0,
            holds: Holds::default(),
            read_at: None,
            waiting: Vec::new(),
            marks: Vec::new(),
        }
    }

    pub(crate) fn keys(&self) -> &Keys {
        &self.keys
    }

    pub(crate) fn keys_mut(&mut self) -> &mut Keys {
        &mut self.keys
    }

    pub(crate) fn waiting(&self) -> &[WaitingItem] {
        &self.waiting
    }

    /// The keys follow the sticks: no key is added while one is attached
    /// (`docs/SECURITY-MODEL.md`).
    /// The keys follow the self-test: no key is added before it has passed.
    pub(crate) fn set_self_test(&mut self, passed: bool) {
        self.keys.set_self_test_passed(passed);
    }

    pub(crate) fn set_stick(&mut self, noun: Option<&'static str>) {
        self.keys.set_stick_attached(noun);
    }

    /// Whether key `id` is held for its backup. A held key signs nothing and receives nothing:
    /// the signing and the receiving of the wallets ask this before they go on.
    pub(crate) fn is_held(&self, id: KeyId) -> bool {
        self.waiting
            .iter()
            .any(|w| matches!(w, WaitingItem::Held(held) if *held == id))
    }

    /// The fingerprints of the keys held for their backup, in the order they were added
    /// (`main`'s `Session::waiting`).
    pub(crate) fn held_fingerprints(&self) -> Vec<faraday_bip::keys::Fingerprint> {
        self.slots
            .iter()
            .filter(|s| self.holds.is_held(s.record))
            .filter_map(|s| self.keys.info(self.keys.place_of(s.record)?))
            .map(|info| info.fingerprint)
            .collect()
    }

    /// What a lock leaves the next scope of the holds: every key held, here or not, and which
    /// keys have a copy.
    pub(crate) fn carry(&mut self, into: &mut Carried) {
        self.holds.carry(into);
    }

    /// The holds the last scope left: a key typed in again with one of these identities is held
    /// again.
    pub(crate) fn restore(&mut self, carried: &mut Carried) {
        self.holds.restore(carried);
        self.sync();
    }

    /// Whether any key is held.
    pub(crate) fn any_held(&self) -> bool {
        self.holds.any()
    }

    /// Whether key `id` is held and a copy of it in a vault should say so: not while a backup
    /// flow keeps the hold.
    pub(crate) fn hold_is_stored(&self, id: KeyId) -> bool {
        self.record_of(id).is_some_and(|k| self.holds.is_stored(k))
    }

    /// What is known of the backup of the key with this identity, here or not.
    pub(crate) fn hold_of(&self, key: faraday_keys::KeyId) -> faraday_kernel::session::HoldOf {
        faraday_kernel::session::HoldOf {
            made_here: self.holds.is_made_here(key),
            copied: self.holds.is_copied(key),
        }
    }

    /// Costs what `Holds::read` costs when the keys here or an open vault changed, else a
    /// comparison. The holds the open vaults' records ask for, worked out again: the keys here
    /// that begin to be held by it, and those that end. What a vault that closed held stays held.
    pub(crate) fn read_vaults(
        &mut self,
        c: &Compute,
        vaults: &faraday_keys::vault::OpenVaults,
    ) -> (Vec<KeyId>, Vec<KeyId>) {
        let at: ReadAt = (
            self.slots.iter().map(|s| s.id).collect(),
            vaults.ids().map(|v| (v, vaults.version(v))).collect(),
        );
        if self.read_at.as_ref() == Some(&at) {
            return (Vec::new(), Vec::new());
        }
        let before = self.held_here();
        let closed = self
            .read_at
            .as_ref()
            .is_some_and(|(_, was)| was.iter().any(|(v, _)| !at.1.iter().any(|(n, _)| n == v)));
        if closed {
            self.holds.fold();
        }
        self.holds.read(c, &self.keys, vaults);
        self.read_at = Some(at);
        self.sync();
        let after = self.held_here();
        let not_in =
            |of: &[KeyId], all: &[KeyId]| of.iter().copied().filter(|k| !all.contains(k)).collect();
        (not_in(&after, &before), not_in(&before, &after))
    }

    /// The keys here that are held.
    fn held_here(&self) -> Vec<KeyId> {
        self.slots
            .iter()
            .filter(|s| self.holds.is_held(s.record))
            .map(|s| s.id)
            .collect()
    }

    /// The identity of key `id`.
    fn record_of(&self, id: KeyId) -> Option<faraday_keys::KeyId> {
        self.slots.iter().find(|s| s.id == id).map(|s| s.record)
    }

    /// `waiting` worked out again from the slots and the holds.
    fn sync(&mut self) {
        self.waiting = self
            .slots
            .iter()
            .filter(|s| self.holds.is_held(s.record))
            .map(|s| WaitingItem::Held(s.id))
            .collect();
    }

    /// Practice: the store takes only the published samples the product gave (03 §11, A33). A
    /// Practice given none takes no key at all: the boundary fails closed.
    pub(crate) fn practice(&mut self, samples: Option<&PracticeSamples>) {
        let Some(samples) = samples else {
            self.keys.set_demo(&[], &[], &[]);
            return;
        };
        let handouts: Vec<faraday_keys::Handout> = samples
            .handouts
            .iter()
            .map(|h| faraday_keys::Handout {
                name: h.name,
                words: h.words,
                plain: faraday_bip::keys::Fingerprint(h.plain),
                with_passphrase: faraday_bip::keys::Fingerprint(h.with_passphrase),
            })
            .collect();
        let public: Vec<faraday_bip::keys::Fingerprint> = samples
            .public
            .iter()
            .map(|f| faraday_bip::keys::Fingerprint(*f))
            .collect();
        self.keys.set_demo(&handouts, &public, samples.nodes);
    }

    /// Every key held, in the order it came, with what the key store knows of it.
    pub(crate) fn infos(&self) -> impl Iterator<Item = (KeyId, &faraday_keys::KeyInfo)> {
        self.slots
            .iter()
            .filter_map(|s| Some((s.id, self.keys.info(self.keys.place_of(s.record)?)?)))
    }

    /// The handle of the key the Published words caution waits on, if one does.
    pub(crate) fn published_pending(&self) -> Option<KeyId> {
        let fp = self.keys.published_pending()?;
        self.infos()
            .find(|(_, info)| info.fingerprint == fp)
            .map(|(id, _)| id)
    }

    /// Key `id` is kept for testing: the caution does not come again for it. Whether it is here.
    pub(crate) fn keep_published(&mut self, id: KeyId) -> bool {
        let Some(fp) = self.view(id).map(|v| v.fingerprint) else {
            return false;
        };
        self.keys.keep_published(fp);
        true
    }

    /// The place of key `id` in the key store.
    pub(crate) fn place(&self, id: KeyId) -> Option<usize> {
        let slot = self.slots.iter().find(|s| s.id == id)?;
        self.keys.place_of(slot.record)
    }

    pub(crate) fn view(&self, id: KeyId) -> Option<KeyView<'_>> {
        let slot = self.slots.iter().find(|s| s.id == id)?;
        let info = self.keys.info(self.keys.place_of(slot.record)?)?;
        Some(KeyView {
            fingerprint: info.fingerprint,
            name: &info.label,
            held: self.is_held(id),
            sample: self.keys.is_sample(info.fingerprint),
            made_online: self.keys.made_online(info.fingerprint),
        })
    }

    /// Costs what the key's own `add_*` costs. The key as it comes in, under a handle. What
    /// `Keys` refuses it refuses (a stick attached, a key the demo does not take, a duplicate),
    /// and a passphrase goes only with words (an Electrum seed's is its extension): anything else
    /// with one is refused, never added without it.
    pub(crate) fn add(
        &mut self,
        c: &Compute,
        key: KeyInput,
        passphrase: Option<SecretText>,
        vaults: &faraday_keys::vault::OpenVaults,
    ) -> Result<KeyId, Refusal> {
        let fp = match key {
            KeyInput::Words(words) => {
                let pass = passphrase.as_ref().map_or("", |p| p.as_str());
                self.keys
                    .add_words_with(c, words.as_str(), pass, "", None)?
            }
            KeyInput::Seed(seed) => {
                only_with_words(passphrase.as_ref())?;
                self.keys.add_seed(c, seed.expose(), "")?
            }
            KeyInput::Xprv(text) => {
                only_with_words(passphrase.as_ref())?;
                match self.keys.add_xprv(c, text.as_str(), "") {
                    Ok(fp) => fp,
                    Err(faraday_keys::xprv::XprvError::Session(refusal)) => return Err(refusal),
                    Err(faraday_keys::xprv::XprvError::Read(refusal)) => {
                        return Err(Refusal::Words(crate::xprv_words::xprv_refusal(&refusal)));
                    }
                }
            }
            KeyInput::Electrum(words) => {
                let extension = passphrase.as_ref().map_or("", |p| p.as_str());
                match self.keys.add_electrum(c, words.as_str(), extension, "") {
                    Ok(fp) => fp,
                    Err(faraday_keys::electrum::ElectrumError::Session(refusal)) => {
                        return Err(refusal);
                    }
                    Err(faraday_keys::electrum::ElectrumError::Seed(e)) => {
                        return Err(Refusal::Words(crate::xprv_words::electrum_refusal(e)));
                    }
                }
            }
            KeyInput::Shares(shares) => self.add_shares(c, &shares, passphrase.as_ref(), vaults)?,
            KeyInput::Codex32(key) => {
                only_with_words(passphrase.as_ref())?;
                self.keys.add_codex32_key(c, key, "")?
            }
            KeyInput::Corrected(key, mark) => {
                let id = self.add(c, *key, passphrase, vaults)?;
                self.note_mark(id, mark);
                return Ok(id);
            }
        };
        self.enroll(fp)
    }

    /// The key of `id` carries `mark` from now on: never taken away, and a stronger one replaces a
    /// weaker.
    fn note_mark(&mut self, id: KeyId, mark: Mark) {
        let Some(fp) = self.view(id).map(|k| k.fingerprint) else {
            return;
        };
        match self.marks.iter_mut().find(|(f, _)| *f == fp) {
            Some((_, m)) => *m = (*m).max(mark),
            None => self.marks.push((fp, mark)),
        }
    }

    /// What the key of `fp` carries, if a string of it was corrected. A lookup.
    pub(crate) fn mark_of(&self, fp: faraday_bip::keys::Fingerprint) -> Option<Mark> {
        self.marks.iter().find(|(f, _)| *f == fp).map(|&(_, m)| m)
    }

    /// Costs what `Keys::add_with_suffix` costs. The held key `key`'s words again under its own
    /// passphrase and `suffix`, under a handle; refused as `add` refuses, and for a key not
    /// loaded or with no words. The suffix wipes as it drops.
    pub(crate) fn add_found(
        &mut self,
        c: &Compute,
        key: KeyId,
        suffix: SecretText,
        label: &str,
    ) -> Result<KeyId, Refusal> {
        let place = self.place(key).ok_or_else(|| Refusal::Words(Text::new()))?;
        let fp = self.keys.add_with_suffix(c, place, suffix, label)?;
        self.enroll(fp)
    }

    /// Costs what `Keys::add_bip85_child` costs. The BIP-85 words child at `index` of the held
    /// key with fingerprint `parent`, under a handle; refused as `add` refuses, and for a key not
    /// loaded. The words are worked out and dropped inside `faraday-keys`.
    pub(crate) fn add_child(
        &mut self,
        c: &Compute,
        parent: faraday_bip::keys::Fingerprint,
        words: usize,
        index: u32,
        record: bool,
    ) -> Result<KeyId, Refusal> {
        let place = self
            .keys
            .position_of(parent.0)
            .ok_or_else(|| Refusal::Words(Text::new()))?;
        let fp = self.keys.add_bip85_child(c, place, words, index, record)?;
        self.enroll(fp)
    }

    /// The handle of the key `fp` just added to the key store.
    fn enroll(&mut self, fp: faraday_bip::keys::Fingerprint) -> Result<KeyId, Refusal> {
        let record = self
            .keys
            .find(fp)
            .map(|info| info.id)
            .ok_or_else(|| Refusal::Words(Text::new()))?;
        let id = KeyId::minted(self.next);
        self.next = self.next.saturating_add(1);
        self.slots.push(Slot { id, record });
        self.sync();
        Ok(id)
    }

    /// Costs what `Keys::keep_taken` costs. The check a flow's store gave up, kept as Add a key
    /// loads typed words (and, for a codex32 set finished with an open vault's strings, as
    /// `main`'s `check_keep_codex32` did), under a handle. Refused, the check comes back.
    pub(crate) fn keep_check(
        &mut self,
        c: &Compute,
        keep: faraday_kernel::session::KeepCheck,
        vaults: &faraday_keys::vault::OpenVaults,
    ) -> Result<KeyId, faraday_kernel::session::NotKept> {
        use faraday_kernel::session::NotKept;
        let fp = self
            .keys
            .keep_taken(c, keep.taken, "", vaults)
            .map_err(|(why, check)| NotKept { why, check })?;
        let Some(record) = self.keys.find(fp).map(|info| info.id) else {
            return Err(NotKept {
                why: Refusal::Words(Text::new()),
                check: None,
            });
        };
        let id = KeyId::minted(self.next);
        self.next = self.next.saturating_add(1);
        self.slots.push(Slot { id, record });
        self.sync();
        if let Some(mark) = keep.mark {
            self.note_mark(id, mark);
        }
        Ok(id)
    }

    /// Costs what `Keys::adopt_loaded_derived` costs. The keys a vault's load job worked out
    /// (`AddLoaded`), each under a handle: the handles of those that joined, and why the others
    /// were left out. A load worked out on another network than the session's adds none and says
    /// so, as `main`'s did (fix 6004da064); a key the store refuses (a stick attached, not one of
    /// the demo's, already held) is left out.
    pub(crate) fn add_loaded(
        &mut self,
        c: &Compute,
        loaded: faraday_keys::job::KeysLoaded,
    ) -> (Vec<KeyId>, Vec<Refusal>) {
        if loaded.network() != self.keys.network() {
            let refusal = Refusal::Network {
                offered: loaded.network(),
                loaded: self.keys.network(),
            };
            return (Vec::new(), vec![refusal]);
        }
        let (fingerprints, _derived, refused) = self.keys.adopt_loaded_derived(c, loaded);
        let mut ids = Vec::with_capacity(fingerprints.len());
        for fp in fingerprints {
            let Some(record) = self.keys.find(fp).map(|info| info.id) else {
                continue;
            };
            let id = KeyId::minted(self.next);
            self.next = self.next.saturating_add(1);
            self.slots.push(Slot { id, record });
            ids.push(id);
        }
        self.sync();
        (ids, refused)
    }

    /// Costs what `add_seed` costs and a recovery of the shares. The key the strings or the
    /// words make: SLIP-39 shares with their passphrase, codex32 strings with none. A codex32
    /// key keeps the plain facts of its set and the strings typed, as `main`'s did.
    fn add_shares(
        &mut self,
        c: &Compute,
        shares: &[SecretText],
        passphrase: Option<&SecretText>,
        vaults: &faraday_keys::vault::OpenVaults,
    ) -> Result<faraday_bip::keys::Fingerprint, Refusal> {
        let words = |e: Text| Refusal::Words(e);
        let codex = shares.first().is_some_and(|s| {
            faraday_text::Text::ascii_lowercase(s.as_str().trim()).starts_with("ms1")
        });
        if !codex {
            let mut parsed = Vec::with_capacity(shares.len());
            for share in shares {
                parsed.push(
                    Share::parse(share.as_str())
                        .map_err(|e| words(faraday_strings::bip::slip39_error(&e)))?,
                );
            }
            let pass = passphrase.map_or("", |p| p.as_str());
            let seed = slip39_seed(c, &parsed, pass.as_bytes())
                .map_err(|e| words(faraday_strings::bip::slip39_error(&e)))?;
            return self.keys.add_seed(c, &seed, "");
        }
        only_with_words(passphrase)?;
        let strings = |e: faraday_bip::codex32::Error| {
            words(Text::fill(
                faraday_strings::EN.forms_the_strings_do,
                &[&faraday_strings::bip::codex32_error(&e)],
            ))
        };
        let mut typed: Vec<Codex32> = Vec::with_capacity(shares.len());
        for share in shares {
            typed.push(Codex32::parse(share.as_str().trim()).map_err(strings)?);
        }
        typed = one_set(typed)?;
        // The open vaults' strings of the set join those typed where those typed are fewer than k
        // (`docs/CODEX32.md` §9.5): once the two make k, the key loads with its set's facts and
        // strings. `None` while the vaults' strings do not make up k.
        if let Some(loaded) = vaults.codex32_with_typed(c, &mut self.keys, &typed, "") {
            return loaded;
        }
        let seed = codex32_seed(&typed).map_err(strings)?;
        let fp = self.keys.add_seed(c, &seed, "")?;
        let texts: Vec<Text> = typed
            .iter()
            .map(|s| Text::of(s.encode().as_str()))
            .collect();
        let refs: Vec<&str> = texts.iter().map(Text::as_str).collect();
        if let Some(i) = self.keys.position(fp) {
            self.keys.set_codex32(i, set_facts(&typed));
            self.keys.keep_codex32(c, i, &refs);
        }
        Ok(fp)
    }

    /// The handle of the key held with this fingerprint.
    pub(crate) fn id_of(&self, fp: faraday_bip::keys::Fingerprint) -> Option<KeyId> {
        let record = self.keys.find(fp)?.id;
        self.slots.iter().find(|s| s.record == record).map(|s| s.id)
    }

    /// Key `id` goes. Its hold stays with the key's identity: the key typed in again is held
    /// again. Whether it was here.
    pub(crate) fn remove(&mut self, id: KeyId) -> bool {
        let Some(at) = self.slots.iter().position(|s| s.id == id) else {
            return false;
        };
        let slot = self.slots.remove(at);
        if let Some(place) = self.keys.place_of(slot.record) {
            self.keys.remove(place);
        }
        self.sync();
        true
    }

    /// Every key goes, the holds stay; the handles that were.
    pub(crate) fn remove_all(&mut self) -> Vec<KeyId> {
        self.keys.remove_all();
        let gone = self.slots.drain(..).map(|s| s.id).collect();
        self.sync();
        gone
    }

    /// Key `id` is held for its backup, if it is here and not held already. Whether it began to
    /// be held now.
    pub(crate) fn hold(&mut self, id: KeyId) -> bool {
        let Some(record) = self.record_of(id) else {
            return false;
        };
        let new = !self.holds.is_held(record);
        self.holds.hold(record);
        self.sync();
        new
    }

    /// The hold of key `id` is a backup flow's from here, until it releases it. Whether the vaults
    /// are to say no more that it waits: it was held, or its copy is written.
    pub(crate) fn hold_to_flow(&mut self, id: KeyId) -> bool {
        let Some((record, fingerprint)) = self
            .record_of(id)
            .and_then(|r| Some((r, self.keys.all().find(|k| k.id == r)?.fingerprint)))
        else {
            return false;
        };
        self.holds.keep_by_flow(record, fingerprint);
        self.sync();
        self.is_held(id) || self.holds.is_copied(record)
    }

    /// The backup that kept the keys of `fingerprints` is written: those holds end, the keys not
    /// here among them.
    pub(crate) fn release_away(&mut self, fingerprints: &[Fingerprint]) {
        self.holds.release_flow(fingerprints);
        self.sync();
    }

    /// Costs what `Keys::with_same_words` costs. Key `id`'s backup is done: it is not held any
    /// more, nor is the key of its words alone, which the same copy covers; another passphrase of
    /// them is. The keys here that were held and are not.
    pub(crate) fn release(&mut self, c: &Compute, id: KeyId) -> Vec<KeyId> {
        let Some(record) = self.record_of(id) else {
            return Vec::new();
        };
        let bare: Vec<faraday_keys::KeyId> = self
            .keys
            .place_of(record)
            .map(|at| self.keys.with_same_words(c, at))
            .unwrap_or_default()
            .into_iter()
            .filter_map(|at| self.keys.info(at))
            .filter(|info| !info.has_passphrase && info.id != record)
            .map(|info| info.id)
            .collect();
        let before = self.held_here();
        self.holds.release(record, &bare);
        self.sync();
        before.into_iter().filter(|k| !self.is_held(*k)).collect()
    }
}

/// The strings of one set, one for each index: a string whose identifier differs from the
/// first one's is of another seed, and a different string at an index already given clashes,
/// both refused as `main` refused them as each was added (`add_codex32`); the same string again
/// is dropped.
fn one_set(typed: Vec<Codex32>) -> Result<Vec<Codex32>, Refusal> {
    let mut kept: Vec<Codex32> = Vec::with_capacity(typed.len());
    for string in typed {
        if let Some(first) = kept.first()
            && first.identifier() != string.identifier()
        {
            return Err(Refusal::Words(Text::of(
                faraday_strings::EN.forms_other_seed_string,
            )));
        }
        match kept
            .iter()
            .find(|k| k.share_index() == string.share_index())
        {
            Some(same) if same.encode().as_str() == string.encode().as_str() => {}
            Some(_) => {
                return Err(Refusal::Words(Text::of(
                    faraday_strings::EN.forms_string_clash,
                )));
            }
            None => kept.push(string),
        }
    }
    Ok(kept)
}

/// The plain facts of the set the codex32 strings `typed` are of, for the key they load: k, the
/// identifier, the length and each index typed (`main`'s `forms::set_facts`).
fn set_facts(typed: &[Codex32]) -> Option<SetFacts> {
    let first = typed.first()?;
    Some(SetFacts {
        threshold: first.threshold(),
        identifier: first.identifier(),
        length: u8::try_from(first.encode().as_str().len()).unwrap_or(0),
        unknown: 0,
        strings: typed
            .iter()
            .map(|s| (s.share_index(), faraday_vault::codex32::State::Made))
            .collect(),
    })
}

/// A passphrase belongs to words (BIP 39) and to SLIP-39 shares: a master seed, an extended
/// private key and codex32 strings take none, and a key is never added with it left out unasked.
fn only_with_words(passphrase: Option<&SecretText>) -> Result<(), Refusal> {
    match passphrase {
        Some(_) => Err(Refusal::Words(Text::new())),
        None => Ok(()),
    }
}

impl AtLock for Store {
    // No passphrase field.
    fn stick_arrived(&mut self) {}

    fn holds(&self) -> faraday_kernel::Holds {
        faraday_kernel::Holds {
            kept: self.keys.holds_secret(),
            typed: false,
            session: self.any_held(),
            // `main` asks first at a lock only for what a lock loses of the flows and the
            // vaults; a held key alone does not (its hold is the backup flow's).
            asks_first: faraday_kernel::Losses::NONE,
            holds_idle_off: false,
        }
    }

    /// Nothing is on show here: the screens that show a key are the features'.
    fn hide(&mut self) {}

    fn at_lock(&mut self) {
        self.keys.clear();
        self.slots.clear();
        self.holds = Holds::default();
        self.read_at = None;
        self.waiting.clear();
        self.marks.clear();
    }
}
