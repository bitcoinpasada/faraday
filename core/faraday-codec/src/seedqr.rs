//! SeedQR and CompactSeedQR (SeedSigner's `docs/seed_qr/README.md`).
//!
//! **SeedQR**: every word's 0-based wordlist index written as four
//! zero-padded decimal digits, concatenated, encoded in numeric mode. 12
//! words are 48 digits (a 25×25 code), 24 words are 96 digits (29×29).
//!
//! **CompactSeedQR**: the entropy bytes behind the words, without the
//! checksum bits, in byte mode. 12 words are 16 bytes (21×21), 24 words
//! are 32 bytes (25×25).
//!
//! Neither format carries the wordlist language: the specification
//! assumes English, and a SeedQR made from another list decodes to the
//! same indices. The Load wizard therefore still asks the language after
//! a scan, and [`from_digits`] / [`from_entropy`]
//! take it as a parameter.
//!
//! Payloads are secrets: the digit buffer is a fixed array inside a
//! [`Secret`], the entropy comes out of [`Mnemonic::entropy`] already
//! wrapped, and both encoders return a zeroizing [`QrMatrix`].

use core::fmt;

use faraday_bip::bip39::{self, Entropy, Language, MAX_WORDS, Mnemonic};
use faraday_crypto::Secret;
use faraday_crypto::work::Compute;
use zeroize::Zeroize;

use crate::qr::{self, Ecc, Payload, QrMatrix};

/// Digits of a 24-word SeedQR, the longest.
pub const MAX_DIGITS: usize = MAX_WORDS * 4;

/// Why a payload is not a SeedQR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Not 48 or 96 digits, or not 16 or 32 bytes.
    BadLength,
    /// A non-digit character in a SeedQR.
    BadCharacter,
    /// A word index of 2048 or more.
    IndexOutOfRange,
    /// The words do not form a valid mnemonic.
    Mnemonic(bip39::Error),
    /// The QR encoder refused the payload (cannot happen for valid
    /// mnemonics; kept for completeness).
    Qr(qr::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::BadLength => f.write_str("not a SeedQR: wrong length"),
            Error::BadCharacter => f.write_str("not a SeedQR: non-digit character"),
            Error::IndexOutOfRange => f.write_str("not a SeedQR: word index 2048 or more"),
            Error::Mnemonic(_) => f.write_str("not a SeedQR: the words are not a mnemonic"),
            Error::Qr(e) => write!(f, "{e}"),
        }
    }
}

impl core::error::Error for Error {}

/// The ASCII digits of a SeedQR, at most [`MAX_DIGITS`] of them.
pub struct Digits {
    buf: [u8; MAX_DIGITS],
    len: u8,
}

impl Digits {
    /// The digits.
    pub fn as_bytes(&self) -> &[u8] {
        &self.buf[..usize::from(self.len)]
    }
}

impl AsRef<[u8]> for Digits {
    fn as_ref(&self) -> &[u8] {
        self.as_bytes()
    }
}

impl Zeroize for Digits {
    fn zeroize(&mut self) {
        self.buf.zeroize();
        self.len = 0;
    }
}

/// The SeedQR digit stream of `m`.
pub fn to_digits(m: &Mnemonic) -> Secret<Digits> {
    let mut out = Secret::new(Digits {
        buf: [b'0'; MAX_DIGITS],
        len: 0,
    });
    let d = out.expose_mut();
    for (i, &w) in m.indices().iter().enumerate() {
        let mut v = w;
        for k in (0..4).rev() {
            d.buf[i * 4 + k] = b'0' + (v % 10) as u8;
            v /= 10;
        }
    }
    d.len = (m.word_count() * 4) as u8;
    out
}

/// The CompactSeedQR bytes of `m`: its entropy.
pub fn to_entropy(m: &Mnemonic) -> Secret<Entropy> {
    m.entropy()
}

/// The words behind a SeedQR digit stream, read with wordlist `lang`.
pub fn from_digits(digits: &[u8], lang: Language) -> Result<Mnemonic, Error> {
    if !matches!(digits.len(), 48 | 96) {
        return Err(Error::BadLength);
    }
    let mut indices = Secret::new([0u16; MAX_WORDS]);
    let count = digits.len() / 4;
    for (i, chunk) in digits.chunks(4).enumerate() {
        let mut v = 0u16;
        for &c in chunk {
            if !c.is_ascii_digit() {
                return Err(Error::BadCharacter);
            }
            v = v * 10 + u16::from(c - b'0');
        }
        if v >= 2048 {
            return Err(Error::IndexOutOfRange);
        }
        indices.expose_mut()[i] = v;
    }
    Mnemonic::from_indices(lang, &indices.expose()[..count]).map_err(Error::Mnemonic)
}

/// The words behind a CompactSeedQR: 16 or 32 entropy bytes, read with
/// wordlist `lang`.
pub fn from_entropy(bytes: &[u8], lang: Language) -> Result<Mnemonic, Error> {
    if !matches!(bytes.len(), 16 | 32) {
        return Err(Error::BadLength);
    }
    Mnemonic::from_entropy(lang, bytes).map_err(Error::Mnemonic)
}

/// Costs a QR encoding: the SeedQR of `m`, numeric mode, level L, as
/// the specification says.
pub fn encode_seedqr(c: &Compute, m: &Mnemonic) -> Result<QrMatrix, Error> {
    let digits = to_digits(m);
    qr::encode(c, Payload::Numeric(digits.expose().as_bytes()), Ecc::Low).map_err(Error::Qr)
}

/// Costs a QR encoding: the CompactSeedQR of `m`, byte mode, level L.
pub fn encode_compact(c: &Compute, m: &Mnemonic) -> Result<QrMatrix, Error> {
    let entropy = to_entropy(m);
    qr::encode(c, Payload::Bytes(entropy.expose().as_bytes()), Ecc::Low).map_err(Error::Qr)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The error of a result whose success type is not `Debug`.
    fn err<T>(r: Result<T, Error>) -> Error {
        match r {
            Ok(_) => panic!("expected an error"),
            Err(e) => e,
        }
    }

    /// Invariant: A SeedQR of the wrong length, a non-digit, an index past the list, a bad checksum and CompactSeedQR bytes of the wrong length are refused.
    /// Regression: One of the digit stream's or the entropy's checks is dropped or its bound moved, so a misread code gives another key.
    /// Owner: domain
    #[test]
    fn rejects_bad_payloads() {
        assert_eq!(
            err(from_digits(b"1234", Language::English)),
            Error::BadLength
        );
        let mut d = [b'0'; 48];
        d[0] = b'x';
        assert_eq!(err(from_digits(&d, Language::English)), Error::BadCharacter);
        let d = [b'9'; 48];
        assert_eq!(
            err(from_digits(&d, Language::English)),
            Error::IndexOutOfRange
        );
        // All zeros: "abandon" × 12 fails the checksum.
        let d = [b'0'; 48];
        assert!(matches!(
            err(from_digits(&d, Language::English)),
            Error::Mnemonic(_)
        ));
        assert_eq!(
            err(from_entropy(&[0u8; 20], Language::English)),
            Error::BadLength
        );
    }
}
