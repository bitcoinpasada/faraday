//! Which keys are held for their backup (`main`'s `held.rs`): the session's own holds, those a
//! wallet's backup flow keeps until its sticks are written, those an open vault's record names,
//! and which keys have a copy written since the app started. Told apart by a key's identity, all
//! 32 bytes, never by a secret.

use faraday_bip::keys::Fingerprint;
use faraday_crypto::work::Compute;
use faraday_kernel::{Carried, CarryName, CarryValue, Public};
use faraday_keys::vault::OpenVaults;
use faraday_keys::{KeyId, Keys};
use faraday_port::bytes::Bytes;
use faraday_text::text;
use faraday_vault::records::{self, field, kind};

/// A key held for its backup.
#[derive(Public, Copy, PartialEq, Eq)]
pub(crate) struct HeldKey {
    /// The key's identity: a hash of public values, never a secret.
    pub(crate) id: [u8; 32],
    /// The key's fingerprint where a wallet's backup flow keeps the hold until its last stick is
    /// written, as the flow knows its keys by it and the key may not be here then: a vault's copy
    /// of the key does not say that it is held.
    pub(crate) by_flow: Option<Fingerprint>,
}

/// The keys held for their backup, as one lock leaves them to the next scope: each key's
/// identity, one line of hex apiece after a version line, with `flow` and the key's fingerprint
/// after it where a backup flow keeps the hold. The backup flows' own subjects (a GPG fingerprint, a Secure Boot owner
/// field, a wallet checksum) are not session keys and stay in `backup_flow.kept`. A change of
/// mode the person chose keeps none, as on `main`.
#[derive(Public, Default)]
pub(crate) struct HeldKeys(pub(crate) Vec<HeldKey>);

/// The entry's first line: its version. Not a hold (it is not 64 hex digits), so a reader of
/// another version still reads the holds.
const VERSION: &str = "held-keys 1";
/// The most holds one entry carries: far beyond the keys a session holds.
const MAX_HELD: usize = 1024;
/// What follows a hold a backup flow keeps.
const BY_FLOW: &str = "flow";

pub(crate) const HELD_KEYS: CarryName = CarryName::new("session.held-keys", true);

impl CarryValue for HeldKeys {
    fn encode(&self) -> Bytes {
        let mut out = String::from(VERSION); // public text: the held keys' ids
        out.push('\n');
        for held in self.0.iter().take(MAX_HELD) {
            out.push_str(faraday_crypto::hex::encode_string(&held.id).as_str());
            if let Some(fingerprint) = held.by_flow {
                out.push_str(&text!(" {} {}", BY_FLOW, fingerprint));
            }
            out.push('\n');
        }
        Bytes::new(out.into_bytes())
    }

    /// Line by line, as `main` read its gate: a line that does not begin with 64 hex digits (a bad
    /// byte, the version line of another version) costs only itself, and every other hold is kept.
    /// An entry of an unknown version is therefore read, not dropped, because dropping it would
    /// release every hold it carries. What follows the digits and is not known leaves an ordinary
    /// hold, the one a vault's copy says. The first `MAX_HELD` distinct identities are kept.
    fn decode(bytes: &[u8]) -> Option<Self> {
        let mut seen = std::collections::HashSet::new();
        let mut held = Vec::new();
        for line in bytes.split(|b| *b == b'\n') {
            if held.len() >= MAX_HELD {
                break;
            }
            let (id, rest) = match line.iter().position(|b| *b == b' ') {
                Some(at) => (&line[..at], &line[at + 1..]),
                None => (line, &[][..]),
            };
            let Some(id) = core::str::from_utf8(id)
                .ok()
                .and_then(faraday_crypto::hex::decode_exact::<32>)
            else {
                continue;
            };
            if seen.insert(id) {
                held.push(HeldKey {
                    id,
                    by_flow: flow_of(rest),
                });
            }
        }
        Some(HeldKeys(held))
    }
}

/// The fingerprint of a hold's line that says a flow keeps it.
fn flow_of(rest: &[u8]) -> Option<Fingerprint> {
    let rest = core::str::from_utf8(rest).ok()?;
    let fingerprint = rest.strip_prefix(BY_FLOW)?.strip_prefix(' ')?;
    faraday_crypto::hex::decode_exact::<4>(fingerprint).map(Fingerprint)
}

/// The keys whose copy was written since the app started, by identity: a vault's record that says
/// its key's backup is pending holds none of them, as that mark may be kept for another key of its
/// words. An entry that does not read leaves those keys held.
#[derive(Public, CarryValue)]
struct Copied(Vec<[u8; 32]>);

pub(crate) const COPIED: CarryName = CarryName::new("session.copied-keys", false);

/// The holds of a session.
#[derive(Default)]
pub(crate) struct Holds {
    /// The keys held by the session itself, or by a flow. Removing a key does not release it: the
    /// key typed in again is held again.
    own: Vec<HeldKey>,
    /// The keys whose copy was written since the app started.
    copied: Vec<KeyId>,
    /// The session's keys an open vault says wait for their backup, worked out from the open
    /// vaults and the keys here ([`Holds::read`]).
    marked: Vec<KeyId>,
}

impl Holds {
    fn own(&self, key: KeyId) -> Option<&HeldKey> {
        self.own.iter().find(|h| h.id == key.0)
    }

    /// Whether key `key` is held: it signs nothing and receives nothing.
    pub(crate) fn is_held(&self, key: KeyId) -> bool {
        self.own(key).is_some() || (self.marked.contains(&key) && !self.copied.contains(&key))
    }

    /// Whether key `key` is held and a copy of it should say so: the hold a flow keeps is in its
    /// own state, not in the copies on the sticks (`main`'s `key_held_stored`).
    pub(crate) fn is_stored(&self, key: KeyId) -> bool {
        self.is_held(key) && !self.own(key).is_some_and(|h| h.by_flow.is_some())
    }

    /// Whether key `key` waits for its backup and no flow keeps the hold, the marks of the vaults
    /// open now left out.
    pub(crate) fn is_made_here(&self, key: KeyId) -> bool {
        self.own(key).is_some_and(|h| h.by_flow.is_none())
    }

    /// Whether a copy of key `key` was written since the app started, and nothing holds it.
    pub(crate) fn is_copied(&self, key: KeyId) -> bool {
        self.copied.contains(&key) && self.own(key).is_none()
    }

    /// Whether the session keeps a hold of its own, here or not.
    pub(crate) fn any(&self) -> bool {
        !self.own.is_empty() || self.marked.iter().any(|k| !self.copied.contains(k))
    }

    /// Key `key` was made here: held until its backup is done, whatever was written of it before.
    pub(crate) fn hold(&mut self, key: KeyId) {
        self.copied.retain(|k| *k != key);
        if self.own(key).is_none() {
            self.own.push(HeldKey {
                id: key.0,
                by_flow: None,
            });
        }
    }

    /// The hold of key `key`, of this fingerprint, moves to a backup flow, which keeps it until its
    /// last stick is written; nothing where the key is not held.
    pub(crate) fn keep_by_flow(&mut self, key: KeyId, fingerprint: Fingerprint) {
        if !self.is_held(key) {
            return;
        }
        match self.own.iter_mut().find(|h| h.id == key.0) {
            Some(held) => held.by_flow = Some(fingerprint),
            None => self.own.push(HeldKey {
                id: key.0,
                by_flow: Some(fingerprint),
            }),
        }
    }

    /// A copy of key `key` is written, and with it one of `bare`, the keys of its words that have
    /// no passphrase: neither is held any more, but one of `bare` a flow keeps waits for that flow.
    pub(crate) fn release(&mut self, key: KeyId, bare: &[KeyId]) {
        self.own.retain(|h| {
            h.id != key.0 && (h.by_flow.is_some() || !bare.iter().any(|b| b.0 == h.id))
        });
        for k in core::iter::once(&key).chain(bare) {
            if !self.copied.contains(k) {
                self.copied.push(*k);
            }
        }
    }

    /// The flow that kept the holds of the keys with these fingerprints has written every stick:
    /// each has its copy, its key here or not. A hold no flow keeps stays.
    pub(crate) fn release_flow(&mut self, fingerprints: &[Fingerprint]) {
        let ended = |h: &HeldKey| h.by_flow.is_some_and(|fp| fingerprints.contains(&fp));
        for held in self.own.extract_if(.., |h| ended(h)) {
            let key = KeyId(held.id);
            if !self.copied.contains(&key) {
                self.copied.push(key);
            }
        }
    }

    /// What the open vaults say is held becomes the session's own hold, as a vault that closes
    /// takes its record with it (`main`'s `held_sweep`).
    pub(crate) fn fold(&mut self) {
        for k in core::mem::take(&mut self.marked) {
            if !self.copied.contains(&k) && self.own(k).is_none() {
                self.own.push(HeldKey {
                    id: k.0,
                    by_flow: None,
                });
            }
        }
    }

    /// Costs a comparison of two hashes for each key and each marked record, and a parse of the
    /// words of either the first time. The keys here the open vaults say wait for their backup:
    /// every key of the words of a record marked so, whichever passphrase it stores, and each key
    /// a plan names.
    pub(crate) fn read(&mut self, c: &Compute, keys: &Keys, vaults: &OpenVaults) {
        self.marked = waiting_in(c, keys, vaults);
    }

    /// What a lock leaves the next scope: every hold, its key here or not, and which keys have
    /// a copy.
    pub(crate) fn carry(&mut self, into: &mut Carried) {
        self.fold();
        if !self.own.is_empty() {
            into.put(HELD_KEYS, &HeldKeys(self.own.clone()));
        }
        if !self.copied.is_empty() {
            into.put(COPIED, &Copied(self.copied.iter().map(|k| k.0).collect()));
        }
    }

    /// What the last scope left.
    pub(crate) fn restore(&mut self, carried: &mut Carried) {
        for held in carried
            .take::<HeldKeys>(HELD_KEYS)
            .map(|h| h.0)
            .unwrap_or_default()
        {
            if self.own(KeyId(held.id)).is_none() {
                self.own.push(held);
            }
        }
        self.copied = carried
            .take::<Copied>(COPIED)
            .map(|c| c.0.into_iter().map(KeyId).collect())
            .unwrap_or_default();
    }
}

/// Costs what [`Holds::read`] costs.
fn waiting_in(c: &Compute, keys: &Keys, vaults: &OpenVaults) -> Vec<KeyId> {
    let mut out: Vec<KeyId> = Vec::new();
    let all = || (0..keys.len()).filter_map(|i| Some((i, keys.info(i)?)));
    for id in vaults.ids() {
        let records = vaults.records(id);
        for (_, r) in records.of(kind::KEY).filter(|(_, r)| {
            r.public(field::KEY_FLAGS)
                .and_then(|f| f.first())
                .is_some_and(|b| b & records::BACKUP_PENDING != 0)
        }) {
            for (i, key) in all() {
                if !out.contains(&key.id) && vaults.same_words(c, keys, r, i) {
                    out.push(key.id);
                }
            }
        }
        for (_, r) in records.of(kind::PLAN) {
            let Some(text) = r.public_text(field::PLAN_ANSWERS) else {
                continue;
            };
            for held in faraday_plan::text::held_in(text) {
                for (_, key) in all() {
                    if !out.contains(&key.id)
                        && text!("{}", key.fingerprint).eq_ignore_ascii_case(&held)
                    {
                        out.push(key.id);
                    }
                }
            }
        }
    }
    out
}
