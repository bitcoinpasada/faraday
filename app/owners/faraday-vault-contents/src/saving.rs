//! **Save a key** and **Save a wallet** (`main`'s `save_panel`): the session's keys and wallets the
//! vault shown does not hold, each with Save, and the sheet a seed with a codex32 set or a BIP-85
//! origin is asked at before it is saved (`main`'s `vault/keep.rs`, `docs/VAULT.md` §7). What the
//! vault holds of each is read in `update`, never while drawing. The page writes nothing: a Save
//! goes up (`Out::SaveKey`, `Out::SaveWallet`), and the vault composite puts the record in the
//! vault named with every check of a put.

use faraday_bip::keys::Fingerprint;
use faraday_bip::policy::WalletPolicy;
use faraday_kernel::{Ctx, Edits, Effects, KeyId, View, WalletId};
use faraday_keys::vault::VaultId;
use faraday_vault::records::{field, kind};

use crate::{Msg, Out, State};

/// A session key the vault shown can take, and what it lacks of it.
#[derive(Clone, Copy)]
pub(crate) struct KeyRow {
    pub(crate) key: KeyId,
    pub(crate) fp: Fingerprint,
    /// The vault does not hold the key's words or seed.
    pub(crate) plain: bool,
    /// The key has a BIP-39 passphrase and the vault does not hold its words with it.
    pub(crate) with_pass: bool,
}

/// A session key to save into an open vault, as the page asks the vault composite.
#[derive(Clone, PartialEq, Eq)]
pub struct KeySave {
    /// The vault it goes into.
    pub vault: VaultId,
    /// The session key.
    pub key: KeyId,
    /// The fingerprint it was offered with: another key under the handle is not saved.
    pub fp: Fingerprint,
    /// Its BIP-39 passphrase is saved with it.
    pub with_passphrase: bool,
    /// The fields the person left out of the record (`KEY_CODEX32`, `KEY_CHILD`).
    pub without: Vec<u8>,
}

impl KeySave {
    /// Key `key` of fingerprint `fp` saved whole into `vault`: its words or seed, with its
    /// passphrase where `with_passphrase`.
    #[must_use]
    pub fn whole(vault: VaultId, key: KeyId, fp: Fingerprint, with_passphrase: bool) -> KeySave {
        KeySave {
            vault,
            key,
            fp,
            with_passphrase,
            without: Vec::new(),
        }
    }

    /// The fields of the key that its record may leave out, each kept; none: nothing is asked.
    fn keeps(&self, view: &View<'_>) -> Vec<(u8, bool)> {
        let keys = view.session.keys();
        let Some(info) = keys.position(self.fp).and_then(|k| keys.info(k)) else {
            return Vec::new();
        };
        [
            (field::KEY_CODEX32, info.codex32.is_some()),
            (field::KEY_CHILD, info.child_of.is_some()),
        ]
        .into_iter()
        .filter(|f| f.1)
        .collect()
    }

    /// A lookup. Whether the key has a codex32 set or a BIP-85 origin, so that the person is asked
    /// what the record keeps before it is saved.
    #[must_use]
    pub fn asks(&self, view: &View<'_>) -> bool {
        !self.keeps(view).is_empty()
    }
}

/// The sheet while it is up: the save that waits, and each field with whether it is kept.
pub(crate) struct Ask {
    pub(crate) save: KeySave,
    pub(crate) keeps: Vec<(u8, bool)>,
}

/// What the panel offers, as read, and the sheet.
#[derive(Default)]
pub(crate) struct Saving {
    /// The vault, its version and the session's edits when read.
    read: Option<(VaultId, u64, Edits)>,
    pub(crate) keys: Vec<KeyRow>,
    pub(crate) wallets: Vec<WalletId>,
    pub(crate) ask: Option<Ask>,
}

// Handles and fingerprints, read again from the vault and the session: a lock leaves none, and the
// sheet goes with it.
faraday_kernel::reset_at_lock!(Saving => Saving::default());

/// Costs a parse of the vault's wallet records and of each key record's words, but only while the
/// panel is up and after the vault or the session changed since the last read.
pub(crate) fn refresh(state: &mut State, cx: &Ctx<'_>) {
    let Some(id) = state.current().filter(|_| state.place.saving) else {
        state.saving.read = None;
        state.saving.keys = Vec::new();
        state.saving.wallets = Vec::new();
        return;
    };
    let (store, session, c) = (cx.view.vaults.open(), cx.view.session, cx.compute);
    let now = (id, store.version(id), session.edits());
    if state.saving.read == Some(now) {
        return;
    }
    let keys = session.keys();
    state.saving.keys = session
        .key_ids()
        .into_iter()
        .filter_map(|key| {
            let fp = session.key(key)?.fingerprint;
            let k = keys.position(fp)?;
            // A key of a master xprv alone has neither words nor a seed: no record can be made.
            if !(keys.has_words(k) || keys.holds_seed_bytes(k)) {
                return None;
            }
            let holds = |with_pass: bool| {
                store
                    .records(id)
                    .of(kind::KEY)
                    .any(|(i, r)| store.key_record_holds(c, keys, id, (i, r), k, with_pass))
            };
            let row = KeyRow {
                key,
                fp,
                plain: !holds(false),
                with_pass: keys.info(k)?.has_passphrase && !holds(true),
            };
            (row.plain || row.with_pass).then_some(row)
        })
        .collect();
    let held: Vec<_> = store
        .records(id)
        .of(kind::WALLET)
        .filter_map(|(_, r)| r.public_text(field::WALLET))
        .filter_map(|t| WalletPolicy::parse_any(c, t).ok())
        .map(|p| p.same_text())
        .collect();
    state.saving.wallets = session
        .wallets()
        .iter()
        .filter(|w| {
            let same = w.policy.same_text();
            !held.iter().any(|t| **t == *same)
        })
        .map(|w| w.id)
        .collect();
    state.saving.read = Some(now);
}

/// A key's Save pressed on the panel, into the vault shown: a seed with a set or an origin asks
/// first, another goes up.
pub(crate) fn key(
    state: &mut State,
    (key, fp, with_passphrase): (KeyId, Fingerprint, bool),
    cx: &Ctx<'_>,
) -> Effects<Msg, Out> {
    let Some(vault) = state.current().filter(|_| state.place.saving) else {
        return Effects::none();
    };
    let save = KeySave::whole(vault, key, fp, with_passphrase);
    if save.asks(&cx.view) {
        ask(state, save, cx);
        return Effects::none();
    }
    Effects::none().out(Out::SaveKey(Box::new(save)))
}

/// A wallet's Save pressed on the panel, into the vault shown.
pub(crate) fn wallet(state: &State, wallet: WalletId) -> Effects<Msg, Out> {
    match state.current().filter(|_| state.place.saving) {
        Some(vault) => Effects::none().out(Out::SaveWallet(vault, wallet)),
        None => Effects::none(),
    }
}

/// The sheet is put up for `save`, over whichever vault page its Save was pressed on.
pub(crate) fn ask(state: &mut State, save: KeySave, cx: &Ctx<'_>) {
    let keeps = save.keeps(&cx.view);
    if state.sheet_is_up() || keeps.is_empty() {
        return;
    }
    state.hide_secrets();
    state.saving.ask = Some(Ask { save, keeps });
}

/// The sheet's `k`th field kept or left out.
pub(crate) fn tick(state: &mut State, k: usize) {
    if let Some(f) = state.saving.ask.as_mut().and_then(|a| a.keeps.get_mut(k)) {
        f.1 = !f.1;
    }
}

/// The sheet's Save: the key goes up without the fields left out.
pub(crate) fn go(state: &mut State) -> Effects<Msg, Out> {
    let Some(Ask { mut save, keeps }) = state.saving.ask.take() else {
        return Effects::none();
    };
    save.without = crate::copy::without(&keeps);
    Effects::none().out(Out::SaveKey(Box::new(save)))
}
