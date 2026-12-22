//! Explore's path rules (`main`'s `explore/mod.rs` and `explore/addresses.rs`).

use faraday_bip::bitcoin::bip32::{ChildNumber, DerivationPath};
use faraday_bip::keys::ScriptType;
use faraday_kernel::Public;

/// The most levels a typed path has.
pub const MAX_PATH_LEVELS: usize = 10;
/// The most characters the path field takes.
pub const PATH_MAX: usize = 120;
/// Addresses listed on a page.
pub const PAGE: u32 = 10;
/// The last first index of a page.
pub const LAST_FROM: u32 = (1 << 31) - PAGE;
/// How deep a search goes, in indices of each chain.
pub const DEPTHS: [u32; 3] = [100, 1_000, 10_000];

/// Why a typed path is not read.
#[derive(Public, Copy, PartialEq, Eq)]
pub enum PathError {
    /// A level of the path is empty.
    EmptyLevel,
    /// The path ends before it is finished.
    Unfinished,
    /// A level is not a number.
    NotANumber,
    /// A level's index is too large.
    IndexTooLarge,
    /// The path has more levels than are taken.
    TooDeep,
}

/// The path text as it is read: trimmed, `m/` stripped, `'` as `h`.
pub fn normal(text: &str) -> String {
    text.trim().trim_start_matches("m/").replace('\'', "h")
}

/// Whether typing `c` is taken into the path field of `len` characters.
pub fn path_takes(c: char, len: usize) -> bool {
    len < PATH_MAX && (c.is_ascii_digit() || matches!(c, '/' | 'h' | '\'' | 'm'))
}

/// Reads typed path text into a derivation path.
pub fn parse_path(text: &str) -> Result<DerivationPath, PathError> {
    let mut levels = Vec::new();
    if text.is_empty() {
        return Ok(DerivationPath::from(levels));
    }
    let count = text.split('/').count();
    for (i, level) in text.split('/').enumerate() {
        if level.is_empty() {
            return Err(if i > 0 && i + 1 == count {
                PathError::Unfinished
            } else {
                PathError::EmptyLevel
            });
        }
        if levels.len() == MAX_PATH_LEVELS {
            return Err(PathError::TooDeep);
        }
        let (digits, hardened) = match level.strip_suffix('h') {
            Some(d) => (d, true),
            None => (level, false),
        };
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return Err(PathError::NotANumber);
        }
        let index: u32 = digits.parse().map_err(|_| PathError::IndexTooLarge)?;
        levels.push(if hardened {
            ChildNumber::from_hardened_idx(index).map_err(|_| PathError::IndexTooLarge)?
        } else {
            ChildNumber::from_normal_idx(index).map_err(|_| PathError::IndexTooLarge)?
        });
    }
    Ok(DerivationPath::from(levels))
}

/// A script is implied only by a hardened first level that is a script's purpose.
pub fn implied_script(path: &DerivationPath) -> Option<ScriptType> {
    match path.as_ref().first()? {
        ChildNumber::Hardened { index } => ScriptType::ALL
            .iter()
            .copied()
            .find(|s| s.purpose() == *index),
        ChildNumber::Normal { .. } => None,
    }
}

/// The account a path is in: none for a multisig first level (45, hardened or not, or hardened
/// 48); the path less its last two levels where it ends Normal 0|1, Normal i; the whole path
/// where it is non-empty and all hardened.
pub fn account_of(path: &DerivationPath) -> Option<DerivationPath> {
    let levels: &[ChildNumber] = path.as_ref();
    if matches!(
        levels.first(),
        Some(ChildNumber::Hardened { index: 45 | 48 } | ChildNumber::Normal { index: 45 })
    ) {
        return None;
    }
    match levels {
        [
            account @ ..,
            ChildNumber::Normal { index: 0 | 1 },
            ChildNumber::Normal { .. },
        ] => Some(DerivationPath::from(account)),
        _ if !levels.is_empty() && levels.iter().all(ChildNumber::is_hardened) => {
            Some(path.clone())
        }
        _ => None,
    }
}

/// The first index of a page after a step of `d` pages, clamped.
pub fn stepped(from: u32, d: i32) -> u32 {
    (i64::from(from) + i64::from(d) * i64::from(PAGE)).clamp(0, i64::from(LAST_FROM)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: a typed path is refused for each fault `main` named, and a hardened 84 implies native SegWit.
    /// Regression: a trailing slash read as an empty level, or a level of 2^31 accepted.
    /// Owner: app
    #[test]
    fn path_faults_are_named() {
        assert_eq!(parse_path("84h//0"), Err(PathError::EmptyLevel));
        assert_eq!(parse_path("84h/"), Err(PathError::Unfinished));
        assert_eq!(parse_path("8x"), Err(PathError::NotANumber));
        for past in ["2147483648", "4294967296"] {
            assert_eq!(parse_path(past), Err(PathError::IndexTooLarge));
        }
        assert_eq!(parse_path("0/0/0/0/0/0/0/0/0/0/0"), Err(PathError::TooDeep));
        let p = parse_path("84h/0h/0h/0/5").unwrap_or_default();
        assert_eq!(implied_script(&p), Some(ScriptType::NativeSegwit));
    }

    /// Invariant: multisig paths have no account; `…/0|1/i` and an all-hardened path do.
    /// Regression: Explore listing addresses of a BIP-48 path as if single-key.
    /// Owner: app
    #[test]
    fn account_of_refuses_multisig() {
        let acc = |t: &str| account_of(&parse_path(t).unwrap_or_default());
        assert_eq!(acc("48h/0h/0h/2h"), None);
        assert_eq!(acc("45/0/1"), None);
        assert_eq!(
            acc("84h/0h/0h/0/5").map(|a| a.to_string()),
            Some("84'/0'/0'".into())
        );
        assert_eq!(acc("0/1").map(|a| a.to_string()), Some(String::new()));
        assert_eq!(acc("2/5"), None);
        assert_eq!(acc("84h/0h/0h/7"), None);
    }

    /// Invariant: No damaged copy of a typed path makes the reader of paths, or the account and the script read from it, panic or hang.
    /// Regression: A level's digits overflowed, or a level was taken from a path with fewer.
    /// Owner: app
    #[test]
    fn hostile_core_text() {
        faraday_test_support::sweep(
            "core_text",
            &[include_bytes!(
                "../../../../fuzz/faraday/corpus/core_text/path.txt"
            )],
            |bytes| {
                let Ok(text) = std::str::from_utf8(bytes) else {
                    return;
                };
                if let Ok(path) = parse_path(&normal(text)) {
                    let _ = (account_of(&path), implied_script(&path));
                }
            },
        );
    }
}
