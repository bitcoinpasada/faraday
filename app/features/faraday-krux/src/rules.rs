//! The rules that need no state: the options of a code and what they refuse, the size a code
//! will have, a hex passphrase, what bytes a code opened to are, and the header a code shows
//! (`main`'s `worker/kef_make.rs`, `seeds/kef.rs`).

use faraday_kernel::Public;
use faraday_port::bytes::Bytes;

/// The most Krux itself writes (`docs/KEF.md` §10): above it the read asks once more
/// (`main`'s `COUNT_ASKED`, `seeds/kef.rs:26`).
pub const COUNT_ASKED: u32 = faraday_scan_part::KRUX_COUNT_ASKED;

/// How deep codes inside codes are offered (`main`'s `DEPTH_MAX`, `seeds/kef.rs:29`).
pub const DEPTH_MAX: u8 = 8;

/// The options and the sizes they give, as both makers of a code have them.
pub use faraday_present::kef_options::{
    IdChoice, Options, Problem, clone_options, count_taken, side, sizes,
};

/// The sheet sides and the largest a code is copied by hand to, as both makers of a code read them.
pub use faraday_present::kef_code::{BY_HAND_MAX_SIDE, SHEET_SIDES};

/// Whole bytes from hex text, spaces left out; none for an odd count of digits, an empty text
/// or anything that is not hex (`seeds/kef.rs:192-208`).
pub fn unhex(text: &str) -> Option<Bytes> {
    let digits: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    let bytes = if digits.is_empty() || !digits.len().is_multiple_of(2) {
        None
    } else {
        digits
            .chunks(2)
            .map(|pair| {
                let s = core::str::from_utf8(pair).ok()?;
                u8::from_str_radix(s, 16).ok()
            })
            .collect::<Option<Vec<u8>>>()
    };
    let mut digits = digits;
    faraday_crypto::Zeroize::zeroize(&mut digits);
    bytes.map(Bytes::new)
}

/// Whether bytes are text a person wrote: valid UTF-8 holding no control character other than
/// tab, newline and carriage return (`seeds/kef.rs:544`).
pub fn is_note_text(bytes: &[u8]) -> bool {
    core::str::from_utf8(bytes).is_ok_and(|t| {
        !t.chars()
            .any(|ch| ch.is_control() && !matches!(ch, '\t' | '\n' | '\r'))
    })
}

/// A code's header as the card shows it: public, worked out once at the read
/// (`seeds/kef.rs:224-255`). The wire bytes are kept to read the envelope again.
#[derive(Public, PartialEq, Eq)]
pub struct Code {
    /// The version in the header.
    pub version: u8,
    /// The id in the header.
    pub id: Vec<u8>,
    /// The count in the header.
    pub count: u32,
    /// The envelope as it came: the code's own bytes, which are public.
    pub wire: Vec<u8>,
}

impl Code {
    /// The header of the code `bytes` is, if it is one (`kef_header`, `seeds/kef.rs:261`).
    pub fn of(bytes: &[u8]) -> Option<Code> {
        let found = faraday_codec::kef::recognize(bytes)?;
        let e = found.envelope;
        Some(Code {
            version: e.version,
            id: e.id.clone(),
            count: e.count,
            wire: found.bytes.to_vec(),
        })
    }

    /// The count is above what Krux writes: **Open** asks twice.
    pub fn high(&self) -> bool {
        self.count > COUNT_ASKED
    }

    /// The envelope, read again from the wire bytes.
    pub fn envelope(&self) -> Option<faraday_keys::kef::Envelope> {
        faraday_keys::kef::unwrap(&self.wire).ok()
    }
}
