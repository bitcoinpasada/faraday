//! Fingerprints, key origins and derivation paths, read and written in one
//! place.
//!
//! A value a person checks against another device reads the same wherever
//! Faraday shows or writes it: a [`Fingerprint`] is eight lower-case hex
//! digits; a [`Path`] is written `m/84'/0'/0'` on a screen and
//! `m/84h/0h/0h` with the alternate flag (`{:#}`), the `h` a descriptor
//! writes; a [`KeyOrigin`] is BIP-380's `[fingerprint/path]`, its hardened
//! steps written `h`.
//!
//! One grammar reads a path's steps: BIP-380's hardened marks, `'` or `h`
//! (BIP-380 refuses `H`), and Faraday's stricter digits, ASCII with no sign
//! and no leading zero unless the step is `0`, each step below 2³¹. What frames the steps
//! (BIP-32's `m/` head, BIP-380's none, a file's empty field) is the
//! format's, and each reader strips it before handing the steps here.

use core::fmt;
use core::str::FromStr;

use bitcoin::bip32::{ChildNumber, DerivationPath};

/// The most steps a key origin's path may have to be derived from, in a
/// wallet's keys or a PSBT's. No wallet standard goes past six (BIP-48's
/// four, a chain and an index); a longer path is refused, never cut, so
/// that a derivation from it stays one bounded piece of work. Reading a
/// path does not apply it: [`Path::derivable`] does.
pub const MAX_PATH_STEPS: usize = 16;

/// Whether a key may be derived along `path`, rust-bitcoin's type as a
/// PSBT or a policy holds it: at most [`MAX_PATH_STEPS`] steps.
pub fn derivable(path: &DerivationPath) -> bool {
    path.len() <= MAX_PATH_STEPS
}

/// What a fingerprint, path or origin could not be read as.
#[allow(
    clippy::disallowed_methods,
    reason = "a derive copies the allow onto what it writes; the type holds public data"
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The fingerprint is not exactly eight hex digits.
    Fingerprint,
    /// The path is not `m`, `m/` and steps, or steps, or a step is not
    /// digits with at most one `'` or `h`.
    Path,
    /// A step's index is 2³¹ or more.
    Index,
}

/// The first four bytes of `HASH160(compressed public key)`, BIP-32's key
/// identifier. Non-secret; identifies a wallet on screen and in key
/// origins. Read from exactly eight hex digits of either case, written as
/// eight lower-case ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Fingerprint(pub [u8; 4]);

impl Fingerprint {
    /// The raw bytes.
    pub fn as_bytes(&self) -> &[u8; 4] {
        &self.0
    }

    /// Lower-case hex, eight ASCII bytes.
    pub fn to_hex(self) -> [u8; 8] {
        let mut out = [0u8; 8];
        faraday_crypto::hex::encode_lower(&self.0, &mut out);
        out
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hex = self.to_hex();
        // Hex digits are ASCII, so the buffer is valid UTF-8.
        f.write_str(core::str::from_utf8(&hex).expect("ascii hex"))
    }
}

impl FromStr for Fingerprint {
    type Err = Error;

    /// Exactly eight hex digits, either case; nothing trimmed.
    fn from_str(text: &str) -> Result<Self, Error> {
        if text.len() != 8 || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Fingerprint);
        }
        faraday_crypto::hex::decode_exact(text)
            .map(Fingerprint)
            .ok_or(Error::Fingerprint)
    }
}

impl From<bitcoin::bip32::Fingerprint> for Fingerprint {
    fn from(fp: bitcoin::bip32::Fingerprint) -> Self {
        Fingerprint(fp.to_bytes())
    }
}

impl From<Fingerprint> for bitcoin::bip32::Fingerprint {
    fn from(fp: Fingerprint) -> Self {
        bitcoin::bip32::Fingerprint::from(fp.0)
    }
}

/// A BIP-32 derivation path. Read with [`FromStr`] from `m` or `m/` and
/// steps, or with [`Path::parse_steps`] from steps alone; written `m`
/// for the master, `m/84'/0'/0'` otherwise, and `m/84h/0h/0h` with `{:#}`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Path(DerivationPath);

impl Path {
    /// The master's own path, `m`.
    pub fn master() -> Self {
        Path(DerivationPath::master())
    }

    /// A path of hardened steps at `indexes`, [`Error::Index`] for one at
    /// 2³¹ or more.
    pub fn hardened(indexes: &[u32]) -> Result<Self, Error> {
        indexes
            .iter()
            .map(|&i| ChildNumber::from_hardened_idx(i).map_err(|_| Error::Index))
            .collect::<Result<alloc::vec::Vec<_>, _>>()
            .map(|steps| Path(DerivationPath::from(steps)))
    }

    /// This path with normal steps at `indexes` after it, [`Error::Index`]
    /// for one at 2³¹ or more.
    pub fn and_normal(self, indexes: &[u32]) -> Result<Self, Error> {
        let mut steps: alloc::vec::Vec<ChildNumber> = self.0.into();
        for &i in indexes {
            steps.push(ChildNumber::from_normal_idx(i).map_err(|_| Error::Index)?);
        }
        Ok(Path(DerivationPath::from(steps)))
    }

    /// Steps alone, `84h/0'/0h/1`, with no `m/` head: one step at least,
    /// separated by single slashes.
    pub fn parse_steps(text: &str) -> Result<Self, Error> {
        text.split('/')
            .map(step)
            .collect::<Result<alloc::vec::Vec<_>, _>>()
            .map(|steps| Path(DerivationPath::from(steps)))
    }

    /// The steps, from the master down.
    pub fn steps(&self) -> &[ChildNumber] {
        self.0.as_ref()
    }

    /// How many steps the path has.
    pub fn len(&self) -> usize {
        self.steps().len()
    }

    /// Whether this is the master's own path, `m`, with no step.
    pub fn is_empty(&self) -> bool {
        self.steps().is_empty()
    }

    /// Whether a key may be derived along this path: at most
    /// [`MAX_PATH_STEPS`] steps.
    pub fn derivable(&self) -> bool {
        derivable(&self.0)
    }

    /// The path as rust-bitcoin's type.
    pub fn as_derivation_path(&self) -> &DerivationPath {
        &self.0
    }

    /// The steps written with no head (`84'/0'/0'`, or `84h/0h/0h` with
    /// `{:#}`), as a key origin and some files write them; empty for the
    /// master.
    pub fn written_steps(&self) -> Steps<'_> {
        Steps(self.steps())
    }
}

impl From<DerivationPath> for Path {
    fn from(path: DerivationPath) -> Self {
        Path(path)
    }
}

impl From<&DerivationPath> for Path {
    fn from(path: &DerivationPath) -> Self {
        Path(path.clone())
    }
}

impl From<Path> for DerivationPath {
    fn from(path: Path) -> Self {
        path.0
    }
}

impl FromStr for Path {
    type Err = Error;

    /// BIP-32's notation: `m`, `m/`, or `m/` and steps. The head is a
    /// lower-case `m`, required.
    fn from_str(text: &str) -> Result<Self, Error> {
        match text {
            "m" | "m/" => Ok(Path::master()),
            _ => Path::parse_steps(text.strip_prefix("m/").ok_or(Error::Path)?),
        }
    }
}

impl fmt::Display for Path {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("m")?;
        for s in self.steps() {
            f.write_str("/")?;
            write_step(f, *s, f.alternate())?;
        }
        Ok(())
    }
}

impl crate::policy::PolicyKey {
    /// What the key states of where it comes from, as text: the master fingerprint, the path
    /// from that master as [`Path`] writes it, and the whole extended public key. `None` for a
    /// key without an origin.
    pub fn stated(
        &self,
    ) -> Option<(
        crate::keys::Fingerprint,
        faraday_text::Text,
        faraday_text::Text,
    )> {
        Some((
            self.fingerprint()?,
            faraday_text::text!("{}", Path::from(self.path()?)),
            faraday_text::text!("{}", self.xpub()),
        ))
    }
}

/// A path's steps with no head, from [`Path::written_steps`].
#[derive(Debug, Clone, Copy)]
pub struct Steps<'a>(&'a [ChildNumber]);

impl fmt::Display for Steps<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, s) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str("/")?;
            }
            write_step(f, *s, f.alternate())?;
        }
        Ok(())
    }
}

/// One step: its index, and `h` (with `h_mark`) or `'` when hardened.
fn write_step(f: &mut fmt::Formatter<'_>, s: ChildNumber, h_mark: bool) -> fmt::Result {
    match s {
        ChildNumber::Normal { index } => write!(f, "{index}"),
        ChildNumber::Hardened { index } => {
            write!(f, "{index}{}", if h_mark { "h" } else { "'" })
        }
    }
}

/// One step of a path: ASCII digits with no leading zero unless it is `0`,
/// below 2³¹, and at most one `'` or `h`.
fn step(s: &str) -> Result<ChildNumber, Error> {
    let (digits, hardened) = match s.strip_suffix(['\'', 'h']) {
        Some(d) => (d, true),
        None => (s, false),
    };
    if digits.is_empty()
        || digits.len() > 10
        || !digits.bytes().all(|b| b.is_ascii_digit())
        || (digits.len() > 1 && digits.starts_with('0'))
    {
        return Err(Error::Path);
    }
    let index: u32 = digits
        .parse::<u64>()
        .ok()
        .and_then(|n| u32::try_from(n).ok())
        .filter(|&n| n < 1 << 31)
        .ok_or(Error::Index)?;
    Ok(if hardened {
        ChildNumber::Hardened { index }
    } else {
        ChildNumber::Normal { index }
    })
}

/// Where a key came from, BIP-380's key origin: the fingerprint of the
/// master it descends from and the path down to it. Read from
/// `[fingerprint/path]` (or the inside alone, [`KeyOrigin::parse_inner`]),
/// and written `[fingerprint/path]` with lower-case hex and every hardened
/// step `h`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyOrigin {
    /// Master fingerprint.
    pub fingerprint: Fingerprint,
    /// Derivation path from that master.
    pub path: DerivationPath,
}

impl KeyOrigin {
    /// The origin at `path` below the master `fingerprint`.
    pub fn new(fingerprint: Fingerprint, path: impl Into<DerivationPath>) -> Self {
        KeyOrigin {
            fingerprint,
            path: path.into(),
        }
    }

    /// What BIP-380 writes between the brackets: eight hex digits, then
    /// zero or more `/` and a step.
    pub fn parse_inner(text: &str) -> Result<Self, Error> {
        let (fp, steps) = match text.split_once('/') {
            Some((fp, steps)) => (fp, Some(steps)),
            None => (text, None),
        };
        let fingerprint = fp.parse()?;
        let path = match steps {
            None => Path::master(),
            Some(steps) => Path::parse_steps(steps)?,
        };
        Ok(KeyOrigin::new(fingerprint, path))
    }

    /// The path as the path type.
    pub fn key_path(&self) -> Path {
        Path::from(&self.path)
    }
}

impl FromStr for KeyOrigin {
    type Err = Error;

    /// `[fingerprint/path]`, brackets and all.
    fn from_str(text: &str) -> Result<Self, Error> {
        let inner = text
            .strip_prefix('[')
            .and_then(|t| t.strip_suffix(']'))
            .ok_or(Error::Path)?;
        KeyOrigin::parse_inner(inner)
    }
}

impl KeyOrigin {
    /// The origin written `[fingerprint/path]` with every hardened step
    /// `'`, as a writer that wrote that mark goes on writing it.
    pub fn with_apostrophes(&self) -> Apostrophes<'_> {
        Apostrophes(self)
    }

    /// The origin a file states in two fields, its master `fingerprint`
    /// and the `steps` below it (no `m/` head; empty for the master),
    /// each read by the one grammar and written back with each step's
    /// mark as the file wrote it ([`AsRead`]).
    pub fn as_read(fingerprint: &str, steps: &str) -> Result<AsRead, Error> {
        let fingerprint = fingerprint.parse()?;
        let path = if steps.is_empty() {
            Path::master()
        } else {
            Path::parse_steps(steps)?
        };
        Ok(AsRead {
            origin: KeyOrigin::new(fingerprint, path),
            steps: alloc::string::String::from(steps),
        })
    }
}

impl fmt::Display for KeyOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_origin(f, self, true)
    }
}

/// `[fingerprint/path]`, each hardened step `h` (with `h_mark`) or `'`.
fn write_origin(f: &mut fmt::Formatter<'_>, o: &KeyOrigin, h_mark: bool) -> fmt::Result {
    write!(f, "[{}", o.fingerprint)?;
    for s in o.path.as_ref() {
        f.write_str("/")?;
        write_step(f, *s, h_mark)?;
    }
    f.write_str("]")
}

/// A key origin written with `'` marks, from [`KeyOrigin::with_apostrophes`].
#[derive(Debug, Clone, Copy)]
pub struct Apostrophes<'a>(&'a KeyOrigin);

impl fmt::Display for Apostrophes<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_origin(f, self.0, false)
    }
}

/// A key origin read from a file's fields, from [`KeyOrigin::as_read`]:
/// the origin, and its steps' text, which the grammar has read, so that a
/// key passes through as its file wrote it. Written `[fingerprint/steps]`,
/// the fingerprint in lower case, the steps as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AsRead {
    /// The origin read.
    pub origin: KeyOrigin,
    steps: alloc::string::String,
}

impl fmt::Display for AsRead {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}", self.origin.fingerprint)?;
        if !self.steps.is_empty() {
            write!(f, "/{}", self.steps)?;
        }
        f.write_str("]")
    }
}

/// The steps of a path written with BIP-32's `m/` head, or a bare `/`
/// before them, or none: what a file's derivation field holds once its
/// head is taken off. A lone `m` or `/` is the master's, no step.
pub fn steps_after_head(text: &str) -> &str {
    match text {
        "m" | "/" => "",
        _ => text
            .strip_prefix("m/")
            .or_else(|| text.strip_prefix('/'))
            .unwrap_or(text),
    }
}
