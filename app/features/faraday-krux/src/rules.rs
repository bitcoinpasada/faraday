//! The rules that need no state: the options of a code and what they refuse, the size a code
//! will have, a hex passphrase, what bytes a code opened to are, and the header a code shows
//! (`main`'s `worker/kef_make.rs`, `seeds/kef.rs`).

use faraday_codec::kef::{Mode, Padding, spec_of};
use faraday_codec::qr::{Ecc, alphanumeric_capacity};
use faraday_keys::kef::{
    COUNT_MIN, COUNT_SETTING_MAX, DEFAULT_COUNT, DEFAULT_ID_LEN, DEFAULT_VERSION, ID_MAX,
    LONG_ID_LEN, WRITTEN_VERSIONS,
};
use faraday_kernel::Public;
use faraday_port::Text;
use faraday_port::bytes::Bytes;

/// The most Krux itself writes (`docs/KEF.md` §10): above it the read asks once more
/// (`main`'s `COUNT_ASKED`, `seeds/kef.rs:26`).
pub const COUNT_ASKED: u32 = 550_000;

/// How deep codes inside codes are offered (`main`'s `DEPTH_MAX`, `seeds/kef.rs:29`).
pub const DEPTH_MAX: u8 = 8;

/// What the code's id is (`main`'s `IdChoice`).
#[derive(Public, PartialEq, Eq)]
pub enum IdChoice {
    /// This many fresh random bytes: 8 by default, 16 one level down.
    Random(usize),
    /// A label typed by the person; public, printed on the code.
    Label(Text),
    /// The wallet's fingerprint, public, written as Krux writes it.
    Fingerprint([u8; 4]),
    /// The fingerprint of a seed's words alone, worked out when the code is made.
    WordsFingerprint,
}

/// The options of one code, at the defaults of `docs/KEF.md` §10 (`main`'s `Options`).
#[derive(Public, PartialEq, Eq)]
pub struct Options {
    pub version: u8,
    /// Low error correction, offered for version 5.
    pub low: bool,
    /// The count asked for; a public id adds Krux's random change.
    pub count: u32,
    pub id: IdChoice,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            version: DEFAULT_VERSION,
            low: false,
            count: DEFAULT_COUNT,
            id: IdChoice::Random(DEFAULT_ID_LEN),
        }
    }
}

/// What is wrong in the options (`main`'s `Options::problem`).
#[derive(Public, Copy, PartialEq, Eq)]
pub enum Problem {
    Count,
    Id,
    Version,
}

impl Options {
    /// What a count, id or version wrong in these options is, if any
    /// (`worker/kef_make.rs:74-87`): the count first, then the id, then the version.
    pub fn problem(&self) -> Option<Problem> {
        if !(COUNT_MIN..=COUNT_SETTING_MAX).contains(&self.count) {
            return Some(Problem::Count);
        }
        let bad_id = match &self.id {
            IdChoice::Random(n) => *n != DEFAULT_ID_LEN && *n != LONG_ID_LEN,
            IdChoice::Label(l) => l.is_empty() || l.len() > ID_MAX,
            IdChoice::Fingerprint(_) | IdChoice::WordsFingerprint => false,
        };
        if bad_id {
            return Some(Problem::Id);
        }
        if !WRITTEN_VERSIONS.contains(&self.version) {
            return Some(Problem::Version);
        }
        None
    }

    /// Low error correction is for version 5 only (`worker/kef_make.rs:92`).
    pub fn low_offered(&self) -> bool {
        self.version == 5
    }
}

/// A fingerprint as Krux writes it as a code's id: its 8 lower-case hex characters as text
/// (`worker/kef_make.rs:64`).
pub fn fingerprint_id(f: [u8; 4]) -> Vec<u8> {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    f.iter()
        .flat_map(|b| [HEX[usize::from(b >> 4)], HEX[usize::from(b & 15)]])
        .collect()
}

/// The side, in modules, of the code `plaintext_len` bytes make with `options`
/// (`worker/kef_make.rs:111-142`): the smallest version that holds the envelope as base43
/// text. `None` for a version Faraday does not write and for contents too large for one code.
pub fn side(options: &Options, plaintext_len: usize) -> Option<usize> {
    if !WRITTEN_VERSIONS.contains(&options.version) {
        return None;
    }
    let spec = spec_of(options.version)?;
    let id_len = match &options.id {
        IdChoice::Random(n) => *n,
        IdChoice::Label(l) => l.len(),
        IdChoice::Fingerprint(_) | IdChoice::WordsFingerprint => 8,
    };
    let hidden = usize::from(spec.auth.unsigned_abs()) * usize::from(spec.auth < 0);
    let exposed = usize::from(spec.auth.max(0).unsigned_abs());
    let body = plaintext_len + hidden;
    let body = match spec.padding {
        Padding::Nul => body.next_multiple_of(16),
        Padding::Pkcs7 => (body / 16 + 1) * 16,
        Padding::None => body,
    };
    let n = 5 + id_len + spec.iv_len() + body + exposed;
    // The envelope's first byte is the id's length, so the number is below
    // (id length + 1) * 256^(n - 1).
    let bits = ((id_len + 1) as f64).log2() + (8 * (n - 1)) as f64;
    let chars = (bits * std::f64::consts::LN_2 / 43f64.ln()).floor() as usize + 1;
    let ecc = if options.low && options.low_offered() {
        Ecc::Low
    } else {
        Ecc::Medium
    };
    (1..=25u8)
        .find(|&v| alphanumeric_capacity(v, ecc) >= chars)
        .map(|v| 17 + 4 * usize::from(v))
}

/// The sides of the Krux code sheets the Starter prints (`docs/KEF.md` §15.5), in modules.
pub const SHEET_SIDES: [usize; 4] = [25, 29, 33, 37];

/// The largest side a code is copied by hand from (`faraday-draw`'s `KEF_BY_HAND_MAX_SIDE`
/// on `main`): the sheets' largest.
pub const BY_HAND_MAX_SIDE: usize = 37;

/// The modes in the order Options groups the versions (`worker/kef_make.rs:206`).
pub const MODES: [Mode; 2] = [Mode::Gcm, Mode::Ecb];

/// For each sheet side the contents of `plaintext_len` bytes can take, the preferred options
/// giving exactly that side (`worker/kef_make.rs:155-194`): `base` itself where it already
/// gives the side, else the first candidate that does, version 20 first, then 5. A lookup
/// through [`side`], no seal.
pub fn sizes(base: &Options, plaintext_len: usize) -> Vec<(usize, Options)> {
    let ids: Vec<IdChoice> = match &base.id {
        IdChoice::Random(_) => vec![
            IdChoice::Random(DEFAULT_ID_LEN),
            IdChoice::Random(LONG_ID_LEN),
        ],
        IdChoice::Label(l) => vec![IdChoice::Label(l.clone())],
        IdChoice::Fingerprint(f) => vec![IdChoice::Fingerprint(*f)],
        IdChoice::WordsFingerprint => vec![IdChoice::WordsFingerprint],
    };
    let mut candidates = Vec::new();
    for version in WRITTEN_VERSIONS {
        for low in [false, true] {
            if low && version != 5 {
                continue;
            }
            for id in &ids {
                candidates.push(Options {
                    version,
                    low,
                    count: base.count,
                    id: clone_id(id),
                });
            }
        }
    }
    SHEET_SIDES
        .iter()
        .filter_map(|&want| {
            let pick = if side(base, plaintext_len) == Some(want) {
                Some(clone_options(base))
            } else {
                candidates
                    .iter()
                    .find(|o| side(o, plaintext_len) == Some(want))
                    .map(clone_options)
            };
            pick.map(|o| (want, o))
        })
        .collect()
}

fn clone_id(id: &IdChoice) -> IdChoice {
    match id {
        IdChoice::Random(n) => IdChoice::Random(*n),
        IdChoice::Label(l) => IdChoice::Label(l.clone()),
        IdChoice::Fingerprint(f) => IdChoice::Fingerprint(*f),
        IdChoice::WordsFingerprint => IdChoice::WordsFingerprint,
    }
}

pub fn clone_options(o: &Options) -> Options {
    Options {
        version: o.version,
        low: o.low,
        count: o.count,
        id: clone_id(&o.id),
    }
}

/// Whole bytes from hex text, spaces left out; none for an odd count of digits, an empty text
/// or anything that is not hex (`seeds/kef.rs:192-208`).
pub fn unhex(text: &str) -> Option<Bytes> {
    let digits: Vec<u8> = text
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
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
    pub version: u8,
    pub id: Vec<u8>,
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
