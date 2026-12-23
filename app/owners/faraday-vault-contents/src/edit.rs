//! The edits of an open vault: what a person's Save, Rename, Delete, Load at unlock and Remove
//! ask of the store, and what each refuses. The page never writes: it hands an [`Edit`] up
//! (`Out::Edit`) and the vault composite, which alone holds the store `&mut`, calls [`apply`],
//! counts the edit and tells the page what came of it. `main`'s `vault_form_save`
//! (`vault/mod.rs:2006-2127`), `vault_delete` (`:1795`), the `ToggleLoad` arm (`:741-762`) and
//! `trim::go` (`trim.rs`).

use faraday_bip::keys::Network;
use faraday_crypto::Zeroizing;
use faraday_crypto::work::Compute;
use faraday_keys::session::{Part, Reveal};
use faraday_keys::vault::{NotSet, OpenVaults, Room, Staged, VaultId, key_identity};
use faraday_text::Text;
use faraday_vault::Record;
use faraday_vault::records::{field, kind};

/// What the page asks of an open vault. It may hold typed secrets: no `Clone`, no `Debug`, and
/// the bytes wipe when it drops.
pub enum Edit {
    /// A form saved: record `at` (or, with `None`, a new record of type `kind`) takes each field
    /// as it was typed; a field left empty is taken out. An existing record only while the vault is
    /// still at `version`: `at` is a place, good in that version alone.
    Form {
        /// The record being edited, or none for a new one.
        at: Option<usize>,
        /// The version the vault must still be at where a record is edited.
        version: u64,
        /// The record's type.
        kind: u8,
        /// Each field's number and the bytes typed.
        fields: Vec<(u8, Zeroizing<Vec<u8>>)>,
    },
    /// The vault's name: its slot label, cut to 64 bytes. Empty takes it away.
    Rename(Text),
    /// Record `at` is taken out.
    Delete(usize),
    /// Key or wallet record `at` loads at unlock, or no longer does.
    ToggleLoad(usize),
    /// The codex32 set or BIP-85 origin of key record `at` is taken off, if the vault is still at
    /// `version`.
    Trim {
        /// The key record.
        at: usize,
        /// The field to take off.
        field: u8,
        /// The version the vault must still be at.
        version: u64,
    },
    /// A copy of an item of another vault goes into this one (`vault_put_in`).
    Copy(Staged),
    /// The item at place `at` of this vault, as it was at `version`, goes into vault `to` and then
    /// leaves this one; where this vault is no longer at `version`, or the store takes no removal
    /// from it, the record stays here and only the copy is made.
    Move {
        /// The vault the copy goes into.
        to: VaultId,
        /// The record's place in the vault.
        at: usize,
        /// The version the vault must still be at.
        version: u64,
        /// The record being copied.
        record: Staged,
    },
}

/// What an applied edit did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    /// A form was saved: the record's place, whether it was an existing record, and whether it
    /// was a note.
    Saved {
        /// The record's place in the vault.
        at: usize,
        /// Whether the record was there before.
        was: bool,
        /// Whether the record's note changed.
        note: bool,
    },
    /// The vault's name is this, or none (empty).
    Renamed(Text),
    /// The record was taken out.
    Deleted,
    /// The vault owner took records out for another feature (a backup flow whose plan let go of
    /// the vault): what names one by its place is dropped, and nothing is said.
    TakenOut,
    /// The record's load flag was toggled.
    LoadToggled,
    /// The codex32 set (`field::KEY_CODEX32`) or the origin (`field::KEY_CHILD`) was taken off.
    Trimmed(u8),
    /// The copy was put in.
    Copied,
    /// The record was put into vault `to`; `left` is whether the item then left the original, which
    /// it does only where the original was as it was and the store took the removal.
    Moved {
        /// The vault the record went into.
        to: VaultId,
        /// Whether the record left the vault it was in.
        left: bool,
    },
}

/// Why an edit was not made. Nothing was written and the vault was not counted as changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    /// No such vault is open, or it is read-only or sealing: the store takes no edit of it.
    Locked,
    /// No such record.
    NoRecord,
    /// A record of this kind has no form here: a GPG key is made by its flow, a Secure Boot set
    /// is made by its flow, and no other kind is typed.
    Kind,
    /// A note with no text.
    NoteEmpty,
    /// An entry with no title.
    EntryNeedsTitle,
    /// The TOTP field reads as no TOTP key.
    NotATotpKey,
    /// The vault has no room for the record.
    Full,
    /// The seal would refuse the record.
    Unwritable,
    /// Memory is short, for a copy of this many bytes.
    Short(usize),
    /// A key that loads with a wallet of this vault has no setting of its own (F62).
    LoadsWithWallet,
    /// Only a key or a wallet loads.
    NotLoadable,
    /// The vault changed since the form was opened over a record: its place may be another's.
    Changed,
    /// The vault changed since the person was asked, or the record lacks the field.
    TrimRefused,
    /// The vault already holds this key.
    Holds,
}

impl From<NotSet> for Refused {
    fn from(why: NotSet) -> Refused {
        match why {
            NotSet::Full => Refused::Full,
            NotSet::Unwritable => Refused::Unwritable,
            NotSet::Short(n) => Refused::Short(n),
        }
    }
}

/// The part a reveal names for field `number` of a record of type `k`, where it is a typed secret.
pub(crate) fn part_of(k: u8, number: u8) -> Option<Part> {
    match (k, number) {
        (kind::ENTRY, field::PASSWORD) => Some(Part::Password),
        (kind::ENTRY, field::NOTES) => Some(Part::EntryNotes),
        (kind::ENTRY, field::TOTP) => Some(Part::Totp),
        (kind::NOTE, field::NOTE) => Some(Part::Note),
        _ => None,
    }
}

/// Costs a parse of each wallet record of the vault and what a key's fingerprint costs. Whether
/// key record `at` is a seed of a wallet of the same vault: it loads with the wallet and has no
/// setting of its own (F62).
fn loads_with_wallet(
    c: &Compute,
    network: Network,
    store: &OpenVaults,
    id: VaultId,
    at: usize,
) -> bool {
    let records = store.records(id);
    let Some((fp, _)) = records.get(at).and_then(|r| key_identity(c, network, r)) else {
        return false;
    };
    records
        .of(kind::WALLET)
        .filter_map(|(_, w)| w.public_text(field::WALLET))
        .filter_map(|t| faraday_intake::wallet::read_wallet(c, t).ok())
        .any(|p| p.keys().iter().any(|k| k.fingerprint() == Some(fp)))
}

/// Costs what saving a form costs (a copy of the vault's document, to see it fits) and, for a TOTP
/// field, a read of the one stored. Makes the edit in open vault `id`. The caller counts the
/// vault as changed (`Open::edited`) when this is `Ok`, and only then.
pub fn apply(
    store: &mut OpenVaults,
    c: &Compute,
    network: Network,
    id: VaultId,
    edit: Edit,
) -> Result<Done, Refused> {
    // A move puts the record in before it takes the item out, so the item is never in neither
    // vault; where the original cannot be changed any more the record is a copy, not lost.
    if let Edit::Move {
        to,
        at,
        version,
        record,
    } = edit
    {
        put(store, c, to, record)?;
        let left = store.facts(id).is_some()
            && !store.is_locked(id)
            && store.version(id) == version
            && store.remove(id, at);
        return Ok(Done::Moved { to, left });
    }
    // The store takes no edit of a vault that is not open, is read-only or is being sealed: each
    // arm below says so by its own refusal as well, but a refusal here names it first.
    if store.facts(id).is_none() || store.is_locked(id) {
        return Err(Refused::Locked);
    }
    match edit {
        Edit::Form {
            at,
            version,
            kind,
            fields,
        } => {
            // A form over a record is never written over the one now in its place, nor as a new one.
            if at.is_some_and(|i| store.version(id) != version || i >= store.records(id).len()) {
                return Err(Refused::Changed);
            }
            form(store, c, id, at, kind, fields)
        }
        Edit::Rename(name) => {
            let name = name.trim();
            let mut cut = String::new(); // public text: the cut piece of a rename's label
            for ch in name.chars() {
                if cut.len() + ch.len_utf8() > 64 {
                    break;
                }
                cut.push(ch);
            }
            store.remove_where(id, |r| r.kind() == kind::SLOT_LABEL);
            // Counted only where the store took it.
            if !cut.is_empty()
                && !store.insert_at(
                    id,
                    0,
                    Record::new(kind::SLOT_LABEL).with(field::LABEL, cut.as_bytes()),
                )
            {
                return Err(Refused::Locked);
            }
            Ok(Done::Renamed(Text::of(&cut)))
        }
        Edit::Delete(at) => {
            if store.remove(id, at) {
                Ok(Done::Deleted)
            } else {
                Err(Refused::NoRecord)
            }
        }
        Edit::ToggleLoad(at) => {
            let Some(r) = store.records(id).get(at) else {
                return Err(Refused::NoRecord);
            };
            if !matches!(r.kind(), kind::KEY | kind::WALLET) {
                return Err(Refused::NotLoadable);
            }
            let loads = r.loads_at_unlock();
            if r.kind() == kind::KEY && loads_with_wallet(c, network, store, id, at) {
                return Err(Refused::LoadsWithWallet);
            }
            if store.set_loads_at_unlock(id, at, !loads) {
                Ok(Done::LoadToggled)
            } else {
                Err(Refused::Locked)
            }
        }
        Edit::Copy(record) => put(store, c, id, record).map(|_| Done::Copied),
        Edit::Move { .. } => Err(Refused::Kind),
        Edit::Trim { at, field, version } => {
            if store.drop_custom(id, at, field, version) {
                Ok(Done::Trimmed(field))
            } else {
                Err(Refused::TrimRefused)
            }
        }
    }
}

/// Costs a document write (and a copy of it where one is needed to count). Why open vault `id` does
/// not take `record`, or `None` where it does: not writable, memory short, past the ceiling by an
/// exact count, or a record the seal refuses (`vault_refuses`).
pub fn room(store: &OpenVaults, c: &Compute, id: VaultId, record: &Staged) -> Option<Refused> {
    room_after(store, c, id, &[], &[record])
}

/// Costs what [`room`] costs. Why open vault `id` does not take the records `add` once those at
/// the places `remove` are out, or `None` where it does.
pub fn room_after(
    store: &OpenVaults,
    c: &Compute,
    id: VaultId,
    remove: &[usize],
    add: &[&Staged],
) -> Option<Refused> {
    match store.fit(c, id, remove, add) {
        Room::Fits => None,
        Room::Short(len) => Some(Refused::Short(len)),
        Room::Full if store.read_only(id).is_some() => Some(Refused::Unwritable),
        // One more count, which memory may now be short for: never said full for it.
        Room::Full => match store.records(id).counted(c) {
            Some(usize::MAX) => Some(Refused::Unwritable),
            Some(_) => Some(Refused::Full),
            None => Some(Refused::Short(store.held(id).map_or(0, |h| h.0))),
        },
    }
}

/// `vault_put_in`: `record` goes last in open vault `id`, which must be writable, not already hold
/// the same key and have room. Counted by the caller only where this is `Ok`.
fn put(store: &mut OpenVaults, c: &Compute, id: VaultId, record: Staged) -> Result<usize, Refused> {
    if store.facts(id).is_none() || store.is_locked(id) || store.read_only(id).is_some() {
        return Err(Refused::Locked);
    }
    if store.holds_key(id, &record) {
        return Err(Refused::Holds);
    }
    if let Some(why) = room(store, c, id, &record) {
        return Err(why);
    }
    store.insert(id, record).ok_or(Refused::Locked)
}

/// `vault_form_save`'s refusals and write for an entry or a note (`vault/mod.rs:2036-2122`). A
/// GPG key made new and Secure Boot keys made new are their flows' to make (`:2016-2017`), so no
/// kind but the two typed ones is written here.
fn form(
    store: &mut OpenVaults,
    c: &Compute,
    id: VaultId,
    at: Option<usize>,
    k: u8,
    fields: Vec<(u8, Zeroizing<Vec<u8>>)>,
) -> Result<Done, Refused> {
    if !matches!(k, kind::ENTRY | kind::NOTE) {
        return Err(Refused::Kind);
    }
    let text = |n: u8| {
        fields
            .iter()
            .find(|f| f.0 == n)
            .and_then(|f| core::str::from_utf8(&f.1).ok())
            .unwrap_or("")
    };
    // The first field is the title or the text: without it there is no record.
    let first = fields.first().and_then(|f| core::str::from_utf8(&f.1).ok());
    if first.is_none_or(|t| t.trim().is_empty()) {
        return Err(if k == kind::NOTE {
            Refused::NoteEmpty
        } else {
            Refused::EntryNeedsTitle
        });
    }
    // A TOTP field is stored as `normalise` reads it with the form's title and username, except
    // that one left as it was stays as it was, even one that does not read here.
    let totp = fields.iter().find(|f| f.0 == field::TOTP);
    let totp_store: Option<Zeroizing<Vec<u8>>> = match totp {
        Some((_, bytes)) if !bytes.is_empty() => {
            let typed = core::str::from_utf8(bytes).unwrap_or("");
            if typed.trim().is_empty() {
                None
            } else {
                let stored =
                    at.map(|i| store.reveal(c, id, i, field::TOTP, Reveal::VaultEntry(Part::Totp)));
                if stored.as_deref().is_some_and(|s| *s == *typed) {
                    Some(Zeroizing::new(typed.as_bytes().to_vec()))
                } else {
                    let normal = faraday_keys::totp::normalise(
                        typed,
                        text(field::TITLE),
                        text(field::USERNAME),
                    )
                    .ok_or(Refused::NotATotpKey)?;
                    Some(Zeroizing::new(normal.as_bytes().to_vec()))
                }
            }
        }
        _ => None,
    };
    let empty: &[u8] = b"";
    let mut typed: Vec<(u8, &[u8])> = Vec::new();
    for (n, bytes) in &fields {
        if *n != field::TOTP {
            typed.push((*n, bytes.as_slice()));
        }
    }
    if totp.is_some() {
        typed.push((
            field::TOTP,
            totp_store.as_ref().map_or(empty, |t| t.as_slice()),
        ));
    }
    let place = store.set_fields(c, id, at, k, &typed)?;
    Ok(Done::Saved {
        at: place,
        was: at.is_some(),
        note: k == kind::NOTE,
    })
}
