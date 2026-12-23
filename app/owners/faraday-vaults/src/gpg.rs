//! A GPG key's record edited in an open vault (03 §7, `main`'s `gpg_renew`, `gpg_mark_revoked`
//! and `gpg_keep_revocation`): the refusals are the owner's, the times are the feature's.

use faraday_crypto::work::Compute;
use faraday_kernel::vaults::{GpgChange, GpgEdit, GpgRefusal};
use faraday_keys::vault::{NotSet, gpg_facts, gpg_field};
use faraday_vault::records::kind;

use crate::State;

/// Costs two Ed25519 public keys (the key's fingerprint), Ed25519 signatures (a renewal's certificate, a revocation) and what a write costs.
/// The edit made, and whether the vault's record changed: a key already marked revoked, or one
/// that keeps its revocation, is answered `Ok` and written no more.
pub(crate) fn edit(
    state: &mut State,
    change: &GpgEdit,
    c: &Compute,
) -> (Result<(), GpgRefusal>, bool) {
    let id = change.vault;
    if !state.open.each().iter().any(|o| o.id == id) {
        return (Err(GpgRefusal::NoVault), false);
    }
    let store = &mut state.open.store;
    if store.read_only(id).is_some() {
        return (Err(GpgRefusal::ReadOnly), false);
    }
    if store.is_locked(id) {
        return (Err(GpgRefusal::Sealing), false);
    }
    let Some(view) = store.records(id).get(change.record) else {
        return (Err(GpgRefusal::NoRecord), false);
    };
    // The key the person was shown, or nothing: the records may have moved since.
    let is_shown = gpg_facts(view).is_some_and(|f| f.fingerprint == change.fingerprint);
    if view.kind() != kind::GPG || !is_shown {
        return (Err(GpgRefusal::NoRecord), false);
    }
    let marked = view.has(gpg_field::REVOKED);
    let written = match change.edit {
        GpgChange::MarkRevoked(at) => {
            if marked {
                return (Ok(()), false);
            }
            store.set_publics_in(
                c,
                id,
                change.record,
                &[(gpg_field::REVOKED, &at.to_le_bytes()[..])],
            )
        }
        GpgChange::Renew { at, expiry } => {
            // A revoked key renews nothing (`main`'s `gpg_renew`).
            if marked {
                return (Err(GpgRefusal::Revoked), false);
            }
            let Some(cert) = store.gpg_certificate(id, change.record, at, Some(expiry)) else {
                return (Err(GpgRefusal::NoRecord), false);
            };
            store.set_publics_in(
                c,
                id,
                change.record,
                &[
                    (gpg_field::EXPIRY, &expiry.to_le_bytes()[..]),
                    (gpg_field::CERTIFICATE, &cert),
                ],
            )
        }
        GpgChange::KeepRevocation(at) => {
            match store.gpg_keep_revocation(c, id, change.record, at) {
                Ok(wrote) => return (Ok(()), wrote),
                Err(why) => Err(why),
            }
        }
    };
    match written {
        Ok(()) => (Ok(()), true),
        Err(NotSet::Full) => (Err(GpgRefusal::NoRoom), false),
        Err(NotSet::Unwritable) => (Err(GpgRefusal::Unwritable), false),
        Err(NotSet::Short(len)) => {
            let mib = faraday_kernel::vaults::short_need_mib(store, id, len);
            (Err(GpgRefusal::Short(mib)), false)
        }
    }
}
