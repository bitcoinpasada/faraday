//! What Unlock says when the vault crate refuses: its `Error` is a kind, and its words are here,
//! from the strings file (`main`'s `vault/errors.rs:11-68`).

use faraday_strings::Strings;
use faraday_text::Text;
use faraday_vault::file::Error;
use faraday_vault::kdbx::Error as Kdbx;
use faraday_vault::kdbx::Unsupported;

use crate::problem::Problem;
use faraday_kernel::feature::UnlockAnswer;

/// Memory in MiB as a person reads it.
pub fn mib_text(mib: u32, s: &Strings) -> Text {
    if mib >= 1024 {
        if mib.is_multiple_of(1024) {
            Text::fill(s.vaults_gib, &[&Text::num(u64::from(mib / 1024))])
        } else {
            Text::fill(
                s.vaults_gib,
                &[&Text::formatted(format_args!(
                    "{:.1}",
                    f64::from(mib) / 1024.0
                ))],
            )
        }
    } else {
        Text::fill(s.vaults_mib, &[&Text::num(u64::from(mib))])
    }
}

/// The reason `e` gives, in a few words, for the screen.
pub fn error_text(e: &Error, s: &Strings) -> Text {
    match e {
        Error::Kdbx(k) => kdbx_text(k, s),
        Error::Xml(_) => Text::of(s.vault_error_contents),
        Error::Unwritable(_) => Text::of(s.vault_error_unwritable),
        Error::ReadOnly => Text::of(s.vault_error_read_only),
        Error::Full { .. } => Text::of(s.vault_error_full),
        Error::Memory(mib) => Text::fill(s.vault_error_memory, &[&Text::num(u64::from(*mib))]),
    }
}

/// [`error_text`] for an open that stopped, saying the numbers a person can act on: the memory a
/// vault needs against what is free, where the computer says (`stopped_text`).
fn stopped_text(e: &Error, free: Option<u32>, s: &Strings) -> Text {
    match (e, free) {
        (Error::Memory(need), Some(free)) => Text::fill(
            s.vaults_needs_this_computer,
            &[&mib_text(*need, s), &mib_text(free, s)],
        ),
        _ => error_text(e, s),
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
        Kdbx::Memory(mib) => Text::fill(s.vault_error_memory, &[&Text::num(u64::from(*mib))]),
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

/// The line the page shows for why an unlock stopped.
pub fn problem_line(p: &Problem, noun: &str, s: &Strings) -> Text {
    match p {
        Problem::RemoveFirst => Text::fill(s.vaults_remove_to_unlock, &[noun]),
        Problem::TypeThePassphrase => Text::of(s.vaults_type_the_passphrase),
        Problem::VaultGone => Text::of(s.vault_gone),
        Problem::KeyGone(name) => faraday_keys::parts::key_file_gone_line(name.as_str(), s),
        Problem::KeyFile(fault, name) => {
            faraday_keys::parts::key_file_line(*fault, name.as_str(), s)
        }
        Problem::Memory { need, free } => Text::fill(
            s.vaults_needs_this_computer,
            &[&mib_text(*need, s), &mib_text(*free, s)],
        ),
        Problem::MemoryUnknown { memory } => Text::fill(
            s.vaults_memory_unknown_unlock,
            &[&mib_text(crate::need::LIGHT_MIB, s), &mib_text(*memory, s)],
        ),
        Problem::AlreadyOpen { label, file } => {
            Text::fill(s.vault_already_open, &[label.as_str(), file.as_str()])
        }
        Problem::Wrong { key_file } => Text::of(if *key_file {
            s.vault_error_wrong_key_file
        } else {
            s.vault_error_wrong
        }),
        Problem::Stopped(e, free) => stopped_text(e, *free, s),
    }
}

/// What the import is told of a try that ended with the vault locked, for `problem`.
pub(crate) fn answer_for(problem: &Problem) -> UnlockAnswer {
    match problem {
        Problem::Wrong { .. } => UnlockAnswer::Wrong,
        other => UnlockAnswer::Refused(problem_line(
            other,
            faraday_strings::EN.medium_card_or_stick_inline,
            &faraday_strings::EN,
        )),
    }
}

/// What the import is told of a try refused because an unlock is under way.
pub(crate) fn busy_answer() -> UnlockAnswer {
    UnlockAnswer::Refused(Text::of(faraday_strings::EN.working_vault_open))
}
