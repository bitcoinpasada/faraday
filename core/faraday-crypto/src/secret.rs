use alloc::vec::Vec;

use subtle::ConstantTimeEq;
use zeroize::Zeroize;

use crate::Wipe;

/// A value that is zeroized when dropped and cannot be printed, cloned or
/// compared in variable time.
///
/// `Secret` implements none of `Debug`, `Display`, `Clone`, `Copy` or any
/// serialisation trait (its derive takes `wipe(no_debug)`), so a secret cannot leave through a
/// formatting macro or an accidental copy, and a type that holds one cannot derive `Debug` either.
/// Plaintext is reached only through
/// [`expose`](Self::expose), [`expose_mut`](Self::expose_mut) or
/// [`with`](Self::with), which keeps every access point greppable.
///
/// Equality is constant-time and available when `T: AsRef<[u8]>`.
///
/// Regression: the derive gave `Secret` a `Debug`, so a type holding one could derive `Debug`.
/// A secret does not format:
///
/// ```compile_fail
/// let s = faraday_crypto::Secret::new([7u8; 4]);
/// let _ = format!("{s:?}");
/// ```
#[derive(Wipe)]
#[wipe(no_debug)]
pub struct Secret<T: Zeroize>(T);

impl<T: Zeroize> Secret<T> {
    /// Wraps `value`. The value is zeroized when the wrapper is dropped.
    #[inline]
    pub fn new(value: T) -> Self {
        Self(value)
    }

    /// Borrows the plaintext.
    #[inline]
    pub fn expose(&self) -> &T {
        &self.0
    }

    /// Mutably borrows the plaintext, for filling a buffer in place.
    #[inline]
    pub fn expose_mut(&mut self) -> &mut T {
        &mut self.0
    }

    /// Runs `f` on the plaintext and returns its result.
    ///
    /// Prefer this over [`expose`](Self::expose) when the caller only needs
    /// a derived, non-secret value: it keeps the plaintext borrow inside one
    /// expression.
    #[inline]
    pub fn with<R>(&self, f: impl FnOnce(&T) -> R) -> R {
        f(&self.0)
    }
}

impl<T: Zeroize + AsRef<[u8]>> PartialEq for Secret<T> {
    /// Constant-time comparison of the byte representations. Two secrets of
    /// different lengths compare unequal; the length itself is not hidden.
    fn eq(&self, other: &Self) -> bool {
        self.0.as_ref().ct_eq(other.0.as_ref()).into()
    }
}

impl<T: Zeroize + AsRef<[u8]>> Eq for Secret<T> {}

/// A large byte buffer that may hold a secret, such as a drawn frame: every byte of it, its spare
/// capacity included, is zeroized when it is dropped, as in a `Secret<Vec<u8>>`.
///
/// It is a type of its own because it is not generic. A `Secret<Vec<u8>>` dropped in another crate
/// is wiped by code compiled there, byte by byte and unoptimised in a development build; this
/// type's wipe is compiled here, where every build optimises it.
#[derive(Wipe)]
#[wipe(no_debug)]
pub struct WipedBytes(Vec<u8>);

impl WipedBytes {
    /// Wraps `bytes`. They are zeroized when the wrapper is dropped.
    #[inline]
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Borrows the bytes.
    #[inline]
    pub fn expose(&self) -> &Vec<u8> {
        &self.0
    }

    /// Mutably borrows the buffer, for filling it in place or taking it.
    #[inline]
    pub fn expose_mut(&mut self) -> &mut Vec<u8> {
        &mut self.0
    }
}

/// Most words a [`MnemonicBytes`] holds (BIP-39's maximum).
pub const MAX_MNEMONIC_WORDS: usize = 24;

/// The longest BIP-32 seed, which is BIP-39's.
pub const MAX_SEED_LEN: usize = 64;

/// A BIP-32 seed and its length: 64 bytes from BIP-39 words, or the 16
/// or 32 bytes of a SLIP-39 master secret, which is the seed itself.
/// One type carries both, so a
/// loaded key has one seed door whatever it was made from. Zeroized on
/// drop.
#[derive(Wipe)]
pub struct SeedBytes {
    buf: [u8; MAX_SEED_LEN],
    len: u8,
}

impl SeedBytes {
    /// A seed of `bytes`. Longer than [`MAX_SEED_LEN`] is refused.
    pub fn new(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > MAX_SEED_LEN {
            return None;
        }
        let mut buf = [0u8; MAX_SEED_LEN];
        buf[..bytes.len()].copy_from_slice(bytes);
        Some(SeedBytes {
            buf,
            len: bytes.len() as u8,
        })
    }

    /// The seed.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[..usize::from(self.len)]
    }
}

impl AsRef<[u8]> for SeedBytes {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

/// A mnemonic in a fixed form: up to 24 word indices, the word count and
/// a language tag the application assigns. Zeroized on drop.
#[derive(Wipe)]
pub struct MnemonicBytes {
    /// Word indices, `0..2048`; only the first `len` are meaningful.
    pub words: [u16; MAX_MNEMONIC_WORDS],
    /// Word count, 12–24.
    pub len: u8,
    /// Wordlist tag, as the application numbers its languages.
    pub language: u8,
}
