//! The name a new vault's file gets (`main`'s `vault/area.rs:3325-3366` and
//! `vault/mod.rs:2652-2674`).

use faraday_kernel::View;
use faraday_text::Text;

/// The most characters of a file's name, before `.kdbx`.
pub const NAME_MAX: usize = 40;

/// The most bytes of the document's own label (`docs/VAULT.md` §7).
pub const LABEL_MAX: usize = 64;

/// The file name, less `.kdbx`, a vault named `typed` is written under: letters, digits, hyphens
/// and underscores, white space made a hyphen, anything else left out; `vault` when that leaves
/// nothing, and a Windows device name (`con`, `com0`, `lpt9`) with `-vault` after it.
pub fn vault_stem(typed: &str) -> Text {
    /// Whether Windows takes a name for a device, in any case.
    fn windows_device(name: &str) -> bool {
        let n = name.as_bytes();
        let numbered = |prefix: &[u8]| {
            n.len() == 4 && n[..3].eq_ignore_ascii_case(prefix) && n[3].is_ascii_digit()
        };
        ["con", "prn", "aux", "nul"]
            .iter()
            .any(|d| d.eq_ignore_ascii_case(name))
            || numbered(b"com")
            || numbered(b"lpt")
    }

    let mut out = Text::default();
    for c in typed.trim().chars() {
        if out.chars().count() >= NAME_MAX {
            break;
        }
        if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
            out.push(c);
        } else if c.is_whitespace() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-');
    if out.is_empty() {
        Text::of("vault")
    } else if windows_device(out) {
        Text::fill("{}-vault", &[out])
    } else {
        Text::of(out)
    }
}

/// `stem.kdbx`, or the first `stem-n.kdbx` (n from 2 to 99) no file of `names` is, by name or by
/// its key file's `.keyx` name, in any case; else `stem-100.kdbx` without a check. A name is taken
/// by its key file's name too, so a made key file never stands in for another one.
pub fn free_vault_name<'a>(stem: &str, names: impl Iterator<Item = &'a str> + Clone) -> Text {
    let held = |n: &str| names.clone().any(|i| i.eq_ignore_ascii_case(n));
    let taken = |n: &str| {
        let keyx = Text::fill("{}.keyx", &[n.strip_suffix(".kdbx").unwrap_or(n)]);
        held(n) || held(&keyx)
    };
    let first = Text::fill("{}.kdbx", &[stem]);
    if !taken(&first) {
        return first;
    }
    (2..100)
        .map(|n| Text::fill("{}-{}.kdbx", &[stem, &Text::num(n)]))
        .find(|n| !taken(n))
        .unwrap_or_else(|| Text::fill("{}-100.kdbx", &[stem]))
}

/// The document's label for a typed name: trimmed, cut to `LABEL_MAX` bytes at a character
/// boundary; `None` when empty (the job that makes the file words it).
pub fn label_of(typed: &str) -> Option<&str> {
    let typed = typed.trim();
    if typed.is_empty() {
        return None;
    }
    let end = (0..=typed.len().min(LABEL_MAX))
        .rev()
        .find(|&i| typed.is_char_boundary(i))
        .unwrap_or(0);
    Some(&typed[..end])
}

/// The name the key file drawn for a vault typed as `typed` is put under: a free `.keyx` against
/// the Outbox and Files, next to the vault's own free name.
pub(crate) fn key_file_name(typed: &str, view: &View<'_>) -> Text {
    let taken = |n: &str| {
        view.session
            .outbox()
            .iter()
            .chain(view.session.inbox())
            .any(|f| f.name.as_str().eq_ignore_ascii_case(n))
    };
    let name = free_vault_name(
        &vault_stem(typed),
        view.session
            .outbox()
            .iter()
            .chain(view.session.inbox())
            .map(|f| f.name.as_str()),
    );
    faraday_vault::file::free_keyx(&name, taken)
}
