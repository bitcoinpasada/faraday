//! The path a person types on the Account card: what it takes, and why it is refused
//! (`main`'s `explore::parse_path`, `implied_script` and `seed_check::read_path`; Explore's own
//! port is another crate's, so the rules are written here once for this feature).

use faraday_bip::bitcoin::bip32::{ChildNumber, DerivationPath};
use faraday_bip::keys::ScriptType;
use faraday_strings::EN;
use faraday_text::Text;

/// The most characters the path field holds.
pub const FIELD_CHARS: usize = 60;

/// Deepest path the card derives.
const MAX_LEVELS: usize = 10;

/// Why the path text does not parse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathError {
    /// Two slashes in a row, or a slash first.
    EmptyLevel,
    /// A level ends with a slash and nothing after it.
    Unfinished,
    /// A level is not digits with an optional `h`.
    NotANumber,
    /// An index of 2^31 or more.
    IndexTooLarge,
    /// More than ten levels.
    TooDeep,
}

impl PathError {
    /// The line under the path field.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            PathError::EmptyLevel => EN.explore_path_empty,
            PathError::Unfinished => EN.explore_path_unfinished,
            PathError::NotANumber => EN.explore_path_not_a_number,
            PathError::IndexTooLarge => EN.explore_path_too_large,
            PathError::TooDeep => EN.explore_path_too_deep,
        }
    }
}

/// Whether the path field takes `c`: digits, `h`, `'` and `/`.
#[must_use]
pub fn takes(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, 'h' | '\'' | '/')
}

/// Parses path text without its `m/` prefix. Empty text is the master itself.
fn parse(text: &str) -> Result<DerivationPath, PathError> {
    let mut levels = [ChildNumber::Normal { index: 0 }; MAX_LEVELS];
    let mut n = 0usize;
    if text.is_empty() {
        return Ok(DerivationPath::from(&levels[..0]));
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
        if n == MAX_LEVELS {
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
        levels[n] = if hardened {
            ChildNumber::from_hardened_idx(index).map_err(|_| PathError::IndexTooLarge)?
        } else {
            ChildNumber::from_normal_idx(index).map_err(|_| PathError::IndexTooLarge)?
        };
        n += 1;
    }
    Ok(DerivationPath::from(&levels[..n]))
}

/// The path typed: an optional `m/`, `'` read as `h`.
pub fn read(text: &str) -> Result<DerivationPath, PathError> {
    let t = text.trim();
    let t = t
        .strip_prefix("m/")
        .unwrap_or(if t == "m" { "" } else { t });
    let t = Text::replaced(t, "'", "h");
    parse(&t)
}

/// The script type a path's purpose level implies, when it is one of BIP-44, 49, 84 and 86 and
/// hardened.
#[must_use]
pub fn implied_script(path: &DerivationPath) -> Option<ScriptType> {
    match path.as_ref().first()? {
        ChildNumber::Hardened { index } => ScriptType::ALL
            .iter()
            .copied()
            .find(|s| s.purpose() == *index),
        ChildNumber::Normal { .. } => None,
    }
}
