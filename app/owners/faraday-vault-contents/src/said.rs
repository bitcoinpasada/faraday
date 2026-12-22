//! What a load says when it is done or refused, as `main` toasted it: typed here, worded where a
//! `Show` is (`Worded`), never in `update`.

use faraday_bip::keys::{Fingerprint, Network};
use faraday_kernel::medium::Words;
use faraday_kernel::{Line, Public, Show, Worded};
use faraday_keys::Refusal;
use faraday_strings::Strings;
use faraday_text::Text;

use crate::copy::Cannot;

/// Why a key or a wallet was left out of a load: the refusals `main` worded (`Refusal::text`),
/// kept as plain facts.
#[derive(Public)]
pub enum Why {
    /// A stick is attached; the medium it is.
    Stick(faraday_port::values::Medium),
    /// The key is already loaded.
    Duplicate(Fingerprint),
    /// The words are refused: what the refusal says.
    Words(Text),
    /// The key is not allowed: what the refusal says.
    NotAllowed(Text),
    /// The key is of another network: the one it is on and the one the session is on.
    Network(Network, Network),
    /// The key is not the person's own: what the refusal says.
    NotYourKey(Text),
    /// The key was not backed up: what the refusal says.
    NotBackedUp(Text),
    /// A MuSig2 wallet needs keys of more than one seed.
    MuSigOneSeed,
    /// Waiting for the person to confirm, or the session is moving: nothing more to say.
    Other,
}

impl Why {
    /// `medium`: what the device boots from.
    pub(crate) fn of(refusal: &Refusal, medium: faraday_port::values::Medium) -> Why {
        match refusal {
            Refusal::StickAttached(_) => Why::Stick(medium),
            Refusal::Duplicate(fp) => Why::Duplicate(*fp),
            Refusal::Words(t) => Why::Words(t.clone()),
            Refusal::NotAllowed(t) => Why::NotAllowed(t.clone()),
            Refusal::Network { offered, loaded } => Why::Network(*offered, *loaded),
            Refusal::NotYourKey(t) => Why::NotYourKey(t.clone()),
            Refusal::NotBackedUp(t) => Why::NotBackedUp(t.clone()),
            Refusal::MuSigOneSeed => Why::MuSigOneSeed,
            _ => Why::Other,
        }
    }

    pub(crate) fn words(&self, s: &'static Strings) -> Text {
        match self {
            Why::Stick(medium) => {
                Text::fill(s.stick_keys_keys_load, &[Words::of(s, *medium).noun()])
            }
            Why::Duplicate(fp) => Text::fill(
                s.wallet_is_already_loaded,
                &[&faraday_organisms::fp_text(fp.0)],
            ),
            Why::Words(e) => Text::fill(s.wallet_not_a_valid, &[e]),
            Why::NotAllowed(t) => Text::fill(s.wallet_is_not_a_key, &[t]),
            Why::Network(offered, loaded) => Text::fill(
                s.wallet_is_not_the_network,
                &[
                    faraday_strings::network_name(*offered),
                    faraday_strings::network_name(*loaded),
                ],
            ),
            Why::NotYourKey(t) => Text::fill(s.wallet_not_your_key, &[t]),
            Why::NotBackedUp(t) => Text::fill(s.wallet_not_backed_up, &[t]),
            Why::MuSigOneSeed => Text::of(s.wallet_musig_one_seed),
            Why::Other => Text::new(),
        }
    }
}

/// A note a load leaves.
#[derive(Public)]
pub enum Said {
    /// Keys and wallets came in, from the vault of this name.
    Loaded {
        /// The number of keys loaded.
        keys: usize,
        /// The number of wallets loaded.
        wallets: usize,
        /// The name of the vault they came from.
        from: Text,
    },
    /// A key was loaded.
    KeyLoaded(Fingerprint),
    /// A vault an item was moved out of is not sealed alone before the one it was moved to, of this
    /// name: the item would be in neither file.
    LockFirst(Text),
    /// Something was left out: a wallet by name, or a key, with what else came in.
    Refused {
        /// The wallet that was refused, if one was.
        wallet: Option<Text>,
        /// Why it was refused.
        why: Why,
        /// The number of keys loaded.
        keys: usize,
        /// The number of wallets loaded.
        wallets: usize,
        /// The name of the vault they came from.
        from: Text,
    },
    /// A passphrase gave a key that is not one the wallet lacks.
    NotAKey {
        /// The fingerprint of the key that was found.
        got: Fingerprint,
        /// The wallet it was asked for.
        wallet: Text,
    },
    /// An entry or a note was saved, new or as it was edited.
    Saved {
        /// Whether a note was saved with it.
        note: bool,
        /// Whether the record was there before.
        was: bool,
    },
    /// The vault's name is this (`Renamed`), or was taken away (`NameRemoved`).
    Renamed(Text),
    /// The vault's name was taken away.
    NameRemoved,
    /// Save to a stick wrote nothing for a silent payments record: its key waits for its backup
    /// (`None`), or the loaded key of this fingerprint contradicts it.
    SilentWithheld(Option<Fingerprint>),
    /// The record was taken out of the vault.
    Deleted,
    /// The codex32 set (`true`) or the BIP-85 origin (`false`) was taken off a seed.
    Trimmed(bool),
    /// The vault changed under the Trim dialog, or the seed lacks the field: nothing was removed.
    TrimRefused,
    /// The item was copied into the vault of this name.
    Copied(Text),
    /// The item was moved into the vault of this name.
    Moved(Text),
    /// Nothing was copied or moved into the vault of this name, and why.
    CopyRefused {
        /// Whether the copy was a move.
        mv: bool,
        /// The name of the item.
        name: Text,
        /// Why it was refused.
        why: Cannot,
    },
    /// The vault of this name did not take the record, and why.
    Put {
        /// The name of the item.
        name: Text,
        /// Why it cannot be put there.
        why: Cannot,
    },
    /// These files wait in the Outbox for the stick; `seed`: one of them is a seed's, let out
    /// unprotected, for the medium the device boots from.
    SavedToStick {
        /// The names of the files saved.
        names: Vec<Text>,
        /// Whether a seed was saved.
        seed: bool,
        /// The medium they wait for.
        medium: faraday_port::values::Medium,
    },
    /// The vault changed under the Save to a stick popup, or the record lost its words: nothing
    /// was saved.
    SaveChanged,
    /// A form went with what was typed in it, by neither its Save nor its Cancel: another vault or
    /// kind shown, another form opened, its vault closed, a stick put in.
    TypedLost,
    /// The vault changed since the passphrase was asked for: nothing was loaded with it.
    LoadChanged,
    /// The session gave no randomness for a key file.
    NoRandomness,
    /// A key file change was made: the next seal writes it.
    KeyFileNextSeal,
    /// The key file made could not be put in the Outbox: the vault keeps the key file it had.
    KeyNotKept,
    /// The key file chosen is no longer in Files.
    KeyFileGone(Text),
    /// The file chosen is not a key file, and why.
    KeyFileRefused {
        /// Why the key file was refused.
        why: KeyWhy,
        /// The name of the file.
        name: Text,
    },
    /// The KeePass export of this name waits in the Outbox, sealed, for the medium the device boots from.
    Exported {
        /// The name of the file exported.
        name: Text,
        /// The medium it waits for.
        medium: faraday_port::values::Medium,
    },
    /// The export could not be put in the Outbox.
    ExportNotPut,
    /// The export opened with the passphrase typed again.
    ExportChecked,
}

/// Why a file chosen as a key file is refused.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum KeyWhy {
    /// The file is empty.
    Empty,
    /// It is a vault.
    Database,
    /// The file is damaged.
    Damaged,
}

impl KeyWhy {
    pub(crate) fn of(e: faraday_vault::kdbx::keyfile::KeyFileError) -> KeyWhy {
        use faraday_vault::kdbx::keyfile::KeyFileError as E;
        match e {
            E::Empty => KeyWhy::Empty,
            E::Database => KeyWhy::Database,
            E::Damaged => KeyWhy::Damaged,
        }
    }
}

impl Cannot {
    pub(crate) fn words(&self, s: &'static Strings, name: &Text) -> Text {
        match self {
            Cannot::ReadOnly => Text::of(s.vault_error_read_only),
            Cannot::Same => Text::of(s.vault_copy_holds),
            Cannot::HoldsKey => Text::fill(s.vault_holds_key, &[name]),
            Cannot::Full => Text::of(s.vaults_slot_too_small),
            Cannot::Unwritable => Text::of(s.vaults_cannot_write),
            Cannot::Short { need, free } => faraday_present::memory_short(s, *need, *free),
            Cannot::Ring(from) => Text::fill(s.vault_move_ring, &[from]),
            Cannot::NoFile => Text::of(s.vault_copy_no_file),
            Cannot::Changed => Text::of(s.vault_copy_changed),
            Cannot::SheetUp => Text::of(s.vault_copy_sheet_up),
        }
    }
}

fn counts(s: &Strings, keys: usize, wallets: usize, from: &Text) -> Option<Text> {
    let seeds = |k: usize| {
        if k == 1 {
            s.vaults_seed_inline
        } else {
            s.vaults_seeds
        }
    };
    let walls = |k: usize| {
        if k == 1 {
            s.vaults_wallet_inline
        } else {
            s.vaults_wallets_inline
        }
    };
    let n = |k: usize| Text::num(k as u64);
    match (keys, wallets) {
        (0, 0) => None,
        (k, 0) => Some(Text::fill(s.vaults_loaded, &[&n(k), seeds(k)])),
        (0, w) => {
            let what = Text::formatted(format_args!("{w} {}", walls(w)));
            Some(Text::fill(s.vaults_loaded_note, &[&what, from]))
        }
        (k, w) => Some(Text::fill(
            s.vaults_and_loaded,
            &[&n(k), seeds(k), &n(w), walls(w)],
        )),
    }
}

impl Worded for Said {
    fn names_key(&self) -> Option<Fingerprint> {
        match self {
            Said::KeyLoaded(fp) => Some(*fp),
            Said::Loaded { .. }
            | Said::Refused { .. }
            | Said::NotAKey { .. }
            | Said::Saved { .. }
            | Said::Renamed { .. }
            | Said::NameRemoved
            | Said::SilentWithheld(_)
            | Said::Deleted
            | Said::Trimmed { .. }
            | Said::TrimRefused
            | Said::Copied { .. }
            | Said::Moved { .. }
            | Said::LockFirst(_)
            | Said::CopyRefused { .. }
            | Said::Put { .. }
            | Said::SavedToStick { .. }
            | Said::SaveChanged
            | Said::LoadChanged
            | Said::TypedLost
            | Said::NoRandomness
            | Said::KeyFileNextSeal
            | Said::KeyNotKept
            | Said::KeyFileGone { .. }
            | Said::KeyFileRefused { .. }
            | Said::Exported { .. }
            | Said::ExportNotPut
            | Said::ExportChecked => None,
        }
    }

    fn words(&self, show: &Show<'_>) -> Line {
        let s = show.strings();
        let text = match self {
            Said::Loaded {
                keys,
                wallets,
                from,
            } => counts(s, *keys, *wallets, from).unwrap_or_default(),
            Said::KeyLoaded(fp) => {
                Text::fill(s.vaults_key_is_loaded, &[&faraday_organisms::fp_text(fp.0)])
            }
            Said::Refused {
                wallet,
                why,
                keys,
                wallets,
                from,
            } => {
                let why = why.words(s);
                match (wallet, counts(s, *keys, *wallets, from)) {
                    (Some(w), Some(done)) => Text::fill(s.vaults_loaded_refused, &[&done, w, &why]),
                    (Some(w), None) => Text::fill(s.vaults_refused, &[w, &why]),
                    (None, _) => why,
                }
            }
            Said::NotAKey { got, wallet } => Text::fill(
                s.pass_seeds_not_a_key,
                &[&faraday_organisms::fp_text(got.0), wallet],
            ),
            Said::Saved { note, was } => Text::of(match (note, was) {
                (true, true) => s.vault_note_saved,
                (true, false) => s.vault_note_added,
                (false, true) => s.vault_entry_saved,
                (false, false) => s.vault_entry_added,
            }),
            Said::Renamed(name) => Text::fill(s.vault_renamed_to, &[name]),
            Said::NameRemoved => Text::of(s.vault_name_removed),
            Said::SilentWithheld(None) => Text::of(s.message_waits_backup),
            Said::SilentWithheld(Some(fp)) => Text::fill(
                s.wallet_silent_differs,
                &[&faraday_organisms::fp_text(fp.0)],
            ),
            Said::Deleted => Text::of(s.vaults_deleted_toast),
            Said::Trimmed(codex32) => Text::of(if *codex32 {
                s.vault_trimmed_codex32
            } else {
                s.vault_trimmed_child
            }),
            Said::TrimRefused => Text::of(s.vault_trim_refused),
            Said::Copied(name) => Text::fill(s.vault_copied_to, &[name]),
            Said::Moved(name) => Text::fill(s.vault_moved_to, &[name]),
            Said::LockFirst(name) => Text::fill(s.vault_moved_lock_first, &[name]),
            Said::CopyRefused { mv, name, why } => Text::fill(
                if *mv {
                    s.vault_move_refused
                } else {
                    s.vault_copy_refused
                },
                &[name, &why.words(s, name)],
            ),
            Said::Put { name, why } => why.words(s, name),
            Said::SavedToStick {
                names,
                seed,
                medium,
            } => {
                let on = Words::of(s, *medium).for_the();
                match (names.as_slice(), seed) {
                    ([name], true) => Text::fill(s.secrets_waits_unprotected, &[name, on]),
                    (more, true) => Text::fill(
                        s.secrets_wait_unprotected,
                        &[&Text::num(more.len() as u64), on],
                    ),
                    ([name], false) => Text::fill(s.toast_out_waits, &[name, on]),
                    (more, false) => {
                        Text::fill(s.toast_out_files_wait, &[&Text::num(more.len() as u64), on])
                    }
                }
            }
            Said::SaveChanged => Text::of(s.vault_save_changed),
            Said::TypedLost => Text::of(s.vault_typed_lost),
            Said::LoadChanged => Text::of(s.vault_load_changed),
            Said::NoRandomness => Text::of(s.no_randomness),
            Said::KeyFileNextSeal => Text::of(s.vault_key_file_next_seal),
            Said::KeyNotKept => Text::of(s.vault_key_file_not_kept_open),
            Said::KeyFileGone(name) => faraday_keys::parts::key_file_gone_line(name, s),
            Said::KeyFileRefused { why, name } => {
                let line = match why {
                    KeyWhy::Empty => s.vault_key_file_empty,
                    KeyWhy::Database => s.vault_key_file_vault,
                    KeyWhy::Damaged => s.vault_key_file_damaged,
                };
                Text::fill(line, &[name])
            }
            Said::Exported { name, medium } => Text::fill(
                s.vaults_waits_sealed,
                &[name, Words::of(s, *medium).for_the()],
            ),
            Said::ExportNotPut => Text::of(s.vaults_cannot_write),
            Said::ExportChecked => Text::of(s.vault_export_checked),
        };
        Line::Filled(text)
    }
}
