//! Standard base64 (RFC 4648 §4, `+/` alphabet, `=` padding), the text
//! encoding a PSBT and a BSMS signature are written in: the `base64ct`
//! crate's, which is constant time with respect to the data.

use alloc::string::String;
use base64ct::{Base64, Base64Unpadded, Encoding};

mod wiped;

pub use wiped::decode;

/// Whether `text` starts, after any white space, with the base64 of a
/// PSBT's magic (`psbt` and 0xff). Only the first six characters are
/// fixed by the magic; the seventh is `8`, `9`, `+` or `/` by the length
/// of the first global key, so a PSBT whose first pair is an xpub starts
/// `cHNidP9`.
pub fn starts_like_psbt(text: &[u8]) -> bool {
    let t = text.trim_ascii_start();
    t.starts_with(b"cHNidP") && matches!(t.get(6), Some(b'8' | b'9' | b'+' | b'/'))
}

/// Encodes `bytes` with padding.
pub fn encode(bytes: &[u8]) -> String {
    Base64::encode_string(bytes)
}

/// Encodes `bytes` into `out` without padding, returning how many
/// characters were written. `out` must hold `bytes.len() * 4 / 3`
/// rounded up; a shorter one is left unwritten and 0 is returned.
///
/// BIP-85's password applications encode a secret
/// ([`crate::bip85::child_password_base64`]) and cannot let it reach a
/// heap string, so they write into a buffer that zeroizes on drop.
pub fn encode_into(bytes: &[u8], out: &mut [u8]) -> usize {
    Base64Unpadded::encode(bytes, out).map_or(0, |text| text.len())
}

/// The text was not valid base64.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeError;

#[cfg(test)]
mod tests {
    use super::*;

    /// Invariant: RFC 4648's published texts decode to their bytes at every length a final quantum can have.
    /// Regression: the output buffer was sized one quantum short or not cut to what was written, so a PSBT or signature of some lengths fails to decode or carries stray bytes.
    /// Owner: domain
    #[test]
    fn rfc4648_vectors() {
        let cases: [(&[u8], &str); 7] = [
            (b"", ""),
            (b"f", "Zg=="),
            (b"fo", "Zm8="),
            (b"foo", "Zm9v"),
            (b"foob", "Zm9vYg=="),
            (b"fooba", "Zm9vYmE="),
            (b"foobar", "Zm9vYmFy"),
        ];
        for (raw, text) in cases {
            assert_eq!(&*decode(text).unwrap(), raw);
        }
    }

    /// Invariant: White space anywhere in a text, a file's line breaks included, is ignored when it is decoded.
    /// Regression: the squeeze of white space before decoding was dropped, so a PSBT file that ends with a newline or is wrapped in lines is refused.
    /// Owner: domain
    #[test]
    fn white_space_anywhere_is_ignored() {
        assert_eq!(&*decode("Zm9v\nYmFy\n").unwrap(), b"foobar");
    }
}
