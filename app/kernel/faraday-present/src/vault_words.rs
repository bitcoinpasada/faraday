//! What a vault's refusal says, the one wording of every page that opens, makes or exports a
//! vault (`main`'s `vault/errors.rs:11-68` and `unlock_error`): the vault crate's `Error` is a
//! kind, an unlock that stopped is a fact (`UnlockWhy`), and their words are here, from the
//! strings file.

use faraday_kernel::feature::UnlockWhy;
use faraday_strings::Strings;
use faraday_text::Text;
use faraday_vault::file::Error;
use faraday_vault::kdbx::Error as Kdbx;
use faraday_vault::kdbx::Unsupported;

use crate::help::{memory_short, mib};

/// `count` seals in words: "once", "12 times".
pub fn seal_times(count: u64, s: &Strings) -> Text {
    if count == 1 {
        Text::of(s.vault_once)
    } else {
        Text::fill(s.vault_times, &[Text::num(count).as_str()])
    }
}

/// What the seal count says of a copy sealed `mine` times where one sealed `seen` times was open
/// since power-on, or is recorded by the backup plan of the vault `plan`: older than it, or
/// another copy of the same count (`docs/VAULT.md` §11, `main`'s `SealWarn::line`).
pub fn older_copy(mine: u64, seen: u64, plan: Option<&Text>, s: &Strings) -> Text {
    let (own, other) = (seal_times(mine, s), seal_times(seen, s));
    match plan {
        _ if mine >= seen => Text::fill(s.vault_seals_same_count, &[own.as_str()]),
        Some(plan) => Text::fill(
            s.vault_seals_older_plan,
            &[own.as_str(), plan.as_str(), other.as_str()],
        ),
        None => Text::fill(s.vault_seals_older, &[own.as_str(), other.as_str()]),
    }
}

/// The reason `e` gives, in a few words, for the screen.
pub fn vault_error(e: &Error, s: &Strings) -> Text {
    match e {
        Error::Kdbx(k) => kdbx_text(k, s),
        Error::Xml(_) => Text::of(s.vault_error_contents),
        Error::Unwritable(_) => Text::of(s.vault_error_unwritable),
        Error::ReadOnly => Text::of(s.vault_error_read_only),
        Error::Full { .. } => Text::of(s.vault_error_full),
        Error::Memory(need) => memory_short(s, *need, None),
    }
}

/// [`vault_error`] for an open that stopped, saying the numbers a person can act on: the memory a
/// vault needs against what is free, where the computer says (`main`'s `stopped_text`).
pub fn vault_stopped(e: &Error, free: Option<u32>, s: &Strings) -> Text {
    match e {
        Error::Memory(need) => memory_short(s, *need, free),
        _ => vault_error(e, s),
    }
}

/// [`vault_error`] for one entry written out as a KeePass file: a vault too full is an entry too
/// large for the export.
pub fn vault_export_error(e: &Error, s: &Strings) -> Text {
    match e {
        Error::Full { .. } => Text::of(s.vaults_entry_too_large_kdbx),
        _ => vault_error(e, s),
    }
}

/// Why an unlock stopped with the vault locked, `noun` naming the medium the machine started
/// from where a stick is in the way (`main`'s `unlock_error`). A wrong passphrase is not a
/// refusal: the page that asked says it in its own words.
pub fn unlock_why(why: &UnlockWhy, noun: &str, s: &Strings) -> Text {
    match why {
        UnlockWhy::RemoveFirst => Text::fill(s.vaults_remove_to_unlock, &[noun]),
        UnlockWhy::TypeThePassphrase => Text::of(s.vaults_type_the_passphrase),
        UnlockWhy::VaultGone => Text::of(s.vault_gone),
        UnlockWhy::KeyGone(name) => faraday_keys::parts::key_file_gone_line(name.as_str(), s),
        UnlockWhy::KeyFile(fault, name) => {
            faraday_keys::parts::key_file_line(*fault, name.as_str(), s)
        }
        UnlockWhy::Memory { need, free } => memory_short(s, *need, Some(*free)),
        UnlockWhy::MemoryUnknown { memory, light } => Text::fill(
            s.vaults_memory_unknown_unlock,
            &[&mib(*light, s), &mib(*memory, s)],
        ),
        UnlockWhy::AlreadyOpen { label, file } => {
            Text::fill(s.vault_already_open, &[label.as_str(), file.as_str()])
        }
        UnlockWhy::Stopped(e, free) => vault_stopped(e, *free, s),
    }
}

fn kdbx_text(k: &Kdbx, s: &Strings) -> Text {
    match k {
        Kdbx::NotKdbx => Text::of(s.vault_error_not_kdbx),
        Kdbx::Older { .. } => Text::of(s.vault_error_older),
        Kdbx::Newer { major, minor } => Text::fill(
            s.vault_error_newer,
            &[&Text::formatted(format_args!("{major}.{minor}"))],
        ),
        Kdbx::UnknownField(n) => {
            Text::fill(s.vault_error_unknown_field, &[&Text::num(u64::from(*n))])
        }
        Kdbx::Unsupported(u) => Text::of(unsupported_text(*u, s)),
        Kdbx::Cost => Text::of(s.vault_error_cost),
        Kdbx::Memory(need) => memory_short(s, *need, None),
        Kdbx::Passphrase => Text::of(s.vault_error_wrong),
        Kdbx::EmptyPassphrase => Text::of(s.vault_error_empty_passphrase),
        Kdbx::Damaged => Text::of(s.vault_error_damaged),
        Kdbx::TooLarge => Text::of(s.vault_error_too_large),
        Kdbx::Full(_) => Text::of(s.vault_error_full),
        Kdbx::ReadBack => Text::of(s.vault_error_read_back),
    }
}

fn unsupported_text(u: Unsupported, s: &Strings) -> &'static str {
    match u {
        Unsupported::Twofish => s.vault_error_twofish,
        Unsupported::OtherCipher => s.vault_error_other_cipher,
        Unsupported::AesKdf => s.vault_error_aes_kdf,
        Unsupported::OtherKdf => s.vault_error_other_kdf,
        Unsupported::Compression => s.vault_error_compression,
        Unsupported::Salsa20 => s.vault_error_salsa20,
        Unsupported::OtherInnerStream => s.vault_error_other_inner,
    }
}
