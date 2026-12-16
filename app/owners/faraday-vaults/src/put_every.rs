//! A backup flow's **Make** (`docs/BACKUP-FLOW.md` §4.4) and **Copy the key** (§15.8): the key
//! made once, or a key an open vault holds, written into every vault given in one action, or into
//! none. A refusal names the vault that refused.

use faraday_kernel::shared::Changed;
use faraday_kernel::vaults::{self, EveryKey, PutEvery, PutEveryRefused, PutRefusal};
use faraday_kernel::{Ctx, Effects};
use faraday_keys::vault::{IntoRecord, RecordView, VaultId, gpg_facts, sb_field};
use faraday_vault::records::kind;
use faraday_vault_contents::EditRefused;

use crate::update::{put_refusal, put_staged, put_told};
use crate::{Msg, Out, State};

/// Costs what a put costs, per vault: the count of room and, where a vault is near its ceiling,
/// a copy of its document; and, for a GPG key, its public key worked out for it and for each GPG
/// record of the vaults given. Every vault given is checked first (open, not sealing, not
/// read-only, not holding the key already: the same GPG key by its fingerprint, the same Secure
/// Boot keys by their owner GUID), and a key copied must be a GPG key's or Secure Boot keys'
/// record of an open vault (else that vault refuses as no vault); then each takes a copy of the
/// key in turn, with every check of a put. A vault that refuses takes back the copy each vault
/// before it took, so the key is in every vault given or in none; each vault is told changed only
/// where the key stays.
pub(crate) fn put_every(
    state: &mut State,
    every: PutEvery,
    cx: &Ctx<'_>,
) -> (Result<(), PutEveryRefused>, Effects<Msg, Out>) {
    let mut given: Vec<VaultId> = Vec::new();
    for v in every.vaults {
        if !given.contains(&v) {
            given.push(v);
        }
    }
    let refused = |state: &State, v: VaultId, why: PutRefusal| PutEveryRefused {
        vault: state.open.label_of(v).unwrap_or_default(),
        why,
    };
    if given.is_empty() {
        return (
            Err(PutEveryRefused {
                vault: faraday_text::Text::new(),
                why: PutRefusal::NoVault,
            }),
            Effects::none(),
        );
    }
    let ids: Vec<VaultId> = state.open.store.ids().collect();
    if let EveryKey::From { vault, record } = every.key
        && !(ids.contains(&vault)
            && state
                .open
                .store
                .records(vault)
                .get(record)
                .is_some_and(|r| r.kind() == kind::GPG || r.kind() == kind::SECURE_BOOT))
    {
        return (
            Err(refused(state, vault, PutRefusal::NoVault)),
            Effects::none(),
        );
    }
    for &v in &given {
        let why = if !ids.contains(&v) {
            Some(PutRefusal::NoVault)
        } else if state.seal.sealing() || state.open.store.read_only(v).is_some() {
            Some(PutRefusal::Unwritable)
        } else {
            None
        };
        if let Some(why) = why {
            return (Err(refused(state, v, why)), Effects::none());
        }
    }
    // A vault that holds the key already takes no second copy of it, refused as the contents
    // edit refuses a key a vault holds, and as a restored GPG key is refused where an open vault
    // holds it.
    let known = match &every.key {
        EveryKey::Made(key) => known_by(key.view()),
        EveryKey::From { vault, record } => state
            .open
            .store
            .records(*vault)
            .get(*record)
            .and_then(known_by),
    };
    if let Some(known) = known {
        for &v in &given {
            let holds = state
                .open
                .store
                .records(v)
                .iter()
                .any(|(_, r)| known_by(r).as_ref() == Some(&known));
            if holds {
                let why = put_refusal(state, v, EditRefused::Holds);
                return (Err(refused(state, v, why)), Effects::none());
            }
        }
    }
    // Each copy goes in last: its place is the count of records before it.
    let mut written: Vec<(VaultId, usize)> = Vec::new();
    for &v in &given {
        let at = state.open.store.records(v).len();
        let staged = match &every.key {
            EveryKey::Made(key) => Some(IntoRecord::staged(key)),
            // The copy keeps the mark the record it is copied from carries.
            EveryKey::From { vault, record } => state.open.store.stage(*vault, *record, &[], false),
        };
        let put = match staged {
            Some(staged) => put_staged(state, Some(v), staged, false, cx),
            None => Err(PutRefusal::NoVault),
        };
        match put {
            Ok(_) => written.push((v, at)),
            Err(why) => {
                for &(w, i) in written.iter().rev() {
                    if state.open.store.remove(w, i) {
                        state.open.taken_back(w);
                    }
                }
                return (Err(refused(state, v, why)), Effects::none());
            }
        }
    }
    // Each vault is told changed; what the vaults hold is read again once, after the last.
    let last = written.pop().map(|(v, _)| v);
    let mut fx = Effects::none();
    for (v, _) in written {
        fx = fx.out(Out::Shared(Changed::Vaults(vaults::Changed::Edited(v))));
    }
    (Ok(()), fx.and(put_told(state, last, cx)))
}

/// Costs a GPG key's public key worked out, for a GPG key's record. What a GPG key's or Secure
/// Boot keys' record is known by: the primary key's fingerprint, or the owner GUID; nothing for
/// another record.
pub(crate) fn known_by(r: RecordView<'_>) -> Option<Vec<u8>> {
    match r.kind() {
        kind::GPG => gpg_facts(r).map(|f| f.fingerprint.to_vec()),
        kind::SECURE_BOOT => r.public(sb_field::OWNER).map(<[u8]>::to_vec),
        _ => None,
    }
}
